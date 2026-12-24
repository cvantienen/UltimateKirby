"""Plugin-first FTP tests use an in-memory peer, never a Switch."""
import hashlib
import json
from unittest.mock import patch
from pathlib import Path
import pytest
import upload_switch as upload
import sequence_transfer as transfer
from nro_fixture import nro_fixture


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
        if command[5:] not in self.files:
            raise upload.ftplib.error_perm('550 missing')
        consume(b'bad' if self.corrupt else self.files[command[5:]])
    def nlst(self, parent): return list(self.files)
    def rename(self, source, target):
        assert target not in self.files
        self.files[target] = self.files.pop(source)
    def delete(self, path):
        if path not in self.files:
            raise upload.ftplib.error_perm('550 missing')
        del self.files[path]


NAMES = ('libkirby_assist.nro', 'libgame_reader.nro')
PATHS = ['/' + str(upload.PLUGIN_DIR / name) for name in NAMES]


def plugin(tmp_path):
    source = tmp_path / 'Standard'
    source.mkdir(parents=True)
    hashes = {}
    for name in NAMES:
        data = nro_fixture(name.encode())
        (source / name).write_bytes(data)
        hashes[name] = hashlib.sha256(data).hexdigest()
    (source / 'RELEASE_SUMMARY-1.7.6.txt').write_text('Build: Standard\n')
    (source / 'VALIDATION.json').write_text(json.dumps({
        'build': 'Standard', 'build_id': '1.7.6', 'plugins': hashes,
    }))
    return source


def test_default_installs_only_both_plugins(tmp_path):
    source = plugin(tmp_path)
    peer = FTP([])
    with patch.object(upload.ftplib, 'FTP', return_value=peer), patch.object(transfer, 'prepare') as prepare:
        upload.upload_files(source, '192.168.1.142')
    assert peer.files == {path: (source / Path(path).name).read_bytes() for path in PATHS}
    assert peer.events[-2:] == ['RETR ' + path for path in PATHS]
    prepare.assert_not_called()


def test_optional_configuration_prepared_only_after_plugin_verification(tmp_path):
    source = plugin(tmp_path)
    events = []
    class Plan:
        description = 'explicit preview'
        def details(self): return {}
    def prepare(*args, **kwargs):
        assert events[-1] == 'RETR ' + PATHS[-1]
        assert args[0].kind == 'switch2' and args[0].host == '10.1.1.9'
        events.append('config-preview')
        return Plan()
    with patch.object(upload.ftplib, 'FTP', return_value=FTP(events)), patch.object(transfer, 'prepare', side_effect=prepare), \
         patch.object(transfer, 'commit', side_effect=lambda *a: events.append('config-backup-and-sync')):
        upload.upload_files(source, '10.1.1.9', target='switch2', config_direction='switch-to-repo', config_confirmed=True)
    assert events[-2:] == ['config-preview', 'config-backup-and-sync']


@pytest.mark.parametrize('options', [{'root': '/sd'}, {'user': 'custom'}, {'password': 'custom'}])
def test_unsupported_config_connection_rejected_before_plugin_write(tmp_path, options):
    with patch.object(upload.ftplib, 'FTP') as ftp:
        with pytest.raises(ValueError, match='default anonymous SD-root'):
            upload.upload_files(plugin(tmp_path), '192.168.1.142',
                                config_direction='switch-to-repo', config_confirmed=True, **options)
        ftp.assert_not_called()


def test_custom_config_route_needs_a_label_before_upload(tmp_path):
    with patch.object(upload.ftplib, 'FTP') as ftp:
        with pytest.raises(ValueError, match='--target'):
            upload.upload_files(plugin(tmp_path), '10.1.1.9', config_direction='switch-to-repo', config_confirmed=True)
        ftp.assert_not_called()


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


@pytest.mark.parametrize('parts', [('fighters',), ('config',), ('fighters', 'config')])
def test_selected_configuration_parts_follow_plugin_verification(tmp_path, parts):
    events = []
    class Plan:
        description = 'selected preview'
        def details(self): return {}
    def prepare(*args, **kwargs):
        assert events[-1] == 'RETR ' + PATHS[-1]
        assert kwargs['parts'] == parts
        return Plan()
    with patch.object(upload.ftplib, 'FTP', return_value=FTP(events)), \
         patch.object(transfer, 'prepare', side_effect=prepare), patch.object(transfer, 'commit') as commit:
        upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='repo-to-switch',
                            config_confirmed=True, smash_closed=True, config_parts=parts)
        commit.assert_called_once()


