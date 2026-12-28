import base64
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import struct
from types import SimpleNamespace
from unittest.mock import patch

import pytest

from workbench_battle import BattleLogs, MAX_BYTES, decode


def recording(samples=3, gap=False, inputs=True):
    rows = []
    for index in range(samples):
        elapsed = index * (300_000 if gap else 16_667)
        body = struct.pack('<QQQIBHHI', 7, index + 10, elapsed, 42, (3 if inputs else 1) | 4, 1, 1, 0)
        body += struct.pack('<iI', 2, 42)
        body += struct.pack('<IiQiiiQ8fBBHH', 42, 6, 0, index, max(0, index - 1), 0,
                            0x123456789abcdef0, index, 1, index * 3, 4, 1, 0, 0, index * 10,
                            0, 1, 5, 511)
        body += struct.pack('<Qfi2f2iiQ', 2, 1.5, 4, 40, 50, 1, 2, 0, max(0, 3 - index))
        body += struct.pack('<i3fBHBIi', 2, -1, 1.25, 45, 5, 0x8001, 2, 99, 4)
        body += struct.pack('<B4fQ', 4, 12, 30, -1, 0, 77)
        if inputs:
            body += struct.pack('<IBQ6f', 1, 1, 0xffffffffffffffff, .2, .3, .4, .5, .6, .7)
        body += struct.pack('<IIiQi5fH', 1, 0x10000001, 19, 42, 4, 1, 2, 3, -4, 5, 3)
        rows.append(struct.pack('<I', len(body) + 4) + body)
    length = 256 + sum(map(len, rows))
    header = bytearray(256)
    header[:8] = b'KBRYREC\0'
    struct.pack_into('<HHBBB', header, 8, 9, 256, 1, int(inputs) | (2 if gap else 0) | 16, 1)
    header[120] = 0b10000100
    struct.pack_into('<13Q', header, 16, MAX_BYTES, 100_000, 7, samples, length, 0, int(gap),
                     300_000 if gap else 0, 10 if samples else 0, samples + 9 if samples else 0,
                     (samples - 1) * (300_000 if gap else 16_667) if samples else 0, 0, 0)
    return bytes(header) + b''.join(rows)


def test_stream_rotation_is_distinct_from_an_interruption_or_result():
    data = bytearray(recording())
    data[13] &= ~16
    data[120] = 0
    data[14] = 6
    summary = decode(bytes(data))['summary']
    assert summary['finish'] == 'Continued'
    assert summary['winner_entries'] is None
    assert summary['quality']['observation_coverage_complete'] == 'false'
    assert any('next part' in warning for warning in summary['warnings'])
    data[14] = 2
    assert decode(bytes(data))['summary']['finish'] == 'Interrupted'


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
    data = recording()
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


def pack_recording(raw):
    header = bytearray(raw[:256])
    header[8] = 10
    body = raw[256:]
    # Encode zero runs as overlapping copies of one literal zero.
    packed = bytearray(header)
    while body:
        count = min(len(body) - len(body.lstrip(b'\0')), 132)
        if count >= 6:
            packed.extend([0, 0, 128 + count - 5, 1, 0])
            body = body[count:]
        else:
            size = min(128, body.find(bytes(6)) if bytes(6) in body else len(body))
            packed.append(size - 1)
            packed.extend(body[:size])
            body = body[size:]
    return bytes(packed)


def test_packed_recording_preserves_records_and_hashes_stored_bytes():
    raw = recording(samples=1)
    packed = pack_recording(raw)
    header = packed[:256]
    result = decode(packed)
    assert result['records'] == decode(raw)['records']
    assert result['summary']['version'] == 10
    assert result['summary']['recording_sha256'] == hashlib.sha256(packed).hexdigest()
    for bad in (packed[:-1], header + b'\x80\0\0', header + b'\x80\x01\0', header + b'\x7f'):
        with pytest.raises(ValueError, match='packed battle'):
            decode(bytes(bad))


def match_chunk(update, continued=False, generation=7):
    raw = bytearray(recording(samples=1))
    struct.pack_into('<Q', raw, 32, generation)
    struct.pack_into('<QQ', raw, 80, update, update)
    struct.pack_into('<QQ', raw, 260, generation, update)
    if continued:
        raw[13] &= ~16
        raw[120] = 0
        raw[14] = 6
    return bytes(raw)


def match_bytes(*chunks):
    return b'KBRYSET\0' + b''.join(struct.pack('<II', i, len(raw)) + raw for i, raw in enumerate(chunks))


def test_streamed_match_coverage_and_block_import(tmp_path, monkeypatch):
    from battle_coverage import read_parts
    first, second = bytearray(match_chunk(10, True)), bytearray(match_chunk(12))
    # Exercise the whole-file vs. per-chunk limit without a large fixture.
    monkeypatch.setattr('workbench_battle.MAX_BYTES', len(first))
    for chunk in (first, second):
        struct.pack_into('<Q', chunk, 16, len(first))
    chunks = [bytes(first), pack_recording(bytes(second))]
    raw = match_bytes(*chunks)
    path = tmp_path / 'match.bin'
    path.write_bytes(raw)
    parts = list(read_parts([path]))
    assert [part['summary']['version'] for _, part in parts] == [9, 10]
    assert [part['records'][0]['update'] for _, part in parts] == ['10', '12']
    logs = BattleLogs(app(tmp_path))
    result = {}
    for offset in range(0, len(raw), 311):
        result = logs.perform(dict(operation='import-block', name=path.name, offset=offset,
                                   upload=result.get('upload'), final=offset + 311 >= len(raw),
                                   content=base64.b64encode(raw[offset:offset + 311]).decode()))
    assert logs.read_raw(result['id']) == chunks[0]
    assert result['parts'] == 2
    container = logs.directory / (hashlib.sha256(raw).hexdigest() + '.bin')
    expected = {container, container.with_suffix('.catalog.json')}
    assert set(logs.directory.iterdir()) == expected
    assert container.read_bytes() == raw
    reopened = BattleLogs(app(tmp_path))
    assert reopened.get(result['id'])['records'][0]['update'] == '10'
    assert {row['sources'][0]['part']: reopened.read_raw(row['id'])
            for row in reopened.library()['logs']} == {1: chunks[0], 2: chunks[1]}
    for row in reopened.library()['logs']:
        assert reopened.get(row['id'])['summary']['sources'] == row['sources']
    assert set(reopened.directory.iterdir()) == expected


def test_lossless_audit_export_preserves_packed_and_plain_parts(tmp_path):
    import gzip
    from battle_coverage import compress_archive, read_parts
    source = tmp_path / 'match.bin'
    output = tmp_path / 'match.bin.gz'
    source.write_bytes(match_bytes(match_chunk(1, True), pack_recording(match_chunk(2))))
    compress_archive(source, output)
    assert gzip.decompress(output.read_bytes()) == source.read_bytes()
    assert [data for _, data in read_parts([output])] == [data for _, data in read_parts([source])]
    with pytest.raises(FileExistsError):
        compress_archive(source, output)


def test_match_index_and_chunk_integrity_after_restart(tmp_path):
    import json
    logs = BattleLogs(app(tmp_path))
    raw = match_bytes(match_chunk(1, True), match_chunk(2))
    result = logs.archive(raw)
    identity = result['id']
    path = logs.path(identity)
    catalog = path.with_suffix('.catalog.json')
    entry = json.loads(catalog.read_bytes())
    path.write_bytes(raw[:40] + bytes([raw[40] ^ 1]) + raw[41:])
    reopened = BattleLogs(app(tmp_path))
    with pytest.raises(ValueError, match='archive ID'):
        reopened.read_raw(identity)
    with pytest.raises(ValueError, match='archive ID'):
        reopened.get(identity)
    path.write_bytes(raw)
    entry['chunks'][0]['offset'] += 1
    catalog.write_text(json.dumps(entry))
    reopened = BattleLogs(app(tmp_path))
    assert reopened.library()['total'] == 0
    with pytest.raises(ValueError, match='index'):
        reopened.read_raw(identity)


def test_streamed_match_rejects_bad_boundaries_before_archive(tmp_path):
    from battle_coverage import read_parts
    first, last = match_chunk(1, True), match_chunk(2)
    valid = match_bytes(first, last)
    logs = BattleLogs(app(tmp_path))
    path = tmp_path / 'match.bin'
    for raw in (match_bytes(), match_bytes(first), match_bytes(last, last), valid[:-1], valid + b'x',
                valid[:8] + struct.pack('<II', 1, len(first)) + valid[16:],
                valid[:8] + struct.pack('<II', 0, MAX_BYTES + 1),
                match_bytes(first, match_chunk(1)), match_bytes(first, match_chunk(2, generation=8))):
        path.write_bytes(raw)
        with pytest.raises(ValueError):
            list(read_parts([path]))
        with pytest.raises(ValueError):
            logs.perform(dict(operation='import', content=base64.b64encode(raw).decode()))
    assert logs.library()['total'] == 0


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


def test_current_format_results_context_and_coverage():
    result = decode(recording())
    assert result['summary']['winner_entries'] == [2, 7]
    assert result['records'][0]['fighters'][0]['battle']['capture_targets'] == [None, 99]
    assert result['records'][0]['fighters'][0]['battle']['active_attacks'] == 0x8001
    coverage = result['summary']['coverage']
    assert coverage['max_interval_us'] == 16_667
    assert coverage['update_holes'] == '0'
    assert result['records'][0]['fighters'][0]['surfaces'][0]['material'] == '77'
    assert result['records'][0]['objects'][0]['position'] == [1, 2, 3]
    assert coverage['unique_objects'] == 1
    assert coverage['surface_samples'] == 3
    assert result['records'][0]['objects'][0]['id'] == 0x10000001
    assert 'simulation-frame' in coverage['timing']


@pytest.mark.parametrize('field', ['result', 'context', 'surface', 'object_count', 'object_id'])
def test_current_format_corrupt_extensions_are_rejected(field):
    data = bytearray(recording(samples=1, inputs=False))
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


@pytest.mark.parametrize('mib', [1, 18, 24])
def test_v9_payload_limits_are_accepted(mib):
    data = bytearray(recording_v4(extension=coverage_tlv() + tlv(6, bytes(12)), version=9))
    struct.pack_into('<Q', data, 16, mib * 1024 * 1024)
    assert decode(bytes(data))['summary']['version'] == 9


def test_v9_payload_limit_above_twenty_four_mib_is_rejected():
    data = bytearray(recording_v4(extension=coverage_tlv() + tlv(6, bytes(12)), version=9))
    struct.pack_into('<Q', data, 16, 24 * 1024 * 1024 + 1)
    with pytest.raises(ValueError, match='payload limit mismatch'):
        decode(bytes(data))


