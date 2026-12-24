"""Opt-in, direct LAN FTP transport. Never probe a console during discovery."""
from __future__ import annotations

import ftplib
import hashlib
import io
import ipaddress
import json
import os
import re
import threading
from contextlib import contextmanager, suppress
from pathlib import Path

import switch_mcp
import tool_paths

LAN = tuple(map(ipaddress.IPv4Network, ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16')))
STATUS = 'Configured (FTP)'


def configured_devices():
    path = Path(os.environ.get('KIRBY_SWITCH_FTP_CONFIG', '~/.config/ultimatekirby/ftp.json')).expanduser()
    if not path.exists():
        return {}
    if path.resolve().is_relative_to(tool_paths.project_root()):
        raise ValueError('Keep FTP configuration outside this checkout')
    specs = json.loads(path.read_text(encoding='utf-8'))
    if not isinstance(specs, dict):
        raise TypeError('Invalid FTP configuration')
    return {name: FTPDevice(name, spec) for name, spec in specs.items()}


class FTPDevice(switch_mcp.Device):
    def __init__(self, name, spec):
        if not re.fullmatch(switch_mcp.FTP_NAME, name) or not isinstance(spec, dict):
            raise ValueError('Invalid FTP entry')
        host = spec.get('host')
        port = spec.get('port', 5000)
        user, password = spec.get('user', 'anonymous'), spec.get('password', '')
        if (set(spec) - {'host', 'port', 'user', 'password'} or not isinstance(host, str)
                or type(port) is not int or not 1 <= port <= 65535 or not user
                or not all(isinstance(s, str) and not re.search(r'[\r\n\x00]', s) for s in (user, password))):
            raise ValueError('Invalid FTP configuration')
        address = ipaddress.IPv4Address(host)
        if str(address) != host or not any(address in network for network in LAN):
            raise ValueError('FTP requires a private LAN IPv4 address')
        self.name = name
        self._host, self._port = host, port
        self._user, self._password = user, password
        self._lock = threading.RLock()
        self._ftp = None

    def require_closed(self):
        if not switch_mcp.game_closed.get():
            raise RuntimeError('FTP cannot check game status. Confirm Smash is closed before writing.')

    def close(self):
        with self._lock:
            if self._ftp is not None:
                with suppress(OSError):
                    self._ftp.close()
                self._ftp = None

    @contextmanager
    def connection(self):
        with self._lock:
            try:
                if self._ftp is None:
                    self._ftp = ftplib.FTP()
                    self._ftp.trust_server_pasv_ipv4_address = False
                    self._ftp.connect(self._host, self._port, timeout=30)
                    self._ftp.login(self._user, self._password)
                yield self._ftp
            except ftplib.all_errors + (ValueError,):
                self.close()
                raise RuntimeError(f'{self.name}: FTP operation failed; check configuration and connection') from None

    def names(self, path):
        with self.connection() as ftp:
            entries = ftp.nlst(path)
        names = []
        for entry in entries:
            name = entry.removeprefix(path.rstrip('/') + '/')
            if not name or '/' in name or name in ('.', '..'):
                raise RuntimeError('Invalid FTP directory listing')
            names.append(name)
        return names

    def ensure_directory(self, path):
        self.require_closed()
        with self.connection() as ftp:
            try:
                ftp.cwd(str(path))
            except ftplib.error_perm as error:
                if not str(error).startswith('550') or path == path.parent or not self.missing(path):
                    raise
                self.ensure_directory(path.parent)
                with self.connection() as active:
                    active.mkd(str(path))

    def read(self, path, limit=64 * 1024**2):
        with self.connection() as ftp:
            ftp.voidcmd('TYPE I')
            try:
                size = ftp.size(path)
            except ftplib.error_perm as error:
                if str(error).startswith('550') and self.missing(path):
                    return None
                raise
            if type(size) is not int or not 0 <= size <= limit:
                raise RuntimeError('Invalid or oversized FTP file')
            data = bytearray()

            def receive(chunk):
                if len(data) + len(chunk) > size:
                    raise ValueError('FTP file grew during transfer')
                data.extend(chunk)

            ftp.retrbinary('RETR ' + path, receive)
            if len(data) != size:
                raise RuntimeError('FTP file changed during download')
            return bytes(data)

    def publish(self, changes, originals, *, backup=True):
        plugins = {'/' + (tool_paths.PLUGIN_DIR / name).as_posix() for name in tool_paths.PLUGIN_NAMES}
        if plugins.intersection(changes) and not plugins.issubset(changes):
            raise ValueError('Deploy both Standard plugins together')
        with self._lock:
            return super().publish(changes, originals, backup=backup)

    def upload(self, path, data):
        self.require_closed()
        with self.connection() as ftp:
            ftp.storbinary('STOR ' + path, io.BytesIO(data))

    def rename(self, source, target):
        self.require_closed()
        with self.connection() as ftp:
            ftp.rename(source, target)

    def delete(self, path):
        self.require_closed()
        with self.connection() as ftp:
            ftp.delete(path)

    def deploy_with_config(self, payloads, plan, *, backup=True):
        """Publish the frozen Standard pair and selected TOMLs under one rollback boundary."""
        import sequence_transfer as transfer

        self.require_closed()
        if plan.destination.device is not self or plan.source.kind != 'local':
            raise ValueError('Expected a local release and the selected FTP destination')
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
        print(f'FTP update complete: all {len(files)} files verified by read-back SHA-256.')
        return {'verified': True, 'backup': str(snapshot) if snapshot else None,
                'configuration': {'verified': True, **plan.details()}}
