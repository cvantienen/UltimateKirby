"""Loopback-only browser UI for workbench.py; standard-library host tooling.

No build/FTP on startup. One background operation at a time; original helpers
supply build validation, safe routing, backups, verification and journal logs.
Active sequence replacement requires a prepared plan and explicit confirmation.
"""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths

import json
import re
from pathlib import Path
import secrets
import shutil
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit, parse_qs

import sequence_sources as sources
from workbench import DEFAULT_FILE, HELPERS, version
import workbench
from workbench_controller import Controller

GUI_IDLE_TIMEOUT_SECONDS = 90
GUI_IDLE_CHECK_SECONDS = 5


def stop_when_ui_disconnected(server, controller, app, last_activity):
    while server.fileno() != -1:
        time.sleep(GUI_IDLE_CHECK_SECONDS)
        if controller.snapshot()['busy']:
            continue
        if time.monotonic() - last_activity[0] > GUI_IDLE_TIMEOUT_SECONDS:
            app.lan.disconnect()
            server.shutdown()
            return


def track_gui_activity(last_activity):
    last_activity[0] = time.monotonic()


def battle_asset_catalog(ui_root, project_root):
    assets = ui_root / 'workbench_ui' / 'smash-ultimate-assets'
    from workbench_battle import vocabulary
    fighters = []
    for kind, name in vocabulary(project_root)['fighters'].items():
        stem = name.lower().replace(' ', '_')
        if stem in ('ice_climbers_popo', 'ice_climbers_nana'):
            stem = 'ice_climbers'
        path = assets / 'portraits' / 'full' / (stem + '.png')
        if path.is_file() and path.resolve().is_relative_to(assets.resolve()):
            fighters.append({'kind': kind, 'name': name, 'path': path.relative_to(assets).as_posix()})
    stages = [{'name': re.sub(r'(?<=[a-z])(?=[A-Z])', ' ', path.stem.removesuffix('IconSSBU')),
               'path': path.relative_to(assets).as_posix()}
              for path in sorted((assets / 'stages').glob('*.png'))
              if path.resolve().is_relative_to(assets.resolve())]
    return {'fighters': fighters, 'stages': stages}


def battle_asset_file(ui_root, route):
    prefix = '/ui/smash-ultimate-assets/'
    relative = route.removeprefix(prefix)
    if not route.startswith(prefix) or not re.fullmatch(r'(?:portraits/full|stages)/[A-Za-z0-9_-]+\.png', relative):
        raise ValueError('Unknown battle asset')
    root = (ui_root / 'workbench_ui' / 'smash-ultimate-assets').resolve()
    path = (root / relative).resolve()
    if not path.is_relative_to(root) or not path.is_file():
        raise ValueError('Battle asset unavailable')
    return path


def battle_definition(ui_root, name):
    """Serve the manifest or a single fighter, preferring local overrides."""
    root = ui_root / 'workbench_ui' / 'battle_assets'
    if name != 'manifest.json' and not re.fullmatch(r'fighters/[a-z0-9-]+\.json', name):
        raise ValueError('Unknown battle asset definition')
    path = root / name
    if root.is_symlink() or path.parent.is_symlink() or path.is_symlink():
        raise ValueError('Symlink asset definitions are unsupported')
    if name == 'manifest.json' or path.exists():
        return path.read_text()
    catalog = root / 'fighters.json'
    if catalog.is_symlink():
        raise ValueError('Symlink catalogs are unsupported')
    return json.loads(catalog.read_text())[name]


