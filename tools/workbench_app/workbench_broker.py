"""In-process access to Workbench's single explicitly connected UDP broker."""

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths

import base64
import time

from workbench_local_broker import shared_broker


class BrokerClient:
    """Every local consumer shares one socket; construction never connects."""
    def request(self, route, method='GET', body=None, timeout=12):
        return shared_broker().request(route, method, body, timeout)

    def connect(self, host, rate=None):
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
        self.allow_connect = False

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
        if self.allow_connect:
            self.broker.connect(self.host)
        while True:
            state = self.broker.request("/api/workbench/state", timeout=self.remaining())
            if not state.get('connected') or state.get('target') != self.host:
                raise RuntimeError('Shared broker disconnected; reconnect explicitly')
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
