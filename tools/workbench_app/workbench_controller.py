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
import upload_switch
import workbench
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
                                    if k in {'version', 'build', 'target', 'source', 'destination', 'fighter'}},
                        'receipt': {'verified_deployment': row.get('receipt', {}).get('verified_deployment', False)}}
            shipped = {}
            for row in self.rows:
                if row.get('action') == 'upload' and row.get('status') == 'success' and row.get('receipt', {}).get('verified_deployment'):
                    target = row.get('details', {}).get('target')
                    if isinstance(target, str) and target in {'switch1', 'switch2'}:
                        shipped[target] = compact(row)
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
            if data['action'] == 'breakdown-preview':
                self.breakdown = self.breakdown_id = self.breakdown_preview = None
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
        return transfer.Endpoint(kind, str(path or '').strip() or transfer.ACTIVE, self.app.port(kind), self.app.host(kind))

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
            if any(key.startswith('diagnostic_') for key in data):
                raise ValueError('Retired diagnostic stages are unsupported; use diagnostic boolean')
            diagnostic = data.get('diagnostic', False)
            label, feature = upload_switch.tool_paths.release_mode(diagnostic=diagnostic)
            mode = {'diagnostic': True} if diagnostic else {}
            backup = data.get('backup', True)
            if type(backup) is not bool:
                raise ValueError('Backup must be a boolean')
            if not backup:
                mode['backup'] = False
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
                self.app.build_release(cache, **mode)
                if version() != release:
                    raise RuntimeError('Source version changed during build; upload cancelled')
            if action in {'ship', 'upload', 'verify'}:
                for host, name in targets:
                    self.app.run('upload-preview', helper('upload_switch.py', host, '-v', release,
                        '--port', self.app.port(name), '--dry-run',
                        *(['--' + feature] if feature else [])),
                        {'version': release, 'build': label, 'target': name, 'host': host})
                config_parts = [part for part in ('fighters', 'config')
                                if action != 'verify' and data.get('replace_' + part) is True]
                if not self.app.upload_release(release, targets, verify=action == 'verify', **mode,
                                               **({'config_parts': config_parts} if config_parts else {})):
                    raise RuntimeError('Some Switches failed; inspect individual upload results')
            return {'version': release, 'build': label, 'targets': [name for _, name in targets]}
        if action == 'validate':
            path = Path(data.get('file', '')).expanduser().resolve()
            self.app.preferences['sequences'] = str(path)
            self.app.save_preferences()
            return self.app.run('validate', helper('sequence_validation.py', path), {'file': str(path)})
        if action == 'preview':
            source = self.endpoint(data.get('source'), data.get('source_file'))
            target = data.get('destination')
            if target == 'both' and source.kind != 'local':
                raise ValueError('Choose Computer as the source when syncing both Switches')
            destinations = [self.endpoint(name, data.get('destination_file'))
                            for name in (('switch1', 'switch2') if target == 'both' else (target,))]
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
                raise ValueError('Close Smash on involved Switches and open FTP first')
            if self.preview:
                for pair in plan.plans if isinstance(plan, transfer.SwitchPair) else [plan]:
                    for endpoint in (pair.source, pair.destination):
                        if endpoint.kind != 'local' and self.endpoint(endpoint.kind, endpoint.path) != endpoint:
                            raise ValueError('Switch connection changed. Preview the transfer again.')
            self.plan = self.plan_id = self.preview = None
            return self.app.history.perform('sequence-transfer', plan.details(),
                lambda: transfer.commit(plan, self.app.history.directory / 'sequence-backups'))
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
                or name == 'build.py' and any(
                    len(a) > 1 and a.startswith('-') and any(flag.startswith(a) for flag in ('--upload', '-upload'))
                    for a in args))
            # --import-file rewrites the repository fighter sources, so it is confirmed too.
            imports = not readonly and name == 'sequence_sources.py' and any(
                a.startswith('--') and len(a.split('=', 1)[0]) > 2
                and '--import-file'.startswith(a.split('=', 1)[0]) for a in args)
            sequence_write = (writes and name == 'sync_sequences.py') or imports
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
            if data.get('load_id', self.editor.load_id) != self.editor.load_id:
                raise ValueError('The loaded file changed. Reload the fighter.')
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
            if endpoint.kind != 'local' and self.endpoint(endpoint.kind, endpoint.path) != endpoint:
                raise ValueError('Switch connection changed. Reload the fighter before saving.')
            if not self.editor.preview:
                raise ValueError('Preview the fighter edit before confirming')
            details = {'destination': self.editor.destination.label(),
                       'fighter': self.editor.preview['fighter'],
                       'sha256': self.editor.preview['sha256']}
            return self.app.history.perform('fighter-save', details, lambda: self.editor.commit(
                data.get('plan_id'), confirmed=data.get('confirmed') is True, ready=data.get('ready') is True))
        raise ValueError('Unknown editor action')


