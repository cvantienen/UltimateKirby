import base64
import struct
from types import SimpleNamespace
from unittest.mock import patch

import pytest

from workbench_battle import BattleLogs, MAX_BYTES, decode


def recording(samples=3, gap=False, inputs=True, version=9):
    rows = []
    for index in range(samples):
        elapsed = index * (300_000 if gap else 16_667)
        body = struct.pack('<QQQIBHHI', 7, index + 10, elapsed, 42, (3 if inputs else 1) | (4 if True else 0), 1, 1, 0)
        body += struct.pack('<iI', 2, 42)
        body += struct.pack('<IiQiiiQ8fBBHH', 42, 6, 0, index, max(0, index - 1), 0,
                            0x123456789abcdef0, index, 1, index * 3, 4, 1, 0, 0, index * 10,
                            0, 1, 5, 511)
        body += struct.pack('<Qfi2f2iiQ', 2, 1.5, 4, 40, 50, 1, 2, 0, max(0, 3 - index))
        if True:
            body += struct.pack('<i3fBHBIi', 2, -1, 1.25, 45, 5, 0x8001, 2, 99, 4)
        if True:
            body += struct.pack('<B4fQ', 4, 12, 30, -1, 0, 77)
        if inputs:
            body += struct.pack('<IBQ6f', 1, 1, 0xffffffffffffffff, .2, .3, .4, .5, .6, .7)
        if True:
            body += struct.pack('<IIiQi5fH', 1, 0x10000001, 19, 42, 4, 1, 2, 3, -4, 5, 3)
        rows.append(struct.pack('<I', len(body) + 4) + body)
    length = 256 + sum(map(len, rows))
    header = bytearray(256)
    header[:8] = b'KBRYREC\0'
    struct.pack_into('<HHBBB', header, 8, 9, 256, 1, int(inputs) | (2 if gap else 0) | (16 if True else 0), 1)
    if True:
        header[120] = 0b10000100
    struct.pack_into('<13Q', header, 16, MAX_BYTES, 100_000, 7, samples, length, 0, int(gap),
                     300_000 if gap else 0, 10 if samples else 0, samples + 9 if samples else 0,
                     (samples - 1) * (300_000 if gap else 16_667) if samples else 0, 0, 0)
    return bytes(header) + b''.join(rows)


def test_decode_optional_facts_inputs_and_observed_events():
    result = decode(recording(), {'fighters': {6: 'Kirby'}, 'statuses': {0: 'Wait', 1: 'Walk', 2: 'Walk Brake'}})
    sample = result['records'][1]
    assert sample['time_us'] == 16_667
    assert sample['stage'] == 2
    assert sample['fighters'][0]['name'] == 'Kirby'
    assert sample['fighters'][0]['shield'] == [40, 50]
    assert sample['fighters'][0]['stocks'] == '2'
    assert sample['fighters'][0]['motion'] == '0x123456789abcdef0'
    assert sample['input']['physical']['buttons'] == '0xffffffffffffffff'
    assert [event['type'] for event in result['events']] == ['status', 'damage', 'stock'] * 2
    assert 'attacker unknown' in result['events'][1]['text']


def test_captured_state_checksums_ignore_labels_but_preserve_values_and_availability():
    import copy
    import hashlib
    from workbench_battle import captured_state_checksum
    data = recording(version=9)
    result = decode(data)
    renamed = decode(data, {'fighters': {6: 'Renamed'}, 'statuses': {0: 'Other'}})
    assert result['summary']['recording_sha256'] == hashlib.sha256(data).hexdigest()
    row = result['records'][0]
    digest = row['captured_state_sha256']
    assert digest == renamed['records'][0]['captured_state_sha256']
    changed = copy.deepcopy(row)
    changed['fighters'][0]['damage'] += 1
    assert captured_state_checksum(changed) != digest
    changed = copy.deepcopy(row)
    del changed['fighters'][0]['stocks']
    assert captured_state_checksum(changed) != digest
    changed = copy.deepcopy(row)
    changed['time_us'] += 1
    changed['update'] = '999'
    assert captured_state_checksum(changed) == digest
    assert 'not' in result['summary']['warnings'][0]


def test_native_state_inventory_distinguishes_observed_from_verified():
    report = decode(recording())['summary']['native_state_validation']
    capabilities = {entry['id']: entry for entry in report['capabilities']}
    assert capabilities['fighter.damage']['observations'] == 3
    assert capabilities['fighter.damage']['validation'] == 'untested'
    assert capabilities['query.training_mode']['status'] == 'not_observed'
    assert capabilities['hurtbox_geometry']['status'] == 'unsupported'
    scenarios = {entry['id']: entry for entry in report['scenarios']}
    assert scenarios['damage_change']['transitions'] == 2
    assert scenarios['damage_change']['validation'] == 'requires_controlled_live_evidence'
    assert report['native_correctness'] == 'unverified'
    assert 'incomplete_capture_coverage' in report['blockers']


def test_native_state_inventory_does_not_infer_transitions_across_gaps():
    report = decode(recording(gap=True))['summary']['native_state_validation']
    assert all(entry['transitions'] == 0 for entry in report['scenarios'])


def test_excluded_scope_does_not_hide_observed_state_transitions():
    from workbench_battle import native_state_report
    records = decode(recording())['records']
    records[1]['losses'] = [{'reason': 6}]
    report = native_state_report(records, {}, {})
    assert next(entry for entry in report['scenarios']
                if entry['id'] == 'damage_change')['transitions'] == 2
    records[1]['losses'] = [{'reason': 4}]
    report = native_state_report(records, {}, {})
    assert next(entry for entry in report['scenarios']
                if entry['id'] == 'damage_change')['transitions'] == 1


def test_native_state_consistency_rejects_semantically_invalid_jump_counts():
    data = bytearray(recording(samples=1))
    fighter_start = 256 + 49
    struct.pack_into('<i', data, fighter_start + 98, 3)
    report = decode(bytes(data))['summary']['native_state_validation']
    assert report['consistency']['status'] == 'failed'
    assert report['consistency']['failures'] == [
        {'check': 'invalid_jumps', 'object': 42, 'update': '10'}]


def test_old_deployed_capture_reports_required_matching_build():
    header = bytearray(128)
    header[:8] = b'KBRYREC\0'
    struct.pack_into('<HH', header, 8, 8, 128)
    with pytest.raises(ValueError, match='received v8/128.*requires v9/256'):
        decode(bytes(header))


def test_gap_prevents_false_damage_and_stock_attribution():
    result = decode(recording(gap=True, inputs=False))
    assert [event['type'] for event in result['events']] == ['gap', 'gap']
    assert result['summary']['warnings']
    assert not result['summary']['input_recorded']


@pytest.mark.parametrize('offset,fmt,value', [(8, 'H', 8), (48, 'Q', 256), (40, 'Q', 4),
                                             (256, 'I', 36), (132, 'Q', 8),
                                             (256 + 16, 'Q', 9), (256 + 41 + 8 + 36, 'f', float('nan'))])
def test_corrupt_or_unsupported_recordings_rejected(offset, fmt, value):
    data = bytearray(recording())
    struct.pack_into('<' + fmt, data, offset, value)
    with pytest.raises(ValueError):
        decode(bytes(data))


