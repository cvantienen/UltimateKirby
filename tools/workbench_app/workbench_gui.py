"""Loopback-only browser UI for workbench.py; standard-library host tooling.

No builds or deployments on startup. One background operation at a time; original helpers
supply build validation, safe routing, backups, verification and journal logs.
Active sequence replacement requires a prepared plan and explicit confirmation.
"""
from __future__ import annotations

import json
from datetime import datetime
from html import escape
import re
import secrets
import sys
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
import sequence_sources as sources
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


# Original 1-based stage-select album order, not the game's native ID order.
STAGE_ORDER = (
    0, 2, 3, 5, 8, 11, 14, 17, 20, 23,
    26, 29, 32, 35, 38, 41, 62, 47, 44, 50, 53, 56, 59, 68, 65, 80, 71, 77, 74,
    83, 134, 125, 104, 92, 122, 128, 86, 110, 89, 107, 137, 101, 131, 95, 116, 119, 98, 113,
    140, 143, 146, 149, 152, 155, 158,
    161, 164, 167, 170, 173, 218, 176, 179, 224, 215, 182, 185, 188, 221, 200, 203, 206, 209,
    227, 230, 233, 236, 239, 242, 245, 278, 248, 251, 254, 257, 260, 263, 266, 269, 272, 275,
    191, 197, 281, 212, 287, 284, 290, 293, 305, 302, 296, 299,
)


def battle_asset_catalog(ui_root, project_root):
    assets = ui_root / 'workbench_ui' / 'smash-ultimate-assets'
    from workbench_battle import vocabulary
    fighters = []
    for kind, name in vocabulary(project_root)['fighters'].items():
        stem = name.lower().replace(' ', '_')
        if stem in ('ice_climbers_popo', 'ice_climbers_nana'):
            stem = 'ice_climbers'
        for size in ('full', 'small'):
            path = assets / 'portraits' / size / (stem.removesuffix('_fighter') + '.png')
            if path.is_file() and path.resolve().is_relative_to(assets.resolve()):
                fighters.append({'kind': kind, 'name': name, 'path': path.relative_to(assets).as_posix()})
                break
    stages = []
    for path in sorted((assets / 'stages').glob('*')):
        if not path.is_file() or not path.resolve().is_relative_to(assets.resolve()):
            continue
        numbered = re.fullmatch(r'(\d+) - [A-Za-z0-9_-]+\.jpg', path.name)
        if numbered and 1 <= int(numbered[1]) <= len(STAGE_ORDER):
            stage_id = STAGE_ORDER[int(numbered[1]) - 1]
            stages.append({'id': stage_id, 'name': path.stem, 'path': 'stages/' + path.name})
        elif re.fullmatch(r'[A-Za-z0-9_-]+\.png', path.name):
            name = re.sub(r'(?<=[a-z])(?=[A-Z])', ' ', path.stem.removesuffix('IconSSBU'))
            stages.append({'name': name, 'path': 'stages/' + path.name})
    stages.sort(key=lambda item: int(item['name'].split(' - ')[0]) if 'id' in item else 0)
    return {'fighters': fighters, 'stages': stages}


def battle_asset_file(ui_root, route):
    prefix = '/ui/smash-ultimate-assets/'
    relative = unquote(route.removeprefix(prefix))
    if not route.startswith(prefix) or not re.fullmatch(
            r'(?:portraits/(?:full|small)|stages)/[A-Za-z0-9_-]+\.png|stages/\d+ - [A-Za-z0-9_-]+\.jpg', relative):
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


