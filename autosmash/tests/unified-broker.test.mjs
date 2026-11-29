import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import dgram from 'node:dgram';
import { once } from 'node:events';
import { readFile, unlink } from 'node:fs/promises';
import { WireCapture } from '../dashboard/wire-capture.mjs';
import { TelemetryWorker, encodePacket } from '../dashboard/telemetry.mjs';
import { decodeLog, decodeDiagnostic, encodeReliable, decodeReliable } from '../dashboard/unified-protocol.mjs';
import { createDashboard } from '../dashboard/server.mjs';

// Test the live worker dispatch without binding the user's occupied production port.
function workerFixture() {
  const worker = new TelemetryWorker({ testOnlyAllowLoopback: true });
  worker.configure({ target: '127.0.0.1', rate: 100, example: '42' });
  worker.running = worker.bound = true;
  const source = { address: '127.0.0.1', port: 4244 };
  worker.acceptPacket(encodePacket({ role: 2, session: 99n, sequence: 1n }), source);
  return { worker, source };
}

// Raw u64 diagnostic words preserve exact signed, floating and label evidence.
test('ASLG/ASDT exact schema, malformed rejection, session filter and bounded retention', () => {
  const log = Buffer.alloc(39); log.write('ASLG'); log.writeUInt16LE(1, 4); log.writeUInt16LE(39, 8); log.writeUInt16LE(3, 10);
  log.writeBigUInt64LE(99n, 12); log.writeBigUInt64LE(1n, 20); log.write('abc', 36);
  assert.equal(decodeLog(log).text, 'abc');
  const bad = Buffer.from(log); bad[36] = 0xff; assert.equal(decodeLog(bad), null);
  const packet = Buffer.alloc(128); packet.write('ASDT'); packet[4] = 1; packet.writeUInt16BE(104, 6);
  packet.writeBigUInt64BE(99n, 8); packet.writeBigUInt64BE(1n, 16);
  packet.writeUInt16LE(2, 24); packet.writeBigUInt64LE(99n, 28); packet.writeBigUInt64LE(1n, 36);
  packet.writeBigUInt64LE((1n << 0n) | (1n << 19n), 72);
  packet.writeBigUInt64LE(0xffffffffffffffffn, 80); packet.writeBigUInt64LE(0x41480000n, 88);
  const sample = decodeDiagnostic(packet);
  assert.equal(sample.values[0].display, '-1'); assert.equal(sample.values[19].display, '12.5'); assert.equal(sample.values[1], null);
  const { worker, source } = workerFixture(); worker.acceptPacket(packet, source);
  assert.equal(worker.diagnosticState().objects[0].values[19].display, '12.5');
  for (let sequence = 1n; sequence <= 300n; sequence++) { log.writeBigUInt64LE(sequence, 20); worker.acceptPacket(log, source); }
  assert.equal(worker.metrics().logs.length, 256); assert.equal(worker.received, 1);
  worker.acceptPacket(log, { ...source, port: 4245 }); assert.equal(worker.metrics().logs.length, 256);
  worker.acceptPacket(encodePacket({ role: 2, session: 100n, sequence: 1n }), source);
  assert.equal(worker.logs.length, 0); assert.equal(worker.diagnostics.size, 0);
});

// Lost acknowledgments retry the same ID; response duplicates never append bytes or execute edits twice.
test('ASRQ retries, ordered chunks, one active edit and completion re-ACK share heartbeat socket', async () => {
  const { worker, source } = workerFixture(); const sent = [];
  worker.socket = { send(packet, port, target, callback) { sent.push({ fields: decodeReliable(packet), port, target }); callback?.(); } };
  const body = Buffer.alloc(1500, 65), promise = worker.editorRequest(body);
  await assert.rejects(worker.editorRequest(body), /Another editor/);
  await new Promise(resolve => setTimeout(resolve, 170));
  assert.equal(sent[0].fields.transaction, sent[1].fields.transaction);
  const request = sent[0].fields;
  worker.acceptPacket(encodeReliable({ ...request, kind: 2, payload: Buffer.alloc(0) }), source);
  assert.equal(sent.at(-1).fields.index, 1);
  const response = Buffer.alloc(1200, 66);
  const chunk = index => encodeReliable({ ...request, kind: 3, index, count: 2, payload: response.subarray(index * 1024, (index + 1) * 1024) });
  worker.acceptPacket(chunk(1), source); assert.equal(worker.transfer.responseIndex, 0);
  worker.acceptPacket(chunk(0), source); worker.acceptPacket(chunk(0), source); worker.acceptPacket(chunk(1), source);
  assert.deepEqual(await promise, response); worker.acceptPacket(chunk(1), source);
  assert.equal(sent.at(-1).fields.kind, 4); assert.equal(worker.transfer, null);
  assert.ok(sent.every(packet => packet.port === 4244 && packet.target === '127.0.0.1'));
  assert.equal(decodeReliable(Buffer.from('KALE')), null);
});

