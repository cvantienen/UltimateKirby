import test from 'node:test';
import assert from 'node:assert/strict';
import dgram from 'node:dgram';
import http from 'node:http';
import { once } from 'node:events';
import { setTimeout as delay } from 'node:timers/promises';
import { TelemetryWorker, encodePacket, decodePacket, decodeFighterObservation, decodeGameContext, isPrivateIPv4, parseExample } from '../dashboard/telemetry.mjs';
import { CurlFtp, REMOTE_PLUGIN, REMOTE_CONFIG, verifiedUpload, validateNro, KitOperations } from '../dashboard/operations.mjs';
import { createDashboard } from '../dashboard/server.mjs';

// Waiting for a condition instead of an arbitrary long sleep keeps network tests fast and deterministic.
async function eventually(predicate, timeoutMs = 3000) {
  const deadline = performance.now() + timeoutMs;
  while (!predicate()) {
    if (performance.now() > deadline) throw new Error('Timed out waiting for test condition.');
    await delay(10);
  }
}

// Golden bytes are shared with the Rust implementation; the packet has eight big-endian u64 fields.
test('cross-language protocol golden vector and malformed rejection', () => {
  const fields = { role: 1, session: 99n, sequence: 1n, timestamp: 1234n, acknowledged: 0n, echoed: 0n, received: 0n, example: 123n };
  const golden = '41534d53010100000000000000000063000000000000000100000000000004d2000000000000000000000000000000000000000000000000000000000000007b';
  const packet = encodePacket(fields);
  assert.equal(packet.length, 64);
  assert.equal(packet.toString('hex'), golden);
  assert.deepEqual(decodePacket(packet, 1), fields);
  assert.equal(decodePacket(packet), null);
  for (const length of [0, 63, 65]) assert.equal(decodePacket(Buffer.alloc(length), 1), null);
  for (const offset of [0, 4, 5, 6, 7]) {
    const malformed = Buffer.from(packet); malformed[offset] = 9;
    assert.equal(decodePacket(malformed, 1), null);
  }
  const highBitMagic = Buffer.from(packet); highBitMagic[0] |= 0x80;
  assert.equal(decodePacket(highBitMagic, 1), null);
  for (const name of ['session', 'sequence']) assert.equal(decodePacket(encodePacket({ ...fields, [name]: 0n }), 1), null);
  assert.equal(isPrivateIPv4('127.0.0.1'), false);
  assert.equal(isPrivateIPv4('127.0.0.1', true), true);
  for (const address of ['10.0.0.1', '172.16.0.1', '172.31.255.255', '192.168.1.1']) assert.equal(isPrivateIPv4(address), true);
  for (const address of ['8.8.8.8', '172.32.0.1', '192.168.01.1', '10.0.0.999', '10.0.0.1/path', '::1']) assert.equal(isPrivateIPv4(address), false);
  assert.equal(parseExample('18446744073709551615'), (1n << 64n) - 1n);
  for (const value of ['-1', '1.2', '18446744073709551616', 42]) assert.throws(() => parseExample(value));
});

// Shared Rust golden bytes verify actual field decoding rather than JavaScript-generated packets.
test('fighter observations decode, expire, reject malformed data, and preserve diagnostics', () => {
  const packet = Buffer.from('41534f42010200000000000000000063000000000000000100000000000003e8000000000000000700000006ffffffff00000002c120000041a00000bf80000041480000404000000000000000000000', 'hex');
  const decoded = decodeFighterObservation(packet);
  assert.deepEqual(decoded.observation, { playerEntryIdentifier: 0, fighterObjectIdentifier: 7,
    fighterKind: 6, statusKind: -1, situationKind: 2, positionX: -10, positionY: 20,
    facingDirection: -1, damagePercent: 12.5, animationFrame: 3 });
  for (const offset of [0, 4, 5, 6, 72]) {
    const malformed = Buffer.from(packet); malformed[offset] ^= 0x80;
    assert.equal(decodeFighterObservation(malformed), null);
  }
  const invalidFloat = Buffer.from(packet); invalidFloat.writeFloatBE(NaN, 52);
  assert.equal(decodeFighterObservation(invalidFloat), null);
  const worker = new TelemetryWorker({ testOnlyAllowLoopback: true });
  worker.configure({ target: '127.0.0.1', rate: 100, example: '42' });
  worker.running = true;
  const source = { address: '127.0.0.1', port: 4244 };
  worker.acceptPacket(packet, source);
  assert.equal(worker.fighterObservations.size, 0, 'diagnostic session must establish the sender first');
  worker.acceptPacket(encodePacket({ role: 2, session: 99n, sequence: 1n }), source);
  worker.acceptPacket(packet, source);
  assert.equal(worker.metrics().fighterObservations.length, 1);
  assert.equal(worker.received, 1, 'observation packets do not change diagnostic counts');
  const newer = Buffer.from(packet); newer.writeBigUInt64BE(2n, 16);
  worker.acceptPacket(newer, source);
  const sample = worker.fighterObservations.get(0);
  worker.acceptPacket(packet, source);
  assert.equal(worker.fighterObservations.get(0), sample);
  sample.receivedAt -= 300;
  assert.equal(worker.metrics().fighterObservations.length, 0);
  worker.acceptPacket(encodePacket({ role: 2, session: 100n, sequence: 1n }), source);
  assert.equal(worker.fighterObservations.size, 0, 'restart clears previous fighter samples');
});

