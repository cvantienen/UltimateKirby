"""Read-only Switch battle recording retrieval and versioned local analysis."""
from __future__ import annotations

import base64
import bisect
import hashlib
import math
from pathlib import Path
import re
import struct
import threading
from types import SimpleNamespace

MAX_BYTES = 18 * 1024 * 1024
REMOTE_DIRECTORY = '/ultimate/kirby_assist/battle_logs'
NAME = re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]{0,119}\.bin\Z')
REASONS = {0: 'Unfinished', 1: 'Ended', 2: 'Interrupted', 3: 'Shutdown', 4: 'Gap', 5: 'Truncated'}


class Reader:
    def __init__(self, data):
        self.data, self.offset = data, 0

    def take(self, fmt):
        size = struct.calcsize('<' + fmt)
        if self.offset + size > len(self.data):
            raise ValueError('Incomplete battle record')
        values = struct.unpack_from('<' + fmt, self.data, self.offset)
        self.offset += size
        if any(isinstance(value, float) and not math.isfinite(value) for value in values):
            raise ValueError('Non-finite fighter value')
        return values[0] if len(values) == 1 else list(values)


def fighter(reader, slot, vocabulary, version):
    result = {'slot': slot, 'id': reader.take('I'), 'kind': reader.take('i'),
              'team': str(reader.take('Q')), 'status': reader.take('i'),
              'previous_status': reader.take('i'), 'situation': reader.take('i'),
              'motion': hex(reader.take('Q'))}
    result.update(zip(('frame', 'rate', 'x', 'y', 'facing', 'vx', 'vy', 'damage'), reader.take('8f')))
    flags, ground, transitions, options = reader.take('BBHH')
    allowed_options = {1: 127, 2: 255, 3: 511}[version]
    if flags & ~31 or ground & ~15 or options & ~allowed_options:
        raise ValueError('Unknown fighter flags')
    result.update(stopped=bool(flags & 1), damage_stop=bool(flags & 2), captured=bool(flags & 4),
                  capture_links=[bool(flags & 8), bool(flags & 16)], ground_contact=ground,
                  transitions=transitions)
    for bit, name, fmt in ((0, 'hitstop', 'Q'), (1, 'reaction', 'f'), (2, 'shield_stun', 'i'),
                            (3, 'shield', '2f'), (4, 'jumps', '2i'), (5, 'hit_status', 'i'), (6, 'stocks', 'Q')):
        if options & (1 << bit):
            value = reader.take(fmt)
            result[name] = str(value) if fmt == 'Q' else value
    if options & 128:
        entry, z, scale, motion_end, battle_flags, attacks, targets = reader.take('i3fBHB')
        if not 0 <= entry < 8 or battle_flags & ~7 or targets & ~3:
            raise ValueError('Invalid battle context flags or entry')
        result['battle'] = {'entry': entry, 'z': z, 'scale': scale, 'motion_end': motion_end,
                            'cancel_enabled': bool(battle_flags & 1), 'passable_ground': bool(battle_flags & 2),
                            'infliction_hit': bool(battle_flags & 4), 'active_attacks': attacks,
                            'capture_targets': [reader.take('I') if targets & (1 << bit) else None for bit in range(2)],
                            'dead_area': reader.take('i')}
    result['surfaces'] = []
    if options & 256:
        mask = reader.take('B')
        if not mask or mask & ~15:
            raise ValueError('Invalid surface contact mask')
        for bit, side in enumerate(('down', 'left', 'right', 'up')):
            if mask & (1 << bit):
                result['surfaces'].append({'side': side, 'position': reader.take('2f'),
                                           'normal': reader.take('2f'), 'material': str(reader.take('Q'))})
    result['name'] = vocabulary.get('fighters', {}).get(result['kind'], f"Fighter kind {result['kind']}")
    result['status_name'] = vocabulary.get('statuses', {}).get(result['status'], f"Status {result['status']}")
    return result