@pytest.mark.parametrize('version', [9])
def test_current_formats_results_context_and_coverage(version):
    result = decode(recording(version=9))
    assert result['summary']['winner_entries'] == [2, 7]
    assert result['records'][0]['fighters'][0]['battle']['capture_targets'] == [None, 99]
    assert result['records'][0]['fighters'][0]['battle']['active_attacks'] == 0x8001
    coverage = result['summary']['coverage']
    assert coverage['max_interval_us'] == 16_667
    assert coverage['update_holes'] == '0'
    if version == 9:
        assert result['records'][0]['fighters'][0]['surfaces'][0]['material'] == '77'
        assert result['records'][0]['objects'][0]['position'] == [1, 2, 3]
        assert coverage['unique_objects'] == 1
        assert coverage['surface_samples'] == 3
    else:
        assert result['records'][0]['objects'] == []
    assert 'simulation-frame' in coverage['timing']


@pytest.mark.parametrize('field', ['result', 'context', 'surface', 'object_count', 'object_id'])
def test_current_format_corrupt_extensions_are_rejected(field):
    data = bytearray(recording(samples=1, version=9, inputs=False))
    fighter_start = 256 + 49
    context_start = fighter_start + 118
    surface_start = context_start + 28
    object_start = surface_start + 25
    if field == 'result':
        data[120] = 0
    elif field == 'context':
        data[context_start + 16] = 128
    elif field == 'surface':
        data[surface_start] = 16
    elif field == 'object_count':
        struct.pack_into('<I', data, object_start, 33)
    else:
        struct.pack_into('<I', data, object_start + 4, 42)
    with pytest.raises(ValueError):
        decode(bytes(data))


def test_update_holes_suppress_change_attribution():
    data = bytearray(recording(samples=2))
    second = 256 + struct.unpack_from('<I', data, 256)[0]
    struct.pack_into('<Q', data, second + 12, 13)
    struct.pack_into('<Q', data, 88, 13)
    result = decode(bytes(data))
    assert [event['type'] for event in result['events']] == ['gap']
    assert result['summary']['coverage']['update_holes'] == '2'


def test_valid_recording_above_old_eight_mib_limit():
    result = decode(recording(samples=30_000, version=9))
    assert 8 * 1024 * 1024 < result['summary']['byte_length'] <= MAX_BYTES
    assert result['summary']['count'] == 30_000


def test_valid_recording_above_eighteen_mib_budget():
    result = decode(recording(samples=70_000, version=9))
    assert 18 * 1024 * 1024 < result['summary']['byte_length'] <= 24 * 1024 * 1024
    assert result['summary']['count'] == 70_000


@pytest.mark.parametrize('mib', [1, 18, 24])
def test_v8_configured_payload_budgets_are_accepted(mib):
    data = bytearray(recording_v4(extension=coverage_tlv() + tlv(6, bytes(12)), version=9))
    struct.pack_into('<Q', data, 16, mib * 1024 * 1024)
    assert decode(bytes(data))['summary']['version'] == 9


def test_v8_payload_budget_above_twenty_four_mib_is_rejected():
    data = bytearray(recording_v4(extension=coverage_tlv() + tlv(6, bytes(12)), version=9))
    struct.pack_into('<Q', data, 16, 24 * 1024 * 1024 + 1)
    with pytest.raises(ValueError, match='payload limit mismatch'):
        decode(bytes(data))


def test_twenty_four_mib_import_limit(tmp_path):
    logs = BattleLogs(app(tmp_path))
    first = logs.perform({'operation': 'import', 'content': base64.b64encode(recording(version=9)).decode()})
    assert logs.get(first['id'])['summary']['version'] == 9
    with pytest.raises(ValueError, match='24 MiB'):
        decode(b'KBRYREC\\0' + bytes(MAX_BYTES))


def test_empty_finalized_recording():
    result = decode(recording(samples=0))
    assert result['records'] == []
    assert result['summary']['count'] == 0


def app(tmp_path, offline=True):
    return SimpleNamespace(history=SimpleNamespace(directory=tmp_path), offline_smoke=offline,
                           host=lambda target: '192.168.1.142', port=lambda target: 5000)


def test_durable_import_deduplicates_and_pages(tmp_path):
    logs = BattleLogs(app(tmp_path))
    content = base64.b64encode(recording(samples=300)).decode()
    first = logs.perform({'operation': 'import', 'content': content})
    assert logs.perform({'operation': 'import', 'content': content})['id'] == first['id']
    assert len(logs.library()['logs']) == 1
    reopened = BattleLogs(app(tmp_path))
    page = reopened.get(first['id'], time_us=16_667 * 275, event_type='damage', event_start=100)
    assert page['start'] == 275
    assert len(page['records']) == 25
    assert page['event_total'] == 299
    assert len(page['events']) == 100
    assert all(event['type'] == 'damage' for event in page['events'])
    with pytest.raises(ValueError):
        logs.path('../anything')
    with pytest.raises(ValueError):
        logs.perform({'operation': 'import', 'content': 'invalid!'})
    with pytest.raises(RuntimeError, match='Offline smoke'):
        logs.perform({'operation': 'list', 'target': 'switch1'})


def test_loss_event_filter_survives_archive_reload(tmp_path):
    logs = BattleLogs(app(tmp_path))
    archived = logs.archive(recording_v4(loss_tlv() + coverage_tlv(), version=9))
    reopened = BattleLogs(app(tmp_path))
    page = reopened.get(archived['id'], event_type='loss')
    assert page['event_total'] > 0
    assert all(event['type'] == 'loss' for event in page['events'])
    assert reopened.get(archived['id'], event_type='damage')['event_total'] == 0
    with pytest.raises(ValueError, match='Invalid battle log page'):
        reopened.get(archived['id'], event_type='invented')


def test_ftp_failure_reported_without_archiving(tmp_path):
    import ftplib
    logs = BattleLogs(app(tmp_path, False))
    with patch('sequence_transfer.connect', side_effect=ftplib.error_perm('550 unavailable')):
        with pytest.raises(RuntimeError, match='Battle log FTP failed'):
            logs.perform({'operation': 'list', 'target': 'switch1'})
    assert logs.library()['logs'] == []


def tlv(kind, payload):
    return struct.pack('<HI', kind, len(payload)) + payload


def query_tlv(query=5, value_type=1, value=1, args=(0, 0, 0, 0, 0), update=10, elapsed=125, source=1):
    return tlv(1, struct.pack('<IQQHBB6Q', 42, update, elapsed, query, value_type, source, *args, value))


def controller_tlv(flags=15, update=10, elapsed=130, index=0):
    state = struct.pack('<Q6f', 0xffffffffffffffff, -128, 127, 0, -1, .25, .75)
    return tlv(2, struct.pack('<iIQQB', index, 42, update, elapsed, flags)
               + state * (bool(flags & 1) + bool(flags & 2)))


def coverage_tlv(scope=7, drops=2, controller_drops=3, unavailable=4):
    return tlv(3, struct.pack('<4I', scope, drops, controller_drops, unavailable))


def recording_v4(extension=None, extension_length=None, options=8, version=9, geometry_coverage=True):
    if extension is None:
        extension = query_tlv() + controller_tlv() + coverage_tlv()
    if geometry_coverage and options & 8 and not any(kind == 6 for kind in tlv_kinds(extension)):
        extension += tlv(6, bytes(12))
    body = struct.pack('<QQQIBHHI', 7, 10, 100, 42, options, 0, 0, 0)
    if options & 8:
        body += struct.pack('<I', len(extension) if extension_length is None else extension_length) + extension
    row = struct.pack('<I', len(body) + 4) + body
    header = bytearray(recording(samples=0, inputs=False, version=9)[:256])
    struct.pack_into('<H', header, 8, version)
    struct.pack_into('<Q', header, 40, 1)
    struct.pack_into('<Q', header, 48, 256 + len(row))
    duration, offset = 100, 0
    while offset + 6 <= len(extension) and options & 8:
        kind, length = struct.unpack_from('<HI', extension, offset)
        start = offset + 6
        if start + length > len(extension):
            break
        if kind in (1, 2) and length >= (20 if kind == 1 else 24):
            duration = max(duration, struct.unpack_from('<Q', extension, start + (12 if kind == 1 else 16))[0])
        offset = start + length
    struct.pack_into('<3Q', header, 80, 10, 10, duration)
    return bytes(header) + row


