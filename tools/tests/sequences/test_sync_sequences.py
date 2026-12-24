"""Independent folder/fighter transfers preserve unselected files."""
from pathlib import Path
import pytest
import sequence_transfer as transfer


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
    result = transfer.commit(plan, tmp_path / 'backups')
    assert result['verified']
    assert (Path(result['backup']) / 'before/templates.toml').read_text().startswith('[template.example]\nactions="wait:2"\n')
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
        transfer.commit(plan, tmp_path / 'backups')
    assert not (tmp_path / 'backups').exists()


def test_destination_change_and_new_source_file_invalidate_preview(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    (destination / 'templates.toml').write_text('[settings]\nchanged=true\n')
    with pytest.raises(RuntimeError, match='Destination changed'):
        transfer.commit(plan, tmp_path / 'backups')
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    (origin / 'fighters/yoshi.toml').write_text('[yoshi.settings]\nenabled=true\n')
    with pytest.raises(RuntimeError, match='selection changed'):
        transfer.commit(plan, tmp_path / 'backups')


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
    transfer.commit(plan, None)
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
    transfer.commit(plan, tmp_path / 'backups')
    assert (destination / 'templates.toml').read_bytes() == (origin / 'templates.toml').read_bytes()


def test_remote_legacy_and_staged_paths_rejected():
    for path in ('/ultimate/kirby_assist/sequences.txt', '/ultimate/kirby_assist/sequences.upload.txt', '/ultimate/kirby_assist/config.txt', '/ultimate/kirby_assist/configs.toml', '/ultimate/kirby_assist/config.toml', '/ultimate/kirby_assist/menu.json'):
        with pytest.raises(ValueError):
            transfer.Endpoint('switch1', path)


def test_host_backups_all_verified_before_first_config_overwrite(tmp_path, monkeypatch):
    origin = tmp_path / 'repo'
    catalog(origin, True)
    events = []
    originals = {'templates.toml': b'[template.example]\nactions="wait:2"\n',
                 'fighters/kirby.toml': b'[kirby.settings]\nenabled=false\n'}
    source = transfer.Endpoint('local', str(origin))
    target = transfer.Endpoint('switch1', transfer.ACTIVE)
    plan = transfer.FolderPlan(source, target, None,
                              {name: (origin / name).read_bytes() for name in originals}, originals, 'test')
    files = {transfer.ACTIVE + '/' + name: raw for name, raw in originals.items()}
    class Peer:
        def __enter__(self): return self
        def __exit__(self, *args): pass
        def cwd(self, path): pass
        def rename(self, source, destination):
            files[destination] = files.pop(source)
        def delete(self, path):
            del files[path]
        def storbinary(self, command, handle):
            path = command[5:]
            backups = list((tmp_path / 'backups').iterdir())
            assert len(backups) == 1
            for name, raw in originals.items():
                assert (backups[0] / 'before' / name).read_bytes() == raw
            events.append(('write', path))
            files[path] = handle.read()
        def retrbinary(self, command, consume):
            path = command[5:]
            events.append(('read', path))
            consume(files[path])
    monkeypatch.setattr(transfer, 'connect', lambda endpoint: Peer())
    result = transfer.commit(plan, tmp_path / 'backups')
    assert result['verified']
    assert all(not path.endswith('.bak') for _, path in events)
    writes = [path for operation, path in events if operation == 'write']
    assert len(writes) == len(originals) and all(path.endswith('.pending') for path in writes)
    assert files == {transfer.ACTIVE + '/' + name: raw for name, raw in plan.source_files.items()}


@pytest.mark.parametrize('failure', ['stage', 'publish', 'conflict', 'lost_reply'])
def test_remote_failure_preserves_originals_and_concurrent_edits(monkeypatch, failure):
    before = {'/a': b'old', '/b': b'prior', '/new': None}
    files = {'/a': b'old', '/b': b'prior'}
    monkeypatch.setattr(transfer, 'remote_read', lambda ftp, path: files.get(path))

    class Peer:
        def cwd(self, path): pass
        def storbinary(self, command, handle):
            path = command[5:]
            files[path] = handle.read()
            if path.startswith('/b.'):
                if failure == 'stage':
                    files[path] = b'torn'
                if failure == 'conflict':
                    files['/b'] = b'external edit'
        def rename(self, source, destination):
            if failure == 'publish' and source.endswith('.pending') and destination == '/b':
                raise OSError('rename refused')
            assert destination not in files
            files[destination] = files.pop(source)
            if failure == 'lost_reply' and source == '/b':
                raise OSError('lost rename reply')
        def delete(self, path):
            del files[path]

    with pytest.raises((RuntimeError, OSError)):
        transfer.publish_remote(Peer(), {'/a': b'one', '/new': b'two', '/b': b'three'}, before)
    assert files == {'/a': b'old', '/b': b'external edit' if failure == 'conflict' else b'prior'}


def test_host_backup_failure_prevents_all_configuration_overwrites(tmp_path, monkeypatch):
    origin = tmp_path / 'repo'
    catalog(origin, True)
    original = b'[template.example]\nactions="wait:2"\n'
    (origin / 'fighters/kirby.toml').unlink()
    source = transfer.Endpoint('local', str(origin))
    target = transfer.Endpoint('switch1', transfer.ACTIVE)
    data = {'templates.toml': (origin / 'templates.toml').read_bytes()}
    plan = transfer.FolderPlan(source, target, None, data, {'templates.toml': original}, 'test')
    events = []
    class Peer:
        def __enter__(self): return self
        def __exit__(self, *args): pass
        def storbinary(self, command, handle):
            events.append(command)
        def retrbinary(self, command, consume):
            consume(b'corrupt backup' if command.endswith('.bak') else original)
    monkeypatch.setattr(transfer, 'connect', lambda endpoint: Peer())
    from unittest.mock import patch
    with patch.object(transfer, 'write_generated', side_effect=OSError('backup failed')):
        with pytest.raises(OSError, match='backup failed'):
            transfer.commit(plan, tmp_path / 'backups')
    assert not events


def test_explicit_direction_target_confirmation_required_before_connection():
    from unittest.mock import patch
    import sync_sequences as sync
    with patch('sequence_transfer.connect') as connection:
        for args in ([], ['--direction', 'repo-to-switch', '--target', 'switch1'],
                     ['--direction', 'repo-to-switch', '--target', 'switch1', '--confirm']):
            with pytest.raises(SystemExit):
                sync.main(args)
        connection.assert_not_called()


def test_cli_preview_uses_saved_switch_route(tmp_path, monkeypatch):
    import sync_sequences as sync
    from unittest.mock import patch
    monkeypatch.setenv("KIRBY_ASSIST_STATE_DIR", str(tmp_path))
    (tmp_path / "preferences.json").write_text('{"switch2_host":"10.0.0.8","switch2_port":5100}')
    with patch.object(transfer, "prepare") as prepare, patch.object(transfer, "commit") as commit:
        sync.main(["--direction", "repo-to-switch", "--target", "switch2", "--dry-run"])
        destination = prepare.call_args.args[1]
        assert (destination.host, destination.port) == ("10.0.0.8", 5100)
        commit.assert_not_called()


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
        transfer.commit(pair, backup)
    assert (roots[1] / 'templates.toml').read_bytes() == original
    assert not backup.exists()
    fighter = roots[1] / 'fighters/kirby.toml'
    before = fighter.stat()
    plans = transfer.prepare_many(source, [first, second])
    result = transfer.commit(transfer.SwitchPair(plans), backup)
    assert len(result['destinations']) == 2
    for item, root in zip(result['destinations'], roots[1:]):
        assert item['verified']
        assert (root / 'templates.toml').read_bytes() == (roots[0] / 'templates.toml').read_bytes()
        assert not (Path(item['backup']) / 'before/fighters/kirby.toml').exists()
    assert fighter.stat().st_mtime_ns == before.st_mtime_ns
    assert fighter.stat().st_ino == before.st_ino


def test_duplicate_switch_addresses_are_rejected_before_reading(tmp_path):
    local = transfer.Endpoint('local', str(tmp_path))
    switches = [transfer.Endpoint(name, transfer.ACTIVE, 5000, '192.168.1.7')
                for name in ('switch1', 'switch2')]
    with pytest.raises(ValueError, match='distinct'):
        transfer.prepare_many(local, switches)
