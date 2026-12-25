"""One read-only TCP subscription or disk-backed KBTM replay per Workbench."""
from array import array
import base64
import bisect
from collections import deque
from contextlib import suppress
from pathlib import Path
import os
import secrets
import socket
import tempfile
import threading
import time

from lan_network import private_ipv4, require_direct_lan_route
from receive_telemetry import (END, FRAME, HEADER, HELLO, MENU, SCENE, Envelope, IncompleteStream,
                               decode_menu, decode_scene, envelopes)
from workbench_battle import MAX_MATCH_BYTES, QUERY_SCHEMA, decode

MAX_FRAMES = 1_000_000
LEASE_SECONDS = 30


def frame_info(packet, baseline):
    return dict(session=str(packet.session), sequence=str(packet.sequence),
                elapsed_us=packet.elapsed_us, dropped=str(packet.dropped),
                native_failures=str(packet.failures),
                session_drops=str(packet.dropped - baseline[0]),
                session_failures=str(packet.failures - baseline[1]))


def activity(row):
    actors = ', '.join(f"{f['name']} #{f['id']} · {f['status_name']}" for f in row['fighters']) or 'No fighters observed'
    category = row.get('match_class', 'unknown')
    return actors if category == 'unknown' else f"{category.replace('_', ' ')} · {actors}"


def describe(kind, payload):
    if kind == SCENE:
        scene = decode_scene(payload)
        context = f"{scene['context']} · " if scene['context'] else ''
        buttons = f" · HID 0x{scene['buttons']:08x}" if scene['buttons'] is not None else ''
        return f"Scene: {context}{scene['phase']} · mode {scene['mode'] if scene['mode'] is not None else 'unknown'}{buttons}"
    menu = decode_menu(payload)
    if not menu['visible']:
        return 'Kirby Assist overlay: hidden'
    fighter = menu['fighter_kind'] if menu['fighter_kind'] is not None else 'unknown'
    return f"Kirby Assist overlay: {menu['page'] or 'unknown page'} · Assist profile ID {fighter}"


