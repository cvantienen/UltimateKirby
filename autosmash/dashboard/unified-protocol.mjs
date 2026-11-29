import { TextDecoder } from 'node:util';
import { DIAGNOSTIC_SCHEMA } from './diagnostic-schema.mjs';
const utf8 = new TextDecoder('utf-8', { fatal: true });

// Log records retain the core's little-endian header and bounded UTF-8 text.
export function decodeLog(packet) {
  if (!Buffer.isBuffer(packet) || packet.length < 36 || packet.length > 1060 || !packet.subarray(0, 4).equals(Buffer.from('ASLG'))
      || packet.readUInt16LE(4) !== 1 || packet.readUInt16LE(6) > 1 || packet.readUInt16LE(8) !== packet.length
      || packet.readUInt16LE(10) !== packet.length - 36) return null;
  try {
    const session = packet.readBigUInt64LE(12), sequence = packet.readBigUInt64LE(20);
    if (!session || !sequence) return null;
    return { session, sequence, dropped: packet.readBigUInt64LE(28).toString(), truncated: !!packet.readUInt16LE(6), text: utf8.decode(packet.subarray(36)) };
  } catch { return null; }
}

// Diagnostic envelopes carry exact raw u64 words, not rounded JavaScript numbers.
export function decodeDiagnostic(packet) {
  if (!Buffer.isBuffer(packet) || packet.length < 112 || packet.length > 624 || !packet.subarray(0, 4).equals(Buffer.from('ASDT'))
      || packet[4] !== 1 || packet[5] !== 0 || packet.readUInt16BE(6) !== packet.length - 24) return null;
  const payload = packet.subarray(24), group = payload.readUInt16LE(2);
  const session = packet.readBigUInt64BE(8), sequence = packet.readBigUInt64BE(16);
  if (!session || !sequence || payload.readUInt16LE(0) !== 2 || group > 29 || payload.readBigUInt64LE(4) !== session
      || payload.subarray(-32).some(byte => byte !== 0)) return null;
  const valid = payload.readBigUInt64LE(48);
  let count = 0;
  for (let i = 0; i < 64; i++) if (valid & (1n << BigInt(i))) count++;
  if (payload.length !== 88 + count * 8) return null;
  const key = group === 0 ? 'object' : group <= 8 ? 'attack' : group === 9 ? 'input' : group === 10 ? 'policy' : group === 29 ? 'extended_object' : 'feature';
  const fields = new Map(DIAGNOSTIC_SCHEMA[key].map(field => [field.index, field]));
  const words = [], values = [];
  let offset = 56;
  for (let i = 0; i < 64; i++) {
    if (!(valid & (1n << BigInt(i)))) { words.push(null); values.push(null); continue; }
    const word = payload.readBigUInt64LE(offset); offset += 8; words.push(word);
    const kind = fields.get(i)?.kind ?? 'Hex';
    let display;
    if (kind === 'Float') { const bits = Buffer.alloc(4); bits.writeUInt32LE(Number(word & 0xffffffffn)); const number = bits.readFloatLE(); if (!Number.isFinite(number)) return null; display = String(number); }
    else if (kind === 'Signed') display = BigInt.asIntN(64, word).toString();
    else if (kind === 'Boolean') { if (word > 1n) return null; display = word ? 'true' : 'false'; }
    else if (kind === 'Unsigned') display = word.toString();
    else display = `0x${word.toString(16).padStart(16, '0')}`;
    values.push({ raw: `0x${word.toString(16).padStart(16, '0')}`, display, meaning: null });
  }
  const label = start => {
    if (group < 11 || group > 28 || words.slice(start, start + 12).some(word => word === null)) return null;
    const bytes = Buffer.alloc(96); words.slice(start, start + 12).forEach((word, i) => bytes.writeBigUInt64LE(word, i * 8));
    const end = bytes.indexOf(0); try { return utf8.decode(bytes.subarray(0, end < 0 ? 96 : end)) || null; } catch { return null; }
  };
  return { session, sequence, object_id: `0x${payload.readUInt32LE(28).toString(16).padStart(8, '0')}`, group,
    category: payload.readUInt32LE(32), kind: payload.readInt32LE(36), sample_us: payload.readBigUInt64LE(20).toString(),
    sampleSequence: payload.readBigUInt64LE(12).toString(), dropped: payload.readBigUInt64LE(40).toString(), values, mode: label(8), recipe: label(20) };
}

// Reliable fragments share the established Switch heartbeat session and one monotonic transaction ID.
export function encodeReliable({ kind, session, transaction, index, count, payload = Buffer.alloc(0) }) {
  const packet = Buffer.alloc(28 + payload.length); packet.write('ASRQ'); packet[4] = 1; packet[5] = kind;
  packet.writeBigUInt64BE(session, 8); packet.writeBigUInt64BE(transaction, 16);
  packet.writeUInt16BE(index, 24); packet.writeUInt16BE(count, 26); payload.copy(packet, 28); return packet;
}

// Reject oversized, malformed and payload-bearing acknowledgments before changing transfer state.
export function decodeReliable(packet) {
  if (!Buffer.isBuffer(packet) || packet.length < 28 || packet.length > 1052 || !packet.subarray(0, 4).equals(Buffer.from('ASRQ'))
      || packet[4] !== 1 || packet[5] < 1 || packet[5] > 4 || packet.readUInt16BE(6) !== 0) return null;
  const fields = { kind: packet[5], session: packet.readBigUInt64BE(8), transaction: packet.readBigUInt64BE(16),
    index: packet.readUInt16BE(24), count: packet.readUInt16BE(26), payload: packet.subarray(28) };
  if (!fields.session || !fields.transaction || !fields.count || fields.count > 520 || fields.index >= fields.count
      || (fields.kind % 2 === 0 ? fields.payload.length !== 0 : fields.payload.length === 0)) return null;
  return fields;
}
