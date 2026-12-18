"""Read-only Switch battle recording retrieval and versioned local analysis."""
from __future__ import annotations

import base64
import bisect
import hashlib
import json
import math
import os
import tempfile
from pathlib import Path
import re
import stat
import struct
import threading
from types import SimpleNamespace

MAX_BYTES = 24 * 1024 * 1024
# Up to 100,000 retained records, each a u32 and separator or a fallback marker.
MAX_REPORT_BYTES = 8192 + 100_000 * 11
REMOTE_DIRECTORY = '/ultimate/kirby_assist/battle_logs'
NAME = re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]{0,119}\.bin\Z')
REASONS = {0: 'Unfinished', 1: 'Ended', 2: 'Interrupted', 3: 'Shutdown', 4: 'Gap', 5: 'Truncated'}


def _query_schema():
    # This Rust macro input is also the decoder's local, canonical wire schema.
    source = Path(__file__).with_name('recording_queries.rs').read_text(encoding='utf-8')
    rows = re.findall(r'^    \w+ = (\d+), "([^"\n]+)", ([1-4]), ([4-8]), \[(.*)\];$', source, re.MULTILINE)
    schema = {}
    for query, name, kind, version, arguments in rows:
        args = tuple(re.findall(r'\("(\w+)", "(bool|i32|u32|u64|f32)"\)', arguments))
        if ', '.join(f'("{arg}", "{typ}")' for arg, typ in args) != arguments or len(args) > 5:
            raise ValueError('Invalid recording query schema arguments')
        schema[int(query)] = (name, int(kind), int(version), args)
    if not schema or len(schema) != len(rows) or list(schema) != list(range(1, len(schema) + 1)):
        raise ValueError('Invalid recording query schema IDs')
    return schema


QUERY_SCHEMA = _query_schema()
LOSS_REASONS = {1: 'Contention', 2: 'Invalid observation', 3: 'Stale generation',
                4: 'Queue overflow', 5: 'Full buffer', 6: 'Excluded scope', 7: 'Update hole'}


def typed_query_value(raw, kind):
    if kind == 'u64':
        return str(raw)
    if kind == 'i32':
        return (raw & 0xffffffff) - (1 << 32) if raw & (1 << 31) else raw & 0xffffffff
    if kind == 'u32':
        return raw & 0xffffffff
    if kind == 'bool':
        return bool(raw)
    value = struct.unpack('<f', struct.pack('<I', raw & 0xffffffff))[0]
    return value if math.isfinite(value) else None


