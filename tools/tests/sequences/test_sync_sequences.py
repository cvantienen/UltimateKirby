"""Independent folder/fighter transfers preserve unselected files."""
from pathlib import Path
import pytest
import sequence_transfer as transfer


def catalog(root, enabled):
    root.mkdir()
    (root / 'config.toml').write_text('[universal.settings]\nenabled=' + str(enabled).lower() + '\n')
    (root / 'fighters').mkdir()
    (root / 'fighters/kirby.toml').write_text('[kirby.neutral.test]\nactions="wait:1"\n')
    (root / 'menu.json').write_text('{"page": 2}')


def test_whole_folder_preserves_unselected_fighters_menu_and_legacy(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    (destination / 'fighters/yoshi.toml').write_text('[yoshi.settings]\nenabled=true\n')
    (destination / 'sequences.txt').write_text('legacy untouched')
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    assert set(plan.source_files) == {'config.toml', 'fighters/kirby.toml'}
    result = transfer.commit(plan, tmp_path / 'backups')
    assert result['verified']
    assert (Path(result['backup']) / 'before/config.toml').read_text().endswith('false\n')
    assert (destination / 'menu.json').read_text() == '{"page": 2}'
    assert (destination / 'fighters/yoshi.toml').exists()
    assert (destination / 'sequences.txt').read_text() == 'legacy untouched'


def test_selected_fighter_no_settings_read_and_source_recheck(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    (origin / 'config.toml').write_text('invalid TOML ignored for fighter transfer')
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
    (destination / 'config.toml').write_text('[universal.settings]\nchanged=true\n')
    with pytest.raises(RuntimeError, match='Destination changed'):
        transfer.commit(plan, tmp_path / 'backups')
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)))
    (origin / 'fighters/yoshi.toml').write_text('[yoshi.settings]\nenabled=true\n')
    with pytest.raises(RuntimeError, match='selection changed'):
        transfer.commit(plan, tmp_path / 'backups')


def test_menu_requires_explicit_selection(tmp_path):
    origin, destination = tmp_path / 'repo', tmp_path / 'device'
    catalog(origin, True)
    catalog(destination, False)
    plan = transfer.prepare(transfer.Endpoint('local', str(origin)), transfer.Endpoint('local', str(destination)), include_menu=True)
    assert 'menu.json' in plan.source_files


def test_remote_legacy_and_staged_paths_rejected():
    for path in ('/ultimate/kirby_assist/sequences.txt', '/ultimate/kirby_assist/sequences.upload.txt', '/ultimate/kirby_assist/config.txt'):
        with pytest.raises(ValueError):
            transfer.Endpoint('switch1', path)


def test_remote_backups_all_verified_before_first_config_overwrite(tmp_path, monkeypatch):
    origin = tmp_path / 'repo'
    catalog(origin, True)
    events = []
    originals = {'config.toml': b'[universal.settings]\nenabled=false\n',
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
        def storbinary(self, command, handle):
            path = command[5:]
            events.append(('write', path))
            files[path] = handle.read()
        def retrbinary(self, command, consume):
            path = command[5:]
            events.append(('read', path))
            consume(files[path])
    monkeypatch.setattr(transfer, 'connect', lambda endpoint: Peer())
    result = transfer.commit(plan, tmp_path / 'backups')
    assert result['verified']
    first_write = next(i for i, event in enumerate(events) if event[0] == 'write' and not event[1].endswith('.bak'))
    for name in originals:
        assert ('read', transfer.ACTIVE + '/' + name + '.workbench.bak') in events[:first_write]


def test_remote_backup_failure_prevents_all_configuration_overwrites(tmp_path, monkeypatch):
    origin = tmp_path / 'repo'
    catalog(origin, True)
    original = b'[universal.settings]\nenabled=false\n'
    (origin / 'fighters/kirby.toml').unlink()
    source = transfer.Endpoint('local', str(origin))
    target = transfer.Endpoint('switch1', transfer.ACTIVE)
    data = {'config.toml': (origin / 'config.toml').read_bytes()}
    plan = transfer.FolderPlan(source, target, None, data, {'config.toml': original}, 'test')
    events = []
    class Peer:
        def __enter__(self): return self
        def __exit__(self, *args): pass
        def storbinary(self, command, handle):
            events.append(command)
        def retrbinary(self, command, consume):
            consume(b'corrupt backup' if command.endswith('.bak') else original)
    monkeypatch.setattr(transfer, 'connect', lambda endpoint: Peer())
    with pytest.raises(RuntimeError, match='Read-back verification failed'):
        transfer.commit(plan, tmp_path / 'backups')
    assert events == ['STOR ' + transfer.ACTIVE + '/config.toml.workbench.bak']
