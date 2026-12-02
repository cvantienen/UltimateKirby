'use strict';
let consoleText = '', consoleFrozen = false, consolePending = null;
let activityChart = null, outcomeChart = null;
function visibleLog(text, filter) {
  const query = filter.trim().toLowerCase();
  return query ? text.split('\n').filter(line => line.toLowerCase().includes(query)).join('\n') : text;
}
function renderConsole() {
  const out = $('output');
  const bottom = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
  const value = visibleLog(consoleText, $('outputFilter').value);
  // Leave a user's selection intact when polling has no visible changes.
  if (out.textContent !== value) out.textContent = value;
  if ($('outputFollow').checked && bottom) out.scrollTop = out.scrollHeight;
  $('outputMeta').textContent = `${value ? value.split('\n').length.toLocaleString() : 0} visible lines${consoleFrozen ? ' · frozen' : ''}`;
}
function setConsoleOutput(value) {
  if (consoleFrozen) { consolePending = value; return; }
  consoleText = value;
  renderConsole();
}
function freezeConsole() {
  consoleFrozen = !consoleFrozen;
  $('outputFreeze').textContent = consoleFrozen ? 'Resume' : 'Freeze';
  $('outputFreeze').setAttribute('aria-pressed', String(consoleFrozen));
  if (!consoleFrozen && consolePending !== null) { consoleText = consolePending; consolePending = null; }
  renderConsole();
}
async function copyLog(id, selected = false) {
  const selection = window.getSelection();
  const target = id === 'lanLogs' && !$('event-feed').hidden ? $('event-feed') : $(id);
  const value = selected ? selection && target.contains(selection.anchorNode) && target.contains(selection.focusNode) ? selection.toString() : '' : id === 'lanLogs' ? gameLogText : target.textContent;
  if (!value) { error(selected ? 'Select text inside this log first.' : 'No visible log text to copy.'); return; }
  try {
    await navigator.clipboard.writeText(value);
    $('status').textContent = selected ? 'Selected log text copied' : 'Visible log copied';
  } catch (_) { error('Clipboard unavailable. Select the log text and use your system Copy shortcut.'); }
}
function downloadLog(id) {
  const value = id === 'lanLogs' ? gameLogText : $(id).textContent;
  if (!value) { error('No visible log text to export.'); return; }
  const url = URL.createObjectURL(new Blob([value], { type: 'text/plain;charset=utf-8' }));
  const link = document.createElement('a');
  link.href = url; link.download = id.includes('diagnostic') || id === 'lanLogs' ? 'diagnostic-visible.log' : id.includes('telemetry') ? 'telemetry-visible.log' : 'workbench-visible.log';
  document.body.append(link); link.click(); link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
function paintActivity(rows) {
  const completed = rows.filter(row => row.status === 'success').length;
  const failed = rows.filter(row => row.status === 'failed').length;
  $('runsTotal').textContent = rows.length.toLocaleString();
  $('runsSuccess').textContent = completed.toLocaleString();
  $('runsFailed').textContent = failed.toLocaleString();
  $('runsOther').textContent = (rows.length - completed - failed).toLocaleString();
  const recent = rows.slice(-12);
  const totals = [completed, failed, rows.length - completed - failed];
  $('chartEmpty').hidden = rows.length > 0;
  $('activityCharts').hidden = rows.length === 0;
  if (!window.Chart || !rows.length) return;
  if (!activityChart) {
    Chart.defaults.color = '#a1aec6';
    Chart.defaults.borderColor = '#25334b';
    Chart.defaults.font.family = 'system-ui';
    activityChart = new Chart($('activityChart'), {
      type: 'bar',
      data: { labels: [], datasets: [{ label: 'Recorded operation', data: [], borderRadius: 4, backgroundColor: [] }] },
      options: { responsive: true, maintainAspectRatio: false, animation: false, plugins: { legend: { display: false }, tooltip: { callbacks: {} } }, scales: { y: { display: false, min: 0, max: 1.3 }, x: { grid: { display: false }, ticks: { maxRotation: 0, autoSkip: true, font: { size: 10 } } } } }
    });
    outcomeChart = new Chart($('outcomeChart'), {
      type: 'doughnut',
      data: { labels: ['Success', 'Failed', 'Other'], datasets: [{ data: totals, backgroundColor: ['#57dfb0', '#ff8396', '#baa4ff'], borderWidth: 0, spacing: 3 }] },
      options: { responsive: true, maintainAspectRatio: false, animation: false, cutout: '76%', plugins: { legend: { position: 'bottom', labels: { boxWidth: 8, padding: 10, font: { size: 10 } } } } }
    });
  }
  // Keep tooltip records aligned with each update rather than the first render.
  activityChart.options.plugins.tooltip.callbacks.label = context => {
    const row = recent[context.dataIndex];
    return row ? `${row.action} · ${row.status} · ${new Date(row.time).toLocaleString()}` : '';
  };
  activityChart.data.labels = recent.map(row => row.details.version || row.action);
  activityChart.data.datasets[0].data = recent.map(() => 1);
  activityChart.data.datasets[0].backgroundColor = recent.map(row => row.status === 'success' ? '#57dfb0' : row.status === 'failed' ? '#ff8396' : '#baa4ff');
  outcomeChart.data.datasets[0].data = totals;
  activityChart.update('none'); outcomeChart.update('none');
}
const workspaceSections = {
  home: { label: 'Home', pages: [] },
  live: { label: 'Live monitor', pages: [['connections', 'Connection setup'], ['telemetry', 'Battle telemetry'], ['gameLogs', 'Game event logs'], ['raw', 'Raw evidence']] },
  workshop: { label: 'Edit & transfer', pages: [['editor', 'Fighter editor'], ['lanEditor', 'Live config editor'], ['sequences', 'Sequence transfers']] },
  releases: { label: 'Build & releases', pages: [['ship', 'Build & upload'], ['history', 'Release activity']] }
};
const sectionPages = new Map(Object.entries(workspaceSections).flatMap(([section, info]) => info.pages.map(([page]) => [page, section])));
sectionPages.set('breakdown', 'workshop'); sectionPages.set('helpers', 'releases');
const lastWorkspacePages = { live: 'connections', workshop: 'editor', releases: 'ship' };
function navigateWorkspace(name) {
  const section = Object.hasOwn(workspaceSections, name) ? name : sectionPages.get(name);
  if (!section) name = 'home';
  const current = section || 'home';
  const page = current === 'home' ? 'home' : Object.hasOwn(workspaceSections, name) ? lastWorkspacePages[current] : name;
  if (current !== 'home') lastWorkspacePages[current] = page;
  document.body.dataset.workspace = current;
  for (const button of document.querySelectorAll('#workbenchNav button')) {
    const active = button.dataset.section === current; button.classList.toggle('active', active); button.setAttribute('aria-current', active ? 'page' : 'false');
  }
  for (const panel of document.querySelectorAll('.tab')) panel.classList.toggle('active', panel.id === page);
  $('workspace-title').textContent = workspaceSections[current].label;
  const pages = $('workspace-pages'); pages.replaceChildren(); pages.hidden = current === 'home';
  for (const [id, label] of workspaceSections[current].pages) {
    const button = document.createElement('button'); button.textContent = label; button.dataset.page = id;
    button.classList.toggle('active', id === page); button.setAttribute('aria-current', id === page ? 'page' : 'false'); button.onclick = () => tab(id); pages.append(button);
  }
  $('workspace-advanced').hidden = !['workshop', 'releases'].includes(current);
  $('workspace-advanced').open = ['breakdown', 'helpers'].includes(page);
  $('workspace-advanced-button').textContent = current === 'workshop' ? 'Split combined source files…' : 'Run advanced helper…';
  $('workspace-advanced-button').onclick = () => tab(current === 'workshop' ? 'breakdown' : 'helpers');
  if (page !== 'raw') { document.body.classList.remove('raw-focus'); document.querySelectorAll('.raw-pane').forEach(p => p.classList.remove('focused')); }
  try { localStorage.setItem('wb-tab', page); } catch (_) {}
}
function initWorkspace() {
  const home = document.createElement('section'); home.id = 'home'; home.className = 'tab';
  home.innerHTML = '<div class="home-hero"><div class="eyebrow">KIRBY ASSIST / CONTROL ROOM</div><h2>One workspace. Three clear workflows.</h2><p>Inspect live evidence, refine fighter settings, or prepare a release. Nothing connects or writes to a Switch until you explicitly choose it.</p></div><div class="home-workflows"><button onclick="tab(\'live\')"><i data-lucide="radio"></i><strong>Live monitor</strong><span>Connect once, identify each stream, then inspect telemetry, events and raw evidence.</span></button><button onclick="tab(\'workshop\')"><i data-lucide="square-pen"></i><strong>Edit &amp; transfer</strong><span>Edit one fighter or a complete configuration. Preview and validate before saving.</span></button><button onclick="tab(\'releases\')"><i data-lucide="rocket"></i><strong>Build &amp; releases</strong><span>Prepare a version, verify device readiness, and review recorded release outcomes.</span></button></div><div class="home-summary"><h3>Workspace now</h3><p id="home-operation" role="status">Checking local operation status…</p><p id="home-receiver">Telemetry receiver state unknown.</p><p id="home-events">Event connection state unknown.</p><p class="help">Live evidence shares computer UDP 4245 ↔ Switch UDP 4244 through Workbench’s built-in shared UDP receiver; no external service is required. Release file transfers use FTP with Smash closed. These are independent connections.</p></div>';
  $('error').after(home);
  const bar = document.createElement('section'); bar.id = 'workspace-heading';
  bar.innerHTML = '<div class="workspace-heading-row"><h2 id="workspace-title">Home</h2><details id="workspace-advanced" hidden><summary>Advanced tools</summary><button id="workspace-advanced-button"></button><p class="help">Use only when needed; previews and write confirmations still apply.</p></details></div><div id="workspace-pages" role="navigation" aria-label="Tools in this section"></div>';
  home.before(bar);
  const gameLogs = document.createElement('section'); gameLogs.id = 'gameLogs'; gameLogs.className = 'tab';
  const logPanel = $('lanLogs').closest('.card'); gameLogs.append(logPanel); $('lanEditor').after(gameLogs);
  $('lanEditor').querySelector('.card').remove();
  const connectionPanel = $('connections').querySelector('.card');
  const headings = Array.from(connectionPanel.querySelectorAll('h3'));
  for (const [index, heading] of headings.entries()) {
    const details = document.createElement('details'); details.className = 'connection-group'; details.open = index !== 0;
    const summary = document.createElement('summary'); summary.textContent = heading.textContent;
    heading.before(details); details.append(summary);
    let next = heading.nextSibling;
    while (next && next !== headings[index + 1]) { const node = next; next = node.nextSibling; details.append(node); }
    heading.remove();
  }
  const ftp = connectionPanel.querySelector('.connection-group'); ftp.id = 'ftp-settings';
  ftp.querySelector('summary').textContent = 'FTP destinations · release & sequence file transfers';
  $('ship').querySelector('.card').append(ftp);
  for (const button of document.querySelectorAll('[onclick]')) {
    if (button.textContent.includes('FTP destinations')) {
      button.textContent = 'Configure FTP destinations'; button.onclick = () => { tab('ship'); ftp.open = true; ftp.scrollIntoView?.({ block: 'nearest' }); };
    }
  }
  for (const page of ['connections', 'gameLogs', 'lanEditor', 'editor', 'sequences', 'helpers']) {
    for (const paragraph of $(page).querySelectorAll('.card > p.help')) {
      if (paragraph.textContent.length < 280 || paragraph.id) continue;
      const details = document.createElement('details'); details.className = 'workflow-help';
      const summary = document.createElement('summary'); summary.textContent = 'Permissions, safety & interpretation';
      paragraph.before(details); details.append(summary, paragraph);
    }
  }
  for (const button of document.querySelectorAll('#workbenchNav button')) button.onclick = () => tab(button.dataset.section);
  let saved = 'home';
  try { saved = new URLSearchParams(location.search).get('page') || localStorage.getItem('wb-tab') || 'home'; } catch (_) {}
  navigateWorkspace(saved);
}
function offlineControls() {
  if (!offlineSmoke) return;
  for (const button of document.querySelectorAll('[data-run],[data-lan],#lanSave,#lanConnect,#lanDisconnect,#lanReceiveLogs,#lanPauseLogs,#benchmarkStart,#benchmarkStop,#telemetrySubscribe')) button.disabled = true;
}
function showOfflineSmoke() {
  let banner = $('offline-smoke');
  if (!banner) {
    banner = document.createElement('p'); banner.id = 'offline-smoke'; banner.className = 'notice'; banner.setAttribute('role', 'status');
    banner.textContent = 'OFFLINE SMOKE MODE · Server blocks operations, helpers and all device connections. Telemetry view/capture Start, Stop, Disconnect and Close remain available; no hardware traffic is permitted.';
    $('error').before(banner);
  }
  banner.hidden = !offlineSmoke;
  offlineControls();
}
function updateHome(state) {
  $('home-operation').textContent = `${state.busy ? 'Operation running' : 'No operation running'} · ${state.status}`;
  $('home-receiver').textContent = `Telemetry receiver: ${state.telemetry?.status || 'unknown'}`;
  $('home-events').textContent = state.lan_editor?.connected ? `Training editor: ${state.lan_editor.host}:${state.lan_editor.port} · connected; log reception is independent` : 'Training editor: disconnected; log reception remains independent';
}
function initDashboard() {
  initWorkspace();
  initGameLogs();
  showOfflineSmoke();
  const icons = { ship: 'rocket', editor: 'square-pen', telemetry: 'activity', connections: 'plug', lanEditor: 'square-pen', gameLogs: 'radio', raw: 'terminal', breakdown: 'files', sequences: 'arrow-left-right', history: 'history', helpers: 'terminal', home: 'house' };
  initStreamCenter();
  try { setSidebar(localStorage.getItem('wb-sidebar-hidden') === 'true'); } catch (_) {}
  initRaw();
  const rawWindow = new URLSearchParams(location.search).get('raw');
  if (Object.hasOwn(rawStreams, rawWindow)) { tab('raw'); focusRaw(rawWindow); setSidebar(true); }
  for (const heading of document.querySelectorAll('.tab h2')) {
    heading.classList.add('page-heading');
    const icon = document.createElement('i'); icon.dataset.lucide = icons[heading.closest('.tab').id]; heading.prepend(icon);
  }
  if (window.lucide) lucide.createIcons();
  $('outputFilter').addEventListener('input', renderConsole);
  $('outputWrap').addEventListener('change', () => $('output').classList.toggle('nowrap', !$('outputWrap').checked));
  $('lanWrap').addEventListener('change', () => $('lanLogs').classList.toggle('nowrap', !$('lanWrap').checked));
  $('outputFollow').addEventListener('change', () => { if ($('outputFollow').checked) $('output').scrollTop = $('output').scrollHeight; });
  $('output').addEventListener('scroll', () => { $('outputFollow').checked = $('output').scrollHeight - $('output').scrollTop - $('output').clientHeight < 40; });
}

let gameLogText = '', gameLogSignature = '', gameLogSeen = 0, gameLogPending = 0;
function gameEvent(text) {
  // Labels describe reported evidence, never infer successful game execution.
  const category = /\b(error|warning|warn|loss|dropped|failed|unrecoverable)\b/i.test(text) ? 'warnings' :
    /\b(mapper|mapped|delivery|delivered)\b/i.test(text) ? 'inputs' :
    /\b(proposal|proposed|decision|selected|request|requested)\b/i.test(text) ? 'decisions' :
    /\b(connect|connected|disconnect|heartbeat|session)\b/i.test(text) ? 'connection' : 'other';
  const labels = { warnings: 'Warning / loss', inputs: 'Reported mapper input', decisions: 'Assist decision / request', connection: 'Connection', other: 'Game / debug event' };
  const time = text.match(/^(?:\[)?(\d{2}:\d{2}:\d{2}(?:\.\d+)?)(?:\])?\s*/);
  return { category, label: labels[category], time: time?.[1] || '', message: time ? text.slice(time[0].length) : text };
}
function initGameLogs() {
  const panel = $('lanLogs').closest('.card'); panel.classList.add('event-workspace');
  panel.querySelector('h2').textContent = 'Game event feed';
  const intro = panel.querySelector('p.muted');
  const setup = document.createElement('details'); setup.className = 'workflow-help';
  setup.innerHTML = '<summary>How to connect &amp; receive logs</summary>';
  intro.before(setup); setup.append(intro);
  const toolbar = panel.querySelector('.row'); toolbar.classList.add('event-filters');
  $('lanFilter').type = 'search'; $('lanFilter').placeholder = 'Search reported events…';
  const category = document.createElement('select'); category.id = 'event-category'; category.setAttribute('aria-label', 'Event category');
  for (const [value, label] of [['all','All events'],['decisions','Assist decisions'],['inputs','Mapper inputs'],['warnings','Warnings / loss'],['connection','Connection'],['other','Game / debug']]) {
    const option = document.createElement('option'); option.value = value; option.textContent = label; category.append(option);
  }
  const format = document.createElement('select'); format.id = 'event-format'; format.setAttribute('aria-label', 'Log presentation');
  for (const [value, label] of [['readable','Readable events'],['raw','Raw text']]) {
    const option = document.createElement('option'); option.value = value; option.textContent = label; format.append(option);
  }
  toolbar.append(category, format);
  const meta = document.createElement('p'); meta.id = 'event-meta'; meta.className = 'help'; meta.setAttribute('role', 'status');
  const jump = document.createElement('button'); jump.id = 'event-jump'; jump.className = 'small'; jump.hidden = true; jump.onclick = followGameLogs;
  $('lanLogs').before(meta, jump);
  const feed = document.createElement('div'); feed.id = 'event-feed'; feed.tabIndex = 0; feed.setAttribute('aria-label', 'Readable game events');
  $('lanLogs').after(feed);
  const diagnostics = document.createElement('details'); diagnostics.className = 'workflow-help';
  diagnostics.innerHTML = '<summary>Delivery &amp; capture diagnostics</summary>';
  $('lanDropped').before(diagnostics); diagnostics.append($('lanDropped'));
  for (const control of [category, format, $('lanPause')]) control.addEventListener('change', () => { gameLogSignature = ''; drawLanLogs(); });
  for (const out of [feed, $('lanLogs')]) out.addEventListener('scroll', () => {
    if (out.hidden) return;
    $('lanFollow').checked = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
    if ($('lanFollow').checked) { gameLogPending = 0; $('event-jump').hidden = true; }
  });
  $('lanFollow').addEventListener('change', () => { if ($('lanFollow').checked) followGameLogs(); });
  drawLanLogs();
}
function followGameLogs() {
  $('lanFollow').checked = true; gameLogPending = 0; $('event-jump').hidden = true;
  const out = $('event-format').value === 'raw' ? $('lanLogs') : $('event-feed'); out.scrollTop = out.scrollHeight;
}
function renderGameLogs(entries) {
  if (!$('event-feed')) return;
  const query = $('lanFilter').value.trim().toLowerCase(), category = $('event-category').value;
  const rows = entries.map(entry => ({ ...entry, event: gameEvent(entry.text) })).filter(entry => entry.text.toLowerCase().includes(query) && (category === 'all' || category === entry.event.category));
  gameLogText = rows.map(entry => `${entry.id}: ${entry.text}`).join('\n');
  const raw = $('event-format').value === 'raw'; $('lanLogs').hidden = !raw; $('event-feed').hidden = raw;
  const signature = JSON.stringify(rows.map(entry => [entry.id, entry.text]));
  if (signature !== gameLogSignature) {
    const out = raw ? $('lanLogs') : $('event-feed'), scroll = out.scrollTop;
    const open = new Set([...$('event-feed').querySelectorAll('details[open]')].map(detail => detail.dataset.id));
    const focused = document.activeElement?.closest('#event-feed details')?.dataset.id;
    const latest = entries.at(-1)?.id || 0;
    if (latest < gameLogSeen) gameLogSeen = 0;
    if (!$('lanFollow').checked) gameLogPending += rows.filter(entry => entry.id > gameLogSeen).length;
    gameLogSeen = latest; gameLogSignature = signature;
    $('lanLogs').textContent = gameLogText; $('event-feed').replaceChildren();
    const groups = [];
    for (const row of rows) {
      const previous = groups.at(-1);
      if (previous?.text === row.text) { previous.count++; previous.entries.push(row); }
      else groups.push({ ...row, count: 1, entries: [row] });
    }
    for (const row of groups) {
      const detail = document.createElement('details'); detail.className = 'event-row event-' + row.event.category; detail.dataset.id = String(row.id); detail.open = open.has(String(row.id));
      const summary = document.createElement('summary');
      const marker = document.createElement('span'); marker.className = 'event-marker'; marker.textContent = row.event.category === 'warnings' ? '!' : row.event.category === 'inputs' ? '↳' : '•'; marker.setAttribute('aria-hidden', 'true');
      const label = document.createElement('span'); label.className = 'event-label'; label.textContent = row.event.label;
      const message = document.createElement('strong'); message.textContent = row.event.message;
      const stamp = document.createElement('small'); stamp.textContent = (row.event.time || '#' + row.id) + (row.count > 1 ? ' · ×' + row.count : '');
      summary.append(marker, label, message, stamp);
      const evidence = document.createElement('pre'); evidence.textContent = row.entries.map(entry => `${entry.id}: ${entry.text}`).join('\n');
      detail.append(summary, evidence); $('event-feed').append(detail);
    }
    if (focused) $('event-feed').querySelector('[data-id="' + focused + '"] summary')?.focus({ preventScroll: true });
    out.scrollTop = $('lanFollow').checked ? out.scrollHeight : scroll;
  }
  $('event-meta').textContent = `${rows.length} matching / ${entries.length} retained events · ${$('lanPause').checked ? 'View paused — enabled reception / capture continues' : 'Live view'} · expand an event for raw evidence`;
  $('event-jump').hidden = $('lanFollow').checked || gameLogPending === 0;
  $('event-jump').textContent = `${gameLogPending} new matching events ↓`;
}
function setSidebar(hidden) {
  document.body.classList.toggle('sidebar-hidden', hidden);
  $('sidebarToggle').setAttribute('aria-expanded', String(!hidden));
}
function toggleSidebar() {
  const hidden = !document.body.classList.contains('sidebar-hidden');
  setSidebar(hidden);
  try { localStorage.setItem('wb-sidebar-hidden', String(hidden)); } catch (_) {}
}
const rawStreams = {
  telemetry: { text: '', bytes: 0, frozen: false, cleared: 0 },
  diagnostic: { text: '', bytes: 0, frozen: false, cleared: 0 }
};
let rawPolling = false;
function streamName(source, kind) {
  if (kind === 'diagnostic') return 'Native ASLG logs · shared UDP 4244';
  const port = String(source || '').split(':').at(-1);
  return port === '4244' ? 'Shared ASDT diagnostics · Switch UDP 4244' : 'Unified stream · endpoint not yet observed';
}
function archiveEvidence(incoming, kind) {
  const lines = incoming.text.split('\n').filter(Boolean).slice(-20);
  for (let i = lines.length - 1; i >= 0; i--) {
    try {
      const batch = JSON.parse(lines[i]);
      const record = Array.isArray(batch.records) ? batch.records.at(-1) : batch;
      if (!record || typeof record !== 'object') continue;
      const time = record.received_unix_us != null ? Number(record.received_unix_us) / 1000 :
        typeof record.received_at === 'string' ? Date.parse(record.received_at) : NaN;
      return { source: record.source || 'Unknown source', time, record };
    } catch (_) {}
  }
  return { source: 'No source record in bounded tail', time: NaN, record: null };
}
function initStreamCenter() {
  const center = document.createElement('section');
  center.id = 'stream-center'; center.className = 'stream-center';
  center.setAttribute('aria-label', 'Incoming stream connection center');
  const heading = document.createElement('h2'); heading.textContent = 'Live stream status';
  const guide = document.createElement('p'); guide.className = 'muted';
  guide.textContent = 'Standalone Workbench uses one bundled Python broker on computer UDP 4245 ↔ Switch UDP 4244. Start telemetry prepares the view and capture; Connect Switch is explicit. Receiver ready is not proof of incoming data.';
  center.append(heading, guide);
  for (const kind of ['telemetry', 'diagnostic']) {
    const row = document.createElement('div'); row.className = 'stream-row';
    const info = document.createElement('div'), name = document.createElement('strong'), detail = document.createElement('p');
    name.id = 'stream-' + kind + '-name'; name.textContent = streamName('', kind);
    detail.id = 'stream-' + kind + '-detail'; detail.textContent = 'Checking receiver and archive…';
    info.append(name, detail);
    const state = document.createElement('span'); state.id = 'stream-' + kind + '-state'; state.className = 'badge'; state.textContent = 'Unknown'; state.setAttribute('role', 'status');
    const setup = document.createElement('button'); setup.textContent = 'Connection setup'; setup.onclick = () => tab('connections');
    const raw = document.createElement('button'); raw.textContent = 'Inspect raw'; raw.onclick = () => { tab('raw'); focusRaw(kind); };
    row.append(info, state, setup, raw); center.append(row);
  }
  document.getElementById('error').after(center);
  for (const kind of ['telemetry', 'diagnostic']) {
    const summary = document.createElement('p'); summary.id = 'raw-' + kind + '-summary'; summary.className = 'stream-evidence';
    $('raw-' + kind + '-meta').before(summary);
    const label = document.createElement('label'); label.textContent = 'Evidence view'; label.htmlFor = 'raw-' + kind + '-format';
    const format = document.createElement('select'); format.id = label.htmlFor;
    for (const [value, name] of [['raw', 'Exact archive text'], ['readable', 'Readable latest records (20 max)']]) {
      const option = document.createElement('option'); option.value = value; option.textContent = name; format.append(option);
    }
    format.onchange = () => renderRaw(kind); label.append(format);
    $('raw-' + kind + '-pane').querySelector('.log-toolbar').before(label);
  }
}
function updateStreamCenter(data) {
  for (const kind of ['telemetry', 'diagnostic']) {
    const incoming = data[kind], evidence = archiveEvidence(incoming, kind), age = Date.now() - evidence.time;
    const enabled = kind === 'telemetry' ? data.receiver.running && data.receiver.ready : data.logs.connected && data.logs.receiving;
    const fresh = kind === 'telemetry' ? data.raw_delivery?.stale === false : Number.isFinite(age) && age >= 0 && age < 2000;
    const status = enabled ? fresh ? 'Incoming · recent data' : 'Open · waiting / stale' : incoming.bytes ? 'Closed / paused · archive retained' : 'Closed · no data';
    $('stream-' + kind + '-name').textContent = streamName(evidence.source, kind);
    $('raw-' + kind + '-pane').querySelector('h3').textContent = streamName(evidence.source, kind);
    const badge = $('stream-' + kind + '-state'); badge.textContent = status; badge.classList.toggle('ok', enabled && fresh);
    $('stream-' + kind + '-detail').textContent = `${evidence.source} · last archived receipt ${Number.isFinite(evidence.time) ? new Date(evidence.time).toLocaleString() : 'unknown'} · ${incoming.bytes.toLocaleString()} bytes retained${rawStreams[kind].frozen ? ' · display frozen (capture unchanged)' : ''}`;
    const record = evidence.record;
    if (kind === 'telemetry') {
      const loss = data.raw_delivery;
      $('stream-' + kind + '-detail').textContent += ` · best-effort RAW · sender discarded/failed samples ${loss?.sender_dropped ?? 'unknown'} · receiver provisional gaps ${loss?.receiver_gaps_provisional ?? 'unknown'} / confirmed unseen ${loss?.receiver_gaps_confirmed ?? 'unknown'} (separate; never add)`;
    }
    $('raw-' + kind + '-summary').textContent = kind === 'diagnostic' ? record ? `Latest batch: ${record.entries?.length ?? 0} events · native ring dropped ${record.dropped ?? 'unknown'} · session ${record.generation ?? 'unknown'}. Events are requests/observations, not confirmed game actions.` : 'No decoded event batch in tail.' : record?.decoded ? `Latest publication: object ${record.decoded.object_id} · group ${record.decoded.group} · kind ${record.decoded.kind} · sequence ${record.decoded.sequence}. Hex values below are exact wire bits; null means unavailable.` : 'No decoded publication in tail.';
  }
}
function renderRaw(kind) {
  const stream = rawStreams[kind], out = $('raw-' + kind);
  const bottom = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
  const include = $('raw-' + kind + '-filter').value.trim().toLowerCase();
  const exclude = $('raw-' + kind + '-exclude').value.trim().toLowerCase();
  let text = stream.text;
  if ($('raw-' + kind + '-format')?.value === 'readable') {
    text = stream.text.split('\n').filter(Boolean).slice(-20).map(line => {
      try {
        const record = JSON.parse(line);
        if (kind === 'diagnostic') return `${record.received_at ?? 'Unknown receipt'} · ${record.source ?? 'Unknown source'}\n` + (record.entries || []).map(entry => `[${entry.id}] ${entry.text}`).join('\n');
        return JSON.stringify(record, null, 2);
      } catch (_) { return line; }
    }).join('\n\n');
  }
  const lines = text.split('\n').filter(line => (!include || line.toLowerCase().includes(include)) && (!exclude || !line.toLowerCase().includes(exclude)));
  const value = lines.join('\n');
  if (out.textContent !== value) out.textContent = value;
  if ($('raw-' + kind + '-follow').checked && bottom) out.scrollTop = out.scrollHeight;
  $('raw-' + kind + '-meta').textContent = `${stream.bytes.toLocaleString()} bytes archived · ${lines.filter(Boolean).length.toLocaleString()} visible lines${stream.truncated ? ' · bounded tail' : ''}${stream.frozen ? ' · display frozen, capture continues' : ''}`;
}
function rawTextAfterClear(incoming, cleared) {
  const bytes = new TextEncoder().encode(incoming.text);
  const offset = Math.max(0, cleared - (incoming.bytes - bytes.length));
  return new TextDecoder().decode(bytes.slice(offset));
}
function freezeRaw(kind) {
  const stream = rawStreams[kind]; stream.frozen = !stream.frozen;
  if (!stream.frozen && stream.pending) stream.text = rawTextAfterClear(stream.pending, stream.cleared);
  $('raw-' + kind + '-freeze').textContent = stream.frozen ? 'Resume' : 'Freeze';
  $('raw-' + kind + '-freeze').setAttribute('aria-pressed', String(stream.frozen));
  renderRaw(kind);
}
function clearRaw(kind) {
  const stream = rawStreams[kind]; stream.cleared = stream.bytes; stream.text = ''; renderRaw(kind);
}
function openRawWindow(kind) { window.open('/?raw=' + encodeURIComponent(kind), '_blank', 'noopener'); }
function focusRaw(kind) {
  document.body.classList.add('raw-focus');
  for (const pane of document.querySelectorAll('.raw-pane')) pane.classList.toggle('focused', pane.id === 'raw-' + kind + '-pane');
}
async function pollRaw() {
  if (rawPolling || !['raw', 'connections', 'telemetry', 'gameLogs'].some(id => $(id)?.classList.contains('active'))) return;
  rawPolling = true;
  try {
    const data = await api('/api/raw');
    updateStreamCenter(data);
    $('rawStatus').textContent = `Local receiver: ${data.receiver.status} · Log attachment ${data.logs.connected ? 'open' : 'closed'} · decoded log capture ${data.logs.receiving ? 'enabled' : 'paused'} · native ring dropped ${data.logs.dropped ?? 'unknown'} · raw archive ${data.capture?.enabled ? 'enabled' : 'paused'} · archive queue dropped ${data.capture?.dropped ?? 'unknown'}${data.logs.error ? ' · ' + data.logs.error : ''}${data.capture?.error ? ' · ' + data.capture.error : ''}`;
    for (const kind of Object.keys(rawStreams)) {
      const stream = rawStreams[kind], incoming = data[kind];
      if (incoming.bytes < stream.bytes) stream.cleared = 0;
      stream.bytes = incoming.bytes; stream.truncated = incoming.truncated; stream.pending = incoming;
      // Keep the archive cursor current even while the visible text is frozen.
      if (!stream.frozen) stream.text = rawTextAfterClear(incoming, stream.cleared);
      renderRaw(kind);
    }
  } catch (e) {
    $('rawStatus').textContent = e.message;
    for (const kind of Object.keys(rawStreams)) {
      const badge = $('stream-' + kind + '-state'); badge.textContent = 'Workbench unavailable · state unknown'; badge.classList.remove('ok');
    }
  }
  finally { rawPolling = false; }
}
function initRaw() {
  for (const kind of Object.keys(rawStreams)) {
    for (const suffix of ['filter', 'exclude']) $('raw-' + kind + '-' + suffix).addEventListener('input', () => renderRaw(kind));
    $('raw-' + kind + '-wrap').addEventListener('change', () => $('raw-' + kind).classList.toggle('nowrap', !$('raw-' + kind + '-wrap').checked));
    $('raw-' + kind).addEventListener('scroll', () => {
      const out = $('raw-' + kind);
      $('raw-' + kind + '-follow').checked = out.scrollHeight - out.scrollTop - out.clientHeight < 20;
    });
  }
}