@pytest.mark.parametrize('parts', [('fighters',), ('config',), ('fighters', 'config')])
def test_selected_folder_transfer_preserves_unselected_files(tmp_path, parts):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root, enabled in ((source, 'true'), (destination, 'false')):
        (root / 'fighters').mkdir(parents=True)
        (root / 'templates.toml').write_text('[template.example]\nactions="wait:' + ('1' if str(enabled).lower() == 'true' else '2') + '"\n')
        (root / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=' + enabled + '\n')
    before = {name: (destination / name).read_bytes() for name in ('templates.toml', 'fighters/kirby.toml')}
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=parts)
    expected = {name for name, part in [('templates.toml', 'config'), ('fighters/kirby.toml', 'fighters')] if part in parts}
    assert set(plan.source_files) == expected
    transfer.commit(plan, tmp_path / 'backups')
    for name in before:
        assert (destination / name).read_bytes() == ((source / name).read_bytes() if name in expected else before[name])


def test_no_backup_transfer_still_rechecks_and_verifies(tmp_path):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root, enabled in ((source, 'true'), (destination, 'false')):
        root.mkdir()
        (root / 'templates.toml').write_text('[template.example]\nactions="wait:' + ('1' if str(enabled).lower() == 'true' else '2') + '"\n')
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('config',))
    result = transfer.commit(plan, None)
    assert result['verified'] and result['backup'] is None
    assert (destination / 'templates.toml').read_bytes() == (source / 'templates.toml').read_bytes()
    assert sorted(p.name for p in tmp_path.iterdir()) == ['destination', 'source']
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('config',))
    (destination / 'templates.toml').write_text('[template.example]\nactions="wait:2"\n')
    with pytest.raises(RuntimeError, match='Destination changed'):
        transfer.commit(plan, None)


@pytest.mark.parametrize('backup', [True, False])
def test_upload_recovery_is_external_or_disabled(tmp_path, backup):
    class Plan:
        description = 'preview'
        def details(self): return {}
    with patch.object(upload.ftplib, 'FTP', return_value=FTP([])), \
         patch.object(transfer, 'prepare', return_value=Plan()), patch.object(transfer, 'commit') as commit, \
         patch.object(upload, 'PROJECT_ROOT', tmp_path / 'project'):
        upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='switch-to-repo',
                            config_confirmed=True, backup=backup)
    assert commit.call_args.args[1] == (tmp_path / 'project-workbench-state/config-recovery' if backup else None)
    assert upload.parse_options(['192.168.1.142', '-v', '1.2.3', '--no-backup']).backup is False


def test_selected_config_requires_source_file(tmp_path):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    source.mkdir()
    destination.mkdir()
    with pytest.raises(ValueError, match='Source file is missing: templates.toml'):
        transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('config',))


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


def test_selected_source_rejects_ambiguous_summary(tmp_path):
    source = plugin(tmp_path / 'Latestbuild-1.7.6')
    with patch.object(upload, 'DEFAULT_RELEASE_ROOT', tmp_path):
        assert upload.selected_source('1.7.6') == source
        (source / 'RELEASE_SUMMARY-1.7.6.txt').write_text('Build: Standard\nBuild: Other\n')
        with pytest.raises(RuntimeError, match='Build: Standard'):
            upload.selected_source('1.7.6')


@pytest.mark.parametrize('option', [['--include-menu'], ['--config-part', 'menu']])
def test_separate_menu_options_are_rejected(option):
    with pytest.raises(SystemExit):
        upload.parse_options(['192.168.1.142', '-v', '1.7.6', *option])


@pytest.mark.parametrize('name', NAMES)
@pytest.mark.parametrize('damage', ['missing', 'truncated', 'modified', 'symlink'])
def test_damaged_pair_fails_before_connecting(tmp_path, name, damage):
    source = plugin(tmp_path)
    path = source / name
    if damage == 'missing':
        path.unlink()
    elif damage == 'truncated':
        path.write_bytes(path.read_bytes()[:-1])
    elif damage == 'symlink':
        path.symlink_to(path.rename(tmp_path / name))
    else:
        path.write_bytes(nro_fixture(b'wrong'))
    with patch.object(upload.ftplib, 'FTP') as ftp, pytest.raises(RuntimeError):
        upload.upload_files(source, '192.168.1.142', version='1.7.6')
    ftp.assert_not_called()


