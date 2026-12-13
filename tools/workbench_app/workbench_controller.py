"""Background operation controller and immutable preview/confirmation state."""
from __future__ import annotations

import contextlib
import io
import os
import re
import secrets
import shlex
import stat
import tempfile
import threading
from pathlib import Path

import fighter_editor
import sequence_sources as sources
import sequence_transfer as transfer
import upload_switch
import workbench
from tool_paths import tomllib
from workbench import HELPERS, helper, version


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
            if any(key.startswith('diagnostic_') for key in data):
                raise ValueError('Retired diagnostic stages are unsupported; use diagnostic boolean')
            diagnostic = data.get('diagnostic', False)
            label, feature = upload_switch.tool_paths.release_mode(diagnostic=diagnostic)
            mode = {'diagnostic': True} if diagnostic else {}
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
                config_parts = [part for part in ('fighters', 'config', 'menu')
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
                or name == 'build.py' and any(
                    len(a) > 1 and a.startswith('-') and any(flag.startswith(a) for flag in ('--upload', '-upload'))
                    for a in args))
            # --import-file rewrites the repository fighter sources, so it is confirmed too.
            imports = not readonly and name == 'sequence_sources.py' and any(
                a.startswith('--') and len(a.split('=', 1)[0]) > 2
                and '--import-file'.startswith(a.split('=', 1)[0]) for a in args)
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