def test_native_kinetic_slow_and_seed_queries_preserve_types_and_precision():
    raw_rate = struct.unpack('<I', struct.pack('<f', 0.5))[0]
    extension = (query_tlv(46, 2, 3) + query_tlv(47, 4, raw_rate)
                 + query_tlv(48, 3, 2**64 - 1) + query_tlv(49, 2, 0)
                 + query_tlv(50, 2, 6) + coverage_tlv() + tlv(6, struct.pack('<3I', 0, 0, 0)))
    queries = decode(recording_v4(extension, version=9))['records'][0]['queries']
    assert [q['name'] for q in queries] == ['kinetic_type', 'slow_rate', 'world_move_seed',
                                           'attack_contact_mask', 'attack_status_contact_mask']
    assert [q['value'] for q in queries] == [3, 0.5, str(2**64 - 1), 0, 6]
    with pytest.raises(ValueError, match='Unsupported'):
        decode(recording_v4(extension, version=8))
    with pytest.raises(ValueError, match='query ID, value type'):
        decode(recording_v4(query_tlv(46, 4, 0), version=9))


def test_v4_typed_queries_precision_arguments_and_provenance():
    raw_float = struct.unpack('<I', struct.pack('<f', -1.25))[0]
    extension = b''.join([
        query_tlv(5, 1, 1, (2**64 - 1, 0, 0, 0, 0)),
        query_tlv(21, 2, 2**64 - 7, (2**64 - 2, 0, 0, 0, 0)),
        query_tlv(29, 3, 2**64 - 1),
        query_tlv(4, 4, raw_float, (2**64 - 1, 2**63 + 1, 0, 0, 0)),
        query_tlv(18, 3, 9, (raw_float, 0, raw_float, 0, 1)),
        coverage_tlv(),
    ])
    result = decode(recording_v4(extension))
    queries = result['records'][0]['queries']
    assert [q['value'] for q in queries] == [True, -7, str(2**64 - 1), -1.25, '9']
    assert [q['name'] for q in queries] == ['is_flag', 'work_int', 'motion_kind', 'param_float', 'ray_check']
    assert queries[1]['arguments'] == {'work_id': -2}
    assert queries[3]['arguments']['parameter_table_hash'] == str(2**64 - 1)
    assert queries[4]['arguments']['origin_x'] == -1.25
    assert queries[4]['arguments']['passable'] is True
    assert queries[0]['args'] == [str(2**64 - 1), '0', '0', '0', '0']
    assert queries[1]['raw_value'] == str(2**64 - 7)
    assert queries[0]['object'] == 42 and queries[0]['source'] == 'native'
    assert queries[0]['update'] == '10' and queries[0]['time_us'] == '125'
    assert result['records'][0]['time_us'] == 100
    assert result['summary']['coverage']['query_observations'] == 5


@pytest.mark.parametrize('query', range(1, 38))
def test_v4_all_query_ids_have_the_rust_value_type(query):
    kind = (1 if query in {5, 6, 7, 8, 9, 13, 17, 26, 34, 35}
            else 2 if query in {19, 21, 22, 27, 28}
            else 3 if query in {10, 15, 16, 18, 29, 33} else 4)
    result = decode(recording_v4(query_tlv(query, kind, 0) + coverage_tlv()))
    assert result['records'][0]['queries'][0]['query'] == query


@pytest.mark.parametrize('query,version', [(37, 4), (38, 5), (41, 5), (42, 7), (45, 7), (46, 8), (50, 8)])
def test_query_schema_version_boundaries(query, version):
    kind = 1 if query == 42 else 2 if query in (41, 45, 46, 50) else 4
    extension = query_tlv(query, kind, 0) + coverage_tlv()
    if version >= 6:
        extension += tlv(6, bytes(12))
    assert decode(recording_v4(extension, version=9))['records'][0]['queries'][0]['query'] == query
    if version > 4:
        with pytest.raises(ValueError, match='Unsupported'):
            decode(recording_v4(extension, version=8))


@pytest.mark.parametrize('bits', [0x7fc00000, 0x7f800000, 0xff800000])
def test_v4_nonfinite_query_bits_are_rejected_like_the_writer(bits):
    with pytest.raises(ValueError, match='typed query value'):
        decode(recording_v4(query_tlv(1, 4, bits) + coverage_tlv()))


def test_v4_controllers_coverage_and_warnings():
    result = decode(recording_v4())
    row = result['records'][0]
    controller = row['controllers'][0]
    assert controller['index'] == 0 and controller['verified_current'] is True
    assert controller['update'] == '10' and controller['time_us'] == '130'
    assert controller['physical']['buttons'] == '0xffffffffffffffff'
    assert controller['physical']['triggers'] == [.25, .75]
    assert controller['mapped']['sticks'] == [-128, 127, 0, -1]
    assert controller['mapped']['triggers'] is None
    assert controller['mapped']['triggers_available'] is False
    assert row['capture_coverage'] == {'scope': 7, 'query_dropped': 2, 'controller_dropped': 3, 'unavailable_queries': 4}
    coverage = result['summary']['coverage']
    assert (coverage['capture_records'], coverage['controller_observations'], coverage['query_dropped'],
            coverage['controller_dropped'], coverage['unavailable_queries']) == (1, 1, 2, 3, 4)
    assert any('not a full reconstruction' in warning for warning in result['summary']['warnings'])
    assert any('incomplete' in warning for warning in result['summary']['warnings'])


@pytest.mark.parametrize('flags', [0, 1, 4, 5, 10, 14])
def test_v4_controller_optional_states(flags):
    controller = decode(recording_v4(controller_tlv(flags) + coverage_tlv()))['records'][0]['controllers'][0]
    assert (controller['physical'] is not None) == bool(flags & 1)
    assert (controller['mapped'] is not None) == bool(flags & 2)


@pytest.mark.parametrize('extension', [
    b'', coverage_tlv() + coverage_tlv(), query_tlv(), tlv(4, b''),
    struct.pack('<HI', 1, 0xffffffff), b'\x01', tlv(1, bytes(71)),
    query_tlv(query=0), query_tlv(query=38), query_tlv(value_type=4),
    query_tlv(source=0), query_tlv(source=2), query_tlv(value=2),
    query_tlv(21, 2, 0xffffffff), query_tlv(1, 4, 1 << 32),
    query_tlv(update=11), query_tlv(elapsed=99),
    controller_tlv(flags=2), controller_tlv(flags=8), controller_tlv(flags=16),
    controller_tlv(update=9), controller_tlv(elapsed=99), tlv(2, bytes(24)),
    controller_tlv(index=-1), controller_tlv(index=8), coverage_tlv(scope=8),
    tlv(3, bytes(15)), query_tlv() * 1025 + coverage_tlv() + b"\x01",
    controller_tlv() * 9 + coverage_tlv(),
])
def test_v4_malformed_extensions_rejected(extension):
    with pytest.raises(ValueError):
        decode(recording_v4(extension))


