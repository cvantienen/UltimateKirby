"""Unified broker protocol tests using injected in-memory UDP, never a device."""
import queue
import socket
import struct
import threading
import time
import unittest
from unittest.mock import Mock, patch

import workbench
from workbench_local_broker import LocalBroker
from workbench_wire import decode, editor_packet, heartbeat, MAX_MESSAGE

HOST = '192.168.1.20'
PEER = (HOST, 4244)


def switch_heartbeat(sequence=1, session=77, ack=1, echoed=123):
    return struct.pack('!4sBBBB7Q', b'ASMS', 1, 2, 0, 0, session, sequence, 456, ack, echoed, 1, 0)


def log_packet(sequence=1, session=77, text=b'menu event', flags=0):
    return b'ASLG' + struct.pack('<4H3Q', 1, flags, 36 + len(text), len(text), session, sequence, 3) + text


def detail_packet(sequence=1, *, envelope=2, group=0, dropped=0, object_id=3):
    inner = struct.pack('<HHQQQIIiQQ', 2, group, 77, sequence, 123, object_id, 0, 6, dropped, 1)
    inner += struct.pack('<Q', sequence) + bytes(32)
    return b'ASDT' + bytes((envelope, 0)) + struct.pack('!HQQ', len(inner), 77, sequence) + inner


