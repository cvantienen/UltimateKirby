const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { JSDOM } = require('../../workbench_ui/node_modules/jsdom');
function dashboard({ fetch, offlineSmoke = false } = {}) {
  const initial = { offline_smoke: offlineSmoke, version: '1.2.3', target: 'all', helpers: [], lan_editor: { connected: false }, source: 'local', destination: 'local', editor_endpoint: 'local', breakdown_endpoint: 'local' };
  const html = fs.readFileSync(path.join(__dirname, '../../workbench_ui/index.html'), 'utf8').replace('__TOKEN__', '"test"').replace('__INITIAL__', JSON.stringify(initial));
  const dom = new JSDOM(html, { runScripts: 'outside-only', url: 'http://127.0.0.1:12345/' });
  const window = dom.window;
  window.setInterval = () => 1;
  window.fetch = fetch || (() => new Promise(() => {}));
  const vm = require('node:vm');
  vm.runInContext(fs.readFileSync(path.join(__dirname, '../../workbench_ui/vendor/lucide.js'), 'utf8'), dom.getInternalVMContext());
  vm.runInContext(fs.readFileSync(path.join(__dirname, '../../workbench_ui/vendor/chart.js'), 'utf8'), dom.getInternalVMContext());
  vm.runInContext(fs.readFileSync(path.join(__dirname, '../../workbench_ui/dashboard.js'), 'utf8'), dom.getInternalVMContext());
  vm.runInContext([...window.document.scripts].find(script => script.textContent.includes('const TOKEN=')).textContent, dom.getInternalVMContext());
  return window;
}
test('four-section navigation defaults to Home and groups all tools without duplicating controls', () => {
  const w = dashboard(), d = w.document;
  assert.equal(d.body.dataset.workspace, 'home');
  assert.equal(d.querySelectorAll('#workbenchNav button').length, 4);
  assert.equal(d.querySelector('.tab.active').id, 'home');
  w.tab('live'); assert.equal(d.querySelector('.tab.active').id, 'connections');
  assert.equal(d.querySelectorAll('#workspace-pages button').length, 4);
  w.tab('gameLogs'); assert.equal(d.getElementById('lanLogs').closest('.tab').id, 'gameLogs');
  assert.equal(d.getElementById('lanText').closest('.tab').id, 'lanEditor');
  w.tab('workshop'); assert.equal(d.querySelector('.tab.active').id, 'editor');
  d.getElementById('workspace-advanced-button').click(); assert.equal(d.querySelector('.tab.active').id, 'breakdown');
  assert.equal(d.getElementById('workspace-advanced').open, true);
  w.tab('releases'); assert.equal(d.querySelector('.tab.active').id, 'ship');
  assert.equal(d.getElementById('target').closest('.tab').id, 'ship');
  d.getElementById('workspace-advanced-button').click(); assert.equal(d.querySelector('.tab.active').id, 'helpers');
  w.tab('history'); assert.equal(d.body.dataset.workspace, 'releases');
  w.tab('raw'); w.focusRaw('telemetry'); w.tab('editor'); w.tab('raw');
  assert.equal(d.body.classList.contains('raw-focus'), false);
  w.tab('missing-page'); assert.equal(d.querySelector('.tab.active').id, 'home');
  const ids = [...d.querySelectorAll('[id]')].map(e => e.id); assert.equal(new Set(ids).size, ids.length);
  for (const link of d.querySelectorAll('[onclick]')) {
    const match = link.getAttribute('onclick').match(/tab\('([^']+)'\)/);
    if (match) { w.tab(match[1]); assert.equal(d.querySelectorAll('.tab.active').length, 1); }
  }
  w.close();
});
test('Home uses actual local states and navigation does not trigger writes', () => {
  const w = dashboard(), d = w.document;
  let requests = 0; w.fetch = () => { requests++; return new Promise(() => {}); };
  w.updateHome({busy:true,status:'Validating local file',telemetry:{status:'Stopped'},lan_editor:{connected:true,host:'192.168.1.10',port:4242}});
  assert.match(d.getElementById('home-operation').textContent, /running.*Validating/);
  assert.match(d.getElementById('home-receiver').textContent, /Stopped/);
  assert.equal(d.getElementById('home-events').textContent, 'Not checked');
  w.updateHomeLogReception({receiving:true});
  assert.equal(d.getElementById('home-events').textContent, 'Receiving');
  for (const button of d.querySelectorAll('#workbenchNav button')) button.click();
  assert.equal(requests, 0);
  w.close();
});
test('grouped editing, transfer and release controls preserve preview and confirmation gates', async () => {
  const w = dashboard(), d = w.document, calls = [];
  w.run = (action, extra = {}) => calls.push({action, extra});
  w.tab('editor'); w.editorLoad(); assert.equal(calls.at(-1).action, 'editor-load');
  w.applyResult({result_id:'load',action:'editor-load',result:{load_id:'l',fighters:['kirby'],bytes:12,source:'local',sha256:'abc'}});
  w.editorOpenFighter(); assert.equal(calls.at(-1).action, 'editor-fighter');
  w.applyResult({result_id:'fighter',action:'editor-fighter',result:{fighter:'kirby',text:'original'}});
  d.getElementById('editorText').value='updated'; w.editorPreviewEdit(); assert.equal(calls.at(-1).action,'editor-preview');
  w.applyResult({result_id:'preview',action:'editor-preview',result:{plan_id:'p',fighter:'kirby',destination:'local',requires_ready:false,diff:'+updated',changes:{added:[],changed:['x'],removed:[]}}});
  w.confirm=()=>false; const count=calls.length; w.editorCommit(); assert.equal(calls.length,count);
  w.confirm=()=>true; w.editorCommit(); assert.equal(calls.at(-1).action,'editor-commit'); assert.equal(calls.at(-1).extra.confirmed,true);
  d.getElementById('editorText').dispatchEvent(new w.Event('input')); w.editorCommit(); assert.equal(calls.length,count+1);
  w.tab('sequences'); w.previewTransfer(); assert.equal(calls.at(-1).action,'preview');
  assert.equal(d.getElementById('commit').disabled,true); w.commitTransfer(); assert.equal(calls.at(-1).action,'preview');
  w.tab('breakdown'); w.breakdownPreview(); assert.equal(calls.at(-1).action,'breakdown-preview');
  w.tab('helpers'); d.getElementById('helper').add(new w.Option('sync_sequences.py','sync_sequences.py')); d.getElementById('helper').value='sync_sequences.py'; d.getElementById('arguments').value='--write';
  w.confirm=()=>false; const before=calls.length; w.runHelper(); assert.equal(calls.length,before);
  d.getElementById('arguments').value='--help'; w.runHelper(); assert.equal(calls.at(-1).action,'helper');
  w.tab('ship'); d.getElementById('release').value='1.2.3'; w.bump(); assert.equal(d.getElementById('release').value,'1.2.4');
  const ftpButton=[...d.querySelectorAll('button')].find(b=>b.textContent==='Configure FTP destinations'); ftpButton.click();
  assert.equal(d.getElementById('ftp-settings').open,true); assert.equal(d.querySelector('.tab.active').id,'ship');
  w.close();
});
test('fighter selection and source changes discard stale editor state through refresh', async () => {
  const w = dashboard(), d = w.document, calls = [];
  w.run = (action, extra) => calls.push({action, extra});
  w.applyResult({result_id:'load',action:'editor-load',result:{load_id:'l',fighters:['kirby','bowser'],bytes:12,source:'local',sha256:'abc'}});
  w.applyResult({result_id:'fighter',action:'editor-fighter',result:{fighter:'kirby',text:'kirby settings'}});
  d.getElementById('editorFighter').value='bowser'; d.getElementById('editorFighter').dispatchEvent(new w.Event('input'));
  w.editorPreviewEdit(); assert.equal(calls.length,0); assert.equal(d.getElementById('editorText').value,'');
  w.editorOpenFighter(); assert.equal(calls.at(-1).extra.fighter,'bowser');
  w.applyResult({result_id:'bowser',action:'editor-fighter',result:{fighter:'bowser',text:'bowser settings'}});
  d.getElementById('editorEndpoint').value='diagnostic'; d.getElementById('editorEndpoint').dispatchEvent(new w.Event('input'));
  w.operationControls(); w.editorPreviewEdit();
  assert.equal(calls.length,1); assert.equal(d.getElementById('editorText').disabled,true); assert.equal(d.getElementById('editorFighter').disabled,true);
  w.close();
});
test('build/upload lock immediately and start a new visible log after explicit readiness', async () => {
  const w = dashboard(), d = w.document, calls = []; let release;
  w.refresh=async()=>{}; w.confirm=()=>true;
  w.api=async(path,data)=>{calls.push({path,data});return new Promise(resolve=>{release=resolve;});};
  await w.run('upload'); assert.equal(calls.length,0); assert.match(d.getElementById('error').textContent,/ready box/);
  d.getElementById('ready').checked=true; d.getElementById('target').value='switch1';
  w.setConsoleOutput('previous operation log');
  const first=w.run('ship'); await w.run('build');
  assert.equal(d.getElementById('output').textContent, '');
  assert.equal(calls.length,1); assert.equal(calls[0].data.action,'ship'); assert.equal(calls[0].data.target,'switch1');
  assert.equal(d.getElementById('release').disabled,true); assert.equal(d.getElementById('editorSave').disabled,true);
  release({}); await first; w.close();
});
test('a pre-operation state response cannot unlock a newly accepted run', async () => {
  let resolveState;
  const w = dashboard({ fetch: () => new Promise(resolve => { resolveState = resolve; }) }), d = w.document;
  let writes = 0;
  w.api = async (path, data) => { if (data) writes++; return {}; };
  await w.run('build');
  assert.equal(writes, 1);
  resolveState({ ok: true, json: async () => ({ busy: false, status: 'Old idle state', output: 'old log', history: [], shipped: {}, lan_editor: { connected: false } }) });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(d.getElementById('release').disabled, true);
  assert.equal(d.getElementById('output').textContent, '');
  await w.run('build'); assert.equal(writes, 1);
  w.close();
});
test('legacy combined editing stays unavailable and cleared live logs never reappear', async () => {
  const w = dashboard(), d = w.document; let requests=0;
  w.showLanSetup({connected:true,host:'192.168.1.10',port:4244});
  w.api=async(path,data)=>{requests++; if(data)return {text:'[kirby.settings]',revision:'r',diff:'ok'};return {epoch:'e',receiving:true,dropped:2,entries:[{id:1,text:'first'},{id:2,text:'second'}]};};
  await w.lanLoad(); await w.lanPreview(); await w.lanSave();
  assert.equal(requests,0); assert.match(d.getElementById('error').textContent,/unavailable for split TOML/);
  assert.equal(d.getElementById('lanText').disabled,true); assert.equal(d.getElementById('lanSave').disabled,true);
  d.getElementById('lanText').dispatchEvent(new w.Event('input')); assert.equal(d.getElementById('lanSave').disabled,true);
  await w.lanPoll(); w.lanClearLogs(); w.lanClearLogs(); await w.lanPoll(); assert.equal(d.getElementById('lanLogs').textContent,'');
  d.getElementById('lanPause').checked=true; await w.lanPoll(); assert.match(d.getElementById('lanDropped').textContent,/sender unrecoverable: 2/);
  w.close();
});
test('live log polls do not overlap and raw follow preserves a scrolled-up view', async () => {
  const w = dashboard(), d = w.document; let requests=0, release;
  w.api=()=>{requests++;return new Promise(resolve=>{release=resolve;});};
  const first=w.lanPoll(); await w.lanPoll(); assert.equal(requests,1);
  release({epoch:'e',receiving:false,dropped:0,entries:[]}); await first;
  const out=d.getElementById('raw-telemetry'); Object.defineProperty(out,'scrollHeight',{value:1000}); Object.defineProperty(out,'clientHeight',{value:100}); out.scrollTop=200;
  w.renderRaw('telemetry'); assert.equal(out.scrollTop,200);
  out.scrollTop=900; w.renderRaw('telemetry'); assert.equal(out.scrollTop,1000);
  w.close();
});
test('readable events group repeats, filter categories, preserve raw export and escape markup', async () => {
  const w = dashboard(), d = w.document;
  const entries = [{id:1,text:'12:34:08 mapper delivered <img src=x>'},{id:2,text:'waiting'},{id:3,text:'waiting'},{id:4,text:'warning dropped report'}];
  w.renderGameLogs(entries);
  assert.equal(d.querySelectorAll('#event-feed details').length,3);
  assert.match(d.getElementById('event-feed').textContent,/×2/);
  assert.equal(d.querySelector('#event-feed img'),null);
  const detail=d.querySelector('#event-feed details'); detail.open=true;
  w.renderGameLogs(entries); assert.equal(d.querySelector('#event-feed details'),detail);
  d.getElementById('event-category').value='other';
  d.getElementById('lanFilter').value='mapper'; w.renderGameLogs(entries);
  assert.equal(d.querySelectorAll('#event-feed details').length,1);
  let copied=''; Object.defineProperty(w.navigator,'clipboard',{value:{writeText:async text=>{copied=text;}}});
  await w.copyLog('lanLogs'); assert.equal(copied,'1: 12:34:08 mapper delivered <img src=x>');
  d.getElementById('event-format').value='raw'; d.getElementById('event-format').dispatchEvent(new w.Event('change'));
  assert.equal(d.getElementById('lanLogs').hidden,false);
  assert.equal(d.getElementById('event-feed').hidden,true);
  w.close();
});
test('scrolled event feed stays put, reports new matches and pause leaves display frozen', async () => {
  const w=dashboard(), d=w.document, out=d.getElementById('event-feed');
  w.api=async()=>({epoch:'e',receiving:true,dropped:0,entries:[{id:1,text:'first'}]});
  await w.lanPoll();
  Object.defineProperty(out,'scrollHeight',{value:1000}); Object.defineProperty(out,'clientHeight',{value:100});
  out.scrollTop=200; out.dispatchEvent(new w.Event('scroll'));
  w.api=async()=>({epoch:'e',receiving:true,dropped:0,entries:[{id:1,text:'first'},{id:2,text:'second'}]});
  await w.lanPoll(); assert.equal(out.scrollTop,200);
  assert.match(d.getElementById('event-jump').textContent,/1 new/);
  d.getElementById('event-jump').click(); assert.equal(out.scrollTop,1000);
  d.getElementById('lanPause').checked=true; d.getElementById('lanPause').dispatchEvent(new w.Event('change'));
  w.api=async()=>({epoch:'e',receiving:true,dropped:0,entries:[{id:3,text:'third'}]});
  await w.lanPoll(); assert.doesNotMatch(out.textContent,/third/);
  assert.match(d.getElementById('event-meta').textContent,/View paused/);
  w.lanClearLogs(); assert.equal(out.textContent,'');
  d.getElementById('lanPause').checked=false; await w.lanPoll(); assert.match(out.textContent,/third/);
  w.close();
});
test('compact console filters, freezes latest output and preserves literal log content', () => {
  const w = dashboard(), d = w.document;
  w.setConsoleOutput('build ok\nERROR <img src=x>\nlast line');
  d.getElementById('outputFilter').value = 'error';
  d.getElementById('outputFilter').dispatchEvent(new w.Event('input'));
  assert.equal(d.getElementById('output').textContent, 'ERROR <img src=x>');
  assert.equal(d.getElementById('output').children.length, 0);
  w.freezeConsole(); w.setConsoleOutput('ERROR first'); w.setConsoleOutput('ERROR latest');
  assert.equal(d.getElementById('output').textContent, 'ERROR <img src=x>');
  w.freezeConsole();
  assert.equal(d.getElementById('output').textContent, 'ERROR latest');
  assert.match(d.getElementById('outputMeta').textContent, /1 visible lines/);
  w.close();
});
test('copy selection is scoped to its log, and visible export uses filtered text', async () => {
  const w = dashboard(), d = w.document;
  let copied = '', exported;
  Object.defineProperty(w.navigator, 'clipboard', { value: { writeText: async value => { copied = value; } } });
  w.URL.createObjectURL = blob => { exported = blob; return 'blob:test'; };
  w.URL.revokeObjectURL = () => {};
  w.HTMLAnchorElement.prototype.click = () => {};
  w.setConsoleOutput('first\nsecond');
  const range = d.createRange(); range.selectNodeContents(d.getElementById('output'));
  w.getSelection().addRange(range);
  await w.copyLog('output', true); assert.equal(copied, 'first\nsecond');
  w.getSelection().removeAllRanges();
  range.selectNodeContents(d.getElementById('status')); w.getSelection().addRange(range);
  copied = ''; await w.copyLog('output', true); assert.equal(copied, '');
  d.getElementById('outputFilter').value = 'second'; w.renderConsole();
  await w.copyLog('output'); assert.equal(copied, 'second');
  w.downloadLog('output'); assert.equal(exported.size, 6);
  w.close();
});
test('history cards and charts use actual outcomes, and timeline search hides unmatched runs', () => {
  const w = dashboard(), d = w.document, charts = [];
  w.Chart = class { static defaults = { font: {} }; constructor(element, config) { Object.assign(this, config); charts.push(this); } update() {} };
  const rows = [
    { id: 'a', action: 'build', status: 'success', time: '2026-01-01', details: { version: '1.0.0' } },
    { id: 'b', action: 'upload', status: 'failed', time: '2026-01-02', details: { version: '1.0.1', target: 'silent' } },
  ];
  w.drawHistory(rows, {});
  assert.equal(d.getElementById('runsSuccess').textContent, '1');
  assert.equal(d.getElementById('runsFailed').textContent, '1');
  assert.deepEqual(Array.from(charts[1].data.datasets[0].data), [1, 1, 0]);
  d.getElementById('historyFilter').value = 'silent'; w.filterHistory();
  assert.equal([...d.getElementById('historyRows').children].filter(row => !row.hidden).length, 1);
  assert.equal(d.querySelectorAll('table').length, 0);
  w.close();
});
test('stream center identifies actual endpoints and never treats old archives as live', async () => {
  const w = dashboard(), d = w.document;
  w.TextEncoder = TextEncoder; w.TextDecoder = TextDecoder; w.tab('connections');
  let receipt = '1';
  w.fetch = async () => ({ok:true,json:async()=>({
    telemetry:{text:JSON.stringify({source:'192.168.1.10:4244',received_unix_us:receipt,decoded:{object_id:'0x00000000',group:9,kind:22,sequence:'42'}})+'\n',bytes:400,truncated:false},
    diagnostic:{text:JSON.stringify({source:'192.168.1.10:4242',received_at:'2000-01-01',entries:[],dropped:2})+'\n',bytes:100,truncated:false},
    receiver:{running:true,ready:true,status:'Ready'},logs:{connected:true,receiving:false},
    connection:{connected:true,target:'192.168.1.10:4244'},
    raw_delivery:{stale:receipt === '1'}
  })});
  await w.pollRaw();
  assert.equal(d.getElementById('stream-telemetry-name').textContent, 'Raw telemetry');
  assert.match(d.getElementById('raw-telemetry-pane').querySelector('h3').textContent, /Shared ASDT diagnostics.*4244/);
  assert.match(d.getElementById('stream-telemetry-state').textContent, /waiting for raw telemetry/);
  assert.match(d.getElementById('stream-diagnostic-state').textContent, /reception paused/);
  assert.match(d.getElementById('raw-telemetry-summary').textContent, /group 9.*sequence 42/);
  const format = d.getElementById('raw-telemetry-format'); format.value = 'readable'; format.dispatchEvent(new w.Event('change'));
  assert.match(d.getElementById('raw-telemetry').textContent, /\n  "source"/);
  assert.equal(d.getElementById('raw-telemetry').children.length, 0);
  receipt = String(Date.now() * 1000); await w.pollRaw();
  assert.match(d.getElementById('stream-telemetry-state').textContent, /Raw telemetry arriving/);
  w.fetch = async () => { throw Error('offline'); }; await w.pollRaw();
  assert.match(d.getElementById('stream-telemetry-state').textContent, /state unknown/);
  assert.equal(d.getElementById('stream-telemetry-state').classList.contains('ok'), false);
  w.close();
});
test('stream center reads producer batches and does not date legacy monotonic receipts', async () => {
  const w = dashboard(), d = w.document;
  w.TextEncoder = TextEncoder; w.TextDecoder = TextDecoder; w.tab('connections');
  let receipt = Date.now() * 1000;
  w.fetch = async () => ({ok:true,json:async()=>({
    telemetry:{text:JSON.stringify({records:[{family:'ASDT',source:'192.168.1.20:4244',received_at:12345,
      ...(receipt == null ? {} : {received_unix_us:receipt}),decoded:{object_id:'3',group:0,kind:6,sequence:'9'}}]})+'\n',bytes:400,truncated:false},
    diagnostic:{text:'',bytes:0,truncated:false},receiver:{running:true,ready:true,status:'Ready'},logs:{connected:false,receiving:false},
    connection:{connected:true,target:'192.168.1.20:4244'},
    raw_delivery:{stale:receipt == null}
  })});
  await w.pollRaw();
  assert.match(d.getElementById('stream-telemetry-state').textContent, /Raw telemetry arriving/);
  assert.match(d.getElementById('stream-telemetry-detail').textContent, /192.168.1.20:4244/);
  assert.match(d.getElementById('raw-telemetry-summary').textContent, /object 3.*sequence 9/);
  receipt = null; await w.pollRaw();
  assert.match(d.getElementById('stream-telemetry-state').textContent, /waiting for raw telemetry/);
  assert.match(d.getElementById('stream-telemetry-detail').textContent, /No data received yet/);
  w.close();
});
test('log stream status follows broker freshness and renders reliable report archives', () => {
  const w = dashboard(), d = w.document;
  const data = {
    telemetry:{text:'',bytes:0}, receiver:{running:true,ready:true}, raw_delivery:{stale:true},
    diagnostic:{text:JSON.stringify({family:'ASLG',session:'77',report:'4',source:'192.168.1.20:4244',
      decoded:{id:4,text:'Counter <waiting>',status:'complete'}})+'\n',bytes:200},
    logs:{connected:true,receiving:true,text_delivery:{stale:false}}
  };
  w.updateStreamCenter(data);
  assert.match(d.getElementById('stream-diagnostic-state').textContent,/Game log reports arriving/);
  assert.match(d.getElementById('raw-diagnostic-summary').textContent,/Counter <waiting>/);
  assert.equal(d.getElementById('raw-diagnostic-summary').children.length,0);
  w.eval('rawStreams.diagnostic.text = ' + JSON.stringify(data.diagnostic.text));
  d.getElementById('raw-diagnostic-format').value='readable'; w.renderRaw('diagnostic');
  assert.match(d.getElementById('raw-diagnostic').textContent,/\[4\] Counter <waiting>/);
  data.logs.text_delivery.stale=true;
  w.updateStreamCenter(data);
  assert.match(d.getElementById('stream-diagnostic-state').textContent,/Waiting for game logs/);
  data.logs.receiving=false; w.updateStreamCenter(data);
  assert.match(d.getElementById('stream-diagnostic-state').textContent,/reception paused/);
  w.close();
});

