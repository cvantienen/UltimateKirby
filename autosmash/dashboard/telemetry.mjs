import { WireCapture } from './wire-capture.mjs';
import { decodeLog, decodeDiagnostic, decodeReliable, encodeReliable } from './unified-protocol.mjs';
import { DIAGNOSTIC_SCHEMA } from './diagnostic-schema.mjs';
import { labelFighterObservation } from './reference-labels.mjs';
import dgram from 'node:dgram';
import { randomBytes } from 'node:crypto';
import { EventEmitter } from 'node:events';

// These two ports are fixed so both devices always know where to send their stream.
export const DESKTOP_PORT = 4245;
export const SWITCH_PORT = 4244;
const MAX_PENDING = 4096;
const MAX_INTEGER = (1n << 64n) - 1n;

// Only home-network IPv4 addresses are accepted in normal use; loopback is explicitly test-only.
export function isPrivateIPv4(address, testOnlyAllowLoopback = false) {
  if (typeof address !== 'string' || !/^(?:\d{1,3}\.){3}\d{1,3}$/.test(address)) return false;
  const parts = address.split('.');
  if (parts.some(part => String(Number(part)) !== part || Number(part) > 255)) return false;
  const [a, b] = parts.map(Number);
  return a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (testOnlyAllowLoopback && a === 127);
}

// Numeric payloads are unsigned 64-bit integers, entered as text to avoid JavaScript rounding.
export function parseExample(value) {
  if (typeof value !== 'string' || !/^\d{1,20}$/.test(value)) throw new Error('Example must be a whole number from 0 through 18446744073709551615.');
  const parsed = BigInt(value);
  if (parsed > MAX_INTEGER) throw new Error('Example exceeds the unsigned 64-bit range.');
  return parsed;
}

// The wire format is exactly 64 bytes, with every integer in network (big-endian) order.
export function encodePacket(fields) {
  const packet = Buffer.alloc(64);
  packet.write('ASMS', 0, 'ascii');
  packet[4] = 1;
  packet[5] = fields.role;
  for (const [offset, name] of [[8, 'session'], [16, 'sequence'], [24, 'timestamp'], [32, 'acknowledged'], [40, 'echoed'], [48, 'received'], [56, 'example']]) {
    packet.writeBigUInt64BE(BigInt(fields[name] ?? 0), offset);
  }
  return packet;
}

// Malformed datagrams are ignored before they can influence peer state or timing measurements.
export function decodePacket(packet, expectedRole = 2) {
  if (!Buffer.isBuffer(packet) || packet.length !== 64 || !packet.subarray(0, 4).equals(Buffer.from('ASMS')) || packet[4] !== 1 || packet[5] !== expectedRole || packet[6] !== 0 || packet[7] !== 0) return null;
  const fields = { role: packet[5] };
  for (const [offset, name] of [[8, 'session'], [16, 'sequence'], [24, 'timestamp'], [32, 'acknowledged'], [40, 'echoed'], [48, 'received'], [56, 'example']]) fields[name] = packet.readBigUInt64BE(offset);
  return fields.session !== 0n && fields.sequence !== 0n ? fields : null;
}

// Read-only observations use a separate 80-byte packet; diagnostics and their timing remain unchanged.
export function decodeFighterObservation(packet) {
  if (!Buffer.isBuffer(packet) || ![80, 104].includes(packet.length) || !packet.subarray(0, 4).equals(Buffer.from('ASOB'))
      || packet[4] !== (packet.length === 80 ? 1 : 2) || packet[5] !== 2 || packet.readUInt16BE(6) !== 0
      || (packet.length === 80 ? packet.readBigUInt64BE(72) !== 0n : packet.subarray(92).some(byte => byte !== 0))) return null;
  const session = packet.readBigUInt64BE(8);
  const sampleSequence = packet.readBigUInt64BE(16);
  const sampleAgeMicroseconds = packet.readBigUInt64BE(24);
  const observation = { playerEntryIdentifier: packet.readUInt32BE(32), fighterObjectIdentifier: packet.readUInt32BE(36),
    fighterKind: packet.readInt32BE(40), statusKind: packet.readInt32BE(44), situationKind: packet.readInt32BE(48),
    positionX: packet.readFloatBE(52), positionY: packet.readFloatBE(56), facingDirection: packet.readFloatBE(60),
    damagePercent: packet.readFloatBE(64), animationFrame: packet.readFloatBE(68) };
  if (!session || !sampleSequence || sampleAgeMicroseconds > 250_000n || observation.playerEntryIdentifier >= 8
      || ![observation.positionX, observation.positionY, observation.facingDirection, observation.damagePercent,
        observation.animationFrame].every(Number.isFinite) || observation.damagePercent < 0 || observation.animationFrame < 0) return null;
  if (packet.length === 104) {
    observation.motionIdentifier = packet.readBigUInt64BE(72).toString();
    const stocks = packet.readUInt32BE(80);
    observation.remainingStocks = stocks === 0xFFFFFFFF ? null : stocks;
    observation.velocityX = packet.readFloatBE(84);
    observation.velocityY = packet.readFloatBE(88);
    if (![observation.velocityX, observation.velocityY].every(Number.isFinite)) return null;
  }
  return { session, sampleSequence, sampleAgeMs: Number(sampleAgeMicroseconds) / 1000, observation };
}

