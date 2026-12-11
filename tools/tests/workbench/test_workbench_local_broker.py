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


    def test_editor_framing_rejects_unbounded_or_wrong_kind_payload(self):
        self.assertEqual(decode(editor_packet(3, 77, 1, 0, 1, b'body'))['payload'], b'body')
        for packet in (editor_packet(2, 77, 1, 0, 1, b'x'), editor_packet(3, 77, 1, 0, 1),
                       editor_packet(3, 77, 1, 1, 1, b'x'), editor_packet(3, 77, 1, 0, 600, b'x')):
            with self.assertRaises(ValueError):
                decode(packet)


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
        for packet, peer in [(switch_heartbeat(), (HOST, 5000)),
                             (switch_heartbeat(), ('192.168.1.99', 4244)),
                             (switch_heartbeat(echoed=124), PEER)]:
            self.assertFalse(self.broker.accept(packet, peer))
        self.assertEqual(self.broker.session, 0)
        self.assertTrue(self.broker.accept(switch_heartbeat(), PEER))
        self.now += 3.1
        self.assertFalse(self.broker.accept(editor_packet(2, 77, 1, 0, 1), PEER))
        self.assertTrue(self.broker.state()['timing']['stale'])

    def test_session_change_fails_closed_without_replaying_requests(self):
        self.attach_without_worker()
        self.broker.pending[2] = (321, self.now)
        self.assertFalse(self.broker.accept(switch_heartbeat(sequence=2, session=78, ack=2, echoed=321), PEER))
        self.assertTrue(self.peer.closed)
        self.assertIn('session changed', self.broker.state()['error'])
        self.assertFalse(self.broker.state()['running'])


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