def test_twenty_four_mib_import_limit(tmp_path):
    logs = BattleLogs(app(tmp_path))
    first = logs.perform({'operation': 'import', 'content': base64.b64encode(recording()).decode()})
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
    with pytest.raises(ValueError, match='Unknown game log operation'):
        logs.perform({'operation': 'list', 'target': 'switch1'})


def test_loss_event_filter_survives_archive_reload(tmp_path):
    logs = BattleLogs(app(tmp_path))
    archived = logs.archive(recording_v4(loss_tlv() + coverage_tlv(), version=9))
    reopened = BattleLogs(app(tmp_path))
    page = reopened.get(archived['id'], event_type='loss')
    assert page['event_total'] > 0
    assert all(event['type'] == 'loss' for event in page['events'])
    assert reopened.get(archived['id'], event_type='damage')['event_total'] == 0
    with pytest.raises(ValueError, match='Invalid game log page'):
        reopened.get(archived['id'], event_type='invented')


@pytest.mark.parametrize('operation', ['list', 'download'])
def test_device_fetch_removed(tmp_path, operation):
    logs = BattleLogs(app(tmp_path, False))
    with pytest.raises(ValueError, match='Unknown game log operation'):
        logs.perform(dict(operation=operation, target='switch1', name='test.bin'))
    assert logs.library()['logs'] == []


def tlv(kind, payload):
    return struct.pack('<HI', kind, len(payload)) + payload


def query_tlv(query=5, value_type=1, value=1, args=(0, 0, 0, 0, 0), update=10, elapsed=125, source=1, object_id=42):
    return tlv(1, struct.pack('<IQQHBB6Q', object_id, update, elapsed, query, value_type, source, *args, value))


def test_auto_react_decision_is_not_reported_as_a_roll_specific_trigger():
    decision = query_tlv(716, 3, 55, (12, 0, 1, 42, 1 << 7), object_id=0xffffffff)
    item, = decode(recording_v4(decision + coverage_tlv()))['records'][0]['queries']
    assert item['owner'] == 'AutoReact'


def test_mapper_decision_is_separate_from_native_feedback_and_identifies_the_actual_pad():
    decision = query_tlv(716, 3, 247, (0, 0, 1, 42, 1 << 10), object_id=0xffffffff)
    result = decode(recording_v4(decision + coverage_tlv()))
    item, = result['records'][0]['queries']
    assert item['source'] == 'assistance'
    assert item['arguments']['counter'] == 0
    assert item['arguments']['npad'] == 1
    assert item['owner'] == 'Posture'
    assert item['flags']['manual_tilt'] and not item['flags']['training_passthrough']
    for args in [(0, 8, 1, 42, 1), (0, 0, 8, 42, 1), (0, 0, 1, 42, 3), (0, 0, 1, 0xffffffff, 1)]:
        with pytest.raises(ValueError, match='Invalid mapper decision'):
            decode(recording_v4(query_tlv(716, 3, 247, args, object_id=0xffffffff) + coverage_tlv()))


def controller_tlv(flags=15, update=10, elapsed=130, index=0):
    state = struct.pack('<Q6f', 0xffffffffffffffff, -128, 127, 0, -1, .25, .75)
    return tlv(2, struct.pack('<iIQQB', index, 42, update, elapsed, flags)
               + state * (bool(flags & 1) + bool(flags & 2)))


def coverage_tlv(scope=7, drops=2, controller_drops=3, unavailable=4):
    return tlv(3, struct.pack('<4I', scope, drops, controller_drops, unavailable))


def recording_v4(extension=None, extension_length=None, options=8, version=9, geometry_coverage=True, objects=()):
    if extension is None:
        extension = query_tlv() + controller_tlv() + coverage_tlv()
    if geometry_coverage and options & 8 and not any(kind == 6 for kind in tlv_kinds(extension)):
        extension += tlv(6, bytes(12))
    if objects:
        options |= 4
    body = struct.pack('<QQQIBHHI', 7, 10, 100, 42, options, 0, 0, 0)
    if objects:
        body += struct.pack('<I', len(objects))
        for object_id, kind, mask, *status in objects:
            body += struct.pack('<IiQi5fH', object_id, kind, 42, status[0] if status else 1, 0, 0, 0, 0, 0, mask)
    if options & 8:
        body += struct.pack('<I', len(extension) if extension_length is None else extension_length) + extension
    row = struct.pack('<I', len(body) + 4) + body
    header = bytearray(recording(samples=0, inputs=False)[:256])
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
        if kind == 7 and length >= 24:
            duration = max(duration, struct.unpack_from('<Q', extension, start + 4)[0])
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


def synchronized_tlv(index=1, obj=42, entry=2, flick=1, valid=7, flags=2**64 - 1):
    physical = struct.pack('<Q6f', 1, -.5, .25, 0, 1, .25, .5)
    assisted = struct.pack('<Q6f', 2, 1, .25, 0, 0, .75, 1) if valid & 1 else bytes(32)
    mapped = struct.pack('<Q6f', 4, 127, -128, 0, 0, 0, 0) if valid & 4 else bytes(32)
    return tlv(0x7002, struct.pack('<IQiIIIIiBBQ', 99, 9, index, 32, 17, 3, obj, entry, flick, valid, flags)
               + physical + assisted + mapped)


def test_recorder_tlvs_keep_original_sample_identity_separate_from_transport():
    meta = tlv(0x7001, struct.pack('<16s16sI4I', b'13.0.5', b'1.2.3', 11, 2, 0, 4, 5))
    contact = tlv(0x7003, struct.pack('<IffB', 42, -2.5, 0, 1))
    raw = recording_v4(meta + synchronized_tlv() + contact + controller_tlv() + coverage_tlv())
    parsed = decode(raw)
    row, = parsed['records']
    metadata = parsed['summary']['recorder_metadata']
    assert (metadata['game_version'], metadata['recorder_version'], metadata['reader_abi']) == ('13.0.5', '1.2.3', 11)
    failures = parsed['summary']['quality_report']['critical_failures']
    assert failures['phase_unknown'] == 2 and failures['initial_fence_changed'] == 4
    assert failures['final_fence_changed'] == 5 and 'snapshot_rejected' not in failures
    assert row['ground_contacts'] == [dict(object=42, x=-2.5, y=0, passable=True)]
    assert len(row['controllers']) == 1 and row['controllers'][0]['update'] == '10'
    poll, = row['synchronized_inputs']
    assert (poll['global_counter'], poll['update'], poll['index']) == (99, '9', 1)
    assert (poll['object'], poll['entry'], poll['flick_jump']) == (42, 2, True)
    assert (poll['npad'], poll['style'], poll['controller_id']) == (32, 17, 3)
    assert poll['flags'] == '0xffffffffffffffff'
    assert poll['physical']['triggers'] == [.25, .5] and poll['assisted']['buttons'] == '0x2'
    assert poll['mapped']['sticks'] == [127, -128, 0, 0]


def test_query_diagnostics_and_training_are_explicit():
    issue = tlv(0x7004, struct.pack('<IHBI', 42, 54, 4, 2))
    raw = recording_v4(issue + query_tlv(53, object_id=0xffffffff) + coverage_tlv(unavailable=2))
    parsed = decode(raw)
    assert parsed['records'][0]['match_class'] == 'training'
    assert parsed['summary']['quality_report']['observations'] == [dict(
        object=42, query=54, name='fighter_is_cpu', reason='unverified_manager_or_entry', count=2, update='10')]
    with pytest.raises(ValueError, match='observation issue'):
        decode(recording_v4(tlv(0x7004, bytes(11)) + coverage_tlv()))


def test_online_modes_require_more_than_a_mode_word():
    from workbench_battle import _gameplay_evidence
    row = decode(recording_v4(query_tlv(53, value=0, object_id=0xffffffff)
                              + query_tlv(68, object_id=0xffffffff)
                              + query_tlv(70, 3, 0x07010200, object_id=0xffffffff)
                              + query_tlv(54, value=0) + query_tlv(54, value=0, object_id=43)
                              + query_tlv(469, value=0, object_id=0xffffffff) + coverage_tlv()))['records'][0]
    row['fighters'] = row['roster'] = [{'id': i, 'stopped': False} for i in (42, 43)]
    _gameplay_evidence(row)
    assert row['match_class'] == 'battle'
    row['synchronized_inputs'] = [{'object': None}]
    _gameplay_evidence(row)
    assert row['match_class'] == 'spectating_candidate'
    row['synchronized_inputs'] = [{'object': 42}]
    row['queries'][2]['value'] = str(0x07010101)
    row['queries'][4]['value'] = True
    _gameplay_evidence(row)
    assert row['match_class'] == 'matchmaking_warmup_candidate'


def test_recovery_does_not_invent_missing_transition_masks():
    row = decode(recording())['records'][0]
    recovery = row['fighters'][0]['recovery']
    assert recovery['jumps_remaining'] == 1
    assert recovery['up_special_term'] is None and recovery['air_dodge_term'] is None


def test_synchronized_input_optional_states_and_limits():
    poll = synchronized_tlv(obj=0xffffffff, entry=-1, flick=255, valid=0, flags=0)
    row, = decode(recording_v4(poll * 64, geometry_coverage=False))['records']
    assert not row['controllers'] and len(row['synchronized_inputs']) == 64
    assert all(row['synchronized_inputs'][0][key] is None
               for key in ('object', 'entry', 'flick_jump', 'assisted', 'flags', 'mapped'))
    with pytest.raises(ValueError, match='synchronized input'):
        decode(recording_v4(poll * 65, geometry_coverage=False))


@pytest.mark.parametrize('detail', [
    tlv(0x7001, bytes(51)), tlv(0x7001, bytes(52)) * 2, tlv(0x7001, b'v\0X' + bytes(49)),
    tlv(0x7002, bytes(141)), synchronized_tlv(valid=8), synchronized_tlv(index=8),
    synchronized_tlv(flick=2), synchronized_tlv(entry=-2), synchronized_tlv(valid=5),
    synchronized_tlv(obj=0xffffffff), synchronized_tlv(obj=0xffffffff, entry=-1),
    synchronized_tlv(valid=0, flags=0)[:-1] + b'\x01', tlv(0x7003, bytes(12)),
    tlv(0x7003, struct.pack('<IffB', 42, 0, float('nan'), 1)), tlv(0x7003, bytes(12) + b'\x02'),
])
def test_invalid_recorder_tlvs_are_rejected(detail):
    with pytest.raises(ValueError):
        decode(recording_v4(detail + coverage_tlv()))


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