// An absent callback is unavailable context, never evidence of a particular menu or character selection.
export function decodeGameContext(packet) {
  if (!Buffer.isBuffer(packet) || packet.length !== 64 || !packet.subarray(0, 4).equals(Buffer.from('ASCT'))
      || packet[4] !== 1 || packet[5] !== 2 || packet.readUInt16BE(6) !== 0 || packet.subarray(52).some(byte => byte !== 0)) return null;
  const session = packet.readBigUInt64BE(8), sequence = packet.readBigUInt64BE(16);
  const age = packet.readBigUInt64BE(24), available = packet.readUInt32BE(32);
  const readyGo = packet.readUInt32BE(36), resultMode = packet.readUInt32BE(40), entries = packet.readUInt32BE(44);
  if (!session || !sequence || available > 1 || readyGo > 1 || resultMode > 1 || entries > 8
      || (available && (age > 250_000n || entries === 0))
      || (!available && packet.subarray(24, 52).some(byte => byte !== 0))) return null;
  return { session, sequence, sampleAgeMs: Number(age) / 1000, available: !!available,
    readyGo: available ? !!readyGo : null, resultMode: available ? !!resultMode : null,
    fighterEntryCount: available ? entries : null, stageIdentifier: available ? packet.readInt32BE(48) : null };
}

// Monotonic time measures elapsed duration without being disturbed by clock or time-zone changes.
export function monotonicMicroseconds() { return process.hrtime.bigint() / 1000n; }

// One worker owns the UDP socket, stream clock, restart recovery, and bounded timing history.
export class TelemetryWorker extends EventEmitter {
  constructor({ testOnlyAllowLoopback = false, bindAddress = '0.0.0.0', testOnlyDesktopPort, captureFile = new URL('../../tools/logs/telemetry.txt', import.meta.url), retryMinimumMs = 250, retryMaximumMs = 3000 } = {}) {
    super();
    this.testOnlyAllowLoopback = testOnlyAllowLoopback;
    this.bindAddress = bindAddress;
    if (testOnlyDesktopPort !== undefined && !testOnlyAllowLoopback) throw new Error("Test port override requires explicit test-only loopback mode.");
    this.desktopPort = testOnlyDesktopPort ?? DESKTOP_PORT;
    this.retryMinimumMs = retryMinimumMs;
    this.retryMaximumMs = retryMaximumMs;
    this.capture = new WireCapture(captureFile);
    this.target = '';
    this.rate = 100;
    this.example = 42n;
    this.running = false;
    this.pending = new Map();
    this.history = [];
    this.transactionCounter = BigInt(Date.now()) * 1000n;
    this.transfer = null;
    this.completedTransfer = null;
    this.resetSession();
  }

  // A fresh unpredictable identifier separates this worker's packets from old launches.
  resetSession() {
    do { this.session = randomBytes(8).readBigUInt64BE(); } while (this.session === 0n);
    this.sequence = 0n;
    this.peerSession = null;
    // One latest sample per primary entry; observation traffic does not inflate diagnostic rates.
    this.fighterObservations = new Map();
    this.gameContext = null;
    this.logs = [];
    this.logSequence = 0n;
    this.logDropped = "0";
    this.diagnostics = new Map();
    this.rttSamples = [];
    this.peerSequence = 0n;
    this.peerTimestamp = 0n;
    this.cancelTransfer("Broker session changed; reload before editing");
    this.completedTransfer = null;
    this.pending.clear();
    this.sent = 0;
    this.received = 0;
    this.rejected = 0;
    this.gaps = 0;
    this.reordered = 0;
    this.lastSeen = null;
    this.incomingExample = null;
    this.rttMs = null;
    this.jitterMs = 0;
    this.previousRtt = null;
    this.lastSample = { time: performance.now(), sent: 0, received: 0 };
    this.pps = { sent: 0, received: 0 };
    this.history.length = 0;
  }

