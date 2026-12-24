"""Exercise the optional transport without contacting a console."""
import ftplib
import json
from pathlib import PurePosixPath
from unittest.mock import Mock
from zipfile import ZipFile

import ftp_device
import pytest
import sequence_transfer as transfer
import switch_mcp
import tool_paths


class FakeFTP:
    def __init__(self):
        self.files = {}
        self.fail = None
        self.closed = False

    def connect(self, host, port, timeout):
        assert (host, port) == ('192.168.1.2', 5000)
        assert not self.trust_server_pasv_ipv4_address

    def login(self, user, password):
        if user != 'anonymous':
            raise ftplib.error_perm('530 ' + password)

    def voidcmd(self, cmd):
        assert cmd == 'TYPE I'

    def size(self, path):
        if path not in self.files or self.fail == 'unreadable':
            raise ftplib.error_perm('550 inaccessible')
        return len(self.files[path])

    def nlst(self, path):
        return [p for p in self.files if str(PurePosixPath(p).parent) == path]

    def retrbinary(self, command, receive):
        receive(self.files[command.removeprefix('RETR ')])

    def storbinary(self, command, stream):
        path = command.removeprefix('STOR ')
        assert path.endswith('.new')
        self.files[path] = b'corrupt' if self.fail == 'stage' else stream.read()

    def rename(self, source, target):
        assert target not in self.files
        self.files[target] = self.files.pop(source)
        if self.fail == target and source.endswith('.new'):
            raise EOFError('rename acknowledgement lost')

    def delete(self, path):
        assert path.endswith(('.new', '.old'))
        del self.files[path]

    def close(self):
        self.closed = True


@pytest.fixture
def settings(tmp_path, monkeypatch):
    monkeypatch.setenv('KIRBY_ASSIST_PROJECT_ROOT', str(tmp_path / 'checkout'))
    monkeypatch.setenv('KIRBY_SWITCH_MCP_CONFIG', str(tmp_path / 'missing.json'))
    config = tmp_path / 'ftp.json'
    monkeypatch.setenv('KIRBY_SWITCH_FTP_CONFIG', str(config))
    config.write_text(json.dumps({'ftp-home': {'host': '192.168.1.2'}}))
    factory = Mock(return_value=FakeFTP())
    monkeypatch.setattr(ftplib, 'FTP', factory)
    return config, factory


@pytest.mark.parametrize('host', ['localhost', '127.0.0.1', '169.254.1.1', '172.32.0.1', '8.8.8.8', '::1', 1])
def test_invalid_hosts_are_never_registered(settings, host):
    config, factory = settings
    config.write_text(json.dumps({'ftp-home': {'host': host}}))
    servers = switch_mcp.Servers()
    servers.start()
    assert not servers.status
    factory.assert_not_called()


def test_discovery_and_confirmation_are_passive_and_credentials_stay_private(settings, capsys):
    config, factory = settings
    config.write_text(json.dumps({'ftp-home': {'host': '192.168.1.2', 'user': 'demo', 'password': 'private'}}))
    servers = switch_mcp.Servers()
    servers.start()
    assert servers.status == {'ftp-home': 'Configured (FTP)'}
    device = servers.get('ftp-home')
    with switch_mcp.confirm_game_closed(True):
        device.require_closed()
    for ready in [False, 'true', 1]:
        with switch_mcp.confirm_game_closed(ready), pytest.raises(RuntimeError, match='Confirm'):
            device.publish({'/ultimate/kirby_assist/templates.toml': b'new'},
                           {'/ultimate/kirby_assist/templates.toml': None})
    factory.assert_not_called()
    with pytest.raises(RuntimeError) as error:
        device.names(transfer.ACTIVE)
    assert 'private' not in str(error.value) + capsys.readouterr().out
    assert factory.return_value.closed
    servers.close()


@pytest.mark.parametrize('failure', ['stage', 'rename', None])
def test_ftp_pair_and_selected_config_rollback_together(settings, failure, monkeypatch):
    config, factory = settings
    peer = factory.return_value
    device = ftp_device.configured_devices()['ftp-home']
    destination = transfer.Endpoint('ftp-home', transfer.ACTIVE, device)
    source = transfer.Endpoint('local', str(config.parent / 'release'))
    pair = [(tool_paths.PLUGIN_DIR / name, name.encode()) for name in tool_paths.PLUGIN_NAMES]
    template = transfer.ACTIVE + '/templates.toml'
    peer.files = {'/' + path.as_posix(): b'old' for path, _ in pair}
    peer.files[template] = b'old config'
    original = peer.files.copy()
    plan = transfer.FolderPlan(source, destination, None, {'templates.toml': b'new config'},
                               {'templates.toml': peer.files[template]}, 'selected', ('config',))
    monkeypatch.setattr(transfer, 'prepare', Mock(return_value=plan))
    peer.fail = template if failure == 'rename' else failure
    with switch_mcp.confirm_game_closed(True):
        if failure:
            with pytest.raises(RuntimeError, match='Stage verification|FTP operation failed'):
                device.deploy_with_config(pair, plan)
            assert peer.files == original
        else:
            assert device.deploy_with_config(pair, plan)['verified']
            assert peer.files == {**{'/' + path.as_posix(): data for path, data in pair}, template: b'new config'}
    archive, = config.parent.glob('*.zip')
    with ZipFile(archive) as backup:
        assert {path: backup.read(path[1:]) for path in original} == original
    device.close()
    assert peer.closed


def test_unreadable_file_is_not_missing(settings):
    _, factory = settings
    peer = factory.return_value
    path = transfer.ACTIVE + '/templates.toml'
    peer.files[path] = b'existing'
    peer.fail = 'unreadable'
    with pytest.raises(RuntimeError, match='FTP operation failed'):
        ftp_device.configured_devices()['ftp-home'].read(path)
