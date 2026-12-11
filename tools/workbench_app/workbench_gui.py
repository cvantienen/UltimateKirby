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


import contextlib
import io
import json
import os
from pathlib import Path
import sys
import re
import secrets
import shlex
import sys
import stat
import tempfile
import threading
import time
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import unquote, urlsplit, parse_qs

GUI_IDLE_TIMEOUT_SECONDS = 90
GUI_IDLE_CHECK_SECONDS = 5


def smash_asset_catalog(asset_root, project_root):
    fighter_dirs = {}
    for size in ('full', 'small'):
        for portrait in sorted((asset_root / 'portraits' / size).glob('*.png')):
            key = re.sub(r'[^a-z0-9]', '', portrait.stem.casefold())
            fighter_dirs.setdefault(key, (portrait.stem.replace('_', ' ').title(), portrait))
    roster_path = project_root / 'crates' / 'kirby_assist_core' / 'src' / 'fighters' / 'fighter_kinds.rs'
    roster_lines = []
    with roster_path.open(encoding='utf-8') as roster_file:
        for _, line in zip(range(400), roster_file):
            roster_lines.append(line)
    pattern = re.compile(
        r'/// Native fighter-kind ID for (.+?)\.\n(?:///[^\n]*\n)*'
        r'pub const ([A-Z0-9_]+): i32 = (0x[0-9a-fA-F]+);'
    )
    fighters = []
    aliases = {'ICE_CLIMBERS_POPO': 'Ice Climbers', 'ICE_CLIMBERS_NANA': 'Ice Climbers',
               'SQUIRTLE_FIGHTER': 'Squirtle', 'IVYSAUR_FIGHTER': 'Ivysaur',
               'CHARIZARD_FIGHTER': 'Charizard', 'PYRA_FIGHTER': 'Pyra', 'MYTHRA_FIGHTER': 'Mythra'}
    for name, constant, kind in pattern.findall(''.join(roster_lines)):
        asset_name = aliases.get(constant, name.rstrip('.'))
        normalized = re.sub(r'[^a-z0-9]', '', asset_name.casefold().replace('&', 'and').replace('é', 'e'))
        asset = fighter_dirs.get(normalized)
        if asset:
            fighters.append({'kind': int(kind, 16), 'name': asset[0],
                             'path': asset[1].relative_to(asset_root).as_posix()})
    backgrounds = sorted((asset_root / 'stages').glob('*.png'),
                         key=lambda path: path.name.casefold())
    stages = [{'name': re.sub(r'(?<=[a-z])(?=[A-Z])', ' ', path.stem.removesuffix('IconSSBU')),
               'path': path.relative_to(asset_root).as_posix()}
              for path in backgrounds]
    return {'fighters': fighters, 'stages': stages}

import fighter_editor
import sequence_sources as sources
import sequence_transfer as transfer
from tool_paths import tomllib
import upload_switch
from workbench import DEFAULT_FILE, HELPERS, ROOT, TARGETS, helper, version
import workbench
from workbench_telemetry import TelemetryViewer


def set_version(manifest: Path, release: str):
    """Change only the literal package version, atomically; preserve all other TOML."""
    if not re.fullmatch(r'\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?', release):
        raise ValueError("Build version must look like 2.2.5")
    upload_switch.release_version(release)
    original = manifest.read_bytes()
    text = original.decode()
    before = tomllib.loads(text)
    header = re.search(r'^\[package\][ \t]*\r?\n', text, re.M)
    match = re.search(r'^(version\s*=\s*")([^"]+)(")', text[header.end():], re.M) if header else None
    if not match or match[2] != before['package']['version']:
        raise RuntimeError("Cannot identify the package version safely")
    start = header.end() + match.start(2)
    updated = text[:start] + release + text[start + len(match[2]):]
    expected = tomllib.loads(text)
    expected['package']['version'] = release
    if tomllib.loads(updated) != expected:
        raise RuntimeError("Version edit would change other manifest settings")
    if updated == text:
        return {"version": release, "unchanged": True}
    descriptor, name = tempfile.mkstemp(prefix='.workbench-version-', dir=manifest.parent)
    try:
        with os.fdopen(descriptor, 'wb') as out:
            out.write(updated.encode())
            out.flush()
            os.fsync(out.fileno())
        os.chmod(name, stat.S_IMODE(manifest.stat().st_mode))
        if manifest.read_bytes() != original:
            raise RuntimeError("Cargo.toml changed during version edit; retry")
        os.replace(name, manifest)
    finally:
        Path(name).unlink(missing_ok=True)
    return {"previous": before['package']['version'], "version": release}