  // Updating the target forgets the old peer rather than showing its statistics as the new device.
  configure({ target, rate, example }) {
    if (!isPrivateIPv4(target, this.testOnlyAllowLoopback)) throw new Error('Switch address must be a private IPv4 address (10.x, 172.16–31.x, or 192.168.x).');
    if (!Number.isInteger(rate) || rate < 1 || rate > 1000) throw new Error('Rate must be an integer from 1 to 1000 packets per second.');
    const parsed = parseExample(example);
    if (target !== this.target) this.resetSession();
    this.target = target;
    this.rate = rate;
    this.example = parsed;
    this.nextSend = performance.now();
  }

  // Sending and receiving continue independently; no reply is needed to send the next packet.
  start() {
    if (this.running) return;
    this.running = true;
    this.resetSession();
    this.retryDelay = this.retryMinimumMs;
    this.nextSend = performance.now();
    this.bindSocket();
    this.streamTimer = setInterval(() => this.streamTick(), 1);
    this.sampleTimer = setInterval(() => this.sample(), 250);
  }

  // Bind errors are retried with a capped backoff, allowing recovery when another program releases the port.
  bindSocket() {
    if (!this.running) return;
    const socket = dgram.createSocket('udp4');
    this.socket = socket;
    this.bound = false;
    socket.on('error', error => this.socketFailed(socket, error));
    socket.on('message', (packet, source) => this.acceptPacket(packet, source));
    socket.once('listening', () => {
      if (this.socket !== socket || !this.running) return;
      this.bound = true;
      this.socketError = null;
      this.retryDelay = this.retryMinimumMs;
      this.emit('ready');
    });
    socket.bind(this.desktopPort, this.bindAddress);
  }

  // Failed sockets are closed before a new socket takes over the same fixed desktop port.
  socketFailed(socket, error) {
    if (socket !== this.socket || !this.running) return;
    this.socketError = error.message;
    this.bound = false;
    this.socket = null;
    try { socket.close(); } catch { /* An unsuccessful bind may already have closed the socket. */ }
    this.retryTimer = setTimeout(() => this.bindSocket(), this.retryDelay);
    this.retryDelay = Math.min(this.retryMaximumMs, this.retryDelay * 2);
  }

  // A late event-loop tick skips backlog instead of sending an unbounded burst of old packets.
  streamTick() {
    const now = performance.now();
    if (!this.running || !this.bound || !this.target || now < this.nextSend) return;
    this.nextSend = now + 1000 / this.rate;
    const timestamp = monotonicMicroseconds();
    const sequence = ++this.sequence;
    const packet = encodePacket({ role: 1, session: this.session, sequence, timestamp, acknowledged: this.peerSequence, echoed: this.peerTimestamp, received: this.received, example: this.example });
    this.pending.set(sequence, timestamp);
    while (this.pending.size > MAX_PENDING) this.pending.delete(this.pending.keys().next().value);
    for (const [key, time] of this.pending) {
      if (timestamp - time <= 10_000_000n) break;
      this.pending.delete(key);
    }
    const socket = this.socket;
    socket.send(packet, SWITCH_PORT, this.target, error => {
      if (error) { this.pending.delete(sequence); this.socketFailed(socket, error); }
      else if (this.running && socket === this.socket) this.sent++;
    });
  }

