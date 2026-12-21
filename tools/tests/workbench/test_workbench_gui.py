"""GUI safety checks with fake builds/uploads and temporary local files only."""
import contextlib
import io
import json
import http.client
import queue
import re
import threading
from urllib.parse import urlsplit
import shutil
import socket
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import workbench
import sequence_sources as sources
import workbench_gui as gui
import workbench_controller as controller_module
from workbench_history import History


class BattleAssetTests(unittest.TestCase):
    def test_fighter_catalog_matches_manifest_and_allows_local_overrides(self):
        root = Path(__file__).resolve().parents[2]
        manifest = json.loads(gui.battle_definition(root, 'manifest.json'))
        for entry in manifest['fighters']:
            self.assertEqual(gui.battle_definition(root, entry['path'])['kind'], entry['kind'])
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            override = root / 'workbench_ui/battle_assets/fighters/example.json'
            override.parent.mkdir(parents=True)
            override.write_text('{"kind": 123}')
            self.assertEqual(json.loads(gui.battle_definition(root, 'fighters/example.json')), {'kind': 123})
            with self.assertRaises(ValueError):
                gui.battle_definition(root, 'fighters/../manifest.json')


    def test_catalog_maps_existing_portraits_and_serves_only_confined_pngs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            assets = root / 'workbench_ui/smash-ultimate-assets'
            (assets / 'portraits/full').mkdir(parents=True)
            (assets / 'stages').mkdir()
            portrait = assets / 'portraits/full/kirby.png'
            portrait.write_bytes(b'png')
            (assets / 'stages/BattlefieldIconSSBU.png').write_bytes(b'png')
            constants = root / 'data/fighter_kinds.tsv'
            constants.parent.mkdir()
            constants.write_text('kind\tid\nKIRBY\t0x06\nMARIO\t0x00\n')
            catalog = gui.battle_asset_catalog(root, root)
            self.assertEqual(catalog['fighters'][0]['kind'], 6)
            self.assertEqual(len(catalog['fighters']), 1)
            self.assertEqual(catalog['stages'][0]['name'], 'Battlefield')
            self.assertEqual(gui.battle_asset_file(root, '/ui/smash-ultimate-assets/portraits/full/kirby.png'), portrait.resolve())
            for route in ['/ui/smash-ultimate-assets/../secret.png', '/ui/smash-ultimate-assets/stages/missing.png', '/ui/other.png']:
                with self.assertRaises(ValueError):
                    gui.battle_asset_file(root, route)


class GuiTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=Path.cwd())
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        source = self.root / 'configs.toml'
        source.write_bytes(b'[settings]\nenabled=true\n')
        (self.root / 'fighters').mkdir()
        for name, value in [('SOURCE', source)]:
            mocked = patch.object(sources, name, value)
            mocked.start()
            self.addCleanup(mocked.stop)
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.gui = gui.Controller(self.app)


    def test_loopback_routes_preserve_auth_and_remove_monitor_without_device_calls(self):
        try:
            with socket.socket() as probe:
                probe.bind(("127.0.0.1", 0))
        except PermissionError as error:
            self.skipTest(f"Local TCP listener unavailable ({error})")
        self.app.offline_smoke = True
        self.app.preferences.update(gui_source_file=str(self.root / 'saved-configs.toml'))
        urls = queue.Queue()
        failures = []
        from workbench_local_broker import LocalBroker
        broker = LocalBroker(
            route_check=lambda host: self.fail('No device route checks'),
            socket_factory=lambda *args: self.fail('No device sockets'))
        def serve():
            try:
                gui.launch(self.app)
            except BaseException as error:
                failures.append(error)
        with patch.object(gui.webbrowser, 'open', side_effect=urls.put), \
             patch.object(gui, 'version', return_value='1.2.3'), \
             patch('workbench_local_broker._SHARED', broker), \
             contextlib.redirect_stdout(io.StringIO()):
            thread = threading.Thread(target=serve)
            thread.start()
            address = urlsplit(urls.get(timeout=3))
            def request(method, path, data=None, token=None, origin=None):
                with contextlib.closing(http.client.HTTPConnection(address.hostname, address.port, timeout=3)) as connection:
                    headers = {} if token is None else {'X-Workbench-Token': token}
                    if origin:
                        headers['Origin'] = origin
                    connection.request(method, path, None if data is None else json.dumps(data), headers)
                    response = connection.getresponse()
                    return response.status, response.read().decode(), dict(response.getheaders())
            try:
                code, html, headers = request('GET', '/')
                self.assertEqual(code, 200)
                token = json.loads(re.search(r'const TOKEN\s*=\s*("[0-9a-f]+")', html)[1])
                initial = json.loads(re.search(r'INITIAL\s*=\s*(\{[^\n]+\})', html)[1])
                self.assertEqual(initial['source_file'], str(self.root / 'saved-configs.toml'))
                self.assertEqual(initial['destination_file'], '/ultimate/kirby_assist')
                self.assertIn('cdn.jsdelivr.net', headers['Content-Security-Policy'])
                self.assertEqual(request('GET', '/ui/operations.js')[0], 200)
                self.assertEqual(request('GET', '/ui/sequences.js')[0], 200)
                self.assertEqual(request('GET', '/battle/')[0], 200)
                for module in ('assets', 'animation', 'fighters', 'stages', 'objects', 'effects'):
                    self.assertEqual(request('GET', f'/ui/battle_{module}.js')[0], 200)
                code, manifest, headers = request('GET', '/ui/battle_assets/manifest.json')
                self.assertEqual(code, 200)
                self.assertIn('application/json', headers['Content-Type'])
                definition = json.loads(request('GET', '/ui/battle_assets/fighters/kirby.json')[1])
                self.assertEqual(definition['kind'], 6)
                self.assertTrue(any(entry['path'] == 'fighters/kirby.json' for entry in json.loads(manifest)['fighters']))
                for invalid in ('../battle.js', 'fighters/missing.json', 'fighters/kirby.js', 'fighters/sub/kirby.json'):
                    self.assertEqual(request('GET', '/ui/battle_assets/' + invalid)[0], 404)
                self.assertEqual(request('GET', '/api/state')[0], 403)
                self.assertEqual(request('GET', '/api/state', token=token, origin='https://example.com')[0], 403)
                state = json.loads(request('GET', '/api/state', token=token)[1])
                self.assertNotIn('telemetry', state)
                for path in ('/telemetry/', '/api/raw', '/api/live-logs', '/api/telemetry/view/state'):
                    self.assertEqual(request('GET', path, token=token)[0], 404)
                for path, data in (('/api/run', {'action': 'build'}), ('/api/lan', {'operation': 'connect'})):
                    self.assertEqual(request('POST', path, data, token)[0], 400)
                self.assertEqual(request('GET', '/api/battle/library', token=token)[0], 200)
            finally:
                request('POST', '/api/close', {}, token)
                thread.join(timeout=3)
            self.assertFalse(thread.is_alive())
            self.assertEqual(failures, [])
            self.assertFalse(broker.state()['connected'])

    def test_offline_smoke_direct_controller_and_lan_guards(self):
        app = workbench.Workbench(History(self.root / 'offline'), offline_smoke=True)
        controller = gui.Controller(app)
        with patch.object(app, 'execute') as execute:
            for action in ('ship', 'build', 'upload', 'verify', 'helper', 'preview', 'editor-load'):
                with self.subTest(action=action), self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
                    controller.start({'action': action})
                with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
                    controller.perform({'action': action})
            execute.assert_not_called()
        with patch('workbench.command') as command, patch('workbench.BrokerEditorPeer') as peer:
            with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
                app.execute(['python', 'upload_switch.py'])
            for client in (app.lan,):
                for operation in ('connect', 'load', 'save', 'logs'):
                    with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
                        client.perform(operation)
            command.assert_not_called()
            peer.assert_not_called()

    def test_connection_settings_can_be_started_via_http_controller(self):
        with patch.object(self.gui, 'perform', return_value={'saved': True}) as perform:
            self.gui.start({'action': 'connection-settings'})
            self.gui.thread.join(timeout=2)
        perform.assert_called_once_with({'action': 'connection-settings'})
        self.assertEqual(self.gui.snapshot()['result'], {'saved': True})
        self.assertFalse(self.gui.snapshot()['busy'])

    def test_helper_mode_flags_cannot_bypass_confirmation(self):
        with patch.object(self.app, 'run') as run:
            for args in ('--verify-only --import-file draft.txt', '--dry-run --import-file draft.txt',
                         '--check --import-file=draft.txt', '--help --import-file=draft.txt'):
                with self.subTest(args=args), self.assertRaisesRegex(ValueError, 'Confirm'):
                    self.gui.perform({'action': 'helper', 'helper': 'sequence_sources.py', 'arguments': args})
            with self.assertRaisesRegex(ValueError, 'Close Smash'):
                self.gui.perform({'action': 'helper', 'helper': 'upload_switch.py', 'arguments': '--check'})
            run.assert_not_called()
            self.gui.perform({'action': 'helper', 'helper': 'upload_switch.py', 'arguments': '--help'})
            run.assert_called_once()

    def test_abbreviated_writing_helper_flags_require_confirmation(self):
        with patch.object(self.app, 'run') as run:
            for flag in ('--u', '--upl', '-u', '-upl'):
                with self.subTest(flag=flag), self.assertRaisesRegex(ValueError, 'Close Smash'):
                    self.gui.perform({'action': 'helper', 'helper': 'build.py', 'arguments': flag})
            for flag in ('--i draft.txt', '--import draft.txt', '--import-f=draft.txt'):
                with self.subTest(flag=flag), self.assertRaisesRegex(ValueError, 'Confirm sequence'):
                    self.gui.perform({'action': 'helper', 'helper': 'sequence_sources.py', 'arguments': flag})
            run.assert_not_called()
            self.gui.perform({'action': 'helper', 'helper': 'build.py', 'arguments': '--u', 'ready': True})
            self.gui.perform({'action': 'helper', 'helper': 'sequence_sources.py',
                              'arguments': '--import=draft.txt', 'confirmed': True})
            self.assertEqual(run.call_count, 2)

    @unittest.skipUnless(shutil.which('node'), 'Node required for browser JavaScript regression')
    def test_browser_helper_import_confirmation_and_endpoint_defaults(self):
        script = r'''
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const code = fs.readFileSync('tools/workbench_ui/operations.js', 'utf8');
const inputs = Object.fromEntries(['helper', 'arguments', 'source', 'sourceFile', 'destination', 'destinationFile']
  .map(id => [id, {value: '', addEventListener(event, fn) { this[event] = fn; }}]));
let accepted = false, prompts = 0, calls = [], invalidations = 0;
const context = {$: id => inputs[id], INITIAL: {file: '/repo/configs.toml'},
  confirm: () => { prompts++; return accepted; },
  run: (...args) => calls.push(args), invalidate: () => invalidations++};
vm.createContext(context);
vm.runInContext(code.slice(code.indexOf('function runHelper()'), code.indexOf('function editorSettings()')), context);
inputs.helper.value = 'sequence_sources.py';
for (const args of ['--import-file draft.txt', '--import=draft.txt', '"--import-file" draft.txt']) {
  inputs.arguments.value = args;
  context.runHelper();
}
assert.equal(prompts, 3); assert.equal(calls.length, 0);
accepted = true; context.runHelper();
assert.equal(calls[0][1].confirmed, true);
inputs.arguments.value = '--check'; context.runHelper();
assert.equal(prompts, 4); assert.equal(calls[1][1].confirmed, false);
vm.runInContext(code.slice(code.indexOf('for (const [endpoint, file]'), code.indexOf('function previewTransfer()')), context);
inputs.destination.value = 'switch2'; inputs.destination.change();
assert.equal(inputs.destinationFile.value, '/ultimate/kirby_assist');
inputs.source.value = 'local'; inputs.source.change();
assert.equal(inputs.sourceFile.value, '/repo/configs.toml'); assert.equal(invalidations, 2);
'''
        subprocess.run(['node', '-e', script], check=True, capture_output=True, text=True)

    @unittest.skipUnless(shutil.which('node'), 'Node required for browser JavaScript regression')
    def test_browser_stage_selection_and_upload_confirmation(self):
        script = r'''
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const code = fs.readFileSync('tools/workbench_ui/operations.js', 'utf8');
const inputs = new Map();
const input = id => { if (!inputs.has(id)) inputs.set(id, {value: '', checked: false, addEventListener() {}}); return inputs.get(id); };
let prompt = '';
const context = {$: input, offlineSmoke: false, busy: false, runPending: false, lanBusy: false,
  showError: () => {}, confirm: text => {prompt = text; return false;}};
vm.createContext(context);
vm.runInContext(code.slice(code.indexOf('function settings()'), code.indexOf('function operationControls()')), context);
vm.runInContext(code.slice(code.indexOf('async function run('), code.indexOf('function runHelper()')), context);
input('ready').checked = true;
(async () => {
  for (const [stage, label] of [['standard', 'Standard'], ['diagnostic', 'Diagnostic (Standard runtime with Skyline logging']]) {
    input('diagnosticStage').value = stage;
    const settings = context.settings();
    assert.equal(settings.diagnostic, stage === 'diagnostic');
    input('createBackup').checked = true;
    assert.equal(context.settings().backup, true);
    input('createBackup').checked = false;
    assert.equal(context.settings().backup, false);
    assert.deepEqual(Object.keys(settings).filter(key => key.startsWith('diagnostic')), ['diagnostic']);
    await context.run('upload');
    assert.ok(prompt.includes(label), prompt);
    if (stage === 'diagnostic') {
      assert.ok(prompt.includes('Standard runtime with Skyline logging'));
      assert.ok(!prompt.includes('all default off'));
    }
  }
  for (const stage of ['config-only', 'retained-live', 'no-startup', 'unexpected']) {
    input('diagnosticStage').value = stage;
    assert.throws(() => context.settings(), /Choose Standard or Diagnostic/);
  }
  const html = fs.readFileSync('tools/workbench_ui/index.html', 'utf8');
  assert.ok(html.includes('<option value="standard" selected>'));
  const select = html.split(/<select id="diagnosticStage"[^>]*>/)[1].split('</select>')[0];
  assert.deepEqual([...select.matchAll(/value="([^"]+)"/g)].map(match => match[1]), ['standard', 'diagnostic']);
})().catch(error => { console.error(error); process.exitCode = 1; });
'''
        subprocess.run(['node', '-e', script], check=True, capture_output=True, text=True)

    def test_failed_breakdown_preview_cannot_restore_previous_confirmation(self):
        self.gui.breakdown = {'old': True}
        self.gui.breakdown_id = 'old'
        self.gui.breakdown_preview = {'form': {}}
        with patch.object(self.gui, 'perform', side_effect=RuntimeError('preview failed')):
            self.gui.start({'action': 'breakdown-preview'})
            self.gui.thread.join(timeout=2)
        self.assertIsNone(self.gui.breakdown)
        self.assertIsNone(self.gui.breakdown_id)
        self.assertIsNone(self.gui.snapshot()['breakdown'])

    def test_diagnostic_history_survives_compaction_and_missing_target(self):
        record = {'id': 'diagnostic', 'action': 'upload', 'status': 'success',
                  'details': {'version': '2.2.5', 'build': 'Diagnostic', 'target': 'switch2'},
                  'receipt': {'verified_deployment': True}}
        self.gui.rows = [record, {**record, 'id': 'missing-target', 'details': {}},
                         {**record, 'id': 'invalid-target', 'details': {'target': {}}}]
        state = self.gui.snapshot()
        self.assertEqual(state['history'][0]['details']['build'], 'Diagnostic')
        self.assertEqual(state['shipped']['switch2']['details']['build'], 'Diagnostic')
        self.assertEqual(list(state['shipped']), ['switch2'])

    def test_config_only_history_survives_compaction_and_missing_target(self):
        record = {'id': 'diagnostic', 'action': 'upload', 'status': 'success',
                  'details': {'version': '2.2.5', 'build': 'DiagnosticConfig', 'target': 'switch2'},
                  'receipt': {'verified_deployment': True}}
        self.gui.rows = [record, {**record, 'id': 'missing-target', 'details': {}},
                         {**record, 'id': 'invalid-target', 'details': {'target': {}}}]
        state = self.gui.snapshot()
        self.assertEqual(state['history'][0]['details']['build'], 'DiagnosticConfig')
        self.assertEqual(state['shipped']['switch2']['details']['build'], 'DiagnosticConfig')
        self.assertEqual(list(state['shipped']), ['switch2'])

    def test_passive_hook_history_survives_compaction_and_missing_target(self):
        record = {'id': 'diagnostic', 'action': 'upload', 'status': 'success',
                  'details': {'version': '2.2.5', 'build': 'DiagnosticHook', 'target': 'switch2'},
                  'receipt': {'verified_deployment': True}}
        self.gui.rows = [record, {**record, 'id': 'missing-target', 'details': {}},
                         {**record, 'id': 'invalid-target', 'details': {'target': {}}}]
        state = self.gui.snapshot()
        self.assertEqual(state['history'][0]['details']['build'], 'DiagnosticHook')
        self.assertEqual(state['shipped']['switch2']['details']['build'], 'DiagnosticHook')
        self.assertEqual(list(state['shipped']), ['switch2'])

    def test_connection_settings_are_lan_only_atomic_and_do_not_connect(self):
        settings = {'action': 'connection-settings', 'switch1_host': '10.0.0.1',
                    'switch2_host': '10.0.0.2', 'switch1_port': 5000, 'switch2_port': 6000}
        with patch.object(self.app.lan, 'perform', side_effect=AssertionError('No connection')):
            self.assertEqual(self.gui.perform(settings), {'saved': True})
        previous = dict(self.app.preferences)
        for host in ['8.8.8.8', '127.0.0.1', '169.254.1.2', '::1', 'localhost']:
            with self.subTest(host=host), self.assertRaises(ValueError):
                self.gui.perform({**settings, 'switch2_host': host})
            self.assertEqual(self.app.preferences, previous)
        with patch.object(self.app, 'save_preferences', side_effect=OSError('disk full')):
            with self.assertRaises(OSError):
                self.gui.perform({**settings, 'switch2_host': '10.0.0.3'})
        self.assertEqual(self.app.preferences, previous)


    @unittest.skipUnless(shutil.which('node'), 'Node required for browser JavaScript regression')
    def test_idle_gui_shutdown_releases_workbench_after_browser_disappears(self):
        closed = []
        last_activity = [0]

        class Server:
            is_closed = False

            def fileno(self):
                return -1 if self.is_closed else 1

            def shutdown(self):
                self.is_closed = True
                closed.append(True)

        server = Server()
        app = SimpleNamespace(lan=SimpleNamespace(disconnect=lambda: closed.append('lan')))
        controller = SimpleNamespace(snapshot=lambda: {'busy': False})
        with patch.object(gui, 'GUI_IDLE_TIMEOUT_SECONDS', 1), \
             patch.object(gui, 'GUI_IDLE_CHECK_SECONDS', 0), \
             patch.object(gui.time, 'sleep', return_value=None), \
             patch.object(gui.time, 'monotonic', side_effect=[2]):
            gui.stop_when_ui_disconnected(server, controller, app, last_activity)
        self.assertEqual(closed, ['lan', True])


    def test_lan_setup_is_local_only_persists_without_connecting(self):
        with patch('socket.socket', side_effect=AssertionError('No network sockets')), \
             patch('socket.getaddrinfo', side_effect=AssertionError('No DNS')), \
             patch.object(self.app, 'host', side_effect=AssertionError('No FTP settings')), \
             patch.object(self.app, 'run', side_effect=AssertionError('No helper execution')):
            result = self.gui.perform({'action': 'lan-editor-configure',
                                       'lan_host': '192.168.1.20', 'lan_port': '4244'})
            self.assertEqual(result['host'], '192.168.1.20')
            self.assertTrue(result['available'])
            self.assertFalse(result['connected'])
            self.assertFalse(result['listening'])
            restarted = workbench.Workbench(self.app.history)
            self.assertEqual(restarted.lan_editor_state(), result)
            self.assertEqual(self.gui.snapshot()['lan_editor'], result)
            self.assertEqual(self.app.history.rows(), [])

    def test_invalid_lan_setup_cannot_change_saved_preferences(self):
        self.app.configure_lan_editor('10.0.0.20', 4244)
        saved = self.app.preferences_path.read_bytes()
        for host, port in [('localhost', 4244), ('https://192.168.1.20', 4244),
                           ('8.8.8.8', 4244), ('127.0.0.1', 4244), ('169.254.1.2', 4244),
                           ('::ffff:192.168.1.20', 4244), ('192.168.1.20', 0),
                           ('192.168.1.20', 65536), ('192.168.1.20', True),
                           ('192.168.1.20', 42.5), ('192.168.1.20', '1e3')]:
            with self.subTest(host=host, port=port), self.assertRaises(ValueError):
                self.gui.perform({'action': 'lan-editor-configure', 'lan_host': host, 'lan_port': port})
            self.assertEqual(self.app.preferences_path.read_bytes(), saved)
        before = dict(self.app.preferences)
        with patch.object(self.app, 'save_preferences', side_effect=OSError('disk full')):
            with self.assertRaises(OSError):
                self.app.configure_lan_editor('10.0.0.21', 4243)
        self.assertEqual(self.app.preferences, before)

    def test_lan_cannot_use_journal_worker_and_state_does_not_wait_for_network(self):
        with patch('socket.socket', side_effect=AssertionError('No network sockets')):
            for operation in ['start', 'connect', 'pair', 'apply', 'save']:
                data = {'action': f'lan-editor-{operation}'}
                with self.assertRaises(ValueError):
                    self.gui.start(data)
                with self.assertRaisesRegex(ValueError, 'dedicated'):
                    self.gui.perform(data)
            self.app.lan.lock.acquire()
            try:
                self.assertFalse(self.gui.snapshot()['lan_editor']['connected'])
            finally:
                self.app.lan.lock.release()
            self.assertFalse(self.gui.busy)
            self.assertIsNone(self.gui.thread)


    def test_mismatched_build_version_cannot_rewrite_project(self):
        manifest = self.root / 'Cargo.toml'
        original = b'[package]\nversion = "2.2.4"\n'
        manifest.write_bytes(original)
        with patch.object(workbench, 'ROOT', self.root), patch.object(self.app, 'build_release') as build:
            with self.assertRaisesRegex(ValueError, 'current project version'):
                self.gui.perform({'action': 'build', 'version': '2.2.5'})
            build.assert_not_called()
        self.assertEqual(manifest.read_bytes(), original)

    def test_build_failure_prevents_upload_and_does_not_fall_back_to_old_release(self):
        with patch.object(controller_module, 'version', return_value='2.2.5'), patch.object(self.app, 'build_release', side_effect=RuntimeError('build failed')), patch.object(self.app, 'upload_release') as upload:
            with self.assertRaisesRegex(RuntimeError, 'build failed'):
                self.gui.perform({'action': 'ship', 'version': '2.2.5', 'target': 'all', 'ready': True})
            upload.assert_not_called()

    def test_ship_builds_then_previews_plugin_only_without_config_reads(self):
        events = []
        with patch.object(controller_module, 'version', return_value='2.2.5'), patch.object(sources, 'config_files') as config_read, patch.object(self.app, 'build_release', side_effect=lambda *a: events.append('build')), patch.object(self.app, 'run', side_effect=lambda *a: events.append(a)), patch.object(self.app, 'upload_release', return_value=True) as upload:
            self.gui.perform({'action': 'ship', 'version': '2.2.5', 'target': 'all', 'ready': True})
        assert events[0] == 'build'
        previews = [event[1] for event in events[1:]]
        assert len(previews) == 2
        assert all('--dry-run' in command and '--replace-sequences' not in command for command in previews)
        config_read.assert_not_called()
        upload.assert_called_once_with('2.2.5', list(workbench.TARGETS), verify=False)

    def test_retired_and_invalid_diagnostic_api_options_are_rejected(self):
        for selection in ({'diagnostic_no_startup': True}, {'diagnostic_retained_live': True},
                          {'diagnostic': 'true'}, {'diagnostic': 1}):
            with patch.object(self.app, 'build_release') as build, patch.object(self.app, 'run') as preview:
                with self.assertRaises(ValueError):
                    self.gui.perform({'action': 'build', 'version': '2.2.5', **selection})
                build.assert_not_called()
                preview.assert_not_called()

    def test_diagnostic_ship_propagates_selection_without_version_change(self):
        with patch.object(controller_module, 'version', return_value='2.2.5'), \
             patch.object(self.app, 'build_release') as build, patch.object(self.app, 'run') as preview, \
             patch.object(self.app, 'upload_release', return_value=True) as upload:
            result = self.gui.perform({'action': 'ship', 'version': '2.2.5', 'target': 'all',
                                       'ready': True, 'diagnostic': True})
        assert build.call_args.kwargs == {'diagnostic': True}
        assert upload.call_args.kwargs == {'verify': False, 'diagnostic': True}
        assert all('--diagnostic' in call.args[1] for call in preview.call_args_list)
        assert result['build'] == 'Diagnostic'


    def test_ship_can_skip_both_backups(self):
        with patch.object(controller_module, 'version', return_value='2.2.5'), \
             patch.object(self.app, 'build_release') as build, patch.object(self.app, 'run'), \
             patch.object(self.app, 'upload_release', return_value=True) as upload:
            self.gui.perform({'action': 'ship', 'version': '2.2.5', 'ready': True, 'backup': False})
        assert build.call_args.kwargs == {'backup': False}
        assert upload.call_args.kwargs == {'verify': False, 'backup': False}
        with patch.object(self.app, 'build_release') as build:
            with self.assertRaisesRegex(ValueError, 'boolean'):
                self.gui.perform({'action': 'build', 'version': '2.2.5', 'backup': 'false'})
            build.assert_not_called()

    def test_upload_passes_only_checked_replacement_parts(self):
        for parts in (('fighters',), ('config',), ('fighters', 'config')):
            with self.subTest(parts=parts), patch.object(self.app, 'run'), \
                 patch.object(self.app, 'upload_release', return_value=True) as upload:
                self.gui.perform({'action': 'upload', 'version': '2.2.5', 'target': 'switch2', 'ready': True,
                                  **{'replace_' + part: True for part in parts}})
                assert upload.call_args.kwargs['config_parts'] == list(parts)

    def test_verify_does_not_replace_checked_configuration(self):
        with patch.object(self.app, 'run'), patch.object(self.app, 'upload_release', return_value=True) as upload:
            self.gui.perform({'action': 'verify', 'version': '2.2.5', 'target': 'switch2',
                              'replace_fighters': True, 'replace_config': True})
        assert upload.call_args.kwargs == {'verify': True}

    def test_folder_preview_and_commit_include_consolidated_config(self):
        origin, destination = self.root / 'repo', self.root / 'device'
        for root in (origin, destination):
            root.mkdir()
            (root / 'fighters').mkdir()
            (root / 'configs.toml').write_text('[settings]\nenabled=true\n')
            (root / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=true\n')
        result = self.gui.perform({'action': 'preview', 'source': 'local', 'destination': 'local',
                                  'source_file': str(origin), 'destination_file': str(destination)})
        assert len(result['files']) == 2
        saved = self.gui.perform({'action': 'commit', 'plan_id': self.gui.plan_id, 'confirmed': True})
        assert saved['unchanged']

    def test_changed_only_sync_to_both_switches_with_independent_backups(self):
        source = self.root / 'repo'
        (source / 'fighters').mkdir(parents=True)
        raw = b'[kirby.x.test]\nstart_delay=0\nactions="check:enemy_next_x_within:5:2,grab"\n'
        (source / 'fighters/kirby.toml').write_bytes(raw)
        path = '/ultimate/kirby_assist/fighters/kirby.toml'
        old = b'[kirby.x.test]\nstart_delay=0\nactions="wait:1"\n'
        files = {'switch1': {path: old}, 'switch2': {path: raw}}
        writes = []
        class Device:
            def __init__(self, endpoint):
                self.name = endpoint.kind
            def __enter__(self): return self
            def __exit__(self, *args): pass
            def cwd(self, path): pass
            def storbinary(self, command, handle):
                writes.append((self.name, command[5:]))
                files[self.name][command[5:]] = handle.read()
        data = {'action': 'preview', 'source': 'local', 'source_file': str(source),
                'destination': 'both', 'destination_file': '/ultimate/kirby_assist',
                'scope': 'fighters', 'switch1_host': '192.168.1.2', 'switch2_host': '192.168.1.3'}
        with patch.object(controller_module.transfer, 'connect', Device), \
             patch.object(controller_module.transfer, 'remote_read', lambda peer, name: files[peer.name].get(name)):
            preview = self.gui.perform(data)
            assert preview['changed_bytes'] == len(raw)
            assert not writes
            commit = {'action': 'commit', 'plan_id': self.gui.plan_id, 'ready': True, 'confirmed': True}
            result = self.gui.perform(commit)
            assert result['destinations'][0]['verified']
            assert result['destinations'][1]['unchanged']
            assert writes == [('switch1', path)]
            backup = Path(result['destinations'][0]['backup'])
            assert (backup / 'before/fighters/kirby.toml').read_bytes() == old
            assert files['switch1'][path] == raw
            assert path + '.workbench.bak' not in files['switch1']

    def test_single_device_upload_uses_selected_device_only(self):
        with patch.object(self.app, 'run') as preview, patch.object(self.app, 'upload_release', return_value=True) as upload:
            self.gui.perform({'action': 'upload', 'version': '2.2.5', 'target': 'switch2', 'ready': True})
        assert [name for _, name in upload.call_args.args[1]] == ['switch2']
        assert '--replace-sequences' not in preview.call_args.args[1]

    def test_configured_switch_ips_must_be_private_ipv4_addresses(self):
        with self.assertRaises(ValueError):
            self.gui.perform({'action': 'validate', 'switch1_host': 'bad-ip'})

    def test_one_switch_settings_persist_and_allow_either_device(self):
        settings = {'switch1_host': '10.0.0.2', 'switch2_host': '10.0.0.2',
                    'switch1_port': 5000, 'switch2_port': 5000}
        self.assertEqual(self.gui.perform({'action': 'connection-settings', **settings}), {'saved': True})
        reloaded = workbench.Workbench(History(self.root / 'state'))
        self.assertEqual(reloaded.targets(), (('10.0.0.2', 'switch1'), ('10.0.0.2', 'switch2')))
        for target in ('switch1', 'switch2'):
            with self.subTest(target=target), patch.object(self.app, 'run') as preview, \
                 patch.object(self.app, 'upload_release', return_value=True) as upload:
                self.gui.perform({'action': 'verify', 'version': '2.2.5', 'target': target})
                self.assertEqual(upload.call_args.args[1], [('10.0.0.2', target)])
                self.assertEqual(preview.call_count, 1)

    def test_one_switch_both_stops_before_build_sync_or_upload(self):
        for action in ('ship', 'upload', 'verify'):
            for switch2_port in (5000, 6000):
                with self.subTest(action=action, port=switch2_port), \
                     patch.object(self.app, 'build_release') as build, \
                     patch.object(self.app, 'run') as preview, \
                     patch.object(self.app, 'upload_release') as upload:
                    with self.assertRaisesRegex(ValueError, 'select just its saved route'):
                        self.gui.perform({'action': action, 'version': '2.2.5', 'target': 'all',
                                          'ready': True, 'switch1_host': '10.0.0.2',
                                          'switch2_host': '10.0.0.2', 'switch2_port': switch2_port})
                    for operation in (build, preview, upload):
                        operation.assert_not_called()

    def test_one_switch_can_build_standard_without_uploading(self):
        with patch.object(controller_module, 'version', return_value='2.2.5'), \
             patch.object(self.app, 'build_release') as build, \
             patch.object(self.app, 'upload_release') as upload:
            self.gui.perform({'action': 'build', 'version': '2.2.5', 'target': 'all',
                              'switch1_host': '10.0.0.2', 'switch2_host': '10.0.0.2'})
            self.assertEqual(build.call_args.args, ('',))
            upload.assert_not_called()

    def test_upload_requires_ready_and_source_version_change_blocks_ship(self):
        with patch.object(self.app, 'run') as run:
            with self.assertRaisesRegex(ValueError, 'Close Smash'):
                self.gui.perform({'action': 'upload', 'version': '2.2.5'})
            run.assert_not_called()
        with patch.object(controller_module, 'version', side_effect=['2.2.5', '9.9.9']), patch.object(self.app, 'build_release'), patch.object(self.app, 'upload_release') as upload:
            with self.assertRaisesRegex(RuntimeError, 'changed during build'):
                self.gui.perform({'action': 'ship', 'version': '2.2.5', 'ready': True})
            upload.assert_not_called()

    def test_sequence_replace_requires_matching_preview_confirmation_and_closed_game(self):
        self.gui.plan = SimpleNamespace(source=SimpleNamespace(kind='local'), destination=SimpleNamespace(kind='switch1'), details=lambda: {})
        self.gui.plan_id = 'preview-id'
        with patch.object(controller_module.transfer, 'commit', return_value={'verified': True}) as commit:
            for values in [{}, {'plan_id': 'wrong', 'confirmed': True, 'ready': True}, {'plan_id': 'preview-id', 'confirmed': False, 'ready': True}, {'plan_id': 'preview-id', 'confirmed': True, 'ready': False}]:
                with self.assertRaises(ValueError):
                    self.gui.perform({'action': 'commit', **values})
            commit.assert_not_called()
            self.gui.perform({'action': 'commit', 'plan_id': 'preview-id', 'confirmed': True, 'ready': True})
            commit.assert_called_once()
        self.assertIsNone(self.gui.plan_id)

    def test_helpers_preserve_original_whitelist_and_sequence_confirmation(self):
        with patch.object(self.app, 'run') as run:
            with self.assertRaises(ValueError):
                self.gui.perform({'action': 'helper', 'helper': '../not-allowed.py'})
            with self.assertRaisesRegex(ValueError, 'Confirm sequence'):
                self.gui.perform({'action': 'helper', 'helper': 'sync_sequences.py', 'arguments': '--replace --smash-closed', 'ready': True})
            run.assert_not_called()
            self.gui.perform({'action': 'helper', 'helper': 'sync_sequences.py', 'arguments': '--help'})
            self.assertIn('--help', run.call_args.args[1])

    def test_new_job_cannot_overlap_and_failure_releases_busy_state(self):
        self.gui.busy = True
        with self.assertRaisesRegex(RuntimeError, 'already running'):
            self.gui.start({'action': 'build'})
        self.gui.busy = False
        with patch.object(self.gui, 'perform', side_effect=RuntimeError('fake failure')):
            self.gui.start({'action': 'build'})
            self.gui.thread.join(3)
        self.assertFalse(self.gui.snapshot()['busy'])
        self.assertIn('fake failure', self.gui.snapshot()['status'])

    def test_last_shipped_is_retained_beyond_recent_history_window(self):
        record = {'id': 'old', 'action': 'upload', 'status': 'success', 'details': {'version': '2.2.5', 'target': 'switch1'}, 'receipt': {'verified_deployment': True}}
        self.gui.rows = [record] + [{'id': str(i), 'action': 'validate', 'status': 'success'} for i in range(35)]
        snapshot = self.gui.snapshot()
        self.assertEqual(len(snapshot['history']), 30)
        self.assertEqual(snapshot['shipped']['switch1']['details']['version'], '2.2.5')

    def test_sequence_source_import_needs_confirmation_but_check_does_not(self):
        with patch.object(self.app, 'run') as run:
            with self.assertRaisesRegex(ValueError, 'Confirm sequence'):
                self.gui.perform({'action': 'helper', 'helper': 'sequence_sources.py',
                                  'arguments': '--import-file /tmp/downloaded.txt'})
            run.assert_not_called()
            self.gui.perform({'action': 'helper', 'helper': 'sequence_sources.py', 'arguments': '--check'})
            run.assert_called_once()


EDITED = b"[settings]\nx=1\n[kirby.neutral.a]\nstart_delay=0\nactions=a:4\n[yoshi.roll.p]\nstart_delay=0\nactions=b:4\n"


class BreakdownTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=Path.cwd())
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'kirby_assist' / 'configs.toml'
        (self.source.parent / 'fighters').mkdir(parents=True)
        self.source.write_bytes(b'[settings]\nx=1\n')
        (self.source.parent / 'fighters' / 'yoshi.toml').write_bytes(b'[yoshi.roll.p]\nstart_delay = 0\nactions = \"b:4\"\n')
        (self.source.parent / 'fighters' / 'retired.toml').write_bytes(b'[retired.neutral.a]\nactions=\"wait:0\"\n')
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.gui = gui.Controller(self.app)

    def preview(self, combined):
        export = self.root / 'legacy.txt'
        export.write_bytes(combined)
        with contextlib.redirect_stdout(io.StringIO()):
            return self.gui.perform({'action': 'breakdown-preview', 'breakdown_endpoint': 'local',
                                     'breakdown_file': str(export), 'breakdown_destination': str(self.source)})

    def test_preview_classifies_new_replaced_and_removed_files_without_writing(self):
        plan = self.preview(EDITED)
        self.assertEqual([e['fighter'] for e in plan['created']], ['kirby'])
        self.assertEqual([e['fighter'] for e in plan['removed']], ['retired'])
        # Identical fighter bodies are reported as unchanged rather than rewritten.
        self.assertEqual([e['fighter'] for e in plan['unchanged']], ['yoshi'])
        self.assertFalse((self.source.parent / 'fighters' / 'kirby.toml').exists())
        self.assertTrue((self.source.parent / 'fighters' / 'retired.toml').exists())

    def test_commit_writes_sources_only_after_a_matching_confirmed_plan(self):
        plan = self.preview(EDITED)
        with contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaisesRegex(ValueError, 'Preview the breakdown'):
                self.gui.perform({'action': 'breakdown-commit', 'plan_id': 'stale', 'confirmed': True})
            with self.assertRaisesRegex(ValueError, 'Confirm replacing'):
                self.gui.perform({'action': 'breakdown-commit', 'plan_id': plan['plan_id']})
            self.assertTrue((self.source.parent / 'fighters' / 'retired.toml').exists())
            result = self.gui.perform({'action': 'breakdown-commit', 'plan_id': plan['plan_id'], 'confirmed': True})
        self.assertEqual(result['created'], ['kirby'])
        self.assertEqual(result['removed'], ['retired'])
        self.assertFalse((self.source.parent / 'fighters' / 'retired.toml').exists())
        self.assertIn(b'actions = \"a:4\"', (self.source.parent / 'fighters' / 'kirby.toml').read_bytes())
        self.assertEqual(set(gui.sources.config_files(self.source)), {"configs.toml", "fighters/kirby.toml", "fighters/yoshi.toml"})
        self.assertTrue(Path(result['backup']).is_dir())

    def test_breakdown_rejects_post_preview_edits_and_file_membership_changes(self):
        for change in ('edit', 'add', 'remove'):
            with self.subTest(change=change):
                plan = self.preview(EDITED)
                path = self.source.parent / 'fighters' / 'yoshi.toml'
                original = path.read_bytes()
                added = path.with_name('new_fighter.toml')
                if change == 'edit':
                    path.write_bytes(original + b'# concurrent edit\n')
                elif change == 'add':
                    added.write_bytes(b'[new_fighter.neutral.a]\nactions=\"a:4\"\n')
                else:
                    path.unlink()
                before = {p.name: p.read_bytes() for p in path.parent.glob('*.toml')}
                with contextlib.redirect_stdout(io.StringIO()), self.assertRaisesRegex(RuntimeError, 'changed'):
                    self.gui.perform({'action': 'breakdown-commit', 'plan_id': plan['plan_id'], 'confirmed': True})
                self.assertEqual({p.name: p.read_bytes() for p in path.parent.glob('*.toml')}, before)
                path.write_bytes(original)
                added.unlink(missing_ok=True)

    def test_breakdown_requires_local_legacy_export(self):
        with self.assertRaisesRegex(ValueError, 'local export'):
            self.gui.perform({'action': 'breakdown-preview', 'breakdown_endpoint': 'switch1', 'breakdown_destination': str(self.source)})


class FighterEditorTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=Path.cwd())
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.file = self.root / 'kirby.toml'
        self.file.write_bytes(b'[kirby.neutral.a]\nstart_delay=0\nactions=\"a:4\"\n')
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.gui = gui.Controller(self.app)

    def load(self, endpoint='local'):
        with contextlib.redirect_stdout(io.StringIO()):
            return self.gui.perform({'action': 'editor-load', 'editor_endpoint': endpoint,
                                     'editor_file': str(self.file) if endpoint == 'local' else '/ultimate/kirby_assist/fighters/kirby.toml'})

    def edit(self, text, fighter='kirby'):
        with contextlib.redirect_stdout(io.StringIO()):
            self.gui.perform({'action': 'editor-fighter', 'fighter': fighter})
            return self.gui.perform({'action': 'editor-preview', 'fighter': fighter, 'text': text})

    def test_local_edit_saves_one_fighter_without_the_switch_ready_flag(self):
        metadata = self.load()
        self.assertEqual(metadata['fighters'], ['kirby'])
        self.assertFalse(metadata['requires_ready'])
        preview = self.edit('[kirby.neutral.a]\nstart_delay=0\nactions=\"a:12\"\n')
        self.assertEqual(preview['changes']['changed'], ['kirby.neutral.a'])
        with contextlib.redirect_stdout(io.StringIO()):
            result = self.gui.perform({'action': 'editor-commit', 'plan_id': preview['plan_id'], 'confirmed': True})
        self.assertTrue(result['verified'])
        self.assertIn(b'a:12', self.file.read_bytes())

    def test_switch_destination_still_requires_closed_game_and_confirmation(self):
        with patch.object(controller_module.transfer, 'read', return_value=self.file.read_bytes()):
            self.assertTrue(self.load('switch1')['requires_ready'])
            preview = self.edit('[kirby.neutral.a]\nstart_delay=0\nactions=\"a:12\"\n')
            self.assertTrue(preview['requires_ready'])
            with contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaisesRegex(ValueError, 'Close Smash'):
                    self.gui.perform({'action': 'editor-commit', 'plan_id': preview['plan_id'], 'confirmed': True})
                with self.assertRaisesRegex(ValueError, 'Confirm the fighter'):
                    self.gui.perform({'action': 'editor-commit', 'plan_id': preview['plan_id'], 'ready': True})

    def test_edits_cannot_touch_another_fighter_or_orphan_fields(self):
        self.load()
        for text in ('[yoshi.roll.p]\nstart_delay=0\nactions=b:9\n', 'actions=a:1\n'):
            with self.assertRaises(ValueError):
                self.edit(text)
        self.assertIn(b'actions="a:4"', self.file.read_bytes())

    def test_commit_rejects_a_stale_plan_and_requires_a_loaded_file(self):
        with self.assertRaisesRegex(ValueError, 'Load a sequence file'):
            self.gui.perform({'action': 'editor-fighter', 'fighter': 'kirby'})
        self.load()
        preview = self.edit('[kirby.neutral.a]\nstart_delay=0\nactions=\"a:12\"\n')
        with contextlib.redirect_stdout(io.StringIO()):
            self.gui.perform({'action': 'editor-discard'})
            with self.assertRaisesRegex(ValueError, 'Preview the fighter edit'):
                self.gui.perform({'action': 'editor-commit', 'plan_id': preview['plan_id'], 'confirmed': True})
        self.assertIn(b'actions="a:4"', self.file.read_bytes())

    def test_empty_fighter_document_rejected_before_overwrite(self):
        self.load()
        with self.assertRaises(ValueError):
            self.edit('')
        self.assertIn(b'actions="a:4"', self.file.read_bytes())

    def test_split_repository_sources_are_edited_per_fighter_file(self):
        source = self.root / 'kirby_assist'
        (source / 'fighters').mkdir(parents=True)
        universal = source / 'configs.toml'
        universal.write_bytes(b'[settings]\nx=1\n')
        fighter = source / 'fighters/kirby.toml'
        fighter.write_bytes(self.file.read_bytes())
        other = source / 'fighters/yoshi.toml'
        other.write_bytes(b'[yoshi.roll.p]\nactions="b:4"\n')
        self.file = fighter
        self.load()
        preview = self.edit('[kirby.neutral.a]\nstart_delay=0\nactions="a:12"\n')
        with contextlib.redirect_stdout(io.StringIO()):
            self.gui.perform({'action': 'editor-commit', 'plan_id': preview['plan_id'], 'confirmed': True})
        self.assertIn(b'a:12', fighter.read_bytes())
        self.assertEqual(other.read_bytes(), b'[yoshi.roll.p]\nactions="b:4"\n')
        self.assertEqual(universal.read_bytes(), b'[settings]\nx=1\n')


if __name__ == '__main__':
    with contextlib.redirect_stdout(io.StringIO()):
        unittest.main()
