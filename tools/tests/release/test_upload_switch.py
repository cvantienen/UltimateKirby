"""Plugin-first FTP tests use an in-memory peer, never a Switch."""
from unittest.mock import patch
from pathlib import Path
import pytest
import upload_switch as upload
import sequence_transfer as transfer


class FTP:
    def __init__(self, events, corrupt=False):
        self.events, self.files, self.corrupt = events, {}, corrupt
    def __enter__(self): return self
    def __exit__(self, *args): pass
    def connect(self, *args, **kwargs): self.events.append('connect')
    def login(self, *args): pass
    def storbinary(self, command, handle):
        self.events.append(command)
        self.files[command[5:]] = handle.read()
    def retrbinary(self, command, consume):
        self.events.append(command)
        consume(b'bad' if self.corrupt else self.files[command[5:]])


def plugin(tmp_path):
    source = tmp_path / 'Standard'
    source.mkdir()
    (source / 'libkirby_assist.nro').write_bytes(bytes(16) + b'NRO0plugin')
    return source


def test_default_reads_only_plugin_and_no_backup_or_config(tmp_path):
    source = plugin(tmp_path)
    events = []
    with patch.object(upload.ftplib, 'FTP', return_value=FTP(events)), patch.object(transfer, 'prepare') as prepare:
        upload.upload_files(source, '192.168.1.142')
    assert events == ['connect', 'STOR /' + str(upload.PLUGIN), 'RETR /' + str(upload.PLUGIN)]
    prepare.assert_not_called()
    assert list(upload.upload_payloads(source)) == [(upload.PLUGIN, (source / 'libkirby_assist.nro').read_bytes())]


def test_optional_configuration_prepared_only_after_plugin_verification(tmp_path):
    source = plugin(tmp_path)
    events = []
    class Plan:
        description = 'explicit preview'
        def details(self): return {}
    def prepare(*args, **kwargs):
        assert events[-1] == 'RETR /' + str(upload.PLUGIN)
        events.append('config-preview')
        return Plan()
    with patch.object(upload.ftplib, 'FTP', return_value=FTP(events)), patch.object(transfer, 'prepare', side_effect=prepare), \
         patch.object(transfer, 'commit', side_effect=lambda *a: events.append('config-backup-and-sync')):
        upload.upload_files(source, '192.168.1.142', config_direction='switch-to-repo', config_confirmed=True)
    assert events[-2:] == ['config-preview', 'config-backup-and-sync']


def test_plugin_verification_failure_prevents_configuration_reads(tmp_path):
    with patch.object(upload.ftplib, 'FTP', return_value=FTP([], corrupt=True)), patch.object(transfer, 'prepare') as prepare:
        with pytest.raises(RuntimeError, match='verification failed'):
            upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='switch-to-repo', config_confirmed=True)
        prepare.assert_not_called()


def test_dry_run_never_connects_and_legacy_switch_rejected(tmp_path):
    with patch.object(upload.ftplib, 'FTP') as ftp:
        upload.upload_files(plugin(tmp_path), '192.168.1.142', dry_run=True)
        ftp.assert_not_called()
    with pytest.raises(SystemExit):
        upload.parse_options(['192.168.1.142', '-v', '1.7.6', '--replace-sequences'])


def test_unconfirmed_config_transfer_fails_without_connection(tmp_path):
    with patch.object(upload.ftplib, 'FTP') as ftp:
        with pytest.raises(ValueError, match='confirm'):
            upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='switch-to-repo')
        ftp.assert_not_called()