def launch(app):
    controller = Controller(app)
    from workbench_battle import BattleLogs, MAX_BYTES, MAX_REPORT_BYTES
    from workbench_telemetry import Telemetry
    battle = BattleLogs(app)
    telemetry = Telemetry(battle, app.offline_smoke)
    from workbench_local_broker import shared_broker
    broker = shared_broker()
    broker.set_offline_smoke(app.offline_smoke)
    token = secrets.token_hex(32)
    ui_root = tool_paths.resource_root()
    html = (ui_root / 'workbench_ui' / 'index.html').read_text().replace('__TOKEN__', json.dumps(token))
    initial = {'offline_smoke': app.offline_smoke, 'version': version() or 'Project not selected', 'project_root': str(workbench.PROJECT_ROOT), 'cargo_home': app.preferences.get('cargo_home', ''),
               'target': app.preferences.get('gui_target', 'all'), 'file': app.preferences.get('sequences', str(DEFAULT_FILE)),
               'source': app.preferences.get('gui_source', 'local'), 'destination': app.preferences.get('gui_destination', 'switch1'),
               'source_file': app.preferences.get('gui_source_file') or (str(DEFAULT_FILE) if app.preferences.get('gui_source', 'local') == 'local' else workbench.transfer.ACTIVE),
               'destination_file': app.preferences.get('gui_destination_file') or (str(DEFAULT_FILE) if app.preferences.get('gui_destination', 'switch1') == 'local' else workbench.transfer.ACTIVE),
               'fighter': app.preferences.get('gui_fighter', ''),
               'scope': app.preferences.get('gui_scope', 'fighter' if app.preferences.get('gui_fighter') else 'all'),
               'repo': str(sources.SOURCE.parent),
               'fighters': sorted(p.stem for p in (sources.SOURCE.parent / 'fighters').glob('*.toml')),
               'editor_endpoint': app.preferences.get('gui_editor_endpoint', 'local'),
               'editor_file': app.preferences.get('gui_editor_file', str(sources.SOURCE.parent / 'fighters/kirby.toml')),
               'editor_fighter': app.preferences.get('gui_editor_fighter', ''),
               'switch1_port': app.port('switch1'), 'switch2_port': app.port('switch2'),
               'switch1_host': app.host('switch1'), 'switch2_host': app.host('switch2'),
               'lan_editor': app.lan_editor_state(), 'helpers': list(HELPERS)}
    html = html.replace('__INITIAL__', json.dumps(initial).replace('<', '\\u003c'))

    last_activity = [time.monotonic()]
    smoke_rejections = []
    rejection_lock = threading.Lock()

    class Handler(BaseHTTPRequestHandler):
        def setup(self):
            super().setup()
            self.connection.settimeout(5)

        def log_message(self, *args):
            pass

        def respond(self, code, data, content_type='application/json'):
            payload = data if isinstance(data, bytes) else data.encode() if isinstance(data, str) else json.dumps(data).encode()
            self.send_response(code)
            self.send_header('Content-Type', content_type + ('; charset=utf-8' if not content_type.startswith('image/') else ''))
            self.send_header('Content-Length', str(len(payload)))
            self.send_header('Cache-Control', 'no-store')
            self.send_header('X-Content-Type-Options', 'nosniff')
            self.send_header('Referrer-Policy', 'no-referrer')
            self.send_header('Content-Security-Policy', "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'")
            self.end_headers()
            self.wfile.write(payload)

        def allowed(self, api=True):
            authority = f'127.0.0.1:{self.server.server_port}'
            if self.headers.get('Host') != authority or self.headers.get('Origin', 'http://' + authority) != 'http://' + authority:
                self.respond(403, {'error': 'Local workbench requests only'})
                return False
            supplied = self.headers.get('X-Workbench-Token', '')
            if api and (not supplied.isascii() or not secrets.compare_digest(supplied, token)):
                self.respond(403, {'error': 'Invalid session token'})
                return False
            track_gui_activity(last_activity)
            return True

        def do_GET(self):
            route = urlsplit(self.path)
            if not self.allowed(api=route.path not in ('/', '/battle/') and not route.path.startswith('/ui/')):
                return
            if route.path == '/battle/':
                page = (ui_root / 'workbench_ui' / 'battle.html').read_text().replace('__TOKEN__', json.dumps(token))
                self.respond(200, page.replace('__OFFLINE__', json.dumps(app.offline_smoke)), 'text/html')
            elif route.path.startswith('/api/battle/'):
                try:
                    query = parse_qs(route.query)
                    identity = query.get('id', [''])[0]
                    if route.path == '/api/battle/library':
                        self.respond(200, battle.library())
                    elif route.path == '/api/battle/log':
                        time_us = int(query['time_us'][0]) if 'time_us' in query else None
                        self.respond(200, battle.get(identity, int(query.get('start', ['0'])[0]), time_us,
                                                    int(query.get('event_start', ['0'])[0]), query.get('event_type', ['all'])[0],
                                                    query.get('part', ['all'])[0],
                                                    int(query['event_index'][0]) if 'event_index' in query else None))
                    elif route.path == '/api/battle/raw':
                        raw = battle.read_raw(identity)
                        self.respond(200, raw, 'application/octet-stream')
                    else:
                        self.respond(404, {'error': 'Unknown game log route'})
                except (ValueError, OSError) as error:
                    self.respond(400, {'error': str(error)})
            elif route.path == '/ui/smash-ultimate-assets/catalog.json':
                self.respond(200, battle_asset_catalog(ui_root, workbench.PROJECT_ROOT))
            elif route.path.startswith('/ui/smash-ultimate-assets/'):
                try:
                    self.respond(200, battle_asset_file(ui_root, route.path).read_bytes(), 'image/png')
                except (ValueError, OSError):
                    self.respond(404, {'error': 'Battle asset unavailable'})
            elif route.path.startswith('/ui/battle_assets/'):
                name = route.path.removeprefix('/ui/battle_assets/')
                try:
                    self.respond(200, battle_definition(ui_root, name))
                except (KeyError, TypeError, ValueError, OSError):
                    self.respond(404, {'error': 'Battle asset definition unavailable'})
            elif route.path.startswith('/ui/'):
                assets = {
                    '/ui/dashboard.css': ('dashboard.css', 'text/css'),
                    '/ui/dashboard.js': ('dashboard.js', 'text/javascript'),
                    '/ui/sequences.js': ('sequences.js', 'text/javascript'),
                    '/ui/operations.js': ('operations.js', 'text/javascript'),
                    '/ui/battle.js': ('battle.js', 'text/javascript'),
                    '/ui/battle_canvas.js': ('battle_canvas.js', 'text/javascript'),
                    '/ui/battle_assets.js': ('battle_assets.js', 'text/javascript'),
                    '/ui/battle_animation.js': ('battle_animation.js', 'text/javascript'),
                    '/ui/battle_fighters.js': ('battle_fighters.js', 'text/javascript'),
                    '/ui/battle_stages.js': ('battle_stages.js', 'text/javascript'),
                    '/ui/battle_objects.js': ('battle_objects.js', 'text/javascript'),
                    '/ui/battle_effects.js': ('battle_effects.js', 'text/javascript'),
                    '/ui/battle.css': ('battle.css', 'text/css'),
                    '/ui/vendor/lucide.js': ('vendor/lucide.js', 'text/javascript'),
                    '/ui/vendor/chart.js': ('vendor/chart.js', 'text/javascript'),
                }
                asset = assets.get(route.path)
                if not asset:
                    self.respond(404, {'error': 'Unknown UI asset'})
                    return
                try:
                    name, content_type = asset
                    content = (ui_root / 'workbench_ui' / name).read_text()
                    self.respond(200, content, content_type)
                except OSError:
                    self.respond(404, {'error': 'UI asset unavailable'})
            elif route.path == '/':
                self.respond(200, html, 'text/html')
            elif route.path == '/api/state':
                with rejection_lock:
                    rejected = list(smoke_rejections)
                self.respond(200, {**controller.snapshot(), 'offline_smoke': app.offline_smoke,
                                   'smoke_rejections': rejected})
            elif route.path == '/api/log':
                id = parse_qs(route.query).get('id', [''])[0]
                row = next((r for r in controller.rows if r['id'] == id), None)
                if not row:
                    self.respond(404, {'error': 'Unknown operation'})
                else:
                    path = Path(row['log']).resolve()
                    if path.parent != (app.history.directory / 'logs').resolve():
                        self.respond(403, {'error': 'Log outside workbench directory'})
                    else:
                        try:
                            with path.open('rb') as log:
                                log.seek(0, 2); size = log.tell(); log.seek(max(0, size - 160_000))
                                self.respond(200, {'output': log.read().decode(errors='replace')})
                        except OSError as error:
                            self.respond(400, {'error': str(error)})
            else:
                self.respond(404, {'error': 'Not found'})

        def do_POST(self):
            if not self.allowed():
                return
            data = None
            try:
                route = urlsplit(self.path)
                if app.offline_smoke and route.path not in {'/api/close', '/api/battle', '/api/battle/telemetry'}:
                    raise RuntimeError('Offline smoke mode blocks this action endpoint')
                if self.headers.get('Transfer-Encoding') is not None or len(self.headers.get_all('Content-Length', [])) > 1:
                    raise ValueError('Unsupported request framing')
                size = int(self.headers.get('Content-Length', '0'))
                limit = ((MAX_BYTES + 2) // 3 * 4 + MAX_REPORT_BYTES + 16384) if route.path == '/api/battle' else 4 * 1024 * 1024 if self.path in ('/api/lan', '/api/run') else 65536
                if route.path == '/api/battle/telemetry':
                    limit = 6 * 1024 * 1024
                if not 0 < size <= limit:
                    raise ValueError('Invalid request size')
                body = self.rfile.read(size)
                if len(body) != size:
                    raise ValueError('Incomplete request body')
                data = json.loads(body)
                if route.path == '/api/battle':
                    self.respond(200, battle.perform(data))
                elif route.path == '/api/battle/telemetry':
                    result = telemetry.perform(data)
                    if data['operation'] == 'download':
                        with result:
                            self.send_response(200)
                            self.send_header('Content-Type', 'application/octet-stream')
                            self.send_header('Content-Length', str(Path(result.name).stat().st_size))
                            self.send_header('Content-Disposition', 'attachment; filename="game.kbtm"')
                            self.send_header('Cache-Control', 'no-store')
                            self.end_headers()
                            shutil.copyfileobj(result, self.wfile)
                    else:
                        self.respond(200, result)
                elif self.path == '/api/lan':
                    if not isinstance(data, dict):
                        raise ValueError('Invalid LAN request')
                    operation = data.get('operation')
                    if operation == 'connect':
                        app.lan.disconnect()
                        app.configure_lan_editor(data.get('host'), data.get('port'))
                    arguments = {key: data[key] for key in ('host', 'port', 'transport', 'token', 'text', 'confirmed') if key in data}
                    self.respond(200, app.lan.perform(operation, **arguments))
                elif self.path == '/api/run':
                    if not isinstance(data, dict) or (size > 65536 and data.get('action') != 'editor-preview'):
                        raise ValueError('Invalid operation request')
                    controller.start(data)
                    self.respond(202, {'started': True})
                elif self.path == '/api/close':
                    if controller.snapshot()['busy']:
                        raise RuntimeError('Wait for the current operation before closing')
                    app.lan.disconnect()
                    self.respond(200, {'closed': True})
                    threading.Thread(target=self.server.shutdown, daemon=True).start()
                else:
                    self.respond(404, {'error': 'Not found'})
            except (ValueError, RuntimeError, OSError, RecursionError) as error:
                if app.offline_smoke:
                    known_paths = {'/api/run', '/api/lan', '/api/close'}
                    path = urlsplit(self.path).path
                    with rejection_lock:
                        smoke_rejections.append({'method': 'POST',
                                                 'path': path if path in known_paths else 'other',
                                                 'source': 'loopback', 'time': time.monotonic()})
                        del smoke_rejections[:-32]
                if self.path == '/api/lan':
                    app.lan.disconnect()
                self.respond(400, {'error': str(error)})

    with ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server:
        server.daemon_threads = True
        url = f'http://127.0.0.1:{server.server_port}/'
        print('Workbench GUI:', url, flush=True)
        print('Keep this terminal open. Use Close workbench in the window to exit.', flush=True)
        try:
            webbrowser.open(url)
            idle_watcher = threading.Thread(
                target=stop_when_ui_disconnected,
                args=(server, controller, app, last_activity), daemon=True)
            idle_watcher.start()
            server.serve_forever(poll_interval=0.3)
        except KeyboardInterrupt:
            print('\nClosing after any active operation finishes; transfers are not interrupted.', flush=True)
        finally:
            telemetry.close()
            app.lan.disconnect()
            from workbench_local_broker import shutdown
            shutdown()
            if controller.thread:
                controller.thread.join()
