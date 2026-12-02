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

    def test_packaged_view_uses_bundled_html_without_source_checkout(self):
        import tempfile
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'workbench_ui').mkdir()
            (root / 'workbench_ui' / 'telemetry_viewer.html').write_bytes(b'<main>Bundled viewer</main>')
            viewer = TelemetryViewer(root / 'missing-project')
            viewer.ready = True
            with patch('workbench_telemetry.tool_paths.resource_root', return_value=root):
                self.assertEqual(viewer.request('/')[2], b'<main>Bundled viewer</main>')
            self.assertEqual(viewer.snapshot()['url'], '/telemetry/')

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

class TelemetrySchemaTests(unittest.TestCase):
    def test_typed_values_preserve_missing_signed_and_exact_bits(self):
        from workbench_schema import detail_values
        words = [None] * 64
        words[0] = (1 << 64) - 1
        words[3] = (1 << 64) - 2
        words[4] = 0x3fc00000
        values = detail_values(0, words)
        self.assertEqual(values[0]['display'], '-1')
        self.assertIsNone(values[1])
        self.assertEqual(values[3]['raw'], str((1 << 64) - 2))
        self.assertIsNone(values[3]['numeric'])
        self.assertEqual(values[4]['numeric'], 1.5)
        words[4] = 0x7f800000
        self.assertIsNone(detail_values(0, words)[4])

    def test_feature_target_and_commitment_preserve_unknown_vs_observed(self):
        from workbench_schema import detail_values, schema
        words = [None] * 64
        self.assertEqual([field['name'] for field in schema()['feature'][5:7]],
                         ['target_object', 'committed'])
        self.assertEqual(detail_values(11, words)[5:7], [None, None])
        words[5], words[6] = 0x1234, 0
        values = detail_values(11, words)
        self.assertEqual(values[5]['display'], '0x0000000000001234')
        self.assertEqual(values[6]['display'], 'false')

    def test_feature_labels_require_complete_valid_utf8(self):
        from workbench_schema import detail_labels
        words = [None] * 64
        payload = 'mode 🦀'.encode().ljust(96, b'\0')
        words[8:20] = [int.from_bytes(payload[i:i+8], 'little') for i in range(0, 96, 8)]
        self.assertEqual(detail_labels(11, words), {'mode': 'mode 🦀', 'recipe': None})
        words[9] = None
        self.assertIsNone(detail_labels(11, words)['mode'])
        self.assertEqual(detail_labels(0, words), {})
