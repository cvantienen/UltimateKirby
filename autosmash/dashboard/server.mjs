import http from 'node:http';
import { randomBytes, timingSafeEqual } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { TelemetryWorker, parseExample } from './telemetry.mjs';
import { KitOperations } from './operations.mjs';
import { localAssets } from './local-assets.mjs';

// The server exposes just these packaged browser assets; requests cannot choose a filesystem path.
const ASSETS = new Map([['/app.js', ['app.js', 'text/javascript']], ['/view-model.mjs', ['view-model.mjs', 'text/javascript']], ['/field-definitions.mjs', ['field-definitions.mjs', 'text/javascript']], ['/style.css', ['style.css', 'text/css']]]);
const DASHBOARD_DIRECTORY = path.dirname(fileURLToPath(import.meta.url));
const KIT_DIRECTORY = path.dirname(DASHBOARD_DIRECTORY);

// Small JSON requests keep accidental huge inputs from consuming the desktop's memory.
async function readJson(request, maximum = 4096) {
  if (request.headers['content-type']?.split(';')[0].trim().toLowerCase() !== 'application/json') throw Object.assign(new Error('Use application/json.'), { status: 415 });
  const chunks = [];
  let size = 0;
  for await (const chunk of request) {
    size += chunk.length;
    if (size > maximum) throw Object.assign(new Error('Request is too large.'), { status: 413 });
    chunks.push(chunk);
  }
  try {
    const value = JSON.parse(Buffer.concat(chunks).toString('utf8'));
    if (!value || typeof value !== 'object' || Array.isArray(value)) throw new Error();
    return value;
  } catch { throw Object.assign(new Error('Expected a JSON object.'), { status: 400 }); }
}

// Requiring the launch token as well as an exact browser origin protects local buttons against drive-by websites.
function authorize(request, origin, capability) {
  if (request.headers.host !== new URL(origin).host || request.headers.origin !== origin || request.headers['sec-fetch-site'] === 'cross-site') throw Object.assign(new Error('Exact same-origin request required.'), { status: 403 });
  const supplied = request.headers['x-autosmash-capability'];
  if (typeof supplied !== 'string' || !/^[a-f0-9]{64}$/.test(supplied) || !timingSafeEqual(Buffer.from(supplied), Buffer.from(capability))) throw Object.assign(new Error('Launch capability required.'), { status: 403 });
}

