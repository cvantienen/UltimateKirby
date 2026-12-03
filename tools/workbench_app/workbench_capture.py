"""Durable local stream capture and bounded, display-only tails."""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths


from collections import deque
import json
import os
from pathlib import Path
import threading
import time

LOG_DIRECTORY = Path(os.environ.get('KIRBY_ASSIST_LOG_DIR', tool_paths.TOOLS_ROOT / 'logs')).expanduser().resolve()


def append_record(path: Path, record: dict):
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    payload = (json.dumps(record, ensure_ascii=True, separators=(',', ':')) + '\n').encode()
    descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
    try:
        remaining = memoryview(payload)
        while remaining:
            written = os.write(descriptor, remaining)
            if written <= 0:
                raise OSError('Capture write made no progress')
            remaining = remaining[written:]
        os.fsync(descriptor)
    finally:
        os.close(descriptor)
    directory = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(directory)
    finally:
        os.close(directory)


def tail(path: Path, limit=256 * 1024):
    try:
        with path.open('rb') as handle:
            handle.seek(0, os.SEEK_END)
            size = handle.tell()
            handle.seek(max(0, size - limit))
            data = handle.read(limit)
        if size > limit:
            data = data.partition(b'\n')[2]
        return {'text': data.decode('utf-8', errors='replace'), 'bytes': size,
                'truncated': size > limit}
    except FileNotFoundError:
        return {'text': '', 'bytes': 0, 'truncated': False}


class BatchedCapture:
    """Bound memory and flush durable batches without blocking UDP reception."""
    def __init__(self, directory=LOG_DIRECTORY, *, writer=append_record, capacity=2048,
                 batch_size=256, interval=.25):
        self.directory = Path(directory)
        self.writer = writer
        self.capacity, self.batch_size, self.interval = capacity, batch_size, interval
        self.condition = threading.Condition()
        self.queue = deque()
        self.queue_sizes = deque()
        self.queued_bytes = 0
        self.byte_capacity = 2 * 1024 * 1024
        self.text_dropped = self.uncaptured_text = 0
        self.uncaptured_first_us = self.uncaptured_last_us = 0
        self.enabled = False
        self.stopping = False
        self.thread = None
        self.dropped = self.written = 0
        self.error = ''

    def configure(self, enabled):
        if type(enabled) is not bool:
            raise ValueError('Choose whether to capture raw packets')
        if not enabled:
            self.stop()
            return self.snapshot()
        with self.condition:
            if self.thread is not None and self.thread.is_alive():
                if self.stopping:
                    raise RuntimeError('Previous capture flush is still finishing')
                self.enabled = True
                return self.snapshot()
            self.enabled = True
            self.stopping = False
            self.error = ''
            self.thread = threading.Thread(target=self._run, daemon=True, name='workbench-capture')
            self.thread.start()
        return self.snapshot()

    def submit(self, record):
        with self.condition:
            is_text = record['family'] == 'ASLG'
            now = time.time_ns() // 1000
            if not self.enabled or self.stopping:
                if is_text:
                    self.uncaptured_text += 1
                    self.uncaptured_first_us = self.uncaptured_first_us or now
                    self.uncaptured_last_us = now
                return False
            record = {**record, 'received_unix_us': now}
            if is_text and self.uncaptured_text:
                record['uncaptured_interval'] = dict(reports=self.uncaptured_text,
                    first_unix_us=self.uncaptured_first_us, last_unix_us=self.uncaptured_last_us,
                    reason='capture disabled; no backlog')
            size = len(json.dumps(record, ensure_ascii=True, separators=(',', ':')).encode())
            if len(self.queue) >= self.capacity or self.queued_bytes + size > self.byte_capacity:
                self.dropped += 1
                self.text_dropped += int(is_text)
                self.error = 'Capture queue overflow; affected records unrecoverable'
                return False
            self.queue.append(record)
            self.queue_sizes.append(size)
            self.queued_bytes += size
            if is_text:
                self.uncaptured_text = self.uncaptured_first_us = self.uncaptured_last_us = 0
            if len(self.queue) >= self.batch_size:
                self.condition.notify()
            return True

    def snapshot(self):
        with self.condition:
            return {'enabled': self.enabled, 'queued': len(self.queue), 'dropped': self.dropped,
                    'written': self.written, 'error': self.error,
                    'queued_bytes': self.queued_bytes, 'text_unrecoverable': self.text_dropped,
                    'uncaptured_text': self.uncaptured_text,
                    'uncaptured_first_us': self.uncaptured_first_us, 'uncaptured_last_us': self.uncaptured_last_us,
                    'flushing': self.thread is not None and self.thread.is_alive() and self.stopping}

    def _run(self):
        import time
        deadline = time.monotonic() + self.interval
        while True:
            with self.condition:
                while not self.stopping and len(self.queue) < self.batch_size:
                    remaining = deadline - time.monotonic()
                    if remaining <= 0:
                        break
                    self.condition.wait(remaining)
                batch = [self.queue.popleft() for _ in range(min(self.batch_size, len(self.queue)))]
                self.queued_bytes -= sum(self.queue_sizes.popleft() for _ in batch)
                if not batch and self.stopping:
                    return
            groups = {}
            for record in batch:
                name = 'diagnostic-stream.txt' if record['family'] == 'ASLG' else 'telemetry.txt'
                groups.setdefault(name, []).append(record)
            for name, records in groups.items():
                try:
                    self.writer(self.directory / name, {'records': records})
                except (OSError, ValueError, TypeError):
                    with self.condition:
                        self.dropped += len(records)
                        self.text_dropped += sum(record['family'] == 'ASLG' for record in records)
                        self.error = 'Capture write failed; affected records unrecoverable (partial writes possible; text ACK is RAM admission only)'
                else:
                    with self.condition:
                        self.written += len(records)
            deadline = time.monotonic() + self.interval

    def stop(self):
        with self.condition:
            self.enabled = False
            self.stopping = True
            self.condition.notify_all()
            thread = self.thread
        if thread is not None and thread is not threading.current_thread():
            thread.join(timeout=3)
            if thread.is_alive():
                with self.condition:
                    self.error = 'Raw capture flush still pending; storage is slow'