def capture_extension(reader, row, version, recording_generation):
    length = reader.take('I')
    maximum_length = 256 * 78 + 8 * (103 if version >= 8 else 95) + 22 + (64 * 70 if version >= 5 else 0) + (16 * 118 + 18 if version >= 6 else 0)
    if not 22 <= length <= maximum_length or length != len(reader.data) - reader.offset:
        raise ValueError('Invalid battle capture extension length')
    end = reader.offset + length
    while reader.offset < end:
        kind, payload_length = reader.take('HI')
        if payload_length > end - reader.offset:
            raise ValueError('Invalid capture TLV length')
        payload = Reader(reader.data[reader.offset:reader.offset + payload_length])
        reader.offset += payload_length
        if kind == 1:
            if payload_length != 72 or len(row['queries']) >= 256:
                raise ValueError('Invalid query payload length or count')
            object_id, update, elapsed, query, value_type, source = payload.take('IQQHBB')
            args, raw = payload.take('5Q'), payload.take('Q')
            metadata = QUERY_SCHEMA.get(query)
            if metadata is None or version < metadata[2] or value_type != metadata[1] or source != 1:
                raise ValueError('Invalid query ID, value type, or source')
            if (value_type == 1 and raw > 1
                    or value_type == 2 and typed_query_value(raw, 'i32') % (1 << 64) != raw
                    or value_type == 4 and (raw > 0xffffffff or typed_query_value(raw, 'f32') is None)):
                raise ValueError('Invalid typed query value')
            if (query == 42 and (args[0] not in (0, 1, 2, 3, 5, 6, 7, 8, 9) or any(args[1:]))
                    or query in (43, 44) and any(args)
                    or query == 45 and (args[0] > 3 or any(args[1:]))):
                raise ValueError('Invalid effective input arguments')
            type_name = {1: 'bool', 2: 'i32', 3: 'u64', 4: 'f32'}[value_type]
            row['queries'].append({
                'object': object_id, 'update': str(update), 'time_us': str(elapsed),
                'query': query, 'name': metadata[0], 'source': 'native',
                'value_type': type_name, 'raw_value': str(raw), 'value': typed_query_value(raw, type_name),
                'args': [str(arg) for arg in args],
                'arguments': {name: typed_query_value(args[index], arg_type)
                              for index, (name, arg_type) in enumerate(metadata[3])},
                **({'provenance': 'game_consumed_input',
                    'origin': 'unverified',
                    **({'button_name': {0: 'attack', 1: 'special', 2: 'jump', 3: 'guard',
                                        5: 'appeal_hi', 6: 'appeal_lw', 7: 'appeal_s_l',
                                        8: 'appeal_s_r', 9: 'catch'}[args[0]]} if query == 42 else {})}
                   if 42 <= query <= 45 else {}),
            })
        elif kind == 2:
            if payload_length < 25 or len(row['controllers']) >= 8:
                raise ValueError('Invalid controller payload length or count')
            index, object_id, update, elapsed, flags = payload.take('iIQQB')
            if not 0 <= index < 8 or flags & ~(63 if version >= 8 else 15) or bool(flags & 8) != bool(flags & 2):
                raise ValueError('Invalid controller flags or mapped trigger availability')
            detached = bool(flags & 16)
            mapped_elapsed = payload.take('Q') if flags & 32 else None
            if (detached and (object_id or update or flags & 4 or not flags & 1)
                    or mapped_elapsed is not None and (not flags & 2 or mapped_elapsed < elapsed)):
                raise ValueError('Invalid detached controller provenance or timing')
            if payload_length != 25 + 8 * bool(flags & 32) + 32 * (bool(flags & 1) + bool(flags & 2)):
                raise ValueError('Invalid controller state length')
            controller = {'index': index, 'object': object_id, 'update': str(update),
                          'time_us': str(elapsed), 'verified_current': bool(flags & 4),
                          'physical': None, 'mapped': None,
                          **({'mapped_time_us': str(mapped_elapsed) if mapped_elapsed is not None else None}
                             if detached or mapped_elapsed is not None else {}),
                          **({'provenance': 'local_mapper_packet', 'update': None,
                              'sample_association': 'unverified'} if detached else {})}
            for bit, name in ((1, 'physical'), (2, 'mapped')):
                if flags & bit:
                    buttons, sticks, triggers = payload.take('Q'), payload.take('4f'), payload.take('2f')
                    controller[name] = {'buttons': hex(buttons), 'sticks': sticks,
                                        'triggers': triggers if name == 'physical' else None,
                                        'triggers_available': name == 'physical'}
            row['controllers'].append(controller)
        elif kind == 3:
            if payload_length != 16 or row['capture_coverage'] is not None:
                raise ValueError('Invalid or duplicate capture coverage')
            scope, query_dropped, controller_dropped, unavailable = payload.take('4I')
            if scope & ~7:
                raise ValueError('Invalid capture coverage scope')
            row['capture_coverage'] = {'scope': scope, 'query_dropped': query_dropped,
                                       'controller_dropped': controller_dropped,
                                       'unavailable_queries': unavailable}
        elif kind == 4 and version >= 5:
            if payload_length != 64 or len(row['losses']) >= 64:
                raise ValueError('Invalid loss payload length or count')
            reason, domain, flags, reserved, count, generation, first_update, last_update, first_time, last_time, queries, controllers = payload.take('BBHI6Q2I')
            if (reason not in LOSS_REASONS or not domain or domain & ~15 or flags & ~15 or reserved
                    or (flags & 1 and generation != recording_generation)
                    or (not flags & 1 and generation)
                    or (not flags & 2 and (first_update or last_update))
                    or (not flags & 4 and (first_time or last_time))
                    or (flags & 2 and first_update > last_update)
                    or (flags & 4 and first_time > last_time)
                    or (reason == 6 and (count or domain != 8 or flags & 6))):
                raise ValueError('Invalid loss reason, domain, flags, or bounds')
            row['losses'].append({
                'reason': reason, 'name': LOSS_REASONS[reason], 'domain': domain,
                'count': str(count), 'generation': str(generation) if flags & 1 else None,
                'from_update': str(first_update) if flags & 2 else None,
                'to_update': str(last_update) if flags & 2 else None,
                'from_time_us': first_time if flags & 4 else None,
                'to_time_us': last_time if flags & 4 else None,
                'count_lower_bound': bool(flags & 8), 'queries': queries, 'controllers': controllers,
            })
        elif kind == 5 and version >= 6:
            if payload_length != 112 or len(row['geometry']) >= 16:
                raise ValueError('Invalid geometry payload length or count')
            object_id, update, elapsed, detail_kind, availability, source, reserved = payload.take('IQQ4B')
            args, node = payload.take('2Q'), payload.take('Q')
            values, integers, tail = payload.take('11f'), payload.take('4i'), payload.take('I')
            if (detail_kind not in ((1, 2, 3, 4, 5) if version >= 8 else (1, 2, 3)) or availability not in (1, 2, 3, 4)
                    or source != 1 or reserved or tail or any(not math.isfinite(v) for v in values)
                    or (detail_kind in (4, 5) and (any(args) or any(values) or any(integers[1:])
                        or (detail_kind == 4 and (integers[0] not in (0, 1) or (not integers[0] and node)))
                        or (detail_kind == 5 and (node or integers[0] not in range(4)))))
                    or (availability != 1 and (any(values) or any(integers) or node))):
                raise ValueError('Invalid geometry availability, source, or values')
            detail = {'object': object_id, 'update': str(update), 'time_us': str(elapsed),
                      'kind': {1: 'attack', 2: 'joint', 3: 'cliff', 4: 'grab_slot', 5: 'indexed_hurt_status'}[detail_kind],
                      'availability': {1: 'available', 2: 'absent', 3: 'nonfinite', 4: 'invalid_lease'}[availability],
                      'source': 'bounded_indexed_native' if detail_kind in (4, 5) else 'already_read_native', 'args': [str(arg) for arg in args],
                      'coordinate_space': 'not_geometry' if detail_kind in (4, 5) else 'local' if detail_kind == 1 else 'world',
                      'values': None}
            if availability == 1:
                if detail_kind == 1:
                    detail['values'] = {'start': values[:3], 'end': values[3:6], 'radius': values[6],
                                        'power': values[7], 'slip': values[8], 'hitlag': values[9], 'sdi': values[10],
                                        'node': hex(node), 'angle': integers[0], 'kbg': integers[1],
                                        'fkb': integers[2], 'bkb': integers[3]}
                elif detail_kind == 2:
                    detail['values'] = {'offset': values[:3], 'position': values[3:6], 'node': hex(node)}
                elif detail_kind == 3:
                    detail['values'] = {'position': values[:3]}
                elif detail_kind == 4:
                    detail['values'] = {'active': bool(integers[0]), 'node': hex(node),
                                        'scope': 'Grab slot zero only; no radius or endpoints'}
                else:
                    detail['values'] = {'status': integers[0],
                                        'scope': 'Raw selectors zero/zero only; not individual hurtbox enumeration'}
            row['geometry'].append(detail)
        elif kind == 6 and version >= 6:
            if payload_length != 12 or row['geometry_coverage'] is not None:
                raise ValueError('Invalid or duplicate geometry coverage')
            dropped, deduplicated, unavailable = payload.take('3I')
            row['geometry_coverage'] = {'dropped': dropped, 'deduplicated': deduplicated, 'unavailable': unavailable,
                                        'scope': 'At most 16 unique details per lease; existing geometry reads plus grab slot 0 and hurt selectors 0/0; no full scans or collision event stream'}
        else:
            raise ValueError(f'Unknown version {version} capture TLV kind')
        if kind in (1, 2, 5) and not (kind == 2 and flags & 16) and (str(update) != row['update'] or elapsed < row['time_us']):
            raise ValueError('Invalid capture observation provenance')
    # A failed or contended enrichment can leave only loss TLVs on a valid
    # base record. Do not fabricate coverage or relax checks for data TLVs.
    if (row['losses'] and not (row['queries'] or row['controllers'] or row['geometry'])
            and row['capture_coverage'] is None and row['geometry_coverage'] is None):
        return
    if row['capture_coverage'] is None:
        raise ValueError('Missing capture coverage')
    if version >= 6 and row['geometry_coverage'] is None:
        raise ValueError('Missing geometry coverage')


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
    result['combat_state_available'] = result['situation'] >= 0
    result.update(zip(('frame', 'rate', 'x', 'y', 'facing', 'vx', 'vy', 'damage'), reader.take('8f')))
    flags, ground, transitions, options = reader.take('BBHH')
    allowed_options = 127 if version == 1 else 255 if version == 2 else 511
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