class Telemetry:
    def __init__(self, battle, offline):
        self.battle = battle
        self.offline = offline
        self.lock = threading.Lock()
        self.state_lock = threading.Lock()
        self.stop = threading.Event()
        self.closed = False
        self.worker = self.sock = self.archive = self.token = None
        self.times = array('Q')
        self.offsets = array('Q')
        self.ends = array('h')
        self.context = array('Q')
        self.previous_tick = None
        self.skipped_ticks = 0
        self.frames = 0
        self.record_directory = Path.home() / 'Downloads'
        self.recording = self.record_path = None
        self.events = deque(maxlen=60)
        self.recent = deque(maxlen=12)
        self.state = {}

    def _stop_worker(self):
        self.stop.set()
        with self.state_lock:
            if self.sock:
                with suppress(OSError):
                    self.sock.shutdown(socket.SHUT_RDWR)
        if self.worker:
            self.worker.join()
            self.worker = None

    def _reset(self):
        self._stop_worker()
        if self.archive:
            self.archive.close()
            self.archive = None
        self.times = array('Q')
        self.offsets = array('Q')
        self.ends = array('h')
        self._finish_recording()
        self.record_path = None
        self.gap_events = self.longest_gap = self.gaps_with_drops = 0
        self.unavailable_queries = self.frames_with_unavailable = 0
        self.events.clear()
        self.recent.clear()
        self.context = array('Q')
        self.previous_tick = None
        self.skipped_ticks = 0
        self.frames = 0
        self.token = None
        self.state = {}

    def close(self):
        self.closed = True
        with self.lock:
            self._reset()

    def perform(self, data):
        if not isinstance(data, dict):
            raise ValueError('Expected a telemetry operation')
        operation = data.get('operation')
        with self.lock:
            if self.closed:
                raise RuntimeError('Workbench is closing')
            if operation == 'connect':
                if self.offline:
                    raise RuntimeError('Offline smoke mode blocks TCP connections')
                host = private_ipv4(data.get('host'))
                self._reset()
                self.token = secrets.token_hex(16)
                self.state = dict(status='Connecting', frames=0, samples=0, queries_seen=0,
                                  queries_registered=len(QUERY_SCHEMA))
                self.observed_queries = set()
                self.context_packets = {}
                self.stop.clear()
                self.last_poll = time.monotonic()
                self.worker = threading.Thread(target=self._listen, args=(host,), daemon=True)
                self.worker.start()
                return {'token': self.token}
            if operation == 'archive' and data.get('offset') == 0:
                self._reset()
                self.battle.directory.mkdir(parents=True, exist_ok=True)
                self.archive = tempfile.TemporaryFile(dir=self.battle.directory)
                self.token = secrets.token_hex(16)
            elif not self.token or data.get('token') != self.token:
                raise ValueError('Telemetry session expired or replaced')
            if operation == 'disconnect':
                if self.worker:
                    self._stop_worker()
                    return dict(status='Disconnected', error=self.state.get('error'), **self._record_status())
                self._reset()
                return {'status': 'Disconnected'}
            if operation == 'coverage' and self.worker:
                with self.state_lock:
                    seen = self.observed_queries.copy()
                    return dict(session=self.state.get('session'), frames=self.state['frames'],
                                skipped_ticks=self.skipped_ticks, drops=self.state.get('session_drops'),
                                gap_events=self.gap_events, longest_gap=self.longest_gap,
                                gaps_with_drop_increase=self.gaps_with_drops,
                                unavailable_queries=self.unavailable_queries,
                                frames_with_unavailable=self.frames_with_unavailable,
                                read_failures=self.state.get('session_failures'),
                                observed=[meta[0] for key, meta in QUERY_SCHEMA.items() if key in seen],
                                not_observed=[meta[0] for key, meta in QUERY_SCHEMA.items() if key not in seen])
            if operation in ('start_recording', 'stop_recording'):
                with self.state_lock:
                    if not self.worker or self.state.get('status') != 'Live':
                        raise ValueError('Connect to live telemetry first')
                    if operation == 'start_recording':
                        if not self.recording:
                            self._start_recording()
                    else:
                        self._finish_recording()
                    return dict(status='Live', **self._record_status())
            if operation == 'poll' and self.worker:
                with self.state_lock:
                    self.last_poll = time.monotonic()
                    result = dict(self.state, **self._record_status(), events=list(self.events))
                    cursor = data.get('since')
                    if type(cursor) is int and cursor >= 0:
                        result['recent'] = [sample for sample in self.recent if sample['index'] >= cursor]
                    # Cursor-aware viewers already receive the latest decoded frame in recent.
                    if result.get('recent') or (result['frames'] == data.get('after') and result.get('row') is not None):
                        result.pop('row', None)
                    return result
            if operation == 'archive' and self.archive and not self.times:
                try:
                    return self._append(data)
                except Exception:
                    self._reset()
                    raise
            if operation == 'events' and self.times:
                start = data.get('start', 0)
                if type(start) is not int or not 0 <= start < len(self.times):
                    raise ValueError('Invalid event offset')
                events = []
                for i in range(start, min(start + 25, len(self.times))):
                    packet = self._packet(self.offsets[i])
                    if packet.kind == FRAME:
                        text = activity(self._decode(packet.payload, i, packet.elapsed_us))
                    elif packet.kind == END:
                        text = f'Match {packet.generation} ended'
                    else:
                        text = describe(packet.kind, packet.payload)
                    events.append(dict(index=i, time_us=packet.elapsed_us, text=text))
                return dict(events=events, event_start=start, event_total=len(self.times))
            if operation == 'seek' and self.times:
                index = data.get('index', 0)
                if 'time_us' in data:
                    timestamp = data['time_us']
                    if type(timestamp) is not int or timestamp < 0:
                        raise ValueError('Invalid replay time')
                    index = max(0, bisect.bisect_right(self.times, timestamp) - 1)
                if type(index) is not int or not 0 <= index < len(self.times):
                    raise ValueError('Invalid replay frame')
                return self._window(index, data)
            raise ValueError('Unsupported telemetry operation')

    def _observe_tick(self, packet):
        # Validated v9 record: fixed header plus the counter at record offset 37.
        tick = int.from_bytes(packet.payload[293:297], 'little')
        if self.previous_tick and self.previous_tick[0] == packet.generation:
            delta = (tick - self.previous_tick[1]) & 0xffffffff
            if 1 < delta < 0x80000000:
                self.skipped_ticks += delta - 1
                self.gap_events += 1
                self.longest_gap = max(self.longest_gap, delta - 1)
                self.gaps_with_drops += int(packet.dropped > self.previous_tick[2])
        self.previous_tick = packet.generation, tick, packet.dropped

    def _record_status(self):
        return dict(recording=self.recording is not None,
                    skipped_ticks=self.skipped_ticks, gap_events=self.gap_events, longest_gap=self.longest_gap,
                    unavailable_queries=self.unavailable_queries, frames_with_unavailable=self.frames_with_unavailable,
                    record_error=self.state.get('record_error'),
                    record_samples=self.record_samples if self.record_path else 0,
                    record_directory=str(self.record_directory),
                    filename=self.record_path.name if self.record_path else None)

    def _start_recording(self):
        self.record_directory.mkdir(parents=True, exist_ok=True)
        path = self.record_directory / f'game-{secrets.token_hex(12)}.kbtm'
        self.recording = open(path, 'xb', opener=lambda name, flags: os.open(name, flags, 0o600))
        self.record_path = path
        self.record_samples = self.record_sequence = 0
        self.state.pop('record_error', None)
        self.record_origin = self.latest.elapsed_us
        # Seed change-only context only when a new observation actually arrives.
        self.record_context = (self.latest, self.context_packets.copy())

    def _record(self, packet):
        if not self.recording:
            return
        sample = packet.kind in (FRAME, SCENE, MENU, END)
        if self.record_context is not None:
            if not sample:
                return
            initial, context = self.record_context
            self.record_context = None
            self._record(initial._replace(kind=HELLO, generation=0, payload=b''))
            for kind, payload in context.items():
                self._record(initial._replace(kind=kind, generation=0, payload=payload))
            if not self.recording:
                return
        size = HEADER.size + len(packet.payload)
        if self.recording.tell() + size > MAX_MATCH_BYTES or self.record_samples + sample > MAX_FRAMES:
            self._finish_recording()
            self.state['record_error'] = 'Recording reached the replay limit'
            return
        header = HEADER.pack(b'KBTM', 1, packet.kind, 0, len(packet.payload), packet.session,
                             self.record_sequence, packet.generation, packet.elapsed_us - self.record_origin,
                             packet.dropped, packet.failures)
        try:
            self.recording.write(header)
            self.recording.write(packet.payload)
        except OSError as error:
            self.state['record_error'] = str(error)
            with suppress(OSError):
                self._finish_recording()
            self.record_path = None
            return
        self.record_sequence += 1
        self.record_samples += sample

    def _finish_recording(self):
        if self.recording:
            file, self.recording = self.recording, None
            self.record_context = None
            try:
                file.close()
            except OSError as error:
                self.state['record_error'] = str(error)
                self.record_path = None
                return
            if not self.record_samples:
                self.record_path.unlink(missing_ok=True)
                self.record_path = None

    def _decode(self, payload, index, timestamp):
        decoded = decode(payload, self.battle.words)
        row = decoded['records'][0]
        row['quality_report'] = decoded['summary']['quality_report']
        row.update(index=index, capture_time_us=row['time_us'], time_us=timestamp)
        return row

    def _listen(self, host):
        try:
            require_direct_lan_route(host)
            if self.stop.is_set():
                return
            with socket.create_connection((host, 42420), timeout=3) as sock:
                sock.settimeout(10)
                with self.state_lock:
                    if self.stop.is_set():
                        return
                    self.sock = sock
                    self.state['status'] = 'Waiting for hello'
                total = count = 0
                start = time.monotonic()
                with sock.makefile('rb', buffering=65536) as stream:
                    for packet in envelopes(stream):
                        if not self.stop.is_set() and time.monotonic() - self.last_poll > LEASE_SECONDS:
                            raise RuntimeError('Viewer stopped polling')
                        total += HEADER.size + len(packet.payload)
                        count += int(packet.kind == FRAME)
                        now = time.monotonic()
                        if packet.kind == HELLO:
                            baseline = packet.dropped, packet.failures
                        # A Start during frame decoding must not include the in-flight frame.
                        with self.state_lock:
                            recorder = self.recording
                        changes = frame_info(packet, baseline)
                        changes['bytes'] = total
                        if now - start >= 1:
                            changes['fps'] = round(count / (now - start), 1)
                            start, count = now, 0
                        index = self.state['samples']
                        if packet.kind == FRAME:
                            changes.update(row=self._decode(packet.payload, index, packet.elapsed_us),
                                           frames=self.state['frames'] + 1, generation=str(packet.generation),
                                           winner=None, end_generation=None)
                        elif packet.kind == SCENE:
                            scene = decode_scene(packet.payload)
                            changes.update(scene=scene)
                            if scene['phase'] != 'Playing':
                                changes.update(row=None, generation=None)
                            if not scene['valid'] & 4:
                                changes.update(menu=None)
                        elif packet.kind == MENU:
                            changes.update(menu=decode_menu(packet.payload))
                        elif packet.kind == END:
                            if (self.state.get('generation') == str(packet.generation)
                                    and ('scene' in self.state or 'menu' in self.state)):
                                changes.update(row=None, generation=None)
                            changes.update(end_generation=str(packet.generation),
                                           winner=packet.payload[0] if packet.payload else None)
                        with self.state_lock:
                            self.latest = packet._replace(header=b'', payload=b'')
                            if packet.kind == FRAME:
                                self._observe_tick(packet)
                                coverage = changes['row'].get('capture_coverage') or {}
                                unavailable = coverage.get('unavailable_queries', 0)
                                self.unavailable_queries += unavailable
                                self.frames_with_unavailable += int(unavailable > 0)
                                self.observed_queries.update(q['query'] for q in changes['row']['queries'])
                                changes['queries_seen'] = len(self.observed_queries)
                            elif packet.kind in (SCENE, MENU):
                                self.context_packets[packet.kind] = packet.payload
                                if packet.kind == SCENE and not changes['scene']['valid'] & 4:
                                    self.context_packets.pop(MENU, None)
                            elif packet.kind == END and self.state.get('scene', {}).get('phase') == 'Playing':
                                self.context_packets.pop(SCENE, None)
                            if recorder is not None and recorder is self.recording:
                                self._record(packet)
                            if packet.kind in (FRAME, SCENE, MENU, END):
                                changes.update(samples=index + 1, sample_us=packet.elapsed_us)
                                if packet.kind == FRAME:
                                    text = activity(changes['row'])
                                elif packet.kind == END:
                                    text = f'Match {packet.generation} ended'
                                else:
                                    text = describe(packet.kind, packet.payload)
                                repeated_scene = packet.kind == SCENE and changes['scene'] == self.state.get('scene')
                                repeated_frame = packet.kind == FRAME and self.events and text == self.events[-1]['text']
                                if not repeated_scene and not repeated_frame:
                                    self.events.append(dict(index=index, time_us=packet.elapsed_us, text=text))
                            self.state.update(changes, status='Live')
                            if 'sample_us' in changes:
                                sample = {key: self.state.get(key) for key in
                                          ('row', 'scene', 'menu', 'generation', 'end_generation', 'winner', 'dropped', 'native_failures')}
                                self.recent.append(dict(sample, index=index, elapsed_us=packet.elapsed_us,
                                                        is_frame=packet.kind == FRAME))
        except Exception as error:
            with self.state_lock:
                if not (self.stop.is_set() and isinstance(error, IncompleteStream)):
                    self.state['error'] = str(error)
        finally:
            with self.state_lock:
                self.sock = None
                self.state['status'] = 'Error' if 'error' in self.state else 'Closed'
                try:
                    self._finish_recording()
                except OSError as error:
                    self.state.update(status='Error', error=str(error))

    def _append(self, data):
        content = data.get('content')
        if not isinstance(content, str) or type(data.get('final')) is not bool:
            raise ValueError('Invalid KBTM block')
        block = base64.b64decode(content, validate=True)
        if (not block or self.archive.tell() != data.get('offset')
                or self.archive.tell() + len(block) > MAX_MATCH_BYTES):
            raise ValueError('Invalid KBTM offset or size')
        self.archive.write(block)
        if not data['final']:
            return {'token': self.token}
        self.archive.seek(0)
        frame = scene = menu = end = 0
        last_generation = None
        for packet in envelopes(self.archive):
            if self.closed:
                raise RuntimeError('Workbench is closing')
            offset = self.archive.tell() - len(packet.payload) - HEADER.size
            if packet.kind == HELLO:
                self.baseline = packet.dropped, packet.failures
            # Keep legacy frame-only indices and winner placement for old archives.
            if packet.kind == END and not scene and not menu and packet.generation == last_generation:
                self.ends[-1] = packet.payload[0] if packet.payload else -1
                continue
            if packet.kind not in (FRAME, SCENE, MENU, END):
                continue
            if len(self.times) == MAX_FRAMES:
                raise ValueError('KBTM exceeds one million samples')
            if packet.kind == FRAME:
                self._observe_tick(packet)
                frame = offset
                end = 0
                self.frames += 1
                last_generation = packet.generation
            elif packet.kind == SCENE:
                scene = offset
                info = decode_scene(packet.payload)
                if info['phase'] != 'Playing':
                    frame = 0
                if not info['valid'] & 4:
                    menu = 0
            elif packet.kind == END:
                end = offset
                if packet.generation == last_generation:
                    frame = 0
            else:
                menu = offset
            self.offsets.append(offset)
            self.times.append(packet.elapsed_us)
            self.context.extend((frame, scene, menu, end))
            self.ends.append(-2)
        if not self.times:
            raise ValueError('KBTM contains no frames or scene/menu events')
        return self._window(0, data)

    def _window(self, index, data):
        result = self._read(index)
        if data.get('window') is True:
            result['neighbors'] = [self._read(i) for i in range(max(0, index - 7), min(len(self.times), index + 13))
                                   if i != index]
        return result

    def _packet(self, offset):
        self.archive.seek(offset)
        header = self.archive.read(HEADER.size)
        _, _, kind, _, size, *fields = HEADER.unpack(header)
        return Envelope(header, kind, *fields, self.archive.read(size))

    def _read(self, index):
        packet = self._packet(self.offsets[index])
        frame, scene, menu, end = self.context[index * 4:index * 4 + 4]
        ended = self._packet(end) if end else None
        winner = self.ends[index] if self.ends[index] >= 0 else None
        if ended and ended.payload:
            winner = ended.payload[0]
        current = packet if packet.kind == FRAME else self._packet(frame) if frame else None
        row = self._decode(current.payload, index, packet.elapsed_us) if current else None
        return dict(frame_info(packet, self.baseline), token=self.token, index=index, samples=len(self.times),
                    generation=str(current.generation) if current else None, row=row,
                    is_frame=packet.kind == FRAME,
                    scene=decode_scene(self._packet(scene).payload) if scene else None,
                    menu=decode_menu(self._packet(menu).payload) if menu else None,
                    frames=self.frames, skipped_ticks=self.skipped_ticks, duration_us=self.times[-1],
                    gap_events=self.gap_events, longest_gap=self.longest_gap,
                    winner=winner,
                    next_us=self.times[index + 1] if index + 1 < len(self.times) else None,
                    end_generation=str(ended.generation) if ended else (
                        str(current.generation) if current and self.ends[index] != -2 else None))