class LiveLogs:
    """Drain a log attachment independently of the Training editor and browser display."""
    def __init__(self, client):
        self.client = client
        self.lock = threading.Lock()
        self.poll_lock = threading.Lock()
        self.entries = deque(maxlen=2048)
        self.dropped = 0
        self.text_delivery = {}
        self.error = ''
        self.generation = None
        self.enabled = False
        self.receive_generation = None
        self.receive_epoch = 0
        self.epoch = 0
        self.stop_event = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)

    def configure(self, enabled):
        if type(enabled) is not bool:
            raise ValueError('Choose whether to receive game logs')
        with self.lock:
            if enabled and not self.client.connected:
                raise RuntimeError('Connect the broker log attachment before receiving game logs')
            self.receive_epoch += 1
            self.enabled = enabled
            self.receive_generation = self.client.generation if enabled else None
            if enabled:
                self.error = ''
                if self.generation != self.client.generation:
                    self.entries.clear()
                    self.dropped = 0
                    self.epoch += 1
                    self.generation = self.client.generation
        return self.snapshot()

    def poll(self):
        if not self.poll_lock.acquire(blocking=False):
            return
        try:
            self._poll()
        finally:
            self.poll_lock.release()

    def _poll(self):
        with self.lock:
            if self.receive_generation != self.client.generation or not self.client.connected:
                self.enabled = False
            if not self.enabled:
                return
            generation = self.receive_generation
            receive_epoch = self.receive_epoch
        try:
            result = self.client.perform('logs', background=True)
            if result is None:
                return
            with self.lock:
                if not self.enabled or generation != self.client.generation or receive_epoch != self.receive_epoch:
                    return
                if self.generation != generation or result['restarted']:
                    self.entries.clear()
                    self.epoch += 1
                self.generation = generation
                self.entries.extend(result['entries'])
                while self.entries and sum(len(e['text'].encode('utf-8')) for e in self.entries) > 256 * 1024:
                    self.entries.popleft()
                self.dropped = result['dropped']
                self.text_delivery = result.get('text_delivery', {})
                self.error = ''
        except RuntimeError as error:
            with self.lock:
                if self.enabled and self.receive_generation == generation and receive_epoch == self.receive_epoch:
                    self.error = str(error)

    def snapshot(self):
        with self.lock:
            if self.receive_generation != self.client.generation or not self.client.connected:
                self.enabled = False
            return {'entries': list(self.entries), 'dropped': self.dropped, 'error': self.error,
                    'text_delivery': self.text_delivery,
                    'epoch': self.epoch, 'connected': self.client.connected,
                    'receiving': self.enabled}

    def run(self):
        while not self.stop_event.wait(0.1):
            self.poll()

    def stop(self):
        self.stop_event.set()
        if self.thread.ident is not None and self.thread is not threading.current_thread():
            self.thread.join(timeout=3)