def captured_state_checksum(row):
    """Hash captured state, including availability; not a deterministic engine hash."""
    fighters = [{key: value for key, value in fighter.items()
                 if key not in ('name', 'status_name', 'slot', 'combat_state_available')}
                for fighter in sorted(row['fighters'], key=lambda fighter: fighter['id'])]
    state = {'stage': row['stage'], 'local': row['local'],
             'roster': sorted(entry['id'] for entry in row['roster']),
             'fighters': fighters,
             'objects': sorted(row['objects'], key=lambda obj: obj['id'])}
    encoded = json.dumps(state, sort_keys=True, separators=(',', ':'), allow_nan=False).encode('utf-8')
    return hashlib.sha256(encoded).hexdigest()


def decode(data, vocabulary=None):
    if not 128 <= len(data) <= MAX_BYTES or data[:8] != b'KBRYREC\0':
        raise ValueError('Expected a KBRYREC battle log (128 bytes to 24 MiB)')
    version, header_size = struct.unpack_from('<HH', data, 8)
    if version not in (1, 2, 3, 4, 5, 6, 7, 8) or header_size != 128 or data[12] != 1:
        raise ValueError('Unsupported battle log version, header, or time unit')
    flags, reason = data[13:15]
    result_present = version >= 2 and bool(flags & 16)
    if (flags & ~(127 if version >= 5 else 63 if version == 4 else 15 if version == 1 else 31)
            or reason not in REASONS or (data[15] & ~127 if version >= 5 else data[15])
            or (data[121] & ~15 if version >= 5 else data[121])
            or (version < 4 and any(data[122:128])) or (data[120] and not result_present)
            or (result_present and not data[120])):
        raise ValueError('Unknown battle header flags or reserved bytes')
    fields = struct.unpack_from('<13Q', data, 16)
    names = ('payload_limit', 'record_limit', 'generation', 'count', 'byte_length', 'omitted_callbacks',
             'gaps', 'gap_us', 'first_update', 'last_update', 'duration_us', 'full_drops', 'missing_fighters')
    header = dict(zip(names, fields))
    if version >= 4:
        omissions = struct.unpack_from('<3H', data, 122)
        if flags & 32 and 65535 not in omissions:
            raise ValueError('Invalid capture omission saturation flag')
        header.update(zip(('omitted_queries', 'omitted_controllers', 'omitted_unavailable_queries'), omissions))
    if version >= 5:
        header.update(loss_reasons=data[15], loss_domains=data[121], loss_details_incomplete=bool(flags & 64))
    if header['byte_length'] != len(data) or not len(data) <= header['payload_limit'] <= MAX_BYTES:
        raise ValueError('Battle log byte length or payload limit mismatch')
    if not 0 <= header['count'] <= min(header['record_limit'], 100_000) or header['duration_us'] > 2**53 - 1:
        raise ValueError('Battle log record count or duration exceeds supported limits')
    records, events, previous = [], [], {}
    observed_stocks = {}
    offset, last_time, last_update, retained_time = 128, -1, -1, -1
    for index in range(header['count']):
        if offset + 4 > len(data):
            raise ValueError('Missing battle record')
        length = struct.unpack_from('<I', data, offset)[0]
        if length < 37 or offset + length > len(data):
            raise ValueError('Invalid battle record length')
        reader = Reader(memoryview(data)[offset:offset + length])
        reader.take('I')
        generation, update, elapsed, local, options, roster_mask, fighter_mask = reader.take('QQQIBHH')
        if generation != header['generation'] or update <= last_update or elapsed < retained_time or elapsed > header['duration_us'] or options & ~(15 if version >= 4 else 7 if version >= 3 else 3):
            raise ValueError('Invalid battle record ordering, generation, or options')
        if fighter_mask & ~roster_mask:
            raise ValueError('Observed fighter is outside the roster')
        row = {'index': index, 'update': str(update), 'time_us': elapsed, 'local': local,
               'interval_us': elapsed - last_time if index else None,
               'update_gap': str(update - last_update - 1) if index else '0',
               'stage': reader.take('i') if options & 1 else None, 'roster': [], 'fighters': [], 'objects': [],
               'queries': [], 'controllers': [], 'capture_coverage': None, 'losses': [], 'geometry': [], 'geometry_coverage': None}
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
        if options & 8:
            capture_extension(reader, row, version, generation)
        for controller in row['controllers']:
            if controller.get('provenance') == 'local_mapper_packet' and int(controller['time_us']) < max(0, retained_time):
                raise ValueError('Detached controller timestamp predates retained observations')
        retained_time = max([elapsed] + [int(observation['time_us']) for field in ('queries', 'controllers', 'geometry')
                                        for observation in row[field]]
                            + [int(controller['mapped_time_us']) for controller in row['controllers'] if controller.get('mapped_time_us') is not None])
        if retained_time > header['duration_us']:
            raise ValueError('Capture timestamp exceeds battle duration')
        if reader.offset != length:
            raise ValueError('Unexpected bytes in battle record')
        current = {f['id']: f for f in row['fighters']}
        if index and (elapsed - last_time >= 250_000 or update > last_update + 1):
            observed_stocks.clear()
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
                prior = observed_stocks.get((identity, f['slot'], f['kind']))
                if 'stocks' in f and prior is not None and int(f['stocks']) < int(prior):
                    event('stock', f"Stock count {prior} → {f['stocks']}")
        # Keep the last observed count only across consecutive identity-only
        # samples. Report the new count when first observed, never backdate it.
        observed_stocks = {
            key: f.get('stocks', observed_stocks.get(key))
            for f in current.values()
            if 'stocks' in f or not f['combat_state_available']
            for key in [(f['id'], f['slot'], f['kind'])]
        }
        row['captured_state_sha256'] = captured_state_checksum(row)
        records.append(row)
        previous, last_time, last_update = current, elapsed, update
        offset += length
    if offset != len(data) or (records and (int(records[0]['update']) != header['first_update'] or last_update != header['last_update'] or retained_time != header['duration_us'])):
        raise ValueError('Battle log header does not match records')
    losses = [loss for row in records for loss in row['losses']]
    located_reasons = sum({1 << (loss['reason'] - 1) for loss in losses})
    unlocated_reasons = header.get('loss_reasons', 0) & ~located_reasons & ~(1 << 5)
    def loss_obscures(event):
        if event['type'] != 'damage':
            return False
        if flags & 64 or unlocated_reasons:
            return True
        row = records[event['index']]
        before = records[event['index'] - 1]
        for loss in losses:
            if loss['reason'] == 6 or loss['generation'] not in (None, str(header['generation'])):
                continue
            if loss['from_time_us'] is not None:
                if loss['from_time_us'] <= row['time_us'] and loss['to_time_us'] >= before['time_us']:
                    return True
            elif loss['from_update'] is not None:
                if int(loss['from_update']) <= int(row['update']) and int(loss['to_update']) >= int(before['update']):
                    return True
            else:
                return True
        return False
    events = [event for event in events if not loss_obscures(event)]
    for row in records:
        for loss in row['losses']:
            events.append({'index': row['index'], 'time_us': loss['from_time_us'], 'type': 'loss',
                           'text': f"{loss['name']} · {loss['count']} (loss and omission counters may overlap)",
                           'loss': loss})
    events.sort(key=lambda event: event['index'])
    intervals = sorted(row['interval_us'] for row in records[1:])
    participants = {}
    required = ({(42, str(button)) for button in (0, 1, 2, 3, 5, 6, 7, 8, 9)}
                | {(43, '0'), (44, '0')} | {(45, str(category)) for category in range(4)})
    stage = None
    for row in records:
        if stage is None:
            stage = row['stage']
        for identity in {entry['id'] for entry in row['roster']}:
            if identity not in participants:
                participants[identity] = dict(object=identity, roster_samples=0, observed_samples=0,
                                              effective_input_samples=0, effective_input_complete_samples=0)
            participants[identity]['roster_samples'] += 1
        for fighter_state in {f['id']: f for f in row['fighters']}.values():
            participant = participants[fighter_state['id']]
            participant['observed_samples'] += 1
            participant.setdefault('name', fighter_state['name'])
        inputs = {}
        for query in row['queries']:
            if 42 <= query['query'] <= 45 and query['object'] in participants:
                inputs.setdefault(query['object'], set()).add((query['query'], query['args'][0]))
        for identity, keys in inputs.items():
            participant = participants[identity]
            participant['effective_input_samples'] += 1
            participant['effective_input_complete_samples'] += int(keys >= required)
    participant_coverage = [participants[key] for key in sorted(participants)]
    for participant in participant_coverage:
        participant['missing_samples'] = participant['roster_samples'] - participant['observed_samples']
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
        'geometry_observations': sum(len(row['geometry']) for row in records),
        'geometry_deduplicated': sum((row['geometry_coverage'] or {}).get('deduplicated', 0) for row in records),
        'geometry_dropped': sum((row['geometry_coverage'] or {}).get('dropped', 0) for row in records),
        'geometry_unavailable': sum((row['geometry_coverage'] or {}).get('unavailable', 0) for row in records),
        'query_observations': sum(len(row['queries']) for row in records),
        'controller_observations': sum(len(row['controllers']) for row in records),
        'capture_records': sum(row['capture_coverage'] is not None for row in records),
        'query_dropped': sum((row['capture_coverage'] or {}).get('query_dropped', 0) for row in records),
        'controller_dropped': sum((row['capture_coverage'] or {}).get('controller_dropped', 0) for row in records),
        'unavailable_queries': sum((row['capture_coverage'] or {}).get('unavailable_queries', 0) for row in records),
        'omitted_queries': header.get('omitted_queries', 0),
        'omitted_controllers': header.get('omitted_controllers', 0),
        'omitted_unavailable_queries': header.get('omitted_unavailable_queries', 0),
        'omission_counts_saturated': bool(flags & 32),
        'loss_observations': len(losses),
        'loss_reasons': header.get('loss_reasons', 0),
        'loss_domains': header.get('loss_domains', 0),
        'loss_details_incomplete': bool(flags & 64),
    }
    warnings = ['Captured-state checksums cover observed fighter/object fields only; they do not prove engine determinism or detect unobserved desyncs', coverage['timing'],
                'Objects are attack-observed only; absence does not prove no projectiles/items existed',
                'Surface contacts are not a complete stage mesh',
                'Timeline events are derived from sampled changes, not confirmed hit or KO attribution']
    if version >= 4:
        warnings.extend([
            'Native queries are successful auxiliary reads with their own callback update and timestamp; not a full reconstruction',
            ('Geometry is limited to sampled native details; it is not a complete collision history' if version >= 6 else 'Geometry was not recorded in this format'),
            'Mapped controller axes are raw native i8 values, not normalized; mapped triggers are unavailable',
            'Local mapper packets are bounded latest-slot observations; unknown update/fighter association is not remote or CPU physical input',
        ])
        if any(coverage[key] for key in ('query_dropped', 'controller_dropped', 'unavailable_queries',
                                         'omitted_queries', 'omitted_controllers', 'omitted_unavailable_queries')):
            warnings.append('Capture observations were dropped or scalar queries were unavailable; coverage is incomplete')
        if coverage['omission_counts_saturated']:
            warnings.append('Header capture omission counters saturated; omitted counts are lower bounds')
    if version >= 5:
        warnings.append('Loss details, capture coverage and header omission counters overlap; never sum them')
        if flags & 64:
            warnings.append('Loss details are incomplete or unlocated; no loss interval is inferred')
        if data[15] or data[121] or losses:
            warnings.append('Recording has explicit loss or excluded-scope evidence; absence is not proof of complete capture')
    for condition, text in ((reason == 0, 'Recording was not finalized'), (reason != 1, 'Match end is not confirmed'),
                            (flags & 8 or header['full_drops'], 'Recording reached its buffer limit'),
                            (header['gaps'] or header['omitted_callbacks'], 'Callbacks were omitted or observation gaps occurred'),
                            (header['missing_fighters'], 'Some roster fighters were not observed')):
        if condition:
            warnings.append(text)
    return {'summary': {**{key: str(value) if key not in ('count', 'duration_us', 'byte_length') else value for key, value in header.items()},
                        'recording_sha256': hashlib.sha256(data).hexdigest(),
                        'checksum_scope': 'captured-state-v1; stage/local/roster/fighters/objects including availability; excludes clocks, inputs and geometry',
                        'participants': participant_coverage, 'stage': stage,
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


def atomic_write(path, data):
    descriptor, temporary = tempfile.mkstemp(dir=path.parent, prefix='.battle-')
    try:
        with os.fdopen(descriptor, 'wb') as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def quality_report(raw, summary):
    # The writer publishes the companion report before the binary. Check the
    # shared counters before attributing the extra diagnostics to this match.
    if len(raw) > MAX_REPORT_BYTES:
        raise ValueError('Oversized quality report')
    fields = {}
    for line in raw.decode('ascii').splitlines():
        key, sep, value = line.partition('=')
        if not sep or not re.fullmatch(r'[a-z_]+', key) or key in fields:
            raise ValueError('Invalid quality report')
        if key != 'global_counter_by_record' and len(value) > 100:
            raise ValueError('Invalid quality report')
        fields[key] = value
    for key, field in [('generation', 'generation'), ('retained_observations', 'count'),
                       ('omitted_observations', 'omitted_callbacks'), ('capture_gaps', 'gaps'),
                       ('gap_microseconds', 'gap_us'), ('buffer_full_drops', 'full_drops')]:
        if fields.get(key) != str(summary[field]):
            raise ValueError('Quality report does not match the recording')
    if 'end_reason' in fields and fields['end_reason'] != 'Some(' + summary['finish'] + ')':
        raise ValueError('Quality report finish does not match')
    if 'authoritative_result' in fields and fields['authoritative_result'] != str(summary['winner_entries'] is not None).lower():
        raise ValueError('Quality report match result does not match')
    index = fields.get('global_counter_by_record')
    if len(raw) - len(index or '') > 8192:
        raise ValueError('Oversized quality metadata')
    if index is not None:
        count = summary['count']
        if index.count(',') + bool(index) != count:
            raise ValueError('Wrong number of counter entries')
        fallback = skipped = 0
        previous = None
        for token in index.split(',') if index else ():
            if token == '-':
                fallback += 1
                previous = None
                continue
            if not token.isdecimal() or len(token) > 10 or int(token) > 0xffffffff:
                raise ValueError('Invalid global counter')
            current = int(token)
            if previous is not None:
                skipped += max(0, ((current - previous) & 0xffffffff) - 1)
            previous = current
        for key, expected in [('fallback_records', fallback), ('global_counter_skipped', skipped)]:
            if key in fields and fields[key] != str(expected):
                raise ValueError('Inconsistent global counter summary')
    return fields


def catalog_entry(summary):
    return {**{k: summary[k] for k in ('generation', 'stage', 'duration_us', 'finish', 'count', 'version')},
            'fighters': [item['name'] for item in summary['participants'] if 'name' in item][:16]}


class BattleLogs:
    def __init__(self, app):
        self.app = app
        self.directory = app.history.directory / 'battle-logs'
        self.lock = threading.RLock()
        self.cached = None
        self.entries = {}
        self.words = vocabulary(__import__('workbench').PROJECT_ROOT)

    def path(self, identity):
        if not isinstance(identity, str) or not re.fullmatch(r'[0-9a-f]{64}', identity):
            raise ValueError('Invalid battle log ID')
        path = self.directory / (identity + '.bin')
        if path.is_symlink():
            raise ValueError('Symlink battle logs are unsupported')
        return path

    def metadata(self, path):
        sidecar = path.with_suffix('.catalog.json')
        if sidecar.is_symlink():
            return {}
        try:
            with sidecar.open('rb') as stream:
                entry = json.loads(stream.read(MAX_REPORT_BYTES + 65536))
            if (isinstance(entry, dict) and entry.get('id') == path.stem
                    and isinstance(entry.get('sources'), list)
                    and all(isinstance(source, dict) and isinstance(source.get('name'), str)
                            for source in entry['sources'])
                    and isinstance(entry.get('fighters'), list)
                    and isinstance(entry.get('quality', {}), dict)):
                return entry
        except (OSError, ValueError):
            pass
        return {}

    def library(self):
        with self.lock:
            files = []
            for path in self.directory.glob('*.bin'):
                if not re.fullmatch(r'[0-9a-f]{64}', path.stem) or path.is_symlink():
                    continue
                try:
                    info = path.stat()
                except FileNotFoundError:
                    continue
                if not stat.S_ISREG(info.st_mode):
                    continue
                if path.stem not in self.entries:
                    entry = self.metadata(path)
                    if not entry:
                        # Older archives lack a catalog. Read only the fixed header
                        # until the user opens one and we can index its fighters.
                        with path.open('rb') as stream:
                            header = stream.read(128)
                        if len(header) == 128 and header[:8] == b'KBRYREC\0':
                            entry = dict(generation=str(struct.unpack_from('<Q', header, 32)[0]),
                                         duration_us=struct.unpack_from('<Q', header, 96)[0],
                                         finish=REASONS.get(header[14]))
                    self.entries[path.stem] = entry
                entry = self.entries[path.stem].copy()
                entry['has_report'] = bool(entry.pop('quality', None))
                files.append({**entry, 'id': path.stem, 'bytes': info.st_size, 'saved_at': info.st_mtime})
            files.sort(key=lambda entry: (entry['saved_at'], entry['id']), reverse=True)
            return {'logs': files, 'total': len(files), 'limited': False}

    def _index(self, path, parsed, name=None, target=None, report=None):
        summary = parsed['summary']
        previous = self.metadata(path)
        entry = dict(id=path.stem, **catalog_entry(summary))
        sources = previous.get('sources', [])
        if name:
            source = {'name': name, 'target': target}
            sources = [source] + [item for item in sources if item != source][:15]
        entry['sources'] = sources
        summary['sources'] = sources
        if report is not None:
            try:
                entry['quality'] = quality_report(report, summary)
            except ValueError:
                summary['warnings'].append('The Switch quality report was invalid or mismatched and was ignored.')
        if 'quality' not in entry and 'quality' in previous:
            entry['quality'] = previous['quality']
        if report is not None and 'quality' not in entry:
            entry['report_missing'] = True
        elif report is None and previous.get('report_missing'):
            entry['report_missing'] = True
            summary['warnings'].append('The companion quality report could not be verified.')
        if 'quality' in entry:
            summary['quality'] = entry['quality']
        if previous != entry:
            try:
                atomic_write(path.with_suffix('.catalog.json'), json.dumps(entry).encode())
            except OSError:
                summary['warnings'].append('The recording is readable, but its catalog metadata could not be saved.')
        self.entries[path.stem] = entry

    def archive(self, data, name=None, target=None, report=None):
        parsed = decode(data, self.words)
        identity = parsed['summary']['recording_sha256']
        self.directory.mkdir(parents=True, exist_ok=True)
        path = self.path(identity)
        if not path.exists() or self._read(path) != data:
            atomic_write(path, data)
        self._index(path, parsed, name, target, report)
        self.cached = (identity, parsed, path.stat().st_mtime_ns)
        return {'id': identity, 'summary': parsed['summary']}

    @staticmethod
    def _read(path):
        with path.open('rb') as stream:
            return stream.read(MAX_BYTES + 1)

    def read_raw(self, identity):
        data = self._read(self.path(identity))
        if hashlib.sha256(data).hexdigest() != identity:
            raise ValueError('Battle log does not match its archive ID')
        return data

    def get(self, identity, start=0, time_us=None, event_start=0, event_type='all',
            part='all', event_index=None):
        event_types = ('all', 'status', 'damage', 'stock', 'gap', 'loss')
        if (start < 0 or event_start < 0 or event_type not in event_types
                or part not in ('all', 'records', 'events')
                or (event_index is not None and event_index < 0)):
            raise ValueError('Invalid battle log page')
        with self.lock:
            path = self.path(identity)
            if not self.cached or self.cached[0] != identity or self.cached[2] != path.stat().st_mtime_ns:
                parsed = decode(self.read_raw(identity), self.words)
                self._index(path, parsed)
                self.cached = (identity, parsed, path.stat().st_mtime_ns)
            parsed = self.cached[1]
        result = {'id': identity}
        if part != 'events':
            records = parsed['records']
            if time_us is not None:
                start = max(0, bisect.bisect_right(records, time_us, key=lambda row: row['time_us']) - 1)
            result.update(start=start, records=records[start:start + 250])
        if part != 'records':
            events = parsed['events']
            if event_type != 'all':
                events = [event for event in events if event['type'] == event_type]
            if event_index is not None:
                index = bisect.bisect_left(events, event_index, key=lambda event: event['index'])
                event_start = min(index, max(0, len(events) - 1)) // 100 * 100
            result.update(event_start=event_start, event_total=len(events),
                          events=events[event_start:event_start + 100])
        if part == 'all':
            result['summary'] = parsed['summary']
        return result

    def perform(self, data):
        if not isinstance(data, dict):
            raise ValueError('Invalid battle log request')
        operation = data.get('operation')
        if operation == 'import':
            name = data.get('name')
            content = data.get('content')
            report = data.get('report')
            if report is not None:
                if not isinstance(report, str) or len(report) > MAX_REPORT_BYTES:
                    raise ValueError('Invalid or oversized quality report')
                if len(report) > 8192 and 'global_counter_by_record=' not in report:
                    raise ValueError('Quality metadata exceeds 8 KiB')
                report = report.encode('utf-8')
            if not isinstance(content, str) or len(content) > (MAX_BYTES + 2) // 3 * 4:
                raise ValueError('Battle log import exceeds 24 MiB')
            try:
                raw = base64.b64decode(content, validate=True)
            except ValueError as error:
                raise ValueError('Invalid base64 battle log') from error
            with self.lock:
                local_name = name if isinstance(name, str) and re.fullmatch(r'[^/\\\x00-\x1f]{1,240}\.bin', name, re.I) else None
                return self.archive(raw, local_name, report=report)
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
                names = set()
                reports = set()
                lines = 0
                def receive(line):
                    nonlocal lines
                    lines += 1
                    if lines > 20000:
                        raise ValueError('Too many remote battle logs; narrow the folder on the device')
                    candidate = line.removeprefix(REMOTE_DIRECTORY + '/')
                    if NAME.fullmatch(candidate):
                        names.add(candidate)
                    elif candidate.endswith('.quality.txt') and NAME.fullmatch(candidate[:-12]):
                        reports.add(candidate[:-12])
                ftp.retrlines('NLST', receive)
                return {'target': target, 'directory': REMOTE_DIRECTORY, 'files': sorted(names, reverse=True),
                        'reports': sorted(reports & names)}
            raw = bytearray()
            def receive(block):
                if len(raw) + len(block) > MAX_BYTES:
                    raise ValueError('Remote battle log exceeds 24 MiB')
                raw.extend(block)
            ftp.retrbinary('RETR ' + name, receive)
            report = None
            if data.get('include_report') is True:
                report = bytearray()
                def receive_report(block):
                    if len(report) + len(block) > MAX_REPORT_BYTES:
                        raise ValueError('Oversized quality report')
                    report.extend(block)
                try:
                    ftp.retrbinary('RETR ' + name + '.quality.txt', receive_report)
                except (ftplib.Error, OSError, EOFError, ValueError):
                    report = b''
        with self.lock:
            result = self.archive(bytes(raw), name, target, report)
        return {**result, 'name': name, 'target': target}