test('helper safety flags after argument termination never bypass confirmation', () => {
  const w = dashboard(), d = w.document, calls = [];
  w.run = (action, extra) => calls.push({ action, extra });
  d.getElementById('helper').add(new w.Option('upload_sequences.py', 'upload_sequences.py'));
  d.getElementById('helper').value = 'upload_sequences.py';
  w.confirm = () => false;
  for (const args of ['-- --help', '-- --dry-run', '-- --verify-only', '--write --help']) {
    d.getElementById('arguments').value = args; w.runHelper();
  }
  assert.equal(calls.length, 0);
  d.getElementById('arguments').value = '--help'; w.runHelper();
  assert.equal(calls.length, 1);
  w.close();
});
test('local validation never uses a hidden remote endpoint file path', () => {
  const w = dashboard(), d = w.document, calls = [];
  w.run = (action, extra) => calls.push({ action, extra });
  d.getElementById('source').value = 'silent';
  d.getElementById('destination').value = 'diagnostic';
  d.getElementById('destinationFile').value = 'stale-local-file';
  w.validateFile(); assert.equal(calls.length, 0);
  assert.match(d.getElementById('error').textContent, /Computer file/);
  d.getElementById('destination').value = 'local'; w.validateFile();
  assert.equal(calls.at(-1).extra.file, 'stale-local-file');
  w.close();
});
test('non-JSON API errors retain HTTP context and unavailable state blocks writes until recovery', async () => {
  const w = dashboard({ fetch: async () => { throw Error('offline'); } }), d = w.document;
  w.fetch = async () => ({ ok: false, status: 503, json: async () => { throw Error('bad JSON'); } });
  await assert.rejects(w.api('/api/run', {}), /HTTP 503/);
  await new Promise(resolve => setImmediate(resolve));
  w.fetch = async () => { throw Error('offline'); };
  await w.refresh();
  assert.equal(d.getElementById('release').disabled, true);
  assert.equal(d.getElementById('badge').textContent, 'Unknown');
  let writes = 0; w.api = async (path, data) => {
    if (data) { writes++; return {}; }
    return { busy: false, status: 'Idle', output: '', history: [], shipped: {}, lan_editor: { connected: false } };
  };
  await w.run('build'); assert.equal(writes, 0);
  await w.refresh(); assert.equal(d.getElementById('release').disabled, false);
  assert.equal(d.getElementById('badge').textContent, 'Idle');
  w.close();
});
test('a reported editor disconnect discards received file and preview before reconnecting', async () => {
  const w = dashboard(), d = w.document;
  w.showLanSetup({ connected: true });
  w.api = async () => ({ text: '[kirby.settings]', revision: 'r', diff: 'ok' });
  await w.lanLoad(); await w.lanPreview();
  assert.equal(d.getElementById('lanSave').disabled, true);
  w.showLanSetup({ connected: false }); w.showLanSetup({ connected: true });
  assert.equal(d.getElementById('lanText').disabled, true);
  assert.equal(d.getElementById('lanSave').disabled, true);
  w.close();
});
test('raw freeze retains display but clear advances past all currently archived bytes', async () => {
  const w = dashboard(), d = w.document;
  w.TextEncoder = TextEncoder; w.TextDecoder = TextDecoder; w.tab('raw');
  let text = 'first Ω\n';
  w.api = async () => ({ telemetry: { text, bytes: Buffer.byteLength(text) }, diagnostic: { text: '', bytes: 0 }, receiver: {}, logs: {} });
  await w.pollRaw(); w.freezeRaw('telemetry'); text += 'while frozen\n'; await w.pollRaw();
  assert.equal(d.getElementById('raw-telemetry').textContent, 'first Ω\n');
  w.clearRaw('telemetry'); w.freezeRaw('telemetry');
  assert.equal(d.getElementById('raw-telemetry').textContent, '');
  text += 'after clear\n'; await w.pollRaw();
  assert.equal(d.getElementById('raw-telemetry').textContent, 'after clear\n');
  w.freezeRaw('telemetry'); text += 'latest\n'; await w.pollRaw(); w.freezeRaw('telemetry');
  assert.match(d.getElementById('raw-telemetry').textContent, /latest/);
  w.close();
});
test('standalone telemetry start is view-only and connection targets are sent only on explicit connect', async () => {
  const w = dashboard(), d = w.document, calls = [];
  w.refresh = async () => {}; w.pollRaw = async () => {};
  w.api = async (path, data) => { calls.push({ path, data }); return { running: data.operation === 'start', ready: data.operation === 'start', status: data.operation === 'start' ? 'Ready · waiting for connection' : 'Stopped' }; };
  w.showTelemetry({ running: false, ready: false, status: 'Stopped' });
  assert.equal(d.getElementById('telemetrySubscribe').disabled, true);
  d.getElementById('lanHost').value = '192.168.1.10';
  await w.telemetryAction('start');
  assert.equal(calls.length, 1); assert.equal(calls[0].path, '/api/telemetry');
  assert.equal(calls[0].data.operation, 'start'); assert.equal(calls[0].data.endpoint, undefined);
  assert.equal(d.getElementById('telemetrySubscribe').disabled, false);
  assert.equal(d.getElementById('telemetryFrame').getAttribute('src'), '/telemetry/?session=test');
  let connects = 0;
  w.fetch = async (url, options) => { connects++; assert.match(url, /connect\?endpoint=192\.168\.1\.10%3A4244/); assert.equal(options.headers['X-Workbench-Token'], 'test'); return { ok: true }; };
  await w.telemetrySubscribe(); assert.equal(connects, 1);
  await w.telemetryAction('stop');
  assert.equal(d.getElementById('telemetryFrame').hidden, true);
  assert.equal(d.getElementById('telemetryFrame').hasAttribute('src'), false);
  assert.equal(d.getElementById('telemetrySubscribe').disabled, true);
  w.close();
});
test('unavailable standalone receiver hides stale embedded view and refuses connection actions', async () => {
  const w = dashboard({ fetch: async () => { throw Error('offline'); } }), d = w.document;
  await new Promise(resolve => setImmediate(resolve));
  w.showTelemetry({ running: true, ready: true, status: 'Ready' });
  w.api = async () => { throw Error('offline'); };
  await w.refresh();
  assert.equal(d.getElementById('telemetryFrame').hidden, true);
  assert.equal(d.getElementById('telemetryFrame').hasAttribute('src'), false);
  assert.match(d.getElementById('telemetryConnectionStatus').textContent, /state unknown/);
  let writes = 0; w.api = async () => { writes++; return {}; }; w.fetch = async () => { writes++; return { ok: true }; };
  await w.telemetryAction('start'); await w.telemetrySubscribe(); await w.benchmarkAction('start');
  assert.equal(writes, 0); w.close();
});
test('offline smoke labels the server guard and disables operations while preserving local telemetry view controls', async () => {
  const w = dashboard({ offlineSmoke: true }), d = w.document, calls = [];
  assert.equal(d.getElementById('offline-smoke').hidden, false);
  assert.match(d.getElementById('offline-smoke').textContent, /Server blocks/);
  w.operationControls(); w.showLanSetup({ connected: true });
  w.showBenchmark({ running: false }); w.showTelemetry({ ready: true, running: true, status: 'Ready' });
  for (const id of ['editorSave', 'lanConnect', 'lanReceiveLogs', 'benchmarkStart', 'telemetrySubscribe']) assert.equal(d.getElementById(id).disabled, true, id);
  assert.equal(d.getElementById('close').disabled, false);
  assert.equal(d.getElementById('telemetryStop').disabled, false);
  w.api = async (path, data) => { calls.push({ path, data }); return { running: true, ready: true, status: 'Ready' }; };
  await w.run('verify'); await w.lanRequest('connect'); await w.benchmarkAction('start'); await w.telemetrySubscribe();
  assert.equal(calls.length, 0);
  w.refresh = async () => {};
  await w.telemetryAction('start');
  assert.equal(calls.length, 1); assert.equal(calls[0].path, '/api/telemetry'); assert.equal(calls[0].data.operation, 'start');
  w.close();
});
test('raw panes filter independently, freeze display, clear by byte cursor and retain literal text', async () => {
  const w = dashboard(), d = w.document;
  w.TextEncoder = TextEncoder; w.TextDecoder = TextDecoder;
  w.tab('raw');
  let telemetry = 'first Ω\n<img src=x> shield\n', diagnostic = 'mapper one\nmapper two\n';
  w.fetch = async () => ({ok:true,json:async()=>({
    telemetry:{text:telemetry,bytes:Buffer.byteLength(telemetry),truncated:false},
    diagnostic:{text:diagnostic,bytes:Buffer.byteLength(diagnostic),truncated:false},
    logs:{connected:true,error:''},receiver:{status:'Ready'}
  })});
  await w.pollRaw();
  d.getElementById('raw-telemetry-filter').value = 'shield';
  d.getElementById('raw-telemetry-filter').dispatchEvent(new w.Event('input'));
  assert.equal(d.getElementById('raw-telemetry').textContent, '<img src=x> shield');
  assert.equal(d.getElementById('raw-telemetry').children.length, 0);
  assert.equal(d.getElementById('raw-diagnostic').textContent, diagnostic);
  w.freezeRaw('telemetry'); telemetry += 'new shield\n'; diagnostic += 'mapper three\n';
  await w.pollRaw();
  assert.equal(d.getElementById('raw-telemetry').textContent, '<img src=x> shield');
  assert.match(d.getElementById('raw-diagnostic').textContent, /mapper three/);
  w.freezeRaw('telemetry'); await w.pollRaw();
  w.clearRaw('telemetry'); telemetry += 'after clear shield\n'; await w.pollRaw();
  assert.equal(d.getElementById('raw-telemetry').textContent, 'after clear shield');
  assert.match(d.getElementById('raw-diagnostic').textContent, /mapper one/);
  w.toggleSidebar(); assert.ok(d.body.classList.contains('sidebar-hidden'));
  assert.equal(d.getElementById('sidebarToggle').getAttribute('aria-expanded'), 'false');
  w.toggleSidebar(); assert.equal(d.getElementById('sidebarToggle').getAttribute('aria-expanded'), 'true');
  w.close();
});