def test_v4_maximum_bounded_capture_is_accepted():
    row = decode(recording_v4(query_tlv() * 256 + controller_tlv() * 8 + coverage_tlv()))['records'][0]
    assert len(row['queries']) == 256 and len(row['controllers']) == 8


@pytest.mark.parametrize('payload', [
    struct.pack('<iIQQB', 0, 42, 10, 130, 1),
    struct.pack('<iIQQB', 0, 42, 10, 130, 0) + bytes(32),
    struct.pack('<iIQQB', 0, 42, 10, 130, 1) + struct.pack('<Q6f', 0, float('nan'), 0, 0, 0, 0, 0),
])
def test_v4_controller_states_reject_wrong_lengths_and_nonfinite_axes(payload):
    with pytest.raises(ValueError):
        decode(recording_v4(tlv(2, payload) + coverage_tlv()))


@pytest.mark.parametrize('length', [0, 21, 0xffffffff, 23])
def test_v4_extension_length_must_exactly_match_record(length):
    with pytest.raises(ValueError):
        decode(recording_v4(coverage_tlv(), extension_length=length))


def test_v4_header_capture_omissions_and_saturation():
    data = bytearray(recording_v4())
    struct.pack_into('<3H', data, 122, 65535, 6, 7)
    data[13] |= 32
    summary = decode(bytes(data))['summary']
    assert summary['omitted_queries'] == '65535'
    assert summary['omitted_controllers'] == '6'
    assert summary['coverage']['omitted_unavailable_queries'] == 7
    assert summary['coverage']['omission_counts_saturated'] is True
    assert any('lower bounds' in text for text in summary['warnings'])
    struct.pack_into('<3H', data, 122, 5, 6, 7)
    with pytest.raises(ValueError, match='saturation'):
        decode(bytes(data))


@pytest.mark.parametrize('duration', [100, 131])
def test_v4_duration_matches_last_retained_auxiliary_timestamp(duration):
    data = bytearray(recording_v4())
    struct.pack_into('<Q', data, 96, duration)
    with pytest.raises(ValueError):
        decode(bytes(data))


def test_v4_next_callback_cannot_precede_retained_auxiliary_read():
    data = bytearray(recording_v4())
    body = struct.pack('<QQQIBHHI', 7, 11, 129, 42, 0, 0, 0, 0)
    data += struct.pack('<I', len(body) + 4) + body
    struct.pack_into('<Q', data, 40, 2)
    struct.pack_into('<Q', data, 48, len(data))
    struct.pack_into('<Q', data, 88, 11)
    with pytest.raises(ValueError, match='ordering'):
        decode(bytes(data))


def test_v4_unknown_header_bits_and_reserved_byte_are_rejected():
    for offset, value in ((13, 128), (121, 16)):
        data = bytearray(recording_v4())
        data[offset] = value
        with pytest.raises(ValueError):
            decode(bytes(data))


def test_v4_no_extension_and_v3_prefix_remain_supported():
    row = decode(recording_v4(options=0))['records'][0]
    assert row['queries'] == [] and row['controllers'] == [] and row['capture_coverage'] is None
    data = bytearray(recording(version=9))
    struct.pack_into('<H', data, 8, 9)
    result = decode(bytes(data))
    assert result['records'][0]['fighters'][0]['surfaces'][0]['material'] == '77'
    assert result['records'][0]['objects'][0]['id'] == 0x10000001
    assert result['summary']['winner_entries'] == [2, 7]


@pytest.mark.parametrize('query,kind,value,name', [
    (38, 4, 0xbfa00000, 'reserved_launch_x'),
    (39, 4, 0xbfa00000, 'reserved_launch_y'),
    (40, 3, 2**64 - 1, 'total_hit_status'),
    (41, 2, 2**64 - 7, 'attacker_entry'),
])
def test_v5_appended_queries_preserve_types_arguments_and_raw_bits(query, kind, value, name):
    args = (2**64 - 2, 2**64 - 1, 2**63 + 1, 0, 0xffffffff)
    row = decode(recording_v4(query_tlv(query, kind, value, args) + coverage_tlv(), version=9))['records'][0]
    observation = row['queries'][0]
    assert observation['name'] == name
    assert observation['value'] == (-1.25 if kind == 4 else str(value) if kind == 3 else -7)
    assert observation['raw_value'] == str(value)
    assert observation['args'] == [str(arg) for arg in args]
    assert observation['arguments'] == {('hit_status_index' if query == 40 else 'work_id'): -2}
    assert observation['source'] == 'native' and observation['update'] == '10'
    with pytest.raises(ValueError, match='Unsupported'):
        decode(recording_v4(query_tlv(query, kind, value, args) + coverage_tlv(), version=8))


@pytest.mark.parametrize('query,kind', [(38, 4), (39, 4), (40, 3), (41, 2)])
@pytest.mark.parametrize('wrong_kind', [1, 2, 3, 4])
def test_v5_appended_queries_reject_wrong_type(query, kind, wrong_kind):
    if wrong_kind != kind:
        with pytest.raises(ValueError, match='query ID'):
            decode(recording_v4(query_tlv(query, wrong_kind, 0) + coverage_tlv(), version=9))


@pytest.mark.parametrize('query,kind,value', [(0, 4, 0), (42, 4, 0), (38, 4, 1 << 32),
                                            (39, 4, 0x7fc00000), (41, 2, 0xffffffff)])
def test_v5_query_bounds_and_noncanonical_values_rejected(query, kind, value):
    with pytest.raises(ValueError):
        decode(recording_v4(query_tlv(query, kind, value) + coverage_tlv(), version=9))


@pytest.mark.parametrize('version', [1, 2, 3, 4, 5])
def test_absent_query_and_loss_evidence_remains_absent(version):
    data = recording_v4(coverage_tlv(), version=9) if version >= 4 else recording(version=9)
    result = decode(data)
    assert all(row['queries'] == [] and row['losses'] == [] for row in result['records'])
    assert not any(event['type'] == 'loss' for event in result['events'])


def loss_tlv(reason=1, domain=1, flags=7, reserved=0, count=1, generation=7,
             first_update=10, last_update=10, first_time=100, last_time=100, queries=0, controllers=0):
    return tlv(4, struct.pack('<BBHI6Q2I', reason, domain, flags, reserved, count, generation,
                              first_update, last_update, first_time, last_time, queries, controllers))


def test_v5_loss_precision_unknown_bounds_and_header_overlap():
    extension = (loss_tlv(count=2**64 - 1, first_time=130, last_time=140, queries=5)
                 + loss_tlv(reason=4, domain=6, flags=8, generation=0, first_update=0,
                            last_update=0, first_time=0, last_time=0, controllers=3)
                 + loss_tlv(reason=6, domain=8, flags=1, count=0, first_update=0,
                            last_update=0, first_time=0, last_time=0) + coverage_tlv())
    data = bytearray(recording_v4(extension, version=9))
    data[15], data[121] = 41, 15
    data[13] |= 64
    struct.pack_into('<3H', data, 122, 5, 3, 4)
    result = decode(bytes(data))
    losses = result['records'][0]['losses']
    assert losses[0]['count'] == str(2**64 - 1)
    assert losses[0]['generation'] == '7' and losses[0]['from_update'] == '10'
    assert losses[0]['from_time_us'] == 130 and losses[0]['to_time_us'] == 140
    assert losses[1]['generation'] is None and losses[1]['from_update'] is None
    assert losses[1]['from_time_us'] is None and losses[1]['count_lower_bound'] is True
    assert losses[2]['count'] == '0' and losses[2]['name'] == 'Excluded scope'
    assert [event['time_us'] for event in result['events']] == [130, None, None]
    assert result['summary']['duration_us'] == 100
    assert result['summary']['coverage']['loss_details_incomplete'] is True
    assert result['summary']['coverage']['omitted_queries'] == 5
    assert any('never sum' in warning for warning in result['summary']['warnings'])