  // Only the configured Switch and its fixed source port may update metrics or acknowledgments.
  acceptPacket(packet, source) {
    if (!this.running || !this.target || source.address !== this.target || source.port !== SWITCH_PORT || !isPrivateIPv4(source.address, this.testOnlyAllowLoopback)) { this.rejected++; return; }
    const magic = packet.subarray(0, 4).toString('ascii');
    this.capture.record(packet, source, magic === 'ASDT' ? decodeDiagnostic(packet) : magic === 'ASLG' ? decodeLog(packet)
      : magic === 'ASOB' ? decodeFighterObservation(packet) : magic === 'ASCT' ? decodeGameContext(packet) : magic === 'ASMS' ? decodePacket(packet) : null);
    if (magic === 'ASRQ') { this.acceptReliable(packet); return; }
    if (magic === 'ASLG') {
      const log = decodeLog(packet);
      if (!log || log.session !== this.peerSession) { this.rejected++; return; }
      if (log.sequence <= this.logSequence) return;
      this.logSequence = log.sequence; this.logDropped = log.dropped;
      this.logs.push({ id: log.sequence.toString(), sequence: log.sequence.toString(), text: log.text, truncated: log.truncated });
      if (this.logs.length > 256) this.logs.shift();
      return;
    }
    if (magic === 'ASDT') {
      const sample = decodeDiagnostic(packet);
      if (!sample || sample.session !== this.peerSession) { this.rejected++; return; }
      const key = sample.object_id + ':' + sample.group, previous = this.diagnostics.get(key);
      if (previous && sample.sequence <= previous.sequence) return;
      if (!previous && this.diagnostics.size >= 256) this.diagnostics.delete(this.diagnostics.keys().next().value);
      this.diagnostics.set(key, { ...sample, receivedAt: performance.now() }); return;
    }
    if (packet.subarray(0, 4).equals(Buffer.from('ASCT'))) {
      const context = decodeGameContext(packet);
      if (!context || context.session !== this.peerSession) { this.rejected++; return; }
      if (this.gameContext && context.sequence <= this.gameContext.sequence) return;
      this.gameContext = { ...context, receivedAt: performance.now() };
      if (!context.available || context.resultMode) this.fighterObservations.clear();
      return;
    }
    if (packet.subarray(0, 4).equals(Buffer.from('ASOB'))) {
      const sample = decodeFighterObservation(packet);
      if (!sample || sample.session !== this.peerSession) { this.rejected++; return; }
      const previous = this.fighterObservations.get(sample.observation.playerEntryIdentifier);
      if (previous && sample.sampleSequence <= previous.sampleSequence) return;
      this.fighterObservations.set(sample.observation.playerEntryIdentifier, { ...sample, receivedAt: performance.now() });
      return;
    }
    const fields = decodePacket(packet);
    if (!fields) { this.rejected++; return; }
    if (this.peerSession !== fields.session) {
      if (this.peerSession !== null) this.pending.clear();
      this.fighterObservations.clear();
      this.gameContext = null;
      this.logs = []; this.logSequence = 0n; this.diagnostics.clear();
      this.cancelTransfer("Switch restarted; reconnect and reload before editing");
      this.completedTransfer = null;
      this.peerSession = fields.session;
      this.peerSequence = 0n;
      this.peerTimestamp = 0n;
      this.rttMs = null;
      this.rttSamples = [];
      this.previousRtt = null;
      this.jitterMs = 0;
    }
    this.received++;
    this.lastSeen = performance.now();
    this.incomingExample = fields.example.toString();
    if (fields.sequence > this.peerSequence) {
      if (this.peerSequence && fields.sequence > this.peerSequence + 1n) this.gaps += Number(fields.sequence - this.peerSequence - 1n);
      this.peerSequence = fields.sequence;
      this.peerTimestamp = fields.timestamp;
    } else this.reordered++;
    const outstanding = this.pending.get(fields.acknowledged);
    if (outstanding !== undefined && outstanding === fields.echoed) {
      const elapsed = monotonicMicroseconds() - outstanding;
      if (elapsed >= 0n && elapsed <= 10_000_000n) {
        this.rttMs = Number(elapsed) / 1000;
        this.rttSamples.push(this.rttMs);
        if (this.rttSamples.length > 4096) this.rttSamples.shift();
        if (this.previousRtt !== null) this.jitterMs += (Math.abs(this.rttMs - this.previousRtt) - this.jitterMs) / 16;
        this.previousRtt = this.rttMs;
      }
      this.pending.delete(fields.acknowledged);
    }
  }

