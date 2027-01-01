"""Plugin-first MCP tests use an in-memory peer, never a Switch."""
import hashlib
import json
from unittest.mock import patch
from pathlib import Path
import pytest
import deployment as upload
from switch_mcp import Device
from nro_fixture import nro_fixture


NAMES = ('libkirby_assist.nro', 'libgame_reader.nro')
PATHS = ['/' + str(upload.PLUGIN_DIR / name) for name in NAMES]


def plugin(tmp_path):
    source = tmp_path / 'Standard'
    (source / upload.PLUGIN_DIR).mkdir(parents=True)
    hashes = {}
    for name in NAMES:
        data = nro_fixture(name.encode())
        (source / upload.PLUGIN_DIR / name).write_bytes(data)
        hashes[name] = hashlib.sha256(data).hexdigest()
    (source / 'RELEASE_SUMMARY-1.7.6.txt').write_text('Build: Standard\n')
    (source / 'VALIDATION.json').write_text(json.dumps({
        'build': 'Standard', 'build_id': '1.7.6', 'plugins': hashes,
    }))
    return source


@pytest.mark.parametrize('name', NAMES)
@pytest.mark.parametrize('damage', ['missing', 'truncated', 'modified', 'symlink'])
def test_damaged_pair_fails_before_connecting(tmp_path, name, damage):
    source = plugin(tmp_path)
    path = source / upload.PLUGIN_DIR / name
    if damage == 'missing':
        path.unlink()
    elif damage == 'truncated':
        path.write_bytes(path.read_bytes()[:-1])
    elif damage == 'symlink':
        path.symlink_to(path.rename(tmp_path / name))
    else:
        path.write_bytes(nro_fixture(b'wrong'))
    with pytest.raises(RuntimeError):
        upload.upload_payloads(source, version='1.7.6')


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
    with pytest.raises(RuntimeError):
        upload.upload_payloads(source, '1.7.7' if invalid == 'version' else '1.7.6')


class Peer:
    def __init__(self):
        self.files = {key: b'original' for key in PATHS}
        self.running = False
        self.fail = False
        self.fail_path = PATHS[-1]

    def call(self, name, **args):
        if name == 'running_app':
            return {'running': self.running}
        if name == 'fs_stat':
            if args['path'] not in self.files:
                raise RuntimeError('missing')
            return {'type': 'file', 'size': len(self.files[args['path']])}
        if name == 'fs_list':
            return [{'name': Path(k).name} for k in self.files if str(Path(k).parent) == args['path']]
        if name == 'fs_download':
            Path(args['local_path']).write_bytes(self.files[args['remote_path']])
        elif name == 'fs_upload':
            self.files[args['remote_path']] = Path(args['local_path']).read_bytes()
        elif name == 'fs_rename':
            if self.fail == 'before' and args['to_path'] == self.fail_path and args['from_path'].endswith('.new'):
                raise RuntimeError('rename failed')
            assert args['to_path'] not in self.files
            self.files[args['to_path']] = self.files.pop(args['from_path'])
            if self.fail == 'after' and args['to_path'] == self.fail_path and args['from_path'].endswith('.new'):
                raise RuntimeError('rename failed')
        elif name == 'fs_delete':
            del self.files[args['path']]
        else:
            raise AssertionError(name)


@pytest.mark.parametrize('failure', ['before', 'after', False])
def test_pair_published_or_restored_with_external_backup(tmp_path, failure):
    from zipfile import ZipFile
    peer = Peer()
    peer.fail = failure
    original = peer.files.copy()
    device = Device('switch-lab', peer)
    pair = upload.upload_payloads(plugin(tmp_path), '1.7.6')
    with patch('tool_paths.backup_root', return_value=tmp_path):
        if failure:
            with pytest.raises(RuntimeError, match='rename failed'):
                upload.deploy(device, pair)
            assert peer.files == original
        else:
            upload.deploy(device, pair)
            assert peer.files == {'/' + str(path): data for path, data in pair}
            upload.deploy(device, pair, verify=True)
    archive, = tmp_path.glob('*.zip')
    with ZipFile(archive) as z:
        assert {k: z.read(k[1:]) for k in original} == original


def test_running_game_blocks_writes(tmp_path):
    peer = Peer()
    peer.running = True
    original = peer.files.copy()
    with pytest.raises(RuntimeError, match='close'):
        upload.deploy(Device('switch', peer), upload.upload_payloads(plugin(tmp_path)), backup=False)
    assert peer.files == original


@pytest.mark.parametrize('failure', ['before', 'after', False])
def test_workbench_mcp_failure_restores_plugins_with_selected_fighter(tmp_path, failure):
    from types import SimpleNamespace
    import workbench
    import sequence_transfer as transfer
    root = plugin(tmp_path)
    fighter = root / 'ultimate/kirby_assist/fighters/kirby.toml'
    fighter.parent.mkdir(parents=True)
    fighter.write_bytes(b'[kirby.settings]\nauto_di_default=true\n')
    peer = Peer()
    peer.fail_path = transfer.ACTIVE + '/fighters/kirby.toml'
    peer.files[peer.fail_path] = b'old config'
    peer.fail = failure
    original = peer.files.copy()
    device = Device('switch-lab', peer)
    app = workbench.Workbench.__new__(workbench.Workbench)
    app.offline_smoke = False
    app.history = SimpleNamespace(perform=lambda action, details, publish: publish())
    app.servers = {'switch-lab': device}
    with patch('tool_paths.release_root', return_value=root):
        ok = app.upload_release('1.7.6', ['switch-lab'], config_parts=['fighters'], backup=False)
    assert ok == (not failure)
    if failure:
        assert peer.files == original
    else:
        assert peer.files[peer.fail_path] == fighter.read_bytes()
        assert all(peer.files[k] != original[k] for k in PATHS)
