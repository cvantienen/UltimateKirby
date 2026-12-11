"""Bounded UDP and editor-framing peer simulations; no Switch, DNS, proxy or Rust build."""
import json
import socket
import threading
import time
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

import fighter_editor
from unittest.mock import patch

from workbench import LanClient, BrokerEditorPeer, lan_endpoint


def reply(body, status=200, headers=b'', length=None):
    if isinstance(body, dict):
        body = json.dumps(body).encode()
    return (f'HTTP/1.1 {status} Test\r\nContent-Length: {len(body) if length is None else length}\r\nConnection: close\r\n'.encode()
            + headers + b'\r\n' + body)


class Peer:
    def __init__(self, response):
        self.response = response
        self.sent = b''
        self.address = None
        self.timeouts = []

    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass

    def settimeout(self, value):
        self.timeouts.append(value)

    def connect(self, address):
        self.address = address

    def sendall(self, body):
        self.sent += body

    def recv(self, size):
        data, self.response = self.response[:size], self.response[size:]
        return data


class LanTests(unittest.TestCase):
    def setUp(self):
        self.client = LanClient()
        self.peers = []
        self.responses = []
        def factory(*args):
            self.assertEqual(len(args), 2)
            peer = Peer(self.responses.pop(0))
            self.peers.append(peer)
            return peer
        self.patch = patch('workbench.BrokerEditorPeer', side_effect=factory)
        self.patch.start()
        self.addCleanup(self.patch.stop)
        dns = patch('socket.getaddrinfo', side_effect=AssertionError('DNS forbidden'))
        dns.start()
        self.addCleanup(dns.stop)

    def connect(self):
        self.responses.append(reply({'protocol': 2, 'training': True, 'editing': True}))
        return self.client.perform('connect', host='192.168.1.142', port=4244, token='shared-secret-012345678901234567890')

    def load(self, text=b'[unknown.settings]\nvalue=1\n'):
        self.responses.append(reply(text, headers=b'X-Kirby-Revision: AbC123\r\n'))
        return self.client.perform('load')

    def test_editor_peer_never_reconnects_disconnected_shared_broker(self):
        peer = BrokerEditorPeer(lambda: 1, 1024)
        with patch.object(peer.broker, 'connect') as connect, \
             patch.object(peer.broker, 'request', return_value={'connected': False}):
            with self.assertRaisesRegex(RuntimeError, 'reconnect explicitly'):
                peer.connect(('10.0.0.2', 4244))
            connect.assert_not_called()
            peer.allow_connect = True
            with self.assertRaises(RuntimeError):
                peer.connect(('10.0.0.2', 4244))
            connect.assert_called_once_with('10.0.0.2')

    def test_direct_auth_and_timeout_no_proxy_or_dns(self):
        with patch.dict('os.environ', {'HTTP_PROXY': 'http://evil.test', 'ALL_PROXY': 'http://evil.test'}):
            self.connect()
        peer = self.peers[0]
        self.assertEqual(peer.address, ('192.168.1.142', 4244))
        self.assertIn(b'X-Kirby-Token: shared-secret-012345678901234567890\r\n', peer.sent)
        self.assertIn(b'GET /status HTTP/1.1', peer.sent)
        self.assertTrue(all(0 < value <= 12 for value in peer.timeouts))
        self.client.disconnect()
        self.assertEqual(self.client.token, '')
        with self.assertRaisesRegex(RuntimeError, 'Connect explicitly'):
            self.client.perform('logs')
        self.assertEqual(len(self.peers), 1)

    def test_tokenless_udp_default_and_explicit_transport_validation(self):
        for token in [None, '']:
            self.responses.append(reply({'protocol': 2, 'training': True, 'editing': True}))
            arguments = {} if token is None else {'token': token}
            self.client.perform('connect', host='10.0.0.1', port=4244, **arguments)
            self.assertNotIn(b'X-Kirby-Token:', self.peers[-1].sent)
        count = len(self.peers)
        with self.assertRaises(RuntimeError):
            self.client.perform('connect', host='10.0.0.1', port=4244, transport='http')
        self.assertEqual(len(self.peers), count)

    def test_trailing_response_bytes_disconnect(self):
        self.responses.append(reply({'protocol': 2, 'training': True, 'editing': True}) + b'extra')
        with self.assertRaises(RuntimeError):
            self.client.perform('connect', host='10.0.0.1', port=4244)
        self.assertFalse(self.client.connected)

    def test_disconnect_cancels_remaining_fragment_budget(self):
        def factory(remaining, limit):
            self.client.disconnect()
            remaining()
        with patch('workbench.BrokerEditorPeer', side_effect=factory):
            with self.assertRaisesRegex(RuntimeError, 'Session disconnected'):
                self.client.perform('connect', host='10.0.0.1', port=4244)

    def test_network_errors_are_specific_and_redacted(self):
        for exception, message in [(ConnectionRefusedError('secret draft'), 'connection refused'),
                                   (TimeoutError('secret draft'), 'timed out'),
                                   (OSError('secret draft'), 'network connection failed')]:
            with patch('workbench.BrokerEditorPeer', side_effect=exception):
                with self.assertRaisesRegex(RuntimeError, message) as caught:
                    self.client.perform('connect', host='10.0.0.1', port=4244)
            self.assertNotIn('secret draft', str(caught.exception))
            self.assertFalse(self.client.connected)

    def test_broker_session_change_resets_logs_even_when_cursor_increases(self):
        self.connect()
        batches = [
            {'session': 'old', 'entries': [{'id': 3, 'text': 'old'}], 'next': 3, 'dropped': 0},
            {'session': 'new', 'entries': [{'id': 7, 'text': 'new'}], 'next': 7, 'dropped': 0}]
        with patch('workbench_broker.BrokerClient.request', side_effect=batches):
            self.assertFalse(self.client.perform('logs')['restarted'])
            result = self.client.perform('logs')
        self.assertTrue(result['restarted'])
        self.assertEqual(result['entries'], [{'id': 7, 'text': 'new'}])

    def test_invalid_broker_log_cursor_and_entries_cannot_be_normalized(self):
        batches = [
            {'entries': [{'id': 2, 'text': 'past cursor'}], 'next': 1, 'dropped': 0},
            {'entries': [{'id': True, 'text': 'boolean id'}], 'next': 1, 'dropped': 0},
            {'entries': [{'id': 1, 'text': 'boolean cursor'}], 'next': True, 'dropped': 0},
            {'entries': [], 'next': 0, 'dropped': False},
        ]
        for batch in batches:
            with self.subTest(batch=batch):
                self.connect()
                with patch('workbench_broker.BrokerClient.request', return_value=batch):
                    with self.assertRaisesRegex(RuntimeError, 'protocol validation'):
                        self.client.perform('logs')
                self.assertFalse(self.client.connected)
                self.assertEqual(self.client.next, 0)

    def test_disconnected_broker_response_cannot_publish_log_session(self):
        self.connect()
        def request(*args):
            self.client.disconnect()
            return {'session': 'cancelled', 'entries': [], 'next': 9, 'dropped': 0}
        with patch('workbench_broker.BrokerClient.request', side_effect=request):
            with self.assertRaisesRegex(RuntimeError, 'Session disconnected'):
                self.client.perform('logs')
        self.assertIsNone(self.client.log_session)
        self.assertEqual(self.client.next, 0)

    def test_combined_live_editor_is_disabled_before_any_network_request(self):
        self.connect()
        peers = len(self.peers)
        for operation in ('load', 'preview', 'save'):
            with self.assertRaisesRegex(RuntimeError, 'independent TOML'):
                self.client.perform(operation, text='legacy text', confirmed=True)
        self.assertEqual(len(self.peers), peers)
        self.assertTrue(self.client.connected)

    def test_disconnect_after_transport_cannot_publish_session_state(self):
        for operation in ['connect']:
            with self.subTest(operation=operation):
                self.connect()
                def completed_request(*args):
                    self.client.disconnect()
                    if operation == 'connect':
                        return b'{"protocol":2,"training":true,"editing":true}', {}
                    if operation == 'logs':
                        return b'{"next":1,"dropped":0,"entries":[]}', {}
                    return b'[kirby.settings]\nx=1\n', {'x-kirby-revision': 'abc'}
                with patch.object(self.client, '_request', side_effect=completed_request):
                    with self.assertRaisesRegex(RuntimeError, 'Session disconnected'):
                        self.client.perform(operation, host='10.0.0.1', port=4244, token='x' * 32)
                self.assertFalse(self.client.connected)
                self.assertIsNone(self.client.original)
                self.assertIsNone(self.client.revision)
                self.assertEqual(self.client.next, 0)

    def test_status_training_gate_and_response_bounds(self):
        for response in [reply({'protocol': 1, 'training': True, 'editing': True}),
                         reply({'protocol': 2, 'training': False, 'editing': True}),
                         reply({'protocol': True, 'training': True, 'editing': True}),
                         reply(b'', length=8192)]:
            self.responses.append(response)
            with self.assertRaises(RuntimeError):
                self.client.perform('connect', host='10.0.0.1', port=4244,
                                    token='x' * 32)
            self.assertFalse(self.client.connected)
            self.assertEqual(self.client.token, '')

    def test_state_lock_is_not_held_by_slow_lan_request(self):
        self.connect()
        self.assertTrue(self.client.lock.acquire(False))
        try:
            self.assertIsNone(self.client.perform('logs', background=True))
            self.assertTrue(self.client.connected)
            self.client.disconnect()
            self.assertFalse(self.client.connected)
        finally:
            self.client.lock.release()

    def test_reject_public_dns_and_header_injection_without_socket(self):
        for host in ['localhost', '8.8.8.8', '127.0.0.1', '169.254.1.1', '::1', 'https://192.168.1.1']:
            with self.assertRaises(ValueError):
                lan_endpoint(host, 4244)
        for token in ['x\r\nHost: evil', 'with space', 'é']:
            with self.assertRaises(RuntimeError):
                self.client.perform('connect', host='10.0.0.1', port=4244, token=token)
        self.assertEqual(self.peers, [])