def test_record_without_extension_has_no_capture_details():
    row = decode(recording_v4(options=0))['records'][0]
    assert row['queries'] == [] and row['controllers'] == [] and row['capture_coverage'] is None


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


@pytest.mark.parametrize('with_coverage', [False, True], ids=['base', 'coverage'])
def test_absent_query_and_loss_evidence_remains_absent(with_coverage):
    data = recording_v4(coverage_tlv()) if with_coverage else recording()
    result = decode(data)
    assert all(row['queries'] == [] and row['losses'] == [] for row in result['records'])
    assert not any(event['type'] == 'loss' for event in result['events'])


def loss_tlv(reason=1, domain=1, flags=7, reserved=0, count=1, generation=7,
             first_update=10, last_update=10, first_time=100, last_time=100, queries=0, controllers=0):
    return tlv(4, struct.pack('<BBHI6Q2I', reason, domain, flags, reserved, count, generation,
                              first_update, last_update, first_time, last_time, queries, controllers))


def test_quality_separates_auxiliary_gaps_and_excluded_scope_from_lost_input():
    excluded = loss_tlv(reason=6, domain=8, flags=1, count=0, first_update=0,
                        last_update=0, first_time=0, last_time=0)
    raw = recording_v4(excluded + coverage_tlv(drops=2, controller_drops=3, unavailable=4))
    report = decode(raw)['summary']['quality_report']
    assert report['critical_failures']['controller_dropped'] == 3
    assert report['optional_failures'] == {'unavailable_queries': 4, 'query_dropped': 2, 'loss_excluded_scope': 1}
    assert report['loss_reasons'][0]['severity'] == 'optional'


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
    data = bytearray(recording(samples=3))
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
    assert any(event['type'] == 'stock' for event in result['events']) == (mode == 'scope')
    assert any(event['type'] == 'loss' for event in result['events']) == (mode not in ('header', 'header_reason'))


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
    (42, 1, 2, (0, 0, 0, 0, 0)), (42, 1, 1, (18, 0, 0, 0, 0)),
    (43, 4, 0x7fc00000, (0, 0, 0, 0, 0)), (44, 4, 0, (1, 0, 0, 0, 0)),
    (45, 2, 0, (4, 0, 0, 0, 0)), (45, 4, 0, (0, 0, 0, 0, 0)),
    (46, 4, 0, (0, 0, 0, 0, 0)),
])
def test_v7_effective_inputs_reject_invalid_values_and_selectors(query, kind, value, args):
    extension = query_tlv(query, kind, value, args) + coverage_tlv() + tlv(6, struct.pack('<3I', 0, 0, 0))
    with pytest.raises(ValueError, match='Unsupported'):
        decode(recording_v4(extension, version=8))


def test_v9_native_button_set_and_extended_battle_fields():
    buttons = b''.join(query_tlv(42, 1, 1, (index, 0, 0, 0, 0)) for index in range(18))
    extra = (query_tlv(449, 4, 0xbf000000) + query_tlv(464, 3, 0x40000001)
             + query_tlv(469, 1, 1) + query_tlv(473, 2, 0))
    queries = decode(recording_v4(buttons + extra + coverage_tlv()))['records'][0]['queries']
    assert queries[4]['button_name'] == 'smash'
    assert [q['button_name'] for q in queries[10:18]] == [
        'jump_mini', 'cstick_on', 'flick_jump', 'stock_share', 'attack_raw',
        'special_raw', 'guard_hold', 'special_raw2']
    assert queries[18]['provenance'] == 'game_consumed_input'
    assert queries[18]['value'] == -.5
    assert queries[19]['name'] == 'held_item_id'
    assert queries[19]['arguments'] == {'slot': 0}
    assert queries[20]['name'] == 'time_limit_enabled'
    assert queries[21]['name'] == 'fighter_entry_id'
    for args in ((18, 0, 0, 0, 0), (4, 1, 0, 0, 0)):
        with pytest.raises(ValueError, match='Invalid effective input'):
            decode(recording_v4(query_tlv(42, 1, 1, args) + coverage_tlv()))


def test_v7_participant_effective_input_coverage_distinguishes_partial_from_complete():
    observations = [query_tlv(42, 1, 0, (button, 0, 0, 0, 0)) for button in range(18)]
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
    assert 'incomplete_grab_capture' in report['blockers']
    assert capability['status'] == 'observed'
    assert capability['validation'] == 'untested'


@pytest.mark.parametrize('args', [(), (2,), (0, 3), (2, 0, 1), (0, 0, 0, 12), (0, 0, 0, 0, 2**64-1)])
def test_compact_query_matches_original_including_implicit_update(args):
    original = query_tlv(args=args + (0,) * (5 - len(args)))
    compact = tlv(7, struct.pack('<IQHBBQ', 42, 125, 5, 1, 1, 1) + struct.pack(f'<{len(args)}Q', *args))
    row = decode(recording_v4(original + compact + coverage_tlv()))['records'][0]
    assert row['queries'][0] == row['queries'][1]


@pytest.mark.parametrize('tail', [bytes(1), bytes(8), bytes(48)])
def test_compact_query_rejects_invalid_argument_bytes(tail):
    compact = tlv(7, struct.pack('<IQHBBQ', 42, 125, 5, 1, 1, 1) + tail)
    with pytest.raises(ValueError, match='compact query argument'):
        decode(recording_v4(compact + coverage_tlv()))


def test_grab_audit_pairs_active_slots_with_same_object_and_filters():
    bone = 0x31ed91fca
    data = (query_tlv(79, 3, 1, (0, 65, 1, bone, 0))
            + query_tlv(79, 3, 1, (1, 65, 2, bone, 0))
            + query_tlv(79, 3, 3, (2, 65, 3, bone, 0))
            + query_tlv(79, 3, 1, (0, 65, 1, bone, 0), object_id=43)
            + query_tlv(78, 3, 1, object_id=44))
    for slot, mask in [(0, 1), (1, 1)]:
        data += tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, 7, 1, 1, 0,
                                   slot, 0, bone, -34., 5.5, 0., -39.4, 5.5, 0., 3.1, 0., 0., 0., 0.,
                                   65, mask, 0, 0, 0))
    report = decode(recording_v4(data + coverage_tlv()))['summary']['native_state_validation']
    assert report['grab_slots'] == dict(active=3, suppressed=1, matched=1, missing_geometry=1,
                                        mismatched_metadata=1, unmatched_geometry=0,
                                        read_errors={'unsupported_layout': 1})
    assert 'incomplete_grab_capture' in report['blockers']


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


@pytest.mark.parametrize('clock,source', [(16, 'validated'), (32, 'raw')])
def test_mapper_clock_association_is_separate_from_fighter_ownership(clock, source):
    def capture(options, elapsed=120):
        payload = struct.pack('<iIQQBQ', 0, 0, 0, elapsed, 123, 160) + bytes(64)
        data = bytearray(recording_v4(tlv(2, payload) + coverage_tlv(), options=8 | options))
        struct.pack_into('<Q', data, 96, 160)
        if options:
            struct.pack_into('<I', data, 256 + 37, 42)
        return bytes(data)
    decoded = decode(capture(clock))
    packet = decoded['records'][0]['controllers'][0]
    assert decoded['summary']['coverage']['mapper_same_counter'] == 1
    assert decoded['summary']['coverage']['mapper_unmatched'] == 0
    assert packet['sample_association'] == 'same_counter'
    assert (packet['counter_source'], packet['global_counter']) == (source, 42)
    assert not packet['verified_current'] and packet['update'] is None
    with pytest.raises(ValueError, match='mapper counter'):
        decode(capture(0))
    with pytest.raises(ValueError, match='mapper counter'):
        decode(capture(clock, 99))


@pytest.mark.parametrize('fault', [None, 'duplicate', 'late', 'nonzero', 'not_first', 'stale', 'unlinked'])
def test_counter_zero_reports_need_a_complete_and_fresh_mapper_pass(fault):
    flags = 251 if fault != 'unlinked' else 187
    report = tlv(2, struct.pack('<iIQQBQ', 0, 0, 0, 0, flags, 101 if fault == 'late' else 50) + bytes(64))
    update = 2 if fault == 'not_first' else 1
    elapsed = 16001 if fault == 'stale' else 100
    data = bytearray(recording_v4(report * (2 if fault == 'duplicate' else 1) + coverage_tlv(), options=40))
    struct.pack_into('<3Q', data, 80, update, update, elapsed)
    struct.pack_into('<2Q', data, 256 + 12, update, elapsed)
    struct.pack_into('<I', data, 256 + 37, int(fault == 'nonzero'))
    if fault:
        with pytest.raises(ValueError, match='opening mapper'):
            decode(bytes(data))
    else:
        result = decode(bytes(data))
        report, = result['records'][0]['controllers']
        assert report['global_counter'] == 0 and report['before_first_sample']
        assert report['time_us'] == '0' and report['mapped_time_us'] == '50'
        assert report['update'] is None and not report['verified_current']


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


def test_geometry_requires_coverage():
    with pytest.raises(ValueError):
        decode(recording_v4(coverage_tlv() + geometry_tlv(), geometry_coverage=False))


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
    with pytest.raises(ValueError, match='Invalid game log page'):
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
    logs = BattleLogs(app(tmp_path, False))
    logs.words = {'fighters': {6: 'Kirby'}}
    result = logs.archive(recording(), name, 'switch2')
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


def test_counter_report_round_trip_across_large_catalog(tmp_path):
    count = 6500
    raw = recording(samples=count, inputs=False)
    counters = ','.join(['4294967295', '1', '-'] + [str(1000000000 + i) for i in range(count - 3)])
    raw = with_ticks(raw, [None if value == '-' else int(value) for value in counters.split(',')])
    report = (f'generation=7\nretained_observations={count}\nomitted_observations=0\ncapture_gaps=0\n'
              f'gap_microseconds=0\nbuffer_full_drops=0\nglobal_counter_skipped=1\n'
              f'global_counter_by_record={counters}\nfallback_records=1\n')
    assert len(report) > 65536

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


def test_last_part_with_result_alone_cannot_certify_whole_match_coverage():
    data = bytearray(with_ticks(recording(samples=2), [1, 2]))
    struct.pack_into('<Q', data, 128, 1)
    summary = decode(data)['summary']
    assert summary['finish'] == 'Ended' and summary['first_update'] == '10'
    assert summary['quality']['observation_coverage_complete'] == 'false'
    assert any('earlier parts' in text for text in summary['warnings'])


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