class Output(io.TextIOBase):
    def __init__(self):
        self.lock = threading.Lock()
        self.text = ''

    def write(self, text):
        with self.lock:
            self.text = (self.text + text)[-160_000:]
        return len(text)

    def flush(self):
        pass

    def value(self):
        with self.lock:
            return self.text


class Controller:
    def __init__(self, app):
        self.app = app
        self.app.noninteractive = True
        self.lock = threading.Lock()
        self.busy = False
        self.status = 'Ready'
        self.output = Output()
        self.thread = None
        self.plan = None
        self.plan_id = None
        self.preview = None
        self.rows = app.history.rows()
        self.result = None
        self.editor = fighter_editor.Session(app.history.directory / 'fighter-edits')
        self.editor_fighter = None
        self.breakdown = None
        self.breakdown_id = None
        self.breakdown_preview = None
        self.result_id = None
        self.action = None

    def snapshot(self):
        with self.lock:
            def compact(row):
                return {**{k: row.get(k) for k in ('id', 'action', 'status', 'time', 'log')},
                        'details': {k: v for k, v in row.get('details', {}).items()
                                    if k in {'version', 'target', 'source', 'destination', 'fighter'}},
                        'receipt': {'verified_deployment': row.get('receipt', {}).get('verified_deployment', False)}}
            shipped = {}
            for row in self.rows:
                if row.get('action') == 'upload' and row.get('status') == 'success' and row.get('receipt', {}).get('verified_deployment'):
                    shipped[row['details']['target']] = compact(row)
            return {"busy": self.busy, "status": self.status, "output": self.output.value(),
                    "result": self.result, "result_id": self.result_id, "action": self.action,
                    "preview": self.preview, "plan_id": self.plan_id,
                    "editor": self.editor.metadata(), "editor_fighter": self.editor_fighter,
                    "breakdown": self.breakdown_preview, "lan_editor": self.app.lan_editor_state(),
                    "history": [compact(r) for r in self.rows[-30:]], "shipped": shipped}

    def start(self, data):
        if self.app.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks workbench operations')
        if not isinstance(data, dict) or not isinstance(data.get('action'), str) or data['action'] not in {
            'ship', 'build', 'upload', 'verify', 'validate', 'preview', 'commit', 'helper', 'connection-settings',
            'editor-load', 'editor-fighter', 'editor-preview', 'editor-commit', 'editor-discard',
            'breakdown-preview', 'breakdown-commit', 'lan-editor-configure'}:
            raise ValueError('Unknown operation')
        with self.lock:
            if self.busy:
                raise RuntimeError('An operation is already running')
            self.busy = True
            self.status = 'Running: ' + data['action']
            self.result, self.result_id, self.action = None, None, data['action']
            self.output = Output()
            # Prevent a previous preview being mistaken for a newly failed one.
            if data['action'] == 'preview':
                self.plan = self.plan_id = self.preview = None
            self.thread = threading.Thread(target=self._worker, args=(dict(data),), daemon=False)
            self.thread.start()

    def _worker(self, data):
        try:
            with contextlib.redirect_stdout(self.output), contextlib.redirect_stderr(self.output):
                result = self.perform(data)
            status = 'Complete'
        except Exception as error:
            self.output.write(f'\nStopped: {error}\n')
            result, status = None, 'Stopped: ' + str(error)
        finally:
            try:
                rows = self.app.history.rows()
            except (OSError, ValueError) as error:
                rows = self.rows
                self.output.write(f'\nCould not refresh history: {error}\n')
            with self.lock:
                self.rows, self.result, self.status, self.busy = rows, result, status, False
                # Let the browser load a completed result exactly once.
                self.result_id = secrets.token_hex(8) if result is not None else None

    def endpoint(self, kind, path):
        if kind == 'local':
            if not path or not str(path).strip():
                raise ValueError('Choose a local sequence file')
            return transfer.Endpoint('local', str(path))
        if kind not in {'switch1', 'switch2'}:
            raise ValueError('Choose a configuration endpoint; legacy staging is unsupported')
        return transfer.Endpoint(kind, str(path).strip() if path and str(path).strip().startswith('/') else transfer.ACTIVE, self.app.port(kind), self.app.host(kind))

    def perform(self, data):
        if self.app.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks workbench operations')
        action = data['action']
        if action == 'lan-editor-configure':
            return self.app.configure_lan_editor(data.get('lan_host'), data.get('lan_port'))
        if action.startswith('lan-editor-'):
            raise ValueError('Use the dedicated LAN request endpoint')
        if action in {'ship', 'upload'} and data.get('ready') is not True:
            raise ValueError('Close Smash and open FTP on the selected Switches. Then check the ready box')
        updated = dict(self.app.preferences)
        for name in ('switch1', 'switch2'):
            host, port = workbench.lan_endpoint(data[name + '_host'] if name + '_host' in data else self.app.host(name),
                                              data[name + '_port'] if name + '_port' in data else self.app.port(name))
            updated[name + '_host'], updated[name + '_port'] = host, port
        cache = str(data.get('cargo_home', self.app.preferences.get('cargo_home', ''))).strip()
        updated['cargo_home'] = cache
        previous = self.app.preferences
        self.app.preferences = updated
        try:
            self.app.save_preferences()
        except OSError:
            self.app.preferences = previous
            raise
        if action == 'connection-settings':
            return {'saved': True}
        if action in {'ship', 'build', 'upload', 'verify'}:
            release = upload_switch.release_version(str(data.get('version', '')).strip())
            target = data.get('target', 'all')
            if target not in {'all', 'switch1', 'switch2'}:
                raise ValueError('Choose Both, Switch 1 or Switch 2')
            targets = [t for t in self.app.targets() if target == 'all' or t[1] == target]
            if action != 'build':
                self.app.validate_release_targets(targets)
            self.app.preferences['gui_target'] = target
            self.app.save_preferences()
            if action in {'ship', 'build'}:
                if version() != release:
                    raise ValueError('Choose the current project version; builds do not change versions')
                self.app.build_release(cache)
                if version() != release:
                    raise RuntimeError('Source version changed during build; upload cancelled')
            if action in {'ship', 'upload', 'verify'}:
                for host, name in targets:
                    self.app.run('upload-preview', helper('upload_switch.py', host, '-v', release,
                        '--port', self.app.port(name), '--dry-run'),
                        {'version': release, 'target': name, 'host': host})
                config_parts = [part for part in ('fighters', 'config', 'menu')
                                if action != 'verify' and data.get('replace_' + part) is True]
                if not self.app.upload_release(release, targets, verify=action == 'verify',
                                               **({'config_parts': config_parts} if config_parts else {})):
                    raise RuntimeError('Some Switches failed; inspect individual upload results')
            return {'version': release, 'targets': [name for _, name in targets]}
        if action == 'validate':
            path = Path(data.get('file', '')).expanduser().resolve()
            self.app.preferences['sequences'] = str(path)
            self.app.save_preferences()
            return self.app.run('validate', helper('sequence_validation.py', path), {'file': str(path)})
        if action == 'preview':
            source = self.endpoint(data.get('source'), data.get('source_file'))
            destination = self.endpoint(data.get('destination'), data.get('destination_file'))
            fighter = str(data.get('fighter', '')).strip() or None
            plans = []
            def prepare():
                plan = transfer.prepare(source, destination, fighter, include_menu=data.get("include_menu") is True)
                plans.append(plan)
                return plan.details()
            self.app.history.perform('sequence-preview', {'source': source.label(), 'destination': destination.label(), 'fighter': fighter}, prepare)
            self.plan = plans[0]
            for key in ('source', 'destination', 'source_file', 'destination_file', 'fighter'):
                self.app.preferences['gui_' + key] = data.get(key, '')
            self.app.save_preferences()
            self.plan_id = secrets.token_hex(16)
            self.preview = {**self.plan.details(), 'description': self.plan.description,
                            'requires_ready': source.kind != 'local' or destination.kind != 'local',
                            'form': {k: data.get(k, '') for k in ('source', 'destination', 'source_file', 'destination_file', 'fighter')}}
            self.preview['form']['include_menu'] = data.get('include_menu') is True
            return self.preview
        if action == 'commit':
            if not self.plan or data.get('plan_id') != self.plan_id or data.get('confirmed') is not True:
                raise ValueError('Preview the transfer and confirm its replacement first')
            if (self.plan.source.kind != 'local' or self.plan.destination.kind != 'local') and data.get('ready') is not True:
                raise ValueError('Close Smash on involved Switches and open FTP first')
            result = self.app.history.perform('sequence-transfer', self.plan.details(),
                lambda: transfer.commit(self.plan, self.app.history.directory / 'sequence-backups'))
            self.plan = self.plan_id = self.preview = None
            return result
        if action.startswith('editor-'):
            return self.edit(action, data)
        if action.startswith('breakdown-'):
            return self.split(action, data)
        if action == 'helper':
            name = data.get('helper')
            if name not in HELPERS:
                raise ValueError('Unknown original helper')
            args = shlex.split(str(data.get('arguments', '--help')))
            readonly = args in (['-h'], ['--help'])
            writes = not readonly and (name.startswith('upload') or name == 'sync_sequences.py'
                or name == 'build.py' and any(a in args for a in ('--upload', '-upload')))
            # --import-file rewrites the repository fighter sources, so it is confirmed too.
            imports = not readonly and name == 'sequence_sources.py' and any(a.startswith('--import-file') for a in args)
            sequence_write = writes and name in {'sync_sequences.py', 'upload_sequences.py'} or imports
            if writes and data.get('ready') is not True:
                raise ValueError('Close Smash and open FTP first')
            if sequence_write and data.get('confirmed') is not True:
                raise ValueError('Confirm sequence transfer/replacement before running this helper')
            return self.app.run('advanced', helper(name, *args), {'helper': name})
        raise ValueError('Unknown action')

    def split(self, action, data):
        """Break a combined sequence file into the repository's per-fighter sources."""
        if action == 'breakdown-preview':
            if data.get('breakdown_endpoint') != 'local':
                raise ValueError('Legacy import requires a local export')
            class ImportEndpoint:
                kind = 'local'
                path = str(Path(data.get('breakdown_file', '')).expanduser().resolve())
                def label(self):
                    return self.path
            endpoint = ImportEndpoint()
            destination = str(data.get('breakdown_destination', '')).strip() or str(sources.SOURCE)
            for key in ('breakdown_endpoint', 'breakdown_file', 'breakdown_destination'):
                self.app.preferences['gui_' + key] = data.get(key, '')
            self.app.save_preferences()
            plans = []
            def prepare():
                plan = self.app.breakdown_plan(endpoint, destination)
                plans.append(plan)
                print(sources.describe_breakdown(plan))
                return {k: v for k, v in plan.items() if k not in {'data', 'original', 'original_files', 'import_original'}}
            summary = self.app.history.perform(
                'breakdown-preview', {'source': endpoint.label(), 'destination': destination}, prepare)
            self.breakdown = plans[0]
            self.breakdown_id = secrets.token_hex(16)
            self.breakdown_preview = {**summary, 'plan_id': self.breakdown_id,
                                      'description': sources.describe_breakdown(plans[0]),
                                      'form': {k: data.get(k, '') for k in
                                               ('breakdown_endpoint', 'breakdown_file', 'breakdown_destination')}}
            return self.breakdown_preview
        if not self.breakdown or data.get('plan_id') != self.breakdown_id:
            raise ValueError('Preview the breakdown before writing source files')
        if data.get('confirmed') is not True:
            raise ValueError('Confirm replacing the repository fighter sources')
        plan = self.breakdown
        result = self.app.history.perform(
            'breakdown', {'source': plan.get('origin'), 'destination': plan['source']},
            lambda: self.app.breakdown_commit(plan))
        self.breakdown = self.breakdown_id = self.breakdown_preview = None
        return result

    def edit(self, action, data):
        """Single-fighter editing against one immutable snapshot of the chosen file."""
        if action == 'editor-discard':
            self.editor.discard()
            self.editor_fighter = None
            print('Pending fighter edit discarded; the loaded file is unchanged.')
            return {'discarded': True}
        if action == 'editor-load':
            endpoint = self.endpoint(data.get('editor_endpoint'), data.get('editor_file'))
            for key in ('editor_endpoint', 'editor_file'):
                self.app.preferences['gui_' + key] = data.get(key, '')
            self.app.save_preferences()
            self.editor_fighter = None
            metadata = self.app.history.perform('fighter-load', {'source': endpoint.label()},
                                                lambda: self.editor.load(endpoint))
            print(f"Loaded {metadata['bytes']} bytes from {metadata['source']}; "
                  f"{len(metadata['fighters'])} fighters available to edit.")
            return metadata
        if self.editor.original is None:
            raise ValueError('Load a sequence file into the editor first')
        load_id = self.editor.load_id
        if action == 'editor-fighter':
            current = self.editor.get(data.get('fighter', ''), load_id)
            self.editor_fighter = current['fighter']
            self.app.preferences['gui_editor_fighter'] = current['fighter']
            self.app.save_preferences()
            print(f"{current['fighter']}: {len(current['sections'])} sections loaded for editing.")
            return current
        if action == 'editor-preview':
            fighter = str(data.get('fighter', '')).strip()
            preview = self.app.history.perform(
                'fighter-preview', {'source': self.editor.destination.label(), 'fighter': fighter},
                lambda: self.editor.prepare_text(fighter, data.get('text', ''), load_id, secrets.token_hex(8)))
            print(preview['description'])
            print(preview['diff'] or 'No textual change in this fighter.')
            return preview
        if action == 'editor-commit':
            if not self.editor.preview:
                raise ValueError('Preview the fighter edit before confirming')
            details = {'destination': self.editor.destination.label(),
                       'fighter': self.editor.preview['fighter'],
                       'sha256': self.editor.preview['sha256']}
            return self.app.history.perform('fighter-save', details, lambda: self.editor.commit(
                data.get('plan_id'), confirmed=data.get('confirmed') is True, ready=data.get('ready') is True))
        raise ValueError('Unknown editor action')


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