def reliable_packet(text, part=0, report=1, session=77, recording=1):
    payload = text[part * 1024:(part + 1) * 1024]
    parts = max(1, (len(text) + 1023) // 1024)
    return (b'ASLG' + struct.pack('<4H3QIHHQ', 2, 0, 56 + len(payload), len(payload),
            session, report, 0, len(text), part, parts, recording) + bytes(4) + payload)


class MemorySocket:
    def __init__(self):
        self.sent = []
        self.incoming = queue.Queue()
        self.closed = False
        self.bound = None
        self.timeout = .01
        self.on_send = None

    def setsockopt(self, *args):
        self.options = args

    def bind(self, address):
        self.bound = address

    def settimeout(self, timeout):
        self.timeout = timeout

    def sendto(self, data, address):
        if self.closed:
            raise OSError('closed')
        self.sent.append((data, address))
        if self.on_send:
            self.on_send(data, address)
        return len(data)

    def recvfrom(self, size):
        try:
            return self.incoming.get(timeout=self.timeout)
        except queue.Empty:
            raise socket.timeout() from None

    def close(self):
        self.closed = True


class CodecTests(unittest.TestCase):
    def test_heartbeat_and_log_exact_direction_bounds_and_utf8(self):
        self.assertEqual(decode(switch_heartbeat())['session'], 77)
        self.assertEqual(decode(log_packet())['text'], 'menu event')
        for bad in (heartbeat(1, 1, 1), switch_heartbeat() + b'x', log_packet(text=b'\xff'),
                    log_packet(flags=2), log_packet(session=0), log_packet(text=b'x' * 1025)):
            with self.subTest(magic=bad[:4]), self.assertRaises(ValueError):
                decode(bad)

    def test_sparse_details_round_trip_identity_and_exact_words(self):
        words = [2**64 - 1, 0x3f800000]
        inner = struct.pack('<HHQQQIIiQQ', 2, 10, 77, 9, 2**60, 3, 0, -1, 4, 5)
        inner += struct.pack('<2Q', *words) + bytes(32)
        wire = b'ASDT\x01\0' + struct.pack('!HQQ', len(inner), 77, 9) + inner
        result = decode(wire)
        self.assertEqual(result['raw_values'][:3], [words[0], None, words[1]])
        self.assertEqual(result['sample_us'], 2**60)
        self.assertEqual(result['kind'], -1)
        for offset in (6, 8, 32, len(wire) - 1):
            bad = bytearray(wire)
            bad[offset] ^= 1
            with self.subTest(offset=offset), self.assertRaises(ValueError):
                decode(bad)

    def test_context_and_fighter_frames(self):
        context = bytearray(64)
        struct.pack_into('!4sBBBBQQQIIIIi', context, 0, b'ASCT', 1, 2, 0, 0, 77, 2, 50, 1, 1, 0, 2, -1)
        self.assertEqual(decode(context)['values']['stage_identifier'], -1)
        fighter = bytearray(104)
        struct.pack_into('!4sBBBBQQQIIiii5fQIff', fighter, 0, b'ASOB', 2, 2, 0, 0,
                         77, 3, 100, 0, 12, 6, 1, 0, 1., 2., 1., 10., 3., 2**60, 0xffffffff, 0.1, 0.2)
        result = decode(fighter)
        self.assertEqual(result['values']['motion'], str(2**60))
        self.assertIsNone(result['values']['remaining_stocks'])
        struct.pack_into('!f', fighter, 52, float('nan'))
        with self.assertRaises(ValueError):
            decode(fighter)

    def test_editor_framing_rejects_unbounded_or_wrong_kind_payload(self):
        self.assertEqual(decode(editor_packet(3, 77, 1, 0, 1, b'body'))['payload'], b'body')
        for packet in (editor_packet(2, 77, 1, 0, 1, b'x'), editor_packet(3, 77, 1, 0, 1),
                       editor_packet(3, 77, 1, 1, 1, b'x'), editor_packet(3, 77, 1, 0, 600, b'x')):
            with self.assertRaises(ValueError):
                decode(packet)


class LoopbackTests(unittest.TestCase):
    def test_real_udp_heartbeat_logs_details_and_editor_without_external_broker(self):
        switch = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        switch.bind(('127.0.0.1', 0))
        switch.settimeout(.05)
        self.addCleanup(switch.close)
        switch_address = switch.getsockname()
        stopped = threading.Event()
        failures = []
        class LoopbackTransport:
            def __init__(self, *args):
                self.socket = socket.socket(*args)
            def setsockopt(self, *args):
                self.socket.setsockopt(*args)
            def bind(self, address):
                self.socket.bind(('127.0.0.1', 0))
            def settimeout(self, value):
                self.socket.settimeout(value)
            def sendto(self, data, address):
                if address != PEER:
                    raise AssertionError('Unexpected non-test target')
                return self.socket.sendto(data, switch_address)
            def recvfrom(self, size):
                data, source = self.socket.recvfrom(size)
                return data, PEER if source == switch_address else source
            def close(self):
                self.socket.close()
        def serve():
            sequence = 0
            try:
                while not stopped.is_set():
                    try:
                        data, address = switch.recvfrom(1201)
                    except socket.timeout:
                        continue
                    if data[:4] == b'ASMS':
                        sequence += 1
                        ack, echoed = struct.unpack_from('!QQ', data, 16)
                        switch.sendto(switch_heartbeat(sequence=sequence, ack=ack, echoed=echoed), address)
                        switch.sendto(log_packet(sequence=sequence, text=b'menu loopback'), address)
                        inner = struct.pack('<HHQQQIIiQQ', 2, 0, 77, sequence, 2**60, 3, 0, 6, 0, 1)
                        inner += struct.pack('<Q', 9) + bytes(32)
                        switch.sendto(b'ASDT\x01\0' + struct.pack('!HQQ', len(inner), 77, sequence) + inner, address)
                    else:
                        packet = decode(data)
                        if packet['kind'] == 1:
                            switch.sendto(editor_packet(2, 77, packet['sequence'], packet['index'], packet['total']), address)
                            if packet['index'] == packet['total'] - 1:
                                switch.sendto(editor_packet(3, 77, packet['sequence'], 0, 1, b'HTTP/1.1 403 Forbidden\r\n\r\n'), address)
            except Exception as error:
                failures.append(error)
        thread = threading.Thread(target=serve)
        thread.start()
        broker = LocalBroker(route_check=lambda host: host, socket_factory=LoopbackTransport)
        try:
            with patch('workbench_local_broker._SHARED', broker):
                client = workbench.LanClient(logs_only=True)
                client.perform('connect', host=HOST, port=4244)
                deadline = time.monotonic() + 2
                while not broker.state()['objects'] and time.monotonic() < deadline:
                    time.sleep(.005)
                state = broker.state()
                self.assertFalse(state['timing']['stale'])
                self.assertEqual(state['objects'][0]['sample_us'], str(2**60))
                self.assertEqual(state['objects'][0]['raw'][0], '9')
                self.assertEqual(client.perform('logs')['entries'][0]['text'], 'menu loopback')
                self.assertEqual(broker.editor(HOST, b'GET /status HTTP/1.1\r\n\r\n', 1), b'HTTP/1.1 403 Forbidden\r\n\r\n')
                self.assertTrue(broker.state()['running'])
        finally:
            broker.disconnect()
            stopped.set()
            thread.join(timeout=1)
        self.assertFalse(thread.is_alive())
        self.assertEqual(failures, [])
        self.assertFalse(broker.state()['running'])


class BrokerTests(unittest.TestCase):
    def setUp(self):
        self.now = 10.
        self.peer = MemorySocket()
        self.route = Mock(return_value=HOST)
        self.broker = LocalBroker(route_check=self.route, socket_factory=lambda *args: self.peer,
                                  clock=lambda: self.now)
        self.addCleanup(self.broker.disconnect)
        forbidden = patch('socket.socket', side_effect=AssertionError('No real sockets'))
        forbidden.start()
        self.addCleanup(forbidden.stop)

    def attach_without_worker(self):
        self.broker.socket = self.peer
        self.broker.target = HOST
        self.broker.started = self.now
        self.broker.pending[1] = (123, self.now)
        self.assertTrue(self.broker.accept(switch_heartbeat(), PEER))

    def test_log_freshness_uses_received_reports_not_heartbeat_or_retained_tail(self):
        self.attach_without_worker()
        self.broker.capture = Mock()
        state = lambda: self.broker.request('/api/workbench/logs')['text_delivery']
        self.assertTrue(state()['stale'])
        self.assertIsNone(state()['age_ms'])
        self.assertTrue(self.broker.accept(reliable_packet(b'current report'), PEER))
        self.assertFalse(state()['stale'])
        self.assertEqual(state()['age_ms'], 0)
        self.now += 2.1
        self.broker.last_heartbeat = self.now
        self.assertTrue(state()['stale'])
        self.assertEqual(len(self.broker.logs), 1)
        self.assertTrue(self.broker.accept(reliable_packet(b'current report'), PEER))
        self.assertTrue(state()['stale'], 'duplicate ACK retry is not a new report')
        self.assertTrue(self.broker.accept(log_packet(sequence=2), PEER))
        self.assertFalse(state()['stale'])
        with self.broker.condition:
            self.broker._close_locked()
        self.assertIsNone(self.broker.last_log_received)

    def test_reliable_text_full_utf8_dedup_and_matching_ack(self):
        self.attach_without_worker()
        self.broker.capture = Mock()
        text = ('x' * 1023 + '🦀' + 'Ω' * 1000).encode()
        self.assertTrue(self.broker.accept(reliable_packet(text), PEER))
        self.assertEqual(len(self.broker.logs), 0)
        self.assertTrue(self.broker.accept(reliable_packet(text), PEER))
        self.assertFalse(self.broker.accept(reliable_packet(text, part=2), PEER))
        for part in (1, 2):
            self.assertTrue(self.broker.accept(reliable_packet(text, part), PEER))
        self.assertEqual(self.broker.logs[0]['text'], text.decode())
        self.assertEqual(self.broker.capture.submit.call_count, 1)
        self.assertTrue(self.broker.accept(reliable_packet(text, 2), PEER))
        self.assertFalse(self.broker.accept(reliable_packet(b'z' * len(text), 2), PEER))
        self.assertEqual(self.broker.capture.submit.call_count, 1)
        ack = self.peer.sent[-1][0]
        self.assertEqual(ack[:8], b'ASLA\x02\0\0\0')
        self.assertEqual(struct.unpack_from('<QQH', ack, 8), (77, 1, 2))

    def test_reconstructed_text_archive_preserves_sender_drop_counter(self):
        self.attach_without_worker()
        self.broker.capture = Mock()
        with self.broker.condition:
            self.broker._append_text(42, 'mode explanation', dropped=7)
        record = self.broker.capture.submit.call_args.args[0]
        self.assertEqual(record['dropped'], 7)
        self.assertEqual(record['session'], '77')
        self.assertEqual(record['report'], '42')
        self.assertEqual(record['decoded']['status'], 'complete')

    def test_reliable_text_partial_timeout_session_and_invalid_frames(self):
        self.attach_without_worker()
        self.broker.capture = Mock()
        text = b'x' * 2050
        self.assertTrue(self.broker.accept(reliable_packet(text), PEER))
        self.now += 1.6
        self.broker._expire_text()
        self.assertEqual(self.broker.text_partial, 1)
        self.assertIn('1024/2050', self.broker.logs[-1]['text'])
        self.assertFalse(self.broker.accept(reliable_packet(text), PEER))
        self.assertFalse(self.broker.accept(reliable_packet(text, report=2, session=78), PEER))
        self.assertTrue(self.broker.accept(reliable_packet(text, report=2), PEER))
        with self.broker.condition:
            self.broker._close_locked('expired')
        self.assertEqual(self.broker.text_partial, 2)
        for bad in (reliable_packet(b'x' * (256 * 1024 + 1)), reliable_packet(text)[:-1]):
            with self.assertRaises(ValueError):
                decode(bad)

    def test_raw_dedicated_sequence_reorder_duplicates_and_staleness(self):
        self.attach_without_worker()
        self.assertTrue(self.broker.accept(detail_packet(1, dropped=4), PEER))
        self.assertTrue(self.broker.accept(log_packet(900), PEER))
        self.assertTrue(self.broker.accept(detail_packet(3, dropped=5), PEER))
        loss = self.broker.state()['raw_delivery']
        self.assertEqual(loss['receiver_gaps_provisional'], 1)
        self.assertEqual(loss['receiver_gaps_confirmed'], 0)
        self.assertEqual(loss['sender_dropped'], 5)
        self.assertTrue(self.broker.accept(detail_packet(2, dropped=4), PEER))
        self.assertEqual(self.broker.state()['objects'][0]['sequence'], '3')
        self.assertFalse(self.broker.accept(detail_packet(2), PEER))
        loss = self.broker.state()['raw_delivery']
        self.assertEqual((loss['receiver_gaps_provisional'], loss['reordered'], loss['duplicates']), (0, 1, 1))
        self.now += .3
        self.assertTrue(self.broker.state()['raw_delivery']['stale'])
        self.assertTrue(self.broker.state()['objects'][0]['stale'])
        self.assertTrue(self.broker.accept(detail_packet(4, group=1), PEER))
        unavailable = bytearray(detail_packet(5))
        struct.pack_into('<Q', unavailable, 72, 0)
        del unavailable[80:88]
        struct.pack_into('!H', unavailable, 6, len(unavailable) - 24)
        self.assertTrue(self.broker.accept(unavailable, PEER))
        self.assertIsNone(self.broker.state()['objects'][-1]['values'][0])
        self.broker.disconnect()
        self.assertTrue(self.broker.state()['raw_delivery']['stale'])
        self.assertEqual(self.broker.state()['objects'], [])
        self.broker.peer_sequence = 0
        self.attach_without_worker()
        self.assertTrue(self.broker.accept(detail_packet(1), PEER))
        self.assertEqual(self.broker.state()['raw_delivery']['receiver_gaps_confirmed'], 0)

    def test_raw_bounded_confirmation_and_legacy_gap_unknown(self):
        self.attach_without_worker()
        self.assertTrue(self.broker.accept(detail_packet(10), PEER))
        self.assertEqual(self.broker.state()['raw_delivery']['receiver_gaps_provisional'], 0)
        self.assertTrue(self.broker.accept(detail_packet(12), PEER))
        self.now += 1.1
        self.assertEqual(self.broker.state()['raw_delivery']['receiver_gaps_confirmed'], 1)
        self.assertFalse(self.broker.accept(detail_packet(11), PEER))
        self.assertTrue(self.broker.accept(detail_packet(10000), PEER))
        tracker = self.broker.raw_tracker
        self.assertLessEqual(len(tracker.seen) + len(tracker.missing), tracker.WINDOW)
        self.assertEqual(tracker.confirmed + len(tracker.missing), 9988)
        self.assertFalse(self.broker.accept(detail_packet(10001, envelope=1), PEER))
        self.broker.disconnect()
        self.broker.peer_sequence = 0
        self.attach_without_worker()
        self.assertTrue(self.broker.accept(detail_packet(1, envelope=1), PEER))
        self.assertTrue(self.broker.accept(detail_packet(900, envelope=1), PEER))
        self.assertIsNone(self.broker.state()['raw_delivery']['receiver_gaps_confirmed'])
        self.assertEqual(decode(detail_packet())['sequence_scope'], 'dedicated')
        self.assertEqual(decode(detail_packet(envelope=1))['sequence_scope'], 'legacy_shared')

    def test_bounded_identity_eviction_preserves_replay_guards_and_resets_with_session(self):
        self.attach_without_worker()
        def observation(object_id, sequence):
            packet = bytearray(104)
            struct.pack_into('!4sBBBBQQQIIiii5fQIff', packet, 0,
                             b'ASOB', 2, 2, 0, 0, 77, sequence, 0, 0, object_id,
                             6, 1, 0, 1., 2., 1., 10., 3., 0, 0xffffffff, 0., 0.)
            return packet
        for identity in range(1, 2051):
            self.assertTrue(self.broker.accept(observation(identity, identity), PEER))
        self.assertEqual(len(self.broker.high_water), 2048)
        self.assertEqual(len(self.broker.objects), 256)
        self.assertFalse(self.broker.accept(observation(1, 1), PEER))
        self.assertFalse(self.broker.accept(observation(3000, 2049), PEER))
        # A retained identity still uses its own watermark, not the family floor.
        self.assertTrue(self.broker.accept(observation(100, 150), PEER))
        self.assertFalse(self.broker.accept(observation(100, 150), PEER))
        self.assertTrue(self.broker.accept(observation(3000, 2051), PEER))
        self.assertTrue(self.broker.accept(observation(1, 2052), PEER))
        self.assertFalse(self.broker.accept(observation(4000, 1), PEER))
        self.broker.disconnect()
        self.assertEqual(self.broker.high_water, {})
        self.assertEqual(self.broker.family_high_water, {})
        self.broker.peer_sequence = 0
        self.attach_without_worker()
        self.assertTrue(self.broker.accept(observation(1, 1), PEER))

    def test_standalone_shared_workflow_disabled_editor_logs_capture_and_roundtrip(self):
        import json
        import tempfile
        from pathlib import Path
        from workbench_capture import BatchedCapture
        from workbench_roundtrip import RoundTripBenchmark
        from workbench_telemetry import TelemetryViewer
        original = b'[universal.settings]\nenabled=true\n'
        uploaded = []
        chunks = {}
        sequence = 0
        def response(body, revision=None):
            headers = b'' if revision is None else b'X-Kirby-Revision: ' + revision + b'\r\n'
            return (b'HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: '
                    + str(len(body)).encode() + b'\r\n' + headers + b'\r\n' + body)
        def on_send(data, address):
            nonlocal sequence
            self.assertEqual(address, PEER)
            if data[:4] == b'ASMS':
                sequence += 1
                ack, echoed = struct.unpack_from('!QQ', data, 16)
                self.broker.accept(switch_heartbeat(sequence=sequence, ack=ack, echoed=echoed), PEER)
                self.broker.accept(log_packet(sequence=sequence, text=b'synthetic game log'), PEER)
                return
            packet = decode(data)
            if packet['kind'] != 1:
                return
            request_chunks = chunks.setdefault(packet['sequence'], {})
            request_chunks[packet['index']] = packet['payload']
            self.broker.accept(editor_packet(2, 77, packet['sequence'], packet['index'], packet['total']), PEER)
            if len(request_chunks) != packet['total']:
                return
            request = b''.join(request_chunks[i] for i in range(packet['total']))
            if request.startswith(b'GET /status '):
                body = json.dumps({'protocol': 2, 'training': True, 'editing': True}).encode()
                result = response(body)
            elif request.startswith(b'GET /sequences '):
                result = response(original, b'abc123')
            else:
                self.assertTrue(request.startswith(b'PUT /sequences '))
                self.assertIn(b'X-Kirby-Revision: abc123\r\n', request)
                uploaded.append(request.split(b'\r\n\r\n', 1)[1])
                result = response(b'{"saved":true,"reloaded":true}')
            self.broker.accept(editor_packet(3, 77, packet['sequence'], 0, 1, result), PEER)
        with tempfile.TemporaryDirectory() as directory:
            self.broker.capture = BatchedCapture(directory)
            self.broker.clock = time.monotonic
            self.peer.on_send = on_send
            factory = Mock(return_value=self.peer)
            self.broker.socket_factory = factory
            with patch('workbench_local_broker._SHARED', self.broker):
                viewer = TelemetryViewer(Path(directory))
                viewer.start()
                self.assertFalse(self.broker.capture.snapshot()['enabled'])
                viewer.request('/capture?enabled=true', method='POST')
                self.assertTrue(self.broker.capture.snapshot()['enabled'])
                factory.assert_not_called()
                self.assertFalse(self.broker.state()['connected'])
                client = workbench.LanClient()
                client.perform('connect', host=HOST, port=4244)
                with patch.object(client, '_request') as editor_request:
                    for operation in ('load', 'preview', 'save'):
                        with self.subTest(operation=operation), self.assertRaisesRegex(RuntimeError, 'independent TOML'):
                            client.perform(operation, text='legacy draft', confirmed=True)
                    editor_request.assert_not_called()
                self.assertTrue(client.connected)
                self.assertEqual(uploaded, [])
                logs = workbench.LanClient(logs_only=True)
                logs.perform('connect', host=HOST, port=4244)
                self.assertTrue(logs.perform('logs')['entries'])
                benchmark = RoundTripBenchmark()
                self.assertGreater(benchmark.start(HOST, rate=100)['sample_count'], 0)
                benchmark.stop()
                viewer.stop()
                factory.assert_called_once_with(socket.AF_INET, socket.SOCK_DGRAM)
                self.assertTrue(self.broker.state()['connected'])
                self.broker.disconnect()
                self.assertTrue(self.peer.closed)
                self.assertIsNone(self.broker.thread)
                self.assertFalse(self.broker.capture.thread.is_alive())
                self.assertGreater(self.broker.capture.snapshot()['written'], 0)
                self.assertTrue((Path(directory) / 'telemetry.txt').is_file())
                with self.assertRaisesRegex(RuntimeError, 'independent TOML'):
                    client.perform('load')
                with self.assertRaisesRegex(RuntimeError, 'connect explicitly'):
                    client.perform('logs')
                factory.assert_called_once()

    def test_offline_smoke_broker_blocks_direct_connections_and_editor(self):
        self.broker.set_offline_smoke(True)
        self.assertTrue(self.broker.state()['offline_smoke'])
        with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
            self.broker.connect(HOST)
        with self.assertRaisesRegex(RuntimeError, 'Offline smoke'):
            self.broker.editor(HOST, b'GET /status HTTP/1.1\r\n\r\n', 1)
        self.route.assert_not_called()
        self.assertFalse(self.peer.sent)
        self.assertIsNone(self.broker.socket)

    def test_benchmark_cannot_create_socket_without_explicit_connect(self):
        from workbench_roundtrip import RoundTripBenchmark
        factory = Mock(return_value=self.peer)
        self.broker.socket_factory = factory
        with patch('workbench_local_broker._SHARED', self.broker):
            benchmark = RoundTripBenchmark()
            with self.assertRaisesRegex(RuntimeError, 'Connect the Switch explicitly'):
                benchmark.start(HOST)
            self.assertFalse(benchmark.running)
            self.assertFalse(self.broker.state()['connected'])
        factory.assert_not_called()

    def test_competing_port_owner_is_not_replaced_or_retried(self):
        with patch.object(self.peer, 'bind', side_effect=OSError('Address already in use')):
            with self.assertRaisesRegex(OSError, 'already in use'):
                self.broker.connect(HOST)
        self.assertTrue(self.peer.closed)
        self.assertIsNone(self.broker.socket)
        self.assertIsNone(self.broker.thread)
        self.assertFalse(self.peer.sent)

    def test_worker_start_failure_releases_owned_port(self):
        with patch('workbench_local_broker.threading.Thread.start', side_effect=RuntimeError('no thread')):
            with self.assertRaisesRegex(RuntimeError, 'no thread'):
                self.broker.connect(HOST)
        self.assertTrue(self.peer.closed)
        self.assertIsNone(self.broker.socket)
        self.assertIsNone(self.broker.thread)
        self.assertIsNone(self.broker.target)

    def test_idle_constructor_no_socket_and_explicit_route_checked_attachment(self):
        self.assertFalse(self.broker.state()['running'])
        self.assertFalse(self.peer.sent)
        with self.assertRaises(ValueError):
            self.broker.connect('8.8.8.8')
        self.route.assert_not_called()
        self.broker.connect(HOST)
        self.assertEqual(self.peer.bound, ('0.0.0.0', 4245))
        self.assertEqual(self.peer.options, (socket.IPPROTO_IP, socket.IP_TTL, 1))
        self.assertTrue(self.route.called)
        with self.assertRaisesRegex(RuntimeError, 'Another Switch'):
            self.broker.connect('192.168.1.21')
        self.broker.disconnect()
        self.assertTrue(self.peer.closed)
        self.assertFalse(self.broker.state()['running'])

    def test_route_failure_prevents_socket_creation(self):
        self.route.side_effect = ValueError('VPN route denied')
        with self.assertRaisesRegex(ValueError, 'VPN'):
            self.broker.connect(HOST)
        self.assertIsNone(self.peer.bound)
        self.assertFalse(self.peer.sent)

    def test_source_ack_session_and_lease_validation(self):
        self.broker.socket, self.broker.target = self.peer, HOST
        self.broker.pending[1] = (123, self.now)
        for packet, peer in [(switch_heartbeat(), (HOST, 5000)), (switch_heartbeat(), ('192.168.1.99', 4244)),
                             (switch_heartbeat(echoed=124), PEER), (log_packet(), PEER)]:
            self.assertFalse(self.broker.accept(packet, peer))
        self.assertEqual(self.broker.session, 0)
        self.assertTrue(self.broker.accept(switch_heartbeat(), PEER))
        self.assertFalse(self.broker.accept(log_packet(session=78), PEER))
        self.assertTrue(self.broker.accept(log_packet(), PEER))
        self.assertFalse(self.broker.accept(log_packet(), PEER))
        self.assertEqual(self.broker.request('/api/workbench/logs')['next'], 1)
        self.now += 3.1
        self.assertFalse(self.broker.accept(log_packet(sequence=2), PEER))
        self.assertTrue(self.broker.state()['timing']['stale'])

    def test_session_change_fails_closed_without_replaying_requests(self):
        self.attach_without_worker()
        self.broker.pending[2] = (321, self.now)
        self.assertFalse(self.broker.accept(switch_heartbeat(sequence=2, session=78, ack=2, echoed=321), PEER))
        self.assertTrue(self.peer.closed)
        self.assertIn('session changed', self.broker.state()['error'])
        self.assertFalse(self.broker.state()['running'])

    def test_bounded_logs_raw_and_gap_counters(self):
        self.attach_without_worker()
        for sequence in range(1, 302):
            self.assertTrue(self.broker.accept(log_packet(sequence=sequence * 2, text=b'x' * 1024, flags=1), PEER))
        state = self.broker.state()
        self.assertLessEqual(len(state['logs']), 256)
        self.assertEqual(state['log_evicted'], 45)
        self.assertEqual(state['log_truncated'], 301)
        self.assertEqual(state['gaps'], 0)
        self.assertEqual(len(self.broker.request('/raw')['entries']), 256)

    def test_worker_renews_heartbeat_and_expires_without_reconnect(self):
        self.broker.connect(HOST)
        deadline = time.monotonic() + 1
        while not self.peer.sent and time.monotonic() < deadline:
            time.sleep(.005)
        self.assertTrue(self.peer.sent)
        data = self.peer.sent[0][0]
        ack, echoed = struct.unpack_from('!QQ', data, 16)
        self.peer.incoming.put((switch_heartbeat(ack=ack, echoed=echoed), PEER))
        deadline = time.monotonic() + 1
        while not self.broker.session and time.monotonic() < deadline:
            time.sleep(.005)
        self.assertEqual(self.broker.session, 77)
        self.now += .1
        deadline = time.monotonic() + 1
        while len(self.peer.sent) < 2 and time.monotonic() < deadline:
            time.sleep(.005)
        self.assertGreaterEqual(len(self.peer.sent), 2)
        self.now += 3.1
        self.broker.thread.join(timeout=1)
        self.assertFalse(self.broker.state()['running'])
        self.assertIn('lease expired', self.broker.state()['error'])

    def test_editor_stop_wait_retries_and_assembles_response_once(self):
        self.attach_without_worker()
        self.broker.clock = time.monotonic
        self.broker.last_heartbeat = time.monotonic()
        request = b'PUT /sequences HTTP/1.1\r\n\r\n' + b'x' * 1500
        response = b'HTTP/1.1 200 OK\r\n' + b'y' * 1200
        attempts = {}
        def on_send(data, address):
            packet = decode(data)
            if packet['kind'] == 1:
                index = packet['index']
                attempts[index] = attempts.get(index, 0) + 1
                if index == 0 and attempts[index] == 1:
                    return
                if index != packet['total'] - 1:
                    self.broker.accept(editor_packet(2, 77, packet['sequence'], index, packet['total']), PEER)
                if index == packet['total'] - 1:
                    self.broker.accept(editor_packet(3, 77, packet['sequence'], 0, 2, response[:1024]), PEER)
            elif packet['kind'] == 4 and packet['index'] == 0:
                self.broker.accept(editor_packet(3, 77, packet['sequence'], 1, 2, response[1024:]), PEER)
        self.peer.on_send = on_send
        self.assertEqual(self.broker.editor(HOST, request, 2), response)
        self.assertEqual(attempts, {0: 2, 1: 1})
        ids = {decode(data)['sequence'] for data, _ in self.peer.sent}
        self.assertEqual(len(ids), 1)
        self.assertTrue(self.broker.accept(editor_packet(3, 77, self.broker.transaction, 1, 2, response[1024:]), PEER))

    def test_editor_rejects_nonfinite_timeout_before_sending(self):
        self.attach_without_worker()
        for timeout in (float('nan'), float('inf'), -float('inf')):
            with self.subTest(timeout=timeout), self.assertRaisesRegex(ValueError, 'finite'):
                self.broker.editor(HOST, b'request', timeout)
        self.assertEqual(self.peer.sent, [])
        self.assertEqual(self.broker.transaction, 0)

    def test_slow_route_check_cannot_send_after_lease_expiry(self):
        def slow_route(host):
            self.now += 3.1
        with patch('workbench_local_broker.threading.Thread'):
            self.broker.connect(HOST)
        self.route.side_effect = slow_route
        self.broker._run(self.peer)
        self.assertEqual(self.peer.sent, [])
        self.assertIn('lease expired', self.broker.state()['error'])

    def test_broker_operations_validate_body_and_editor_encoding(self):
        for body in (None, [], 'request'):
            with self.subTest(body=body), self.assertRaises(ValueError):
                self.broker.request('/api/workbench/connect', 'POST', body)
        for request in (None, [], 42):
            with self.subTest(request=request), self.assertRaises(ValueError):
                self.broker.request('/api/workbench/editor', 'POST', {'target': HOST, 'request': request})

    def test_editor_timeout_does_not_start_new_transaction(self):
        self.attach_without_worker()
        self.broker.clock = time.monotonic
        self.broker.last_heartbeat = time.monotonic()
        with self.assertRaisesRegex(RuntimeError, 'never retry a save automatically'):
            self.broker.editor(HOST, b'PUT /sequences HTTP/1.1\r\n\r\nx', .02)
        self.assertEqual(self.broker.transaction, 1)
        self.assertIsNone(self.broker.active)
        self.assertEqual({decode(data)['sequence'] for data, _ in self.peer.sent}, {1})
        with self.assertRaises(ValueError):
            self.broker.editor(HOST, b'x' * (MAX_MESSAGE + 1), .02)
