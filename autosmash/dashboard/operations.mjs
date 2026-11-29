import { spawn } from 'node:child_process';
import { readFile, realpath, stat } from 'node:fs/promises';
import { createHash, randomBytes } from 'node:crypto';
import path from 'node:path';
import { isPrivateIPv4 } from './telemetry.mjs';

// Upload destinations are deliberately fixed: users cannot turn the dashboard into a general FTP client.
export const REMOTE_PLUGIN = '/atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libautosmash.nro';
export const REMOTE_CONFIG = '/ultimate/autosmash/config.toml';
const DEFAULT_ARTIFACT = 'target/aarch64-skyline-switch/release/libautosmash.nro';
const OUTPUT_LIMIT = 128 * 1024;
const DOWNLOAD_LIMIT = 64 * 1024 * 1024;

// SHA-256 makes backup and final readback comparisons independent of file names or FTP success messages.
export function fingerprint(bytes) { return createHash('sha256').update(bytes).digest('hex'); }

// Skyline's artifact must contain the executable NRO magic at its documented header offset.
export function validateNro(bytes) {
  if (bytes.length < 0x14 || !bytes.subarray(0x10, 0x14).equals(Buffer.from('NRO0'))) throw new Error('Artifact is not an NRO: expected NRO0 at byte offset 0x10.');
}

// Subprocesses receive argument arrays, never a shell; output and execution duration are bounded.
export function runCommand(command, args, { cwd, input, onOutput, timeoutMs = 120_000, maxBytes = OUTPUT_LIMIT, signal } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { cwd, shell: false, stdio: ['pipe', 'pipe', 'pipe'], signal });
    const chunks = [];
    let count = 0;
    let stderr = '';
    let failure;
    const timer = setTimeout(() => { failure = new Error(`${command} timed out.`); child.kill('SIGTERM'); }, timeoutMs);
    child.stdout.on('data', chunk => {
      count += chunk.length;
      if (count > maxBytes && !onOutput) { failure = new Error(`${command} exceeded the output limit.`); child.kill('SIGTERM'); }
      else if (!onOutput) chunks.push(chunk);
      onOutput?.(chunk.toString());
    });
    child.stderr.on('data', chunk => { stderr = (stderr + chunk.toString()).slice(-OUTPUT_LIMIT); onOutput?.(chunk.toString()); });
    child.stdin.on('error', () => { /* Early FTP failure can close stdin before all bytes have been read. */ });
    child.on('error', error => { clearTimeout(timer); reject(error); });
    child.on('close', code => { clearTimeout(timer); if (failure) reject(failure); else resolve({ code, stdout: Buffer.concat(chunks), stderr }); });
    child.stdin.end(input);
  });
}

// Curl is only used with anonymous FTP on a validated home-network Switch address and fixed destinations.
export class CurlFtp {
  constructor(target, { runner = runCommand, signal } = {}) {
    if (!isPrivateIPv4(target)) throw new Error('FTP requires a private Switch IPv4 address.');
    this.target = target;
    this.runner = runner;
    this.signal = signal;
  }

  // Only the two known files and timestamped sibling backups can be addressed remotely.
  url(remotePath) {
    const allowed = [REMOTE_PLUGIN, REMOTE_CONFIG].some(base => remotePath === base || (remotePath.startsWith(base + '.backup-') && /^\d{8}T\d{9}Z-[a-f0-9]{12}$/.test(remotePath.slice((base + '.backup-').length))));
    if (!allowed) throw new Error('Remote path is not an approved autosmash destination or backup.');
    return `ftp://${this.target}:5000${remotePath}`;
  }

