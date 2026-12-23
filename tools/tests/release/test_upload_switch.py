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
        consume(b'bad' if self.corrupt else self.files[command[5:]])


def plugin(tmp_path):
    source = tmp_path / 'Standard'
    source.mkdir()
    (source / 'libkirby_assist.nro').write_bytes(nro_fixture(b'plugin'))
    return source


def diagnostic_metadata(payload=nro_fixture(b"plugin"), version="1.7.6"):
    return json.dumps({
        "build": "Diagnostic",
        "build_id": version,
        "diagnostic_mode": "skyline-logging",
        "shared_runtime": True,
        "plugin_sha256": hashlib.sha256(payload).hexdigest(),
    })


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
        assert events[-1] == 'RETR /' + str(upload.PLUGIN)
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
        (root / 'configs.toml').write_text('[settings]\nenabled=' + enabled + '\n[menu]\nscale=' + ('100' if enabled == 'true' else '90') + '\n')
        (root / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=' + enabled + '\n')
    before = {name: (destination / name).read_bytes() for name in ('configs.toml', 'fighters/kirby.toml')}
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=parts)
    expected = {name for name, part in [('configs.toml', 'config'), ('fighters/kirby.toml', 'fighters')] if part in parts}
    assert set(plan.source_files) == expected
    transfer.commit(plan, tmp_path / 'backups')
    for name in before:
        assert (destination / name).read_bytes() == ((source / name).read_bytes() if name in expected else before[name])


def test_no_backup_transfer_still_rechecks_and_verifies(tmp_path):
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root, enabled in ((source, 'true'), (destination, 'false')):
        root.mkdir()
        (root / 'configs.toml').write_text('[settings]\nenabled=' + enabled + '\n')
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('config',))
    result = transfer.commit(plan, None)
    assert result['verified'] and result['backup'] is None
    assert (destination / 'configs.toml').read_bytes() == (source / 'configs.toml').read_bytes()
    assert sorted(p.name for p in tmp_path.iterdir()) == ['destination', 'source']
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), parts=('config',))
    (destination / 'configs.toml').write_text('[settings]\nenabled=false\n')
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
    with pytest.raises(ValueError, match='Source file is missing: configs.toml'):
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


def test_source_identity_rejects_cross_mode_without_network(tmp_path):
    version = '1.7.6'
    release = tmp_path / f'Latestbuild-{version}'
    for label in ('Standard', 'Diagnostic'):
        folder = release / label
        folder.mkdir(parents=True)
        (folder / f'RELEASE_SUMMARY-{version}.txt').write_text(f'Build: {label}\n')
        if label == 'Diagnostic':
            (folder / 'VALIDATION.json').write_text(diagnostic_metadata())
    with patch.object(upload, 'DEFAULT_RELEASE_ROOT', tmp_path), patch.object(upload.ftplib, 'FTP') as ftp:
        assert upload.selected_source(version).name == 'Standard'
        assert upload.selected_source(version, diagnostic=True).name == 'Diagnostic'
        (release / 'Standard' / f'RELEASE_SUMMARY-{version}.txt').write_text('Build: Diagnostic\n')
        with pytest.raises(RuntimeError, match='Build: Standard'):
            upload.selected_source(version)
        with pytest.raises(RuntimeError, match='--diagnostic'):
            upload.upload_files(release / 'Diagnostic', '192.168.1.142', dry_run=True)
        ftp.assert_not_called()


def test_explicit_diagnostic_dry_run_is_labeled(tmp_path, capsys):
    source = tmp_path / 'Diagnostic'
    source.mkdir()
    (source / 'libkirby_assist.nro').write_bytes(nro_fixture(b'plugin'))
    (source / 'RELEASE_SUMMARY-1.7.6.txt').write_text('Build: Diagnostic\n')
    (source / 'VALIDATION.json').write_text(diagnostic_metadata())
    with patch.object(upload.ftplib, 'FTP') as ftp:
        upload.upload_files(source, '192.168.1.142', version='1.7.6', diagnostic=True, dry_run=True)
        ftp.assert_not_called()
    assert 'Build: Diagnostic (Standard runtime with Skyline logging)' in capsys.readouterr().out