def test_raw_ticks_are_not_pacing_evidence_and_mixed_sources_are_rejected():
    data = bytearray(with_ticks(recording(samples=3), [20, 50, 60]))
    second = 256 + struct.unpack_from('<I', data, 256)[0]
    data[second + 32] ^= 48
    parsed = decode(data)
    assert [r['global_counter'] for r in parsed['records']] == [20, 50, 60]
    assert [r['counter_source'] for r in parsed['records']] == ['validated', 'raw', 'validated']
    quality = parsed['summary']['quality']
    assert quality['raw_counter_records'] == '1' and quality['missing_counter_records'] == '0'
    assert quality['global_counter_skipped'] == '0'
    data[second + 32] |= 16
    with pytest.raises(ValueError, match='Conflicting counter'):
        decode(data)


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


def test_lifecycle_stocks_count_without_inventing_combat_state():
    data = bytearray(recording(inputs=False))
    second = 256 + struct.unpack_from('<I', data, 256)[0]
    struct.pack_into('<i', data, second + 49 + 24, -1)
    result = decode(data)
    capabilities = {row['id']: row for row in result['summary']['native_state_validation']['capabilities']}
    assert capabilities['fighter.stocks']['observations'] == 3
    assert capabilities['fighter.damage']['observations'] == 2
    assert [event['index'] for event in result['events'] if event['type'] == 'stock'] == [1, 2]
    assert not any(event['type'] == 'damage' for event in result['events'])


def test_raw_group_status_keeps_the_absent_override_sentinel():
    extra = query_tlv(492, 2, (1 << 64) - 1) + query_tlv(493, 2, 2)
    queries = decode(recording_v4(extra + coverage_tlv()))['records'][0]['queries']
    assert [(q['name'], q['value']) for q in queries] == [
        ('hurtbox_group_whole_status', -1), ('hurtbox_group_global_status', 2)]


def test_two_fighter_replay_keeps_controls_and_status_work_separate():
    def fighter_state(actor, status, previous, damage):
        return struct.pack('<IiQiiiQ8fBBHH', actor, 6, actor, status, previous, 2,
                           123, 1, 1, actor, 4, 1, 0, 0, damage, 0, 0, 0, 0)

    def query(actor, step, key, kind, arg, raw):
        return tlv(1, struct.pack('<IQQHBB6Q', actor, step + 10, step * 16667, key, kind, 1,
                                  arg, 0, 0, 0, 0, raw))

    rows = []
    for step in range(2):
        body = struct.pack('<QQQIBHHIiII', 7, step + 10, step * 16667, 0xffffffff, 9, 3, 3, 0, 2, 42, 71)
        body += fighter_state(42, 0x36, 0x36, 0)
        body += fighter_state(71, 0x49 if step else 0, 0, step * 15)
        extra = b''
        for actor in (42, 71):
            extra += b''.join(query(actor, step, 42, 1, button, int(actor == 42 and button == 4))
                              for button in range(18))
            extra += query(actor, step, 43, 4, 0, 0) + query(actor, step, 44, 4, 0, 0)
            extra += b''.join(query(actor, step, 45, 2, cat, 0) for cat in range(4))
        extra += query(42, step, 404, 1, 0x2100000c, 1)
        if step:
            extra += query(71, step, 397, 4, 0x1000010, 0xbf000000)
        extra += coverage_tlv(5, 0, 0, 0) + tlv(6, bytes(12))
        body += struct.pack('<I', len(extra)) + extra
        rows.append(struct.pack('<I', len(body) + 4) + body)
    data = bytearray(recording(samples=2, inputs=False)[:256]) + b''.join(rows)
    struct.pack_into('<Q', data, 48, len(data))
    result = decode(data)
    assert [p['effective_input_complete_samples'] for p in result['summary']['participants']] == [2, 2]
    assert [(q['object'], q['name'], q['value']) for q in result['records'][1]['queries']
            if q['query'] in (397, 404)] == [
        (42, 'aerial_landing_enabled', True), (71, 'damage_vector_stick_x', -.5)]
    assert [e['fighter'] for e in result['events'] if e['type'] == 'damage'] == [71]


def collision_tlv(object_id, kind, args, coords, node=123):
    return tlv(5, struct.pack('<IQQ4B3Q11f4iI', object_id, 10, 100, kind, 1, 1, 0,
                              *args, node, *coords, 2., 8., 0., 1., 1., 45, 90, 0, 20, 0))


@pytest.mark.parametrize('missing', [None, 'slot', 'source', 'alternate', 'duplicate', 'inactive'])
def test_projectile_flags_are_same_object_slot_and_sample_only(missing):
    weapon = 0x10000006
    args = (2, 0, 0, 0, 0)
    changed = (int(missing != 'slot') * 2, int(missing == 'alternate'), 0, 0, 0)
    extension = (query_tlv(510, 1, 1, args, object_id=weapon)
                 + query_tlv(511, 1, 0, changed, object_id=42 if missing == 'source' else weapon)
                 + query_tlv(512, 1, 0, args, object_id=weapon)
                 + query_tlv(523, 3, 2, args, object_id=weapon)
                 + collision_tlv(weapon, 1, (2, 0), [1, 0, 0, 0, 0, 0])
                 + collision_tlv(weapon, 2, (123, 1), [1, 0, 0, 10, 20, 30])
                 + collision_tlv(weapon, 2, (123, 1), [0, 0, 0, 9, 20, 30]))
    if missing == 'duplicate':
        extension += query_tlv(511, 1, 1, args, object_id=weapon)
    result = decode(recording_v4(extension + coverage_tlv(), objects=[(weapon, 21, 0 if missing == 'inactive' else 4)]))
    detail = result['records'][0]['geometry'][0]
    assert detail['shape'] == 'capsule'
    assert detail['world_endpoints'] == {'start': [10, 20, 30], 'end': [9, 20, 30]}
    if not missing:
        assert detail['properties']['absorbable'] is False
    caps = {entry['id']: entry for entry in result['summary']['native_state_validation']['capabilities']}
    assert caps['projectile_capability_flags']['observations'] == int(missing is None)


def test_current_contacts_are_not_latches_and_ownership_is_not_founder():
    weapon = 0x10000006
    def fact(key, kind, value, **kwargs):
        return query_tlv(key, kind, value, object_id=weapon, **kwargs)
    extension = (fact(49, 2, 6) + fact(8, 1, 1, args=(4, 0, 0, 0, 0))
                 + fact(187, 2, 8) + fact(188, 2, 9) + fact(539, 1, 1)
                 + fact(542, 3, 12) + coverage_tlv())
    parsed = decode(recording_v4(extension, objects=[(weapon, 21, 4)]))
    assert [event['type'] for event in parsed['events']] == ['hit', 'shield']
    row = parsed['records'][0]
    assert all(contact['target'] is None for contact in row['contacts'])
    owner = row['projectile_ownership'][0]
    assert owner['raw_owner'] == '42' and owner['owner_fighter'] is None
    assert (owner['weapon_founder'], owner['weapon_link_owner'], owner['reflection_object_id']) == (8, 9, '12')
    extension = fact(50, 2, 6) + fact(657, 1, 1, args=(4, 0, 0, 0, 0)) + coverage_tlv()
    assert not decode(recording_v4(extension, objects=[(weapon, 21, 4)]))['records'][0]['contacts']


def test_conflicting_current_contact_is_not_counted_and_owner_zero_is_distinct():
    weapon = 0x10000006
    extra = (query_tlv(49, 2, 2, object_id=weapon)
             + query_tlv(8, 1, 0, args=(2, 0, 0, 0, 0), object_id=weapon)
             + query_tlv(16, 3, 0, object_id=weapon) + coverage_tlv())
    parsed = decode(recording_v4(extra, objects=[(weapon, 21, 4)]))
    assert not parsed['events']
    assert parsed['summary']['coverage']['contact_conflicts'] == 1
    assert parsed['records'][0]['projectile_ownership'][0]['owner_conflict']
    row = decode(recording(samples=1))['records'][0]
    assert row['projectile_ownership'][0]['owner_fighter'] == 42
    assert row['projectile_ownership'][0]['owner_entry'] == 2


@pytest.mark.parametrize('gap', [True, False])
def test_owner_change_is_a_sampled_difference_not_a_reflection(gap):
    raw = bytearray(recording(samples=2, gap=gap))
    struct.pack_into('<Q', raw, len(raw) - 34, 71)
    result = decode(raw)
    assert result['summary']['coverage']['owner_change_observations'] == int(not gap)
    owner = result['records'][1]['projectile_ownership'][0]
    assert 'reflected' not in owner and owner['raw_owner'] == '71'
    assert owner['owner_fighter'] is None


def test_guard_joint_basis_is_distinct_from_native_collision_radius():
    extension = query_tlv(569, 3, 123) + query_tlv(556, 1, 1, (1, 4, 0, 0, 0))
    for axis in ((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)):
        extension += collision_tlv(42, 2, (123, 1), [*axis, *(10 + n * 3 for n in axis)])
    result = decode(recording_v4(extension + coverage_tlv()))
    row = result['records'][0]
    assert row['queries'][1]['defense_module'] == 'reflector'
    assert row['guard_joints'][0]['axis_lengths'] == [3, 3, 3]
    caps = {entry['id']: entry for entry in result['summary']['native_state_validation']['capabilities']}
    assert caps['shield_joint_transform']['status'] == 'observed'
    assert caps['shield_volumes']['status'] == 'unsupported'


@pytest.mark.parametrize('scoped', [False, True])
def test_round_trip_every_named_weapon_selector(scoped):
    from workbench_battle import WEAPON_FIELDS
    objects = {}
    payload = bytearray()
    for (kind, status, work_id), (value_type, _, _) in WEAPON_FIELDS.items():
        if scoped != (status is not None):
            continue
        obj = 0x10000000 + kind * 4096 + (status or 0)
        objects[obj] = (obj, kind, 0, status or 0)
        query = (652 if scoped else 589) + {4: 0, 2: 1, 1: 2}[value_type]
        payload += query_tlv(query, value_type, 0, (work_id, kind, status or 0, 0, 0), object_id=obj)
    rows = decode(recording_v4(payload + coverage_tlv(), objects=list(objects.values())))['records'][0]['queries']
    assert len({kind for kind, _, _ in WEAPON_FIELDS}) == 322
    if scoped:
        assert len(rows) == 2764
        assert any(q['weapon'] == 'packun_spikeball' and q['field_names'] == ['reflected']
                   and q['arguments']['status'] == 1 for q in rows)
        return
    assert len(rows) == 2263
    assert len(objects) == 303
    assert [(q['weapon'], q['field_names']) for q in rows if q['arguments']['work_id'] == 3
            and q['arguments']['weapon_kind'] in (21, 37)] == [
                ('mario_fireball', ['bound_rot_rad']), ('samus_cshot', ['charge'])]


