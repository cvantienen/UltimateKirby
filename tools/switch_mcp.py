"""Workbench-owned Switch MCP stdio sessions. No arbitrary browser tool calls."""
from __future__ import annotations

import hashlib
import json
import os
import re
import secrets
import select
import subprocess
import tempfile
import threading
import time
import zipfile
from contextlib import contextmanager
from contextvars import ContextVar
from pathlib import Path, PurePosixPath

import tool_paths

FTP_NAME = r'ftp-[A-Za-z0-9][A-Za-z0-9_-]{0,62}'
game_closed = ContextVar('game_closed', default=False)


@contextmanager
def confirm_game_closed(ready):
    token = game_closed.set(ready is True)
    try:
        yield
    finally:
        game_closed.reset(token)


def configured_servers():
    path = Path(os.environ.get('KIRBY_SWITCH_MCP_CONFIG', '~/.copilot/mcp-config.json')).expanduser()
    if not path.exists():
        return {}
    if path.resolve().is_relative_to(tool_paths.project_root()):
        raise ValueError('Use a trusted MCP config outside this checkout')
    config = json.loads(path.read_text(encoding='utf-8'))
    servers = config.get('mcpServers', config.get('servers', {}))
    return {name: spec for name, spec in servers.items()
            if re.fullmatch(r'switch(?:[0-9]+|[-_][a-zA-Z0-9_-]+)?', name)
            and isinstance(spec, dict) and spec.get('type', 'stdio') == 'stdio' and not spec.get('disabled')}


class Session:
    def __init__(self, spec):
        self.lock = threading.Lock()
        self.sequence = 0
        self.buffer = bytearray()
        self.process = subprocess.Popen([spec['command'], *spec.get('args', [])],
            cwd=spec.get('cwd') or Path.home(), env={**os.environ, **spec.get('env', {})},
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, bufsize=0)
        try:
            self.request('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {},
                'clientInfo': {'name': 'UltimateKirby Workbench', 'version': '1'}})
            self.send({'method': 'notifications/initialized'})
            self.tools = set()
            params = {}
            while True:
                result = self.request('tools/list', params)
                self.tools.update(t['name'] for t in result['tools'])
                if not result.get('nextCursor'):
                    break
                params = {'cursor': result['nextCursor']}
        except BaseException:
            self.close()
            raise

    def send(self, message):
        data = memoryview(json.dumps({'jsonrpc': '2.0', **message}).encode() + b'\n')
        while data:
            count = self.process.stdin.write(data)
            if not count:
                raise RuntimeError('Switch MCP input closed')
            data = data[count:]

    def request(self, method, params):
        with self.lock:
            self.sequence += 1
            self.send({'id': self.sequence, 'method': method, 'params': params})
            deadline = time.monotonic() + (90 if params.get('name') in ('fs_download', 'fs_upload') else 35)
            while True:
                while b'\n' not in self.buffer:
                    left = deadline - time.monotonic()
                    if left <= 0 or not select.select([self.process.stdout], [], [], left)[0]:
                        raise TimeoutError('Switch MCP response timed out')
                    chunk = os.read(self.process.stdout.fileno(), 65536)
                    if not chunk or len(self.buffer) > 8 * 1024**2:
                        raise RuntimeError('Switch MCP closed or sent an oversized reply')
                    self.buffer.extend(chunk)
                line, _, self.buffer = self.buffer.partition(b'\n')
                reply = json.loads(line)
                if reply.get('method') == 'ping' and 'id' in reply:
                    self.send({'id': reply['id'], 'result': {}})
                    continue
                if 'method' in reply or reply.get('id') != self.sequence:
                    continue
                if 'error' in reply:
                    raise RuntimeError(f'MCP request failed: {method}')
                return reply['result']

    def call(self, name, **args):
        if name not in self.tools:
            raise RuntimeError(f'Switch MCP does not expose {name}')
        result = self.request('tools/call', {'name': name, 'arguments': args})
        if result.get('isError'):
            if name == 'fs_delete' and 'confirm' not in args:
                prompt = result.get('content', [{}])[0].get('text', '')
                token = re.search(r'confirm="([a-zA-Z0-9_-]+)"', prompt)
                if token and args['path'] in prompt and re.search(r'\.wb-[0-9a-f]{24}\.(old|new)$', args['path']):
                    return self.call(name, **args, confirm=token[1])
            raise RuntimeError(f'Switch MCP failed: {name}')
        value = result.get('structuredContent')
        if isinstance(value, dict) and set(value) == {'result'}:
            value = value['result']
        if value is None:
            texts = [item['text'] for item in result.get('content', []) if item['type'] == 'text']
            value = texts[0] if len(texts) == 1 else texts
        if isinstance(value, str):
            try:
                return json.loads(value)
            except ValueError:
                pass
        return value

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            try:
                self.process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        finally:
            self.process.stdout.close()