@pytest.mark.parametrize('metadata', [
    {},
    {'build': 'Diagnostic', 'diagnostic_mode': 'no-startup', 'same_binary_execution_toggle': True},
    {'build': 'Diagnostic', 'diagnostic_mode': 'retained-live', 'same_binary_execution_toggle': False},
    {'build': 'Diagnostic', 'diagnostic_mode': 'retained-live', 'same_binary_execution_toggle': 1},
])
def test_legacy_or_incomplete_diagnostic_metadata_rejected_before_connection(tmp_path, metadata):
    import json
    source = tmp_path / 'Latestbuild-1.7.6' / 'Diagnostic'
    source.mkdir(parents=True)
    (source / 'RELEASE_SUMMARY-1.7.6.txt').write_text('Build: Diagnostic\n')
    (source / 'VALIDATION.json').write_text(json.dumps(metadata))
    with patch.object(upload, 'DEFAULT_RELEASE_ROOT', tmp_path), patch.object(upload.ftplib, 'FTP') as ftp:
        with pytest.raises(RuntimeError, match='shared runtime'):
            upload.selected_source('1.7.6', diagnostic=True)
        with pytest.raises(RuntimeError, match='shared runtime'):
            upload.upload_files(source, '192.168.1.142', version='1.7.6', diagnostic=True, dry_run=True)
        ftp.assert_not_called()


@pytest.mark.parametrize('label', ['DiagnosticRetained', 'DiagnosticConfig', 'DiagnosticMenu', 'Standard'])
def test_diagnostic_cannot_upload_other_build_folder(tmp_path, label):
    with patch.object(upload.ftplib, 'FTP') as ftp:
        with pytest.raises(RuntimeError, match='build folder'):
            upload.upload_files(tmp_path / label, '192.168.1.142', diagnostic=True, dry_run=True)
        ftp.assert_not_called()


@pytest.mark.parametrize('option', [['--include-menu'], ['--config-part', 'menu']])
def test_separate_menu_options_are_rejected(option):
    with pytest.raises(SystemExit):
        upload.parse_options(['192.168.1.142', '-v', '1.7.6', *option])


@pytest.mark.parametrize("label", ["Standard", "Diagnostic"])
def test_manifest_mismatch_fails_before_connecting(tmp_path, label):
    source = tmp_path / label
    source.mkdir()
    plugin = source / "libkirby_assist.nro"
    plugin.write_bytes(nro_fixture(b"wrong"))
    (source / "RELEASE_SUMMARY-1.7.6.txt").write_text(f"Build: {label}\n")
    metadata = json.loads(diagnostic_metadata())
    metadata["build"] = label
    (source / "VALIDATION.json").write_text(json.dumps(metadata))
    with patch.object(upload.ftplib, "FTP") as ftp:
        with pytest.raises(RuntimeError, match="SHA-256"):
            upload.upload_files(source, "192.168.1.142", version="1.7.6", diagnostic=label == "Diagnostic")
        ftp.assert_not_called()


def test_truncated_nro_fails_before_connecting(tmp_path):
    source = plugin(tmp_path)
    binary = source / "libkirby_assist.nro"
    binary.write_bytes(binary.read_bytes()[:-1])
    with patch.object(upload.ftplib, "FTP") as ftp:
        with pytest.raises(RuntimeError, match="truncated"):
            upload.upload_files(source, "192.168.1.142")
        ftp.assert_not_called()


def test_versioned_standard_requires_hash_manifest(tmp_path):
    with patch.object(upload.ftplib, "FTP") as ftp, pytest.raises(RuntimeError, match="metadata"):
        upload.upload_files(plugin(tmp_path), "192.168.1.142", version="1.7.6")
    ftp.assert_not_called()