@pytest.mark.parametrize('query,typ,args', [
    (589, 4, (3, 37, 0, 0, 0)), (589, 4, (4, 21, 0, 0, 0)),
    (590, 2, (3, 21, 0, 0, 0)), (510, 1, (8, 0, 0, 0, 0)),
    (555, 4, (0, 4, 0, 0, 0)), (557, 1, (2, 1, 0, 0, 0)),
])
def test_reject_wrong_weapon_and_collision_selectors(query, typ, args):
    extension = query_tlv(query, typ, 0, args, object_id=0x10000001)
    with pytest.raises(ValueError, match='Invalid (weapon|attack|ground|defensive)'):
        decode(recording_v4(extension + coverage_tlv(), objects=[(0x10000001, 21, 1)]))


def test_reject_status_work_after_weapon_changes_state():
    extension = query_tlv(654, 1, 1, (0x21000003, 488, 1, 0, 0), object_id=0x10000001)
    with pytest.raises(ValueError, match='Invalid weapon'):
        decode(recording_v4(extension + coverage_tlv(), objects=[(0x10000001, 488, 0, 2)]))


def hurtbox_transforms():
    capsule = tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, 6, 1, 1, 0,
                                0, 2, 123, 1, 2, 3, 0, 0, 0, 3, 0, 0, 0, 0, 1, 1, 0, 0, 0))
    start = collision_tlv(42, 2, (123, 1), [1, 2, 3, 5, 6, 7])
    end = collision_tlv(42, 2, (123, 1), [0, 0, 0, 4, 4, 4])
    return capsule, start, end


def test_invincible_hurtbox_world_endpoints_use_exact_joint_and_local_offset():
    capsule, start, end = hurtbox_transforms()
    partial = decode(recording_v4(capsule + start + coverage_tlv()))
    assert 'world_endpoints' not in partial['records'][0]['geometry'][0]
    complete = decode(recording_v4(capsule + start + end + coverage_tlv()))
    assert complete['records'][0]['geometry'][0]['world_endpoints'] == {'start': [5, 6, 7], 'end': [4, 4, 4]}


@pytest.mark.skipif(not shutil.which('node'), reason='Node required for replay rendering')
def test_replay_uses_only_matched_world_capsules_and_resets_camera_after_gaps():
    capsule, start, end = hurtbox_transforms()
    shapes = [decode(recording_v4(payload + coverage_tlv()))['records'][0]['geometry'][0]
              for payload in (capsule + start, capsule + start + end)]
    subprocess.run(['node', '-e', """
        const assert = require('node:assert/strict');
        const canvas = require('./battle_canvas.js');
        const [partial, complete] = JSON.parse(require('node:fs').readFileSync(0, 'utf8'));
        assert.equal(canvas.worldShape(partial), null);
        assert.deepEqual(canvas.worldShape(complete), {start:[5,6,7], end:[4,4,4], radius:3});
        const stage = canvas.stageInfo(0);
        const before = canvas.camera([{x:0,y:0}], stage);
        const after = canvas.camera([{x:60,y:0}], stage);
        const eased = canvas.follow(before, after, 16667);
        assert(eased.centerX > before.centerX && eased.centerX < after.centerX);
        assert.equal(canvas.follow(before, after, 500000), after);
    """], cwd=Path(__file__).resolve().parents[2] / 'workbench_ui', input=json.dumps(shapes), text=True, check=True)


def volume_tlv(kind, group=0, part=0, radius=3.0, object_id=42, node=0):
    return tlv(5, struct.pack('<IQQ4B3Q11f4iI', object_id, 10, 100, kind, 1, 1, 0,
                              group, part, node, 1., 2., 3., 4., 5., 6., radius, 0., 0., 0., 0.,
                              0, 0, 0, 0, 0))


@pytest.mark.parametrize('kind,name,group,part', [
    (8, 'shield', 1, 0), (9, 'reflector', 4, 1),
    (10, 'absorber', 0, 0), (11, 'search', 0, 0),
])
def test_guarded_collision_records_preserve_native_space_and_independent_failures(kind, name, group, part):
    error = query_tlv(658, 3, 5, (kind - 8, group, part, 0, 0), object_id=43)
    result = decode(recording_v4(volume_tlv(kind, group, part) + error + coverage_tlv()))
    row = result['records'][0]
    detail = row['geometry'][0]
    assert detail['kind'] == name
    assert detail['coordinate_space'] == ('local' if name == 'search' else 'world')
    assert detail['values'] == dict(start=[1, 2, 3], end=[4, 5, 6], radius=3, group=group, part=part)
    assert row['queries'][0]['failure'] == 'changed'
    assert row['queries'][0]['volume_module'] == name
    caps = {entry['id']: entry for entry in result['summary']['native_state_validation']['capabilities']}
    assert caps[name + '_volumes']['observations'] == (0 if name == 'search' else 1)
    assert caps['geometry.' + name]['observations'] == 1
    assert caps[name + '_volumes']['unavailable'] == 1
    assert caps[name + '_volumes']['validation'] == 'untested'


def test_active_reflector_is_not_a_measured_volume_when_layout_guard_fails():
    extension = (query_tlv(256, 1, 1, (3, 0, 0, 0, 0))
                 + query_tlv(658, 3, 1, (1, 3, 0, 0, 0))
                 + query_tlv(657, 1, 1, (8, 0, 0, 0, 0))
                 + query_tlv(655, 2, (1 << 64) - 1, (1, 0, 0, 0, 0)))
    result = decode(recording_v4(extension + coverage_tlv()))
    row = result['records'][0]
    assert not row['geometry']
    assert row['queries'][1]['failure'] == 'unsupported_layout'
    assert row['queries'][2]['collision_kind'] == 'reflector'
    assert row['queries'][3]['defense_module'] == 'reflector'
    assert row['queries'][3]['value'] == -1
    caps = {entry['id']: entry for entry in result['summary']['native_state_validation']['capabilities']}
    assert caps['reflector_volumes']['status'] == 'unavailable'
    assert caps['reflector_volumes']['observations'] == 0


@pytest.mark.parametrize('detail', [
    volume_tlv(8, radius=0), volume_tlv(9, radius=float('inf')), volume_tlv(10, radius=-1),
    volume_tlv(8, group=5), volume_tlv(9, group=5), volume_tlv(10, group=5),
    volume_tlv(11, group=1), volume_tlv(11, part=64), volume_tlv(12, part=64), volume_tlv(8, part=64),
    volume_tlv(9, object_id=0x10000001), volume_tlv(12, node=1),
    query_tlv(658, 3, 6), query_tlv(658, 3, 1, (4, 0, 0, 0, 0)),
    query_tlv(657, 1, 1, (5, 0, 0, 0, 0)), query_tlv(656, 1, 1, (64, 0, 0, 0, 0)),
])
def test_reject_invalid_volume_slots_and_payloads(detail):
    with pytest.raises(ValueError, match='Invalid (geometry|collision|search)|Non-finite fighter value'):
        decode(recording_v4(detail + coverage_tlv()))


def test_search_radius_alone_preserves_partial_coverage():
    extension = (query_tlv(656, 1, 1)
                 + query_tlv(707, 4, 0x40800000)
                 + query_tlv(658, 3, 1, (3, 0, 0, 0, 0)))
    result = decode(recording_v4(extension + coverage_tlv()))
    row = result['records'][0]
    assert not row['geometry']
    assert row['queries'][1]['value'] == 4.
    caps = {entry['id']: entry for entry in result['summary']['native_state_validation']['capabilities']}
    assert caps['query.search_radius']['observations'] == 1
    assert caps['search_volumes']['observations'] == 0
    assert caps['search_volumes']['unavailable'] == 1


@pytest.mark.parametrize('query,module,group,name', [
    (708, 0, 1, 'shield'), (709, 1, 4, 'reflector'), (710, 2, 0, 'absorber'),
    (711, 2, 0, 'absorber'), (712, 1, 0, 'reflector'), (713, 1, 3, 'reflector'),
])
def test_verified_defense_fields_retain_their_group(query, module, group, name):
    extension = query_tlv(query, 4, 0x3fc00000, (module, group, 0, 0, 0))
    value = decode(recording_v4(extension + coverage_tlv()))['records'][0]['queries'][0]
    assert value['defense_module'] == name
    assert value['arguments'] == {'module': module, 'group': group}
    assert value['value'] == 1.5


@pytest.mark.parametrize('detail', [
    query_tlv(707, 4, 0), query_tlv(707, 4, 0xbf800000),
    query_tlv(707, 4, 0x3f800000, (64, 0, 0, 0, 0)),
    query_tlv(708, 4, 0, (1, 5, 0, 0, 0)), query_tlv(709, 4, 0, (3, 0, 0, 0, 0)),
    query_tlv(710, 4, 0, (2, 5, 0, 0, 0)), query_tlv(711, 4, 0, (0, 0, 0, 0, 0)),
    query_tlv(712, 4, 0, (2, 0, 0, 1, 0)), query_tlv(713, 4, 0, (1, 0, 0, 0, 0), object_id=0x10000001),
])
def test_invalid_partial_radius_or_defense_group(detail):
    with pytest.raises(ValueError, match='Invalid (defensive scalar|search)'):
        decode(recording_v4(detail + coverage_tlv()))


def test_tico_second_search_slot_is_distinct():
    weapon = 0x10000001
    extension = (query_tlv(656, 1, 1, (1, 0, 0, 0, 0), object_id=weapon)
                 + volume_tlv(11, part=1, object_id=weapon))
    result = decode(recording_v4(extension + coverage_tlv(), objects=[(weapon, 0xe6, 0)]))
    shape = result['records'][0]['geometry'][0]
    assert shape['values']['part'] == 1
    assert shape['object'] == weapon
    # Allocated slots are not restricted to named Tico selectors.
    other = decode(recording_v4(extension + coverage_tlv(), objects=[(weapon, 1, 0)]))
    assert other['records'][0]['geometry'][0]['values']['part'] == 1


def captured_volume(kind, values, group=0, part=0, joint=0):
    return tlv(5, struct.pack('<IQQ4B3Q11f4iI', 42, 10, 100, kind, 1, 1, 0,
                              group, part, joint, *values, *([0.] * (11-len(values))), 0, 0, 0, 0, 0))