@pytest.mark.parametrize('changes', [
    {'reason': 0}, {'reason': 8}, {'domain': 0}, {'domain': 16}, {'flags': 16}, {'reserved': 1},
    {'generation': 8}, {'flags': 6}, {'flags': 5}, {'flags': 3},
    {'first_update': 11}, {'first_time': 101}, {'reason': 6},
])
def test_v5_malformed_losses_rejected(changes):
    with pytest.raises(ValueError, match='loss'):
        decode(recording_v4(loss_tlv(**changes) + coverage_tlv(), version=9))


def test_v5_loss_count_bound_and_v4_incompatibility():
    assert len(decode(recording_v4(loss_tlv() * 64 + coverage_tlv(), version=9))['records'][0]['losses']) == 64
    for version, extension in ((9, loss_tlv() * 65 + coverage_tlv()),
                               (8, loss_tlv() + coverage_tlv()), (9, tlv(4, bytes(63)) + coverage_tlv())):
        with pytest.raises(ValueError):
            decode(recording_v4(extension, version=version))


@pytest.mark.parametrize('offset,value', [(15, 128), (121, 16), (13, 128)])
def test_v5_rejects_unknown_header_loss_bits(offset, value):
    data = bytearray(recording_v4(version=9))
    data[offset] = value
    with pytest.raises(ValueError):
        decode(bytes(data))


@pytest.mark.parametrize('mode', ['known', 'unknown', 'header', 'header_reason', 'scope'])
def test_v5_sampled_damage_is_not_attributed_across_loss(mode):
    known_range = mode == 'known'
    data = bytearray(recording(samples=3, version=9))
    struct.pack_into('<H', data, 8, 9)
    lengths = []
    offset = 256
    while offset < len(data):
        length = struct.unpack_from('<I', data, offset)[0]
        lengths.append((offset, length))
        offset += length
    extension = (loss_tlv(flags=7 if known_range else 1, first_update=10 if known_range else 0,
                          last_update=12 if known_range else 0, first_time=0,
                          last_time=33_334 if known_range else 0) + coverage_tlv())
    if mode in ('header', 'header_reason'):
        extension = coverage_tlv()
        if mode == 'header':
            data[13] |= 64
        data[15], data[121] = 16, 1
    elif mode == 'scope':
        extension = loss_tlv(reason=6, domain=8, flags=1, count=0, first_update=0,
                             last_update=0, first_time=0, last_time=0) + coverage_tlv()
    extension += tlv(6, bytes(12))
    offset, length = lengths[-1]
    data[offset + 32] |= 8
    data += struct.pack('<I', len(extension)) + extension
    struct.pack_into('<I', data, offset, length + 4 + len(extension))
    struct.pack_into('<Q', data, 48, len(data))
    result = decode(bytes(data))
    assert any(event['type'] == 'damage' for event in result['events']) == (mode == 'scope')
    assert any(event['type'] == 'loss' for event in result['events']) == (mode not in ('header', 'header_reason'))


def test_ftp_reads_fixed_directory_and_archives_without_writes(tmp_path):
    class FTP:
        def __enter__(self): return self
        def __exit__(self, *args): pass
        def cwd(self, path): assert path == '/ultimate/kirby_assist/battle_logs'
        def retrlines(self, command, receive):
            assert command == 'NLST'
            for name in ('match_1_0.bin', '/ultimate/kirby_assist/battle_logs/match_2_0.bin', '../escape.bin', 'unfinished.bin.tmp'):
                receive(name)
        def retrbinary(self, command, receive):
            assert command == 'RETR match_1_0.bin'
            receive(recording())
    logs = BattleLogs(app(tmp_path, False))
    with patch('sequence_transfer.connect', return_value=FTP()):
        assert logs.perform({'operation': 'list', 'target': 'switch1'})['files'] == ['match_2_0.bin', 'match_1_0.bin']
        result = logs.perform({'operation': 'download', 'target': 'switch1', 'name': 'match_1_0.bin'})
        assert logs.path(result['id']).read_bytes() == recording()
        for name in ('../escape.bin', 'name\r\nDELE file.bin', '/root.bin'):
            with pytest.raises(ValueError):
                logs.perform({'operation': 'download', 'target': 'switch1', 'name': name})


@pytest.mark.parametrize('query,kind,value,args,name', [
    (42, 1, 1, (3, 0, 0, 0, 0), 'effective_button_on'),
    (43, 4, 0xbf000000, (0, 0, 0, 0, 0), 'effective_stick_x'),
    (44, 4, 0x3f400000, (0, 0, 0, 0, 0), 'effective_stick_y'),
    (45, 2, (1 << 64) - (1 << 31), (3, 0, 0, 0, 0), 'effective_command_flags'),
])
def test_v7_effective_inputs_preserve_types_and_origin(query, kind, value, args, name):
    extension = query_tlv(query, kind, value, args) + coverage_tlv() + tlv(6, struct.pack('<3I', 0, 0, 0))
    observation = decode(recording_v4(extension, version=9))['records'][0]['queries'][0]
    assert observation['name'] == name
    assert observation['provenance'] == 'game_consumed_input'
    assert observation['origin'] == 'unverified'
    assert observation['raw_value'] == str(value)
    assert observation['value'] == {42: True, 43: -.5, 44: .75, 45: -(1 << 31)}[query]
    if query == 42:
        assert observation['button_name'] == 'guard'
    if query == 45:
        assert observation['arguments'] == {'category': 3}
    with pytest.raises(ValueError, match='Unsupported'):
        decode(recording_v4(extension, version=8))


@pytest.mark.parametrize('query,kind,value,args', [
    (42, 1, 2, (0, 0, 0, 0, 0)), (42, 1, 1, (4, 0, 0, 0, 0)),
    (43, 4, 0x7fc00000, (0, 0, 0, 0, 0)), (44, 4, 0, (1, 0, 0, 0, 0)),
    (45, 2, 0, (4, 0, 0, 0, 0)), (45, 4, 0, (0, 0, 0, 0, 0)),
    (46, 4, 0, (0, 0, 0, 0, 0)),
])
def test_v7_effective_inputs_reject_invalid_values_and_selectors(query, kind, value, args):
    extension = query_tlv(query, kind, value, args) + coverage_tlv() + tlv(6, struct.pack('<3I', 0, 0, 0))
    with pytest.raises(ValueError, match='Unsupported'):
        decode(recording_v4(extension, version=8))


def test_v7_participant_effective_input_coverage_distinguishes_partial_from_complete():
    observations = [query_tlv(42, 1, 0, (button, 0, 0, 0, 0)) for button in (0, 1, 2, 3, 5, 6, 7, 8, 9)]
    observations += [query_tlv(query, 4, 0) for query in (43, 44)]
    observations += [query_tlv(45, 2, 0, (category, 0, 0, 0, 0)) for category in range(4)]
    tail = coverage_tlv() + tlv(6, struct.pack('<3I', 0, 0, 0))
    for complete, extension in [(0, observations[0] + tail), (1, b''.join(observations) + tail)]:
        data = bytearray(recording_v4(extension, version=9))
        struct.pack_into('<H', data, 256 + 4 + 29, 1)
        struct.pack_into('<I', data, 256, struct.unpack_from('<I', data, 256)[0] + 4)
        data[256 + 4 + 37:256 + 4 + 37] = struct.pack('<I', 42)
        struct.pack_into('<Q', data, 48, len(data))
        participant = decode(bytes(data))['summary']['participants'][0]
        assert participant['object'] == 42
        assert participant['effective_input_samples'] == 1
        assert participant['effective_input_complete_samples'] == complete


