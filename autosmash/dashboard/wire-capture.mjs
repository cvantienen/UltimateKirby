import { mkdir, open } from 'node:fs/promises';

// One bounded writer records raw multiplexed packets without blocking the UDP callback.
export class WireCapture {
  constructor(file) {
    this.file = file;
    this.queue = [];
    this.enabled = false;
    this.error = null;
    this.dropped = 0;
    this.writing = null;
    this.handle = null;
  }

  // The server chooses the path; HTTP clients cannot request arbitrary filesystem writes.
  async start() {
    if (this.enabled) return;
    if (this.handle) await this.handle.close();
    await mkdir(new URL('.', this.file), { recursive: true });
    this.handle = await open(this.file, 'a', 0o600);
    this.enabled = true;
    this.error = null;
  }

  // Even malformed packets from the configured peer retain their exact bytes for later analysis.
  record(packet, source, decoded) {
    if (!this.enabled) return;
    if (packet.length > 1200) { this.dropped++; return; }
    if (this.queue.length >= 256) { this.dropped++; return; }
    this.queue.push(JSON.stringify({ received_at: new Date().toISOString(), received_unix_us: (BigInt(Date.now()) * 1000n).toString(), source: `${source.address}:${source.port}`,
      wire_hex: packet.toString('hex'), family: packet.subarray(0, 4).toString('ascii'), decoded,
      capture_queue_dropped: this.dropped }, (_key, value) => typeof value === 'bigint' ? value.toString() : value) + '\n');
    if (!this.writing) this.writing = this.drain();
  }

  // Sync completed batches so append failures are surfaced, never disguised as successful capture.
  async drain() {
    try {
      while (this.queue.length && this.enabled) {
        const batch = this.queue.splice(0, 32).join('');
        await this.handle.appendFile(batch);
        await this.handle.sync();
      }
    } catch (error) {
      this.error = `Telemetry capture stopped: ${error.code ?? 'write failed'}`;
      this.enabled = false;
      this.dropped += this.queue.length;
      this.queue.length = 0;
    } finally { this.writing = null; }
  }

  // Finish pending records before the shared broker releases its owned archive handle.
  async stop() {
    if (this.writing) await this.writing;
    this.enabled = false;
    if (this.handle) { await this.handle.close(); this.handle = null; }
  }

  snapshot() { return { enabled: this.enabled, error: this.error, queueDropped: this.dropped }; }
}