test('expanded observations preserve exact motion IDs, names, stocks and unavailable context', () => {
  const packet = Buffer.from('41534f42020200000000000000000063000000000000000100000000000003e8000000000000000700000006ffffffff00000002c120000041a00000bf8000004148000040400000000000123456789a000000033f800000c0000000000000000000000000000000', 'hex');
  const sample = decodeFighterObservation(packet);
  assert.equal(sample.observation.motionIdentifier, String(0x123456789a));
  assert.equal(sample.observation.remainingStocks, 3);
  assert.equal(sample.observation.velocityY, -2);
  const unavailableStocks = Buffer.from(packet); unavailableStocks.writeUInt32BE(0xFFFFFFFF, 80);
  assert.equal(decodeFighterObservation(unavailableStocks).observation.remainingStocks, null);
  const badVelocity = Buffer.from(packet); badVelocity.writeFloatBE(Infinity, 84);
  assert.equal(decodeFighterObservation(badVelocity), null);
  const context = Buffer.alloc(64); context.write('ASCT'); context[4] = 1; context[5] = 2;
  context.writeBigUInt64BE(99n, 8); context.writeBigUInt64BE(1n, 16);
  assert.equal(decodeGameContext(context).available, false);
  const worker = new TelemetryWorker({ testOnlyAllowLoopback: true });
  worker.configure({ target: '127.0.0.1', rate: 100, example: '42' }); worker.running = true;
  const source = { address: '127.0.0.1', port: 4244 };
  worker.acceptPacket(encodePacket({ role: 2, session: 99n, sequence: 1n }), source);
  const mario = Buffer.from(packet); mario.writeInt32BE(0, 40); mario.writeInt32BE(0, 44);
  worker.acceptPacket(mario, source);
  assert.equal(worker.metrics().fighterObservations[0].fighterName, 'Mario');
  assert.equal(worker.metrics().fighterObservations[0].statusLabel, 'Standing / idle');
  assert.deepEqual(worker.metrics().fighterObservations[0].statusNativeNames, ['WAIT']);
  assert.equal(worker.metrics().fighterObservations[0].facingLabel, 'Facing left');
  worker.acceptPacket(context, source);
  assert.equal(worker.metrics().fighterObservations.length, 0);
  assert.equal(worker.metrics().gameContext.available, false);
  assert.match(worker.metrics().gameContext.phaseLabel, /not identified/);
  context.writeBigUInt64BE(2n, 16); context.writeUInt32BE(1, 32); context.writeUInt32BE(1, 36);
  context.writeUInt32BE(2, 44); context.writeInt32BE(5, 48);
  worker.acceptPacket(context, source);
  assert.equal(worker.metrics().gameContext.stageIdentifier, 5);
  worker.gameContext.receivedAt -= 300;
  assert.equal(worker.metrics().gameContext.stageIdentifier, null);
  const malformed = Buffer.from(context); malformed[52] = 1;
  assert.equal(decodeGameContext(malformed), null);
});

