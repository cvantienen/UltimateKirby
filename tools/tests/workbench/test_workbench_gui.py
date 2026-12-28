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
            constants = root / 'crates/game_reader_api/schema/fighter_kinds.tsv'
            constants.parent.mkdir(parents=True)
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
        source = self.root / 'templates.toml'
        source.write_bytes(b'[template.example]\nactions="wait:1"\n')
        (self.root / 'fighters').mkdir()
        for name, value in [('SOURCE', source)]:
            mocked = patch.object(sources, name, value)
            mocked.start()
            self.addCleanup(mocked.stop)
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.app.servers.status = {'switch1': 'Ready', 'switch2': 'Ready'}
        self.app.servers.devices = {name: SimpleNamespace(name=name) for name in self.app.servers.status}
        self.gui = gui.Controller(self.app)


    def test_loopback_routes_preserve_auth_and_remove_monitor_without_device_calls(self):
        try:
            with socket.socket() as probe:
                probe.bind(("127.0.0.1", 0))
        except PermissionError as error:
            self.skipTest(f"Local TCP listener unavailable ({error})")
        self.app.offline_smoke = True
        self.app.preferences.update(gui_source_file=str(self.root / 'saved-templates.toml'))
        urls = queue.Queue()
        failures = []
        def serve():
            try:
                gui.launch(self.app)
            except BaseException as error:
                failures.append(error)
        with patch.object(gui.webbrowser, 'open', side_effect=urls.put), \
             patch.object(workbench, 'version', return_value='1.2.3'), \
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
                self.assertEqual(initial['source_file'], str(self.root / 'saved-templates.toml'))
                self.assertEqual(initial['destination_file'], '/ultimate/kirby_assist')
                self.assertNotIn('cdn.jsdelivr.net', headers['Content-Security-Policy'])
                for component in ('buttons', 'forms'):
                    self.assertEqual(request('GET', f'/ui/vendor/{component}.css')[0], 200)
                self.assertEqual(request('GET', '/ui/operations.js')[0], 200)
                self.assertEqual(request('GET', '/ui/sequences.js')[0], 200)
                self.assertEqual(request('GET', '/battle/')[0], 200)
                for module in ('assets', 'animation', 'fighters', 'stages', 'objects', 'effects', 'dashboard'):
                    self.assertEqual(request('GET', f'/ui/battle_{module}.js')[0], 200)
                code, manifest, headers = request('GET', '/ui/battle_assets/manifest.json')
                self.assertEqual(code, 200)
                self.assertIn('application/json', headers['Content-Type'])
                definition = json.loads(request('GET', '/ui/battle_assets/fighters/kirby.json')[1])
                self.assertEqual(definition['kind'], 6)
                self.assertTrue(any(entry['path'] == 'fighters/kirby.json' for entry in json.loads(manifest)['fighters']))
                for invalid in ('../battle.js', 'fighters/missing.json', 'fighters/kirby.js', 'fighters/sub/kirby.json'):
                    self.assertEqual(request('GET', '/ui/battle_assets/' + invalid)[0], 404)
                self.assertEqual(request('GET', '/ui/theme.css')[0], 200)
                self.assertEqual(request('GET', '/ui/vendor/htmx.js')[0], 200)
                self.assertEqual(request('GET', '/api/timeline')[0], 403)
                code, timeline, headers = request('GET', '/api/timeline', token=token)
                self.assertEqual(code, 200)
                self.assertIn('text/html', headers['Content-Type'])
                self.assertIn('No recorded operations', timeline)
                self.assertEqual(request('GET', '/api/state')[0], 403)
                self.assertEqual(request('GET', '/api/state', token=token, origin='https://example.com')[0], 403)
                state = json.loads(request('GET', '/api/state', token=token)[1])
                self.assertNotIn('telemetry', state)
                for path in ('/telemetry/', '/api/raw', '/api/live-logs', '/api/telemetry/view/state'):
                    self.assertEqual(request('GET', path, token=token)[0], 404)
                for path, data in (('/api/run', {'action': 'build'}), ('/api/lan', {'operation': 'connect'})):
                    self.assertEqual(request('POST', path, data, token)[0], 400)
                self.assertEqual(request('GET', '/api/battle/library', token=token)[0], 200)
                connect = {'operation': 'connect', 'host': '192.168.1.10'}
                self.assertEqual(request('POST', '/api/battle/telemetry', connect)[0], 403)
                self.assertEqual(request('POST', '/api/battle/telemetry', connect, token)[0], 400)
            finally:
                request('POST', '/api/close', {}, token)
                thread.join(timeout=3)
            self.assertFalse(thread.is_alive())
            self.assertEqual(failures, [])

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
        with patch('workbench.command') as command, patch('live_editor.socket.create_connection') as peer:
            with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
                app.execute(['python', 'upload_switch.py'])
            for client in (app.lan,):
                for operation in ('connect', 'load', 'save', 'logs'):
                    with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
                        client.perform(operation)
            command.assert_not_called()
            peer.assert_not_called()

    def test_device_commands_are_not_exposed_as_helpers(self):
        for name in ('upload_switch.py', 'sync_sequences.py', '../other.py'):
            with self.assertRaises(ValueError):
                self.gui.perform({'action': 'helper', 'helper': name})

    def test_timeline_filters_newest_first_and_escapes_journal_values(self):
        self.gui.rows = [
            dict(id='a', action='build', status='success', time='2026-01-01', details={}),
            dict(id='b"', action='upload', status='failed', time='2026-01-02',
                 details={'target': '<img src=x>', 'version': '1.2.3'}),
        ]
        rows = self.gui.recent_history()
        timeline = gui.render_timeline(rows, '')
        self.assertLess(timeline.index('upload'), timeline.index('build'))
        self.assertNotIn('<img', timeline)
        self.assertIn('data-log-id="b&quot;"', timeline)
        filtered = gui.render_timeline(rows, ' IMG ')
        self.assertIn('&lt;img src=x&gt;', filtered)
        self.assertNotIn('build', filtered)
        self.assertIn('No matching runs', gui.render_timeline(rows, 'unknown'))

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

    @unittest.skipUnless(shutil.which('node'), 'Node required for browser JavaScript regression')
    def test_saved_ftp_destination_never_redirects_to_mcp(self):
        script = Path(workbench.__file__).parent / 'workbench_ui/operations.js'
        subprocess.run(['node', '-e', '''
            const assert = require('node:assert/strict');
            const source = require('node:fs').readFileSync(process.argv[1], 'utf8');
            const fields = {};
            const context = {
                INITIAL: {destination: 'ftp-desk', servers: {'switch1': 'Ready', 'ftp-desk': 'Configured'}},
                $: id => fields[id] ??= {options: [{}], add() {}, append() {}, replaceChildren() {}, addEventListener() {}},
                Option: class {}, document: {createElement: () => ({append() {}})},
            };
            require('node:vm').runInNewContext(source.slice(0, source.indexOf('$("syncScope").value')), context);
            assert.equal(fields.destination.value, '');
        ''', str(script)], check=True)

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
        manifest = self.root / 'crates/kirby_assist/Cargo.toml'
        manifest.parent.mkdir(parents=True, exist_ok=True)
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
        config_read.assert_not_called()
        upload.assert_called_once_with('2.2.5', ['switch1', 'switch2'], verify=False)

    def test_retired_and_invalid_diagnostic_api_options_are_rejected(self):
        for selection in ({'diagnostic_no_startup': True}, {'diagnostic_retained_live': True},
                          {'diagnostic': True}, {'diagnostic': False}):
            with patch.object(self.app, 'build_release') as build, patch.object(self.app, 'run') as preview:
                with self.assertRaises(ValueError):
                    self.gui.perform({'action': 'build', 'version': '2.2.5', **selection})
                build.assert_not_called()
                preview.assert_not_called()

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

    def test_config_upload_recovers_missing_state_directory(self):
        history = self.app.history
        (history.directory / 'logs').rmdir()
        history.directory.rmdir()
        device = self.app.servers.devices['switch2']
        device.require_closed = lambda: None
        package = self.root / 'Standard'
        fighters = package / 'ultimate/kirby_assist/fighters'
        fighters.mkdir(parents=True)
        (fighters / 'kirby.toml').write_text('[kirby.settings]\n')
        device.read = lambda path, limit: None
        with patch.object(workbench.tool_paths, 'release_root', return_value=package), \
             patch.object(workbench.deployment, 'upload_payloads', return_value=[]), \
             patch.object(workbench.deployment, 'deploy', return_value=None), \
             patch.object(workbench.transfer, 'commit', return_value={}) as commit:
            self.gui.perform({'action': 'upload', 'version': '2.2.5', 'target': 'switch2',
                              'ready': True, 'replace_fighters': True, 'replace_config': True})
        self.assertEqual(list(commit.call_args.args[0].source_files), ['fighters/kirby.toml'])
        log = Path(history.rows()[-1]['log']).read_text()
        self.assertIn(str(fighters.parent), log)
        self.assertIn('1 changed, 0 identical', log)
        self.assertEqual(json.loads(self.app.preferences_path.read_text())['gui_target'], 'switch2')
        self.assertEqual(history.rows()[-1]['status'], 'success')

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

    def test_folder_preview_and_commit_include_optional_templates(self):
        origin, destination = self.root / 'repo', self.root / 'device'
        for root in (origin, destination):
            root.mkdir()
            (root / 'fighters').mkdir()
            (root / 'templates.toml').write_text('[template.example]\nstart_delay=0\nactions="wait:1"\n')
            (root / 'fighters/kirby.toml').write_text('[kirby.settings]\n')
        result = self.gui.perform({'action': 'preview', 'source': 'local', 'destination': 'local',
                                  'source_file': str(origin), 'destination_file': str(destination)})
        assert len(result['files']) == 2
        saved = self.gui.perform({'action': 'commit', 'plan_id': self.gui.plan_id, 'confirmed': True})
        assert saved['unchanged']

    def test_direct_ftp_ship_does_not_use_mcp_or_pass_device_to_build(self):
        request = dict(action='ship', version='2.2.5', ready=True, target='direct',
                       ftp_host='192.168.1.105', ftp_port=5000, replace_fighters=True)
        with patch.object(controller_module, 'version', return_value='2.2.5'), \
             patch.object(self.app, 'build_release') as build, \
             patch.object(self.app, 'upload_release', return_value=True) as upload, \
             patch.object(self.app.servers, 'get', side_effect=AssertionError):
            with self.assertRaises(ValueError):
                self.gui.perform({**request, 'ftp_host': '8.8.8.8'})
            build.assert_not_called()
            self.gui.perform(request)
            build.assert_called_once_with('')
            self.assertEqual(upload.call_args.kwargs['direct_ftp'].name, 'ftp-192-168-1-105-5000')
            self.assertEqual(upload.call_args.kwargs['config_parts'], ['fighters'])
        self.assertEqual(self.app.targets(), ['switch1', 'switch2'])

    def test_single_device_upload_uses_selected_device_only(self):
        with patch.object(self.app, 'upload_release', return_value=True) as upload:
            self.gui.perform({'action': 'upload', 'version': '2.2.5', 'target': 'switch2', 'ready': True})
            upload.assert_called_once_with('2.2.5', ['switch2'], verify=False)

    def test_build_without_connected_devices(self):
        self.app.servers.status.clear()
        with patch.object(controller_module, 'version', return_value='2.2.5'), patch.object(self.app, 'build_release') as build:
            self.gui.perform({'action': 'build', 'version': '2.2.5'})
            build.assert_called_once_with('')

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

    def test_retired_import_actions_are_rejected(self):
        for action in ('breakdown-preview', 'breakdown-commit'):
            with self.assertRaisesRegex(ValueError, 'Unknown operation'):
                self.gui.start({'action': action})


class FighterEditorTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=Path.cwd())
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.file = self.root / 'kirby.toml'
        self.file.write_bytes(b'[kirby.neutral.a]\nstart_delay=0\nactions=\"a:4\"\n')
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.app.servers.status = {'switch1': 'Ready', 'switch2': 'Ready'}
        self.app.servers.devices = {name: SimpleNamespace(name=name) for name in self.app.servers.status}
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
