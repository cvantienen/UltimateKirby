"""Background operation controller and immutable preview/confirmation state."""
from __future__ import annotations

import contextlib
import io
import secrets
import shlex
import threading
from pathlib import Path

import fighter_editor
import sequence_sources as sources
import sequence_transfer as transfer
import tool_paths
import switch_mcp
from workbench import HELPERS, helper, version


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


def compact_history_row(row):
    return {**{k: row.get(k) for k in ('id', 'action', 'status', 'time', 'log')},
            'details': {k: v for k, v in row.get('details', {}).items()
                        if k in {'version', 'build', 'target', 'source', 'destination', 'fighter'}},
            'receipt': {'verified_deployment': row.get('receipt', {}).get('verified_deployment', False)}}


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
        self.result_id = None
        self.action = None

    def _recent_history(self):
        return [compact_history_row(row) for row in self.rows[-30:]]

    def recent_history(self):
        with self.lock:
            return self._recent_history()

    def snapshot(self):
        with self.lock:
            shipped = {}
            for row in self.rows:
                if row.get('action') == 'upload' and row.get('status') == 'success' and row.get('receipt', {}).get('verified_deployment'):
                    target = row.get('details', {}).get('target')
                    if isinstance(target, str):
                        shipped[target] = compact_history_row(row)
            return {"servers": self.app.servers.status.copy(), "busy": self.busy, "status": self.status, "output": self.output.value(),
                    "result": self.result, "result_id": self.result_id, "action": self.action,
                    "preview": self.preview, "plan_id": self.plan_id,
                    "editor": self.editor.metadata(), "editor_fighter": self.editor_fighter,
                    "lan_editor": self.app.lan_editor_state(),
                    "history": self._recent_history(), "shipped": shipped}

    def start(self, data):
        if self.app.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks workbench operations')
        if not isinstance(data, dict) or not isinstance(data.get('action'), str) or data['action'] not in {
            'ship', 'build', 'upload', 'verify', 'validate', 'preview', 'commit', 'helper',
            'editor-load', 'editor-fighter', 'editor-preview', 'editor-commit', 'editor-discard'}:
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
        return transfer.Endpoint(kind, str(path or '').strip() or transfer.ACTIVE, self.app.servers.get(kind))

    def perform(self, data):
        with switch_mcp.confirm_game_closed(data.get('ready')):
            return self._perform(data)

    def _perform(self, data):
        if self.app.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks workbench operations')
        action = data['action']
        if action.startswith('lan-editor-'):
            raise ValueError('Use the dedicated LAN request endpoint')
        if action in {'ship', 'upload'} and data.get('ready') is not True:
            raise ValueError('Close Smash on the selected Switches. Then check the ready box')
        updated = dict(self.app.preferences)
        cache = str(data.get('cargo_home', self.app.preferences.get('cargo_home', ''))).strip()
        updated['cargo_home'] = cache
        previous = self.app.preferences
        self.app.preferences = updated
        try:
            self.app.save_preferences()
        except OSError:
            self.app.preferences = previous
            raise
        if action in {'ship', 'build', 'upload', 'verify'}:
            if any(key.startswith('diagnostic') for key in data):
                raise ValueError('Only the standard two-plugin release is supported')
            label = 'Standard'
            mode = {}
            backup = data.get('backup', True)
            if type(backup) is not bool:
                raise ValueError('Backup must be a boolean')
            if not backup:
                mode['backup'] = False
            release = tool_paths.release_version(str(data.get('version', '')).strip())
            target = data.get('target', 'all')
            targets = []
            direct_ftp = None
            if action != 'build':
                if target == 'direct':
                    import ftp_device
                    host, port = data.get('ftp_host'), data.get('ftp_port', 5000)
                    name = f"ftp-{str(host).replace('.', '-')}-{port}"
                    direct_ftp = ftp_device.FTPDevice(name, {'host': host, 'port': port})
                    targets = [name]
                    self.app.preferences.update(ftp_host=host, ftp_port=port)
                else:
                    targets = self.app.targets(target)
                self.app.preferences['gui_target'] = target
                self.app.save_preferences()
            if action in {'ship', 'build'}:
                if version() != release:
                    raise ValueError('Choose the current project version; builds do not change versions')
                self.app.build_release(cache, **mode)
                if version() != release:
                    raise RuntimeError('Source version changed during build; upload cancelled')
            if action in {'ship', 'upload', 'verify'}:
                config_parts = [part for part in ('fighters', 'config')
                                if action != 'verify' and data.get('replace_' + part) is True]
                if direct_ftp:
                    mode['direct_ftp'] = direct_ftp
                if config_parts:
                    mode['config_parts'] = config_parts
                try:
                    if not self.app.upload_release(release, targets, verify=action == 'verify', **mode):
                        raise RuntimeError('Some Switches failed; inspect individual upload results')
                finally:
                    if direct_ftp:
                        direct_ftp.close()
            return {'version': release, 'build': label, 'targets': targets}
        if action == 'validate':
            path = Path(data.get('file', '')).expanduser().resolve()
            self.app.preferences['sequences'] = str(path)
            self.app.save_preferences()
            return self.app.run('validate', helper('sequence_validation.py', path), {'file': str(path)})
        if action == 'preview':
            source = self.endpoint(data.get('source'), data.get('source_file'))
            target = data.get('destination')
            if target == 'both' and source.kind != 'local':
                raise ValueError('Choose Computer as the source when syncing to All MCP servers')
            destinations = [self.endpoint(name, data.get('destination_file'))
                            for name in (self.app.targets() if target == 'both' else (target,))]
            fighter = str(data.get('fighter', '')).strip() or None
            scope = data.get('scope', 'fighter' if fighter else 'all')
            if scope == 'all' and not transfer.folder(source) and 'scope' in data:
                raise ValueError('Select a configuration folder for a full sync')
            if scope not in ('all', 'fighters', 'config', 'fighter') or (scope == 'fighter') != bool(fighter):
                raise ValueError('Choose a transfer scope and specify an ID only for a single fighter')
            parts = (scope,) if scope in ('fighters', 'config') else None
            def prepare():
                plans = transfer.prepare_many(source, destinations, fighter, parts=parts)
                self.plan = plans[0] if len(plans) == 1 else transfer.SwitchPair(plans)
                return self.plan.details()
            details = self.app.history.perform('sequence-preview', {
                'source': source.label(), 'destination': [d.label() for d in destinations], 'scope': scope,
                'fighter': fighter}, prepare)
            form = {k: data.get(k, '') for k in ('source', 'destination', 'source_file', 'destination_file', 'fighter')}
            form['scope'] = scope
            for key, value in form.items():
                self.app.preferences['gui_' + key] = value
            self.app.save_preferences()
            self.plan_id = secrets.token_hex(16)
            self.preview = {**details, 'description': self.plan.description,
                            'requires_ready': source.kind != 'local' or target != 'local', 'form': form}
            return self.preview
        if action == 'commit':
            if not self.plan or data.get('plan_id') != self.plan_id or data.get('confirmed') is not True:
                raise ValueError('Preview the transfer and confirm its replacement first')
            plan = self.plan
            if (isinstance(plan, transfer.SwitchPair) or plan.source.kind != 'local' or plan.destination.kind != 'local') and data.get('ready') is not True:
                raise ValueError('Close Smash on involved Switches first')
            if self.preview:
                for pair in plan.plans if isinstance(plan, transfer.SwitchPair) else [plan]:
                    for endpoint in (pair.source, pair.destination):
                        if endpoint.kind not in ('local', 'live') and self.endpoint(endpoint.kind, endpoint.path) != endpoint:
                            raise ValueError('Switch connection changed. Preview the transfer again.')
            self.plan = self.plan_id = self.preview = None
            return self.app.history.perform('sequence-transfer', plan.details(),
                lambda: transfer.commit(plan))
        if action.startswith('editor-'):
            return self.edit(action, data)
        if action == 'helper':
            name = data.get('helper')
            if name not in HELPERS:
                raise ValueError('Unknown original helper')
            args = shlex.split(str(data.get('arguments', '--help')))
            return self.app.run('advanced', helper(name, *args), {'helper': name})
        raise ValueError('Unknown action')

    def edit(self, action, data):
        """Single-fighter editing against one immutable snapshot of the chosen file."""
        if action == 'editor-discard':
            if data.get('load_id', self.editor.load_id) != self.editor.load_id:
                raise ValueError('The loaded file changed. Reload the fighter.')
            self.editor.discard()
            self.editor_fighter = None
            print('Pending fighter edit discarded; the loaded file is unchanged.')
            return {'discarded': True}
        if action == 'editor-load':
            if data.get('editor_endpoint') == 'live':
                endpoint = self.app.lan.endpoint(data.get('editor_file'), data.get('live_session'))
            else:
                endpoint = self.endpoint(data.get('editor_endpoint'), data.get('editor_file'))
            for key in ('editor_endpoint', 'editor_file'):
                self.app.preferences['gui_' + key] = data.get(key, '')
            self.app.save_preferences()
            self.editor_fighter = None
            metadata = self.app.history.perform('fighter-load', {'source': endpoint.label()},
                                                lambda: self.editor.load(endpoint))
            print(f"Loaded {metadata['bytes']} bytes from {metadata['source']}; "
                  f"{len(metadata['fighters'])} fighters available to edit.")
            metadata = {**metadata, **self.editor.controls, 'templates': sources.local_templates()}
            if len(metadata['fighters']) == 1:
                metadata['draft'] = self.editor.get(metadata['fighters'][0], metadata['load_id'])['text']
            return metadata
        if self.editor.original is None:
            raise ValueError('Load a sequence file into the editor first')
        load_id = self.editor.load_id
        if data.get('load_id', load_id) != load_id:
            raise ValueError('The loaded file changed. Read the fighter file again before editing.')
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
            endpoint = self.editor.destination
            if endpoint.kind not in ('local', 'live') and self.endpoint(endpoint.kind, endpoint.path) != endpoint:
                raise ValueError('Switch connection changed. Reload the fighter before saving.')
            if not self.editor.preview:
                raise ValueError('Preview the fighter edit before confirming')
            details = {'destination': self.editor.destination.label(),
                       'fighter': self.editor.preview['fighter'],
                       'sha256': self.editor.preview['sha256']}
            return self.app.history.perform('fighter-save', details, lambda: self.editor.commit(
                data.get('plan_id'), confirmed=data.get('confirmed') is True, ready=data.get('ready') is True))
        raise ValueError('Unknown editor action')


