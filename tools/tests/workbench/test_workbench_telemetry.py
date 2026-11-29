"""Detailed viewer attaches to one broker; no subprocess or UDP receiver lifecycle."""
import json
import unittest
from pathlib import Path
from unittest.mock import Mock
from workbench_telemetry import TelemetryViewer, telemetry_connect_route


class TelemetryViewerTests(unittest.TestCase):
    def test_attach_schema_state_and_detach_leave_broker_running(self):
        viewer = TelemetryViewer(Path('.'))
        viewer.broker = Mock(origin='http://127.0.0.1:8080')
        viewer.broker.request.return_value = {'schema': {'field_count': 64}, 'objects': []}
        self.assertTrue(viewer.start()['ready'])
        self.assertEqual(json.loads(viewer.request('/schema')[2]), {'field_count': 64})
        self.assertEqual(json.loads(viewer.request('/state')[2])['objects'], [])
        viewer.request('/connect?endpoint=192.168.1.2:4244', 'POST')
        viewer.broker.connect.assert_called_once_with('192.168.1.2')
        self.assertFalse(viewer.stop()['ready'])
        viewer.broker.stop.assert_not_called()

    def test_routes_and_old_endpoints_fail_without_broker_calls(self):
        viewer = TelemetryViewer(Path('.'))
        viewer.broker = Mock()
        viewer.ready = True
        for route in ['/arbitrary', '/connect?endpoint=192.168.1.2:4243', '/connect?endpoint=127.0.0.1:4244']:
            with self.assertRaises(ValueError):
                viewer.request(route, 'POST')
        viewer.broker.connect.assert_not_called()
        self.assertEqual(telemetry_connect_route('/connect?endpoint=192.168.1.2%3A4244'), '/connect?endpoint=192.168.1.2:4244')

    def test_missing_broker_error_does_not_claim_readiness(self):
        viewer = TelemetryViewer(Path('.'))
        viewer.broker = Mock()
        viewer.broker.request.side_effect = RuntimeError('Start shared broker')
        with self.assertRaisesRegex(RuntimeError, 'Start shared broker'):
            viewer.start()
        self.assertFalse(viewer.snapshot()['ready'])

class BrokerClientTests(unittest.TestCase):
    def test_loopback_url_guard_and_capability_requests_ignore_proxies(self):
        from workbench_broker import BrokerClient
        from unittest.mock import patch
        for url in ['http://localhost:8080', 'https://127.0.0.1:8080', 'http://127.0.0.1:8080/arbitrary', 'http://user@127.0.0.1:8080']:
            with patch.dict('os.environ', {'KIRBY_BROKER_URL': url}), self.assertRaises(ValueError):
                BrokerClient()
        broker = BrokerClient()
        connection = Mock()
        response = connection.getresponse.return_value
        response.status = 200
        response.read.side_effect = [b'<meta name="autosmash-capability" content="' + b'a' * 64 + b'">', b'{"objects":[]}']
        with patch('workbench_broker.http.client.HTTPConnection', return_value=connection) as create, patch.dict('os.environ', {'HTTP_PROXY': 'http://blocked.invalid'}):
            self.assertEqual(broker.request('/api/workbench/state'), {'objects': []})
        self.assertEqual(create.call_args.args, ('127.0.0.1', 8080))
        headers = connection.request.call_args.kwargs['headers']
        self.assertEqual(headers['Origin'], 'http://127.0.0.1:8080')
        self.assertEqual(headers['X-Autosmash-Capability'], 'a' * 64)
