"""Real stdio round trips with isolated Switch filesystem fixtures."""
import json
from pathlib import Path
import sys
import time

import pytest
import switch_mcp


SERVER = '''
import json, os, sys
from pathlib import Path
root = Path(os.environ['DEVICE'])
for line in sys.stdin:
    req = json.loads(line)
    if 'id' not in req:
        continue
    method, p = req['method'], req['params']
    if method == 'initialize':
        result = {'protocolVersion': p['protocolVersion'], 'capabilities': {'tools': {}}}
    elif method == 'tools/list':
        result = {'tools': [{'name': n} for n in 'running_app fs_list fs_upload fs_stat fs_mkdir fs_download fs_rename fs_delete'.split()]}
    else:
        name, args = p['name'], p['arguments']
        target = root / args.get('path', args.get('remote_path', '')).lstrip('/')
        answer, error = 'ok', False
        try:
            if name == 'running_app': answer = json.dumps({'running': False})
            if name == 'fs_stat': answer = json.dumps({'size': target.stat().st_size, 'type': 'dir' if target.is_dir() else 'file'})
            if name == 'fs_list': answer = json.dumps([{'name': f.name} for f in target.iterdir()])
            if name == 'fs_mkdir': target.mkdir()
            if name == 'fs_download': Path(args['local_path']).write_bytes(target.read_bytes())
            if name == 'fs_upload': target.write_bytes(Path(args['local_path']).read_bytes())
            if name == 'fs_rename': (root / args['from_path'][1:]).rename(root / args['to_path'][1:])
            if name == 'fs_delete':
                if args.get('confirm') == 'fixture': target.unlink()
                else: error, answer = True, args['path'] + ' confirm="fixture"'
        except OSError:
            error = True
        result = {'content': [{'type': 'text', 'text': answer}], 'isError': error}
    print(json.dumps({'jsonrpc': '2.0', 'id': req['id'], 'result': result}), flush=True)
'''


def test_named_servers_isolate_transfers_and_stop_owned_children(tmp_path, monkeypatch):
    monkeypatch.setenv('KIRBY_ASSIST_PROJECT_ROOT', str(tmp_path / 'checkout'))
    config = tmp_path / 'servers.json'
    monkeypatch.setenv('KIRBY_SWITCH_MCP_CONFIG', str(config))
    monkeypatch.setenv('KIRBY_SWITCH_FTP_CONFIG', str(tmp_path / 'no-ftp.json'))
    specs = {}
    for name in ['switch-home', 'switch2']:
        (tmp_path / name).mkdir()
        specs[name] = {'command': sys.executable, 'args': ['-u', '-c', SERVER], 'env': {'DEVICE': str(tmp_path / name)}}
    config.write_text(json.dumps({'mcpServers': {**specs, 'unrelated': {'command': 'never-run'}}}))
    servers = switch_mcp.Servers()
    try:
        servers.start()
        deadline = time.monotonic() + 5
        while 'Connecting' in servers.status.values() and time.monotonic() < deadline:
            time.sleep(.01)
        assert servers.status == {key: 'Ready' for key in specs}
        devices = list(servers.devices.values())
        device = servers.get('switch-home')
        file = '/ultimate/kirby_assist/fighters/kirby.toml'
        assert device.read(file) is None
        device.publish({file: b'first'}, {file: None})
        snapshot = device.publish({file: b'second'}, {file: b'first'})
        assert snapshot.parent == tmp_path
        assert device.read(file) == b'second'
        assert device.names(str(Path(file).parent)) == ['kirby.toml']
        assert servers.get('switch2').read(file) is None
        with pytest.raises(RuntimeError, match='changed'):
            device.publish({file: b'third'}, {file: b'first'}, backup=False)
        assert device.read(file) == b'second'
    finally:
        servers.close()
    assert all(d.session.process.poll() is not None for d in devices)