@pytest.mark.parametrize('radius,status,effective,valid', [(2.5, 0, 2, True), (-1., 0, 0, False), (2., 3, 0, False)])
def test_hurtbox_capsules_preserve_local_geometry_and_reject_invalid_state(radius, status, effective, valid):
    detail = tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, 6, 1, 1, 0,
                               0, 7, 123, 1., 2., 3., 4., 5., 6., radius, 0., 0., 0., 0.,
                               status, effective, 0, 0, 0))
    data = recording_v4(coverage_tlv() + detail + tlv(6, bytes(12)))
    if not valid:
        with pytest.raises(ValueError, match='geometry'):
            decode(data)
        return
    result = decode(data)['records'][0]['geometry'][0]
    assert result['kind'] == 'hurtbox'
    assert result['coordinate_space'] == 'local'
    assert result['values'] == {'start': [1., 2., 3.], 'end': [4., 5., 6.], 'radius': 2.5,
                                'bone': '0x7b', 'raw_status': 0, 'effective_status': 2, 'group': 0, 'part': 7}


@pytest.mark.parametrize('query,kind,value,name', [
    (82, 4, 60.0, 'native_frame_delta'), (83, 3, 0, 'remaining_match_frames'),
    (84, 1, 1, 'stage_gimmick'), (85, 4, 0.0, 'stage_scroll_x'),
    (88, 3, 0, 'active_item_count'),
])
def test_stage_timing_and_item_queries_preserve_raw_values(query, kind, value, name):
    raw = struct.unpack('<I', struct.pack('<f', value))[0] if kind == 4 else value
    result = decode(recording_v4(query_tlv(query, kind, raw) + coverage_tlv()))['records'][0]['queries'][0]
    assert result['name'] == name
    assert result['value'] == (value if kind in (1, 4) else str(value))


def test_hurtbox_report_tracks_fighter_and_consecutive_vulnerability_changes():
    from workbench_battle import native_state_report
    rows = []
    for update, status in [(1, 0), (2, 2), (4, 3)]:
        rows.append({'update': str(update), 'time_us': update * 16000, 'fighters': [{'id': 42, 'kind': 7, 'combat_state_available': False}],
                     'queries': [], 'geometry': [{'kind': 'hurtbox', 'availability': 'available',
                     'object': 42, 'values': {'group': 0, 'part': 3, 'raw_status': status,
                                             'effective_status': status}}], 'losses': []})
    report = native_state_report(rows, {}, {})
    assert report['hurtbox_validation_complete'] is False
    fighter = report['hurtbox_fighters'][0]
    assert fighter['fighter_kind'] == 7
    assert fighter['parts'] == [3]
    assert fighter['effective_statuses'] == [0, 2, 3]
    assert fighter['consecutive_status_changes'] == 1


def test_grab_capsule_preserves_world_geometry_and_target_restrictions():
    detail = tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, 7, 1, 1, 0,
                               0, 0, 123, 1., 2., 3., 4., 5., 6., 5., 0., 0., 0., 0.,
                               230, 3, 0, 0, 0))
    result = decode(recording_v4(coverage_tlv() + detail + tlv(6, bytes(12))))['records'][0]['geometry'][0]
    assert result['kind'] == 'grab'
    assert result['coordinate_space'] == 'world'
    assert result['values']['end'] == [4., 5., 6.]
    assert result['values']['target_status'] == 230
    assert result['values']['situation_mask'] == 3
    report = decode(recording_v4(coverage_tlv() + detail + tlv(6, bytes(12))))['summary']['native_state_validation']
    capability = next(c for c in report['capabilities'] if c['id'] == 'grab_geometry_and_target_filters')
    assert capability['status'] == 'observed'
    assert capability['validation'] == 'untested'


def geometry_tlv(kind=1, availability=1, source=1, values=None, elapsed=100):
    values = values if values is not None else (1., 2., 3., 4., 5., 6., 7., 8., 0., 1., 1.)
    return tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, elapsed, kind, availability, source, 0,
                              2, 0, 123, *values, 45, 90, 0, 20, 0))


@pytest.mark.parametrize('query,name', [
    (62, 'attack_part_size'), (63, 'shield_group_count'),
    (64, 'reflector_group_count'), (65, 'absorber_group_count'),
    (66, 'search_active_part_count'),
])
def test_collision_module_metadata_preserves_raw_counts_without_geometry(query, name):
    extension = query_tlv(query, 3, 7) + coverage_tlv() + tlv(6, bytes(12))
    row = decode(recording_v4(extension, version=9))['records'][0]
    observation = row['queries'][0]
    assert observation['name'] == name
    assert observation['value'] == '7'
    assert observation['arguments'] == {}
    assert row['geometry'] == []
    with pytest.raises(ValueError, match='value type'):
        decode(recording_v4(query_tlv(query, 4, 0) + coverage_tlv(), version=9))


def test_expanded_capture_preserves_all_queries_and_geometry():
    extension = (query_tlv() * 1100 + coverage_tlv()
                 + geometry_tlv() * 512 + tlv(6, bytes(12)))
    row = decode(recording_v4(extension, version=9))['records'][0]
    assert len(row['queries']) == 1100
    assert len(row['geometry']) == 512


def test_geometry_timestamp_can_set_recording_duration():
    extension = coverage_tlv() + geometry_tlv(elapsed=160) + tlv(6, bytes(12))
    data = bytearray(recording_v4(extension, version=9))
    struct.pack_into('<Q', data, 96, 160)
    result = decode(bytes(data))
    assert result['summary']['duration_us'] == 160
    assert result['records'][0]['time_us'] == 100
    assert result['records'][0]['geometry'][0]['time_us'] == '160'


def test_attached_controller_preserves_later_mapped_timestamp():
    controller = tlv(2, struct.pack('<iIQQBQ', 0, 42, 10, 120, 43, 160) + bytes(64))
    extension = controller + coverage_tlv() + tlv(6, bytes(12))
    data = bytearray(recording_v4(extension, version=9))
    struct.pack_into('<Q', data, 96, 160)
    result = decode(bytes(data))
    assert result['summary']['duration_us'] == 160
    packet = result['records'][0]['controllers'][0]
    assert (packet['object'], packet['update'], packet['time_us'], packet['mapped_time_us']) == (42, '10', '120', '160')


def test_v6_geometry_details_decode_with_explicit_spaces_availability_and_coverage():
    absent = tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, 3, 2, 1, 0,
                                0, 0, 0, *([0.] * 11), 0, 0, 0, 0, 0))
    extension = coverage_tlv() + geometry_tlv() + absent + tlv(6, struct.pack('<3I', 2, 4, 1))
    result = decode(recording_v4(extension, version=9))
    row = result['records'][0]
    assert row['geometry'][0]['coordinate_space'] == 'local'
    assert row['geometry'][0]['values']['radius'] == 7
    assert row['geometry'][0]['values']['angle'] == 45
    assert row['geometry'][1]['coordinate_space'] == 'world'
    assert row['geometry'][1]['values'] is None
    assert row['geometry'][1]['availability'] == 'absent'
    assert row['geometry_coverage']['deduplicated'] == 4


