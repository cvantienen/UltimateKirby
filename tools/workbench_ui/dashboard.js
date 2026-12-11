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
function resetConsoleOutput(value) {
  consoleFrozen = false; consolePending = null;
  $('outputFreeze').textContent = 'Freeze';
  $('outputFreeze').setAttribute('aria-pressed', 'false');
  setConsoleOutput(value);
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
    Chart.defaults.color = '#b8b8b8';
    Chart.defaults.borderColor = '#303030';
    Chart.defaults.font.family = 'system-ui';
    activityChart = new Chart($('activityChart'), {
      type: 'bar',
      data: { labels: [], datasets: [{ label: 'Recorded operation', data: [], borderRadius: 4, backgroundColor: [] }] },
      options: { responsive: true, maintainAspectRatio: false, animation: false, plugins: { legend: { display: false }, tooltip: { callbacks: {} } }, scales: { y: { display: false, min: 0, max: 1.3 }, x: { grid: { display: false }, ticks: { maxRotation: 0, autoSkip: true, font: { size: 10 } } } } }
    });
    outcomeChart = new Chart($('outcomeChart'), {
      type: 'doughnut',
      data: { labels: ['Success', 'Failed', 'Other'], datasets: [{ data: totals, backgroundColor: ['#57dfb0', '#ff8396', '#bcbcbc'], borderWidth: 0, spacing: 3 }] },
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
  activityChart.data.datasets[0].backgroundColor = recent.map(row => row.status === 'success' ? '#57dfb0' : row.status === 'failed' ? '#ff8396' : '#bcbcbc');
  outcomeChart.data.datasets[0].data = totals;
  activityChart.update('none'); outcomeChart.update('none');
}
const workspaceSections = {
  home: { label: 'Home', pages: [] },
  live: { label: 'Live monitor', pages: [['connections', 'Connection hub'], ['telemetry', 'Telemetry view'], ['gameLogs', 'Game log viewer'], ['raw', 'Raw archive']] },
  workshop: { label: 'Edit & transfer', pages: [['editor', 'Fighter editor'], ['lanEditor', 'Live config editor'], ['sequences', 'TOML configuration transfers']] },
  releases: { label: 'Build & releases', pages: [['ship', 'Build & upload'], ['history', 'Release activity']] }
};
const sectionPages = new Map(Object.entries(workspaceSections).flatMap(([section, info]) => info.pages.map(([page]) => [page, section])));
sectionPages.set('breakdown', 'workshop'); sectionPages.set('helpers', 'releases');
const lastWorkspacePages = { live: 'connections', workshop: 'editor', releases: 'ship' };
let homeStreamSnapshot = null, homeMatchSnapshot = null, homeMatchReceivedAt = 0;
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
  $('workspace-guidance').hidden = current !== 'live';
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
function openFtpSettings() {
  tab('ship');
  $('ftp-settings').open = true;
  $('ftp-operations').scrollIntoView?.({ block: 'nearest' });
}
function initWorkspace() {
  const home = document.createElement('section'); home.id = 'home'; home.className = 'tab';
  home.innerHTML = `<div class="home-hero"><div class="eyebrow">KIRBY ASSIST / CONTROL ROOM</div><h2>Your workspace at a glance</h2><p>Check live status, inspect the match, edit configuration, or prepare a release. Device actions always require your confirmation.</p></div>
    <div class="home-workflows">
      <button onclick="tab('live')"><i data-lucide="radio"></i><strong>Live monitor</strong><span>Connect once, then inspect telemetry, game events, or raw evidence.</span></button>
      <button onclick="tab('workshop')"><i data-lucide="square-pen"></i><strong>Edit &amp; transfer</strong><span>Edit one fighter or a complete file. Preview before saving.</span></button>
      <button onclick="tab('releases')"><i data-lucide="rocket"></i><strong>Build &amp; releases</strong><span>Build, verify a destination, and review completed operations.</span></button>
    </div>
    <section class="home-overview" aria-label="Workspace status">
      <div class="home-section-heading"><div><h3>Live status</h3><p class="muted">Summary only. Connection hub owns setup and controls.</p></div><button onclick="tab('connections')">Connection hub</button></div>
      <div class="home-status-grid">
        <article class="home-status-card"><span>Local receiver</span><strong id="home-receiver">Checking…</strong><small id="home-receiver-detail"></small></article>
        <article class="home-status-card"><span>Switch target</span><strong id="home-target">Checking…</strong><small id="home-target-detail"></small></article>
        <article class="home-status-card"><span>Telemetry</span><strong id="home-telemetry">Not checked</strong><small id="home-telemetry-detail">Open Connection hub for delivery freshness.</small></article>
        <article class="home-status-card"><span>Game logs</span><strong id="home-events">Not checked</strong><small id="home-events-detail">Open Connection hub for current status.</small></article>
        <article class="home-status-card"><span>Raw archive</span><strong id="home-archive">Not checked</strong><small id="home-archive-detail">Capture state is shown in Connection hub.</small></article>
      </div>
      <div class="home-secondary-status"><p id="home-operation" role="status">Checking local operation status…</p><p id="home-training">Training editor: checking…</p></div>
    </section>
    <section class="home-match" aria-label="Current match snapshot">
      <div class="home-section-heading"><div><h3>Match snapshot</h3><p class="muted">Only verified, fresh observations are shown as live.</p></div><button onclick="tab('telemetry')">Telemetry view</button></div>
      <div class="home-match-content">
        <img id="home-fighter-portrait" alt="" hidden loading="lazy" decoding="async">
        <div class="home-match-identity"><small id="home-match-state">Waiting for telemetry</small><strong id="home-fighter-name">No verified fighter observed</strong><span id="home-match-action">Action unavailable</span></div>
        <div class="home-match-metric"><span>Observed damage</span><strong id="home-match-damage">—</strong></div>
        <div class="home-stage-reference"><img id="home-stage-art" alt="" hidden loading="lazy" decoding="async"><span id="home-stage-name">No manual stage reference selected</span></div>
      </div>
      <p class="home-match-note">Portraits require a verified fighter-kind ID. Stage artwork is a manual reference, not detected from telemetry.</p>
    </section>`;
  $('error').after(home);
  const bar = document.createElement('section'); bar.id = 'workspace-heading';
  bar.innerHTML = '<div class="workspace-heading-row"><h2 id="workspace-title">Home</h2><details id="workspace-advanced" hidden><summary>Advanced tools</summary><button id="workspace-advanced-button"></button><p class="help">Use only when needed; previews and write confirmations still apply.</p></details></div><p id="workspace-guidance" class="help" hidden>Set the Switch target once in Connection hub. Telemetry and Game log viewer are data views, not separate connections.</p><div id="workspace-pages" role="navigation" aria-label="Tools in this section"></div>';
  home.before(bar);
  const gameLogs = document.createElement('section'); gameLogs.id = 'gameLogs'; gameLogs.className = 'tab';
  const logPanel = $('lanLogs').closest('.card'); gameLogs.append(logPanel); $('lanEditor').after(gameLogs);
  const connectionPanel = $('connections').querySelector('.card');
  const headings = Array.from(connectionPanel.querySelectorAll('h3'));
  for (const [index, heading] of headings.entries()) {
    const details = document.createElement('details'); details.className = 'connection-group'; details.open = heading.id === 'liveConnectionHeading';
    if (heading.id === 'liveConnectionHeading') details.id = 'live-connection-group';
    const summary = document.createElement('summary'); summary.textContent = heading.textContent;
    heading.before(details); details.append(summary);
    let next = heading.nextSibling;
    while (next && next !== headings[index + 1]) { const node = next; next = node.nextSibling; details.append(node); }
    heading.remove();
  }
  const ftp = connectionPanel.querySelector('.connection-group'); ftp.id = 'ftp-settings';
  ftp.querySelector('summary').textContent = 'FTP destinations · release & explicit TOML configuration transfers';
  $('ftp-operations').append(ftp);
  for (const button of document.querySelectorAll('[onclick="openFtpSettings()"]')) button.onclick = openFtpSettings;
  const telemetryIntro = $('telemetry').querySelector('.card > p.muted');
  telemetryIntro.textContent = 'Read-only match observations. Fresh values require a selected Switch target and incoming packets.';
  $('telemetry').querySelector('button').textContent = 'Open Connection hub';
  const rawIntro = $('raw').querySelector('.card > p.muted');
  const rawDetails = rawIntro.textContent.replace('Use the Live stream status control to start or pause raw archive capture.', 'Start or pause archive capture in Connection hub.');
  rawIntro.textContent = 'Forensic view of exact telemetry payloads and native game-event batches. Freeze, filter, and clear affect only this view, never saved archives.';
  const rawHelp = document.createElement('details'); rawHelp.className = 'workflow-help';
  const rawSummary = document.createElement('summary'); rawSummary.textContent = 'Archive, retention & delivery';
  const rawHelpText = document.createElement('p'); rawHelpText.className = 'help'; rawHelpText.textContent = rawDetails;
  rawHelp.append(rawSummary, rawHelpText); rawIntro.after(rawHelp);
  $('rawStatus').textContent = 'Raw archives appear here when capture is enabled in Connection hub.';
  const streamDetails = $('live-connection-group').querySelector('details');
  const streamHelp = streamDetails?.querySelector('p.help');
  if (streamHelp) streamHelp.textContent = streamHelp.textContent.replace(
    'Raw archive capture is controlled separately in Live stream status',
    'Raw archive capture is controlled in Stream activity'
  );
  for (const page of ['connections', 'gameLogs', 'lanEditor', 'editor', 'sequences', 'helpers']) {
    for (const paragraph of $(page).querySelectorAll('.card > p.help')) {
      if (paragraph.textContent.length < 280 || paragraph.id) continue;
      const details = document.createElement('details'); details.className = 'workflow-help';
      const summary = document.createElement('summary'); summary.textContent = 'Permissions, safety & interpretation';
      paragraph.before(details); details.append(summary, paragraph);
    }
  }
  for (const button of document.querySelectorAll('#workbenchNav button')) button.onclick = () => tab(button.dataset.section);
  const consolePanel = document.querySelector('.console');
  const consoleDetails = document.createElement('details'); consoleDetails.id = 'operationConsole'; consoleDetails.className = 'operation-console';
  const consoleSummary = document.createElement('summary'); consoleSummary.id = 'operationConsoleSummary'; consoleSummary.textContent = 'Workbench operation output · Idle';
  consolePanel.before(consoleDetails); consoleDetails.append(consoleSummary, consolePanel);
  initHomeSnapshot();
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
    banner.textContent = 'OFFLINE SMOKE MODE · Server blocks operations, helpers, FTP retrieval and all device connections. Local Battle Logs import/playback, telemetry view/capture Start, Stop, Disconnect and Close remain available; no hardware traffic is permitted.';
    $('error').before(banner);
  }
  banner.hidden = !offlineSmoke;
  offlineControls();
}
function homeAssetUrl(path) {
  if (typeof path !== 'string' || !path || path.startsWith('/') || path.split(/[\\/]/).some(part => !part || part === '..')) return '';
  return '/ui/smash-ultimate-assets/' + path.split('/').map(encodeURIComponent).join('/');
}
function renderHomeMatch() {
  const snapshot = homeMatchSnapshot;
  const recent = snapshot && Date.now() - homeMatchReceivedAt < 1000;
  const fresh = !!snapshot?.fresh && recent;
  const portrait = $('home-fighter-portrait'), portraitUrl = homeAssetUrl(snapshot?.fighterPath);
  portrait.hidden = !portraitUrl;
  if (portraitUrl && portrait.getAttribute('src') !== portraitUrl) portrait.src = portraitUrl;
  portrait.alt = portraitUrl ? `${snapshot.fighterName || 'Verified fighter'} portrait · last observed in telemetry` : '';
  portrait.onerror = () => { portrait.hidden = true; };
  $('home-match-state').textContent = fresh ? 'Fresh telemetry' : snapshot ? 'Last observation stale or unavailable' : 'Waiting for telemetry';
  $('home-fighter-name').textContent = snapshot?.fighterName || (snapshot?.objectId ? `Engine object ${snapshot.objectId}` : 'No verified fighter observed');
  $('home-match-action').textContent = fresh && snapshot.action ? `Observed action: ${snapshot.action}` : 'Action unavailable';
  $('home-match-damage').textContent = fresh && snapshot.damage ? snapshot.damage : '—';
  const stageUrl = homeAssetUrl(snapshot?.stagePath), stage = $('home-stage-art');
  stage.hidden = !stageUrl;
  if (stageUrl && stage.getAttribute('src') !== stageUrl) stage.src = stageUrl;
  stage.alt = stageUrl ? `Manual stage reference: ${snapshot.stageName || 'selected stage'}; not detected from telemetry` : '';
  stage.onerror = () => { stage.hidden = true; };
  $('home-stage-name').textContent = stageUrl ? `Manual reference · ${snapshot.stageName || 'selected stage'}` : 'No manual stage reference selected';
}
function initHomeSnapshot() {
  window.addEventListener('message', event => {
    const frame = $('telemetryFrame'), message = event.data;
    if (event.origin !== location.origin || event.source !== frame.contentWindow || message?.type !== 'kirby-assist:match-snapshot') return;
    const value = message.snapshot;
    if (!value || typeof value !== 'object' || typeof value.fresh !== 'boolean') return;
    homeMatchSnapshot = {
      fresh: value.fresh,
      objectId: typeof value.objectId === 'string' ? value.objectId.slice(0, 40) : '',
      fighterName: typeof value.fighterName === 'string' ? value.fighterName.slice(0, 80) : '',
      fighterPath: typeof value.fighterPath === 'string' ? value.fighterPath.slice(0, 240) : '',
      action: typeof value.action === 'string' ? value.action.slice(0, 160) : '',
      damage: typeof value.damage === 'string' ? value.damage.slice(0, 48) : '',
      stageName: typeof value.stageName === 'string' ? value.stageName.slice(0, 80) : '',
      stagePath: typeof value.stagePath === 'string' ? value.stagePath.slice(0, 240) : ''
    };
    homeMatchReceivedAt = Date.now();
    renderHomeMatch();
  });
}
function updateHomeLogReception(result) {
  $('home-events').textContent = result.receiving ? 'Receiving' : 'Paused';
  $('home-events-detail').textContent = result.error || (result.receiving ? 'Switch log stream must also be enabled.' : 'Start reception in Connection hub.');
}
function renderHomeStreamSummary() {
  const summary = homeStreamSnapshot;
  if (!summary) return;
  const age = Date.now() - summary.checkedAt;
  const recent = age < 1500;
  $('home-telemetry').textContent = recent ? summary.telemetryStatus : 'Last known';
  $('home-telemetry-detail').textContent = recent ? summary.telemetryDetail : `Last checked ${formatAge(age)} · open Connection hub for current status.`;
  $('home-archive').textContent = summary.captureEnabled == null ? 'Unknown' : summary.captureEnabled ? 'Capturing' : 'Off';
  $('home-archive-detail').textContent = recent ? 'Capture is independent of receiving telemetry.' : `Last checked ${formatAge(age)} · open Connection hub for current status.`;
}
function updateHome(state) {
  const telemetry = state.telemetry || {}, targetSelected = telemetry.status?.startsWith('Shared broker follows ') === true;
  $('home-operation').textContent = `${state.busy ? 'Operation running' : 'No operation running'} · ${state.status}`;
  $('home-receiver').textContent = telemetry.running ? telemetry.ready ? 'Ready' : 'Starting' : 'Stopped';
  $('home-receiver-detail').textContent = telemetry.ready ? 'Local receiver is ready; this does not confirm Switch data.' : telemetry.status || 'Receiver state unknown.';
  $('home-target').textContent = targetSelected ? 'Selected' : 'Not selected';
  $('home-target-detail').textContent = targetSelected ? 'Fresh packets are reported separately.' : 'Choose the Switch target in Connection hub.';
  $('home-training').textContent = state.lan_editor?.connected ? 'Training editor: connected' : 'Training editor: disconnected · optional for remote edits';
  renderHomeStreamSummary();
  renderHomeMatch();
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
  const time = text.match(/^(?:\[)?(\d{2}:\d{2}:\d{2}(?:\.\d+)?)(?:\])?\s*/);
  const message = time ? text.slice(time[0].length) : text;
  const category = /^(?:WARN(?:ING)?|ERROR|FATAL|UNRECOVERABLE|DROPPED)\b/i.test(message) ? 'warnings' : 'other';
  return {
    category,
    label: category === 'warnings' ? 'Explicit warning text' : 'Reported event',
    time: time?.[1] || '',
    message
  };
}
function initGameLogs() {
  const panel = $('lanLogs').closest('.card'); panel.classList.add('event-workspace');
  panel.querySelector('h2').textContent = 'Game event feed';
  const intro = panel.querySelector('p.muted');
  const setup = document.createElement('details'); setup.className = 'workflow-help';
  setup.innerHTML = '<summary>Event interpretation</summary>';
  intro.textContent = 'Decoded reports from the Switch. Connect and start reception in Connection hub; this page only displays events.';
  intro.before(setup); setup.append(intro);
  const toolbar = panel.querySelector('.row'); toolbar.classList.add('event-filters');
  $('lanFilter').type = 'search'; $('lanFilter').placeholder = 'Search reported events…';
  const category = document.createElement('select'); category.id = 'event-category'; category.setAttribute('aria-label', 'Event category');
  for (const [value, label] of [['all','All events'],['warnings','Explicit warning prefixes'],['other','Other reported events']]) {
    const option = document.createElement('option'); option.value = value; option.textContent = label; category.append(option);
  }
  const format = document.createElement('select'); format.id = 'event-format'; format.setAttribute('aria-label', 'Log presentation');
  for (const [value, label] of [['readable','Readable events'],['raw','Raw text']]) {
    const option = document.createElement('option'); option.value = value; option.textContent = label; format.append(option);
  }
  toolbar.append(category, format);
  const meta = document.createElement('p'); meta.id = 'event-meta'; meta.className = 'help'; meta.setAttribute('role', 'status');
  const categoryHelp = document.createElement('p'); categoryHelp.className = 'help';
  categoryHelp.textContent = 'Only explicit warning prefixes receive a warning label; other free-text reports remain unclassified. These are reported events, not confirmation of game execution.';
  const jump = document.createElement('button'); jump.id = 'event-jump'; jump.className = 'small'; jump.hidden = true; jump.onclick = followGameLogs;
  $('lanLogs').before(meta, categoryHelp, jump);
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
    if (latest < gameLogSeen) { gameLogSeen = 0; gameLogPending = 0; }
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
      const marker = document.createElement('span'); marker.className = 'event-marker'; marker.textContent = row.event.category === 'warnings' ? '!' : '•'; marker.setAttribute('aria-hidden', 'true');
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
let rawCaptureEnabled = null, rawCaptureReady = false, rawCaptureBusy = false;
function updateCaptureControl(data) {
  if (data) {
    rawCaptureEnabled = typeof data.capture?.enabled === 'boolean' ? data.capture.enabled : null;
    rawCaptureReady = !!(data.receiver?.running && data.receiver?.ready);
  }
  const button = $('stream-capture-toggle');
  if (!button) return;
  button.textContent = rawCaptureEnabled === true ? 'Pause raw archive' :
    rawCaptureEnabled === false ? 'Start raw archive' : 'Archive state unknown';
  button.disabled = rawCaptureBusy || !rawCaptureReady || rawCaptureEnabled === null;
  button.setAttribute('aria-pressed', String(rawCaptureEnabled === true));
}
async function toggleRawCapture() {
  if (rawCaptureBusy || !rawCaptureReady || rawCaptureEnabled === null) return;
  rawCaptureBusy = true; updateCaptureControl();
  try {
    const enabled = !rawCaptureEnabled;
    const response = await fetch(`/api/telemetry/view/capture?enabled=${enabled}`, {
      method: 'POST', headers: { 'X-Workbench-Token': TOKEN }
    });
    let result;
    try { result = await response.json(); } catch (_) { throw Error(`Invalid capture response (HTTP ${response.status}).`); }
    if (!response.ok) throw Error(result.error || `Capture request failed (HTTP ${response.status}).`);
    if (typeof result.enabled !== 'boolean') throw Error('Capture response omitted its enabled state.');
    rawCaptureEnabled = result.enabled;
    await pollRaw();
  } catch (e) {
    error('Raw archive capture: ' + e.message);
  } finally {
    rawCaptureBusy = false; updateCaptureControl();
  }
}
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
function formatArchiveSize(bytes) {
  const count = Number(bytes);
  if (!Number.isFinite(count) || count < 0) return 'size unknown';
  return `${(count / (1024 * 1024)).toFixed(1)} MiB (${count.toLocaleString()} bytes)`;
}
function formatAge(milliseconds) {
  const age = Number(milliseconds);
  if (!Number.isFinite(age) || age < 0) return 'never';
  return age < 1000 ? `${Math.round(age)} ms ago` : age < 60000 ? `${(age / 1000).toFixed(1)} s ago` : `${Math.floor(age / 60000)} min ago`;
}
function initStreamCenter() {
  const center = document.createElement('section');
  center.id = 'stream-center'; center.className = 'stream-center';
  center.setAttribute('aria-label', 'Live stream controls and status');
  const heading = document.createElement('h2'); heading.textContent = 'Stream activity';
  const guide = document.createElement('p'); guide.className = 'muted';
  guide.textContent = 'Receiver readiness, Switch packets, log reception, and archive capture are separate states.';
  const header = document.createElement('div'); header.className = 'stream-center-heading';
  const captureRow = document.createElement('div'); captureRow.className = 'stream-center-actions';
  const capture = document.createElement('button'); capture.id = 'stream-capture-toggle';
  capture.textContent = 'Archive state unknown'; capture.disabled = true; capture.onclick = toggleRawCapture;
  captureRow.append(capture);
  header.append(heading, captureRow); center.append(header, guide);
  for (const kind of ['telemetry', 'diagnostic']) {
    const row = document.createElement('div'); row.className = 'stream-row';
    const info = document.createElement('div'), name = document.createElement('strong'), detail = document.createElement('p');
    name.id = 'stream-' + kind + '-name'; name.textContent = kind === 'telemetry' ? 'Raw telemetry' : 'Game logs';
    detail.id = 'stream-' + kind + '-detail'; detail.textContent = 'Checking for recent packets…';
    info.append(name, detail);
    const state = document.createElement('span'); state.id = 'stream-' + kind + '-state'; state.className = 'badge'; state.textContent = 'Unknown'; state.setAttribute('role', 'status');
    const diagnostics = document.createElement('details'); diagnostics.className = 'stream-diagnostics';
    const summary = document.createElement('summary'); summary.textContent = 'Delivery details';
    const technical = document.createElement('p'); technical.id = 'stream-' + kind + '-diagnostics'; technical.textContent = 'Delivery counters unavailable.';
    diagnostics.append(summary, technical);
    row.append(info, state);
    if (kind === 'diagnostic') {
      const reception = document.createElement('div'); reception.className = 'stream-reception';
      const oldControls = $('lanReceiveLogs').closest('.actions');
      reception.append($('lanReceiveLogs'), $('lanPauseLogs'), $('lanReceiveStatus'));
      oldControls.remove();
      row.append(reception);
    }
    center.append(row, diagnostics);
  }
  $('live-connection-group').after(center);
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
  updateCaptureControl(data);
  const homeSummary = {
    checkedAt: Date.now(),
    captureEnabled: typeof data.capture?.enabled === 'boolean' ? data.capture.enabled : null
  };
  for (const kind of ['telemetry', 'diagnostic']) {
    const incoming = data[kind], evidence = archiveEvidence(incoming, kind);
    const receiverReady = data.receiver.running && data.receiver.ready;
    const targetSelected = data.connection?.connected === true;
    const attached = kind === 'telemetry' ? receiverReady && targetSelected : data.logs.connected;
    const receiving = kind === 'telemetry' ? attached : data.logs.receiving;
    const fresh = kind === 'telemetry' ? data.raw_delivery?.stale === false : data.logs.text_delivery?.stale === false;
    const status = kind === 'telemetry'
      ? !receiverReady ? incoming.bytes ? 'Viewer stopped · archive retained' : 'Viewer stopped' : !targetSelected ? 'Receiver ready · no Switch target selected' : fresh ? 'Raw telemetry arriving' : 'Connected · waiting for raw telemetry'
      : !attached ? 'Log receiver not attached' : !receiving ? 'Log reception paused' : fresh ? 'Game log reports arriving' : 'Waiting for game logs';
    const badge = $('stream-' + kind + '-state'); badge.textContent = status;
    badge.classList.toggle('ok', receiving && fresh); badge.classList.toggle('warn', receiving && !fresh);
    const delivery = kind === 'telemetry' ? data.raw_delivery : data.logs.text_delivery;
    const sample = delivery?.age_ms == null ? 'No data received yet' : `Last data ${formatAge(delivery.age_ms)}${fresh ? ' · recent' : ''}`;
    const archive = `Archive ${formatArchiveSize(incoming.bytes)} · ${incoming.truncated ? 'bounded 256 KiB display tail' : 'archive fits in display tail'}`;
    const target = targetSelected ? `Switch target ${data.connection.target || 'connected'}` : 'No Switch target selected';
    $('stream-' + kind + '-detail').textContent = `${target} · ${sample} · ${archive} · raw capture ${data.capture?.enabled ? 'on' : 'off'}${rawStreams[kind].frozen ? ' · display frozen' : ''}`;
    if (kind === 'telemetry') {
      homeSummary.telemetryStatus = status;
      homeSummary.telemetryDetail = `${sample} · ${target}`;
    }
    if (kind === 'telemetry') {
      const loss = data.raw_delivery;
      $('stream-' + kind + '-diagnostics').textContent = `No recent raw publications does not prove the Switch toggle is off; the stream may be quiet or the heartbeat may be stale. Best-effort stream. Sender discarded/failed samples: ${loss?.sender_dropped ?? 'unknown'}. Receiver provisional sequence gaps: ${loss?.receiver_gaps_provisional ?? 'unknown'}; confirmed unseen: ${loss?.receiver_gaps_confirmed ?? 'unknown'}. These are separate counters. Source: ${evidence.source}.`;
    } else {
      const delivery = data.logs.text_delivery || {}, capture = delivery.capture || {};
      $('stream-' + kind + '-diagnostics').textContent = `No recent reports does not prove the Switch log toggle is off; it may be quiet or the heartbeat may be stale. Sender unrecoverable reports: ${data.logs.dropped ?? 'unknown'}; partial reports: ${delivery.partial ?? 'unknown'}; receiver unrecoverable: ${delivery.unrecoverable ?? 'unknown'}; display tail evictions: ${delivery.tail_evicted ?? 'unknown'}. Capture uncaptured: ${capture.uncaptured_text ?? 'unknown'}; capture loss: ${capture.text_unrecoverable ?? 'unknown'}. Acknowledgement confirms memory admission, not durable storage. Source: ${evidence.source}.`;
    }
    const record = evidence.record;
    $('raw-' + kind + '-pane').querySelector('h3').textContent = streamName(evidence.source, kind);
    $('raw-' + kind + '-summary').textContent = kind === 'diagnostic' ? record ? `Latest batch: ${record.entries?.length ?? (record.decoded?.text != null ? 1 : 0)} events · native ring dropped ${record.dropped ?? 'unknown'} · session ${record.generation ?? record.session ?? 'unknown'}.${record.decoded?.text != null ? ' ' + record.decoded.text : ''} Events are requests/observations, not confirmed game actions.` : 'No decoded event batch in tail.' : record?.decoded ? `Latest publication: object ${record.decoded.object_id} · group ${record.decoded.group} · kind ${record.decoded.kind} · sequence ${record.decoded.sequence}. Hex values below are exact wire bits; null means unavailable.` : 'No decoded publication in tail.';
  }
  homeStreamSnapshot = homeSummary;
  renderHomeStreamSummary();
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
        if (kind === 'diagnostic') return `${record.received_at ?? 'Unknown receipt'} · ${record.source ?? 'Unknown source'}\n` + (record.entries || (record.decoded?.text != null ? [record.decoded] : [])).map(entry => `[${entry.id ?? record.report ?? '?'}] ${entry.text}`).join('\n');
        return JSON.stringify(record, null, 2);
      } catch (_) { return line; }
    }).join('\n\n');
  }
  const lines = text.split('\n').filter(line => (!include || line.toLowerCase().includes(include)) && (!exclude || !line.toLowerCase().includes(exclude)));
  const value = lines.join('\n');
  if (out.textContent !== value) out.textContent = value;
  if ($('raw-' + kind + '-follow').checked && bottom) out.scrollTop = out.scrollHeight;
  $('raw-' + kind + '-meta').textContent = `${formatArchiveSize(stream.bytes)} archived · ${lines.filter(Boolean).length.toLocaleString()} visible lines${stream.truncated ? ' · latest 256 KiB returned by server' : ' · full archive returned'}${stream.frozen ? ' · display frozen, capture continues' : ''}`;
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
  if (rawPolling || !['home', 'raw', 'connections'].some(id => $(id)?.classList.contains('active'))) return;
  rawPolling = true;
  try {
    const data = await api('/api/raw');
    updateStreamCenter(data);
    $('rawStatus').textContent = `${data.receiver.running && data.receiver.ready ? 'Telemetry viewer ready' : 'Telemetry viewer stopped'} · game-log reception ${data.logs.receiving ? 'enabled' : 'paused'} · local archive capture ${data.capture?.enabled ? 'enabled' : 'stopped'} · native ring dropped ${data.logs.dropped ?? 'unknown'} · archive queue dropped ${data.capture?.dropped ?? 'unknown'}${data.logs.error ? ' · ' + data.logs.error : ''}${data.capture?.error ? ' · ' + data.capture.error : ''}`;
    for (const kind of Object.keys(rawStreams)) {
      const stream = rawStreams[kind], incoming = data[kind];
      if (incoming.bytes < stream.bytes) stream.cleared = 0;
      stream.bytes = incoming.bytes; stream.truncated = incoming.truncated; stream.pending = incoming;
      // Keep the archive cursor current even while the visible text is frozen.
      if (!stream.frozen) stream.text = rawTextAfterClear(incoming, stream.cleared);
      renderRaw(kind);
    }
  } catch (e) {
    rawCaptureEnabled = null; rawCaptureReady = false; updateCaptureControl();
    $('rawStatus').textContent = e.message;
    for (const kind of Object.keys(rawStreams)) {
      const badge = $('stream-' + kind + '-state'); badge.textContent = 'Workbench unavailable · state unknown'; badge.classList.remove('ok', 'warn');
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