  // One transfer at a time prevents competing editors from changing transaction ordering.
  async editorRequest(body, limit = 532480) {
    if (!Buffer.isBuffer(body) || !body.length || body.length > 528384) throw new Error('Oversized editor request.');
    if (this.transfer) throw new Error('Another editor transaction is in progress.');
    if (!this.bound || !this.peerSession || this.metrics().stale) throw new Error('Wait for a fresh Switch heartbeat before editing.');
    return new Promise((resolve, reject) => {
      const transfer = { session: this.peerSession, transaction: ++this.transactionCounter, body, limit,
        uploadIndex: 0, uploadCount: Math.ceil(body.length / 1024), responseIndex: 0, responseCount: null,
        chunks: [], size: 0, resolve, reject, deadline: performance.now() + 11000 };
      this.transfer = transfer;
      const tick = () => {
        if (this.transfer !== transfer) return;
        if (performance.now() > transfer.deadline || this.peerSession !== transfer.session || this.metrics().stale) {
          this.cancelTransfer('Editor acknowledgment unavailable; reconnect and reload, never retry save automatically.'); return;
        }
        if (transfer.uploadIndex < transfer.uploadCount) this.sendReliable({ ...transfer, kind: 1, index: transfer.uploadIndex,
          count: transfer.uploadCount, payload: body.subarray(transfer.uploadIndex * 1024, (transfer.uploadIndex + 1) * 1024) });
      };
      transfer.timer = setInterval(tick, 150); tick();
    });
  }

  // All editor traffic is sent through the same bound socket as heartbeat and observations.
  sendReliable(fields) {
    if (!this.socket || !this.bound) return;
    this.socket.send(encodeReliable(fields), SWITCH_PORT, this.target, error => {
      if (error) this.cancelTransfer('Editor send failed; reconnect and reload.');
    });
  }

  // Duplicate response chunks are acknowledged without repeating edits or appending bytes twice.
  acceptReliable(packet) {
    const fields = decodeReliable(packet), transfer = this.transfer;
    if (!fields || fields.session !== this.peerSession) { this.rejected++; return; }
    if (!transfer || fields.transaction !== transfer.transaction) {
      const done = this.completedTransfer;
      if (fields.kind === 3 && done && fields.transaction === done.transaction && fields.session === done.session
          && fields.count === done.count && fields.index < done.count && performance.now() < done.expires) this.sendReliable({ ...fields, kind: 4, payload: Buffer.alloc(0) });
      return;
    }
    if (fields.kind === 2 && fields.count === transfer.uploadCount && fields.index === transfer.uploadIndex) {
      transfer.uploadIndex++; if (transfer.uploadIndex < transfer.uploadCount) this.sendReliable({ ...transfer, kind: 1,
        index: transfer.uploadIndex, count: transfer.uploadCount,
        payload: transfer.body.subarray(transfer.uploadIndex * 1024, (transfer.uploadIndex + 1) * 1024) });
      return;
    }
    if (fields.kind !== 3 || (transfer.responseCount !== null && fields.count !== transfer.responseCount)
        || fields.index > transfer.responseIndex) return;
    if (fields.index === transfer.responseIndex) {
      if (fields.index + 1 < fields.count && fields.payload.length !== 1024) { this.cancelTransfer('Invalid response fragment size.'); return; }
      transfer.responseCount = fields.count; transfer.size += fields.payload.length;
      if (transfer.size > transfer.limit) { this.cancelTransfer('Oversized editor response.'); return; }
      transfer.chunks.push(fields.payload); transfer.responseIndex++;
      // A response also proves the final upload arrived if its ACK was lost.
      transfer.uploadIndex = transfer.uploadCount;
    }
    this.sendReliable({ ...fields, kind: 4, payload: Buffer.alloc(0) });
    if (transfer.responseIndex === transfer.responseCount) {
      clearInterval(transfer.timer); this.transfer = null;
      this.completedTransfer = { session: transfer.session, transaction: transfer.transaction, count: transfer.responseCount, expires: performance.now() + 12000 };
      transfer.resolve(Buffer.concat(transfer.chunks));
    }
  }

  // Cancellation does not retransmit an edit under a new transaction identifier.
  cancelTransfer(message) {
    const transfer = this.transfer; this.transfer = null;
    if (transfer) { clearInterval(transfer.timer); transfer.reject(new Error(message)); }
  }

