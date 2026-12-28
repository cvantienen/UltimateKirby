"""Read-only v9, packed v10 and streamed match analysis, including native-state evidence and scenario coverage.

summary.native_state_validation inventories recorded capabilities and checks consistency.
Observed transitions require controlled live corroboration; they are not ABI certification.
Older captures require their matching decoder and are never reinterpreted as v9.
"""
from __future__ import annotations

import base64
import bisect
import csv
import hashlib
import io
import secrets
import shutil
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

SCHEMA = Path(__file__).resolve().parents[2] / 'crates/game_reader_api/schema'
MAX_BYTES = 24 * 1024 * 1024
SET_MAGIC = b'KBRYSET\0'
MAX_MATCH_BYTES = 4 * 1024 ** 3
MAX_ARCHIVE_PARTS = 4096
MAX_CATALOG_BYTES = 8 * 1024 * 1024
MAX_REPORT_BYTES = 8192
REASONS = {0: 'Unfinished', 1: 'Ended', 2: 'Interrupted', 3: 'Shutdown', 4: 'Gap', 5: 'Truncated', 6: 'Continued'}


def _query_schema():
    schema = {}
    with (SCHEMA / 'recording_queries.tsv').open(encoding='utf-8', newline='') as stream:
        for row in csv.DictReader(stream, delimiter='\t'):
            args = () if row['arguments'] == '-' else tuple(
                tuple(arg.split(':')) for arg in row['arguments'].split(','))
            query = int(row['id'])
            kind, version = int(row['type']), int(row['since'])
            if (query != len(schema) + 1 + int(len(schema) >= 715) or kind not in range(1, 5) or version not in range(4, 10)
                    or len(args) > 5 or any(len(arg) != 2 or arg[1] not in
                    ('bool', 'i32', 'u32', 'u64', 'f32') for arg in args)):
                raise ValueError('Invalid recording query schema')
            schema[query] = (row['name'], kind, version, args)
    if not schema:
        raise ValueError('Empty recording query schema')
    return schema


def _weapon_fields():
    fields = {}
    with (SCHEMA / 'recording_weapon_fields.tsv').open(encoding='utf-8', newline='') as stream:
        for row in csv.DictReader(stream, delimiter='\t'):
            instance = row['status'] == 'instance'
            statuses = [None] if instance else list(map(int, row['status'].split(',')))
            bases = (3, 0x1000000a, 0x20000006) if instance else (0x1000000, 0x11000000, 0x21000000)
            for column, base, value_type in zip(('floats', 'ints', 'flags'), bases, (4, 2, 1)):
                for index, names in enumerate(row[column].split(',')):
                    if names == '-':
                        continue
                    field = (value_type, row['weapon'], names.split('/'))
                    for status in statuses:
                        key = int(row['kind']), status, base + index
                        if key in fields or not names or index >= 128:
                            raise ValueError('Invalid weapon work layout')
                        fields[key] = field
    return fields


WEAPON_FIELDS = _weapon_fields()


def _section_schema():
    schema = {}
    with (SCHEMA / 'recording_sections.tsv').open(encoding='utf-8', newline='') as stream:
        for row in csv.DictReader(stream, delimiter='\t'):
            tag, size, limit = int(row['id']), int(row['payload_bytes']), int(row['limit'])
            if tag != len(schema) + 1 or size <= 0 or limit <= 0:
                raise ValueError('Invalid recording section schema')
            schema[row['section']] = SimpleNamespace(id=tag, size=size, limit=limit)
    return SimpleNamespace(**schema)


SECTIONS = _section_schema()
QUERY_LIMIT = SECTIONS.QUERY.limit
GEOMETRY_LIMIT = SECTIONS.GEOMETRY.limit
CRITICAL_COUNTERS = ('phase_unknown', 'snapshot_rejected', 'initial_fence_changed', 'final_fence_changed')
RECORDER_FORMAT = '16s16sI4I'
POLL_FORMAT = 'IQiIIIIiBBQ'
POLL_SIZE = struct.calcsize('<' + POLL_FORMAT) + 3 * struct.calcsize('<Q6f')
POLL_LIMIT = 64
GROUND_LIMIT = 16
ISSUE_REASONS = {1: 'unavailable_value', 2: 'nonfinite_value', 3: 'query_capacity',
                 4: 'unverified_manager_or_entry', 5: 'unsupported_or_unstable_mode'}
# Both query forms share a count limit. The original form is always larger.
MAX_EXTENSION = (sum((6 + section.size) * section.limit for section in vars(SECTIONS).values()
                     if section is not SECTIONS.COMPACT_QUERY)
                 + SECTIONS.CONTROLLER.limit * (8 + 2 * 32)
                 + 6 + struct.calcsize('<' + RECORDER_FORMAT) + POLL_LIMIT * (6 + POLL_SIZE)
                 + GROUND_LIMIT * (6 + struct.calcsize('<IffB')) + 64 * (6 + struct.calcsize('<IHBI')))
QUERY_SCHEMA = _query_schema()
# Retired IDs are decode-only; never advertise them as native capture capabilities.
ARCHIVE_QUERIES = {716: ('mapper_decision', 3, 9, (('counter', 'u32'), ('index', 'i32'),
                    ('npad', 'u32'), ('local_id', 'u32'), ('owner_mask', 'u32')))}
# Native ControlModule selectors in CONTROL_PAD_BUTTON order. TERM is exclusive.
BUTTON_NAMES = (
    'attack', 'special', 'jump', 'guard', 'smash', 'appeal_hi', 'appeal_lw', 'appeal_s_l',
    'appeal_s_r', 'catch', 'jump_mini', 'cstick_on', 'flick_jump', 'stock_share',
    'attack_raw', 'special_raw', 'guard_hold', 'special_raw2',
)
# FIGHTER_STATUS_TRANSITION_TERM_ID_* in SDK order, including the native spelling.
TRANSITION_TERMS = """
wait wait_from_run_brake fall fall_aerial fall_special damage_fall damage_fly_reflect_l
damage_fly_reflect_r damage_fly_reflect_u damage_fly_reflect_d dash_to_run slip run down down_wait
down_stand down_damage_fall down_damage_reflect_l down_damage_reflect_r passive passive_fb passive_wall
passive_wall_jump passive_wall_jump_button passive_ceil stop_wall stop_ceil landing landing_light
landing_attack_air landing_fall_special cliff_catch glide glide_landing squat_wait catch_wait capture_wait
capture_cut cont_escape cont_escape_f cont_escape_b cont_guard_on cont_guard cont_jump_squat
cont_jump_squat_button cont_dash cont_run_brake cont_turn cont_turn_run cont_turn_dash cont_turn_dash_dash
cont_slip_turn cont_squat cont_squat_rv cont_squat_wait cont_squat_f cont_squat_b cont_appeal_u
cont_appeal_s cont_appeal_lw cont_walk cont_escape_air cont_jump_aerial cont_jump_aerial_button
cont_tread_jump cont_tread_jump_button cont_tread_jump_no_trigger cont_fly cont_fly_button cont_fly_next
cont_cliff_attack cont_cliff_speical cont_cliff_escape cont_cliff_climb cont_cliff_fall cont_cliff_jump
cont_cliff_jump_button cont_glide_start cont_glide_end cont_glide_attack cont_pass cont_air_lasso
cont_attack cont_attack_100 cont_attack_dash cont_attack_s3 cont_attack_hi3 cont_attack_lw3 cont_attack_s4
cont_attack_s4_start cont_attack_s4_hold cont_attack_hi4 cont_attack_hi4_start cont_attack_hi4_hold
cont_attack_lw4 cont_attack_lw4_start cont_attack_lw4_hold cont_attack_command1 cont_attack_air
cont_special_n cont_special_s cont_special_hi cont_special_lw cont_special_n_command
cont_special_n2_command cont_special_s_command cont_special_hi_command cont_throw_f cont_throw_b
cont_throw_hi cont_throw_lw cont_catch cont_catch_dash cont_catch_turn cont_capture_jump_button
cont_capture_jump cont_item_pickup_light cont_item_pickup_heavy cont_item_throw cont_item_throw_guard
cont_item_throw_force cont_item_throw_force_dash cont_item_throw_dash cont_item_throw_dash_clacker
cont_item_swing_bat_4 cont_item_swing_4 cont_item_swing_4_hold cont_item_swing_3 cont_item_swing
cont_item_swing_dash cont_item_shoot cont_item_shoot_s3 cont_item_shoot_s4 cont_item_shoot_wait
cont_item_shoot_walk_f cont_item_shoot_walk_f_brake cont_item_shoot_walk_b cont_item_shoot_walk_b_brake
cont_item_shoot_dash_f cont_item_shoot_dash_b cont_item_shoot_air cont_item_shoot_air_pass
cont_item_shoot_jump_button cont_item_shoot_jump cont_item_shoot_turn_dash cont_item_shoot_turn
cont_item_shoot_landing item_gekikara_wait item_gekikara_run cont_item_gekikara_run_brake
throw_kirby_ground final throw_enemy smash_appeal attach_wall wall_jump jump_start cont_special_lw_command
cont_super_special cont_super_special2 cont_item_throw_run_brake_hi4 cont_ladder_attack
cont_item_pickup_light_dash cont_item_pickup_heavy_dash cont_command_623nb cont_attack_stand
cont_attack_squat
""".split()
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


VOLUME_NAMES = ('shield', 'reflector', 'absorber', 'search')
VOLUME_ERRORS = {1: 'unsupported_layout', 2: 'unreadable', 3: 'invalid_layout',
                 4: 'invalid_geometry', 5: 'changed'}


def _volume_selector(module, group, part, obj):
    if module == 3:
        return group == 0 and part < 64 and obj >> 28 in (0, 1, 4)
    return module in (0, 1, 2) and group < 5 and part < 64 and obj >> 28 == 0


LAYOUT_STAGES = {0: 'startup_unavailable', 1: 'guard_or_capacity_mismatch', 3: 'module_unavailable',
                 6: 'recognized'}


def _collision_layout(obj, args, raw):
    module, stage, method, related, check = args
    if not _volume_selector(module, 0, 0, obj) or stage not in LAYOUT_STAGES:
        raise ValueError('Invalid collision layout evidence')
    result = {'module': VOLUME_NAMES[module], 'stage': LAYOUT_STAGES[stage]}
    if stage != 6:
        if raw or method or related or check:
            raise ValueError('Invalid collision layout evidence')
        return result
    expected = ((0x4c0310, 0x4c0400, 0xf94553533437460e, 0x328 | 96 << 10 | 48 << 20 | 16 << 30 | 32 << 40)
                if module == 3 else (0x4c6a80, 0x51e460, 0x3de6d7a25de0d813, 0x18 | 52 << 10))
    if (method, related, check, raw) != expected:
        raise ValueError('Invalid collision layout fields')
    result.update(version='13.0.5', method_rva=method, related_rva=related, code_check=str(check),
                  pointer_field=raw & 1023, stride=(raw >> 10) & 1023)
    if module == 3:
        result.update(radius_offset=48, vector_offsets=[16,32], collision_table_field=40)
    else:
        result.update(row_index_offset=0, part_stride=80, collision_table_field=80)
    return result


VOLUME_KINDS = {8: 'shield', 9: 'reflector', 10: 'absorber', 11: 'search', 12: 'search_world',
                13: 'shield_axes', 14: 'reflector_axes', 15: 'absorber_axes',
                16: 'shield_local', 17: 'reflector_local', 18: 'absorber_local'}