def decode(data, vocabulary=None):
    if not 128 <= len(data) <= MAX_BYTES or data[:8] != b'KBRYREC\0':
        raise ValueError('Expected a KBRYREC battle log (128 bytes to 18 MiB)')
    version, header_size = struct.unpack_from('<HH', data, 8)
    if version not in (1, 2, 3) or header_size != 128 or data[12] != 1:
        raise ValueError('Unsupported battle log version, header, or time unit')
    flags, reason = data[13:15]
    result_present = version >= 2 and bool(flags & 16)
    if (flags & ~(15 if version == 1 else 31) or reason not in REASONS or data[15]
            or any(data[121:128]) or (data[120] and not result_present)
            or (result_present and not data[120])):
        raise ValueError('Unknown battle header flags or reserved bytes')
    fields = struct.unpack_from('<13Q', data, 16)
    names = ('payload_limit', 'record_limit', 'generation', 'count', 'byte_length', 'omitted_callbacks',
             'gaps', 'gap_us', 'first_update', 'last_update', 'duration_us', 'full_drops', 'missing_fighters')
    header = dict(zip(names, fields))
    if header['byte_length'] != len(data) or not len(data) <= header['payload_limit'] <= MAX_BYTES:
        raise ValueError('Battle log byte length or payload limit mismatch')
    if not 0 <= header['count'] <= min(header['record_limit'], 100_000) or header['duration_us'] > 2**53 - 1:
        raise ValueError('Battle log record count or duration exceeds supported limits')
    records, events, previous = [], [], {}
    offset, last_time, last_update = 128, -1, -1
    for index in range(header['count']):
        if offset + 4 > len(data):
            raise ValueError('Missing battle record')
        length = struct.unpack_from('<I', data, offset)[0]
        if length < 37 or offset + length > len(data):
            raise ValueError('Invalid battle record length')
        reader = Reader(memoryview(data)[offset:offset + length])
        reader.take('I')
        generation, update, elapsed, local, options, roster_mask, fighter_mask = reader.take('QQQIBHH')
        if generation != header['generation'] or update <= last_update or elapsed < last_time or elapsed > header['duration_us'] or options & ~(7 if version >= 3 else 3):
            raise ValueError('Invalid battle record ordering, generation, or options')
        if fighter_mask & ~roster_mask:
            raise ValueError('Observed fighter is outside the roster')
        row = {'index': index, 'update': str(update), 'time_us': elapsed, 'local': local,
               'interval_us': elapsed - last_time if index else None,
               'update_gap': str(update - last_update - 1) if index else '0',
               'stage': reader.take('i') if options & 1 else None, 'roster': [], 'fighters': [], 'objects': []}
        for slot in range(16):
            if roster_mask & (1 << slot):
                row['roster'].append({'slot': slot, 'id': reader.take('I')})
        for slot in range(16):
            if fighter_mask & (1 << slot):
                observed = fighter(reader, slot, vocabulary or {}, version)
                if observed['id'] != next(item['id'] for item in row['roster'] if item['slot'] == slot):
                    raise ValueError('Fighter identity does not match roster slot')
                row['fighters'].append(observed)
        if options & 2:
            controller, input_flags = reader.take('IB')
            if input_flags & ~3:
                raise ValueError('Unknown controller flags')
            row['input'] = {'controller': controller}
            for bit, name in ((1, 'physical'), (2, 'mapped')):
                if input_flags & bit:
                    row['input'][name] = {'buttons': hex(reader.take('Q')), 'sticks': reader.take('4f'), 'triggers': reader.take('2f')}
        if options & 4:
            count = reader.take('I')
            if not 1 <= count <= 32:
                raise ValueError('Invalid tracked object count')
            seen = set()
            for _ in range(count):
                object_id, kind, owner, status = reader.take('IiQi')
                if object_id >> 28 not in (1, 4) or object_id in seen:
                    raise ValueError('Invalid or duplicate tracked object identity')
                seen.add(object_id)
                row['objects'].append({'id': object_id, 'kind': kind, 'owner': str(owner), 'status': status,
                                       'position': reader.take('3f'), 'velocity': reader.take('2f'),
                                       'active_attacks': reader.take('H')})
        if reader.offset != length:
            raise ValueError('Unexpected bytes in battle record')
        current = {f['id']: f for f in row['fighters']}
        if index and (elapsed - last_time >= 250_000 or update > last_update + 1):
            events.append({'index': index, 'time_us': elapsed, 'type': 'gap', 'text': 'Observation gap or omitted callbacks; no movement or hit attribution inferred'})
        elif index:
            for identity, f in current.items():
                old = previous.get(identity)
                if not old:
                    continue
                def event(kind, text):
                    events.append({'index': index, 'time_us': elapsed, 'type': kind, 'fighter': identity, 'text': f"{f['name']} · {text}"})
                if f['status'] != old['status']:
                    event('status', f"{old['status_name']} → {f['status_name']}")
                if f['situation'] != -1 and old['situation'] != -1 and f['damage'] > old['damage'] + 0.01:
                    event('damage', f"Damage +{f['damage'] - old['damage']:.1f}% → {f['damage']:.1f}% (attacker unknown)")
                if 'stocks' in f and 'stocks' in old and int(f['stocks']) < int(old['stocks']):
                    event('stock', f"Stock count {old['stocks']} → {f['stocks']}")
        records.append(row)
        previous, last_time, last_update = current, elapsed, update
        offset += length
    if offset != len(data) or (records and (int(records[0]['update']) != header['first_update'] or last_update != header['last_update'] or last_time != header['duration_us'])):
        raise ValueError('Battle log header does not match records')
    intervals = sorted(row['interval_us'] for row in records[1:])
    coverage = {
        'timing': 'Callback observations; simulation-frame coverage is not verified',
        'mean_interval_us': sum(intervals) / len(intervals) if intervals else None,
        'max_interval_us': max(intervals) if intervals else None,
        'p95_interval_us': intervals[math.ceil(len(intervals) * .95) - 1] if intervals else None,
        'zero_intervals': intervals.count(0),
        'update_holes': str(sum(int(row['update_gap']) for row in records)),
        'missing_fighter_observations': sum(len(row['roster']) - len(row['fighters']) for row in records),
        'stage_samples': sum(row['stage'] is not None for row in records),
        'object_samples': sum(bool(row['objects']) for row in records),
        'unique_objects': len({obj['id'] for row in records for obj in row['objects']}),
        'surface_samples': sum(any(f['surfaces'] for f in row['fighters']) for row in records),
    }
    warnings = [coverage['timing'],
                'Objects are attack-observed only; absence does not prove no projectiles/items existed',
                'Surface contacts are not a complete stage mesh',
                'Timeline events are derived from sampled changes, not confirmed hit or KO attribution']
    for condition, text in ((reason == 0, 'Recording was not finalized'), (reason != 1, 'Match end is not confirmed'),
                            (flags & 8 or header['full_drops'], 'Recording reached its buffer limit'),
                            (header['gaps'] or header['omitted_callbacks'], 'Callbacks were omitted or observation gaps occurred'),
                            (header['missing_fighters'], 'Some roster fighters were not observed')):
        if condition:
            warnings.append(text)
    return {'summary': {**{key: str(value) if key not in ('count', 'duration_us', 'byte_length') else value for key, value in header.items()},
                        'version': version, 'finish': REASONS[reason], 'warnings': warnings,
                        'event_count': len(events), 'input_recorded': bool(flags & 1), 'coverage': coverage,
                        'winner_entries': [entry for entry in range(8) if data[120] & (1 << entry)] if result_present else None},
            'records': records, 'events': events}