@pytest.mark.parametrize('module,name,active,group', [
    (0, 'shield', 254, 0), (1, 'reflector', 256, 3), (2, 'absorber', 258, 0),
])
def test_collision_slots_require_same_owner_group_part_and_consistent_axes(module, name, active, group):
    evidence = query_tlv(714, 3, 0x18 | 52 << 10, (module, 6, 0x4c6a80, 0x51e460, 0x3de6d7a25de0d813))
    extension = (evidence + query_tlv(active, args=(group, 0, 0, 0, 0))
                 + query_tlv(active, args=(group, 0, 0, 0, 0), object_id=43)
                 + query_tlv(active, value=0, args=(group, 1, 0, 0, 0))
                 + captured_volume(16 + module, [0] * 6 + [1], group)
                 + captured_volume(8 + module, [0] * 6 + [1, 2, 3, 4], group)
                 + captured_volume(8 + module, [0] * 6 + [1, 2, 3, 4], group, 1)
                 + captured_volume(8 + module, [0] * 6 + [1, 2, 3, 4], group + 1))
    for scale in (2, 5):
        axes = captured_volume(13 + module, [scale, 0, 0, 0, 3, 0, 0, 0, 4], group)
        result = decode(recording_v4(extension + axes + coverage_tlv()))
        slots = result['summary']['native_state_validation']['collision_slots'][name]
        assert slots['active'] == 2
        assert slots['missing_layout'] == slots['missing_local'] == slots['missing_world'] == 1
        assert slots['inactive_geometry'] == slots['unmatched_geometry'] == 1
        assert 'incomplete_collision_capture' in result['summary']['native_state_validation']['blockers']
        assert slots['matched'] == int(scale == 2)
        assert slots['axes_missing_or_inconsistent'] == int(scale != 2)


@pytest.mark.parametrize('radius,matched', [(0x40400000, 1), (0x40800000, 0)])
def test_search_slots_require_matching_radius_on_sparse_part(radius, matched):
    evidence = query_tlv(714, 3, 0x328 | 96 << 10 | 48 << 20 | 16 << 30 | 32 << 40,
                         (3, 6, 0x4c0310, 0x4c0400, 0xf94553533437460e))
    extension = (evidence + query_tlv(656, args=(2, 0, 0, 0, 0))
                 + query_tlv(707, 4, radius, (2, 0, 0, 0, 0))
                 + captured_volume(11, [0, 7, 8, 0, 0, 0, 3], part=2)
                 + captured_volume(12, [15.6435, 31.129, 0] * 2 + [3], part=2))
    result = decode(recording_v4(extension + coverage_tlv()))
    slots = result['summary']['native_state_validation']['collision_slots']['search']
    assert slots['active'] == 1 and slots['matched'] == matched
    assert slots['search_radius_missing_or_inconsistent'] == 1 - matched


@pytest.mark.parametrize('module,kind,group,radius,local,world', [
    (1, 9, 3, 10., [0., 6., 9.], [-54.1202, 6.0103, 0.]),
    (2, 10, 0, 14., [0., 6.5, 0.], [-66.8202, 6.5103, 0.]),
])
def test_ness_defensive_geometry_13_0_5(module, kind, group, radius, local, world):
    evidence = query_tlv(714, 3, 0x18 | 52 << 10, (module, 6, 0x4c6a80, 0x51e460, 0x3de6d7a25de0d813))
    extension = (evidence + captured_volume(16 + module, local * 2 + [radius], group)
                 + captured_volume(kind, world * 2 + [radius, 1, 1, 1], group))
    result = decode(recording_v4(extension + coverage_tlv()))
    details = result['records'][0]['geometry']
    assert [d['coordinate_space'] for d in details] == ['local', 'world']
    assert details[0]['values']['start'] == pytest.approx(local)
    assert details[1]['values']['start'] == pytest.approx(world)
    assert details[1]['values']['radius'] == radius
    layout, = result['summary']['native_state_validation']['collision_layouts']
    assert (layout['version'], layout['stride'], layout['collision_table_field']) == ('13.0.5', 52, 80)


@pytest.mark.parametrize('scale', [6.1432, 5.6083, 5.0734, 4.5153, 3.9804, 3.7711, 3.2362, 2.7246])
def test_kirby_shield_shrinks_while_native_radius_stays_one(scale):
    start = [6.1613, 3.9461, 0.]
    extension = (captured_volume(8, start * 2 + [1, scale, scale, scale])
                 + captured_volume(13, [0, 0, -scale, 0, scale, 0, scale, 0, 0]))
    shield, axes = decode(recording_v4(extension + coverage_tlv()))['records'][0]['geometry']
    assert shield['values']['native_radius'] == 1
    assert shield['values']['radius'] == pytest.approx(scale)
    assert axes['values']['basis'][0] == pytest.approx([0, 0, -scale])


def test_nonuniform_volume_preserves_each_axis_without_fabricating_sphere():
    extension = captured_volume(8, [0] * 6 + [2, 3, 4, 5])
    shape = decode(recording_v4(extension + coverage_tlv()))['records'][0]['geometry'][0]['values']
    assert shape['radius'] is None and shape['axis_radii'] == [6, 8, 10]


def test_kirby_inhale_verified_search_layout_and_world_13_0_5():
    evidence = query_tlv(714, 3, 0x328 | 96 << 10 | 48 << 20 | 16 << 30 | 32 << 40,
                         (3, 6, 0x4c0310, 0x4c0400, 0xf94553533437460e))
    extension = (evidence + captured_volume(11, [0, 7, 8, 0, 0, 0, 3], joint=0x31ed91fca)
                 + captured_volume(12, [15.6435, 31.129, 0] * 2 + [3]))
    result = decode(recording_v4(extension + coverage_tlv()))
    local, world = result['records'][0]['geometry']
    caps = {entry['id']: entry for entry in result['summary']['native_state_validation']['capabilities']}
    assert caps['search_volumes']['observations'] == 1
    assert caps['geometry.search']['observations'] == 1
    assert local['values']['joint'] == '0x31ed91fca'
    assert local['values']['start'] == [0, 7, 8]
    assert world['coordinate_space'] == 'world'
    assert world['values']['start'] == pytest.approx([15.6435, 31.129, 0])
    assert world['values']['radius'] == 3
    layout, = result['summary']['native_state_validation']['collision_layouts']
    assert (layout['pointer_field'], layout['stride'], layout['vector_offsets']) == (808, 96, [16, 32])


@pytest.mark.parametrize('detail', [
    query_tlv(714, 3, 0x18 | 52 << 10, (1, 6, 0x4c6a80, 0x51e460, 0x3de6d7a25de0d814)),
    query_tlv(714, 3, 0x18 | 52 << 10, (3, 6, 0x4c0310, 0x4c0400, 0xf94553533437460e)),
    query_tlv(714, 3, 1, (0, 1, 0, 0, 0)),
    captured_volume(8, [0] * 6 + [1, 1, 0, 1]),
    captured_volume(12, [0] * 6 + [1], group=1),
    captured_volume(13, [0] * 9 + [1]),
    captured_volume(16, [0] * 6 + [1], group=5),
])
def test_reject_inconsistent_13_0_5_geometry_and_guard_data(detail):
    with pytest.raises(ValueError, match='Invalid (geometry|collision)'):
        decode(recording_v4(detail + coverage_tlv()))


def test_guard_or_capacity_failure_is_reported_without_an_active_slot():
    detail = query_tlv(714, 3, 0, (2, 1, 0, 0, 0))
    result = decode(recording_v4(detail + coverage_tlv()))
    report = result['summary']['native_state_validation']
    assert report['collision_layouts'] == [{'module': 'absorber', 'stage': 'guard_or_capacity_mismatch'}]
    caps = {entry['id']: entry for entry in report['capabilities']}
    assert caps['absorber_volumes']['status'] == 'unavailable'
    assert caps['absorber_volumes']['observations'] == 0


def envelope(kind, seq=0, data=b'', gen=0, session=19):
    return struct.pack('<4sBBHIQQQQQQ', b'KBTM', 1, kind, 0, len(data), session, seq,
                       gen, seq * 16667, 2, 3) + data


def live_frame():
    data = bytearray(with_ticks(recording(samples=1), [0]))
    data[13] &= ~16
    data[14] = 6
    data[120] = 0
    return bytes(data)


def test_lossless_gzip_preserves_repeated_polls_and_end(tmp_path):
    from receive_telemetry import open_recording, envelopes
    raw = envelope(1) + b''.join(envelope(5, n, bytes(16)) for n in range(1, 20)) + envelope(3, 20, b'\x05', 7)
    path = tmp_path / 'session.kbtm.gz'
    with open_recording(path, 'xb') as stream:
        stream.write(raw)
    assert path.stat().st_size < len(raw)
    with open_recording(path, 'rb') as stream:
        assert b''.join(p.header + p.payload for p in envelopes(stream)) == raw


def test_tcp_archive_and_replay(capsys):
    import io
    from receive_telemetry import receive
    raw = (envelope(1) + envelope(4, 1) + envelope(2, 2, live_frame(), 7)
           + envelope(3, 3, b'\x04', 7) + envelope(3, 4, gen=8))
    archive = io.BytesIO()
    receive(io.BytesIO(raw), archive, full=True)
    assert archive.getvalue() == raw
    output = capsys.readouterr().out
    assert 'winner_mask=04' in output and 'winner_mask=unknown' in output
    assert 'dropped=2 native_failures=3' in output
    archive.seek(0)
    assert receive(archive, extract=2) == live_frame()


def test_named_stream_preserves_samples_raw_values_and_field_map(tmp_path, monkeypatch, capsys):
    import json
    import sys
    from receive_telemetry import main
    scene = struct.pack('<BBBBIII', 0, 255, 1, 32, 0x01000000, 7, 1)
    raw = (envelope(1) + envelope(5, 1, scene) + envelope(5, 2, scene)
           + envelope(6, 3, struct.pack('<BBHi', 1, 5, 0, -1))
           + envelope(2, 4, live_frame(), 7) + envelope(3, 5, gen=7) + envelope(4, 6))
    path = tmp_path / 'session.kbtm'
    path.write_bytes(raw)
    monkeypatch.setattr(sys, 'argv', ['receiver', '--replay', str(path), '--jsonl'])
    main()
    events = [json.loads(line) for line in capsys.readouterr().out.splitlines()]
    assert [e['sequence'] for e in events] == list(map(str, range(7)))
    assert any(q['name'] == 'training_mode' for q in events[0]['fields']['queries'].values())
    assert events[1]['scene'] == events[2]['scene']
    assert events[2]['scene']['raw_hex'] == scene.hex()
    assert events[3]['overlay']['page'] == 'TCP'
    assert events[4]['frame']['fighters'] and events[4]['generation'] == '7'
    assert events[5]['winner_mask'] is None and 'frame' not in events[6]


