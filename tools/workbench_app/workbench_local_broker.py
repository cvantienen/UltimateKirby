"""One explicitly attached, route-checked UDP mailbox shared by Workbench views."""
import base64
from collections import OrderedDict, deque
import copy
import math
import secrets
import socket
import threading
import time

from lan_network import private_ipv4, require_direct_lan_route
from workbench_capture import BatchedCapture
from workbench_wire import (CHUNK, DESKTOP_PORT, MAX_MESSAGE, SWITCH_PORT,
                            decode, editor_packet, heartbeat)


class LocalBroker:
    def __init__(self, *, route_check=None, socket_factory=None, clock=None, capture=None):
        self.capture = capture if capture is not None else BatchedCapture()
        self.offline_smoke = False
        self.route_check = route_check or require_direct_lan_route
        self.socket_factory = socket_factory or socket.socket
        self.clock = clock or time.monotonic
        self.condition = threading.Condition(threading.RLock())
        self.editor_lock = threading.Lock()
        self.lifecycle_lock = threading.Lock()
        self.socket = None
        self.thread = None
        self.target = None
        self.session = 0
        self.desktop_session = 0
        self.rate = 100
        self.sequence = 0
        self.transaction = 0
        self.received = 0
        self.peer_sequence = 0
        self.peer_timestamp = 0
        self.last_heartbeat = None
        self.started = 0
        self.error = ''
        self.pending = OrderedDict()
        self.high_water = OrderedDict()
        self.family_high_water = {}
        self.rtts = deque(maxlen=4096)
        self.logs = deque(maxlen=2048)
        self.log_bytes = 0
        self.log_dropped = 0
        self.log_next = 0
        self.raw = deque(maxlen=256)
        self.raw_id = 0
        self.objects = OrderedDict()
        self.active = None
        self.completed = deque(maxlen=64)
        self.log_truncated = self.log_evicted = self.gaps = 0
        self.traffic = deque(maxlen=10000)
        self.sent_traffic = deque(maxlen=10000)

    def set_offline_smoke(self, enabled):
        with self.lifecycle_lock:
            with self.condition:
                if self.socket is not None:
                    raise RuntimeError('Disconnect the broker before changing offline smoke mode')
                self.offline_smoke = bool(enabled)

    def connect(self, host, rate=None):
        if self.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks device connections')
        host = private_ipv4(host)
        if rate is not None and (type(rate) is not int or not 60 <= rate <= 1000):
            raise ValueError('Heartbeat rate must be 60..1000')
        with self.lifecycle_lock:
            with self.condition:
                if self.offline_smoke:
                    raise RuntimeError('Offline smoke mode blocks device connections')
                if self.socket is not None:
                    if self.target != host:
                        raise RuntimeError('Another Switch owns the shared mailbox; disconnect it explicitly first')
                    if rate is not None:
                        self.rate = rate
                    return self.state()
            self.route_check(host)
            peer = self.socket_factory(socket.AF_INET, socket.SOCK_DGRAM)
            try:
                peer.setsockopt(socket.IPPROTO_IP, socket.IP_TTL, 1)
                peer.bind(('0.0.0.0', DESKTOP_PORT))
                peer.settimeout(.01)
            except Exception:
                peer.close()
                raise
            with self.condition:
                self.socket, self.target = peer, host
                self.session = self.sequence = self.received = self.peer_sequence = self.peer_timestamp = 0
                self.desktop_session = secrets.randbits(64) or 1
                self.last_heartbeat = None
                self.started = self.clock()
                self.error = ''
                self.rate = rate or 100
                self.pending.clear()
                self.high_water.clear()
                self.family_high_water.clear()
                self.rtts.clear()
                self.logs.clear()
                self.log_bytes = self.log_dropped = self.log_next = 0
                self.raw.clear()
                self.objects.clear()
                self.completed.clear()
                self.log_truncated = self.log_evicted = self.gaps = 0
                self.traffic.clear()
                self.sent_traffic.clear()
                self.active = None
                self.thread = threading.Thread(target=self._run, args=(peer,), daemon=True,
                                               name='workbench-udp')
                try:
                    self.thread.start()
                except Exception:
                    self.thread = None
                    self.target = None
                    self._close_locked()
                    raise
            return self.state()

    def _close_locked(self, error=''):
        peer, self.socket = self.socket, None
        if peer is not None:
            peer.close()
        self.session = 0
        self.pending.clear()
        self.high_water.clear()
        self.family_high_water.clear()
        self.active = None
        self.error = error
        self.condition.notify_all()

    def disconnect(self):
        with self.lifecycle_lock:
            with self.condition:
                self._close_locked()
                thread = self.thread
                self.thread = None
                self.target = None
                self.objects.clear()
                self.logs.clear()
                self.log_bytes = self.log_dropped = self.log_next = 0
                self.raw.clear()
            if thread is not None and thread is not threading.current_thread():
                thread.join(timeout=1)
            self.capture.stop()
        return self.state()

    def _send_locked(self, data):
        if self.socket is None:
            raise RuntimeError('Shared broker disconnected; connect explicitly')
        self.socket.sendto(data, (self.target, SWITCH_PORT))
        self.sent_traffic.append((self.clock(), len(data)))

    def _run(self, peer):
        next_beat = next_route_check = self.clock()
        try:
            while True:
                with self.condition:
                    if self.socket is not peer:
                        return
                    now = self.clock()
                    if now - (self.last_heartbeat if self.last_heartbeat is not None else self.started) >= 3:
                        raise RuntimeError('Heartbeat lease expired; reconnect explicitly')
                    host = self.target
                if now >= next_route_check:
                    self.route_check(host)
                    next_route_check = now + 1
                with self.condition:
                    if self.socket is not peer:
                        return
                    now = self.clock()
                    if now - (self.last_heartbeat if self.last_heartbeat is not None else self.started) >= 3:
                        raise RuntimeError('Heartbeat lease expired; reconnect explicitly')
                    if now >= next_beat:
                        self.sequence += 1
                        stamp = int((now - self.started) * 1_000_000) + 1
                        self.pending[self.sequence] = (stamp, now)
                        while len(self.pending) > 4096:
                            self.pending.popitem(last=False)
                        self._send_locked(heartbeat(self.desktop_session, self.sequence, stamp,
                                                   self.peer_sequence, self.peer_timestamp, self.received))
                        next_beat = now + 1 / self.rate
                peer.settimeout(max(.0001, min(.01, next_beat - self.clock())))
                try:
                    data, address = peer.recvfrom(1201)
                except socket.timeout:
                    continue
                self.accept(data, address, peer=peer)
        except (OSError, ValueError, RuntimeError) as error:
            with self.condition:
                if self.socket is peer:
                    self._close_locked(str(error))

    def accept(self, data, address, *, peer=None):
        """Validate first; rejected packets never renew a lease or advance cursors."""
        try:
            packet = decode(data)
        except (ValueError, UnicodeError):
            return False
        with self.condition:
            if self.socket is None or (peer is not None and peer is not self.socket) or address != (self.target, SWITCH_PORT):
                return False
            now = self.clock()
            if packet['family'] == 'ASMS':
                pending = self.pending.get(packet['ack'])
                if pending is None or pending[0] != packet['echoed'] or now - pending[1] >= 3:
                    return False
                if self.session and packet['session'] != self.session:
                    self._close_locked('Switch session changed; reconnect explicitly')
                    return False
                if packet['sequence'] <= self.peer_sequence:
                    return False
                self.session = packet['session']
                if self.peer_sequence:
                    self.gaps += max(0, packet['sequence'] - self.peer_sequence - 1)
                self.traffic.append((now, len(data)))
                self.peer_sequence = packet['sequence']
                self.peer_timestamp = packet['timestamp']
                self.last_heartbeat = now
                self.received += 1
                self.rtts.append((now - pending[1]) * 1000)
                self.pending.pop(packet['ack'], None)
                self.capture.submit({'family': 'ASMS', 'received_at': now,
                                     'source': f'{self.target}:{SWITCH_PORT}', 'hex': data.hex(),
                                     'decoded': copy.deepcopy(packet)})
                self.condition.notify_all()
                return True
            if not self.session or packet['session'] != self.session or self.last_heartbeat is None or now - self.last_heartbeat >= 3:
                return False
            if packet['family'] == 'ASRQ':
                return self._editor_packet(packet)
            key = (packet['family'], packet.get('object_id'), packet.get('group'))
            if packet['sequence'] <= self.high_water.get(key, 0):
                return False
            family = packet['family']
            if key not in self.high_water and len(self.high_water) >= 2048:
                # Sender sequences are global within each stream family. A new or
                # evicted identity must be newer than all accepted family packets.
                if packet['sequence'] <= self.family_high_water.get(family, 0):
                    return False
                self.high_water.popitem(last=False)
            self.high_water[key] = packet['sequence']
            self.high_water.move_to_end(key)
            self.family_high_water[family] = max(packet['sequence'], self.family_high_water.get(family, 0))
            self.traffic.append((now, len(data)))
            self.raw_id += 1
            record = {'id': self.raw_id, 'family': packet['family'], 'received_at': now,
                      'source': f'{self.target}:{SWITCH_PORT}',
                      'hex': data.hex(), 'decoded': copy.deepcopy(packet)}
            self.raw.append(record)
            self.capture.submit(record)
            if packet['family'] == 'ASLG':
                if len(self.logs) == self.logs.maxlen:
                    self.log_bytes -= len(self.logs[0]['text'].encode('utf-8'))
                    self.log_evicted += 1
                self.log_truncated += int(packet['truncated'])
                entry = {'id': packet['sequence'], 'text': packet['text'], 'truncated': packet['truncated']}
                self.logs.append(entry)
                self.log_bytes += len(entry['text'].encode('utf-8'))
                while self.log_bytes > 256 * 1024:
                    self.log_bytes -= len(self.logs.popleft()['text'].encode('utf-8'))
                    self.log_evicted += 1
                self.log_next = packet['sequence']
                self.log_dropped = packet['dropped']
            else:
                key = (packet['object_id'], packet['group'])
                self.objects[key] = {**packet, 'received_at': now}
                self.objects.move_to_end(key)
                while len(self.objects) > 256:
                    self.objects.popitem(last=False)
            return True

    def _editor_packet(self, packet):
        transaction = packet['sequence']
        active = self.active
        if packet['kind'] == 3 and (transaction, packet['index'], packet['total']) in self.completed:
            self._send_locked(editor_packet(4, self.session, transaction, packet['index'], packet['total']))
            return True
        if active is None or transaction != active['id']:
            return False
        if packet['kind'] == 2:
            if packet['total'] != active['request_total'] or packet['index'] != active['sending']:
                return False
            active['acked'] = packet['index']
        elif packet['kind'] == 3:
            if active['sending'] != active['request_total'] - 1:
                return False
            if active['response_total'] not in (None, packet['total']):
                return False
            index = packet['index']
            chunks = active['chunks']
            if index > len(chunks) or (index < len(chunks) and chunks[index] != packet['payload']):
                return False
            if index < packet['total'] - 1 and len(packet['payload']) != CHUNK:
                return False
            if index == len(chunks):
                if sum(map(len, chunks)) + len(packet['payload']) > MAX_MESSAGE:
                    return False
                chunks.append(packet['payload'])
            active['response_total'] = packet['total']
            # A response proves the final request chunk arrived even if its ACK was lost.
            active['acked'] = active['sending']
            self._send_locked(editor_packet(4, self.session, transaction, index, packet['total']))
            if len(chunks) == packet['total']:
                self.completed.append((transaction, index, packet['total']))
        else:
            return False
        self.condition.notify_all()
        return True

    def editor(self, host, request, timeout):
        if self.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks device editor requests')
        if not isinstance(request, bytes) or not 0 < len(request) <= MAX_MESSAGE:
            raise ValueError('Invalid editor request size')
        timeout = float(timeout)
        if not math.isfinite(timeout):
            raise ValueError('Editor timeout must be finite')
        deadline = self.clock() + min(max(timeout, .01), 12)
        if not self.editor_lock.acquire(blocking=False):
            raise RuntimeError('An editor transaction is already running')
        try:
            with self.condition:
                if self.socket is None or host != self.target or not self.session or self.last_heartbeat is None or self.clock() - self.last_heartbeat >= 3:
                    raise RuntimeError('A fresh heartbeat is required before an editor request')
                session = self.session
                self.transaction += 1
                transaction = self.transaction
                total = (len(request) + CHUNK - 1) // CHUNK
                active = self.active = {'id': transaction, 'request_total': total, 'sending': 0,
                                        'acked': -1, 'chunks': [], 'response_total': None}
                def wait_budget():
                    if self.socket is None or self.session != session or self.active is not active:
                        raise RuntimeError('Editor session disconnected; never retry a save automatically')
                    remaining = deadline - self.clock()
                    if remaining <= 0:
                        raise RuntimeError('Editor request timed out; disk may have changed. Reconnect and reload; never retry a save automatically')
                    return remaining
                for index in range(total):
                    active['sending'] = index
                    packet = editor_packet(1, session, transaction, index, total, request[index * CHUNK:(index + 1) * CHUNK])
                    while active['acked'] != index:
                        wait_budget()
                        self._send_locked(packet)
                        if active['acked'] != index:
                            self.condition.wait(min(.15, wait_budget()))
                while active['response_total'] is None or len(active['chunks']) != active['response_total']:
                    self.condition.wait(wait_budget())
                wait_budget()
                return b''.join(active['chunks'])
        finally:
            with self.condition:
                self.active = None
            self.editor_lock.release()

    def state(self):
        with self.condition:
            now = self.clock()
            age = None if self.last_heartbeat is None else (now - self.last_heartbeat) * 1000
            stale = self.socket is None or age is None or age >= 250
            samples = sorted(self.rtts)
            def percentile(fraction):
                return samples[min(len(samples) - 1, int((len(samples) - 1) * fraction))] if samples else None
            objects = []
            for packet in self.objects.values():
                obj = copy.deepcopy(packet)
                obj['age_ms'] = (now - obj.pop('received_at')) * 1000 + obj.get('age_us', 0) / 1000
                obj['stale'] = stale or obj['age_ms'] >= 250
                for field in ('object_id', 'session', 'sequence', 'sample_us'):
                    if field in obj:
                        obj[field] = str(obj[field])
                if obj['family'] == 'ASDT':
                    from workbench_schema import detail_values, detail_labels
                    obj['values'] = detail_values(obj['group'], obj['raw_values'])
                    obj.update(detail_labels(obj['group'], obj['raw_values']))
                    obj['raw'] = [None if word is None else str(word) for word in obj.pop('raw_values')]
                objects.append(obj)
            from workbench_schema import schema
            traffic = [(stamp, size) for stamp, size in self.traffic if now - stamp < 1]
            sent_traffic = [(stamp, size) for stamp, size in self.sent_traffic if now - stamp < 1]
            jitter = [abs(b - a) for a, b in zip(self.rtts, list(self.rtts)[1:])]
            return {'offline_smoke': self.offline_smoke,
                    'running': self.socket is not None, 'connected': self.socket is not None,
                    'target': self.target, 'session': str(self.session) if self.session else None,
                    'capture': self.capture.snapshot(),
                    'rate': self.rate, 'error': self.error, 'objects': objects,
                    'schema': schema(), 'logs': list(self.logs), 'log_dropped': self.log_dropped,
                    'log_truncated': self.log_truncated, 'log_evicted': self.log_evicted,
                    'gaps': self.gaps, 'packets_per_second': len(traffic),
                    'bytes_per_second': sum(size for _, size in traffic),
                    'timing': {'stale': stale, 'age_ms': age, 'samples': len(samples),
                    'rttSamples': list(self.rtts), 'pending': len(self.pending), 'observedGaps': self.gaps,
                    'jitterMs': sum(jitter) / len(jitter) if jitter else 0,
                    'receivePps': len(traffic), 'sendBytesPerSecond': sum(size for _, size in sent_traffic),
                    'receiveBytesPerSecond': sum(size for _, size in traffic),
                    'p50_ms': percentile(.5), 'p95_ms': percentile(.95), 'p99_ms': percentile(.99),
                    'sent': self.sequence, 'received': self.received}}

    def request(self, route, method='GET', body=None, timeout=12):
        if method == 'POST' and not isinstance(body, dict):
            raise ValueError('Broker request body must be an object')
        if route == '/api/workbench/capture' and method == 'POST':
            return self.capture.configure(body.get('enabled'))
        if route == '/api/workbench/connect' and method == 'POST':
            return self.connect(body['target'], body.get('rate'))
        if route == '/api/workbench/rate' and method == 'POST':
            host = private_ipv4(body.get('target'))
            rate = body.get('rate')
            if type(rate) is not int or not 60 <= rate <= 1000:
                raise ValueError('Heartbeat rate must be 60..1000')
            with self.condition:
                if self.socket is None or self.target != host:
                    raise RuntimeError('Connect the Switch explicitly before starting the benchmark')
                self.rate = rate
                return self.state()
        if route in ('/api/workbench/disconnect', '/disconnect') and method == 'POST':
            return self.disconnect()
        if route in ('/api/workbench/state', '/state') and method == 'GET':
            return self.state()
        if route == '/api/workbench/editor' and method == 'POST':
            encoded = body.get('request')
            if not isinstance(encoded, str) or len(encoded) > (MAX_MESSAGE + 2) // 3 * 4:
                raise ValueError('Invalid or oversized editor request')
            response = self.editor(body['target'], base64.b64decode(encoded, validate=True), timeout)
            return {'response': base64.b64encode(response).decode('ascii')}
        if route == '/api/workbench/logs' and method == 'GET':
            with self.condition:
                if self.socket is None:
                    raise RuntimeError(self.error or 'Broker disconnected; connect explicitly')
                return {'session': str(self.session) if self.session else None, 'next': self.log_next,
                        'dropped': self.log_dropped, 'entries': list(self.logs)}
        if route in ('/api/workbench/raw', '/raw') and method == 'GET':
            with self.condition:
                return {'entries': copy.deepcopy(list(self.raw)), 'next': self.raw_id}
        raise ValueError('Unknown local broker operation')


_SHARED = LocalBroker()


def shared_broker():
    return _SHARED


def shutdown():
    _SHARED.disconnect()