// A real local peer uses the same fixed ports while the test-only flag permits loopback instead of RFC1918.
test('real UDP continuous streams, spoof rejection, RTT, peer restart, and socket rebind', async t => {
  const peer = dgram.createSocket('udp4');
  peer.bind(4244, '127.0.0.1'); await once(peer, 'listening');
  const blocker = dgram.createSocket('udp4');
  blocker.bind(4245, '127.0.0.1'); await once(blocker, 'listening');
  const worker = new TelemetryWorker({ testOnlyAllowLoopback: true, bindAddress: '127.0.0.1', retryMinimumMs: 20, retryMaximumMs: 50 });
  t.after(async () => { await worker.stop(); await new Promise(resolve => peer.close(resolve)); });
  worker.configure({ target: '127.0.0.1', rate: 100, example: '123' });
  assert.throws(() => worker.configure({ target: '127.0.0.1', rate: 1001, example: '0' }));
  let lastRequest;
  let requests = 0;
  peer.on('message', packet => { lastRequest = decodePacket(packet, 1); requests++; });
  worker.start();
  await eventually(() => !!worker.socketError);
  assert.equal(worker.bound, false);
  await new Promise(resolve => blocker.close(resolve));
  await eventually(() => worker.bound && requests >= 3);
  assert.equal(lastRequest.example, 123n);
  assert.equal(worker.received, 0, 'sending does not need a reply');
  const reply = (session, sequence, overrides = {}) => encodePacket({ role: 2, session, sequence, timestamp: 5000n + sequence, acknowledged: lastRequest.sequence, echoed: lastRequest.timestamp, received: requests, example: 42n, ...overrides });
  const transmit = bytes => peer.send(bytes, 4245, '127.0.0.1');
  transmit(reply(99n, 1n));
  await eventually(() => worker.received === 1);
  assert.equal(worker.metrics().incomingExample, '42');
  assert.ok(worker.rttMs !== null && worker.rttMs >= 0);
  transmit(reply(99n, 3n, { acknowledged: 999999n }));
  transmit(reply(99n, 2n, { acknowledged: 0n }));
  await eventually(() => worker.received === 3);
  assert.equal(worker.gaps, 1);
  assert.equal(worker.reordered, 1);
  const oldRtt = worker.rttMs;
  transmit(reply(99n, 4n, { echoed: 1n }));
  await eventually(() => worker.received === 4);
  assert.equal(worker.rttMs, oldRtt, 'wrong timestamp cannot fabricate RTT');
  const rogue = dgram.createSocket('udp4');
  await new Promise(resolve => rogue.send(reply(99n, 5n), 4245, '127.0.0.1', resolve));
  await new Promise(resolve => rogue.close(resolve));
  transmit(Buffer.alloc(64));
  await eventually(() => worker.rejected >= 2);
  transmit(reply(100n, 1n));
  await eventually(() => worker.peerSession === 100n);
  assert.equal(worker.rttMs, null, 'peer session change clears pending old acknowledgments');
  assert.equal(worker.gaps, 1, 'restart is not a sequence gap');
  await eventually(() => worker.pending.size > 0);
  assert.ok(worker.pending.size <= 4096);
  worker.lastSeen = performance.now() - 3100;
  assert.equal(worker.metrics().stale, true);
  const previousSession = worker.session;
  await worker.stop(); worker.start();
  await eventually(() => worker.bound && requests > 6);
  assert.notEqual(worker.session, previousSession);
  assert.equal(worker.received, 0);
  await eventually(() => worker.history.length > 0);
  assert.ok(worker.metrics().sendBytesPerSecond > 0);
});

