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


@pytest.mark.parametrize('parts', [('fighters',), ('config',), ('menu',), ('fighters', 'config', 'menu')])
def test_selected_configuration_parts_follow_plugin_verification(tmp_path, parts):
    events = []
    class Plan:
        description = 'selected preview'
        def details(self): return {}
    def prepare(*args, **kwargs):
        assert events[-1] == 'RETR /' + str(upload.PLUGIN)
        assert kwargs['parts'] == parts
        return Plan()
    with patch.object(upload.ftplib, 'FTP', return_value=FTP(events)), \
         patch.object(transfer, 'prepare', side_effect=prepare), patch.object(transfer, 'commit') as commit:
        upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='repo-to-switch',
                            config_confirmed=True, smash_closed=True, config_parts=parts)
        commit.assert_called_once()


@pytest.mark.parametrize('parts', [('fighters',), ('config',), ('menu',), ('fighters', 'config', 'menu')])
def test_selected_folder_transfer_preserves_unselected_files(tmp_path, parts):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root, enabled in ((source, 'true'), (destination, 'false')):
        (root / 'fighters').mkdir(parents=True)
        (root / 'config.toml').write_text('[universal.settings]\nenabled=' + enabled + '\n')
        (root / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=' + enabled + '\n')
        (root / 'menu.json').write_text('{}' if enabled == 'true' else '{"old": true}')
    before = {name: (destination / name).read_bytes() for name in ('config.toml', 'fighters/kirby.toml', 'menu.json')}
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=parts)
    expected = {name for name, part in [('config.toml', 'config'), ('fighters/kirby.toml', 'fighters'), ('menu.json', 'menu')] if part in parts}
    assert set(plan.source_files) == expected
    transfer.commit(plan, tmp_path / 'backups')
    for name in before:
        assert (destination / name).read_bytes() == ((source / name).read_bytes() if name in expected else before[name])


def test_selected_menu_requires_source_file(tmp_path):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    source.mkdir()
    destination.mkdir()
    with pytest.raises(ValueError, match='Source file is missing: menu.json'):
        transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('menu',))


def test_selected_fighters_recheck_selection_before_commit(tmp_path):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root in (source, destination):
        (root / 'fighters').mkdir(parents=True)
    (source / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=true\n')
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('fighters',))
    (source / 'fighters/mario.toml').write_text('[mario.settings]\nenabled=true\n')
    with pytest.raises(RuntimeError, match='selection changed'):
        transfer.commit(plan, tmp_path / 'backups')
    assert not (destination / 'fighters/kirby.toml').exists()


def test_unconfirmed_config_transfer_fails_without_connection(tmp_path):
    with patch.object(upload.ftplib, 'FTP') as ftp:
        with pytest.raises(ValueError, match='confirm'):
            upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='switch-to-repo')
        ftp.assert_not_called()
