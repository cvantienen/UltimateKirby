"""Read-only Switch battle recording retrieval and versioned local analysis."""
from __future__ import annotations

import base64
import bisect
import hashlib
import json
import math
from pathlib import Path
import re
import struct
import threading
from types import SimpleNamespace

MAX_BYTES = 24 * 1024 * 1024
REMOTE_DIRECTORY = '/ultimate/kirby_assist/battle_logs'
NAME = re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]{0,119}\.bin\Z')
REASONS = {0: 'Unfinished', 1: 'Ended', 2: 'Interrupted', 3: 'Shutdown', 4: 'Gap', 5: 'Truncated'}
QUERY_NAMES = (
    'motion_end_frame', 'normal_hit_frame', 'cancel_frame', 'param_float', 'is_flag',
    'transition_enabled', 'check_button_on', 'attack_infliction_now', 'attack_active',
    'hit_status', 'scale', 'pos_z', 'passable_ground', 'clatter_time', 'link_node_object_id',
    'team_owner_id', 'cancel_enabled', 'ray_check', 'check_dead_area', 'work_float',
    'work_int', 'previous_status', 'damage_percent', 'speed_x', 'speed_y', 'is_link',
    'status_kind', 'situation_kind', 'motion_kind', 'motion_frame', 'motion_rate', 'facing',
    'team', 'is_stop', 'is_damage_stop', 'pos_x', 'pos_y',
    'reserved_launch_x', 'reserved_launch_y', 'total_hit_status', 'attacker_entry',
    'effective_button_on', 'effective_stick_x', 'effective_stick_y', 'effective_command_flags',
    'kinetic_type', 'slow_rate', 'world_move_seed',
    'attack_contact_mask', 'attack_status_contact_mask',
)
QUERY_BOOL = {5, 6, 7, 8, 9, 13, 17, 26, 34, 35, 42}
QUERY_I32 = {19, 21, 22, 27, 28, 41, 45, 46, 49, 50}
QUERY_U64 = {10, 15, 16, 18, 29, 33, 40, 48}
QUERY_ARGUMENTS = {
    2: (('motion_hash', 'u64'), ('alternate', 'bool')),
    3: (('motion_hash', 'u64'), ('alternate', 'bool')),
    4: (('parameter_table_hash', 'u64'), ('parameter_hash', 'u64')),
    5: (('flag', 'i32'),), 6: (('transition_term', 'i32'),),
    7: (('button', 'i32'),), 8: (('collision_mask', 'i32'),),
    9: (('attack_slot', 'i32'), ('alternate', 'bool')),
    10: (('hit_status_index', 'i32'),), 14: (('clatter_kind', 'i32'),),
    15: (('link_kind', 'i32'),),
    18: (('origin_x', 'f32'), ('origin_y', 'f32'), ('displacement_x', 'f32'),
         ('displacement_y', 'f32'), ('passable', 'bool')),
    19: (('x', 'f32'), ('y', 'f32'), ('z', 'f32')),
    20: (('work_id', 'i32'),), 21: (('work_id', 'i32'),),
    22: (('history_index', 'u32'),), 23: (('damage_slot', 'i32'),),
    24: (('reserve_type', 'i32'),), 25: (('reserve_type', 'i32'),),
    26: (('link_kind', 'i32'),),
    38: (('work_id', 'i32'),), 39: (('work_id', 'i32'),),
    40: (('hit_status_index', 'i32'),), 41: (('work_id', 'i32'),),
    42: (('button', 'i32'),), 45: (('category', 'i32'),),
}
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
            expected_type = 1 if query in QUERY_BOOL else 2 if query in QUERY_I32 else 3 if query in QUERY_U64 else 4
            if not 1 <= query <= (50 if version >= 8 else 45 if version >= 7 else 41 if version >= 5 else 37) or value_type != expected_type or source != 1:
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
                'query': query, 'name': QUERY_NAMES[query - 1], 'source': 'native',
                'value_type': type_name, 'raw_value': str(raw), 'value': typed_query_value(raw, type_name),
                'args': [str(arg) for arg in args],
                'arguments': {name: typed_query_value(args[index], arg_type)
                              for index, (name, arg_type) in enumerate(QUERY_ARGUMENTS.get(query, ()))},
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
                          **({'provenance': 'local_mapper_packet', 'update': None,
                              'mapped_time_us': str(mapped_elapsed) if mapped_elapsed is not None else None,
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
                 if key not in ('name', 'status_name', 'slot')}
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
        retained_time = max([elapsed] + [int(observation['time_us']) for observation in row['queries'] + row['controllers']]
                            + [int(controller['mapped_time_us']) for controller in row['controllers'] if controller.get('mapped_time_us') is not None])
        if retained_time > header['duration_us']:
            raise ValueError('Capture timestamp exceeds battle duration')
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
    intervals = sorted(row['interval_us'] for row in records[1:])
    participant_coverage = []
    for identity in sorted({entry['id'] for row in records for entry in row['roster']}):
        roster_samples = sum(any(entry['id'] == identity for entry in row['roster']) for row in records)
        observed_samples = sum(any(fighter['id'] == identity for fighter in row['fighters']) for row in records)
        effective_samples = sum(any(query['object'] == identity and 42 <= query['query'] <= 45
                                    for query in row['queries']) for row in records)
        effective_complete = sum(
            {(query['query'], query['args'][0]) for query in row['queries'] if query['object'] == identity}
            >= ({(42, str(button)) for button in (0, 1, 2, 3, 5, 6, 7, 8, 9)}
                | {(43, '0'), (44, '0')} | {(45, str(category)) for category in range(4)})
            for row in records)
        participant_coverage.append({'object': identity, 'roster_samples': roster_samples,
                                     'observed_samples': observed_samples,
                                     'missing_samples': roster_samples - observed_samples,
                                     'effective_input_samples': effective_samples,
                                     'effective_input_complete_samples': effective_complete})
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
            'Capture scope covers instrumented scalar leases, controller callbacks and bounded objects only; geometry and direct reads are excluded',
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
                        'participants': participant_coverage,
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
            if start < 0 or event_start < 0 or event_type not in ('all', 'status', 'damage', 'stock', 'gap', 'loss'):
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
                    raise ValueError('Battle log import exceeds 24 MiB')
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
                        raise ValueError('Remote battle log exceeds 24 MiB')
                    raw.extend(block)
                ftp.retrbinary('RETR ' + name, receive)
                result = self.archive(bytes(raw))
                return {**result, 'name': name, 'target': target}
