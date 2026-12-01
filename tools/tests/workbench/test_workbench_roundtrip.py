"""Shared heartbeat view regressions; no production UDP ports are opened."""
import unittest
from unittest.mock import Mock
from workbench_roundtrip import RoundTripBenchmark


class BenchmarkTests(unittest.TestCase):
    def test_shared_metrics_and_detach_never_stop_broker(self):
        client = RoundTripBenchmark()
        client.broker = Mock()
        client.broker.request.return_value = {'timing': {'rttSamples': [2, 20, 4], 'sent': 10, 'received': 8, 'observedGaps': 2}}
        state = client.start('192.168.1.2', 4244, 100)
        client.broker.request.assert_any_call('/api/workbench/rate', 'POST', {'target': '192.168.1.2', 'rate': 100})
        client.broker.connect.assert_not_called()
        self.assertEqual(state['median_ms'], 4)
        self.assertEqual(state['p99_ms'], 20)
        self.assertEqual(state['observed_gaps'], 2)
        self.assertFalse(client.stop()['running'])
        client.broker.stop.assert_not_called()

    def test_legacy_port_and_invalid_rates_rejected_before_http(self):
        client = RoundTripBenchmark()
        client.broker = Mock()
        for host, port, rate in [('8.8.8.8', 4244, 100), ('192.168.1.2', 4245, 100), ('192.168.1.2', 4244, 59)]:
            with self.assertRaises(ValueError):
                client.start(host, port, rate)
        client.broker.connect.assert_not_called()