// Loopback HTTP retains capability/origin checks and only forwards specific editor operations.
test('protected HTTP bridge has fixed operations and cannot retarget another Switch', async () => {
  const { worker } = workerFixture(); worker.start = () => {}; worker.stop = async () => {};
  worker.editorRequest = async body => Buffer.from('HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}');
  const operations = { state: {}, stop() {} }, dashboard = await createDashboard({ port: 0, worker, operations });
  const request = (route, body, headers = {}) => new Promise((resolve, reject) => {
    const req = http.request(dashboard.origin + route, { method: body ? 'POST' : 'GET', headers: { 'Content-Type': 'application/json', ...headers } }, response => {
      const chunks = []; response.on('data', chunk => chunks.push(chunk)); response.on('end', () => resolve({ status: response.statusCode, body: Buffer.concat(chunks).toString() }));
    }); req.on('error', reject); req.end(body ? JSON.stringify(body) : undefined);
  });
  try {
    const homepage = await request('/'), token = homepage.body.match(/autosmash-capability" content="([a-f0-9]{64})/)[1];
    assert.equal((await request('/api/workbench/state')).status, 403);
    const headers = { Origin: dashboard.origin, 'X-Autosmash-Capability': token };
    assert.equal((await request('/api/workbench/state', null, headers)).status, 200);
    assert.equal((await request('/api/workbench/connect', { target: '192.168.1.2' }, headers)).status, 409);
    const bytes = Buffer.from('GET /status HTTP/1.1\r\nContent-Length: 0\r\n\r\n');
    assert.equal((await request('/api/workbench/editor', { target: worker.target, request: bytes.toString('base64') }, headers)).status, 200);
    assert.equal((await request('/api/workbench/editor', { target: worker.target, request: Buffer.from('GET /arbitrary HTTP/1.1\r\n\r\n').toString('base64') }, headers)).status, 400);
  } finally { await dashboard.stop(); }
});

// An ephemeral test broker performs real UDP transfer; production desktop4245 is never touched.
test('actual UDP broker multiplexes heartbeat and reliable transfer on one socket', async () => {
  const peer = dgram.createSocket('udp4'); peer.bind(0, '127.0.0.1'); await once(peer, 'listening');
  const worker = new TelemetryWorker({ testOnlyAllowLoopback: true, testOnlyDesktopPort: 0, bindAddress: '127.0.0.1' });
  worker.configure({ target: '127.0.0.1', rate: 100, example: '42' });
  const originalAccept = worker.acceptPacket.bind(worker), sources = new Set();
  worker.acceptPacket = (packet, source) => { if (source.port === peer.address().port) originalAccept(packet, { ...source, port: 4244 }); };
  peer.on('message', (packet, source) => {
    sources.add(source.port);
    if (packet.subarray(0, 4).equals(Buffer.from('ASMS'))) peer.send(encodePacket({ role: 2, session: 99n, sequence: 1n }), source.port, source.address);
    const fragment = decodeReliable(packet);
    if (fragment?.kind === 1) {
      peer.send(encodeReliable({ ...fragment, kind: 2, payload: Buffer.alloc(0) }), source.port, source.address);
      peer.send(encodeReliable({ ...fragment, kind: 3, index: 0, count: 1, payload: Buffer.from('saved') }), source.port, source.address);
    }
  });
  try {
    worker.start(); await once(worker, 'ready');
    // Redirect destination only inside this test; normal worker always sends to Switch4244.
    const send = worker.socket.send.bind(worker.socket);
    worker.socket.send = (packet, port, address, callback) => send(packet, peer.address().port, address, callback);
    const deadline = performance.now() + 1000;
    while (!worker.peerSession && performance.now() < deadline) await new Promise(resolve => setTimeout(resolve, 10));
    assert.equal(worker.peerSession, 99n);
    assert.equal((await worker.editorRequest(Buffer.from('GET /status HTTP/1.1\r\n\r\n'))).toString(), 'saved');
    assert.equal(sources.size, 1);
  } finally { await worker.stop(); peer.close(); }
});

// Archive records preserve exact wire bytes and decoded words; the fixture is inside the project.
test('broker-owned raw capture appends synced exact records and reports write failures', async () => {
  const file = new URL('./.unified-capture-test.jsonl', import.meta.url), capture = new WireCapture(file);
  try {
    await capture.start();
    capture.record(Buffer.from('ASDTbytes'), { address: '192.168.1.2', port: 4244 }, { object_id: '0x00000001', sequence: 9007199254740993n });
    await capture.stop();
    const record = JSON.parse((await readFile(file, 'utf8')).trim());
    assert.equal(record.wire_hex, Buffer.from('ASDTbytes').toString('hex'));
    assert.equal(record.decoded.sequence, '9007199254740993');
    assert.equal(record.source, '192.168.1.2:4244');
    capture.enabled = true;
    capture.handle = { async appendFile() { throw Object.assign(new Error(), { code: 'ENOSPC' }); }, async close() {} };
    capture.record(Buffer.from('bad'), { address: '192.168.1.2', port: 4244 }, null);
    await capture.writing;
    assert.match(capture.snapshot().error, /ENOSPC/); assert.equal(capture.snapshot().enabled, false);
    await capture.stop();
  } finally { await unlink(file).catch(() => {}); }
});