def initial_state(app):
    preferences = app.preferences
    servers = app.servers.status.copy()
    default_target = next((name for name in servers if not name.startswith('ftp-')), 'local')
    source = preferences.get('gui_source', 'local')
    destination = preferences.get('gui_destination', default_target)
    fighter = preferences.get('gui_fighter', '')
    repo = sources.SOURCE.parent

    def endpoint_file(key, endpoint):
        default = str(workbench.DEFAULT_FILE) if endpoint == 'local' else workbench.transfer.ACTIVE
        return preferences.get(key) or default

    return {
        'offline_smoke': app.offline_smoke,
        'version': workbench.version() or 'Project not selected',
        'project_root': str(workbench.PROJECT_ROOT),
        'cargo_home': preferences.get('cargo_home', ''),
        'target': preferences.get('gui_target', ''),
        'file': preferences.get('sequences', str(workbench.DEFAULT_FILE)),
        'ftp_host': preferences.get('ftp_host', ''),
        'ftp_port': preferences.get('ftp_port', 5000),
        'source': source,
        'destination': destination,
        'source_file': endpoint_file('gui_source_file', source),
        'destination_file': endpoint_file('gui_destination_file', destination),
        'fighter': fighter,
        'scope': preferences.get('gui_scope', 'fighter' if fighter else 'all'),
        'repo': str(repo),
        'fighters': sorted(p.stem for p in (repo / 'fighters').glob('*.toml')),
        'editor_endpoint': preferences.get('gui_editor_endpoint', 'local'),
        'editor_file': preferences.get('gui_editor_file', str(repo / 'fighters/kirby.toml')),
        'editor_fighter': preferences.get('gui_editor_fighter', ''),
        'servers': servers,
        'docs_url': app.docs_url,
        'docs_error': None if app.docs_url else 'Install docs/requirements-docs.txt and restart Workbench.',
        'lan_editor': app.lan_editor_state(),
        'helpers': list(workbench.HELPERS),
    }


def render_timeline(rows, query):
    term = query.strip().casefold()
    items = []
    for row in reversed(rows):
        if term and term not in json.dumps(row, ensure_ascii=False).casefold():
            continue
        details = row['details']
        fields = (row['action'], details.get('version'), details.get('build'), details.get('target'))
        title = ' · '.join(str(value) for value in fields if value)
        status = row['status']
        tone = {'success': 'ok', 'failed': 'fail'}.get(status, 'muted')
        timestamp = str(row['time'])
        try:
            local_time = datetime.fromisoformat(timestamp).astimezone().strftime('%Y-%m-%d %H:%M:%S %Z')
        except (ValueError, OverflowError, OSError):
            local_time = timestamp
        items.append(
            '<div class="history-row"><div class="meta">'
            f'<strong>{escape(title)}</strong><div class="{tone}">{escape(str(status))} · '
            f'<time datetime="{escape(timestamp)}">{escape(local_time)}</time></div></div>'
            f'<button class="small" data-log-id="{escape(str(row["id"]))}">View operation output</button></div>'
        )
    if not items:
        message = 'No matching runs. Try another filter.' if rows else 'No recorded operations yet.'
        return f'<p class="muted">{message}</p>'
    return ''.join(items)


def launch(app):
    controller = Controller(app)
    from workbench_battle import BattleLogs, MAX_BYTES, MAX_REPORT_BYTES
    from workbench_telemetry import Telemetry
    battle = BattleLogs(app)
    telemetry = Telemetry(battle, app.offline_smoke)
    token = secrets.token_hex(32)
    ui_root = tool_paths.resource_root()
    html = (ui_root / 'workbench_ui' / 'index.html').read_text().replace('__TOKEN__', json.dumps(token))
    initial = initial_state(app)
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
            self.send_header('Content-Security-Policy', "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'")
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
                    image = battle_asset_file(ui_root, route.path).read_bytes()
                    self.respond(200, image, 'image/jpeg' if image.startswith(b'\xff\xd8\xff') else 'image/png')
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
                    '/ui/vendor/buttons.css': ('vendor/buttons.css', 'text/css'),
                    '/ui/vendor/forms.css': ('vendor/forms.css', 'text/css'),
                    '/ui/vendor/htmx.js': ('vendor/htmx.js', 'text/javascript'),
                    '/ui/theme.css': ('theme.css', 'text/css'),
                    '/ui/dashboard.css': ('dashboard.css', 'text/css'),
                    '/ui/dashboard.js': ('dashboard.js', 'text/javascript'),
                    '/ui/sequences.js': ('sequences.js', 'text/javascript'),
                    '/ui/operations.js': ('operations.js', 'text/javascript'),
                    '/ui/battle.js': ('battle.js', 'text/javascript'),
                    '/ui/battle_dashboard.js': ('battle_dashboard.js', 'text/javascript'),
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
            elif route.path == '/api/timeline':
                query = parse_qs(route.query).get('q', [''])[0]
                self.respond(200, render_timeline(controller.recent_history(), query), 'text/html')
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
                    self.respond(200, telemetry.perform(data))
                elif self.path == '/api/lan':
                    if not isinstance(data, dict):
                        raise ValueError('Invalid LAN request')
                    operation = data.get('operation')
                    arguments = {key: data[key] for key in ('host', 'token', 'fighter', 'name', 'new_name', 'text') if key in data}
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
            if controller.thread:
                controller.thread.join()
            app.lan.disconnect()
            controller.editor.discard()