def _valid_volume(kind, obj, args, node, values):
    module = (kind - 8 if kind <= 10 else 3 if kind <= 12 else (kind - 13) % 3)
    if not _volume_selector(module, *args, obj):
        return False
    if 13 <= kind <= 15:
        return not node and not any(values[9:])
    if kind <= 10:
        return (not node and values[6] > 0 and not values[10]
                and (not any(values[7:10]) or min(values[7:10]) > 0))
    return (kind != 12 or not node) and values[6] > 0 and not any(values[7:])


def _version_label(raw):
    text, _, padding = raw.partition(b'\0')
    if any(padding) or any(not 32 <= byte < 127 for byte in text):
        raise ValueError('Invalid recorder version label')
    return text.decode('ascii') or None


def _synchronized_input(payload):
    tick, update, index, npad, style, controller_id, obj, entry, flick, valid, flags = payload.take(POLL_FORMAT)
    if (index not in range(8) or entry not in range(-1, 8) or flick not in (0, 1, 255)
            or (obj == 0xffffffff) != (entry == -1) or (entry == -1 and flick != 255)
            or (obj != 0xffffffff and obj >> 28) or valid & ~7 or (flags and not valid & 2)):
        raise ValueError('Invalid synchronized input identity or validity flags')
    poll = dict(provenance='synchronized_input', global_counter=tick, update=str(update), index=index,
                npad=npad, style=style, controller_id=controller_id, object=None if obj == 0xffffffff else obj,
                entry=None if entry == -1 else entry, flick_jump=None if flick == 255 else bool(flick),
                validity=valid, flags=hex(flags) if valid & 2 else None)
    for name, present in (('physical', True), ('assisted', valid & 1), ('mapped', valid & 4)):
        if not present and any(payload.data[payload.offset:payload.offset + 32]):
            raise ValueError('Nonzero absent synchronized input state')
        buttons, sticks, triggers = payload.take('Q'), payload.take('4f'), payload.take('2f')
        poll[name] = (dict(buttons=hex(buttons), sticks=sticks, triggers=triggers,
                           triggers_available=name != 'mapped') if present else None)
    return poll