// The HTTP listener is loopback-only; UDP separately listens on the home network for the Switch stream.
export async function createDashboard({ port = 8080, target, rate = 100, example = '42', artifactOverride, worker = new TelemetryWorker(), operations = new KitOperations(KIT_DIRECTORY, { artifactOverride }) } = {}) {
  const capability = randomBytes(32).toString('hex');
  if (target) worker.configure({ target, rate, example });
  else {
    if (!Number.isInteger(rate) || rate < 1 || rate > 1000) throw new Error('Rate must be an integer from 1 to 1000.');
    worker.rate = rate;
    worker.example = parseExample(example);
  }
  let origin;
  const activeOperations = new Set();
  const server = http.createServer(async (request, response) => {
    response.setHeader('Cache-Control', 'no-store');
    response.setHeader('X-Content-Type-Options', 'nosniff');
    response.setHeader('Referrer-Policy', 'no-referrer');
    response.setHeader('Content-Security-Policy', "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self'; connect-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'");
    const sendJson = (status, value) => { response.writeHead(status, { 'Content-Type': 'application/json' }); response.end(JSON.stringify(value)); };
    try {
      if (request.headers.host !== new URL(origin).host) return sendJson(403, { error: 'Unexpected Host header.' });
      if (request.method === 'GET' && request.url === '/') {
        const html = (await readFile(path.join(DASHBOARD_DIRECTORY, 'index.html'), 'utf8')).replace('{{CAPABILITY}}', capability);
        response.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
        response.end(html);
      } else if (request.method === 'GET' && ASSETS.has(request.url)) {
        const [name, type] = ASSETS.get(request.url);
        response.writeHead(200, { 'Content-Type': `${type}; charset=utf-8` });
        response.end(await readFile(path.join(DASHBOARD_DIRECTORY, name)));
      } else if (request.method === 'GET' && (request.url === '/api/assets' || request.url.startsWith('/local-assets/'))) {
        if (request.headers.origin && request.headers.origin !== origin || request.headers['sec-fetch-site'] === 'cross-site') return sendJson(403, { error: 'Cross-origin assets are not allowed.' });
        response.setHeader('Cross-Origin-Resource-Policy', 'same-origin');
        if (request.url === '/api/assets') return sendJson(200, localAssets.catalog);
        const image = await localAssets.readImage(request.url);
        if (!image) return sendJson(404, { error: 'Local image not found.' });
        response.writeHead(200, { 'Content-Type': image.type });
        response.end(image.bytes);
      } else if (request.url.startsWith('/api/workbench/')) {
        authorize(request, origin, capability);
        if (request.method === 'GET' && request.url === '/api/workbench/state') return sendJson(200, worker.diagnosticState());
        if (request.method === 'GET' && request.url === '/api/workbench/logs') return sendJson(200, { entries: worker.logs, next: worker.logSequence.toString(), dropped: worker.logDropped, session: worker.peerSession?.toString() ?? null });
        if (request.method !== 'POST' || !['/api/workbench/connect', '/api/workbench/editor', '/api/workbench/capture'].includes(request.url)) return sendJson(404, { error: 'Unknown workbench operation.' });
        const body = await readJson(request, request.url.endsWith('/editor') ? 710000 : 4096);
        if (request.url.endsWith('/capture')) {
          if (Object.keys(body).some(key => key !== 'enabled') || typeof body.enabled !== 'boolean') throw new Error('Capture requires only an enabled Boolean.');
          if (body.enabled) await worker.capture.start(); else await worker.capture.stop();
          return sendJson(200, worker.capture.snapshot());
        }
        if (request.url.endsWith('/connect')) {
          if (Object.keys(body).some(key => !['target', 'rate'].includes(key))) throw new Error('Unexpected workbench configuration field.');
          if (worker.target && worker.target !== body.target) throw Object.assign(new Error('Broker already targets another Switch; change it explicitly in the dashboard.'), { status: 409 });
          worker.configure({ target: body.target, rate: body.rate ?? worker.rate, example: worker.example.toString() });
          return sendJson(200, { ok: true });
        }
        if (Object.keys(body).some(key => !['request', 'target'].includes(key)) || body.target !== worker.target
            || typeof body.request !== 'string' || !/^[A-Za-z0-9+/]*={0,2}$/.test(body.request)) throw new Error('Invalid editor bridge request or target.');
        const bytes = Buffer.from(body.request, 'base64'), separator = bytes.indexOf('\r\n\r\n');
        if (separator < 0 || separator > 4096) throw new Error('Invalid editor request headers.');
        const head = bytes.subarray(0, separator).toString('ascii');
        if (!/^(GET \/(?:status|sequences)|PUT \/sequences) HTTP\/1\.1\r\n/.test(head + '\r\n')) throw new Error('Only status, load and save editor operations are allowed.');
        const result = await worker.editorRequest(bytes);
        return sendJson(200, { response: result.toString('base64') });
      } else if (request.method === 'GET' && request.url === '/api/metrics') {
        if (request.headers.origin && request.headers.origin !== origin) return sendJson(403, { error: 'Cross-origin metrics are not allowed.' });
        sendJson(200, { telemetry: worker.metrics(), operations: operations.state });
      } else if (request.method === 'POST' && ['/api/configure', '/api/build', '/api/upload'].includes(request.url)) {
        authorize(request, origin, capability);
        const body = await readJson(request);
        if (request.url === '/api/configure') {
          if (Object.keys(body).some(key => !['target', 'rate', 'example'].includes(key))) throw new Error('Unexpected configuration field.');
          if (operations.state.busy) throw Object.assign(new Error('Wait for the current build or upload before changing the target.'), { status: 409 });
          worker.configure(body);
          sendJson(200, { ok: true });
        } else {
          if (operations.state.busy) return sendJson(409, { error: 'Another operation is running.' });
          const expected = request.url === '/api/build' ? [] : ['smashClosed'];
          if (Object.keys(body).some(key => !expected.includes(key))) throw new Error('Unexpected operation field; commands and paths cannot be supplied.');
          if (request.url === '/api/upload' && (body.smashClosed !== true || !worker.target)) throw new Error('Configure a private Switch address and confirm Smash is closed.');
          const operation = request.url === '/api/build' ? operations.build() : operations.upload(worker.target, body.smashClosed);
          activeOperations.add(operation);
          operation.catch(error => { operations.log(error.message); }).finally(() => activeOperations.delete(operation));
          sendJson(202, { ok: true });
        }
      } else sendJson(404, { error: 'Not found.' });
    } catch (error) { if (!response.headersSent) sendJson(error.status ?? 400, { error: error.message }); else response.end(); }
  });
  server.requestTimeout = 10_000;
  server.headersTimeout = 10_000;
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(port, '127.0.0.1', resolve); });
  origin = `http://127.0.0.1:${server.address().port}`;
  worker.start();
  return {
    origin, worker, operations,
    // Awaiting shutdown makes tests deterministic and releases all owned ports and subprocesses.
    async stop() {
      operations.stop();
      server.closeAllConnections();
      await Promise.all([worker.stop(), new Promise(resolve => server.close(resolve)), ...activeOperations]);
    }
  };
}

// CLI flags configure values only; they never choose a shell command or a remote upload destination.
function parseArguments(args) {
  const options = {};
  for (let index = 0; index < args.length; index += 2) {
    const flag = args[index];
    const value = args[index + 1];
    if (!['--switch', '--rate', '--example', '--port', '--artifact'].includes(flag) || !value) throw new Error('Usage: node server.mjs [--switch PRIVATE_IP] [--rate 1..1000] [--example UINT64] [--port 8080] [--artifact relative/path.nro]');
    if (flag === '--switch') options.target = value;
    if (flag === '--example') options.example = value;
    if (flag === '--artifact') options.artifactOverride = value;
    if (flag === '--rate' || flag === '--port') {
      const number = Number(value);
      const maximum = flag === '--rate' ? 1000 : 65535;
      if (!Number.isInteger(number) || number < 1 || number > maximum) throw new Error(`${flag} requires an integer from 1 through ${maximum}.`);
      options[flag === '--rate' ? 'rate' : 'port'] = number;
    }
  }
  return options;
}

// Running this module directly starts the desktop; importing it from tests does not start any service.
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    if (Number(process.versions.node.split('.')[0]) < 22) throw new Error('Node.js 22 or newer is required.');
    const dashboard = await createDashboard(parseArguments(process.argv.slice(2)));
    console.log(`AutoSmash dashboard: ${dashboard.origin}\nUDP desktop :4245 → Switch :4244. Open the address above in your browser. Build and upload require separate explicit clicks.`);
    let closing = false;
    const close = async () => { if (closing) return; closing = true; await dashboard.stop(); };
    process.once('SIGINT', close);
    process.once('SIGTERM', close);
  } catch (error) { console.error(error.message); process.exitCode = 1; }
}