def launch(app):
    controller = Controller(app)
    telemetry = TelemetryViewer(workbench.PROJECT_ROOT)
    from workbench_battle import BattleLogs, MAX_BYTES
    battle = BattleLogs(app)
    from workbench_roundtrip import RoundTripBenchmark
    benchmark = RoundTripBenchmark()
    from workbench_capture import LiveLogs, LOG_DIRECTORY, tail
    from workbench_local_broker import shared_broker
    broker = shared_broker()
    broker.set_offline_smoke(app.offline_smoke)
    live_logs = LiveLogs(app.log_client)
    token = secrets.token_hex(32)
    ui_root = tool_paths.resource_root()
    html = (ui_root / 'workbench_ui' / 'index.html').read_text().replace('__TOKEN__', json.dumps(token))
    initial = {'offline_smoke': app.offline_smoke, 'version': version() or 'Project not selected', 'project_root': str(workbench.PROJECT_ROOT), 'cargo_home': app.preferences.get('cargo_home', ''),
               'target': app.preferences.get('gui_target', 'all'), 'file': app.preferences.get('sequences', str(DEFAULT_FILE)),
               'source': app.preferences.get('gui_source', 'local'), 'destination': app.preferences.get('gui_destination', 'switch1'),
               'source_file': str(DEFAULT_FILE),
               'destination_file': str(DEFAULT_FILE),
               'fighter': app.preferences.get('gui_fighter', ''),
               'editor_endpoint': app.preferences.get('gui_editor_endpoint', 'local'),
               'editor_file': app.preferences.get('gui_editor_file', str(sources.SOURCE.parent / 'fighters/kirby.toml')),
               'editor_fighter': app.preferences.get('gui_editor_fighter', ''),
               'breakdown_endpoint': 'local',
               'breakdown_file': app.preferences.get('gui_breakdown_file', ''),
               'breakdown_destination': app.preferences.get('gui_breakdown_destination', str(sources.SOURCE)),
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
            ancestors = "'self'" if urlsplit(self.path).path == '/telemetry/' else "'none'"
            self.send_header('Referrer-Policy', 'no-referrer')
            self.send_header('Content-Security-Policy', "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self'; frame-ancestors " + ancestors + "; base-uri 'none'")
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
            if route.path == '/telemetry/':
                if not self.allowed(api=False):
                    return
                supplied = parse_qs(route.query).get('session', [''])[0]
                if not supplied.isascii() or not secrets.compare_digest(supplied, token):
                    self.respond(403, {'error': 'Invalid session token'})
                    return
                try:
                    code, _, body = telemetry.request('/')
                    page = body.decode('utf-8').replace(
                        'const OFFLINE_SMOKE = false;',
                        'const OFFLINE_SMOKE = ' + str(app.offline_smoke).lower() + ';').replace(
                        "const API_BASE = '', API_HEADERS = {};",
                        "const API_BASE = '/api/telemetry/view', API_HEADERS = "
                        + json.dumps({'X-Workbench-Token': token}) + ";")
                    page = page.replace('</html>', "<script>const workbenchSetup=document.getElementById('connect');if(workbenchSetup){workbenchSetup.hidden=true;workbenchSetup.style.display='none';const link=document.createElement('a');link.href='/?page=connections';link.target='_top';link.textContent='Open Workbench Connections · subscription setup';workbenchSetup.before(link)}</script></html>")
                    self.respond(code, page, 'text/html')
                except (ValueError, RuntimeError, OSError) as error:
                    self.respond(503, {'error': str(error)})
                return
            if not self.allowed(api=route.path not in ('/', '/battle/') and not route.path.startswith('/ui/')):
                return
            if route.path == '/battle/':
                page = (ui_root / 'workbench_ui' / 'battle.html').read_text().replace('__TOKEN__', json.dumps(token)).replace('__OFFLINE__', str(app.offline_smoke).lower())
                self.respond(200, page, 'text/html')
            elif route.path.startswith('/api/battle/'):
                try:
                    query = parse_qs(route.query)
                    identity = query.get('id', [''])[0]
                    if route.path == '/api/battle/library':
                        self.respond(200, battle.library())
                    elif route.path == '/api/battle/log':
                        time_us = int(query['time_us'][0]) if 'time_us' in query else None
                        self.respond(200, battle.get(identity, int(query.get('start', ['0'])[0]), time_us,
                                                    int(query.get('event_start', ['0'])[0]), query.get('event_type', ['all'])[0]))
                    elif route.path == '/api/battle/raw':
                        with battle.path(identity).open('rb') as stream:
                            raw = stream.read(MAX_BYTES + 1)
                        if len(raw) > MAX_BYTES:
                            raise ValueError('Battle log exceeds 8 MiB')
                        self.respond(200, raw, 'application/octet-stream')
                    else:
                        self.respond(404, {'error': 'Unknown battle log route'})
                except (ValueError, OSError) as error:
                    self.respond(400, {'error': str(error)})
            elif route.path.startswith('/api/telemetry/view/'):
                try:
                    code, content_type, body = telemetry.request(route.path.removeprefix('/api/telemetry/view'))
                    self.respond(code, body.decode('utf-8'), content_type.split(';')[0])
                except (ValueError, RuntimeError, OSError) as error:
                    self.respond(503, {'error': str(error)})
            elif route.path.startswith('/ui/'):
                asset_root = (ui_root / 'workbench_ui' / 'smash-ultimate-assets').resolve()
                if route.path == '/ui/smash-ultimate-assets/catalog.json':
                    try:
                        self.respond(200, smash_asset_catalog(asset_root, ui_root.parent))
                    except OSError:
                        self.respond(503, {'error': 'Local Smash visual assets are unavailable'})
                    return
                if route.path.startswith('/ui/smash-ultimate-assets/'):
                    try:
                        relative = unquote(route.path.removeprefix('/ui/smash-ultimate-assets/'))
                        asset_path = (asset_root / relative).resolve(strict=True)
                        if not asset_path.is_relative_to(asset_root) or asset_path.suffix.lower() != '.png' or not asset_path.is_file():
                            self.respond(404, {'error': 'Unknown visual asset'})
                        else:
                            self.respond(200, asset_path.read_bytes(), 'image/png')
                    except (OSError, RuntimeError, ValueError):
                        self.respond(404, {'error': 'Unknown visual asset'})
                    return
                assets = {
                    '/ui/dashboard.css': ('dashboard.css', 'text/css'),
                    '/ui/dashboard.js': ('dashboard.js', 'text/javascript'),
                    '/ui/battle.js': ('battle.js', 'text/javascript'),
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
            elif route.path == '/api/live-logs':
                self.respond(200, live_logs.snapshot())
            elif route.path == '/api/raw':
                try:
                    broker_state = shared_broker().state()
                    self.respond(200, {'telemetry': tail(LOG_DIRECTORY / 'telemetry.txt'),
                                       'diagnostic': tail(LOG_DIRECTORY / 'diagnostic.txt'),
                                       'logs': live_logs.snapshot(), 'receiver': telemetry.snapshot(),
                                       'capture': shared_broker().capture.snapshot(),
                                       'connection': {'connected': broker_state.get('connected'),
                                                      'target': broker_state.get('target')},
                                       'raw_delivery': broker_state['raw_delivery']})
                except OSError:
                    self.respond(503, {'error': 'Capture files could not be read'})
            elif route.path == '/api/state':
                with rejection_lock:
                    rejected = list(smoke_rejections)
                self.respond(200, {**controller.snapshot(), 'offline_smoke': app.offline_smoke,
                                   'smoke_rejections': rejected,
                                   'telemetry': telemetry.snapshot(), 'benchmark': benchmark.snapshot()})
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
                if app.offline_smoke and route.path not in {'/api/telemetry', '/api/close', '/api/battle'}:
                    raise RuntimeError('Offline smoke mode blocks this action endpoint')
                if self.headers.get('Transfer-Encoding') is not None or len(self.headers.get_all('Content-Length', [])) > 1:
                    raise ValueError('Unsupported request framing')
                if route.path in {'/api/telemetry/view/connect', '/api/telemetry/view/capture'}:
                    if self.headers.get('Content-Length', '0') != '0':
                        raise ValueError('Telemetry view actions take no body')
                    if route.path == '/api/telemetry/view/connect':
                        from workbench_telemetry import telemetry_connect_route
                        subscription = telemetry_connect_route('/connect?' + route.query)
                    else:
                        from workbench_telemetry import telemetry_capture_enabled
                        enabled = telemetry_capture_enabled('/capture?' + route.query)
                        subscription = f'/capture?enabled={str(enabled).lower()}'
                    code, content_type, body = telemetry.request(subscription, 'POST')
                    self.respond(code, body.decode('utf-8'), content_type.split(';')[0])
                    return
                size = int(self.headers.get('Content-Length', '0'))
                limit = ((MAX_BYTES + 2) // 3 * 4 + 1024) if route.path == '/api/battle' else 4 * 1024 * 1024 if self.path == '/api/lan' else 65536
                if not 0 < size <= limit:
                    raise ValueError('Invalid request size')
                body = self.rfile.read(size)
                if len(body) != size:
                    raise ValueError('Incomplete request body')
                data = json.loads(body)
                if app.offline_smoke and route.path == '/api/telemetry':
                    if not isinstance(data, dict) or data.get('operation') not in ('start', 'stop', 'disconnect'):
                        raise RuntimeError('Offline smoke mode permits only local telemetry view lifecycle')
                if route.path == '/api/battle':
                    self.respond(200, battle.perform(data))
                elif self.path == '/api/lan':
                    if not isinstance(data, dict):
                        raise ValueError('Invalid LAN request')
                    operation = data.get('operation')
                    if operation == 'receive-logs':
                        enabled = data.get('enabled')
                        if type(enabled) is not bool:
                            raise ValueError('Choose whether to receive game logs')
                        if enabled and not app.log_client.connected:
                            from workbench_broker import BrokerClient
                            state = BrokerClient().request('/api/workbench/state')
                            if not state.get('connected'):
                                raise RuntimeError('Connect the Switch explicitly before receiving game logs')
                            app.log_client.perform('connect', host=state['target'], port=4244, attach_only=True)
                        live_logs.configure(enabled)
                        if not enabled:
                            app.log_client.disconnect()
                        self.respond(200, live_logs.snapshot())
                        return
                    if operation == 'connect':
                        app.lan.disconnect()
                        app.configure_lan_editor(data.get('host'), data.get('port'))
                    arguments = {key: data[key] for key in ('host', 'port', 'transport', 'token', 'text', 'confirmed') if key in data}
                    self.respond(200, app.lan.perform(operation, **arguments))
                elif self.path == '/api/benchmark':
                    if not isinstance(data, dict):
                        raise ValueError('Invalid benchmark request')
                    if data.get('operation') == 'start':
                        self.respond(200, benchmark.start(data.get('host'), data.get('port', 4244), data.get('rate', 1000)))
                    elif data.get('operation') == 'stop':
                        self.respond(200, benchmark.stop())
                    else:
                        raise ValueError('Unknown benchmark operation')
                elif self.path == '/api/telemetry':
                    if not isinstance(data, dict):
                        raise ValueError('Invalid telemetry request')
                    if data.get('operation') == 'start':
                        self.respond(200, telemetry.start())
                    elif data.get('operation') == 'stop':
                        self.respond(200, telemetry.stop())
                    elif data.get('operation') == 'disconnect':
                        benchmark.stop()
                        telemetry.stop()
                        app.lan.disconnect()
                        app.log_client.disconnect()
                        live_logs.configure(False)
                        from workbench_local_broker import shared_broker
                        shared_broker().disconnect()
                        telemetry.status = 'All streams disconnected · UDP socket closed'
                        self.respond(200, telemetry.snapshot())
                    else:
                        raise ValueError('Unknown telemetry operation')
                elif self.path == '/api/run':
                    controller.start(data)
                    self.respond(202, {'started': True})
                elif self.path == '/api/close':
                    if controller.snapshot()['busy']:
                        raise RuntimeError('Wait for the current operation before closing')
                    app.lan.disconnect()
                    app.log_client.disconnect()
                    self.respond(200, {'closed': True})
                    threading.Thread(target=self.server.shutdown, daemon=True).start()
                else:
                    self.respond(404, {'error': 'Not found'})
            except (ValueError, RuntimeError, OSError, RecursionError) as error:
                if app.offline_smoke:
                    known_paths = {'/api/run', '/api/lan', '/api/benchmark', '/api/telemetry',
                                   '/api/telemetry/view/connect', '/api/telemetry/view/capture', '/api/close'}
                    path = urlsplit(self.path).path
                    with rejection_lock:
                        smoke_rejections.append({'method': 'POST',
                                                 'path': path if path in known_paths else 'other',
                                                 'source': 'loopback', 'time': time.monotonic()})
                        del smoke_rejections[:-32]
                if self.path == '/api/lan' and not (isinstance(data, dict) and data.get('operation') == 'receive-logs'):
                    app.lan.disconnect()
                self.respond(400, {'error': str(error)})

    with ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server:
        server.daemon_threads = True
        url = f'http://127.0.0.1:{server.server_port}/'
        print('Workbench GUI:', url, flush=True)
        print('Keep this terminal open. Use Close workbench in the window to exit.', flush=True)
        try:
            live_logs.thread.start()
            webbrowser.open(url)
            idle_watcher = threading.Thread(
                target=stop_when_ui_disconnected,
                args=(server, controller, app, last_activity), daemon=True)
            idle_watcher.start()
            server.serve_forever(poll_interval=0.3)
        except KeyboardInterrupt:
            print('\nClosing after any active operation finishes; transfers are not interrupted.', flush=True)
        finally:
            benchmark.stop()
            telemetry.stop()
            app.lan.disconnect()
            app.log_client.disconnect()
            from workbench_local_broker import shutdown
            shutdown()
            live_logs.stop()
            if controller.thread:
                controller.thread.join()
