import base64
import struct
from types import SimpleNamespace
from unittest.mock import patch

import pytest

from workbench_battle import BattleLogs, MAX_BYTES, decode


def recording(samples=3, gap=False, inputs=True):
    rows = []
    for index in range(samples):
        elapsed = index * (300_000 if gap else 16_667)
        body = struct.pack('<QQQIBHH', 7, index + 10, elapsed, 42, 3 if inputs else 1, 1, 1)
        body += struct.pack('<iI', 2, 42)
        body += struct.pack('<IiQiiiQ8fBBHH', 42, 6, 0, index, max(0, index - 1), 0,
                            0x123456789abcdef0, index, 1, index * 3, 4, 1, 0, 0, index * 10,
                            0, 1, 5, 127)
        body += struct.pack('<Qfi2f2iiQ', 2, 1.5, 4, 40, 50, 1, 2, 0, max(0, 3 - index))
        if inputs:
            body += struct.pack('<IBQ6f', 1, 1, 0xffffffffffffffff, .2, .3, .4, .5, .6, .7)
        rows.append(struct.pack('<I', len(body) + 4) + body)
    length = 128 + sum(map(len, rows))
    header = bytearray(128)
    header[:8] = b'KBRYREC\0'
    struct.pack_into('<HHBBB', header, 8, 1, 128, 1, int(inputs) | (2 if gap else 0), 1)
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


@pytest.mark.parametrize('offset,fmt,value', [(8, 'H', 2), (48, 'Q', 128), (40, 'Q', 4),
                                             (128, 'I', 36), (132, 'Q', 8),
                                             (128 + 16, 'Q', 9), (128 + 37 + 8 + 36, 'f', float('nan'))])
def test_corrupt_or_unsupported_recordings_rejected(offset, fmt, value):
    data = bytearray(recording())
    struct.pack_into('<' + fmt, data, offset, value)
    with pytest.raises(ValueError):
        decode(bytes(data))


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