def vocabulary(root):
    result = {}
    paths = {'fighters': ('fighter_kinds.rs', None), 'statuses': ('native_states.rs', 'pub mod status {')}
    for category, (name, section) in paths.items():
        path = Path(root) / 'crates/kirby_assist_core/src/fighters' / name
        try:
            with path.open(encoding='utf-8') as source:
                text = ''.join(line for _, line in zip(range(600), source))
            if section:
                text = text.split(section, 1)[1].split('\n}', 1)[0]
            result[category] = {int(value, 16): label.replace('_', ' ').title() for label, value in
                                re.findall(r'pub const ([A-Z0-9_]+): i32 = (0x[0-9a-fA-F]+);', text)}
        except (OSError, IndexError):
            result[category] = {}
    return result


class BattleLogs:
    def __init__(self, app):
        self.app = app
        self.directory = app.history.directory / 'battle-logs'
        self.lock = threading.RLock()
        self.cached = None
        self.words = vocabulary(__import__('workbench').PROJECT_ROOT)

    def path(self, identity):
        if not isinstance(identity, str) or not re.fullmatch(r'[0-9a-f]{64}', identity):
            raise ValueError('Invalid battle log ID')
        path = self.directory / (identity + '.bin')
        if path.is_symlink():
            raise ValueError('Symlink battle logs are unsupported')
        return path

    def library(self):
        with self.lock:
            if not self.directory.exists():
                return {'logs': []}
            files = sorted(self.directory.glob('*.bin'), key=lambda path: path.stat().st_mtime, reverse=True)
            return {'logs': [{'id': path.stem, 'bytes': path.stat().st_size,
                              'saved_at': path.stat().st_mtime} for path in files[:500] if not path.is_symlink() and re.fullmatch(r'[0-9a-f]{64}', path.stem)],
                    'total': len(files), 'limited': len(files) > 500}

    def archive(self, data):
        parsed = decode(data, self.words)
        identity = hashlib.sha256(data).hexdigest()
        self.directory.mkdir(parents=True, exist_ok=True)
        path = self.path(identity)
        if not path.exists():
            import os
            import tempfile
            descriptor, temporary = tempfile.mkstemp(dir=self.directory, prefix='.battle-')
            try:
                with os.fdopen(descriptor, 'wb') as stream:
                    stream.write(data)
                    stream.flush()
                    os.fsync(stream.fileno())
                os.replace(temporary, path)
            finally:
                Path(temporary).unlink(missing_ok=True)
        self.cached = (identity, parsed)
        return {'id': identity, 'summary': parsed['summary']}

    def get(self, identity, start=0, time_us=None, event_start=0, event_type='all'):
        with self.lock:
            path = self.path(identity)
            if not self.cached or self.cached[0] != identity:
                with path.open('rb') as stream:
                    data = stream.read(MAX_BYTES + 1)
                self.cached = (identity, decode(data, self.words))
            parsed = self.cached[1]
            if time_us is not None:
                start = max(0, bisect.bisect_right(parsed['records'], time_us, key=lambda row: row['time_us']) - 1)
            if start < 0 or event_start < 0 or event_type not in ('all', 'status', 'damage', 'stock', 'gap'):
                raise ValueError('Invalid battle log page')
            events = parsed['events'] if event_type == 'all' else [event for event in parsed['events'] if event['type'] == event_type]
            return {'id': identity, 'summary': parsed['summary'], 'start': start,
                    'records': parsed['records'][start:start + 250], 'event_start': event_start,
                    'event_total': len(events), 'events': events[event_start:event_start + 100]}

    def perform(self, data):
        if not isinstance(data, dict):
            raise ValueError('Invalid battle log request')
        with self.lock:
            operation = data.get('operation')
            if operation == 'import':
                content = data.get('content')
                if not isinstance(content, str) or len(content) > (MAX_BYTES + 2) // 3 * 4:
                    raise ValueError('Battle log import exceeds 18 MiB')
                try:
                    raw = base64.b64decode(content, validate=True)
                except ValueError as error:
                    raise ValueError('Invalid base64 battle log') from error
                return self.archive(raw)
            if operation not in ('list', 'download'):
                raise ValueError('Unknown battle log operation')
            if self.app.offline_smoke:
                raise RuntimeError('Offline smoke mode blocks FTP')
            target = data.get('target')
            if target not in ('switch1', 'switch2'):
                raise ValueError('Choose a saved Switch FTP target')
            name = data.get('name')
            if operation == 'download' and (not isinstance(name, str) or not NAME.fullmatch(name)):
                raise ValueError('Choose a .bin filename from the battle log folder')
            import sequence_transfer as transfer
            endpoint = SimpleNamespace(host=self.app.host(target), port=self.app.port(target))
            import ftplib
            from contextlib import contextmanager
            @contextmanager
            def connection():
                try:
                    with transfer.connect(endpoint) as ftp:
                        yield ftp
                except ftplib.Error as error:
                    raise RuntimeError('Battle log FTP failed: ' + str(error)) from error
            with connection() as ftp:
                ftp.cwd(REMOTE_DIRECTORY)
                if operation == 'list':
                    names = []
                    lines = 0
                    def receive(line):
                        nonlocal lines
                        lines += 1
                        if lines > 2000:
                            raise ValueError('Too many remote battle logs; narrow the folder on the device')
                        candidate = line.removeprefix(REMOTE_DIRECTORY + '/')
                        if NAME.fullmatch(candidate):
                            names.append(candidate)
                    ftp.retrlines('NLST', receive)
                    return {'target': target, 'directory': REMOTE_DIRECTORY, 'files': sorted(set(names), reverse=True)}
                raw = bytearray()
                def receive(block):
                    if len(raw) + len(block) > MAX_BYTES:
                        raise ValueError('Remote battle log exceeds 18 MiB')
                    raw.extend(block)
                ftp.retrbinary('RETR ' + name, receive)
                result = self.archive(bytes(raw))
                return {**result, 'name': name, 'target': target}