def backup_files(label, originals):
    files = {name.lstrip('/'): raw for name, raw in originals.items() if raw is not None}
    if not files:
        return None
    root = tool_paths.backup_root()
    root.mkdir(parents=True, exist_ok=True)
    path = root / f'kirby-{label}-{secrets.token_hex(10)}.zip'
    with path.open('xb') as output:
        os.chmod(path, 0o600)
        with zipfile.ZipFile(output, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
            for name, raw in files.items():
                archive.writestr(name, raw)
        output.flush()
        os.fsync(output.fileno())
    with zipfile.ZipFile(path) as archive:
        if any(archive.read(name) != raw for name, raw in files.items()):
            raise RuntimeError('Backup verification failed')
    return path


class Device:
    def __init__(self, name, session):
        self.name = name
        self.session = session

    def require_closed(self):
        app = self.session.call('running_app')
        if not isinstance(app, dict) or app.get('running') is not False:
            raise RuntimeError(f'{self.name}: close the foreground game before writing')

    def names(self, path):
        entries = self.session.call('fs_list', path=path)
        if not isinstance(entries, list) or any(not isinstance(row, dict) or not isinstance(row.get('name'), str)
                                                or '/' in row['name'] for row in entries):
            raise RuntimeError('Invalid Switch directory listing')
        return [row['name'] for row in entries]

    def missing(self, path):
        # A failed stat alone is never permission to replace an unreadable file.
        item = PurePosixPath(path)
        while item != item.parent:
            try:
                names = self.names(str(item.parent))
            except RuntimeError:
                item = item.parent
                continue
            return item.name.casefold() not in {name.casefold() for name in names}
        return False

    def ensure_directory(self, path):
        try:
            info = self.session.call('fs_stat', path=str(path))
        except RuntimeError:
            if path == path.parent or not self.missing(path):
                raise
            self.ensure_directory(path.parent)
            self.session.call('fs_mkdir', path=str(path))
            return
        if not isinstance(info, dict) or info.get('type') not in ('dir', 'directory'):
            raise RuntimeError(f'Expected a Switch directory: {path}')

    def read(self, path, limit=64 * 1024**2):
        try:
            stat = self.session.call('fs_stat', path=path)
        except RuntimeError:
            if self.missing(path):
                return None
            raise
        if not isinstance(stat, dict) or stat.get('type') != 'file' or type(stat.get('size')) is not int or not 0 <= stat['size'] <= limit:
            raise RuntimeError(f'Invalid or oversized Switch file: {path}')
        with tempfile.TemporaryDirectory() as folder:
            local = Path(folder) / 'payload'
            self.session.call('fs_download', remote_path=path, local_path=str(local))
            if local.stat().st_size != stat['size']:
                raise RuntimeError(f'Switch file changed during download: {path}')
            return local.read_bytes()

    def upload(self, path, data):
        with tempfile.TemporaryDirectory() as folder:
            local = Path(folder) / 'payload'
            local.write_bytes(data)
            self.session.call('fs_upload', local_path=str(local), remote_path=path)

    def delete(self, path):
        self.session.call('fs_delete', path=path)

    def rename(self, source, target):
        self.session.call('fs_rename', from_path=source, to_path=target)

    def deploy_with_config(self, payloads, plan, *, backup=True):
        """Publish the frozen Standard pair and selected TOMLs under one rollback boundary."""
        import sequence_transfer as transfer

        self.require_closed()
        if plan.destination.device is not self or plan.source.kind != 'local':
            raise ValueError('Expected a local release and the selected destination')
        current = transfer.prepare(plan.source, plan.destination, parts=plan.parts)
        if current.source_files != plan.source_files or current.originals != plan.originals:
            raise RuntimeError('Configuration changed after preview')
        files = {'/' + path.as_posix(): data for path, data in payloads}
        originals = {path: self.read(path) for path in files}
        for name, data in plan.changes().items():
            path = transfer.path_for(plan.destination, name)
            files[path] = data
            originals[path] = plan.originals[name]
        for path, data in files.items():
            print(f'  {path} ({len(data):,} bytes; SHA-256 {hashlib.sha256(data).hexdigest()})')
        snapshot = self.publish(files, originals, backup=backup) if originals != files else None
        for path in files:
            print('Uploaded and verified ' + path)
        print(f'{self.name} update complete: all {len(files)} files verified by read-back SHA-256.')
        return {'verified': True, 'backup': str(snapshot) if snapshot else None,
                'configuration': {'verified': True, **plan.details()}}

    def publish(self, changes, originals, *, backup=True):
        if not changes or changes.keys() != originals.keys():
            raise ValueError('A matching original is required for every file')
        plugins = {'/' + (tool_paths.PLUGIN_DIR / name).as_posix() for name in tool_paths.PLUGIN_NAMES}
        for path in changes:
            if path not in plugins and not re.fullmatch(r'/ultimate/kirby_assist/(templates|fighters/[a-z][a-z0-9_]*)\.toml', path):
                raise ValueError('Not a deployable Switch path')
        self.require_closed()
        snapshot = backup_files(self.name, originals) if backup else None
        for directory in {PurePosixPath(path).parent for path, raw in originals.items() if raw is None}:
            self.ensure_directory(directory)
        suffix = '.wb-' + secrets.token_hex(12)
        staged = {path: path + suffix + '.new' for path in changes}
        moved, installed = {}, []
        uncertain = None
        pending = set()
        try:
            for path, data in changes.items():
                pending.add(staged[path])
                self.upload(staged[path], data)
                if self.read(staged[path]) != data:
                    raise RuntimeError(f'Stage verification failed: {path}')
            self.require_closed()
            for path, original in originals.items():
                if self.read(path) != original:
                    raise RuntimeError(f'Destination changed before deployment: {path}')
            for path, original in originals.items():
                if original is not None:
                    old = path + suffix + '.old'
                    uncertain = (path, old)
                    self.rename(path, old)
                    moved[path] = old
                    uncertain = None
                    if self.read(old) != original:
                        raise RuntimeError(f'Destination changed during deployment: {path}')
                uncertain = (path, None)
                self.rename(staged[path], path)
                uncertain = None
                pending.remove(staged[path])
                installed.append(path)
            for path, data in changes.items():
                if self.read(path) != data:
                    raise RuntimeError(f'Final verification failed: {path}')
        except Exception as cause:
            failed = []
            # The console may have completed a rename before losing its reply.
            if uncertain:
                path, old = uncertain
                try:
                    if old and self.read(old) == originals[path]:
                        moved[path] = old
                    elif not old and self.read(path) == changes[path] and self.read(staged[path]) is None:
                        installed.append(path)
                        pending.discard(staged[path])
                except (OSError, RuntimeError, ValueError):
                    failed.append(path)
            for path in reversed(changes):
                try:
                    if path in installed:
                        if self.read(path) != changes[path]:
                            raise RuntimeError('Unexpected external change')
                        self.rename(path, staged[path])
                        pending.add(staged[path])
                    if path in moved:
                        self.rename(moved[path], path)
                    if (path in moved or path in installed) and self.read(path) != originals[path]:
                        failed.append(path)
                except Exception:
                    failed.append(path)
            if failed:
                raise RuntimeError(f'Rollback incomplete: {failed}; recovery suffix {suffix}, backup {snapshot}') from cause
            raise
        else:
            pending.update(moved.values())
        finally:
            for temporary in sorted(pending):
                try:
                    self.delete(temporary)
                except (OSError, RuntimeError, ValueError):
                    print(f'Warning: remove retained transaction file {temporary}')
        return snapshot


class Servers:
    """One private stdio child per configured console, owned by this GUI."""
    def __init__(self):
        self.devices = {}
        self.ftp = {}
        self.status = {}
        self.threads = []
        self.stopping = threading.Event()

    def start(self):
        try:
            specs = configured_servers()
        except (OSError, ValueError, TypeError, AttributeError):
            print('Cannot load Switch MCP configuration. Check the trusted JSON file.')
            specs = {}
        seen = set()
        for name, spec in specs.items():
            env = spec.get('env', {})
            if not isinstance(env, dict) or not all(isinstance(v, str) for v in env.values()) or not isinstance(spec.get('args', []), list):
                self.status[name] = 'Invalid MCP configuration'
                continue
            host = env.get('SWITCH_HOST')
            if host and host in seen:
                self.status[name] = 'Duplicate Switch host'
                continue
            seen.add(host)
            self.status[name] = 'Connecting'
            thread = threading.Thread(target=self._connect, args=(name, spec), daemon=True)
            self.threads.append(thread)
            thread.start()

        import ftp_device
        try:
            self.ftp = ftp_device.configured_devices()
            self.status.update(dict.fromkeys(self.ftp, ftp_device.STATUS))
        except (OSError, ValueError, TypeError, RuntimeError):
            print('Cannot load FTP configuration. Check the external JSON file.')

    def _connect(self, name, spec):
        session = None
        try:
            session = Session(spec)
            needed = {'running_app', 'fs_list', 'fs_stat', 'fs_upload', 'fs_download', 'fs_rename', 'fs_delete', 'fs_mkdir'}
            if not needed <= session.tools:
                self.status[name] = 'Missing tools: ' + ', '.join(sorted(needed - session.tools))
                return
            device = Device(name, session)
            self.devices[name] = device
            while not self.stopping.is_set():
                try:
                    result = session.call('running_app')
                    if isinstance(result, dict) and type(result.get('running')) is bool:
                        self.status[name] = 'Ready'
                        return
                except (RuntimeError, TimeoutError):
                    if session.process.poll() is not None:
                        raise
                self.status[name] = 'Console unavailable; retrying'
                if self.stopping.wait(10):
                    return
        except (OSError, RuntimeError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
            self.status[name] = 'MCP unavailable; check configuration and restart'
        finally:
            if session and name not in self.devices:
                session.close()

    def get(self, name):
        if name in self.ftp:
            return self.ftp[name]
        if name not in self.status:
            raise ValueError('Choose a configured Switch MCP server or named FTP device')
        if self.status[name] == 'Ready' and isinstance(self.devices.get(name), Device) and self.devices[name].session.process.poll() is not None:
            self.status[name] = 'MCP exited; restart Workbench'
        if self.status[name] != 'Ready':
            raise RuntimeError(f'{name}: {self.status[name]}')
        return self.devices[name]

    def close(self):
        self.stopping.set()
        for device in self.ftp.values():
            device.close()
        self.ftp.clear()
        for device in list(self.devices.values()):
            device.session.close()
        for thread in self.threads:
            thread.join()
        for device in self.devices.values():
            if device.session.process.poll() is None:
                device.session.close()
        self.devices.clear()