  // Curl's FTP transcript must explicitly say a file is absent; permission errors and generic 550 fail closed.
  async download(remotePath, { allowMissing = false } = {}) {
    const result = await this.runner('curl', ['--disable', '--silent', '--show-error', '--verbose', '--fail', '--noproxy', '*', '--proto', '=ftp', '--connect-timeout', '8', '--max-time', '90', '--user', 'anonymous:', this.url(remotePath)], { maxBytes: DOWNLOAD_LIMIT, signal: this.signal });
    if (result.code === 0) return result.stdout;
    const responses = result.stderr.split(/\r?\n/).filter(line => /^< 550(?:[ -])/.test(line));
    const explicitMissing = responses.length === 1 && /^< 550[ -](?:File not found\.?|No such file(?: or directory)?\.?|File does not exist\.?)$/i.test(responses[0]);
    if (allowMissing && result.code === 78 && explicitMissing) return null;
    throw new Error(`FTP download failed or missing-file status is ambiguous for ${remotePath}: ${result.stderr.slice(-1200)}`);
  }

  // Uploads stream their bytes through stdin; no password, temporary file, deletion, or arbitrary command is used.
  async upload(remotePath, bytes) {
    const result = await this.runner('curl', ['--disable', '--silent', '--show-error', '--fail', '--noproxy', '*', '--proto', '=ftp', '--connect-timeout', '8', '--max-time', '90', '--user', 'anonymous:', '--upload-file', '-', this.url(remotePath)], { input: bytes, signal: this.signal });
    if (result.code !== 0) throw new Error(`FTP upload failed for ${remotePath}: ${result.stderr.slice(-1200)}`);
  }
}

// All existing payloads are downloaded, backed up, and verified before either original is replaced.
export async function verifiedUpload(ftp, payloads, report = () => {}) {
  const suffix = new Date().toISOString().replace(/[-:.]/g, '') + '-' + randomBytes(6).toString('hex');
  const backups = [];
  for (const item of payloads) {
    if (![REMOTE_PLUGIN, REMOTE_CONFIG].includes(item.path)) throw new Error('Unapproved upload destination.');
    const original = await ftp.download(item.path, { allowMissing: true });
    if (original === null) {
      report(`Confirmed absent: ${item.path}; no previous bytes to back up.`);
      backups.push({ path: item.path, absent: true });
    } else {
      const backupPath = `${item.path}.backup-${suffix}`;
      await ftp.upload(backupPath, original);
      const readback = await ftp.download(backupPath);
      const sha256 = fingerprint(original);
      if (!Buffer.isBuffer(readback) || fingerprint(readback) !== sha256) throw new Error(`Backup verification failed for ${item.path}; originals were not replaced.`);
      backups.push({ path: item.path, backupPath, sha256 });
      report(`Backup verified SHA-256 ${sha256}: ${backupPath}`);
    }
  }
  const replacements = [];
  for (const item of payloads) {
    await ftp.upload(item.path, item.bytes);
    const readback = await ftp.download(item.path);
    const sha256 = fingerprint(item.bytes);
    if (!Buffer.isBuffer(readback) || fingerprint(readback) !== sha256) throw new Error(`Replacement readback failed for ${item.path}. Verified backups remain; restore manually before launching Smash.`);
    replacements.push({ path: item.path, sha256 });
    report(`Replacement verified SHA-256 ${sha256}: ${item.path}`);
  }
  return { backups, replacements };
}

// Local artifacts and configuration are read only from inside the standalone kit, including resolved symlinks.
async function readContainedFile(root, relative) {
  const canonicalRoot = await realpath(root);
  const candidate = await realpath(path.resolve(root, relative));
  if (!candidate.startsWith(canonicalRoot + path.sep)) throw new Error('Local file must remain inside the autosmash kit.');
  const metadata = await stat(candidate);
  if (!metadata.isFile() || metadata.size > DOWNLOAD_LIMIT) throw new Error('Local payload must be a regular file smaller than 64 MiB.');
  return readFile(candidate);
}

// Build and upload share one lock so a rebuild cannot race an upload of its artifact.
export class KitOperations {
  constructor(root, { runner = runCommand, ftpFactory = (target, options) => new CurlFtp(target, options), artifactOverride } = {}) {
    if (artifactOverride && (path.isAbsolute(artifactOverride) || artifactOverride.split(/[\\/]/).includes('..') || !artifactOverride.endsWith('.nro'))) throw new Error('Artifact override must be a relative .nro path inside autosmash, without parent traversal.');
    this.root = root;
    this.runner = runner;
    this.ftpFactory = ftpFactory;
    this.artifact = artifactOverride ?? DEFAULT_ARTIFACT;
    this.explicitOverride = !!artifactOverride;
    this.state = { busy: false, action: null, buildStatus: 'not-built', uploadStatus: 'not-started', output: '', artifact: this.artifact, latestArtifactSha256: null };
  }

