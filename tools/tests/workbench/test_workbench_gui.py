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
import subprocess
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import workbench
import sequence_sources as sources
import workbench_gui as gui
from workbench_history import History


class GuiTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=Path.cwd())
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        source = self.root / 'config.toml'
        source.write_bytes(b'[universal.settings]\nenabled=true\n')
        (self.root / 'fighters').mkdir()
        for name, value in [('SOURCE', source)]:
            mocked = patch.object(sources, name, value)
            mocked.start()
            self.addCleanup(mocked.stop)
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.gui = gui.Controller(self.app)

    def test_offline_smoke_server_blocks_all_actions_before_device_or_helper_calls(self):
        self.app.offline_smoke = True
        self.app.lan.offline_smoke = self.app.log_client.offline_smoke = True
        urls = queue.Queue()
        servers = []
        failures = []
        server_type = gui.ThreadingHTTPServer
        def create_server(*args):
            server = server_type(*args)
            servers.append(server)
            return server
        def serve():
            try:
                gui.launch(self.app)
            except BaseException as error:
                failures.append(error)
        from workbench_local_broker import LocalBroker
        from workbench_capture import BatchedCapture
        broker = LocalBroker(capture=BatchedCapture(self.root / 'capture'),
                             route_check=lambda host: self.fail('No route checks'),
                             socket_factory=lambda *args: self.fail('No UDP socket'))
        with patch.object(gui.webbrowser, 'open', side_effect=urls.put), \
             patch.object(gui, 'version', return_value='1.2.3'), \
             patch.object(gui, 'ThreadingHTTPServer', side_effect=create_server), \
             patch('workbench_local_broker._SHARED', broker), \
             patch('workbench.command', side_effect=AssertionError('No helpers')), \
             patch('workbench.transfer.read', side_effect=AssertionError('No FTP reads')), \
             contextlib.redirect_stdout(io.StringIO()):
            thread = threading.Thread(target=serve)
            thread.start()
            address = urlsplit(urls.get(timeout=3))
            def request(method, path, data=None, token=None):
                with contextlib.closing(http.client.HTTPConnection(address.hostname, address.port, timeout=3)) as connection:
                    headers = {} if token is None else {'X-Workbench-Token': token}
                    connection.request(method, path, None if data is None else json.dumps(data), headers)
                    response = connection.getresponse()
                    return response.status, response.read().decode()
            try:
                _, html = request('GET', '/')
                token = json.loads(re.search(r'const TOKEN=("[0-9a-f]+")', html)[1])
                self.assertIn('"offline_smoke": true', html)
                self.assertEqual(request('GET', '/battle/')[0], 200)
                self.assertEqual(request('GET', '/ui/battle.js')[0], 200)
                self.assertEqual(request('GET', '/api/battle/library')[0], 403)
                from .test_workbench_battle import recording
                import base64
                raw = recording()
                code, body = request('POST', '/api/battle', {'operation': 'import',
                                                            'content': base64.b64encode(raw).decode()}, token)
                self.assertEqual(code, 200)
                battle_id = json.loads(body)['id']
                code, body = request('GET', '/api/battle/log?id=' + battle_id, token=token)
                self.assertEqual(code, 200)
                self.assertEqual(json.loads(body)['summary']['count'], 3)
                with contextlib.closing(http.client.HTTPConnection(address.hostname, address.port, timeout=3)) as connection:
                    connection.request('GET', '/api/battle/raw?id=' + battle_id, headers={'X-Workbench-Token': token})
                    response = connection.getresponse()
                    self.assertEqual(response.status, 200)
                    self.assertEqual(response.read(), raw)
                self.assertEqual(request('POST', '/api/battle', {'operation': 'list', 'target': 'switch1'}, token)[0], 400)
                for action in ('ship', 'build', 'upload', 'verify', 'helper', 'validate',
                               'preview', 'commit', 'editor-load', 'editor-commit', 'breakdown-preview'):
                    code, body = request('POST', '/api/run', {'action': action, 'ready': True,
                                                             'confirmed': True}, token)
                    self.assertEqual(code, 400)
                    self.assertIn('Offline smoke', body)
                for path, data in (('/api/lan', {'operation': 'connect', 'host': '192.168.1.105', 'port': 4244}),
                                   ('/api/lan', {'operation': 'save', 'confirmed': True}),
                                   ('/api/lan', {'operation': 'receive-logs', 'enabled': True}),
                                   ('/api/benchmark', {'operation': 'start', 'host': '192.168.1.105'}),
                                   ('/api/telemetry/view/connect?endpoint=192.168.1.105:4244', None)):
                    self.assertEqual(request('POST', path, data, token)[0], 400)
                self.assertEqual(request('POST', '/api/telemetry', {'operation': 'start'}, token)[0], 200)
                self.assertFalse(broker.capture.snapshot()['enabled'])
                self.assertFalse(broker.state()['connected'])
                self.assertEqual(request('GET', '/telemetry/?session=' + token)[0], 200)
                state = json.loads(request('GET', '/api/state', token=token)[1])
                self.assertTrue(state['offline_smoke'])
                self.assertFalse(state['busy'])
                self.assertEqual(state['status'], 'Ready')
                self.assertGreaterEqual(len(state['smoke_rejections']), 16)
                self.assertTrue(all(set(row) == {'method', 'path', 'source', 'time'}
                                    for row in state['smoke_rejections']))
                self.assertTrue(json.loads(request('GET', '/api/telemetry/view/state', token=token)[1])['offline_smoke'])
                for operation in ('stop', 'disconnect'):
                    self.assertEqual(request('POST', '/api/telemetry', {'operation': operation}, token)[0], 200)
                self.assertFalse(broker.capture.snapshot()['enabled'])
                self.assertEqual(request('POST', '/api/close', {}, token)[0], 200)
            finally:
                servers[0].shutdown()
                thread.join(timeout=3)
            self.assertFalse(thread.is_alive())
            self.assertEqual(failures, [])
            self.assertFalse(self.app.history.path.exists())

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
            for client in (app.lan, app.log_client):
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

    def test_loopback_server_auth_and_dedicated_lan_route(self):
        urls = queue.Queue()
        servers = []
        server_type = gui.ThreadingHTTPServer
        def create_server(*args):
            server = server_type(*args)
            servers.append(server)
            return server
        errors = []
        def serve():
            try:
                gui.launch(self.app)
            except BaseException:
                import traceback
                errors.append(traceback.format_exc())
        with patch.object(gui.webbrowser, 'open', side_effect=urls.put), \
             patch.object(gui, 'TelemetryViewer') as viewer_type, \
             patch.object(gui, 'version', return_value='1.2.3'), \
             patch('workbench_capture.LiveLogs.poll'), \
             patch.object(gui, 'ThreadingHTTPServer', side_effect=create_server), \
             patch.object(self.app.lan, 'perform', return_value={'next': 0, 'dropped': 0, 'entries': []}) as perform, \
             contextlib.redirect_stdout(io.StringIO()):
            viewer = viewer_type.return_value
            viewer.snapshot.return_value = {'ready': False, 'running': False, 'status': 'test'}
            viewer.start.return_value = viewer.snapshot.return_value
            viewer.stop.return_value = viewer.snapshot.return_value
            thread = threading.Thread(target=serve)
            thread.start()
            try:
                address = urlsplit(urls.get(timeout=3))
            except queue.Empty:
                self.fail(f'GUI failed to launch: {errors}')
            def request(method, path, data=None, token=None, host=None, extra_headers=None):
                with contextlib.closing(http.client.HTTPConnection(address.hostname, address.port, timeout=3)) as connection:
                    headers = {'Host': host or address.netloc}
                    if token:
                        headers['X-Workbench-Token'] = token
                    headers.update(extra_headers or {})
                    body = None if data is None else json.dumps(data)
                    connection.request(method, path, body, headers)
                    response = connection.getresponse()
                    return response.status, response.read().decode()
            try:
                code, html = request('GET', '/')
                self.assertEqual(code, 200)
                for asset in ['/ui/dashboard.css', '/ui/dashboard.js',
                              '/ui/vendor/lucide.js', '/ui/vendor/chart.js']:
                    asset_code, content = request('GET', asset)
                    self.assertEqual(asset_code, 200)
                    self.assertTrue(content)
                    self.assertEqual(request('GET', asset, host='evil.test')[0], 403)
                self.assertEqual(request('GET', '/ui/../workbench.py')[0], 404)
                self.assertEqual(request('GET', '/ui/vendor/missing.js')[0], 404)
                token = re.search(r'const TOKEN=("[0-9a-f]+")', html)[1]
                token = json.loads(token)
                self.assertIn('benchmarkStart', html)
                self.assertEqual(request('POST', '/api/benchmark', {'operation': 'start', 'host': '192.168.1.128'})[0], 403)
                with patch('workbench_roundtrip.RoundTripBenchmark.start', return_value={'running': True}) as start:
                    code, _ = request('POST', '/api/benchmark', {'operation': 'start', 'host': '192.168.1.128', 'rate': 1000}, token=token)
                    self.assertEqual(code, 200)
                    start.assert_called_once_with('192.168.1.128', 4244, 1000)
                self.assertEqual(request('POST', '/api/benchmark', {'operation': 'stop'}, token=token)[0], 200)
                self.assertEqual(request('GET', '/api/state')[0], 403)
                self.assertEqual(request('GET', '/api/state', token='é')[0], 403)
                self.assertEqual(request('GET', '/api/state', token=token, host='evil.test')[0], 403)
                initial_state = json.loads(request('GET', '/api/state', token=token)[1])
                self.assertFalse(initial_state['busy'])
                self.assertEqual(initial_state['status'], 'Ready')
                self.assertEqual(initial_state['output'], '')
                self.assertIsNone(initial_state['action'])
                self.assertIsNone(initial_state['result_id'])
                for route in ['/api/raw', '/api/live-logs']:
                    self.assertEqual(request('GET', route)[0], 403)
                    self.assertEqual(request('GET', route, token=token, host='evil.test')[0], 403)
                self.assertEqual(request('GET', '/api/live-logs', token=token)[0], 200)
                self.assertEqual(request('POST', '/api/lan', {'operation': 'logs'}, token)[0], 200)
                perform.assert_called_once_with('logs')
                perform.reset_mock()
                self.assertEqual(request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': True})[0], 403)
                with patch('workbench_broker.BrokerClient.request', return_value={'connected': False}), \
                     patch('workbench_broker.BrokerClient.connect') as connect:
                    self.assertEqual(request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': True}, token)[0], 400)
                    connect.assert_not_called()
                code, body = request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': False}, token)
                self.assertEqual(code, 200)
                self.assertFalse(json.loads(body)['receiving'])
                perform.assert_not_called()
                self.assertEqual(request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': 'yes'}, token)[0], 400)
                self.assertEqual(request('POST', '/api/lan', {'operation': 'connect',
                                        'host': '10.0.0.20', 'port': 4244, 'transport': 'udp'}, token)[0], 200)
                perform.assert_called_once_with('connect', host='10.0.0.20', port=4244, transport='udp')
                perform.reset_mock()
                self.app.lan.connected = True
                with patch('workbench_broker.BrokerClient.connect', return_value={}) as attach, \
                     patch('workbench_broker.BrokerClient.request', return_value={'connected': True, 'target': '10.0.0.20', 'next': 0, 'dropped': 0, 'entries': []}):
                    for enabled in (True, False):
                        code, body = request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': enabled}, token)
                        self.assertEqual(code, 200)
                        self.assertEqual(json.loads(body)['receiving'], enabled)
                    attach.assert_not_called()
                    self.app.lan.connected = False
                    code, body = request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': True,
                                                           'host': '10.0.0.20', 'port': 4244}, token)
                    self.assertEqual(code, 200)
                    self.assertTrue(json.loads(body)['receiving'])
                    self.assertFalse(self.app.lan.connected)
                    request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': False}, token)
                self.app.lan.connected = True
                self.assertEqual(request('POST', '/api/lan', {'operation': 'receive-logs', 'enabled': 'yes'}, token)[0], 400)
                self.assertTrue(self.app.lan.connected)
                perform.assert_not_called()
                self.app.lan.connected = False
                self.assertIn("transport:'udp'", html)
                self.assertNotIn('lanTransport', html)
                self.assertIn("INITIAL.project_root", html)
                self.assertIn('id="projectRoot"', html)
                self.assertIn('id="lanToken" type="password"', html)
                self.assertFalse(self.app.history.path.exists())
                self.app.lan.connected = self.app.log_client.connected = True
                with patch('workbench_local_broker.LocalBroker.disconnect') as disconnect:
                    self.assertEqual(request('POST', '/api/telemetry', {'operation': 'disconnect'}, token)[0], 200)
                    disconnect.assert_called_once()
                    self.assertEqual(viewer.status, 'All streams disconnected · UDP socket closed')
                    self.assertFalse(self.app.lan.connected)
                    self.assertFalse(self.app.log_client.connected)
                    self.assertFalse(json.loads(request('GET', '/api/live-logs', token=token)[1])['receiving'])
                self.assertEqual(request('POST', '/api/run', {'action': []}, token)[0], 400)
                self.assertEqual(request('POST', '/api/run', {'action': 'validate'}, token,
                                         extra_headers={'Transfer-Encoding': 'chunked'})[0], 400)
                self.assertEqual(request('POST', '/api/run', {'action': 'validate'}, token,
                                         extra_headers={'Content-Length': '0'})[0], 400)
                self.assertEqual(request('POST', '/api/lan', [], token)[0], 400)
                viewer.start.assert_not_called()
                viewer.request.return_value = (200, 'text/html', b"<html><form id='connect'></form><script>const API_BASE = '', API_HEADERS = {};</script></html>")
                self.assertEqual(request('GET', '/telemetry/?session=wrong')[0], 403)
                code, embedded = request('GET', '/telemetry/?session=' + token)
                self.assertEqual(code, 200)
                self.assertIn("'/api/telemetry/view'", embedded)
                self.assertIn(token, embedded)
                self.assertIn("workbenchSetup.style.display='none'", embedded)
                self.assertIn("link.href='/?page=connections'", embedded)
                viewer.request.return_value = (200, 'application/json', b'{"objects":[]}')
                self.assertEqual(request('GET', '/api/telemetry/view/state')[0], 403)
                self.assertEqual(request('GET', '/api/telemetry/view/state', token=token)[0], 200)
                self.assertEqual(request('POST', '/api/telemetry/view/connect?endpoint=192.168.1.142:4244', token=token)[0], 200)
                viewer.request.assert_called_with('/connect?endpoint=192.168.1.142:4244', 'POST')
                viewer.request.reset_mock()
                self.assertEqual(request('POST', '/api/telemetry/view/connect?endpoint=8.8.8.8:4244', token=token)[0], 400)
                viewer.request.assert_not_called()
                self.assertIn('id="connections"', html)
                self.assertEqual(html.count('id="switch1Host"'), 1)
                self.assertEqual(html.count('id="lanHost"'), 1)
                self.assertNotIn('id="telemetryEndpoint"', html)
                self.assertEqual(request('POST', '/api/telemetry', {'operation': 'stop'})[0], 403)
                self.assertEqual(request('POST', '/api/telemetry', {'operation': 'stop'}, token)[0], 200)
                self.assertEqual(request('POST', '/api/telemetry', {'operation': 'start'}, token)[0], 200)
                viewer.start.assert_called_with()
                self.assertNotIn('telemetryConfig', html)
                self.assertIn('Starting the view does not open a UDP socket', html)
                self.assertEqual(request('POST', '/api/telemetry', [], token)[0], 400)
                self.assertEqual(request('POST', '/api/close', {}, token)[0], 200)
            finally:
                servers[0].shutdown()
                thread.join(5)
            self.assertFalse(thread.is_alive())
            self.assertEqual(errors, [])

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

    def test_browser_disconnect_ignores_pending_load_and_poll_state(self):
        html = (gui.tool_paths.TOOLS_ROOT / 'workbench_ui' / 'index.html').read_text()
        script = html[html.index('let lanConnected='):html.index('showLanSetup(INITIAL.lan_editor);')]
        harness = '''
const elements = new Proxy({}, {get(target, id){return target[id] ||= {value:'',checked:false,disabled:false,textContent:'',addEventListener(){}}}});
const $ = id => elements[id];
const document = {querySelectorAll(){return []}};
let busy=false;
const offlineSmoke=false;
const offlineControls=()=>{};
const updateHomeLogReception=()=>{};
const renderGameLogs=()=>{};
let pending;
const api = (path,data) => data?.operation==='disconnect' ? Promise.resolve({connected:false}) : new Promise(resolve=>{pending=resolve});
const error = () => {};
const refresh = async () => {};
'''
        cases = '''
(async()=>{
lanConnected=true;
await lanLoad();
if(pending || lanLoaded)throw Error('Unavailable combined editor sent a load request');
await lanDisconnect();
if(lanLoaded || $('lanText').value==='old session')throw Error('Disconnect restored unavailable editor');
lanConnected=false;
const connect=lanConnect();
if(typeof pending!=='function')throw Error('Connect did not dispatch');
await lanDisconnect();
pending({connected:true,editing:true});
await connect;
if(lanConnected)throw Error('Late connect resurrected session');
lanConnected=true;lanLoaded=true;$('lanText').value='validated draft';lanValidated=$('lanText').value;
const receive=lanReceiveLogs(true);
if(!$('lanReceiveLogs').disabled)throw Error('Receiver controls remain enabled during request');
pending({receiving:true});await receive;
if(!lanReceiving || !lanConnected)throw Error('Explicit log receive did not preserve connection');
const pause=lanReceiveLogs(false);pending({receiving:false});await pause;
if(lanReceiving || !lanConnected || !lanLoaded || lanValidated!==$('lanText').value)throw Error('Pause changed connection or validated draft');
let asked=false;globalThis.confirm=()=>{asked=true;return false};
const lastPending=pending;await lanSave();
if(asked || pending!==lastPending || !lanLoaded)throw Error('Unavailable editor sent edits or cleared draft');
lanConnected=true;lanReceiving=false;lanEntries=[{id:1,text:'current'}];
const poll=lanPoll(),resolvePoll=pending;
await lanDisconnect();
resolvePoll({epoch:'old',receiving:true,dropped:0,entries:[{id:2,text:'stale'}]});await poll;
if(lanConnected || lanReceiving || lanEntries.some(e=>e.text==='stale'))throw Error('Stale poll restored session');
busy=true;lanConnected=true;lanControls();
if(!$('lanConnect').disabled || !$('lanText').disabled)throw Error('LAN controls ignore main job');
})().catch(error=>{console.error(error);process.exitCode=1});
'''
        result = subprocess.run(['node', '-e', harness + script + cases], capture_output=True, text=True, timeout=10)
        self.assertEqual(result.returncode, 0, result.stderr)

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


    def test_manifest_version_changes_only_requested_literal_and_is_atomic(self):
        manifest = self.root / 'Cargo.toml'
        original = b'[package]\nname="test"\nversion = "2.2.4" # retain comment\ndescription="version 2.2.4 remains here"\n[lib]\ncrate-type=["rlib"]\n'
        manifest.write_bytes(original)
        gui.set_version(manifest, '2.2.5')
        self.assertEqual(manifest.read_bytes(), original.replace(b'version = "2.2.4"', b'version = "2.2.5"'))
        saved = manifest.read_bytes()
        with patch.object(gui.os, 'replace', side_effect=OSError('no rename')):
            with self.assertRaises(OSError):
                gui.set_version(manifest, '2.2.6')
        self.assertEqual(manifest.read_bytes(), saved)
        self.assertEqual(list(self.root.glob('.workbench-version-*')), [])
        for version in ['../2.2.7', '2.2', '$(touch x)', '2.2.5\n']:
            with self.assertRaises(ValueError):
                gui.set_version(manifest, version)
        self.assertEqual(manifest.read_bytes(), saved)

    def test_build_failure_prevents_upload_and_does_not_fall_back_to_old_release(self):
        with patch.object(gui, 'version', return_value='2.2.5'), patch.object(self.app, 'build_release', side_effect=RuntimeError('build failed')), patch.object(self.app, 'upload_release') as upload:
            with self.assertRaisesRegex(RuntimeError, 'build failed'):
                self.gui.perform({'action': 'ship', 'version': '2.2.5', 'target': 'all', 'ready': True})
            upload.assert_not_called()

    def test_ship_builds_then_previews_plugin_only_without_config_reads(self):
        events = []
        with patch.object(gui, 'version', return_value='2.2.5'), patch.object(sources, 'config_files') as config_read, patch.object(self.app, 'build_release', side_effect=lambda *a: events.append('build')), patch.object(self.app, 'run', side_effect=lambda *a: events.append(a)), patch.object(self.app, 'upload_release', return_value=True) as upload, patch.object(gui, 'set_version') as set_version:
            self.gui.perform({'action': 'ship', 'version': '2.2.5', 'target': 'all', 'ready': True})
        assert events[0] == 'build'
        previews = [event[1] for event in events[1:]]
        assert len(previews) == 2
        assert all('--dry-run' in command and '--replace-sequences' not in command for command in previews)
        config_read.assert_not_called()
        set_version.assert_not_called()
        upload.assert_called_once_with('2.2.5', list(workbench.TARGETS), verify=False)

    def test_upload_passes_only_checked_replacement_parts(self):
        for parts in (('fighters',), ('config',), ('menu',), ('fighters', 'config', 'menu')):
            with self.subTest(parts=parts), patch.object(self.app, 'run'), \
                 patch.object(self.app, 'upload_release', return_value=True) as upload:
                self.gui.perform({'action': 'upload', 'version': '2.2.5', 'target': 'switch2', 'ready': True,
                                  **{'replace_' + part: True for part in parts}})
                assert upload.call_args.kwargs['config_parts'] == list(parts)

    def test_verify_does_not_replace_checked_configuration(self):
        with patch.object(self.app, 'run'), patch.object(self.app, 'upload_release', return_value=True) as upload:
            self.gui.perform({'action': 'verify', 'version': '2.2.5', 'target': 'switch2',
                              'replace_fighters': True, 'replace_config': True, 'replace_menu': True})
        assert upload.call_args.kwargs == {'verify': True}

    def test_folder_preview_and_commit_keep_boolean_menu_form_state(self):
        origin, destination = self.root / 'repo', self.root / 'device'
        for root in (origin, destination):
            root.mkdir()
            (root / 'fighters').mkdir()
            (root / 'config.toml').write_text('[universal.settings]\nenabled=true\n')
            (root / 'fighters/kirby.toml').write_text('[kirby.settings]\nenabled=true\n')
        result = self.gui.perform({'action': 'preview', 'source': 'local', 'destination': 'local',
                                  'source_file': str(origin), 'destination_file': str(destination)})
        assert result['form']['include_menu'] is False
        assert len(result['files']) == 2
        saved = self.gui.perform({'action': 'commit', 'plan_id': self.gui.plan_id, 'confirmed': True})
        assert saved['unchanged']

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
                     patch.object(gui, 'set_version') as set_version, \
                     patch.object(self.app, 'build_release') as build, \
                     patch.object(self.app, 'run') as preview, \
                     patch.object(self.app, 'upload_release') as upload:
                    with self.assertRaisesRegex(ValueError, 'select just its saved route'):
                        self.gui.perform({'action': action, 'version': '2.2.5', 'target': 'all',
                                          'ready': True, 'switch1_host': '10.0.0.2',
                                          'switch2_host': '10.0.0.2', 'switch2_port': switch2_port})
                    for operation in (set_version, build, preview, upload):
                        operation.assert_not_called()

    def test_one_switch_can_build_standard_without_uploading(self):
        with patch.object(gui, 'set_version', return_value={}), \
             patch.object(gui, 'version', return_value='2.2.5'), \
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
        with patch.object(gui, 'version', side_effect=['2.2.5', '9.9.9']), patch.object(self.app, 'build_release'), patch.object(self.app, 'upload_release') as upload:
            with self.assertRaisesRegex(RuntimeError, 'changed during build'):
                self.gui.perform({'action': 'ship', 'version': '2.2.5', 'ready': True})
            upload.assert_not_called()

    def test_sequence_replace_requires_matching_preview_confirmation_and_closed_game(self):
        self.gui.plan = SimpleNamespace(source=SimpleNamespace(kind='local'), destination=SimpleNamespace(kind='switch1'), details=lambda: {})
        self.gui.plan_id = 'preview-id'
        with patch.object(gui.transfer, 'commit', return_value={'verified': True}) as commit:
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
                self.gui.perform({'action': 'helper', 'helper': 'upload_sequences.py', 'arguments': '--replace --smash-closed', 'ready': True})
            run.assert_not_called()
            self.gui.perform({'action': 'helper', 'helper': 'upload_sequences.py', 'arguments': '--help'})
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


EDITED = b"[universal.settings]\nx=1\n[kirby.neutral.a]\nstart_delay=0\nactions=a:4\n[yoshi.roll.p]\nstart_delay=0\nactions=b:4\n"


class BreakdownTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir=Path.cwd())
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'kirby_assist' / 'config.toml'
        (self.source.parent / 'fighters').mkdir(parents=True)
        self.source.write_bytes(b'[universal.settings]\nx=1\n')
        (self.source.parent / 'fighters' / 'yoshi.toml').write_bytes(b'[yoshi.roll.p]\nstart_delay = 0\nactions = \"b:4\"\n')
        (self.source.parent / 'fighters' / 'retired.toml').write_bytes(b'[retired.neutral.a]\nactions=\"wait:0\"\n')
        self.app = workbench.Workbench(History(self.root / 'state'))
        self.gui = gui.Controller(self.app)
        validator = patch.object(gui.transfer, 'validate_sequences')
        validator.start()
        self.addCleanup(validator.stop)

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
        self.assertEqual(set(gui.sources.config_files(self.source)), {"config.toml", "fighters/kirby.toml", "fighters/yoshi.toml"})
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
        with patch.object(gui.transfer, 'read', return_value=self.file.read_bytes()):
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
        universal = source / 'config.toml'
        universal.write_bytes(b'[universal.settings]\nx=1\n')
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
        self.assertEqual(universal.read_bytes(), b'[universal.settings]\nx=1\n')


if __name__ == '__main__':
    with contextlib.redirect_stdout(io.StringIO()):
        unittest.main()


def test_smash_catalog_matches_current_portrait_and_stage_layout(tmp_path):
    assets = tmp_path / 'assets'
    for relative in ('portraits/full/kirby.png', 'portraits/small/squirtle.png',
                     'stages/BattlefieldIconSSBU.png'):
        path = assets / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b'local-placeholder')
    roster = tmp_path / 'crates/kirby_assist_core/src/fighters/fighter_kinds.rs'
    roster.parent.mkdir(parents=True)
    roster.write_text('/// Native fighter-kind ID for Kirby.\npub const KIRBY: i32 = 0x06;\n'
                      + '\n' * 210
                      + "/// Native fighter-kind ID for Squirtle's playable fighter object.\npub const SQUIRTLE_FIGHTER: i32 = 0x6f;\n")
    catalog = gui.smash_asset_catalog(assets, tmp_path)
    assert {fighter['kind']: fighter['path'] for fighter in catalog['fighters']} == {
        6: 'portraits/full/kirby.png', 111: 'portraits/small/squirtle.png'}
    assert catalog['stages'] == [{'name': 'Battlefield', 'path': 'stages/BattlefieldIconSSBU.png'}]