def test_tcp_rejects_invalid_envelopes_before_archiving():
    import io
    from receive_telemetry import receive
    frame = live_frame()
    for invalid in (envelope(1, 1), envelope(4, 2), envelope(4, 1, session=20),
                    envelope(4, 1, gen=1), envelope(3, 1, b'xx'), envelope(3, 1, gen=0), envelope(5, 1),
                    envelope(2, 1, frame, 8), envelope(2, 1, frame, 7)[:-1],
                    envelope(4, 1)[:20], envelope(2, 1, recording(), 7),
                    envelope(2, 1, with_ticks(frame, [None]), 7),
                    envelope(2, 1, gen=7)[:8] + struct.pack('<I', 524289) + bytes(48)):
        archive = io.BytesIO()
        with pytest.raises(ValueError):
            receive(io.BytesIO(envelope(1) + invalid), archive)
        assert archive.getvalue() == envelope(1)


def test_receiver_cli_reads_socket_and_extracts_local_frame(tmp_path, monkeypatch):
    import socket
    import sys
    import receive_telemetry as client
    raw = envelope(1) + envelope(2, 1, live_frame(), 7)
    monkeypatch.chdir(tmp_path)
    monkeypatch.setattr(client, 'require_direct_lan_route', lambda host: host)
    peer, receiver = socket.socketpair()
    with peer, receiver, patch.object(socket, 'create_connection', return_value=receiver) as connect:
        peer.sendall(raw[:13])
        peer.sendall(raw[13:])
        peer.shutdown(socket.SHUT_WR)
        monkeypatch.setattr(sys, 'argv', ['receiver', '192.168.1.10', '--archive', 'capture.kbtm'])
        client.main()
        connect.assert_called_once_with(('192.168.1.10', 42420), timeout=10)
        assert peer.recv(1) == b''
    assert (tmp_path / 'capture.kbtm').read_bytes() == raw
    monkeypatch.setattr(sys, 'argv', ['receiver', '--replay', 'capture.kbtm', '--validate', '--extract', '1'])
    client.main()
    assert (tmp_path / 'frame-1.bin').read_bytes() == live_frame()


def test_viewer_archive_seeks_across_blocks_and_rejects_stale_sessions(tmp_path):
    import base64
    from types import SimpleNamespace
    from workbench_telemetry import Telemetry
    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=True)
    raw = (envelope(1) + envelope(2, 1, live_frame(), 7) + envelope(4, 2)
           + envelope(2, 3, live_frame(), 7) + envelope(3, 4, b'\x04', 7))

    def block(content, offset=0, token=None, final=True):
        return viewer.perform(dict(operation='archive', offset=offset, token=token, final=final,
                                   content=base64.b64encode(content).decode()))

    try:
        with pytest.raises(RuntimeError):
            viewer.perform(dict(operation='connect', host='192.168.1.10'))
        token = block(raw[:63], final=False)['token']
        first = block(raw[63:], 63, token)
        assert first['frames'] == 2 and first['winner'] is None
        assert first['row']['time_us'] == 16667 and first['next_us'] == 50001
        assert viewer.perform(dict(operation='seek', token=token, time_us=50000)) == first
        last = viewer.perform(dict(operation='seek', token=token, index=1))
        assert last['row']['index'] == 1 and last['winner'] == 4 and last['sequence'] == '3'
        assert last['row']['captured_state_sha256'] == first['row']['captured_state_sha256']
        with pytest.raises(ValueError, match='Truncated'):
            block(raw[:-1])
        assert viewer.archive is None
        with pytest.raises(ValueError, match='expired'):
            viewer.perform(dict(operation='seek', token=token))
    finally:
        viewer.close()


def test_viewer_live_latest_only_and_disconnect_interrupts_partial_read(tmp_path):
    import socket
    import time
    from types import SimpleNamespace
    from workbench_telemetry import Telemetry
    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=False)
    with pytest.raises(ValueError):
        viewer.perform(dict(operation='connect', host='127.0.0.1'))
    peer, receiver = socket.socketpair()
    with peer, receiver, patch('workbench_telemetry.require_direct_lan_route') as route, \
            patch.object(socket, 'create_connection', return_value=receiver):
        try:
            session = viewer.perform(dict(operation='connect', host='192.168.1.10'))
            worker = viewer.worker
            peer.sendall(envelope(1) + envelope(2, 1, live_frame(), 7) + envelope(2, 2, live_frame(), 7)
                         + envelope(3, 3, b'\x02', 7) + envelope(4, 4)[:5])
            for _ in range(100):
                state = viewer.perform(dict(operation='poll', **session))
                if state.get('winner') or state.get('error'):
                    break
                time.sleep(.01)
            route.assert_called_once_with('192.168.1.10')
            assert state['status'] == 'Live', state
            assert state['frames'] == 2 and state['row']['index'] == 1 and state['winner'] == 2
            assert 'row' not in viewer.perform(dict(operation='poll', after=2, **session))
            saved = viewer.perform(dict(operation='disconnect', **session))
            assert not saved['error']
            assert saved['filename'] is None and not list(tmp_path.glob('*.kbtm'))
            assert not worker.is_alive() and peer.recv(1) == b''
        finally:
            viewer.close()


def test_numbered_stage_images_use_select_order_and_encoded_urls(tmp_path):
    from workbench_gui import battle_asset_catalog, battle_asset_file
    folder = tmp_path / 'workbench_ui/smash-ultimate-assets/stages'
    folder.mkdir(parents=True)
    image = folder / '17 - AbC1.jpg'
    image.write_bytes(b'\xff\xd8\xff')
    (folder / '104 - unknown.jpg').touch()
    stages = battle_asset_catalog(tmp_path, tmp_path)['stages']
    assert [stage['id'] for stage in stages] == [62]
    assert battle_asset_file(tmp_path, '/ui/smash-ultimate-assets/stages/17%20-%20AbC1.jpg') == image
    with pytest.raises(ValueError):
        battle_asset_file(tmp_path, '/ui/smash-ultimate-assets/stages/%2e%2e%2f17%20-%20AbC1.jpg')


def test_mirror_match_activity_distinguishes_object_zero():
    from workbench_telemetry import activity
    fighters = [dict(name='Mario', id=i, status_name='Wait') for i in (0, 65536)]
    text = activity(dict(fighters=fighters))
    assert 'Mario #0' in text and 'Mario #65536' in text


def test_spectate_mode_without_local_mapper_preserves_legacy_context():
    from receive_telemetry import decode_scene
    base = struct.pack('<BBBBIII', 2, 0, 1, 25, 0x07020000, 3, 0)
    for context in (0, 13):
        extra = struct.pack('<4B8II32s', 1, 0, 1, context << 4, *([0] * 8), 0, b'')
        assert decode_scene(base + extra)['match_class'] == 'spectating'
    raw = recording_v4(query_tlv(53, value=0, object_id=0xffffffff)
                       + query_tlv(68, object_id=0xffffffff)
                       + query_tlv(70, 3, 0x07020000, object_id=0xffffffff) + coverage_tlv())
    assert decode(raw)['records'][0]['match_class'] == 'spectating'


def test_extended_scene_preserves_disconnected_and_neutral_controllers():
    import io
    from receive_telemetry import decode_scene, envelopes
    base = struct.pack('<BBBBIII', 0, 255, 1, 0, 0x01000000, 1, 0)
    extra = struct.pack('<4B8II32s', 1, 1, 5, 0x13, 0, 0, 32, 0, 0, 0, 0, 0, 7, b'menu_test')
    packet = list(envelopes(io.BytesIO(envelope(1) + envelope(5, 1, base + extra))))[-1]
    scene = decode_scene(packet.payload)
    assert scene['buttons'] is None and scene['controller_buttons'][:3] == [0, None, 32]
    assert scene['last_menu_module'] == 'menu_test' and scene['context'] == 'Menu hub'
    assert scene['observation_status'] == 'phase stale or missing'
    for offset, invalid in [(16, 2), (17, 8), (18, 7), (19, 255), (56, 255)]:
        bad = bytearray(packet.payload)
        bad[offset] = invalid
        with pytest.raises(ValueError):
            decode_scene(bad)


def test_scene_context_requires_consistent_native_evidence():
    from receive_telemetry import decode_scene

    def scene(word, phase=0, training=255, initialized=1, valid=1):
        return decode_scene(struct.pack('<BBBBIII', phase, training, initialized, 32, word, valid, 0))

    hub = scene(0x01000000)
    assert hub['context'] == 'Menu hub' and hub['training'] is None
    assert scene(0x02010000)['context'] == 'Smash'
    for word in (0x07010100, 0x07010101, 0x07010102):
        assert scene(word)['context'] == 'Quickplay'
        assert scene(word, initialized=0)['context'] is None
        assert scene(word, 2, 0)['context'] is None
    assert scene(0x07010103)['context'] is None
    assert scene(0x07010200)['context'] == scene(0x07010200, 2, 0)['context'] == 'Battle Arena'
    assert scene(0x07010200, 2, 1)['context'] is None
    assert scene(0x07010200, valid=0)['context'] is None
    assert scene(0x04040000)['context'] == scene(0x04040000, 2, 1)['context'] == 'Training'
    assert scene(0x04040000, 2, 0)['context'] is None
    assert scene(0x01000000, 2, 1)['context'] is None
    assert scene(0x04040000, initialized=0)['context'] is None
    assert scene(0x04040000, valid=0)['context'] is None
    assert scene(0x04040001)['context'] is None
    for raw, label in [('00000104', 'Classic Mode'), ('00010204', 'Century Smash'),
                       ('00020204', 'All-Star Smash'), ('00030204', 'Cruel Smash'),
                       ('00010304', 'Home-Run Contest (Solo)'), ('00020304', 'Home-Run Contest (Co-op)'),
                       ('00030304', 'Home-Run Contest (Versus)')]:
        word = int.from_bytes(bytes.fromhex(raw), 'little')
        assert scene(word)['context'] == label
        assert scene(word, 2, 1)['context'] is None
        assert scene(word, initialized=0)['context'] is None