  // The local workbench API retains typed diagnostic fields without opening a second UDP receiver.
  diagnosticState() {
    const metrics = this.metrics(), now = performance.now();
    const objects = [...this.diagnostics.values()].filter(sample => now - sample.receivedAt < 1000).map(sample => ({
      object_id: sample.object_id, group: sample.group, category: sample.category, kind: sample.kind,
      session: sample.session.toString(), sequence: sample.sampleSequence, sample_us: sample.sample_us,
      values: sample.values, mode: sample.mode, recipe: sample.recipe, age_ms: now - sample.receivedAt, stale: now - sample.receivedAt >= 250 }));
    return { status: objects.some(object => !object.stale) ? 'streaming' : 'stale / waiting for stream', session: metrics.peerSession,
      objects, logs: metrics.logs, log_dropped: metrics.logDropped, packets_per_second: metrics.receivePps,
      bytes_per_second: metrics.receiveBytesPerSecond, gaps: metrics.observedGaps, rejected: metrics.rejected,
      schema: DIAGNOSTIC_SCHEMA, target: metrics.target, timing: metrics, capture: this.capture.snapshot() };
  }

  // Four samples per second keep chart memory bounded regardless of how long the dashboard runs.
  sample() {
    const time = performance.now();
    const seconds = (time - this.lastSample.time) / 1000;
    this.pps = { sent: (this.sent - this.lastSample.sent) / seconds, received: (this.received - this.lastSample.received) / seconds };
    this.lastSample = { time, sent: this.sent, received: this.received };
    this.history.push({ time: Date.now(), sendPps: this.pps.sent, receivePps: this.pps.received, rttMs: this.rttMs });
    if (this.history.length > 240) this.history.shift();
  }

  // JSON-safe statistics distinguish observed sequence gaps from proven permanent packet loss.
  metrics() {
    const ageMs = this.lastSeen === null ? null : performance.now() - this.lastSeen;
    const fighterObservations = [...this.fighterObservations.values()].map(sample => ({ ...sample.observation,
      sampleSequence: sample.sampleSequence.toString(), ageMs: sample.sampleAgeMs + performance.now() - sample.receivedAt }))
      .filter(sample => sample.ageMs <= 250).sort((a, b) => a.playerEntryIdentifier - b.playerEntryIdentifier);
    const contextAge = this.gameContext ? this.gameContext.sampleAgeMs + performance.now() - this.gameContext.receivedAt : null;
    const contextAvailable = !!this.gameContext?.available && contextAge <= 250;
    const gameContext = { available: contextAvailable, ageMs: contextAge,
      phaseLabel: !contextAvailable ? 'Game context unavailable (menu, transition, or missing callback—not identified)'
        : this.gameContext.resultMode ? 'Results' : this.gameContext.readyGo ? 'Battle ready/go' : 'Battle context before GO or inactive',
      readyGo: contextAvailable ? this.gameContext.readyGo : null,
      resultMode: contextAvailable ? this.gameContext.resultMode : null,
      stageIdentifier: contextAvailable ? this.gameContext.stageIdentifier : null,
      stageLabel: contextAvailable ? `Stage identity not yet mapped (native ID ${this.gameContext.stageIdentifier})` : 'Stage unavailable',
      stageImageUrl: null,
      fighterEntryCount: contextAvailable ? this.gameContext.fighterEntryCount : null,
      unavailableFields: ['Exact menu / character-select state', 'Global game-frame counter', 'Items and projectiles', 'Verified stage name / variant'] };
    return { logs: this.logs, logDropped: this.logDropped, rttSamples: this.rttSamples, pending: this.pending.size, gameContext, fighterObservations: fighterObservations.map(labelFighterObservation), target: this.target, rate: this.rate, outgoingExample: this.example.toString(), incomingExample: this.incomingExample ?? null, bound: !!this.bound, socketError: this.socketError ?? null, session: this.session.toString(), peerSession: this.peerSession?.toString() ?? null, sent: this.sent, received: this.received, rejected: this.rejected, observedGaps: this.gaps, reorderedOrDuplicate: this.reordered, sendPps: this.pps.sent, receivePps: this.pps.received, sendBytesPerSecond: this.pps.sent * 64, receiveBytesPerSecond: this.pps.received * 64, lastSeenAgeMs: ageMs, stale: ageMs === null || ageMs > 3000, rttMs: this.rttMs, jitterMs: this.jitterMs, history: this.history };
  }

  // Shutdown clears every timer and waits for the port to be released before returning.
  async stop() {
    this.running = false;
    this.cancelTransfer("Broker stopped; reload before editing");
    clearInterval(this.streamTimer);
    clearInterval(this.sampleTimer);
    clearTimeout(this.retryTimer);
    const socket = this.socket;
    this.socket = null;
    this.bound = false;
    this.pending.clear();
    if (socket) await new Promise(resolve => { try { socket.close(resolve); } catch { resolve(); } });
    await this.capture.stop();
  }
}