@pytest.mark.parametrize('detail', [geometry_tlv(kind=4), geometry_tlv(source=2),
                                   geometry_tlv(availability=2), geometry_tlv(values=[float('nan')] * 11),
                                   geometry_tlv() * 257 + b"\x01"])
def test_v6_geometry_invalid_values_and_bounds_are_rejected(detail):
    with pytest.raises(ValueError):
        decode(recording_v4(coverage_tlv() + detail + tlv(6, bytes(12)), version=9))


@pytest.mark.parametrize('kind,status,node', [(4, 1, 123), (4, 0, 0), (5, 2, 0)])
def test_v8_indexed_combat_details_are_not_presented_as_volumes(kind, status, node):
    detail = tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, kind, 1, 1, 0,
                                0, 0, node, *([0.] * 11), status, 0, 0, 0, 0))
    extension = coverage_tlv() + detail + tlv(6, bytes(12))
    result = decode(recording_v4(extension, version=9))['records'][0]['geometry'][0]
    assert result['coordinate_space'] == 'not_geometry'
    assert result['source'] == 'bounded_indexed_native'
    assert result['values']['active'] == bool(status) if kind == 4 else result['values']['status'] == status
    with pytest.raises(ValueError, match='Unsupported'):
        decode(recording_v4(extension, version=8))


def test_v6_geometry_coverage_required_and_old_versions_reject_new_details():
    with pytest.raises(ValueError):
        decode(recording_v4(coverage_tlv() + geometry_tlv(), version=9, geometry_coverage=False))
    with pytest.raises(ValueError):
        decode(recording_v4(coverage_tlv() + geometry_tlv(), version=9, geometry_coverage=False))


def test_records_and_events_can_be_paged_independently(tmp_path):
    logs = BattleLogs(app(tmp_path))
    identity = logs.archive(recording(samples=300))['id']
    events = logs.get(identity, part='events', event_type='damage', event_index=142)
    assert events['event_start'] == 100
    assert any(event['index'] == 142 for event in events['events'])
    assert 'records' not in events and 'summary' not in events
    records = logs.get(identity, part='records', time_us=16_667 * 142)
    assert records['records'][0]['index'] == 142
    assert 'events' not in records and 'summary' not in records
    with pytest.raises(ValueError, match='Invalid battle log page'):
        logs.get(identity, part='invalid')


def test_library_skips_invalid_entries_and_checks_archive_identity(tmp_path):
    logs = BattleLogs(app(tmp_path))
    identity = logs.archive(recording(samples=2))['id']
    (logs.directory / 'not-an-archive.bin').write_bytes(b'ignored')
    (logs.directory / ('1' * 64 + '.bin')).mkdir()
    (logs.directory / ('2' * 64 + '.bin')).symlink_to('missing.bin')
    assert [entry['id'] for entry in logs.library()['logs']] == [identity]
    logs.path(identity).write_bytes(recording(samples=3))
    with pytest.raises(ValueError, match='archive ID'):
        BattleLogs(app(tmp_path)).get(identity)


def test_switch_report_and_match_catalog_survive_restart_and_duplicate_import(tmp_path):
    name = 'battle_2026-12-16_08-30-40_UTC_match-7_stage-2_0m00s_ended.bin'
    report = (b'generation=7\nretained_observations=3\nomitted_observations=0\ncapture_gaps=0\n'
              b'gap_microseconds=0\nbuffer_full_drops=0\nincomplete_fighter_states=2\n')

    class FTP:
        def __enter__(self): return self
        def __exit__(self, *args): pass
        def cwd(self, path): assert path == '/ultimate/kirby_assist/battle_logs'
        def retrlines(self, command, receive):
            for suffix in ('', '.quality.txt', '.tmp', '.quality.txt.tmp'):
                receive(name + suffix)
        def retrbinary(self, command, receive):
            receive({'RETR ' + name: recording(), 'RETR ' + name + '.quality.txt': report}[command])

    logs = BattleLogs(app(tmp_path, False))
    logs.words = {'fighters': {6: 'Kirby'}}
    with patch('sequence_transfer.connect', return_value=FTP()):
        listing = logs.perform({'operation': 'list', 'target': 'switch2'})
        assert listing['files'] == [name] and listing['reports'] == []
        result = logs.perform({'operation': 'download', 'target': 'switch2', 'name': name, 'include_report': True})
    logs.perform({'operation': 'import', 'name': 'Local match 7.bin', 'content': base64.b64encode(recording()).decode()})
    reopened = BattleLogs(app(tmp_path))
    entry, = reopened.library()['logs']
    assert entry['sources'] == [{'name': 'Local match 7.bin', 'target': None}, {'name': name, 'target': 'switch2'}]
    assert entry['finish'] == 'Ended' and entry['stage'] == 2 and entry['fighters'] == ['Kirby']
    assert entry['has_report'] and 'quality' not in entry
    assert reopened.get(result['id'])['summary']['quality']['fallback_records'] == '3'
    assert reopened.read_raw(result['id']) == recording()


def test_mismatched_report_does_not_discard_valid_binary(tmp_path):
    logs = BattleLogs(app(tmp_path))
    result = logs.archive(recording(), report=b'generation=123\nretained_observations=3\n')
    assert result['summary']['quality']['fallback_records'] == '3'
    assert any('ignored' in warning for warning in result['summary']['warnings'])
    assert logs.read_raw(result['id']) == recording()
    logs.path(result['id']).write_bytes(b'bad')
    with pytest.raises(ValueError, match='archive ID'):
        logs.read_raw(result['id'])


def test_legacy_archive_header_and_lazy_fighter_index(tmp_path):
    logs = BattleLogs(app(tmp_path))
    identity = logs.archive(recording())['id']
    logs.path(identity).with_suffix('.catalog.json').unlink()
    reopened = BattleLogs(app(tmp_path))
    entry, = reopened.library()['logs']
    assert entry['generation'] == '7' and entry['duration_us'] == 33334
    reopened.words = {'fighters': {6: 'Kirby'}}
    reopened.get(identity)
    assert reopened.library()['logs'][0]['fighters'] == ['Kirby']


def test_local_report_import_and_missing_quality_fields(tmp_path):
    logs = BattleLogs(app(tmp_path))
    raw = recording()
    request = dict(operation='import', content=base64.b64encode(raw).decode(), name='example.bin',
                   report='generation=7\nretained_observations=3\nomitted_observations=0\n'
                          'capture_gaps=0\ngap_microseconds=0\nbuffer_full_drops=0\n')
    result = logs.perform(request)
    assert result['summary']['quality']['generation'] == '7'
    assert logs.perform({**request, 'report': 'x' * 8193})['summary']['quality'] == result['summary']['quality']