def capture_extension(reader, row, recording_generation):
    length = reader.take('I')
    if not 6 + struct.calcsize('<IffB') <= length <= MAX_EXTENSION or length != len(reader.data) - reader.offset:
        raise ValueError('Invalid battle capture extension length')
    end = reader.offset + length
    weapons = {obj['id']: obj for obj in row['objects'] if obj['id'] >> 28 == 1}
    while reader.offset < end:
        kind, payload_length = reader.take('HI')
        if payload_length > end - reader.offset:
            raise ValueError('Invalid capture TLV length')
        payload = Reader(reader.data[reader.offset:reader.offset + payload_length])
        reader.offset += payload_length
        if kind in (SECTIONS.QUERY.id, SECTIONS.COMPACT_QUERY.id):
            if len(row['queries']) >= QUERY_LIMIT:
                raise ValueError('Invalid query payload length or count')
            if kind == SECTIONS.QUERY.id:
                if payload_length != SECTIONS.QUERY.size:
                    raise ValueError('Invalid query payload length or count')
                object_id, update, elapsed, query, value_type, source = payload.take('IQQHBB')
                args, raw = payload.take('5Q'), payload.take('Q')
            else:
                extra = payload_length - SECTIONS.COMPACT_QUERY.size
                if not 0 <= extra <= 40 or extra % 8:
                    raise ValueError('Invalid compact query argument length')
                object_id, elapsed, query, value_type, source, raw = payload.take('IQHBBQ')
                update = int(row['update'])
                args = [payload.take('Q') for _ in range(extra // 8)]
                if args and not args[-1]:
                    raise ValueError('Redundant compact query argument')
                args.extend([0] * (5 - len(args)))
            metadata = QUERY_SCHEMA.get(query) or ARCHIVE_QUERIES.get(query)
            if metadata is None or value_type != metadata[1] or source != 1:
                raise ValueError('Invalid query ID, value type, or source')
            if (value_type == 1 and raw > 1
                    or value_type == 2 and typed_query_value(raw, 'i32') % (1 << 64) != raw
                    or value_type == 4 and (raw > 0xffffffff or typed_query_value(raw, 'f32') is None)):
                raise ValueError('Invalid typed query value')
            if (query == 42 and (args[0] >= len(BUTTON_NAMES) or any(args[1:]))
                    or query in (43, 44) and any(args)
                    or query == 45 and (args[0] > 3 or any(args[1:]))):
                raise ValueError('Invalid effective input arguments')
            extra = {}
            if metadata[0] == 'mapper_decision':
                # Controller routing precedes the next battle sample. Use
                # the supplied raw counter, never the containing row's time.
                counter, index, npad, local, owner = args
                if (object_id != 0xffffffff or counter > 0xffffffff or index >= 8
                        or npad not in (*range(8), 32) or local > 0xffffffff
                        or owner > 1 << 14 or owner.bit_count() > 1
                        or raw > 255 or bool(raw & 2) != (local != 0xffffffff)):
                    raise ValueError('Invalid mapper decision')
                owners = ('Safety', 'GrabDodge', 'OptionRead', 'Trip', 'Fair', 'Trump', 'Ledge',
                          'AutoReact', 'Defense', 'Turbo', 'Posture', 'OutOfShield', 'Reflect',
                          'Counter', 'Spacing')
                flags = ('enabled', 'sampled', 'participant', 'training_passthrough',
                         'complete', 'admitted', 'posture_target', 'manual_tilt')
                extra.update(source='assistance', provenance='mapper_decision',
                             owner=owners[owner.bit_length() - 1] if owner else None,
                             flags={name: bool(raw & (1 << bit)) for bit, name in enumerate(flags)})
            elif metadata[0] == 'collision_layout':
                extra['layout'] = _collision_layout(object_id, args, raw)
            elif metadata[0] == 'collision_volume_error':
                if (not _volume_selector(*args[:3], object_id) or any(args[3:]) or raw not in VOLUME_ERRORS):
                    raise ValueError('Invalid collision volume failure')
                extra.update(volume_module=VOLUME_NAMES[args[0]], failure=VOLUME_ERRORS[raw])
            elif metadata[0] == 'defense_team':
                if object_id >> 28 != 0 or args[0] > 2 or any(args[1:]):
                    raise ValueError('Invalid defensive team module')
                extra['defense_module'] = VOLUME_NAMES[args[0]]
            elif metadata[0] in ('search_active', 'search_radius'):
                if (not _volume_selector(3, 0, args[0], object_id) or any(args[1:])
                        or metadata[0] == 'search_radius' and typed_query_value(raw, 'f32') <= 0):
                    raise ValueError('Invalid search selector')
            elif metadata[0] == 'contact_latched':
                if args[0] not in (1, 2, 4, 8, 16, 32, 64) or any(args[1:]):
                    raise ValueError('Invalid collision contact mask')
                extra['collision_kind'] = ('attack', 'hit', 'shield', 'reflector', 'absorber', 'search', 'grab')[args[0].bit_length() - 1]
            elif 506 <= query <= 538:
                if (args[0] >= 8 or args[1] > 1 or any(args[2:])
                        or metadata[0] == 'attack_shape' and raw > 2):
                    raise ValueError('Invalid attack property or slot')
            elif metadata[0] == 'ground_rhombus_component':
                if args[0] > 1 or args[1] > 3 or any(args[2:]):
                    raise ValueError('Invalid ground rhombus component')
            elif 708 <= query <= 713:
                if (args[0] >= 3 or not _volume_selector(args[0], args[1], 0, object_id)
                        or any(args[2:]) or query >= 711 and args[0] == 0):
                    raise ValueError('Invalid defensive scalar selector')
                extra['defense_module'] = VOLUME_NAMES[args[0]]
            elif 556 <= query <= 561:
                if object_id >> 28 != 0 or args[0] > 2 or args[1] >= 5 or any(args[2:]):
                    raise ValueError('Invalid defensive group')
                extra['defense_module'] = ('shield', 'reflector', 'absorber')[args[0]]
            elif 589 <= query <= 591 or 652 <= query <= 654:
                obj = weapons.get(object_id)
                status = args[2] if query >= 652 else None
                field = WEAPON_FIELDS.get((args[1], status, args[0]))
                if (not field or not obj or obj['kind'] != args[1] or field[0] != value_type
                        or status is not None and status != obj['status']
                        or any(args[3:] if status is not None else args[2:])):
                    raise ValueError('Invalid weapon work selector or source')
                extra.update(weapon=field[1], field_names=field[2])
            elif metadata[0] == 'transition_mask':
                start = args[0] - 0x1e000000
                width = min(64, len(TRANSITION_TERMS) - start)
                if (start not in (0, 64, 128) or args[1] != width or any(args[2:]) or raw >> width):
                    raise ValueError('Invalid native transition mask')
                extra['enabled_terms'] = [TRANSITION_TERMS[start + bit] for bit in range(width) if raw & (1 << bit)]
            elif metadata[0] == 'attack_command_source':
                if raw != object_id or args[2] > 1 or args[3] > 0xffffffff or (not args[2] and args[3]) or args[4]:
                    raise ValueError('Invalid ATTACK source or tick')
                extra['provenance'] = 'attack_command'
            elif metadata[0] == 'dead_range_component' and (args[0] > 3 or any(args[2:])):
                raise ValueError('Invalid camera dead range component')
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
                    **({'button_name': BUTTON_NAMES[args[0]]} if query == 42 else {})}
                   if 42 <= query <= 45 or 202 <= query <= 217 or 449 <= query <= 459 else {}),
                **extra,
            })
        elif kind == SECTIONS.CONTROLLER.id:
            if payload_length < SECTIONS.CONTROLLER.size or len(row['controllers']) >= SECTIONS.CONTROLLER.limit:
                raise ValueError('Invalid controller payload length or count')
            index, object_id, update, elapsed, flags = payload.take('iIQQB')
            if not 0 <= index < 8 or bool(flags & 8) != bool(flags & 2):
                raise ValueError('Invalid controller flags or mapped trigger availability')
            detached = bool(flags & 16)
            same_counter = bool(flags & 64)
            opening = bool(flags & 128)
            if same_counter and (not detached or not flags & 32 or row['global_counter'] is None
                                 or (not opening and elapsed < row['time_us'])):
                raise ValueError('Invalid mapper counter association')
            mapped_elapsed = payload.take('Q') if flags & 32 else None
            if opening and (not detached or not same_counter
                            or row['global_counter'] != 0 or row['update'] != '1'
                            or mapped_elapsed is None or mapped_elapsed > row['time_us']
                            or row['time_us'] - elapsed > 16000
                            or any(c['index'] == index for c in row['controllers'])):
                raise ValueError('Invalid opening mapper report')
            if (detached and (object_id or update or flags & 4 or not flags & 1)
                    or mapped_elapsed is not None and (not flags & 2 or mapped_elapsed < elapsed)):
                raise ValueError('Invalid detached controller provenance or timing')
            if payload_length != SECTIONS.CONTROLLER.size + 8 * bool(flags & 32) + 32 * (bool(flags & 1) + bool(flags & 2)):
                raise ValueError('Invalid controller state length')
            controller = {'index': index, 'object': object_id, 'update': str(update),
                          'time_us': str(elapsed), 'verified_current': bool(flags & 4),
                          'physical': None, 'mapped': None,
                          **({'mapped_time_us': str(mapped_elapsed) if mapped_elapsed is not None else None}
                             if detached or mapped_elapsed is not None else {}),
                          **({'provenance': 'local_mapper_packet', 'update': None,
                              'sample_association': 'unverified'} if detached else {})}
            if same_counter:
                controller.update(sample_association='same_counter', global_counter=row['global_counter'],
                                  counter_source=row['counter_source'])
            if opening:
                controller.update(before_first_sample=True, counter_source='raw')
            for bit, name in ((1, 'physical'), (2, 'mapped')):
                if flags & bit:
                    buttons, sticks, triggers = payload.take('Q'), payload.take('4f'), payload.take('2f')
                    controller[name] = {'buttons': hex(buttons), 'sticks': sticks,
                                        'triggers': triggers if name == 'physical' else None,
                                        'triggers_available': name == 'physical'}
            row['controllers'].append(controller)
        elif kind == SECTIONS.COVERAGE.id:
            if payload_length != SECTIONS.COVERAGE.size or row['capture_coverage'] is not None:
                raise ValueError('Invalid or duplicate capture coverage')
            scope, query_dropped, controller_dropped, unavailable = payload.take('4I')
            if scope & ~7:
                raise ValueError('Invalid capture coverage scope')
            row['capture_coverage'] = {'scope': scope, 'query_dropped': query_dropped,
                                       'controller_dropped': controller_dropped,
                                       'unavailable_queries': unavailable}
        elif kind == SECTIONS.LOSS.id:
            if payload_length != SECTIONS.LOSS.size or len(row['losses']) >= SECTIONS.LOSS.limit:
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
        elif kind == SECTIONS.GEOMETRY.id:
            if payload_length != SECTIONS.GEOMETRY.size or len(row['geometry']) >= GEOMETRY_LIMIT:
                raise ValueError('Invalid geometry payload length or count')
            object_id, update, elapsed, detail_kind, availability, source, reserved = payload.take('IQQ4B')
            args, node = payload.take('2Q'), payload.take('Q')
            values, integers, tail = payload.take('11f'), payload.take('4i'), payload.take('I')
            if (detail_kind not in range(1, 19) or availability not in (1, 2, 3, 4)
                    or (detail_kind >= 8 and (availability != 1 or any(integers)
                        or not _valid_volume(detail_kind, object_id, args, node, values)))
                    or (detail_kind == 7 and (args[0] >= 16 or args[1] or (availability == 1 and values[6] <= 0)
                        or any(values[7:]) or integers[0] not in range(65536)
                        or integers[1] not in range(256) or any(integers[2:])))
                    or (detail_kind == 6 and (args[0] or args[1] >= 64 or values[6] < 0
                        or any(values[7:]) or integers[0] not in range(4)
                        or integers[1] not in range(integers[0], 4) or any(integers[2:])))
                    or source != 1 or reserved or tail or any(not math.isfinite(v) for v in values)
                    or (detail_kind in (4, 5) and (any(args) or any(values) or any(integers[1:])
                        or (detail_kind == 4 and (integers[0] not in (0, 1) or (not integers[0] and node)))
                        or (detail_kind == 5 and (node or integers[0] not in range(4)))))
                    or (availability != 1 and (any(values) or any(integers) or node))):
                raise ValueError('Invalid geometry availability, source, or values')
            detail = {'object': object_id, 'update': str(update), 'time_us': str(elapsed),
                      'kind': {1: 'attack', 2: 'joint', 3: 'cliff', 4: 'grab_slot', 5: 'indexed_hurt_status', 6: 'hurtbox', 7: 'grab',
                               **VOLUME_KINDS}[detail_kind],
                      'availability': {1: 'available', 2: 'absent', 3: 'nonfinite', 4: 'invalid_lease'}[availability],
                      'source': 'bounded_indexed_native' if detail_kind >= 4 else 'already_read_native', 'args': [str(arg) for arg in args],
                      'coordinate_space': 'not_geometry' if detail_kind in (4, 5) else 'local' if detail_kind in (1, 6, 11, 16, 17, 18) else 'world',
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
                elif 13 <= detail_kind <= 15:
                    detail['values'] = {'group': args[0], 'part': args[1], 'basis': [values[:3], values[3:6], values[6:9]]}
                elif detail_kind >= 8:
                    shape = {'start': values[:3], 'end': values[3:6], 'radius': values[6],
                             'group': args[0], 'part': args[1]}
                    if node:
                        shape['joint'] = hex(node)
                    if detail_kind == 11:
                        detail['scope'] = 'Raw local search vectors. World position overrides are captured separately.'
                    if detail_kind <= 10 and values[7]:
                        radii = [values[6] * factor for factor in values[7:10]]
                        uniform = all(math.isclose(radius, radii[0], rel_tol=1e-5) for radius in radii)
                        shape.update(native_radius=values[6], axis_scale=values[7:10], axis_radii=radii,
                                     radius=radii[0] if uniform else None)
                    detail['values'] = shape
                elif detail_kind == 7:
                    detail['values'] = {'start': values[:3], 'end': values[3:6], 'radius': values[6],
                                        'bone': hex(node), 'target_status': integers[0],
                                        'situation_mask': integers[1], 'slot': args[0]}
                elif detail_kind == 6:
                    detail['values'] = {'start': values[:3], 'end': values[3:6], 'radius': values[6],
                                        'bone': hex(node), 'raw_status': integers[0],
                                        'effective_status': integers[1], 'group': args[0], 'part': args[1]}
                elif detail_kind == 4:
                    detail['values'] = {'active': bool(integers[0]), 'node': hex(node),
                                        'scope': 'Grab slot zero only; no radius or endpoints'}
                else:
                    detail['values'] = {'status': integers[0],
                                        'scope': 'Raw selectors zero/zero only; not individual hurtbox enumeration'}
            row['geometry'].append(detail)
        elif kind == SECTIONS.GEOMETRY_COVERAGE.id:
            if payload_length != SECTIONS.GEOMETRY_COVERAGE.size or row['geometry_coverage'] is not None:
                raise ValueError('Invalid or duplicate geometry coverage')
            dropped, deduplicated, unavailable = payload.take('3I')
            row['geometry_coverage'] = {'dropped': dropped, 'deduplicated': deduplicated, 'unavailable': unavailable,
                                        'scope': 'Local hurtbox and attack geometry, world grabs, local and world defensive and search volumes, and joint transforms where available. Brief events between observations may be missed.'}
        elif kind == 0x7001:
            if payload_length != struct.calcsize('<' + RECORDER_FORMAT) or row['recorder_metadata'] is not None:
                raise ValueError('Invalid or duplicate recorder metadata')
            game, recorder, abi, *counts = payload.take(RECORDER_FORMAT)
            row['recorder_metadata'] = dict(game_version=_version_label(game), recorder_version=_version_label(recorder),
                                            reader_abi=abi, critical_counts=dict(zip(CRITICAL_COUNTERS, counts)))
        elif kind == 0x7002:
            if payload_length != POLL_SIZE or len(row['synchronized_inputs']) >= POLL_LIMIT:
                raise ValueError('Invalid synchronized input length or count')
            # A later update transports these polls; do not relabel them with its counter or time.
            row['synchronized_inputs'].append(_synchronized_input(payload))
        elif kind == 0x7003:
            if payload_length != struct.calcsize('<IffB') or len(row['ground_contacts']) >= GROUND_LIMIT:
                raise ValueError('Invalid ground contact length or count')
            obj, x, y, passable = payload.take('IffB')
            if obj >> 28 or passable > 1 or any(c['object'] == obj for c in row['ground_contacts']):
                raise ValueError('Invalid or duplicate ground contact')
            row['ground_contacts'].append(dict(object=obj, x=x, y=y, passable=bool(passable)))
        elif kind == 0x7004:
            if payload_length != 11 or len(row['observation_issues']) >= 64:
                raise ValueError('Invalid observation issue length or count')
            obj, query, code, count = payload.take('IHBI')
            if query not in QUERY_SCHEMA or code not in ISSUE_REASONS or not count:
                raise ValueError('Invalid observation issue')
            row['observation_issues'].append(dict(object=obj, query=query, name=QUERY_SCHEMA[query][0],
                                                  reason=ISSUE_REASONS[code], count=count, update=row['update']))
        else:
            raise ValueError('Unknown capture TLV kind')
        if kind in (SECTIONS.QUERY.id, SECTIONS.CONTROLLER.id, SECTIONS.GEOMETRY.id) and not (kind == SECTIONS.CONTROLLER.id and flags & 16) and (str(update) != row['update'] or elapsed < row['time_us']):
            raise ValueError('Invalid capture observation provenance')
    # Standalone diagnostics and synchronized polls do not require legacy enrichment.
    if ((row['losses'] or row['recorder_metadata'] or row['synchronized_inputs'] or row['ground_contacts'])
            and not (row['queries'] or row['controllers'] or row['geometry'])
            and row['capture_coverage'] is None and row['geometry_coverage'] is None):
        return
    if row['capture_coverage'] is None:
        raise ValueError('Missing capture coverage')
    if row['geometry_coverage'] is None:
        raise ValueError('Missing geometry coverage')
    _link_collision_details(row)


def _link_collision_details(row):
    """Join only exact, same-sample native observations. Missing flags stay unknown."""
    properties = {}
    guards = {}
    for query in row['queries']:
        if 506 <= query['query'] <= 538:
            key = query['object'], query['arguments']['attack_slot'], query['arguments']['alternate']
            fields = properties.setdefault(key, {})
            name = query['name'].removeprefix('attack_')
            value = query['value']
            # A conflicting duplicate is not evidence for either value.
            fields[name] = value if fields.get(name, value) == value else None
        elif query['name'] == 'guard_joint':
            guards[query['object']] = hex(int(query['value']))

    joints = {}
    for detail in row['geometry']:
        if detail['kind'] == 'joint' and detail['values'] and detail['args'][1] == '1':
            joint = detail['values']
            key = detail['object'], joint['node'], tuple(joint['offset'])
            position = joint['position']
            joints[key] = position if joints.get(key, position) == position else None
    for detail in row['geometry']:
        if detail['kind'] == 'hurtbox' and detail['values']:
            part = detail['values']
            endpoints = {end: joints.get((detail['object'], part['bone'], tuple(part[end])))
                         for end in ('start', 'end')}
            if None not in endpoints.values():
                detail['world_endpoints'] = endpoints
        if detail['kind'] != 'attack' or not detail['values']:
            continue
        slot, alternate = map(int, detail['args'])
        key = detail['object'], slot, alternate
        fields = properties.get(key)
        if not fields:
            continue
        detail['properties'] = fields
        shape = fields.get('shape')
        if shape is None:
            continue
        detail['shape'] = ('sphere', 'aabb', 'capsule')[int(shape)]
        attack = detail['values']
        origin = detail['object'], attack['node']
        start = joints.get((*origin, tuple(attack['start'])))
        end = start if detail['shape'] == 'sphere' else joints.get((*origin, tuple(attack['end'])))
        if start is not None and end is not None:
            detail['world_endpoints'] = {'start': start, 'end': end}
    for obj, node in guards.items():
        origin = joints.get((obj, node, (0, 0, 0)))
        basis = [joints.get((obj, node, axis)) for axis in ((1, 0, 0), (0, 1, 0), (0, 0, 1))]
        if origin is not None and all(point is not None for point in basis):
            row.setdefault('guard_joints', []).append({
                'object': obj, 'node': node, 'world_origin': origin,
                'axis_lengths': [math.dist(origin, point) for point in basis],
                'source': 'joint_transform', 'collision_radius_verified': False})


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


def fighter(reader, slot, vocabulary):
    result = {'slot': slot, 'id': reader.take('I'), 'kind': reader.take('i'),
              'team': str(reader.take('Q')), 'status': reader.take('i'),
              'previous_status': reader.take('i'), 'situation': reader.take('i'),
              'motion': hex(reader.take('Q'))}
    result['combat_state_available'] = result['situation'] in (0, 1, 2, 3, 4, 6)
    result.update(zip(('frame', 'rate', 'x', 'y', 'facing', 'vx', 'vy', 'damage'), reader.take('8f')))
    flags, ground, transitions, options = reader.take('BBHH')
    if flags & ~31 or ground & ~15 or options & ~511:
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


_ACTIVE_VOLUME = {254: 'shield', 256: 'reflector', 258: 'absorber', 656: 'search'}


def _check_collision_slots(slots, recognized, totals):
    """Match observations within one update, including the owning object and slot."""
    for (obj, module, _, _), slot in slots.items():
        counts = totals[module]
        search = module == 'search'
        world = slot.get('search_world' if search else module)
        local = slot.get('search' if search else module + '_local')
        if not slot.get('active'):
            if world or local or module + '_axes' in slot:
                counts['inactive_geometry' if 'active' in slot else 'unmatched_geometry'] += 1
            continue
        counts['active'] += 1
        if (obj, module) not in recognized:
            counts['missing_layout'] += 1
        if not local:
            counts['missing_local'] += 1
        if not world:
            counts['missing_world'] += 1
        if not (local and world and (obj, module) in recognized):
            continue
        if search:
            if slot.get('radius') != local['radius']:
                counts['search_radius_missing_or_inconsistent'] += 1
                continue
        else:
            axes = slot.get(module + '_axes')
            scale = world.get('axis_scale')
            if not axes or not scale or any(
                    not math.isclose(math.hypot(*axis), length, rel_tol=1e-4)
                    for axis, length in zip(axes['basis'], scale)):
                counts['axes_missing_or_inconsistent'] += 1
                continue
        counts['matched'] += 1


def native_state_report(records, quality, coverage):
    """Inventory recorded evidence; presence and consistency are not native ABI proof."""
    baseline = {
        'identity': ('kind', 'team'),
        'status': ('status', 'previous_status', 'situation'),
        'motion': ('motion', 'frame', 'rate'),
        'position': ('x', 'y', 'facing'),
        'velocity': ('vx', 'vy'),
        'damage': ('damage',),
        'stop': ('stopped', 'damage_stop'),
        'capture': ('captured', 'capture_links'),
        'transitions': ('transitions',),
        'ground_contact': ('ground_contact',),
        'shield': ('shield',),
        'jumps': ('jumps',),
        'hit_status': ('hit_status',),
        'hitstop': ('hitstop',),
        'reaction': ('reaction',),
        'shield_stun': ('shield_stun',),
        'stocks': ('stocks',),
        'battle_context': ('battle',),
    }
    capabilities = []
    entries = [fighter for row in records for fighter in row['fighters']]
    fighters = [fighter for fighter in entries if fighter['combat_state_available']]
    for name, fields in baseline.items():
        candidates = entries if name == 'stocks' else fighters
        observed = [fighter for fighter in candidates if all(field in fighter for field in fields)]
        capabilities.append({'id': 'fighter.' + name, 'status': 'observed' if observed else 'not_observed',
                             'observations': len(observed),
                             'objects': sorted({fighter['id'] for fighter in observed}),
                             'validation': 'untested'})
    queries = {}
    geometry = {}
    layouts = {}
    grabs = dict(active=0, suppressed=0, matched=0, missing_geometry=0, unmatched_geometry=0,
                 mismatched_metadata=0, read_errors={})
    collisions = {name: dict(active=0, matched=0, missing_layout=0, missing_local=0,
                             missing_world=0, inactive_geometry=0, unmatched_geometry=0,
                             **({'search_radius_missing_or_inconsistent': 0} if name == 'search'
                                else {'axes_missing_or_inconsistent': 0}))
                  for name in VOLUME_NAMES}
    for row in records:
        slots = {}
        grab_slots = {}
        recognized = set()
        for query in row['queries']:
            if query['name'] == 'grab_slot_state':
                flags = int(query['raw_value'])
                if flags & 2:
                    grabs['suppressed'] += 1
                elif flags & 1:
                    grabs['active'] += 1
                    grab_slots[query['object'], query['args'][0]] = tuple(map(int, query['args'][1:4]))
            elif query['name'] == 'grab_read_error':
                failure = VOLUME_ERRORS.get(int(query['raw_value']), 'unknown')
                errors = grabs['read_errors']
                errors[failure] = errors.get(failure, 0) + 1
                geometry.setdefault('grab', {'observations': 0, 'unavailable': 0})['unavailable'] += 1
            if 'layout' in query:
                key = (*query['args'], query['raw_value'])
                layouts.setdefault(key, query['layout'])
                if query['layout']['stage'] == 'recognized':
                    recognized.add((query['object'], query['layout']['module']))
            if query['query'] in _ACTIVE_VOLUME or query['query'] == 707:
                module = _ACTIVE_VOLUME.get(query['query'], 'search')
                group, part = ('0', query['args'][0]) if module == 'search' else query['args'][:2]
                slot = slots.setdefault((query['object'], module, group, part), {})
                slot['radius' if query['query'] == 707 else 'active'] = query['value']
            failed = query.get('volume_module')
            if 'layout' in query and query['layout']['stage'] == 'guard_or_capacity_mismatch':
                failed = query['layout']['module']
            if failed:
                kind = 'search_world' if failed == 'search' else failed
                entry = geometry.setdefault(kind, {'observations': 0, 'unavailable': 0})
                entry['unavailable'] += 1
            entry = queries.setdefault(query['query'], {'observations': 0, 'objects': set()})
            entry['observations'] += 1
            entry['objects'].add(query['object'])
        for detail in row['geometry']:
            if detail['kind'] == 'grab' and detail['availability'] == 'available':
                expected = grab_slots.pop((detail['object'], detail['args'][0]), None)
                values = detail['values']
                if expected is None:
                    grabs['unmatched_geometry'] += 1
                elif expected != (values['target_status'], values['situation_mask'], int(values['bone'], 16)):
                    grabs['mismatched_metadata'] += 1
                else:
                    grabs['matched'] += 1
            if detail['kind'] in VOLUME_KINDS.values():
                module = detail['kind'].split('_', 1)[0]
                key = (detail['object'], module, *detail['args'])
                slots.setdefault(key, {})[detail['kind']] = detail['values']
            entry = geometry.setdefault(detail['kind'], {'observations': 0, 'unavailable': 0})
            entry['observations'] += int(detail['availability'] == 'available')
            entry['unavailable'] += int(detail['availability'] != 'available')
        grabs['missing_geometry'] += len(grab_slots)
        _check_collision_slots(slots, recognized, collisions)
    for query, metadata in QUERY_SCHEMA.items():
        entry = queries.get(query, {'observations': 0, 'objects': set()})
        capabilities.append({'id': 'query.' + metadata[0], 'query': query,
                             'status': 'observed' if entry['observations'] else 'not_observed',
                             'observations': entry['observations'], 'objects': sorted(entry['objects']),
                             'validation': 'untested'})
    for kind in ('attack', 'joint', 'cliff', 'grab_slot', 'indexed_hurt_status', 'hurtbox', 'grab', *VOLUME_KINDS.values()):
        entry = geometry.get(kind, {'observations': 0, 'unavailable': 0})
        capabilities.append({'id': 'geometry.' + kind, **entry,
                             'status': 'observed' if entry['observations'] else
                                       'unavailable' if entry['unavailable'] else 'not_observed',
                             'validation': 'untested'})
    projectile_flags = 0
    for row in records:
        masks = {obj['id']: obj['active_attacks'] for obj in row.get('objects', ())}
        for detail in row['geometry']:
            if detail['kind'] != 'attack' or detail['object'] not in masks or detail['args'][1] != '0':
                continue
            slot = int(detail['args'][0])
            if (slot < 8 and masks[detail['object']] & (1 << slot)
                    and all(isinstance(detail.get('properties', {}).get(name), bool)
                            for name in ('reflectable', 'absorbable', 'direct'))):
                projectile_flags += 1
    for name, observations in (
            ('projectile_capability_flags', projectile_flags),
            ('shield_joint_transform', sum(len(row.get('guard_joints', ())) for row in records))):
        capabilities.append({'id': name, 'status': 'observed' if observations else 'not_observed',
                             'observations': observations, 'validation': 'untested'})
    for name in ('hurtbox_geometry', 'grab_geometry_and_target_filters', 'shield_volumes',
                 'reflector_volumes', 'absorber_volumes', 'search_volumes',
                 'complete_object_enumeration', 'fighter_resource_catalog', 'stage_mesh', 'menu_state'):
        geometry_kind = {'hurtbox_geometry': 'hurtbox', 'grab_geometry_and_target_filters': 'grab'}.get(name)
        if name.endswith('_volumes'):
            geometry_kind = 'search_world' if name == 'search_volumes' else name.removesuffix('_volumes')
        observed = geometry.get(geometry_kind, {}).get('observations', 0)
        unavailable = geometry.get(geometry_kind, {}).get('unavailable', 0)
        capabilities.append({'id': name, 'status': 'observed' if observed else
                             'unavailable' if unavailable else 'unsupported',
                             'observations': observed, 'unavailable': unavailable,
                             'validation': 'untested'})

    failures = []
    checks = {'damage_change': 0, 'status_change': 0, 'ground_air_change': 0,
              'shield_change': 0, 'jump_count_change': 0, 'attack_mask_change': 0,
              'capture_change': 0}
    comparisons = {'damage_change': 'damage', 'status_change': 'status',
                   'ground_air_change': 'situation', 'shield_change': 'shield',
                   'jump_count_change': 'jumps', 'capture_change': 'captured'}
    previous = {}
    for row in records:
        current = {}
        for fighter in row['fighters']:
            identity = fighter['id']
            if not fighter['combat_state_available']:
                continue
            current[identity] = fighter
            problems = []
            if fighter['damage'] < 0:
                problems.append('negative_damage')
            if 'shield' in fighter:
                health, maximum = fighter['shield']
                if health < 0 or maximum <= 0:
                    problems.append('invalid_shield')
            if 'jumps' in fighter:
                used, maximum = fighter['jumps']
                if not 0 <= used <= maximum or maximum <= 0:
                    problems.append('invalid_jumps')
            if 'hit_status' in fighter and fighter['hit_status'] not in range(4):
                problems.append('invalid_hit_status')
            if fighter['damage_stop'] and not fighter['stopped']:
                problems.append('damage_stop_without_stop')
            if fighter['captured'] != any(fighter['capture_links']):
                problems.append('capture_link_mismatch')
            for problem in problems:
                if len(failures) < 100:
                    failures.append({'check': problem, 'object': identity, 'update': row['update']})
            before = previous.get(identity)
            # No transition claim across missing actors, gaps, or explicit losses.
            if (before is not None and not int(row['update_gap'])
                    and not any(loss['reason'] != 6 for loss in row['losses'])
                    and 0 < row['interval_us'] < 250_000):
                for check, field in comparisons.items():
                    if field in before and field in fighter and before[field] != fighter[field]:
                        checks[check] += 1
                if 'battle' in before and 'battle' in fighter:
                    checks['attack_mask_change'] += int(before['battle']['active_attacks'] !=
                                                       fighter['battle']['active_attacks'])
        previous = current
    blockers = []
    if quality.get('observation_coverage_complete') != 'true':
        blockers.append('incomplete_capture_coverage')
    for field in ('unresolved_roster_entries', 'missing_fighter_observations', 'unavailable_queries',
                  'geometry_unavailable', 'query_dropped', 'geometry_dropped', 'controller_dropped',
                  'omitted_controllers', 'missing_counter_records', 'raw_counter_records'):
        if int(quality.get(field, coverage.get(field, 0))):
            blockers.append(field)
    if grabs['read_errors'] or grabs['missing_geometry'] or grabs['mismatched_metadata'] or grabs['unmatched_geometry']:
        blockers.append('incomplete_grab_capture')
    if any(c['active'] != c['matched'] or c['inactive_geometry'] or c['unmatched_geometry']
           for c in collisions.values()):
        blockers.append('incomplete_collision_capture')
    hurtbox_fighters = {}
    previous_hurtboxes = {}
    for row in records:
        kinds = {fighter['id']: fighter['kind'] for fighter in row['fighters']}
        for detail in row['geometry']:
            if detail['kind'] != 'hurtbox' or detail['availability'] != 'available':
                continue
            kind = kinds.get(detail['object'])
            if kind is None:
                continue
            entry = hurtbox_fighters.setdefault(kind, {'fighter_kind': kind, 'capsules': 0,
                'parts': set(), 'raw_statuses': set(), 'effective_statuses': set(),
                'consecutive_status_changes': 0, 'validation': 'observed_not_certified'})
            value = detail['values']
            entry['capsules'] += 1
            entry['parts'].add(value['part'])
            entry['raw_statuses'].add(value['raw_status'])
            entry['effective_statuses'].add(value['effective_status'])
            key = (detail['object'], value['group'], value['part'])
            current = (int(row['update']), value['raw_status'], value['effective_status'])
            previous = previous_hurtboxes.get(key)
            if previous and current[0] == previous[0] + 1 and current[1:] != previous[1:]:
                entry['consecutive_status_changes'] += 1
            previous_hurtboxes[key] = current
    hurtbox_validation = []
    for kind in sorted(hurtbox_fighters):
        entry = hurtbox_fighters[kind]
        for field in ('parts', 'raw_statuses', 'effective_statuses'):
            entry[field] = sorted(entry[field])
        hurtbox_validation.append(entry)
    return {'schema_version': 1, 'scope': 'recorded native battle observations',
            'hurtbox_fighters': hurtbox_validation,
            'hurtbox_validation_complete': False,
            'native_correctness': 'unverified', 'capabilities': capabilities,
            'collision_layouts': list(layouts.values()),
            'collision_slots': collisions,
            'grab_slots': grabs,
            'consistency': {'status': 'failed' if failures else 'passed' if fighters else 'not_observed',
                            'failures': failures, 'failure_limit': 100},
            'scenarios': [{'id': name, 'status': 'observed_transition' if count else 'not_exercised',
                           'transitions': count, 'validation': 'requires_controlled_live_evidence'}
                          for name, count in checks.items()],
            'blockers': blockers,
            'limitations': ['Recorded presence does not verify native layout or semantics.',
                            'Conditional fields may be absent because their state was never exercised.',
                            'Scenario transitions are sampled evidence, not automated test passes.',
                            'Unsupported capabilities require verified native readers before testing.']}


def _expand_packed_body(data):
    """Decode the recorder's v10 body within the validated logical size."""
    limit = struct.unpack_from('<Q', data, 16)[0]
    length = struct.unpack_from('<Q', data, 48)[0]
    if not len(data) < length <= limit <= MAX_BYTES:
        raise ValueError('Invalid packed game log length')
    raw = bytearray(data[:256])
    pos = 256
    while pos < len(data):
        tag = data[pos]
        pos += 1
        if tag < 128:
            size = tag + 1
            if pos + size > len(data) or len(raw) + size > length:
                raise ValueError('Invalid packed battle literal')
            raw.extend(data[pos:pos + size])
            pos += size
        else:
            size = (tag & 127) + 4
            if pos + 2 > len(data) or len(raw) + size > length:
                raise ValueError('Invalid packed battle copy')
            distance = data[pos] | (data[pos + 1] << 8)
            pos += 2
            if distance == 0 or distance > len(raw) - 256:
                raise ValueError('Invalid packed battle distance')
            start = len(raw) - distance
            block = raw[start:start + size]
            if distance < size:
                block = (block * ((size + distance - 1) // distance))[:size]
            raw.extend(block)
    if len(raw) != length:
        raise ValueError('Incomplete packed game log')
    return bytes(raw)


RESERVE_QUERIES = range(479, 492)  # fields::RESERVE


def deferred_status_work(row):
    """Identify native transition callbacks without assigning later work to them."""
    changing, targets, work = set(), {}, set()
    for query in row['queries']:
        if query['update'] != row['update'] or query['source'] != 'native':
            continue
        obj = query['object']
        if query['name'] == 'status_changing' and query['value'] is True:
            changing.add(obj)
        elif query['name'] == 'next_status_kind' and query['value'] >= 0:
            targets[obj] = query['value']
        elif query['query'] in RESERVE_QUERIES:
            work.add(obj)
    return [{'object': f['id'], 'status': f['status'], 'next_status': targets[f['id']]}
            for f in row['fighters']
            if f['id'] in changing and f['id'] in targets and f['id'] not in work]


def _fighter_event(index, elapsed, fighter, kind, text):
    return {'index': index, 'time_us': elapsed, 'type': kind, 'fighter': fighter['id'],
            'text': f"{fighter['name']} · {text}"}


def _gameplay_evidence(row):
    facts = {}
    bounds = {}
    terms = {}
    for query in row['queries']:
        obj, name, value = query['object'], query['name'], query['value']
        if name == 'dead_range_component':
            component, sequence = map(int, query['args'][:2])
            vector = bounds.setdefault((obj, sequence), {})
            if vector.setdefault(component, value) != value:
                vector[component] = None
        elif name == 'transition_mask':
            first = int(query['args'][0]) - 0x1e000000
            terms.setdefault(obj, {})[first] = query['enabled_terms']
        elif name in ('training_mode', 'native_mode_initialized', 'native_mode_word', 'fighter_is_cpu',
                      'status_changing', 'continuous_up_special_disabled', 'time_limit_enabled') or 89 <= query['query'] <= 158:
            fields = facts.setdefault(obj, {})
            if fields.setdefault(name, value) != value:
                fields[name] = None
    row['stage_observations'] = dict(
        camera_dead_ranges=[dict(source=obj, sequence=seq, components=[vector[i] for i in range(4)])
                            for (obj, seq), vector in bounds.items() if len(vector) == 4 and None not in vector.values()],
        ledges=[dict(object=g['object'], position=g['values']['position']) for g in row['geometry']
                if g['kind'] == 'cliff' and g['values']],
        platform_contacts=[c for c in row['ground_contacts'] if c['passable']])
    world = facts.get(0xffffffff, {})
    mode = int(world.get('native_mode_word') or 0) if world.get('native_mode_initialized') else None
    cpus = [facts.get(f['id'], {}).get('fighter_is_cpu') for f in row['fighters']]
    routed = any(p['object'] in facts and facts[p['object']].get('fighter_is_cpu') is False
                 for p in row['synchronized_inputs'])
    complete = len(cpus) == len(row['roster']) and None not in cpus
    category = 'battle' if world.get('training_mode') is False else 'unknown'
    if world.get('training_mode') is True:
        category = 'training'
    elif mode == 0x07020000 and not routed:
        category = 'spectating'
    elif (mode in (0x07010100, 0x07010101, 0x07010102) and complete and True in cpus and False in cpus
          and routed and world.get('time_limit_enabled') is False):
        category = 'matchmaking_warmup_candidate'
    elif (mode == 0x07010200 and complete and len(cpus) >= 2 and not any(cpus)
          and row['synchronized_inputs'] and not routed):
        category = 'spectating_candidate'
    row['match_class'] = category
    for fighter in row['fighters']:
        obj = fighter['id']
        fields = facts.get(obj, {})
        masks = terms.get(obj, {})
        enabled = [term for start in sorted(masks) for term in masks[start]]
        jumps = fighter.get('jumps')
        fighter['resources'] = {k: v for k, v in fields.items() if k not in
                                ('fighter_is_cpu', 'status_changing', 'continuous_up_special_disabled')}
        fighter['action_state'] = dict(stopped=fighter['stopped'], changing=fields.get('status_changing'),
                                       cancel_enabled=fighter.get('battle', {}).get('cancel_enabled'),
                                       enabled_terms=enabled, complete_masks=len(masks) == 3)
        fighter['recovery'] = dict(jumps_remaining=jumps[1] - jumps[0] if jumps and 0 <= jumps[0] <= jumps[1] else None,
                                   up_special_term='cont_special_hi' in enabled if 64 in masks else None,
                                   continuous_up_special_disabled=fields.get('continuous_up_special_disabled'),
                                   air_dodge_term='cont_escape_air' in enabled if 0 in masks else None)


def _combat_evidence(row):
    """Keep current contact samples separate from status latches and victim attribution."""
    fighters = {f['id']: f for f in row['fighters']}
    facts = {}
    signals = {}
    for f in fighters.values():
        if f['combat_state_available'] and 'battle' in f:
            signals[f['id'], 'hit'] = {'battle': f['battle']['infliction_hit']}
    for q in row['queries']:
        if q['source'] != 'native' or q['update'] != row['update']:
            continue
        obj, name, value = q['object'], q['name'], q['value']
        if name in ('attack_infliction_now', 'attack_contact_mask'):
            for bit, kind in ((2, 'hit'), (4, 'shield')):
                if name == 'attack_infliction_now':
                    if q['args'] != [str(bit), '0', '0', '0', '0']:
                        continue
                    active = value
                else:
                    if value < 0 or any(int(arg) for arg in q['args']):
                        continue
                    active = bool(value & bit)
                evidence = signals.setdefault((obj, kind), {})
                if evidence.setdefault(name, active) != active:
                    evidence[name] = None
        elif name in ('weapon_founder', 'weapon_link_owner', 'reflected', 'reflection_count',
                      'reflection_object_id', 'team_owner_id', 'attacker_entry'):
            fields = facts.setdefault(obj, {})
            if fields.setdefault(name, value) != value:
                fields[name] = None
    owners = {}
    for obj in row['objects']:
        fields = facts.get(obj['id'], {})
        owner = int(obj['owner'])
        conflict = fields.get('team_owner_id', obj['owner']) != obj['owner']
        fighter = fighters.get(owner) if not conflict and owner >> 28 == 0 else None
        owners[obj['id']] = dict(object=obj['id'], raw_owner=obj['owner'],
                                  owner_fighter=owner if fighter else None,
                                  owner_entry=fighter.get('battle', {}).get('entry') if fighter else None,
                                  owner_conflict=conflict, **fields)
    row['projectile_ownership'] = list(owners.values())
    row['contacts'] = []
    for (obj, kind), evidence in signals.items():
        if (obj not in owners and not fighters.get(obj, {}).get('combat_state_available')
                or set(evidence.values()) == {False}):
            continue
        row['contacts'].append(dict(object=obj, kind=kind, evidence=evidence,
                                    status='observed' if all(evidence.values()) else 'conflicting',
                                    owner_fighter=owners.get(obj, {}).get('owner_fighter'), target=None))
    return {obj: fields['attacker_entry'] for obj, fields in facts.items()
            if obj in fighters and fields.get('attacker_entry') in range(8)}


def _quality_report(header, quality, coverage, losses, validation, flags, reason):
    """Non-additive diagnostics. Auxiliary gaps do not imply a lost callback."""
    critical, optional = {}, {}
    for key in ('omitted_callbacks', 'gaps', 'full_drops', 'missing_fighters', 'omitted_controllers',
                'global_counter_skipped', 'missing_counter_records', 'raw_counter_records',
                'stale_observations', 'duplicate_update_ids', 'out_of_order_observations',
                'unresolved_roster_entries', 'missing_roster_observations',
                'missing_stage_observations', 'update_holes', 'missing_fighter_observations',
                'controller_dropped', 'loss_details_incomplete', *CRITICAL_COUNTERS):
        count = int(header.get(key, quality.get(key, coverage.get(key, 0))))
        if count:
            critical[key] = count
    for key in ('omitted_queries', 'omitted_unavailable_queries', 'query_dropped', 'unavailable_queries',
                'geometry_dropped', 'geometry_unavailable', 'deferred_status_work', 'contact_conflicts',
                'unresolved_projectile_owners', 'unresolved_input_routes'):
        if coverage[key]:
            optional[key] = coverage[key]
    if int(quality.get('incomplete_fighter_states', 0)):
        optional['incomplete_fighter_states'] = int(quality['incomplete_fighter_states'])
    for key in ('incomplete_collision_capture', 'incomplete_grab_capture'):
        if key in validation['blockers']:
            optional[key] = 1
    if validation['consistency']['failures']:
        critical['state_consistency_failures'] = len(validation['consistency']['failures'])
    for condition, key in ((not header['count'], 'empty_recording'), ('stale_observations' not in quality, 'missing_quality'),
                           (flags & 8, 'buffer_full'), (flags & 4, 'header_flag_0x04'),
                           (reason != 6 and header['first_update'] > 1, 'starts_after_first_update'),
                           (reason not in (1, 6), 'end_not_confirmed')):
        if condition:
            critical[key] = 1
    reasons = []
    for code, name in LOSS_REASONS.items():
        matching = [loss for loss in losses if loss['reason'] == code]
        if not matching and not header['loss_reasons'] & (1 << (code - 1)):
            continue
        severity = 'optional' if code == 6 else 'critical'
        reasons.append(dict(reason=code, name=name, severity=severity, details=len(matching),
                            domains=sorted({loss['domain'] for loss in matching}),
                            first_update=next((loss['from_update'] for loss in matching if loss['from_update']), None)))
        (optional if code == 6 else critical)['loss_' + name.lower().replace(' ', '_')] = len(matching) or 1
    return dict(critical_failures=critical, optional_failures=optional, loss_reasons=reasons,
                status='critical' if critical else 'optional' if optional else 'no_reported_failures',
                scope='Part observations only; overlapping counters must not be summed. Replay is unverified.')


def decode(data, vocabulary=None):
    if not 12 <= len(data) <= MAX_BYTES or data[:8] != b'KBRYREC\0':
        raise ValueError('Expected a KBRYREC game log (256 bytes to 24 MiB)')
    version, header_size = struct.unpack_from('<HH', data, 8)
    if version not in (9, 10) or header_size != 256:
        raise ValueError(f'Unsupported game log version/header: received v{version}/{header_size}; '
                         'this decoder requires v9/256 or v10/256. Use a matching mod build.')
    if len(data) < 256 or data[12] != 1:
        raise ValueError('Unsupported game log version, header, or time unit')
    recording_hash = hashlib.sha256(data).hexdigest()
    if version == 10:
        data = _expand_packed_body(data)
    flags, reason = data[13:15]
    result_present = bool(flags & 16)
    if (flags & ~127 or reason not in REASONS or data[15] & ~127
            or data[121] & ~15 or (data[120] and not result_present)
            or (result_present and not data[120])):
        raise ValueError('Unknown battle header flags or reserved bytes')
    fields = struct.unpack_from('<13Q', data, 16)
    names = ('payload_limit', 'record_limit', 'generation', 'count', 'byte_length', 'omitted_callbacks',
             'gaps', 'gap_us', 'first_update', 'last_update', 'duration_us', 'full_drops', 'missing_fighters')
    header = dict(zip(names, fields))
    omissions = struct.unpack_from('<3H', data, 122)
    if flags & 32 and 65535 not in omissions:
        raise ValueError('Invalid capture omission saturation flag')
    header.update(zip(('omitted_queries', 'omitted_controllers', 'omitted_unavailable_queries'), omissions))
    header.update(loss_reasons=data[15], loss_domains=data[121], loss_details_incomplete=bool(flags & 64))
    quality_fields = struct.unpack_from('<16Q', data, 128)
    if (quality_fields[0] not in (0, 1)
            or (quality_fields[-1] and (quality_fields[-1] >> 32 != 1 or reason not in (1, 2, 5)))
            or (not quality_fields[0] and any(quality_fields))):
        raise ValueError('Invalid recorder quality availability or reserved field')
    if quality_fields[0]:
        if tuple(min(value, 65535) for value in quality_fields[11:14]) != tuple(omissions):
            raise ValueError('Recorder omission counters do not match header')
        header.update(zip(('omitted_queries', 'omitted_controllers', 'omitted_unavailable_queries'), quality_fields[11:14]))
    if header['byte_length'] != len(data) or not len(data) <= header['payload_limit'] <= MAX_BYTES:
        raise ValueError('Game log byte length or payload limit mismatch')
    if not 0 <= header['count'] <= min(header['record_limit'], (len(data) - 256) // 41) or header['duration_us'] > 2**53 - 1:
        raise ValueError('Game log record count or duration exceeds supported limits')
    records, events, previous = [], [], {}
    observed_stocks = {}
    offset, last_time, last_update, retained_time = 256, -1, -1, -1
    for index in range(header['count']):
        if offset + 4 > len(data):
            raise ValueError('Missing battle record')
        length = struct.unpack_from('<I', data, offset)[0]
        if length < 41 or offset + length > len(data):
            raise ValueError('Invalid battle record length')
        reader = Reader(memoryview(data)[offset:offset + length])
        reader.take('I')
        generation, update, elapsed, local, options, roster_mask, fighter_mask = reader.take('QQQIBHH')
        tick = reader.take('I')
        if options & 48 == 48:
            raise ValueError('Conflicting counter provenance')
        if not options & 48 and tick:
            raise ValueError('Unavailable global counter must be zero')
        if generation != header['generation'] or update <= last_update or elapsed < retained_time or elapsed > header['duration_us'] or options & ~63:
            raise ValueError('Invalid battle record ordering, generation, or options')
        if fighter_mask & ~roster_mask:
            raise ValueError('Observed fighter is outside the roster')
        row = {'index': index, 'update': str(update), 'time_us': elapsed, 'local': local,
               'global_counter': tick if options & 48 else None,
               'counter_source': 'validated' if options & 16 else 'raw' if options & 32 else 'unavailable',
               'interval_us': elapsed - last_time if index else None,
               'update_gap': str(update - last_update - 1) if index else '0',
               'stage': reader.take('i') if options & 1 else None, 'roster': [], 'fighters': [], 'objects': [],
               'recorder_metadata': None, 'synchronized_inputs': [], 'ground_contacts': [], 'observation_issues': [],
               'queries': [], 'controllers': [], 'capture_coverage': None, 'losses': [], 'geometry': [], 'geometry_coverage': None}
        for slot in range(16):
            if roster_mask & (1 << slot):
                row['roster'].append({'slot': slot, 'id': reader.take('I')})
        for slot in range(16):
            if fighter_mask & (1 << slot):
                observed = fighter(reader, slot, vocabulary or {})
                if observed['id'] != next(item['id'] for item in row['roster'] if item['slot'] == slot):
                    raise ValueError('Fighter identity does not match roster slot')
                row['fighters'].append(observed)
        if options & 2:
            controller, input_flags = reader.take('IB')
            if controller >= 8 or input_flags & ~3:
                raise ValueError('Invalid controller identity or flags')
            row['input'] = {'controller': controller}
            for bit, name in ((1, 'physical'), (2, 'mapped')):
                if input_flags & bit:
                    row['input'][name] = {'buttons': hex(reader.take('Q')), 'sticks': reader.take('4f'), 'triggers': reader.take('2f')}
        if options & 4:
            count = reader.take('I')
            if not 1 <= count <= (len(data) - 256) // 42:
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
            capture_extension(reader, row, generation)
        row['deferred_status_work'] = deferred_status_work(row)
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
        _gameplay_evidence(row)
        attacker_entries = _combat_evidence(row)
        for contact in row['contacts']:
            if contact['status'] != 'observed':
                continue
            if set(contact['evidence']) == {'battle'}:
                # Legacy snapshots can repeat a positive flag. Emit only a witnessed rising edge.
                old = previous.get(contact['object'])
                actor = current[contact['object']]
                if (not old or not old['combat_state_available'] or old['kind'] != actor['kind']
                        or old['slot'] != actor['slot'] or old.get('battle', {}).get('infliction_hit') is not False
                        or elapsed - last_time >= 250_000 or update != last_update + 1):
                    continue
            events.append(dict(index=index, time_us=elapsed, type=contact['kind'], contact=contact,
                               text=f"Object {contact['object']} · {contact['kind']} contact (target unknown)"))
        if index and (elapsed - last_time >= 250_000 or update > last_update + 1):
            observed_stocks.clear()
            events.append({'index': index, 'time_us': elapsed, 'type': 'gap', 'text': 'Observation gap or omitted callbacks; no movement or hit attribution inferred'})
        elif index:
            old_objects = {obj['id']: obj for obj in records[-1]['objects']}
            for obj in row['objects']:
                prior_object = old_objects.get(obj['id'])
                if (prior_object and prior_object['kind'] == obj['kind']
                        and prior_object['owner'] != obj['owner']):
                    events.append(dict(index=index, time_us=elapsed, type='ownership', object=obj['id'],
                                       before=prior_object['owner'], after=obj['owner'],
                                       text=f"Object {obj['id']} · sampled owner {prior_object['owner']} → {obj['owner']}"))
            for identity, f in current.items():
                old = previous.get(identity)
                if not old or (old['slot'], old['kind']) != (f['slot'], f['kind']):
                    continue
                if f['status'] != old['status']:
                    events.append(_fighter_event(index, elapsed, f, 'status', f"{old['status_name']} → {f['status_name']}"))
                if f['combat_state_available'] and old['combat_state_available'] and f['damage'] > old['damage'] + 0.01:
                    text = f"Damage +{f['damage'] - old['damage']:.1f}% → {f['damage']:.1f}% (attacker unknown)"
                    event = _fighter_event(index, elapsed, f, 'damage', text)
                    if identity in attacker_entries:
                        event['reported_attacker_entry'] = attacker_entries[identity]
                    events.append(event)
                prior = observed_stocks.get((identity, f['slot'], f['kind']))
                if 'stocks' in f and prior is not None and int(f['stocks']) < int(prior[0]):
                    event = _fighter_event(index, elapsed, f, 'stock', f"Stock count {prior[0]} → {f['stocks']}")
                    event.update(before=prior[0], after=f['stocks'], lost=str(int(prior[0]) - int(f['stocks'])),
                                 from_update=prior[1], to_update=row['update'], from_index=prior[2], attacker=None)
                    events.append(event)
        # Keep the last observed count only across consecutive identity-only
        # samples. Report the new count when first observed, never backdate it.
        observed_stocks = {
            key: (f['stocks'], row['update'], index) if 'stocks' in f else observed_stocks.get(key)
            for f in current.values()
            if 'stocks' in f or not f['combat_state_available']
            for key in [(f['id'], f['slot'], f['kind'])]
        }
        row['captured_state_sha256'] = captured_state_checksum(row)
        records.append(row)
        previous, last_time, last_update = current, elapsed, update
        offset += length
    if offset != len(data) or (records and (int(records[0]['update']) != header['first_update'] or last_update != header['last_update'] or retained_time != header['duration_us'])):
        raise ValueError('Game log header does not match records')
    losses = [loss for row in records for loss in row['losses']]
    located_reasons = sum({1 << (loss['reason'] - 1) for loss in losses})
    unlocated_reasons = header.get('loss_reasons', 0) & ~located_reasons & ~(1 << 5)
    def loss_obscures(event):
        if event['type'] not in ('damage', 'stock', 'ownership') and not (
                event['type'] == 'hit' and set(event['contact']['evidence']) == {'battle'}):
            return False
        if flags & 64 or unlocated_reasons:
            return True
        row = records[event['index']]
        before = records[event.get('from_index', event['index'] - 1)]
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
    required = ({(42, str(button)) for button in range(len(BUTTON_NAMES))}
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
        'unresolved_projectile_owners': sum(obj['owner_fighter'] is None for row in records
                                            for obj in row['projectile_ownership']),
        'contact_conflicts': sum(c['status'] == 'conflicting' for row in records for c in row['contacts']),
        'hit_observations': sum(c['status'] == 'observed' and c['kind'] == 'hit'
                                for row in records for c in row['contacts']),
        'shield_observations': sum(c['status'] == 'observed' and c['kind'] == 'shield'
                                   for row in records for c in row['contacts']),
        'stock_loss_observations': sum(e['type'] == 'stock' for e in events),
        'owner_change_observations': sum(e['type'] == 'ownership' for e in events),
        'surface_samples': sum(any(f['surfaces'] for f in row['fighters']) for row in records),
        'geometry_observations': sum(len(row['geometry']) for row in records),
        'geometry_deduplicated': sum((row['geometry_coverage'] or {}).get('deduplicated', 0) for row in records),
        'geometry_dropped': sum((row['geometry_coverage'] or {}).get('dropped', 0) for row in records),
        'geometry_unavailable': sum((row['geometry_coverage'] or {}).get('unavailable', 0) for row in records),
        'query_observations': sum(len(row['queries']) for row in records),
        'controller_observations': sum(len(row['controllers']) for row in records),
        'synchronized_input_observations': sum(len(row['synchronized_inputs']) for row in records),
        'ground_contact_observations': sum(len(row['ground_contacts']) for row in records),
        'recorder_metadata_observations': sum(row['recorder_metadata'] is not None for row in records),
        'opening_mapper_reports': sum(bool(packet.get('before_first_sample'))
                                      for row in records for packet in row['controllers']),
        'synchronized_polls': sum(len(row['synchronized_inputs']) for row in records),
        'unresolved_input_routes': sum(p['object'] is None for row in records for p in row['synchronized_inputs']),
        'mapper_same_counter': sum(packet.get('sample_association') == 'same_counter'
                                   for row in records for packet in row['controllers']),
        'mapper_unmatched': sum(packet.get('sample_association') == 'unverified'
                                for row in records for packet in row['controllers']),
        'capture_records': sum(row['capture_coverage'] is not None for row in records),
        'query_dropped': sum((row['capture_coverage'] or {}).get('query_dropped', 0) for row in records),
        'controller_dropped': sum((row['capture_coverage'] or {}).get('controller_dropped', 0) for row in records),
        'unavailable_queries': sum((row['capture_coverage'] or {}).get('unavailable_queries', 0) for row in records),
        'deferred_status_work': sum(len(row['deferred_status_work']) for row in records),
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
                'Timeline events are derived from sampled changes, not confirmed hit or KO attribution',
                'Hit and shield observations can repeat; current team owner, founder and link owner are distinct.']
    warnings.extend([
        'Native queries are successful auxiliary reads with their own callback update and timestamp; not a full reconstruction',
        'Geometry is limited to sampled native details; it is not a complete collision history',
        'Mapped controller axes are raw native i8 values, not normalized; mapped triggers are unavailable',
        'Local mapper packets have independent timestamps and no verified fighter association',
    ])
    if any(coverage[key] for key in ('query_dropped', 'controller_dropped', 'unavailable_queries',
                                     'omitted_queries', 'omitted_controllers', 'omitted_unavailable_queries')):
        warnings.append('Capture observations were dropped or scalar queries were unavailable; coverage is incomplete')
    if coverage['deferred_status_work']:
        warnings.append('Status work was deferred during native transitions. Check the next stable sample for each fighter.')
    if coverage['omission_counts_saturated']:
        warnings.append('Header capture omission counters saturated; omitted counts are lower bounds')
    warnings.append('Loss details, capture coverage and header omission counters overlap; never sum them')
    if flags & 64:
        warnings.append('Loss details are incomplete or unlocated; no loss interval is inferred')
    if data[15] or data[121] or losses:
        warnings.append('Recording has explicit loss or excluded-scope evidence; absence is not proof of complete capture')
    for condition, text in ((reason == 0, 'Recording was not finalized'),
                            (header['first_update'] > 1, 'This file starts after update 1. Check earlier parts for coverage.'),
                            (reason == 6, 'Streaming part. Check the next part for continued coverage.'),
                            (reason not in (1, 6), 'Match end is not confirmed'),
                            (flags & 8 or header['full_drops'], 'Recording reached its buffer limit'),
                            (header['gaps'] or header['omitted_callbacks'], 'Callbacks were omitted or observation gaps occurred'),
                            (header['missing_fighters'], 'Some roster fighters were not observed')):
        if condition:
            warnings.append(text)
    # The recorder's pacing summary covers validated pairs only. Preserve raw
    # observations separately during start-up, stalls, and counter resets.
    ticks = [row['global_counter'] for row in records]
    validated = [row['global_counter'] if row['counter_source'] == 'validated' else None for row in records]
    skipped = sum(max(0, delta - 1) for previous, current in zip(validated, validated[1:])
                  if previous is not None and current is not None
                  and (delta := (current - previous) & 0xffffffff) <= 0x7fffffff)
    quality = {
        'generation': str(header['generation']), 'retained_observations': str(header['count']),
        'fallback_records': str(validated.count(None)), 'global_counter_skipped': str(skipped),
        'raw_counter_records': str(validated.count(None) - ticks.count(None)),
        'missing_counter_records': str(ticks.count(None)),
        'global_counter_by_record': ','.join('-' if tick is None else str(tick) for tick in ticks),
        'deterministic_replay': 'unverified',
    }
    if quality_fields[0]:
        if quality_fields[1] != skipped:
            raise ValueError('Recorder global counter summary does not match records')
        quality.update(zip(('stale_observations', 'duplicate_update_ids', 'out_of_order_observations',
                            'incomplete_fighter_states', 'unresolved_roster_entries',
                            'missing_roster_observations', 'missing_stage_observations',
                            'fighter_callback_observations', 'longest_capture_interval_us'),
                           map(str, quality_fields[2:11])))
        quality['supplemental_detail_stride'] = str(quality_fields[14])
        if quality_fields[-1]:
            quality['exit_counter'] = quality_fields[-1] & 0xffffffff
    metadata = [row['recorder_metadata'] for row in records if row['recorder_metadata'] is not None]
    critical_counts = {}
    if metadata:
        critical_counts = {key: max(item['critical_counts'][key] for item in metadata) for key in CRITICAL_COUNTERS}
        quality.update({key: str(value) for key, value in critical_counts.items()})
    quality['observation_coverage_complete'] = str(bool(quality_fields[0]) and bool(records) and reason == 1
        and not any(critical_counts.values())
        and header['first_update'] == 1 and not int(coverage['update_holes']) and not coverage['deferred_status_work']
        and not validated.count(None) and not skipped and not flags & 0b01101100
        and not data[15] & ~(1 << 5) and not any(quality_fields[2:9])
        and not any(header[key] for key in ('omitted_callbacks', 'gaps', 'full_drops', 'missing_fighters',
                                          'omitted_queries', 'omitted_controllers', 'omitted_unavailable_queries'))).lower()
    validation = native_state_report(records, quality, coverage)
    report = _quality_report(header, quality, coverage, losses, validation, flags, reason)
    report['observations'] = [issue for row in records for issue in row['observation_issues']]
    return {'summary': {**{key: str(value) if key not in ('count', 'duration_us', 'byte_length') else value for key, value in header.items()},
                        'recording_sha256': recording_hash,
                        'recorder_metadata': metadata[-1] if metadata else None,
                        'checksum_scope': 'captured-state-v1; stage/local/roster/fighters/objects including availability; excludes clocks, inputs and geometry',
                        'participants': participant_coverage, 'stage': stage,
                        'quality': quality, 'quality_report': report, 'native_state_validation': validation,
                        'version': version, 'finish': REASONS[reason], 'warnings': warnings,
                        'event_count': len(events), 'input_recorded': bool(flags & 1), 'coverage': coverage,
                        'winner_entries': [entry for entry in range(8) if data[120] & (1 << entry)] if result_present else None},
            'records': records, 'events': events}


def read_match(stream, vocabulary=None):
    """Read after SET_MAGIC. Exhaust the iterator to validate the final boundary."""
    index = 0
    generation = finish = last = None
    while header := stream.read(8):
        if len(header) != 8:
            raise ValueError('Incomplete battle chunk header')
        number, size = struct.unpack('<II', header)
        if number != index or not 256 <= size <= MAX_BYTES:
            raise ValueError('Invalid battle chunk index or length (24 MiB maximum)')
        if index and finish != 'Continued':
            raise ValueError('Extra battle chunk after final recording')
        raw = stream.read(size)
        if len(raw) != size:
            raise ValueError('Incomplete battle chunk payload')
        parsed = decode(raw, vocabulary)
        summary = parsed['summary']
        if not parsed['records'] or (index and (summary['generation'] != generation
                                                or int(summary['first_update']) <= last)):
            raise ValueError('Empty, unrelated or overlapping battle chunk')
        generation, finish, last = summary['generation'], summary['finish'], int(summary['last_update'])
        index += 1
        yield index, raw, parsed
        del raw, parsed, summary
    if not index or finish in ('Continued', 'Unfinished'):
        raise ValueError('Missing final battle chunk')


def vocabulary(root):
    result = {}
    data = Path(root) / 'crates/game_reader_api/schema'
    for category, name, column in [('fighters', 'fighter_kinds', 'kind'),
                                    ('statuses', 'fighter_states', 'state')]:
        try:
            with (data / (name + '.tsv')).open(encoding='utf-8', newline='') as source:
                result[category] = {
                    int(row['id'], 16): row[column].replace('_', ' ').title()
                    for row in csv.DictReader(source, delimiter='\t')
                    if row.get('role', 'shared') == 'shared'
                }
        except (OSError, KeyError, ValueError):
            result[category] = {}
    return result


def atomic_write(path, data):
    descriptor, temporary = tempfile.mkstemp(dir=path.parent, prefix='.battle-')
    try:
        with os.fdopen(descriptor, 'wb') as stream:
            if isinstance(data, (bytes, bytearray)):
                stream.write(data)
            else:
                shutil.copyfileobj(data, stream, length=1024 * 1024)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        Path(temporary).unlink(missing_ok=True)


def catalog_entry(summary):
    return {**{k: summary[k] for k in ('generation', 'stage', 'duration_us', 'finish', 'count', 'version',
                                       'first_update', 'last_update')},
            'fighters': [item['name'] for item in summary['participants'] if 'name' in item][:16]}


class BattleLogs:
    def __init__(self, app):
        self.directory = app.history.directory / 'battle-logs'
        self.lock = threading.RLock()
        self.cached = None
        self.upload = None
        self.entries = {}
        self.words = vocabulary(__import__('workbench').PROJECT_ROOT)

    def path(self, identity):
        if not isinstance(identity, str) or not re.fullmatch(r'[0-9a-f]{64}(?::[0-9]{4}:[0-9a-f]{64})?', identity):
            raise ValueError('Invalid game log ID')
        path = self.directory / (identity[:64] + '.bin')
        if path.is_symlink():
            raise ValueError('Symlink game logs are unsupported')
        return path

    def metadata(self, path):
        sidecar = path.with_suffix('.catalog.json')
        if sidecar.is_symlink():
            return {}
        try:
            with sidecar.open('rb') as stream:
                size = os.fstat(stream.fileno()).st_size
                if size > MAX_CATALOG_BYTES:
                    return {}
                entry = json.loads(stream.read(size))
            if (isinstance(entry, dict) and entry.get('id') == path.stem
                    and isinstance(entry.get('sources'), list)
                    and all(isinstance(source, dict) and isinstance(source.get('name'), str)
                            for source in entry['sources'])
                    and isinstance(entry.get('quality', {}), dict)):
                if 'chunks' in entry:
                    chunks = entry['chunks']
                    if (not 1 <= len(entry['sources']) <= 16 or not isinstance(chunks, list)
                            or not 1 <= len(chunks) <= MAX_ARCHIVE_PARTS):
                        return {}
                    end = 8
                    for chunk in chunks:
                        if (not isinstance(chunk, dict) or type(chunk.get('offset')) is not int
                                or chunk['offset'] != end + 8 or type(chunk.get('bytes')) is not int
                                or not 256 <= chunk['bytes'] <= MAX_BYTES
                                or not isinstance(chunk.get('sha256'), str)
                                or not re.fullmatch('[0-9a-f]{64}', chunk['sha256'])
                                or not isinstance(chunk.get('fighters'), list)):
                            return {}
                        end = chunk['offset'] + chunk['bytes']
                    if end == path.stat().st_size and end <= MAX_MATCH_BYTES:
                        return entry
                elif isinstance(entry.get('fighters'), list):
                    return entry
        except (OSError, ValueError):
            pass
        return {}

    @staticmethod
    def _part(entry, number):
        chunk = entry['chunks'][number - 1]
        sources = [dict(source, part=number, parts=len(entry['chunks'])) for source in entry['sources']]
        identity = f"{entry['id']}:{number:04d}:{chunk['sha256']}"
        return {**chunk, 'id': identity, 'sources': sources, 'has_report': True}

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
                        if header[:8] == SET_MAGIC:
                            continue  # A match without a valid index is not a standalone recording.
                        if len(header) == 128 and header[:8] == b'KBRYREC\0':
                            entry = dict(generation=str(struct.unpack_from('<Q', header, 32)[0]),
                                         duration_us=struct.unpack_from('<Q', header, 96)[0],
                                         finish=REASONS.get(header[14]))
                    self.entries[path.stem] = entry
                entry = self.entries[path.stem].copy()
                if 'chunks' in entry:
                    for number in range(1, len(entry['chunks']) + 1):
                        files.append(dict(self._part(entry, number), saved_at=info.st_mtime))
                    continue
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
        entry['quality'] = {key: value for key, value in summary['quality'].items()
                            if key != 'global_counter_by_record'}
        if report is not None:
            summary['warnings'].append('Companion reports are ignored; timing and quality come from the recording.')
        if previous != entry:
            try:
                atomic_write(path.with_suffix('.catalog.json'), json.dumps(entry).encode())
            except OSError:
                summary['warnings'].append('The recording is readable, but its catalog metadata could not be saved.')
        self.entries[path.stem] = entry

    def archive(self, data, name=None, target=None, report=None):
        if data.startswith(SET_MAGIC):
            return self._archive_match(io.BytesIO(data), name, target, report)
        parsed = decode(data, self.words)
        identity = parsed['summary']['recording_sha256']
        self.directory.mkdir(parents=True, exist_ok=True)
        path = self.path(identity)
        if not path.exists() or self._read(path) != data:
            atomic_write(path, data)
        self._index(path, parsed, name, target, report)
        self.cached = (identity, parsed, path.stat().st_mtime_ns)
        return {'id': identity, 'summary': parsed['summary']}

    def _archive_match(self, stream, name, target=None, report=None):
        stream.seek(0)
        if stream.read(8) != SET_MAGIC:
            raise ValueError('Expected a KBRYSET streamed match')
        digest = hashlib.sha256(SET_MAGIC)
        chunks = []
        for number, raw, parsed in read_match(stream, self.words):
            if number > MAX_ARCHIVE_PARTS or stream.tell() > MAX_MATCH_BYTES:
                raise ValueError('Streamed match exceeds archive limits')
            digest.update(struct.pack('<II', number - 1, len(raw)))
            digest.update(raw)
            summary = parsed['summary']
            chunks.append(dict(offset=stream.tell() - len(raw), bytes=len(raw),
                               sha256=summary['recording_sha256'], **catalog_entry(summary)))
            if number == 1:
                first = summary
            del raw, parsed, summary
        path = self.path(digest.hexdigest())
        source = {'name': name or 'match.bin', 'target': target}
        previous = self.metadata(path).get('sources', [])
        sources = [source] + [item for item in previous if item != source][:15]
        entry = dict(id=path.stem, sources=sources, chunks=chunks)
        catalog = json.dumps(entry).encode()
        if len(catalog) > MAX_CATALOG_BYTES:
            raise ValueError('Streamed match catalog exceeds archive limits')
        self.directory.mkdir(parents=True, exist_ok=True)
        stream.seek(0)
        atomic_write(path, stream)
        atomic_write(path.with_suffix('.catalog.json'), catalog)
        self.entries[path.stem] = entry
        self.cached = None
        part = self._part(entry, 1)
        first['sources'] = part['sources']
        if report is not None:
            first['warnings'].append('Companion reports are ignored; timing and quality come from the recording.')
        return {'id': part['id'], 'summary': first, 'parts': len(chunks)}

    @staticmethod
    def _read(path):
        with path.open('rb') as stream:
            return stream.read(MAX_BYTES + 1)

    def _resolve(self, path, identity):
        if identity == path.stem:
            return None
        entry = self.entries.get(path.stem)
        if entry is None:
            entry = self.metadata(path)
            if 'chunks' in entry:
                self.entries[path.stem] = entry
        number = int(identity.split(':')[1])
        if not 1 <= number <= len(entry.get('chunks', [])):
            raise ValueError('Invalid battle match index')
        part = self._part(entry, number)
        if part['id'] != identity:
            raise ValueError('Battle chunk does not match its archive ID')
        return part

    def read_raw(self, identity):
        path = self.path(identity)
        with self.lock:
            part = self._resolve(path, identity)
        if part:
            with path.open('rb') as stream:
                if stream.read(8) != SET_MAGIC:
                    raise ValueError('Invalid battle match header')
                stream.seek(part['offset'] - 8)
                if stream.read(8) != struct.pack('<II', int(identity.split(':')[1]) - 1, part['bytes']):
                    raise ValueError('Invalid battle chunk boundary')
                data = stream.read(part['bytes'])
                if len(data) != part['bytes']:
                    raise ValueError('Incomplete battle chunk payload')
            identity = part['sha256']
        else:
            data = self._read(path)
        if hashlib.sha256(data).hexdigest() != identity:
            raise ValueError('Game log does not match its archive ID')
        return data

    def get(self, identity, start=0, time_us=None, event_start=0, event_type='all',
            part='all', event_index=None):
        event_types = ('all', 'status', 'damage', 'stock', 'hit', 'shield', 'ownership', 'gap', 'loss')
        if (start < 0 or event_start < 0 or event_type not in event_types
                or part not in ('all', 'records', 'events')
                or (event_index is not None and event_index < 0)):
            raise ValueError('Invalid game log page')
        with self.lock:
            path = self.path(identity)
            if not self.cached or self.cached[0] != identity or self.cached[2] != path.stat().st_mtime_ns:
                parsed = decode(self.read_raw(identity), self.words)
                chunk = self._resolve(path, identity)
                if chunk:
                    parsed['summary']['sources'] = chunk['sources']
                else:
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

    def _upload_block(self, data, name, raw):
        offset = data.get('offset')
        if type(offset) is not int or type(data.get('final')) is not bool:
            raise ValueError('Invalid match upload block')
        if offset == 0:
            if not raw.startswith(SET_MAGIC):
                raise ValueError('Expected a KBRYSET streamed match')
            if self.upload:
                self.upload[1].close()
            self.directory.mkdir(parents=True, exist_ok=True)
            self.upload = secrets.token_hex(16), tempfile.TemporaryFile(dir=self.directory), name
        elif not self.upload or data.get('upload') != self.upload[0]:
            raise ValueError('Match upload expired or replaced; import again')
        token, stream, original = self.upload
        keep = False
        try:
            if not raw or offset != stream.tell() or offset + len(raw) > MAX_MATCH_BYTES:
                raise ValueError('Invalid match upload offset or size')
            stream.write(raw)
            if not data['final']:
                keep = True
                return {'upload': token}
            return self._archive_match(stream, original)
        finally:
            if not keep:
                stream.close()
                self.upload = None

    def perform(self, data):
        if not isinstance(data, dict):
            raise ValueError('Invalid game log request')
        operation = data.get('operation')
        if operation in ('import', 'import-block'):
            name = data.get('name')
            content = data.get('content')
            report = data.get('report')
            if not isinstance(content, str) or len(content) > (MAX_BYTES + 2) // 3 * 4:
                raise ValueError('Game log import exceeds 24 MiB')
            try:
                raw = base64.b64decode(content, validate=True)
            except ValueError as error:
                raise ValueError('Invalid base64 game log') from error
            with self.lock:
                local_name = name if isinstance(name, str) and re.fullmatch(r'[^/\\\x00-\x1f]{1,240}\.bin', name, re.I) else None
                if operation == 'import-block':
                    return self._upload_block(data, local_name, raw)
                return self.archive(raw, local_name, report=report)
        raise ValueError('Unknown game log operation')