// A fake UDP worker isolates browser API authorization tests from real network activity.
test('HTTP is loopback-only and mutation APIs require origin, capability, JSON, and fixed fields', async t => {
  const worker = { target: '', start() {}, async stop() {}, metrics() { return { target: this.target }; }, configure(body) { if (!isPrivateIPv4(body.target)) throw new Error('Private IPv4 required.'); this.target = body.target; } };
  let builds = 0; let uploads = 0;
  const operations = { state: { busy: false }, async build() { builds++; }, async upload() { uploads++; }, log() {}, stop() {} };
  const dashboard = await createDashboard({ port: 0, worker, operations });
  t.after(() => dashboard.stop());
  assert.match(dashboard.origin, /^http:\/\/127\.0\.0\.1:/);
  const html = await (await fetch(dashboard.origin)).text();
  const capability = html.match(/name="autosmash-capability" content="([a-f0-9]+)"/)[1];
  const headers = { Origin: dashboard.origin, 'Content-Type': 'application/json', 'X-Autosmash-Capability': capability };
  const post = (url, body, requestHeaders = headers) => fetch(dashboard.origin + url, { method: 'POST', headers: requestHeaders, body: JSON.stringify(body) });
  assert.equal((await post('/api/build', {}, { 'Content-Type': 'application/json' })).status, 403);
  assert.equal((await post('/api/build', {}, { ...headers, Origin: 'https://evil.example' })).status, 403);
  assert.equal((await post('/api/build', {}, { ...headers, Origin: dashboard.origin + '/' })).status, 403);
  assert.equal((await post('/api/build', {}, { ...headers, 'X-Autosmash-Capability': '0'.repeat(64) })).status, 403);
  assert.equal((await post('/api/build', {}, { ...headers, 'Content-Type': 'text/plain' })).status, 415);
  assert.equal((await post('/api/build', { command: 'arbitrary' })).status, 400);
  assert.equal((await post('/api/upload', { smashClosed: true, path: '/other' })).status, 400);
  assert.equal((await post('/api/configure', { target: '8.8.8.8', rate: 100, example: '0' })).status, 400);
  assert.equal((await post('/api/configure', { target: '192.168.1.42', rate: 100, example: '42' })).status, 200);
  assert.equal((await post('/api/upload', { smashClosed: false })).status, 400);
  assert.equal((await post('/api/build', {})).status, 202);
  assert.equal(builds, 1);
  assert.equal((await post('/api/upload', { smashClosed: true })).status, 202);
  assert.equal(uploads, 1);
  operations.state.busy = true;
  assert.equal((await post('/api/build', {})).status, 409);
  assert.equal((await fetch(dashboard.origin + '/api/metrics', { headers: { Origin: 'https://evil.example' } })).status, 403);
  assert.equal((await fetch(dashboard.origin + '/api/metrics')).status, 200);
  const unexpectedHostStatus = await new Promise((resolve, reject) => {
    http.get(dashboard.origin + '/api/metrics', { headers: { Host: 'evil.example' } }, response => { response.resume(); resolve(response.statusCode); }).on('error', reject);
  });
  assert.equal(unexpectedHostStatus, 403);
  assert.equal((await fetch(dashboard.origin + '/unknown')).status, 404);
});

// An in-memory FTP fake records write order and simulates corrupt backups without contacting a Switch.
test('all backups verified before replacements; backup failure never replaces originals', async () => {
  const payloads = [{ path: REMOTE_PLUGIN, bytes: Buffer.from('new-plugin') }, { path: REMOTE_CONFIG, bytes: Buffer.from('new-config') }];
  const makeFtp = corrupt => {
    const files = new Map([[REMOTE_PLUGIN, Buffer.from('old-plugin')], [REMOTE_CONFIG, Buffer.from('old-config')]]);
    const writes = [];
    return { files, writes, async download(remote) { if (corrupt && remote.includes('.backup-') && remote.startsWith(REMOTE_CONFIG)) return Buffer.from('corrupt'); return files.get(remote) ?? null; }, async upload(remote, bytes) { writes.push(remote); files.set(remote, bytes); } };
  };
  const broken = makeFtp(true);
  await assert.rejects(verifiedUpload(broken, payloads), /Backup verification failed/);
  assert.equal(broken.files.get(REMOTE_PLUGIN).toString(), 'old-plugin');
  assert.equal(broken.files.get(REMOTE_CONFIG).toString(), 'old-config');
  const good = makeFtp(false);
  const result = await verifiedUpload(good, payloads);
  assert.equal(result.backups.length, 2);
  assert.equal(result.replacements.length, 2);
  assert.ok(good.writes.slice(0, 2).every(remote => remote.includes('.backup-')));
  assert.deepEqual(good.writes.slice(2), [REMOTE_PLUGIN, REMOTE_CONFIG]);
  assert.equal(result.replacements[0].sha256.length, 64);
  const pathValidator = new CurlFtp('192.168.1.42');
  assert.match(pathValidator.url(result.backups[0].backupPath), /\.backup-/);
  const missingFiles = new Map();
  const initiallyAbsent = { async download(remote) { return missingFiles.get(remote) ?? null; }, async upload(remote, bytes) { missingFiles.set(remote, bytes); } };
  const absentResult = await verifiedUpload(initiallyAbsent, payloads);
  assert.ok(absentResult.backups.every(backup => backup.absent));
  assert.equal(absentResult.replacements.length, 2);
  const replacementFailure = makeFtp(false);
  const normalDownload = replacementFailure.download;
  replacementFailure.download = async remote => remote === REMOTE_CONFIG && replacementFailure.writes.includes(REMOTE_CONFIG) ? Buffer.from('corrupt-final') : normalDownload(remote);
  await assert.rejects(verifiedUpload(replacementFailure, payloads), /Replacement readback failed/);
  assert.ok(replacementFailure.writes.slice(0, 2).every(remote => replacementFailure.files.has(remote)));
  const absent = { async download() { return null; }, async upload() { throw new Error('Unexpected replacement'); } };
  await assert.rejects(verifiedUpload(absent, [{ path: '/evil', bytes: Buffer.alloc(0) }]), /Unapproved/);
});