  // Output is a bounded transcript, displayed as text rather than executable HTML.
  log(text) { this.state.output = (this.state.output + text + '\n').slice(-OUTPUT_LIMIT); }

  // A build invalidates any previous success first; only this completed invocation can mark an artifact latest.
  async build() {
    if (this.state.busy) throw new Error('Another operation is already running.');
    this.state.busy = true;
    this.state.action = 'build';
    this.state.output = '';
    this.state.buildStatus = 'building';
    this.state.latestArtifactSha256 = null;
    this.controller = new AbortController();
    try {
      const probe = await this.runner('cargo', ['skyline', '--version'], { cwd: this.root, signal: this.controller.signal });
      if (probe.code !== 0) throw new Error('Missing cargo-skyline prerequisite. Install Rust and cargo-skyline with the Switch target/toolchain before building.');
      this.log('Running cargo skyline build --release in autosmash (no shell).');
      const result = await this.runner('cargo', ['skyline', 'build', '--release'], { cwd: this.root, onOutput: text => this.log(text), timeoutMs: 15 * 60_000, signal: this.controller.signal });
      if (result.code !== 0) throw new Error(`Build failed (exit ${result.code}); old artifacts are not marked latest.`);
      const bytes = await readContainedFile(this.root, DEFAULT_ARTIFACT);
      validateNro(bytes);
      this.state.latestArtifactSha256 = fingerprint(bytes);
      this.state.buildStatus = 'success';
      this.log(`Build succeeded: ${DEFAULT_ARTIFACT}. SHA-256 ${this.state.latestArtifactSha256}`);
      if (this.explicitOverride) this.log(`Upload still selects your deliberate prebuilt override ${this.artifact}; it is not labeled the latest build output.`);
    } catch (error) {
      this.state.buildStatus = 'failed';
      this.log(error.code === 'ENOENT' ? 'Missing prerequisite: cargo or artifact not found. Install Rust/cargo-skyline and build the standalone kit.' : error.message);
    } finally { this.state.busy = false; this.state.action = null; }
  }

  // Upload is always separate from build and requires an explicit declaration that Smash is closed.
  async upload(target, smashClosed) {
    if (this.state.busy) throw new Error('Another operation is already running.');
    if (smashClosed !== true) throw new Error('Confirm Smash Ultimate is fully closed before uploading.');
    if (!isPrivateIPv4(target)) throw new Error('FTP requires a private Switch IPv4 address.');
    this.state.busy = true;
    this.state.action = 'upload';
    this.state.uploadStatus = 'uploading';
    this.controller = new AbortController();
    try {
      const artifact = await readContainedFile(this.root, this.artifact);
      validateNro(artifact);
      if (!this.explicitOverride && (this.state.buildStatus !== 'success' || fingerprint(artifact) !== this.state.latestArtifactSha256)) throw new Error('Build successfully in this dashboard before uploading; the artifact is unverified or changed. A deliberate CLI --artifact override may select a prebuilt NRO.');
      const config = await readContainedFile(this.root, 'config/config.toml');
      const ftp = this.ftpFactory(target, { signal: this.controller.signal });
      this.state.uploadResult = await verifiedUpload(ftp, [{ path: REMOTE_PLUGIN, bytes: artifact }, { path: REMOTE_CONFIG, bytes: config }], text => this.log(text));
      this.state.uploadStatus = 'success';
    } catch (error) { this.state.uploadStatus = 'failed'; this.log(error.message); }
    finally { this.state.busy = false; this.state.action = null; }
  }

  // Closing the desktop also cancels any child process it owns.
  stop() { this.controller?.abort(); }
}