@pytest.mark.parametrize('invalid', ['missing', 'version', 'incomplete'])
def test_manifest_is_mandatory_even_on_dry_run(tmp_path, invalid):
    source = plugin(tmp_path)
    manifest = source / 'VALIDATION.json'
    if invalid == 'missing':
        manifest.unlink()
    elif invalid == 'incomplete':
        data = json.loads(manifest.read_text())
        del data['plugins'][NAMES[1]]
        manifest.write_text(json.dumps(data))
    with patch.object(upload.ftplib, 'FTP') as ftp, pytest.raises(RuntimeError):
        upload.upload_files(source, '192.168.1.142', version='1.7.7' if invalid == 'version' else '1.7.6', dry_run=True)
    ftp.assert_not_called()


def test_verify_only_checks_reader_without_writes(tmp_path):
    source = plugin(tmp_path)
    peer = FTP([])
    peer.files[PATHS[0]] = (source / NAMES[0]).read_bytes()
    with patch.object(upload.ftplib, 'FTP', return_value=peer), pytest.raises(RuntimeError, match='libgame_reader'):
        upload.upload_files(source, '192.168.1.142', verify_only=True)
    assert peer.events == ['connect', *['RETR ' + path for path in PATHS]]


@pytest.mark.parametrize('backup', [True, False])
@pytest.mark.parametrize('existing', [0, 1, 2])
def test_failed_second_rename_restores_previous_state(tmp_path, backup, existing):
    class FailingFTP(FTP):
        def rename(self, source, target):
            super().rename(source, target)
            if target == PATHS[1] and source.endswith('.pending'):
                raise OSError('reply lost')
    peer = FailingFTP([])
    peer.files = {path: b'old-' + path.encode() for path in PATHS[:existing]}
    peer.files['/user.txt'] = b'preserve'
    before = peer.files.copy()
    with patch.object(upload.ftplib, 'FTP', return_value=peer), patch.object(transfer, 'prepare') as prepare, \
         patch.object(upload, 'PROJECT_ROOT', tmp_path / 'project'), pytest.raises(OSError, match='reply lost'):
        upload.upload_files(plugin(tmp_path), '192.168.1.142', config_direction='switch-to-repo',
                            config_confirmed=True, backup=backup)
    prepare.assert_not_called()
    assert peer.files == before
    copies = (tmp_path / 'project-workbench-state/plugin-recovery').glob('*/*.nro')
    assert {p.name: p.read_bytes() for p in copies} == (
        {Path(path).name: before[path] for path in PATHS[:existing]} if backup else {})


def test_pair_rechecked_before_publishing_and_config(tmp_path):
    class ChangedFTP(FTP):
        def storbinary(self, command, handle):
            super().storbinary(command, handle)
            if NAMES[1] in command:
                self.files[PATHS[1]] = b'user change'
    peer = ChangedFTP([])
    peer.files[PATHS[0]] = b'original'
    with patch.object(upload.ftplib, 'FTP', return_value=peer), patch.object(transfer, 'prepare') as prepare, \
         pytest.raises(RuntimeError, match='Destination changed'):
        upload.upload_files(plugin(tmp_path), '192.168.1.142', backup=False,
                            config_direction='switch-to-repo', config_confirmed=True)
    assert peer.files == {PATHS[0]: b'original', PATHS[1]: b'user change'}
    prepare.assert_not_called()


def test_backup_failure_prevents_all_remote_writes(tmp_path):
    peer = FTP([])
    peer.files[PATHS[1]] = b'previous'
    with patch.object(upload.ftplib, 'FTP', return_value=peer), \
         patch.object(upload, 'backup_plugins', side_effect=OSError('disk full')), \
         pytest.raises(OSError, match='disk full'):
        upload.upload_files(plugin(tmp_path), '192.168.1.142')
    assert not any(event.startswith('STOR') for event in peer.events)
    assert peer.files == {PATHS[1]: b'previous'}