// Missing-file handling deliberately accepts less than a generic FTP 550 to prevent unsafe overwrites.
test('FTP paths are fixed; ambiguous missing errors fail closed; curl uses argument arrays', async () => {
  assert.throws(() => new CurlFtp('8.8.8.8'));
  const calls = [];
  let response = { code: 78, stdout: Buffer.alloc(0), stderr: '< 550 Permission denied\n' };
  const ftp = new CurlFtp('192.168.1.42', { runner: async (...args) => { calls.push(args); return response; } });
  assert.throws(() => ftp.url('/arbitrary'));
  assert.throws(() => ftp.url(REMOTE_PLUGIN + '.backup-../../evil'));
  await assert.rejects(ftp.download(REMOTE_PLUGIN, { allowMissing: true }), /ambiguous/);
  response = { ...response, stderr: '< 550 File not found\n' };
  assert.equal(await ftp.download(REMOTE_PLUGIN, { allowMissing: true }), null);
  await assert.rejects(ftp.download(REMOTE_PLUGIN), /ambiguous/);
  response = { code: 0, stdout: Buffer.from('readback'), stderr: '' };
  assert.equal((await ftp.download(REMOTE_CONFIG)).toString(), 'readback');
  await ftp.upload(REMOTE_CONFIG, Buffer.from('config'));
  for (const [command, args] of calls) {
    assert.equal(command, 'curl'); assert.ok(Array.isArray(args));
    assert.equal(args[0], '--disable');
    assert.ok(args.includes('--noproxy')); assert.ok(args.includes('--proto'));
    assert.match(args.at(-1), /^ftp:\/\/192\.168\.1\.42:5000\//);
  }
  assert.equal(calls.at(-1)[2].input.toString(), 'config');
  assert.throws(() => validateNro(Buffer.alloc(64)), /NRO0/);
  const nro = Buffer.alloc(64); nro.write('NRO0', 0x10); validateNro(nro);
});

// Missing build tools and a failed rebuild invalidate previous artifact success without running a real build.
test('missing build prerequisite and failed rebuild never label stale artifacts latest', async () => {
  const operations = new KitOperations('/unused', { runner: async () => { throw Object.assign(new Error('missing cargo'), { code: 'ENOENT' }); } });
  operations.state.buildStatus = 'success'; operations.state.latestArtifactSha256 = 'old';
  await operations.build();
  assert.equal(operations.state.buildStatus, 'failed');
  assert.equal(operations.state.latestArtifactSha256, null);
  assert.match(operations.state.output, /Missing prerequisite/);
  let count = 0;
  const failed = new KitOperations('/unused', { runner: async () => ({ code: count++ === 0 ? 0 : 1 }) });
  await failed.build();
  assert.equal(failed.state.buildStatus, 'failed');
  assert.match(failed.state.output, /old artifacts are not marked latest/);
  assert.throws(() => new KitOperations('/unused', { artifactOverride: '../evil.nro' }));
  assert.throws(() => new KitOperations('/unused', { artifactOverride: '/absolute.nro' }));
  await assert.rejects(failed.upload('192.168.1.42', false), /fully closed/);
});
