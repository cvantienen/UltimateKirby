"""Reuse the dashboard's sole UDP socket through its protected loopback API."""

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths

import base64
import http.client
import json
import os
import re
import time
from urllib.parse import urlsplit


class BrokerClient:
    """A direct loopback connection never uses proxy settings or resolves hostnames."""
    def __init__(self):
        parsed = urlsplit(os.environ.get('KIRBY_BROKER_URL', 'http://127.0.0.1:8080'))
        if (parsed.scheme != 'http' or parsed.hostname != '127.0.0.1' or parsed.username
                or parsed.password or parsed.path not in {'', '/'} or parsed.query or parsed.fragment):
            raise ValueError('KIRBY_BROKER_URL must be http://127.0.0.1:PORT')
        self.port = parsed.port or 80
        self.origin = f'http://127.0.0.1:{self.port}'
        self.capability = None

    def _http(self, method, route, body=None, timeout=12):
        """Bound response sizes and send the exact local origin for every protected request."""
        connection = http.client.HTTPConnection('127.0.0.1', self.port, timeout=timeout)
        headers = {'Origin': self.origin}
        if self.capability:
            headers['X-Autosmash-Capability'] = self.capability
        if body is not None:
            body = json.dumps(body).encode()
            headers['Content-Type'] = 'application/json'
        try:
            connection.request(method, route, body=body, headers=headers)
            response = connection.getresponse()
            data = response.read(2 * 1024 * 1024 + 1)
            if len(data) > 2 * 1024 * 1024:
                raise ValueError('Oversized broker response')
            if response.status != 200:
                raise RuntimeError('Broker rejected operation: ' + str(json.loads(data).get('error', response.status))[:300])
            return data
        except (OSError, http.client.HTTPException) as error:
            raise RuntimeError('Start autosmash/dashboard/server.mjs once; set KIRBY_BROKER_URL for a nondefault local port') from error
        finally:
            connection.close()

    def request(self, route, method='GET', body=None, timeout=12):
        """Read the same launch capability delivered to the local dashboard homepage."""
        if not self.capability:
            homepage = self._http('GET', '/', timeout=timeout).decode('utf-8')
            match = re.search(r'<meta name="autosmash-capability" content="([a-f0-9]{64})">', homepage)
            if not match:
                raise RuntimeError('Local dashboard launch capability unavailable')
            self.capability = match[1]
        return json.loads(self._http(method, route, body, timeout))

    def connect(self, host, rate=None):
        """Select one Switch shared by all desktop views; another active target is rejected."""
        body = {'target': host}
        if rate is not None:
            body['rate'] = rate
        return self.request('/api/workbench/connect', 'POST', body)


class BrokerEditorPeer:
    """Keep the editor's existing bounded HTTP parser, with no independent UDP socket."""
    def __init__(self, remaining, response_limit):
        self.remaining = remaining
        self.response_limit = response_limit
        self.broker = BrokerClient()
        self.buffer = b''

    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass

    def settimeout(self, value):
        self.remaining()

    def connect(self, address):
        self.host, port = address
        if port != 4244:
            raise ValueError('Unified Switch UDP endpoint is 4244; desktop broker receives 4245')
        self.broker.connect(self.host)
        while True:
            state = self.broker.request("/api/workbench/state", timeout=self.remaining())
            if state.get("session") and not state["timing"]["stale"]:
                break
            self.remaining()
            time.sleep(.05)

    def sendall(self, body):
        result = self.broker.request('/api/workbench/editor', 'POST',
                                     {'target': self.host, 'request': base64.b64encode(body).decode('ascii')},
                                     timeout=self.remaining())
        self.buffer = base64.b64decode(result['response'], validate=True)
        if len(self.buffer) > self.response_limit:
            raise ValueError('Oversized editor response')

    def recv(self, size):
        result, self.buffer = self.buffer[:size], self.buffer[size:]
        return result
