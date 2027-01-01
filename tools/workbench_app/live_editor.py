"""Single authenticated fighter document per live TCP session."""
from __future__ import annotations

from dataclasses import dataclass
import hmac
import os
from pathlib import Path
import re
import secrets
import select
import socket
import struct
import threading

from lan_network import private_ipv4, require_direct_lan_route
from sequence_sources import MAX_BYTES, fighter_id, read_config
from sequence_validation import validate_document

PORT = 42421


def receive(peer, count):
    data = bytearray()
    while len(data) < count:
        block = peer.recv(count - len(data))
        if not block:
            raise ConnectionError('Live Editor disconnected')
        data.extend(block)
    return bytes(data)


@dataclass(frozen=True)
class LiveFile:
    path: str
    client: LiveEditor
    session: str
    kind = 'live'

    def label(self):
        return 'Live Editor ' + self.path

    def read(self):
        return self.client.request(self.session, 1, Path(self.path).stem.encode(), self)

    def save(self, text):
        self.client.request(self.session, 2, text, self)


class LiveEditor:
    def __init__(self, directory, offline_smoke=False):
        self.directory = directory / 'presets'
        self.offline = offline_smoke
        self.lock = threading.Lock()
        self.peer = self.session = self.loaded = None
        self.host = ''

    def state(self):
        if self.lock.acquire(blocking=False):
            try:
                if self.peer and select.select([self.peer], [], [], 0)[0]:
                    self._close()
            finally:
                self.lock.release()
        connected = self.session is not None
        return dict(host=self.host, port=PORT, connected=connected, editing=connected,
                    available=not self.offline, status='Paired' if connected else 'Disconnected')

    def _close(self):
        self.session = self.loaded = self.key = self.nonce = None
        if self.peer:
            self.peer.close()
            self.peer = None

    def disconnect(self):
        with self.lock:
            self._close()
        return self.state()

    def perform(self, operation, **data):
        if operation == 'disconnect':
            return self.disconnect()
        if self.offline:
            raise RuntimeError('Offline smoke mode blocks live editing')
        with self.lock:
            if operation in ('preset-list', 'preset-save', 'preset-load', 'preset-rename'):
                return self.preset(operation, data)
            if operation != 'connect':
                raise ValueError('Unknown Live Editor operation')
            host = private_ipv4(data.get('host'))
            token = data.get('token')
            if not isinstance(token, str) or not re.fullmatch('[0-9a-fA-F]{12}', token):
                raise ValueError('Enter the 12-character pairing code shown on the Connections page')
            require_direct_lan_route(host)
            self._close()
            try:
                self.peer = socket.create_connection((host, PORT), timeout=5)
                self.key = bytes.fromhex(token)[::-1]
                self.nonce = receive(self.peer, 16) + secrets.token_bytes(16)
                self.peer.sendall(self.nonce[16:])
                self.sequence = 0
                self._exchange(0, b'')
                self.peer.settimeout(20)
            except (OSError, ValueError, RuntimeError):
                self._close()
                raise RuntimeError('Pairing failed. Check the current code and enable Live Editor on the Connections page.') from None
            self.host = host
            self.session = secrets.token_hex(16)
            return dict(self.state(), session=self.session)

    def endpoint(self, path, session):
        if not self.session or self.session != session:
            raise ValueError('Pair and reload the fighter first')
        if not isinstance(path, str) or not re.fullmatch(r'/ultimate/kirby_assist/fighters/[a-z][a-z0-9_]{0,63}\.toml', path):
            raise ValueError('Choose one canonical fighter file')
        return LiveFile(path, self, session)

    def _exchange(self, op, payload):
        def tag(side, body):
            return hmac.digest(self.key, b'KLE1' + self.nonce + side + struct.pack('<Q', self.sequence) + body, 'sha256')
        body = bytes([op]) + payload
        self.peer.sendall(struct.pack('<I', len(body)) + body + tag(b'C', body))
        size, = struct.unpack('<I', receive(self.peer, 4))
        if not 1 <= size <= MAX_BYTES + 1:
            raise ConnectionError('Invalid Live Editor response size')
        reply = receive(self.peer, size)
        if not hmac.compare_digest(receive(self.peer, 32), tag(b'S', reply)):
            raise ConnectionError('Invalid Live Editor authentication')
        self.sequence += 1
        if reply[0]:
            raise ValueError(reply[1:513].decode(errors='replace'))
        return reply[1:]

    def request(self, session, op, payload, document):
        with self.lock:
            if not self.session or session != self.session or (op == 2 and document is not self.loaded):
                raise RuntimeError('Live session changed; reload the fighter')
            if not payload or len(payload) > MAX_BYTES:
                raise ValueError('Invalid fighter data size')
            if op == 1:
                self.loaded = None
            try:
                reply = self._exchange(op, payload)
            except OSError:
                self._close()
                raise RuntimeError('Connection lost. A save may have completed; reconnect and reload before retrying.') from None
            if op == 1:
                self.loaded = document
            return reply

    def preset(self, operation, data):
        fighter = fighter_id(str(data.get('fighter', '')))
        folder = self.directory / fighter
        if self.directory.is_symlink() or folder.is_symlink():
            raise ValueError('Unsafe preset directory')
        folder.mkdir(parents=True, exist_ok=True)
        def location(name):
            if not isinstance(name, str) or not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9 _-]{0,63}', name):
                raise ValueError('Use 1–64 letters, digits, spaces, underscores or hyphens')
            path = folder / (name + '.toml')
            if path.is_symlink():
                raise ValueError('Unsupported preset link')
            return path
        result = {}
        if operation != 'preset-list':
            path = location(data.get('name'))
            if operation == 'preset-save':
                if not isinstance(data.get('text'), str):
                    raise ValueError('Missing draft')
                raw = data['text'].encode()
                validate_document(raw, fighter)
                with path.open('xb') as out:
                    out.write(raw)
            elif operation == 'preset-rename':
                target = location(data.get('new_name'))
                os.link(path, target)
                path.unlink()
            else:
                raw = read_config(path)
                validate_document(raw, fighter)
                result['text'] = raw.decode()
        result['presets'] = sorted(p.stem for p in folder.glob('*.toml') if p.is_file() and not p.is_symlink())
        return result
