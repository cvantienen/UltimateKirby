"""Read bounded ASMS timing from the shared broker without sending separate probes."""

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths

import math
from lan_network import private_ipv4
from workbench_broker import BrokerClient


def summary(state):
    def ms(key):
        value = state.get(key)
        return '—' if value is None else f'{value:.3f}'
    return (f"{state['status']} · {state.get('endpoint') or 'no endpoint'}\n"
            f"Sent {state['sent']} · Returned {state['received']} · Observed gaps {state.get('observed_gaps', 0)} · Pending {state['pending']}\n"
            f"RTT ms: median {ms('median_ms')} · p95 {ms('p95_ms')} · p99 {ms('p99_ms')} · max {ms('max_ms')}\n"
            f"Recent ≤16.67 ms: {ms('under_frame_percent')}% · Jitter {ms('jitter_ms')} ms · "
            f"Returned {state['receive_rate']:.1f}/s · Permanent loss unknown\n"
            "RTT includes both network directions and scheduling; not one-way latency or game input timing.")


class RoundTripBenchmark:
    """Observe heartbeat timing while all desktop clients share its socket."""
    def __init__(self):
        self.broker = BrokerClient()
        self.running = False
        self.endpoint = ''
        self.rate = 1000
        self.metrics = {}

    def start(self, host, port=4244, rate=1000):
        host = private_ipv4(host)
        if isinstance(port, bool) or str(port) != '4244' or isinstance(rate, bool) or not str(rate).isdecimal() or not 60 <= int(rate) <= 1000:
            raise ValueError('Unified Switch UDP endpoint is 4244; choose 60–1000 heartbeat packets/sec')
        if self.running:
            raise RuntimeError('Stop the current benchmark view first')
        self.broker.request('/api/workbench/rate', 'POST', {'target': host, 'rate': int(rate)})
        self.endpoint, self.rate, self.running = f'{host}:4244', int(rate), True
        return self.snapshot()

    def stop(self):
        self.running = False
        return self.snapshot()

    def snapshot(self):
        if self.running:
            self.metrics = self.broker.request('/api/workbench/state')['timing']
        metrics = self.metrics
        values = sorted(metrics.get('rttSamples', []))
        def percentile(p):
            return values[max(0, math.ceil(len(values) * p) - 1)] if values else None
        sent, received = metrics.get('sent', 0), metrics.get('received', 0)
        return dict(status=('Following shared ASMS heartbeat' if self.running else 'View stopped'), endpoint=self.endpoint,
                    running=self.running, rate=self.rate, sent=sent, received=received,
                    observed_gaps=metrics.get('observedGaps', 0), lost=0, pending=metrics.get('pending', 0), send_errors=0, late=0,
                    median_ms=percentile(.5), p95_ms=percentile(.95), p99_ms=percentile(.99),
                    max_ms=max(values) if values else None, sample_count=len(values),
                    under_frame_percent=100 * sum(v <= 1000 / 60 for v in values) / len(values) if values else None,
                    jitter_ms=metrics.get('jitterMs'), loss_percent=0, receive_rate=metrics.get('receivePps', 0),
                    payload_kib_per_second=(metrics.get('sendBytesPerSecond', 0) + metrics.get('receiveBytesPerSecond', 0)) / 1024)

