"""Attach read-only telemetry views and durable capture to the single desktop broker."""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths


from pathlib import Path
from urllib.parse import parse_qs, urlsplit


def telemetry_connect_route(route):
    """Validate before forwarding a subscription to the owned receiver."""
    from workbench import lan_endpoint
    parsed = urlsplit(route)
    if parsed.path != '/connect' or parsed.fragment or parsed.scheme or parsed.netloc:
        raise ValueError('Unknown telemetry route')
    query = parse_qs(parsed.query, keep_blank_values=True)
    if set(query) != {'endpoint'} or len(query['endpoint']) != 1:
        raise ValueError('Use exactly one telemetry endpoint')
    host, separator, port = query['endpoint'][0].rpartition(':')
    if not separator:
        raise ValueError('Use the Switch private IPv4:port')
    host, port = lan_endpoint(host, port)
    if port != 4244:
        raise ValueError("Unified Switch UDP endpoint is 4244")
    return f'/connect?endpoint={host}:{port}'


class TelemetryViewer:
    """Attach a view to Workbench's shared in-process receiver."""
    def __init__(self, root: Path):
        from workbench_broker import BrokerClient
        self.root = root
        self.broker = BrokerClient()
        self.ready = False
        self.status = 'Not attached to shared broker'

    def start(self):
        self.broker.request('/api/workbench/state')
        self.broker.request('/api/workbench/capture', 'POST', {'enabled': True})
        self.ready = True
        self.status = 'Shared broker ready · desktop 4245 → Switch 4244'
        return self.snapshot()

    def request(self, route, method='GET'):
        import json
        if not self.ready:
            raise RuntimeError('Attach to the shared broker first')
        if method == 'POST':
            route = telemetry_connect_route(route)
            host = route.split('endpoint=', 1)[1].rpartition(':')[0]
            self.broker.connect(host)
            self.status = 'Shared broker follows ' + host + ':4244'
            return 200, 'application/json', b'{"ok":true}'
        if method != 'GET' or route not in {'/', '/schema', '/state'}:
            raise ValueError('Unknown telemetry route')
        if route == '/':
            bundled = tool_paths.resource_root() / 'workbench_ui' / 'telemetry_viewer.html'
            source = self.root / 'crates/kirby_assist_core/examples/telemetry_viewer.html'
            return 200, 'text/html', (bundled if bundled.is_file() else source).read_bytes()
        state = self.broker.request('/api/workbench/state')
        if state.get('capture', {}).get('error'):
            self.status = state['capture']['error']
            raise RuntimeError(self.status)
        return 200, 'application/json', json.dumps(state['schema'] if route == '/schema' else state).encode()

    def snapshot(self):
        return {'running': self.ready, 'ready': self.ready, 'status': self.status,
                'url': '/telemetry/' if self.ready else None}

    def stop(self):
        self.ready = False
        self.status = 'View detached · shared broker and other clients remain running'
        return self.snapshot()