test('shared FTP group is reachable from editing and transfers without sending requests', () => {
  const w = dashboard(), d = w.document;
  let requests = 0; w.api = async () => { requests++; return {}; };
  for (const page of ['editor', 'sequences']) {
    w.tab(page);
    d.getElementById(page).querySelector('[onclick="openFtpSettings()"]').click();
    assert.equal(d.querySelector('.tab.active').id, 'ship');
    assert.equal(d.getElementById('ftp-settings').open, true);
  }
  assert.equal(d.getElementById('ready').closest('fieldset').id, 'ftp-operations');
  assert.equal(d.getElementById('switch1Host').closest('fieldset').id, 'ftp-operations');
  assert.equal(d.querySelector('#workbenchNav a').getAttribute('href'), '/battle/');
  assert.equal(requests, 0); w.close();
});
test('starting a run clears frozen output and opens its console immediately', async () => {
  const w = dashboard(), d = w.document;
  w.refresh = async () => {}; w.api = async () => ({});
  w.setConsoleOutput('old'); w.freezeConsole(); w.setConsoleOutput('old pending');
  await w.run('build');
  assert.equal(d.getElementById('output').textContent, '');
  assert.equal(d.getElementById('outputFreeze').getAttribute('aria-pressed'), 'false');
  assert.equal(d.getElementById('operationConsole').open, true);
  w.setConsoleOutput('new'); assert.equal(d.getElementById('output').textContent, 'new');
  w.close();
});
test('Home polls current stream status without requiring a visit to Connection hub', async () => {
  const w = dashboard(), d = w.document;
  w.TextEncoder = TextEncoder; w.TextDecoder = TextDecoder;
  let requests = 0;
  w.api = async path => { requests++; assert.equal(path, '/api/raw'); return {
    telemetry: { text: '', bytes: 0 }, diagnostic: { text: '', bytes: 0 },
    receiver: { running: true, ready: true }, logs: {},
    connection: { connected: true, target: '192.168.1.10:4244' },
    raw_delivery: { stale: false, age_ms: 10 }, capture: { enabled: false }
  }; };
  await w.pollRaw();
  assert.equal(requests, 1); assert.match(d.getElementById('home-telemetry').textContent, /arriving/);
  w.tab('editor'); await w.pollRaw(); assert.equal(requests, 1); w.close();
});
