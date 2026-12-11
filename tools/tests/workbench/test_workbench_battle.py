import base64
import struct
from types import SimpleNamespace
from unittest.mock import patch

import pytest

from workbench_battle import BattleLogs, MAX_BYTES, decode


def recording(samples=3, gap=False, inputs=True, version=1):
    rows = []
    for index in range(samples):
        elapsed = index * (300_000 if gap else 16_667)
        body = struct.pack('<QQQIBHH', 7, index + 10, elapsed, 42, (3 if inputs else 1) | (4 if version >= 3 else 0), 1, 1)
        body += struct.pack('<iI', 2, 42)
        body += struct.pack('<IiQiiiQ8fBBHH', 42, 6, 0, index, max(0, index - 1), 0,
                            0x123456789abcdef0, index, 1, index * 3, 4, 1, 0, 0, index * 10,
                            0, 1, 5, {1: 127, 2: 255, 3: 511}[version])
        body += struct.pack('<Qfi2f2iiQ', 2, 1.5, 4, 40, 50, 1, 2, 0, max(0, 3 - index))
        if version >= 2:
            body += struct.pack('<i3fBHBIi', 2, -1, 1.25, 45, 5, 0x8001, 2, 99, 4)
        if version >= 3:
            body += struct.pack('<B4fQ', 4, 12, 30, -1, 0, 77)
        if inputs:
            body += struct.pack('<IBQ6f', 1, 1, 0xffffffffffffffff, .2, .3, .4, .5, .6, .7)
        if version >= 3:
            body += struct.pack('<IIiQi5fH', 1, 0x10000001, 19, 42, 4, 1, 2, 3, -4, 5, 3)
        rows.append(struct.pack('<I', len(body) + 4) + body)
    length = 128 + sum(map(len, rows))
    header = bytearray(128)
    header[:8] = b'KBRYREC\0'
    struct.pack_into('<HHBBB', header, 8, version, 128, 1, int(inputs) | (2 if gap else 0) | (16 if version >= 2 else 0), 1)
    if version >= 2:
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


def test_gap_prevents_false_damage_and_stock_attribution():
    result = decode(recording(gap=True, inputs=False))
    assert [event['type'] for event in result['events']] == ['gap', 'gap']
    assert result['summary']['warnings']
    assert not result['summary']['input_recorded']


@pytest.mark.parametrize('offset,fmt,value', [(8, 'H', 5), (48, 'Q', 128), (40, 'Q', 4),
                                             (128, 'I', 36), (132, 'Q', 8),
                                             (128 + 16, 'Q', 9), (128 + 37 + 8 + 36, 'f', float('nan'))])
def test_corrupt_or_unsupported_recordings_rejected(offset, fmt, value):
    data = bytearray(recording())
    struct.pack_into('<' + fmt, data, offset, value)
    with pytest.raises(ValueError):
        decode(bytes(data))


@pytest.mark.parametrize('version', [2, 3])
def test_current_formats_results_context_and_coverage(version):
    result = decode(recording(version=version))
    assert result['summary']['winner_entries'] == [2, 7]
    assert result['records'][0]['fighters'][0]['battle']['capture_targets'] == [None, 99]
    assert result['records'][0]['fighters'][0]['battle']['active_attacks'] == 0x8001
    coverage = result['summary']['coverage']
    assert coverage['max_interval_us'] == 16_667
    assert coverage['update_holes'] == '0'
    if version == 3:
        assert result['records'][0]['fighters'][0]['surfaces'][0]['material'] == '77'
        assert result['records'][0]['objects'][0]['position'] == [1, 2, 3]
        assert coverage['unique_objects'] == 1
        assert coverage['surface_samples'] == 3
    else:
        assert result['records'][0]['objects'] == []
    assert 'simulation-frame' in coverage['timing']


@pytest.mark.parametrize('field', ['result', 'context', 'surface', 'object_count', 'object_id'])
def test_current_format_corrupt_extensions_are_rejected(field):
    data = bytearray(recording(samples=1, version=3, inputs=False))
    fighter_start = 128 + 45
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
    second = 128 + struct.unpack_from('<I', data, 128)[0]
    struct.pack_into('<Q', data, second + 12, 13)
    struct.pack_into('<Q', data, 88, 13)
    result = decode(bytes(data))
    assert [event['type'] for event in result['events']] == ['gap']
    assert result['summary']['coverage']['update_holes'] == '2'


def test_valid_recording_above_old_eight_mib_limit():
    result = decode(recording(samples=30_000, version=3))
    assert 8 * 1024 * 1024 < result['summary']['byte_length'] <= MAX_BYTES
    assert result['summary']['count'] == 30_000


def test_eighteen_mib_import_limit(tmp_path):
    logs = BattleLogs(app(tmp_path))
    first = logs.perform({'operation': 'import', 'content': base64.b64encode(recording(version=3)).decode()})
    assert logs.get(first['id'])['summary']['version'] == 3
    with pytest.raises(ValueError, match='18 MiB'):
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


def recording_v4(extension=None, extension_length=None, options=8):
    if extension is None:
        extension = query_tlv() + controller_tlv() + coverage_tlv()
    body = struct.pack('<QQQIBHH', 7, 10, 100, 42, options, 0, 0)
    if options & 8:
        body += struct.pack('<I', len(extension) if extension_length is None else extension_length) + extension
    row = struct.pack('<I', len(body) + 4) + body
    header = bytearray(recording(samples=0, inputs=False, version=3)[:128])
    struct.pack_into('<H', header, 8, 4)
    struct.pack_into('<Q', header, 40, 1)
    struct.pack_into('<Q', header, 48, 128 + len(row))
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
    tlv(3, bytes(15)), query_tlv() * 257 + coverage_tlv(),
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
    body = struct.pack('<QQQIBHH', 7, 11, 129, 42, 0, 0, 0)
    data += struct.pack('<I', len(body) + 4) + body
    struct.pack_into('<Q', data, 40, 2)
    struct.pack_into('<Q', data, 48, len(data))
    struct.pack_into('<Q', data, 88, 11)
    with pytest.raises(ValueError, match='ordering'):
        decode(bytes(data))


def test_v4_unknown_header_bits_and_reserved_byte_are_rejected():
    for offset, value in ((13, 64), (121, 1)):
        data = bytearray(recording_v4())
        data[offset] = value
        with pytest.raises(ValueError):
            decode(bytes(data))


def test_v4_no_extension_and_v3_prefix_remain_supported():
    row = decode(recording_v4(options=0))['records'][0]
    assert row['queries'] == [] and row['controllers'] == [] and row['capture_coverage'] is None
    data = bytearray(recording(version=3))
    struct.pack_into('<H', data, 8, 4)
    result = decode(bytes(data))
    assert result['records'][0]['fighters'][0]['surfaces'][0]['material'] == '77'
    assert result['records'][0]['objects'][0]['id'] == 0x10000001
    assert result['summary']['winner_entries'] == [2, 7]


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