def test_game_logger_partial_events_seek_and_validate(tmp_path):
    import base64
    import io
    from types import SimpleNamespace
    from receive_telemetry import envelopes
    from workbench_telemetry import Telemetry
    from receive_telemetry import decode_menu
    assert decode_menu(struct.pack('<BBHi', 1, 6, 0, -1))['page'] == 'Diagnostics'
    menu = struct.pack('<BBHi', 1, 5, 0, -1)
    scene = struct.pack('<BBBBIII', 1, 255, 255, 9, 123, 6, 0x80000000)
    raw = envelope(1) + envelope(6, 1, menu) + envelope(5, 2, scene) + envelope(5, 3, bytes(16))
    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=True)
    try:
        first = viewer.perform(dict(operation='archive', offset=0, final=True, content=base64.b64encode(raw).decode()))
        assert first['frames'] == 0 and first['samples'] == 3 and first['scene'] is None
        assert first['menu'] == dict(visible=True, page='TCP', fighter_kind=None)
        token = first['token']
        assert viewer.perform(dict(operation='seek', token=token, index=2))['menu'] is None
        middle = viewer.perform(dict(operation='seek', token=token, time_us=33334))
        assert middle['menu'] == first['menu'] and middle['row'] is None
        assert middle['scene'] == dict(phase='Idle (not Ready-Go)', match_class='unknown', context=None, training=None, initialized=None,
                                       mode=None, melee=None, valid=6, buttons=0x80000000)
        events = viewer.perform(dict(operation='events', token=token))['events']
        assert 'Kirby Assist' in events[0]['text'] and 'Idle' in events[1]['text']
        assert 'HID 0x80000000' in events[1]['text'] and 'HID' not in events[2]['text']
    finally:
        viewer.close()
    for kind, payload in ((5, scene[:-1]), (5, scene + b'x'), (5, b'\x04' + scene[1:]),
                          (5, b'\x01\x02' + scene[2:]), (6, menu[:-1]), (6, menu + b'x'),
                          (5, scene[:8] + struct.pack('<I', 8) + scene[12:]),
                          (6, b'\x02' + menu[1:]), (6, b'\x01\x07' + menu[2:]),
                          (6, menu[:2] + b'\x01' + menu[3:])):
        with pytest.raises(ValueError):
            list(envelopes(io.BytesIO(envelope(1) + envelope(kind, 1, payload))))
    for kind, payload in ((5, scene), (6, menu)):
        with pytest.raises(ValueError):
            list(envelopes(io.BytesIO(envelope(1) + envelope(kind, 1, payload, 7))))


@pytest.fixture
def downloads(tmp_path, monkeypatch):
    monkeypatch.setattr('pathlib.Path.home', lambda: tmp_path)
    return tmp_path / 'Downloads'


def test_game_logger_live_clip_preserves_unpolled_packets_and_clears_fighters(tmp_path, downloads):
    import base64
    import io
    import socket
    import time
    from types import SimpleNamespace
    from receive_telemetry import envelopes
    from workbench_telemetry import Telemetry
    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=False)
    peer, receiver = socket.socketpair()
    with peer, receiver, patch('workbench_telemetry.require_direct_lan_route'), \
            patch.object(socket, 'create_connection', return_value=receiver):
        try:
            session = viewer.perform(dict(operation='connect', host='192.168.1.10'))

            def poll(seq, after=None):
                for _ in range(100):
                    data = viewer.perform(dict(operation='poll', after=after, **session))
                    if data.get('sequence') == str(seq):
                        return data
                    time.sleep(.01)
                pytest.fail(str(data))

            peer.sendall(envelope(1) + envelope(4, 1) + envelope(6, 2, struct.pack('<BBHi', 1, 0, 0, 6)))
            assert poll(2)['menu']['page'] == 'Ledge'
            assert not poll(2)['recording'] and not list(tmp_path.rglob('*.kbtm'))
            started = viewer.perform(dict(operation='start_recording', **session))
            assert started['recording'] and started['record_directory'] == str(downloads)
            assert list(tmp_path.rglob('*.kbtm')) == [downloads / started['filename']]
            peer.sendall(envelope(5, 3, struct.pack('<BBBBIII', 2, 0, 1, 9, 123, 5, 4))
                         + envelope(2, 4, live_frame(), 7) + envelope(4, 5))
            live = poll(5)
            assert live['row']['fighters'] and live['scene']['mode'] == 123
            assert live['session_failures'] == live['session_drops'] == '0'
            report = viewer.perform(dict(operation='coverage', **session))
            assert set(report['observed']) == {q['name'] for q in live['row']['queries']}
            assert not set(report['observed']).intersection(report['not_observed'])
            assert len(report['not_observed']) + live['queries_seen'] == live['queries_registered']
            peer.sendall(envelope(3, 6, b'\x02', 7))
            ended = poll(6)
            assert ended['row'] is None and ended['generation'] is None and ended['winner'] == 2
            batch = viewer.perform(dict(operation='poll', since=2, **session))
            assert 'row' not in batch
            frame, result = batch['recent']
            assert frame['is_frame'] and frame['row'] == live['row'] and frame['winner'] is None
            assert not result['is_frame'] and result['row'] is None and result['winner'] == 2
            peer.sendall(envelope(5, 7, bytes([3]) + bytes(15)))
            results = poll(7, after=1)
            assert results['row'] is None and results['menu'] is None
            assert results['events'][-1]['text'].startswith('Scene: Results')
            saved = viewer.perform(dict(operation='stop_recording', **session))
            assert not saved['recording'] and not saved['record_error']
            peer.sendall(envelope(4, 8))
            assert poll(8)['status'] == 'Live'
            assert saved['filename'] == started['filename']
            clip = (downloads / saved['filename']).read_bytes()
            assert list(tmp_path.rglob('*.kbtm')) == [downloads / saved['filename']]
            packets = list(envelopes(io.BytesIO(clip), full=True))
            assert [p.kind for p in packets] == [1, 6, 5, 2, 4, 3, 5]
            assert [p.elapsed_us for p in packets[:3]] == [0, 0, 16667]
            second = viewer.perform(dict(operation='start_recording', **session))
            assert second['filename'] != saved['filename']
            assert second['record_samples'] == 0 and second['record_directory'] == str(downloads)
            assert viewer.perform(dict(operation='start_recording', **session))['filename'] == second['filename']
            peer.sendall(envelope(4, 9))
            assert poll(9)['record_samples'] == 0
            viewer.perform(dict(operation='disconnect', **session))
            assert (downloads / saved['filename']).read_bytes() == clip
            assert list(tmp_path.rglob('*.kbtm')) == [downloads / saved['filename']]
            first = viewer.perform(dict(operation='archive', offset=0, final=True, content=base64.b64encode(clip).decode()))
            frame = viewer.perform(dict(operation='seek', index=2, token=first['token']))
            assert frame['row']['fighters'] and frame['menu']['page'] == 'Ledge'
            ended = viewer.perform(dict(operation='seek', index=3, token=first['token']))
            assert ended['row'] is None and ended['end_generation'] == '7'
            assert ended['session_failures'] == ended['session_drops'] == '0'
            result = viewer.perform(dict(operation='seek', index=4, token=first['token']))
            assert result['winner'] == 2 and result['row'] is None
        finally:
            viewer.close()


def test_game_logger_start_during_decode_excludes_pending_frame(tmp_path, downloads):
    import socket
    import threading
    from workbench_telemetry import Telemetry

    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=False)
    peer, receiver = socket.socketpair()
    decoding, resume = threading.Event(), threading.Event()
    decode_frame = viewer._decode

    def delayed_decode(*args):
        decoding.set()
        assert resume.wait(2)
        return decode_frame(*args)

    with peer, receiver, patch('workbench_telemetry.require_direct_lan_route'), \
            patch.object(socket, 'create_connection', return_value=receiver), \
            patch.object(viewer, '_decode', delayed_decode):
        try:
            session = viewer.perform(dict(operation='connect', host='192.168.1.10'))
            peer.sendall(envelope(1) + envelope(2, 1, live_frame(), 7))
            assert decoding.wait(2)
            viewer.perform(dict(operation='start_recording', **session))
            resume.set()
            peer.shutdown(socket.SHUT_WR)
            viewer.worker.join(2)
            state = viewer.perform(dict(operation='poll', **session))
            assert state['status'] == 'Closed' and state['frames'] == 1
            assert not state['filename'] and not list(tmp_path.rglob('*.kbtm'))
        finally:
            resume.set()
            viewer.close()


def test_peer_close_saves_original_packets_and_counts_only_same_match_gaps(tmp_path, downloads):
    import base64
    import socket
    from types import SimpleNamespace
    from workbench_telemetry import Telemetry

    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=False)
    peer, receiver = socket.socketpair()
    wire = envelope(1) + b''.join(envelope(2, i, with_ticks(live_frame(), [tick]), 7)
                                  for i, tick in enumerate([0xffffffff, 0, 5], 1))
    with peer, receiver, patch('workbench_telemetry.require_direct_lan_route'), \
            patch.object(socket, 'create_connection', return_value=receiver):
        try:
            session = viewer.perform(dict(operation='connect', host='192.168.1.10'))
            import time
            peer.sendall(envelope(1))
            for _ in range(100):
                if viewer.perform(dict(operation='poll', **session))['status'] == 'Live':
                    break
                time.sleep(.01)
            viewer.perform(dict(operation='start_recording', **session))
            peer.sendall(wire[len(envelope(1)):])
            peer.shutdown(socket.SHUT_WR)
            viewer.worker.join(2)
            state = viewer.perform(dict(operation='poll', **session))
            assert state['status'] == 'Closed' and not state['recording']
            assert state['skipped_ticks'] == 4
            report = viewer.perform(dict(operation='coverage', **session))
            assert report['gap_events'] == 1 and report['longest_gap'] == 4
            assert report['gaps_with_drop_increase'] == 0
            recent = viewer.perform(dict(operation='poll', since=1, **session))['recent']
            assert [item['row']['global_counter'] for item in recent] == [0, 5]
            assert not viewer.perform(dict(operation='poll', since=3, **session))['recent']
            assert (downloads / state['filename']).read_bytes() == wire
            replay = viewer.perform(dict(operation='archive', offset=0, final=True,
                                         content=base64.b64encode(wire).decode()))
            assert replay['skipped_ticks'] == 4 and replay['frames'] == 3
        finally:
            viewer.close()


def test_game_logger_bounded_windows_preserve_scene_transitions(tmp_path):
    import base64
    from types import SimpleNamespace
    from workbench_telemetry import Telemetry

    raw = envelope(1) + b''.join(envelope(6, i, struct.pack('<BBHi', 1, i % 7, 0, -1))
                                 for i in range(1, 32))
    viewer = Telemetry(SimpleNamespace(directory=tmp_path, words={}), offline=True)
    try:
        first = viewer.perform(dict(operation='archive', offset=0, final=True, window=True,
                                    content=base64.b64encode(raw).decode()))
        assert [sample['index'] for sample in first['neighbors']] == list(range(1, 13))
        middle = viewer.perform(dict(operation='seek', token=first['token'], window=True, index=15))
        assert [sample['index'] for sample in middle['neighbors']] == [i for i in range(8, 28) if i != 15]
        assert all(not sample['is_frame'] and sample['row'] is None for sample in middle['neighbors'])
        assert middle['menu']['page'] == 'Assists'
        assert middle['neighbors'][7]['menu']['page'] == 'Fighter'
    finally:
        viewer.close()
