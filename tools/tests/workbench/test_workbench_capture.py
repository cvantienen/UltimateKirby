"""Capture regressions using synthetic streams and temporary files only."""
import json
from pathlib import Path
import tempfile
import threading
import unittest
from unittest.mock import patch

from workbench import LanClient
from workbench_capture import append_record, BatchedCapture, LiveLogs, tail


class CaptureTests(unittest.TestCase):
    def setUp(self):
        network = patch('socket.socket', side_effect=AssertionError('Network forbidden in capture tests'))
        network.start()
        self.addCleanup(network.stop)

    def test_append_sync_and_bounded_tail_survive_reopen(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'logs' / 'diagnostic.txt'
            with patch('workbench_capture.os.fsync', wraps=__import__('os').fsync) as sync:
                append_record(path, {'text': 'first\nrecord Ω'})
                append_record(path, {'text': 'second'})
                self.assertEqual(sync.call_count, 4)
            rows = [json.loads(line) for line in path.read_text().splitlines()]
            self.assertEqual([row['text'] for row in rows], ['first\nrecord Ω', 'second'])
            limited = tail(path, limit=24)
            self.assertTrue(limited['truncated'])
            self.assertEqual(json.loads(limited['text']), {'text': 'second'})
            self.assertEqual(tail(path)['bytes'], path.stat().st_size)
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_raw_capture_batches_durable_writes_by_stream_off_receiver(self):
        with tempfile.TemporaryDirectory() as directory:
            calls = []
            def writer(path, record):
                calls.append((path.name, len(record['records']), threading.current_thread().name))
                append_record(path, record)
            capture = BatchedCapture(directory, writer=writer, batch_size=256, interval=10)
            self.assertFalse(capture.snapshot()['enabled'])
            capture.configure(True)
            for index in range(100):
                capture.submit({'family': 'ASLG' if index % 2 else 'ASDT', 'sequence': index})
            capture.stop()
            self.assertEqual(sorted((name, count) for name, count, _ in calls),
                             [('diagnostic-stream.txt', 50), ('telemetry.txt', 50)])
            self.assertTrue(all(name == 'workbench-capture' for _, _, name in calls))
            self.assertEqual(capture.snapshot()['written'], 100)
            self.assertEqual(capture.snapshot()['dropped'], 0)
            records = json.loads((Path(directory) / 'telemetry.txt').read_text())['records']
            self.assertEqual(len(records), 50)
            self.assertTrue(all(record['received_unix_us'] > 1_000_000_000_000_000 for record in records))
            self.assertFalse(capture.thread.is_alive())

    def test_capture_dequeue_does_not_reserialize_under_queue_lock(self):
        calls = []
        capture = BatchedCapture(writer=lambda path, record: calls.append(record), interval=10)
        with capture.condition:
            capture.enabled = True
            capture.submit({'family': 'ASDT', 'decoded': {'text': 'Ω' * 100}})
            self.assertGreater(capture.queued_bytes, 0)
            capture.stopping = True
        with patch('workbench_capture.json.dumps', side_effect=AssertionError('dequeue must reuse recorded sizes')):
            capture._run()
        self.assertEqual(capture.queued_bytes, 0)
        self.assertEqual(len(capture.queue_sizes), 0)
        self.assertEqual(capture.written, 1)
        self.assertEqual(len(calls), 1)

    def test_raw_capture_queue_overload_and_write_failure_are_reported(self):
        entered = threading.Event()
        release = threading.Event()
        def writer(path, record):
            entered.set()
            release.wait(timeout=2)
            raise OSError('disk full')
        with tempfile.TemporaryDirectory() as directory:
            capture = BatchedCapture(directory, writer=writer, capacity=4, batch_size=4)
            capture.configure(True)
            try:
                for index in range(4):
                    capture.submit({'family': 'ASLG', 'sequence': index})
                self.assertTrue(entered.wait(timeout=1))
                for index in range(6):
                    capture.submit({'family': 'ASLG', 'sequence': index + 4})
                self.assertEqual(capture.snapshot()['queued'], 4)
                self.assertEqual(capture.snapshot()['dropped'], 2)
            finally:
                release.set()
                capture.stop()
            self.assertEqual(capture.snapshot()['dropped'], 10)
            self.assertIn('write failed', capture.snapshot()['error'])
            self.assertEqual(capture.snapshot()['written'], 0)

    def test_text_capture_no_backlog_and_byte_overflow_are_explicit(self):
        capture = BatchedCapture(writer=lambda *args: None, interval=10)
        self.assertFalse(capture.submit({'family': 'ASLG', 'decoded': {'text': 'not captured'}}))
        self.assertEqual(capture.snapshot()['uncaptured_text'], 1)
        with capture.condition:
            capture.enabled = True
            self.assertTrue(capture.submit({'family': 'ASLG', 'decoded': {'text': 'full Ω' * 2000}}))
            self.assertEqual(capture.queue[0]['uncaptured_interval']['reports'], 1)
            self.assertEqual(len(capture.queue), 1)
            capture.byte_capacity = capture.queued_bytes
            self.assertFalse(capture.submit({'family': 'ASLG', 'decoded': {'text': 'overflow'}}))
        self.assertEqual(capture.snapshot()['text_unrecoverable'], 1)
        self.assertIn('overflow', capture.snapshot()['error'])

    def test_log_attachment_receives_without_training_editor_access(self):
        client = LanClient(logs_only=True)
        editor = LanClient()
        monitor = LiveLogs(client)
        batch = {'session': 'menu', 'next': 1, 'dropped': 0,
                 'entries': [{'id': 1, 'text': 'menu diagnostic'}]}
        with patch.object(client, '_request', side_effect=AssertionError('No editor requests')), \
             patch('workbench_broker.BrokerClient.connect', return_value={}) as connect, \
             patch('workbench_broker.BrokerClient.request', return_value=batch) as request:
            client.perform('connect', host='10.0.0.2', port=4244)
            self.assertFalse(client.editing)
            self.assertFalse(editor.connected)
            connect.assert_called_once_with('10.0.0.2')
            monitor.configure(True)
            editor.disconnect()
            monitor.poll()
            request.assert_called_once_with('/api/workbench/logs')
            self.assertEqual(monitor.snapshot()['entries'], batch['entries'])
            self.assertTrue(monitor.snapshot()['receiving'])
            for operation in ('load', 'preview', 'save'):
                with self.subTest(operation=operation), self.assertRaisesRegex(RuntimeError, 'cannot read or write config'):
                    client.perform(operation, text='draft', confirmed=True)
            self.assertTrue(client.connected)
            monitor.configure(False)
            self.assertFalse(monitor.snapshot()['receiving'])

    def test_log_view_attachment_cannot_reconnect_a_lost_broker(self):
        client = LanClient(logs_only=True)
        with patch('workbench_broker.BrokerClient.request', return_value={'connected': False}), \
             patch('workbench_broker.BrokerClient.connect') as connect:
            with self.assertRaisesRegex(RuntimeError, 'Connect the Switch explicitly'):
                client.perform('connect', host='10.0.0.2', port=4244, attach_only=True)
            connect.assert_not_called()
        self.assertFalse(client.connected)

    def test_log_attachment_still_validates_endpoint_and_requires_explicit_attach(self):
        client = LanClient(logs_only=True)
        with patch('workbench_broker.BrokerClient.connect') as connect:
            with self.assertRaisesRegex(RuntimeError, 'Connect explicitly'):
                client.perform('logs')
            for host, port in [('8.8.8.8', 4244), ('localhost', 4244), ('10.0.0.2', 5000)]:
                with self.subTest(host=host, port=port), self.assertRaises(RuntimeError):
                    client.perform('connect', host=host, port=port)
            connect.assert_not_called()
        with patch('workbench_broker.BrokerClient.connect', side_effect=RuntimeError('Broker unavailable')):
            with self.assertRaisesRegex(RuntimeError, 'Broker unavailable'):
                client.perform('connect', host='10.0.0.2', port=4244)
        self.assertFalse(client.connected)

    def test_native_batch_is_saved_before_cursor_is_published(self):
        client = LanClient()
        client.connected = True
        client.host, client.port = '192.168.1.10', 4242
        with tempfile.TemporaryDirectory() as directory:
            client.capture_path = Path(directory) / 'diagnostic.txt'
            batch = {'entries': [{'id': 1, 'text': 'mapper input'}], 'next': 1, 'dropped': 0}
            with patch('workbench_broker.BrokerClient.request', return_value=batch):
                client.perform('logs')
            self.assertEqual(client.next, 1)
            self.assertEqual(json.loads(client.capture_path.read_text())['entries'], batch['entries'])
            batch['entries'][0]['id'] = batch['next'] = 2
            with patch('workbench_broker.BrokerClient.request', return_value=batch), \
                 patch('workbench_capture.append_record', side_effect=OSError('disk full')):
                with self.assertRaisesRegex(RuntimeError, 'without advancing'):
                    client.perform('logs')
            self.assertFalse(client.connected)
            self.assertEqual(len(client.capture_path.read_text().splitlines()), 1)

    def test_diagnostic_capture_preserves_transport_identity_and_loss_metadata(self):
        client = LanClient()
        client.connected = True
        client.host, client.port = '192.168.1.10', 4244
        entry = {'id': 1, 'text': 'TEXT LOSS: partial report', 'report': '42',
                 'status': 'partial/unrecoverable', 'truncated': False}
        batch = {'session': '77', 'entries': [entry], 'next': 1, 'dropped': 3}
        with tempfile.TemporaryDirectory() as directory:
            client.capture_path = Path(directory) / 'diagnostic.txt'
            with patch('workbench_broker.BrokerClient.request', return_value=batch):
                result = client.perform('logs')
            saved = json.loads(client.capture_path.read_text())
        self.assertEqual(result['entries'], [entry])
        self.assertEqual(saved['entries'], [entry])
        self.assertEqual(saved['session'], '77')
        self.assertEqual(saved['dropped'], 3)

    def test_receive_is_explicit_and_pausing_preserves_editor_connection(self):
        client = LanClient()
        monitor = LiveLogs(client)
        with self.assertRaisesRegex(RuntimeError, 'Connect'):
            monitor.configure(True)
        client.connected = True
        with patch.object(client, '_request') as request:
            monitor.poll()
            request.assert_not_called()
            monitor.configure(True)
            monitor.configure(False)
            monitor.poll()
            request.assert_not_called()
        self.assertTrue(client.connected)
        self.assertFalse(monitor.snapshot()['receiving'])
        monitor.configure(True)
        client.disconnect()
        client.connected = True
        self.assertFalse(monitor.snapshot()['receiving'])

    def test_background_poll_skips_busy_editor_without_disconnect(self):
        client = LanClient()
        client.connected = True
        monitor = LiveLogs(client)
        monitor.configure(True)
        with patch.object(client, '_request') as request:
            client.lock.acquire()
            try:
                monitor.poll()
            finally:
                client.lock.release()
            request.assert_not_called()
        self.assertTrue(client.connected)
        self.assertEqual(monitor.snapshot()['error'], '')

    def test_disabled_editor_load_does_not_interrupt_log_request(self):
        client = LanClient()
        client.connected = True
        entered = threading.Event()
        release = threading.Event()
        loaded = []
        errors = []
        def broker_request(path):
            self.assertEqual(path, '/api/workbench/logs')
            entered.set()
            release.wait(timeout=2)
            return {'next': 0, 'dropped': 0, 'entries': []}
        def request(method, path, limit):
            self.assertEqual(path, '/sequences')
            return b'[universal.settings]\nenabled=true\n', {'x-kirby-revision': 'abc'}
        def load():
            try:
                loaded.append(client.perform('load'))
            except Exception as error:
                errors.append(error)
        with patch.object(client, '_request', side_effect=request) as editor_request, \
             patch('workbench_broker.BrokerClient.request', side_effect=broker_request):
            logs = threading.Thread(target=lambda: client.perform('logs', background=True))
            logs.start()
            self.assertTrue(entered.wait(timeout=2))
            editor = threading.Thread(target=load)
            editor.start()
            release.set()
            logs.join(timeout=3)
            editor.join(timeout=3)
        self.assertFalse(logs.is_alive())
        self.assertFalse(editor.is_alive())
        self.assertEqual(loaded, [])
        self.assertEqual(len(errors), 1)
        self.assertIsInstance(errors[0], RuntimeError)
        self.assertIn('independent TOML', str(errors[0]))
        editor_request.assert_not_called()
        self.assertTrue(client.connected)

    def test_overlapping_polls_do_not_duplicate_a_batch(self):
        client = LanClient()
        client.connected = True
        monitor = LiveLogs(client)
        monitor.configure(True)
        entered, release = threading.Event(), threading.Event()
        batch = {'entries': [{'id': 1, 'text': 'one'}], 'dropped': 0, 'restarted': False}
        def perform(*args, **kwargs):
            entered.set()
            release.wait(timeout=2)
            return batch
        with patch.object(client, 'perform', side_effect=perform) as request:
            worker = threading.Thread(target=monitor.poll)
            worker.start()
            try:
                self.assertTrue(entered.wait(timeout=2))
                monitor.poll()
            finally:
                release.set()
                worker.join(timeout=3)
            self.assertEqual(request.call_count, 1)
        self.assertFalse(worker.is_alive())
        self.assertEqual(monitor.snapshot()['entries'], batch['entries'])

    def test_pause_and_resume_reject_inflight_poll_from_previous_receive_epoch(self):
        client = LanClient()
        client.connected = True
        monitor = LiveLogs(client)
        monitor.configure(True)
        def perform(*args, **kwargs):
            monitor.configure(False)
            monitor.configure(True)
            return {'entries': [{'id': 1, 'text': 'old poll'}], 'dropped': 0, 'restarted': False}
        with patch.object(client, 'perform', side_effect=perform):
            monitor.poll()
        self.assertEqual(monitor.snapshot()['entries'], [])
        self.assertTrue(monitor.snapshot()['receiving'])
        monitor.stop()

    def test_old_poll_error_cannot_replace_new_session_state(self):
        client = LanClient()
        client.connected = True
        monitor = LiveLogs(client)
        monitor.configure(True)
        def perform(*args, **kwargs):
            client.disconnect()
            client.connected = True
            monitor.configure(True)
            raise RuntimeError('old session failed')
        with patch.object(client, 'perform', side_effect=perform):
            monitor.poll()
        self.assertEqual(monitor.snapshot()['error'], '')
        self.assertTrue(monitor.snapshot()['receiving'])

    def test_background_drain_retains_view_and_resets_on_session_change(self):
        client = LanClient()
        client.connected = True
        monitor = LiveLogs(client)
        monitor.configure(True)
        batches = [
            {'entries': [{'id': 3, 'text': 'first'}], 'next': 3, 'dropped': 0},
            {'entries': [{'id': 4, 'text': 'second'}], 'next': 4, 'dropped': 2},
            {'entries': [{'id': 1, 'text': 'new session'}], 'next': 1, 'dropped': 0}]
        with patch('workbench_broker.BrokerClient.request', side_effect=batches):
            monitor.poll()
            monitor.poll()
            self.assertEqual([e['text'] for e in monitor.snapshot()['entries']], ['first', 'second'])
            epoch = monitor.snapshot()['epoch']
            monitor.poll()
        self.assertGreater(monitor.snapshot()['epoch'], epoch)
        self.assertEqual(monitor.snapshot()['entries'], [{'id': 1, 'text': 'new session'}])


if __name__ == '__main__':
    unittest.main()
