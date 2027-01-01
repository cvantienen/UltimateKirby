"""Independent folder/fighter transfers preserve unselected files."""
from pathlib import Path
from unittest.mock import Mock
from zipfile import ZipFile

import pytest
import tool_paths
import sequence_transfer as transfer


@pytest.fixture(autouse=True)
def backup_dir(tmp_path, monkeypatch):
    monkeypatch.setattr(tool_paths, 'backup_root', lambda: tmp_path / 'backups')


def catalog(root, enabled):
    root.mkdir()
    (root / 'templates.toml').write_text('[template.example]\nactions="wait:' + ('1' if str(enabled).lower() == 'true' else '2') + '"\n')
    (root / 'fighters').mkdir()
    (root / 'fighters/kirby.toml').write_text('[kirby.neutral.test]\nactions="wait:1"\n')
    (root / 'unrelated.json').write_text('{"page": 2}')


def test_whole_folder_preserves_unselected_fighters_and_legacy(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    (destination / 'fighters/yoshi.toml').write_text('[yoshi.settings]\nenabled=true\n')
    (destination / 'sequences.txt').write_text('legacy untouched')
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    assert set(plan.source_files) == {'templates.toml', 'fighters/kirby.toml'}
    result = transfer.commit(plan)
    assert result['verified']
    assert Path(result['backup']).parent == tmp_path / 'backups'
    with ZipFile(result['backup']) as archive:
        assert archive.read('templates.toml') == b'[template.example]\nactions="wait:2"\n'
    assert (destination / 'unrelated.json').read_text() == '{"page": 2}'
    assert (destination / 'fighters/yoshi.toml').exists()
    assert (destination / 'sequences.txt').read_text() == 'legacy untouched'


def test_selected_fighter_no_templates_read_and_source_recheck(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    (origin / 'templates.toml').write_text('invalid TOML ignored for fighter transfer')
    source = transfer.Endpoint('local', str(origin))
    target = transfer.Endpoint('local', str(destination))
    plan = transfer.prepare(source, target, 'kirby')
    assert list(plan.source_files) == ['fighters/kirby.toml']
    (origin / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=false\n')
    with pytest.raises(RuntimeError, match='Source changed'):
        transfer.commit(plan)
    assert not (tmp_path / 'backups').exists()


def test_destination_change_and_new_source_file_invalidate_preview(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    (destination / 'templates.toml').write_text('[settings]\nchanged=true\n')
    with pytest.raises(RuntimeError, match='Destination changed'):
        transfer.commit(plan)
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    (origin / 'fighters/yoshi.toml').write_text('[yoshi.settings]\nenabled=true\n')
    with pytest.raises(RuntimeError, match='selection changed'):
        transfer.commit(plan)


def test_full_transfer_without_templates_leaves_destination_templates_and_legacy_alone(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    (origin / 'templates.toml').unlink()
    (origin / 'configs.toml').write_text('invalid old preferences')
    (destination / 'configs.toml').write_text('legacy')
    before = (destination / 'templates.toml').read_bytes()
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    assert list(plan.source_files) == ['fighters/kirby.toml']
    transfer.commit(plan, backup=False)
    assert (destination / 'templates.toml').read_bytes() == before
    assert (destination / 'configs.toml').read_text() == 'legacy'


def test_explicit_template_file_never_selects_adjacent_fighters(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    endpoints = [transfer.Endpoint('local', str(root / 'templates.toml')) for root in (origin, destination)]
    assert list(transfer.prepare(*endpoints).source_files) == ['templates.toml']


def test_templates_only_transfer(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)), parts=('config',))
    assert set(plan.source_files) == {'templates.toml'}
    transfer.commit(plan)
    assert (destination / 'templates.toml').read_bytes() == (origin / 'templates.toml').read_bytes()


def test_remote_legacy_and_staged_paths_rejected():
    for path in ('/ultimate/kirby_assist/sequences.txt', '/ultimate/kirby_assist/sequences.upload.txt', '/ultimate/kirby_assist/config.txt', '/ultimate/kirby_assist/configs.toml', '/ultimate/kirby_assist/config.toml', '/ultimate/kirby_assist/menu.json'):
        with pytest.raises(ValueError):
            transfer.Endpoint('switch', path, Mock())


def test_mcp_rejects_unsafe_listing_before_reading():
    device = Mock()
    device.names.return_value = ['../kirby.toml']
    source = transfer.Endpoint('switch', transfer.ACTIVE, device)
    with pytest.raises(ValueError, match='Invalid remote fighter'):
        transfer.file_names(source)
    device.read.assert_not_called()


def test_mcp_transfer_reuses_devices_and_publishes_only_changes(tmp_path):
    origin = tmp_path / 'repo'
    catalog(origin, True)
    files = {transfer.ACTIVE + '/' + name: (origin / name).read_bytes()
             for name in ('templates.toml', 'fighters/kirby.toml')}
    source, target = Mock(), Mock()
    target.names.return_value = []
    source.names.side_effect = lambda path: [key.split('/')[-1] for key in files if key.rsplit('/', 1)[0] == path]
    source.read.side_effect = lambda path, limit: files.get(path)
    config = transfer.ACTIVE + '/templates.toml'
    target.read.side_effect = lambda path, limit: None if path == config else files.get(path)
    target.publish.return_value = None
    plan = transfer.prepare(transfer.Endpoint('switch-alpha', transfer.ACTIVE, source),
                            transfer.Endpoint('switch-beta', transfer.ACTIVE, target))
    with pytest.raises(TypeError):
        plan.source_files['templates.toml'] = b'changed'
    target.publish.assert_not_called()
    result = transfer.commit(plan, backup=False)
    assert result['verified'] and result['backup'] is None
    target.publish.assert_called_once_with({config: files[config]}, {config: None}, backup=False)
    assert not (tmp_path / 'backups').exists()


def test_mcp_pair_preflights_both_devices_before_publishing(tmp_path):
    origin = tmp_path / 'repo'
    catalog(origin, True)
    first, second = Mock(), Mock()
    first.names.return_value = second.names.return_value = []
    first.read.return_value = second.read.return_value = None
    second.require_closed.side_effect = RuntimeError('Close Smash')
    targets = [transfer.Endpoint('switch-alpha', transfer.ACTIVE, first), transfer.Endpoint('switch-beta', transfer.ACTIVE, second)]
    pair = transfer.SwitchPair(transfer.prepare_many(transfer.Endpoint('local', str(origin)), targets))
    with pytest.raises(RuntimeError, match='Close Smash'):
        transfer.commit(pair)
    first.publish.assert_not_called()
    second.publish.assert_not_called()


def test_editor_rechecks_mcp_original_and_reports_device_backup(tmp_path):
    from fighter_editor import Session
    path = transfer.ACTIVE + '/fighters/kirby.toml'
    device = Mock()
    original = b'[kirby.neutral.test]\nactions="wait:1"\n'
    updated = original.replace(b'wait:1', b'wait:2')
    device.names.return_value = []
    device.read.return_value = original
    device.publish.return_value = tmp_path / 'device.zip'
    editor = Session(tmp_path / 'editor')
    editor.load(transfer.Endpoint('switch-alpha', path, device))
    preview = editor.prepare_text('kirby', updated.decode(), editor.load_id, 'request')
    device.read.return_value = b'concurrent edit'
    with pytest.raises(RuntimeError, match='Destination changed'):
        editor.commit(preview['plan_id'], confirmed=True, ready=True)
    device.publish.assert_not_called()
    device.read.return_value = original
    result = editor.commit(preview['plan_id'], confirmed=True, ready=True)
    device.publish.assert_called_once_with({path: updated}, {path: original}, backup=True)
    assert result['backup'] == str(device.publish.return_value)
    assert not (tmp_path / 'backups').exists()


def test_local_backup_failure_prevents_overwrites(tmp_path, monkeypatch):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    original = (destination / 'templates.toml').read_bytes()
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    monkeypatch.setattr(transfer.switch_mcp, 'backup_files', Mock(side_effect=OSError('backup failed')))
    with pytest.raises(OSError, match='backup failed'):
        transfer.commit(plan)
    assert (destination / 'templates.toml').read_bytes() == original


def test_two_targets_recheck_before_any_write_and_skip_identical_files(tmp_path):
    roots = [tmp_path / name for name in ('source', 'one', 'two')]
    for i, root in enumerate(roots):
        catalog(root, i == 0)
    source, first, second = [transfer.Endpoint('local', str(root)) for root in roots]
    backup = tmp_path / 'backups'
    pair = transfer.SwitchPair(transfer.prepare_many(source, [first, second]))
    preview = pair.details()
    assert [row['status'] for row in preview['files']] == ['unchanged', 'replace'] * 2
    config_bytes = (roots[0] / 'templates.toml').stat().st_size
    fighter_bytes = (roots[0] / 'fighters/kirby.toml').stat().st_size
    assert preview['bytes'] == 2 * (config_bytes + fighter_bytes)
    assert preview['changed_bytes'] == 2 * config_bytes
    original = (roots[1] / 'templates.toml').read_bytes()
    (roots[2] / 'templates.toml').write_text('[menu]\nscale=85\n')
    with pytest.raises(RuntimeError, match='Destination changed'):
        transfer.commit(pair)
    assert (roots[1] / 'templates.toml').read_bytes() == original
    assert not backup.exists()
    fighter = roots[1] / 'fighters/kirby.toml'
    before = fighter.stat()
    plans = transfer.prepare_many(source, [first, second])
    result = transfer.commit(transfer.SwitchPair(plans))
    assert len(result['destinations']) == 2
    for item, root in zip(result['destinations'], roots[1:]):
        assert item['verified']
        assert (root / 'templates.toml').read_bytes() == (roots[0] / 'templates.toml').read_bytes()
    archive, = backup.iterdir()
    assert all(item['backup'] == str(archive) for item in result['destinations'])
    with ZipFile(archive) as saved:
        assert sorted(saved.namelist()) == ['1/templates.toml', '2/templates.toml']
    assert fighter.stat().st_mtime_ns == before.st_mtime_ns
    assert fighter.stat().st_ino == before.st_ino


def test_duplicate_switch_devices_are_rejected_before_reading(tmp_path):
    local = transfer.Endpoint('local', str(tmp_path))
    device = Mock()
    switches = [transfer.Endpoint(name, transfer.ACTIVE, device)
                for name in ('switch1', 'switch2')]
    with pytest.raises(ValueError, match='distinct'):
        transfer.prepare_many(local, switches)