def test_counter_report_round_trip_across_large_catalog_and_ftp(tmp_path):
    count = 6500
    raw = recording(samples=count, inputs=False)
    counters = ','.join(['4294967295', '1', '-'] + [str(1000000000 + i) for i in range(count - 3)])
    raw = with_ticks(raw, [None if value == '-' else int(value) for value in counters.split(',')])
    report = (f'generation=7\nretained_observations={count}\nomitted_observations=0\ncapture_gaps=0\n'
              f'gap_microseconds=0\nbuffer_full_drops=0\nglobal_counter_skipped=1\n'
              f'global_counter_by_record={counters}\nfallback_records=1\n')
    assert len(report) > 65536

    class FTP:
        def __enter__(self): return self
        def __exit__(self, *args): pass
        def cwd(self, path): pass
        def retrbinary(self, command, receive):
            data = report.encode() if command.endswith('.quality.txt') else raw
            for offset in range(0, len(data), 8192):
                receive(data[offset:offset + 8192])

    with patch('sequence_transfer.connect', return_value=FTP()):
        remote = BattleLogs(app(tmp_path / 'remote', False)).perform(
            dict(operation='download', target='switch2', name='test.bin', include_report=True))
    assert remote['summary']['quality']['global_counter_by_record'] == counters
    logs = BattleLogs(app(tmp_path))
    result = logs.perform(dict(operation='import', content=base64.b64encode(raw).decode(), report=report))
    identity = result['id']
    assert result['summary']['quality']['global_counter_by_record'] == counters
    reopened = BattleLogs(app(tmp_path))
    assert reopened.library()['logs'][0]['has_report']
    assert reopened.get(identity)['summary']['quality']['global_counter_by_record'] == counters
    assert logs.path(identity).with_suffix('.catalog.json').stat().st_size < 8192


@pytest.mark.parametrize('ticks', ['12,13', '12,-,4294967296', '12,-1,13', '12,,13', '0,1,2,3'])
def test_invalid_counter_index_keeps_binary_without_report(tmp_path, ticks):
    logs = BattleLogs(app(tmp_path))
    report = ('generation=7\nretained_observations=3\nomitted_observations=0\ncapture_gaps=0\n'
              f'gap_microseconds=0\nbuffer_full_drops=0\nglobal_counter_by_record={ticks}\n')
    result = logs.archive(recording(), report=report.encode())
    assert result['summary']['quality']['fallback_records'] == '3'
    assert result['summary']['count'] == 3


@pytest.mark.parametrize('situation,gap,expected', [(-1, False, [2]), (-1, True, []), (0, False, [])])
def test_stock_change_after_identity_only_sample(situation, gap, expected):
    data = bytearray(recording(inputs=False, gap=gap))
    second = 256 + struct.unpack_from('<I', data, 256)[0]
    fighter = second + 49
    struct.pack_into('<i', data, fighter + 24, situation)
    struct.pack_into('<H', data, fighter + 72, 447)  # Only stock count is missing.
    del data[fighter + 110:fighter + 118]
    struct.pack_into('<I', data, second, struct.unpack_from('<I', data, second)[0] - 8)
    struct.pack_into('<Q', data, 48, len(data))
    parsed = decode(data)
    assert 'stocks' not in parsed['records'][1]['fighters'][0]
    assert [e['index'] for e in parsed['events'] if e['type'] == 'stock'] == expected


def tlv_kinds(data):
    offset = 0
    while offset + 6 <= len(data):
        kind, length = struct.unpack_from('<HI', data, offset)
        yield kind
        offset += 6 + length


def with_ticks(data, ticks):
    data = bytearray(data)
    offset = 256
    for tick in ticks:
        data[offset + 32] = (data[offset + 32] & ~16) | (16 if tick is not None else 0)
        struct.pack_into('<I', data, offset + 37, tick or 0)
        offset += struct.unpack_from('<I', data, offset)[0]
    assert offset == len(data)
    return bytes(data)


@pytest.mark.parametrize('version', range(1, 9))
def test_only_current_recording_version_is_supported(version):
    data = bytearray(recording())
    struct.pack_into('<H', data, 8, version)
    with pytest.raises(ValueError, match='Unsupported'):
        decode(data)


def test_inline_ticks_preserve_unknown_wrap_and_skipped_counts():
    parsed = decode(with_ticks(recording(samples=5), [None, 0xffffffff, 0, 3, None]))
    assert [row['global_counter'] for row in parsed['records']] == [None, 0xffffffff, 0, 3, None]
    assert parsed['summary']['quality']['fallback_records'] == '2'
    assert parsed['summary']['quality']['global_counter_skipped'] == '2'
    assert parsed['summary']['quality']['observation_coverage_complete'] == 'false'


def test_quality_counters_are_self_contained_and_checked_against_ticks():
    raw = bytearray(with_ticks(recording(samples=2), [1, 3]))
    struct.pack_into('<16Q', raw, 128, 1, 1, 0, 0, 0, 2, 3, 0, 0, 2, 16667, 0, 0, 0, 60, 0)
    quality = decode(raw)['summary']['quality']
    assert quality['incomplete_fighter_states'] == '2'
    assert quality['unresolved_roster_entries'] == '3'
    assert quality['supplemental_detail_stride'] == '60'
    struct.pack_into('<Q', raw, 136, 0)
    with pytest.raises(ValueError, match='counter summary'):
        decode(raw)


@pytest.mark.parametrize('offset,value', [(128, 2), (248, 1), (216, 1)])
def test_quality_availability_reserved_and_omission_fields_are_checked(offset, value):
    raw = bytearray(recording(samples=1))
    struct.pack_into('<Q', raw, 128, 1)
    struct.pack_into('<Q', raw, offset, value)
    with pytest.raises(ValueError, match='quality|omission'):
        decode(raw)


def test_unknown_tick_payload_cannot_claim_a_counter():
    raw = bytearray(recording(samples=1))
    struct.pack_into('<I', raw, 256 + 37, 1)
    with pytest.raises(ValueError, match='Unavailable global counter'):
        decode(raw)


@pytest.mark.parametrize('controller', [8, 99, 0xffffffff])
def test_input_metadata_rejects_out_of_range_controller_identity(controller):
    raw = bytearray(recording_v4(options=2))
    raw += struct.pack('<IB', controller, 0)
    struct.pack_into('<I', raw, 256, 46)
    struct.pack_into('<Q', raw, 48, len(raw))
    with pytest.raises(ValueError, match='controller identity'):
        decode(raw)

def test_extended_reader_preserves_commands_signed_controls_and_all_transition_words():
    extra = (query_tlv(201, 3, 1, (0x1e000000, 64, 0, 0, 0))
             + query_tlv(201, 3, 1 << 63, (0x1e000040, 64, 0, 0, 0))
             + query_tlv(201, 3, 1 << 38, (0x1e000080, 39, 0, 0, 0))
             + query_tlv(203, 2, (1 << 64) - 1)
             + query_tlv(252, 3, 42, (0, 140, 1, 0, 0))
             + query_tlv(260, 1, 1, (7, 0, 0, 0, 0)))
    reads = decode(recording_v4(extra + coverage_tlv()))['records'][0]['queries']
    assert [r['enabled_terms'] for r in reads[:3]] == [['wait'], ['cont_item_swing_3'], ['cont_attack_squat']]
    assert reads[3]['value'] == -1 and reads[3]['provenance'] == 'game_consumed_input'
    assert reads[4]['provenance'] == 'attack_command'
    assert reads[4]['arguments'] == {'sequence': '0', 'age_us': '140', 'tick_known': True, 'tick': 0}
    assert reads[5]['value'] is True and reads[5]['arguments']['attack_slot'] == 7


@pytest.mark.parametrize('query,value,args', [
    (201, 1 << 39, (0x1e000080, 39, 0, 0, 0)),
    (201, 1, (0x1e000002, 64, 0, 0, 0)),
    (252, 43, (0, 0, 1, 0, 0)),
    (252, 42, (0, 0, 0, 42, 0)),
])
def test_extended_reader_rejects_incoherent_masks_and_commands(query, value, args):
    with pytest.raises(ValueError, match='transition mask|ATTACK source'):
        decode(recording_v4(query_tlv(query, 3, value, args) + coverage_tlv()))
