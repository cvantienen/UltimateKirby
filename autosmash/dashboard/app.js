import { createObservationViewModel, visibleFighters, readableNumber, approvedLocalImagePath, textElement } from './view-model.mjs';
import { STREAM_FIELD_DEFINITIONS } from './field-definitions.mjs';

// The observation view keeps bounded history independently of the ongoing network connection.
const observationViewModel = createObservationViewModel();
const observationElements = Object.fromEntries(['pause-view', 'view-state', 'phase-label', 'stage-label', 'stage-avatar', 'context-summary', 'fighter-count', 'fighter-filter', 'situation-filter', 'fighter-sort', 'fighter-cards', 'spatial-chart', 'spatial-summary', 'focused-heading', 'focused-summary', 'history-metric', 'history-window', 'fighter-history', 'history-summary', 'fighter-raw', 'game-context'].map(identifier => [identifier, document.getElementById(identifier)]));
let focusedEntryIdentifier = null;
let metricsConnected = false;
let snapshotReceivedAt = null;

// Only one catalog page and one selected image are rendered; move previews are never tied to live motion.
const assetGalleryElements = Object.fromEntries(['asset-notice', 'asset-category', 'asset-fighter', 'asset-focused', 'asset-count', 'asset-list', 'asset-previous', 'asset-next', 'asset-preview-image', 'asset-preview-caption'].map(identifier => [identifier, document.getElementById(identifier)]));
const assetGalleryPageSize = 24;
let localReferenceAssets = [];
let assetGalleryPage = 0;
let selectedReferenceUrl = null;
let matchedFocusedFighterSlug = null;

// Failed local portraits are remembered so polling cannot repeatedly request a missing file.
const unavailableLocalImagePaths = new Set();

// The catalog is independent of telemetry; explicit selection is the only action that loads a preview image.
function renderAssetGallery() {
  const categoryFilter = assetGalleryElements['asset-category'].value;
  const fighterFilter = assetGalleryElements['asset-fighter'].value;
  const matchingAssets = localReferenceAssets.filter(asset => (categoryFilter === 'all' || asset.category === categoryFilter) && (fighterFilter === 'all' || asset.fighterSlug === fighterFilter));
  const maximumPage = Math.max(0, Math.ceil(matchingAssets.length / assetGalleryPageSize) - 1);
  assetGalleryPage = Math.min(assetGalleryPage, maximumPage);
  assetGalleryElements['asset-count'].textContent = `${matchingAssets.length} matching local references · page ${assetGalleryPage + 1} / ${maximumPage + 1} · images load only when selected`;
  assetGalleryElements['asset-focused'].disabled = !matchedFocusedFighterSlug;
  assetGalleryElements['asset-previous'].disabled = assetGalleryPage === 0;
  assetGalleryElements['asset-next'].disabled = assetGalleryPage >= maximumPage;
  const previouslyFocusedUrl = document.activeElement?.dataset?.assetUrl;
  assetGalleryElements['asset-list'].replaceChildren();
  for (const asset of matchingAssets.slice(assetGalleryPage * assetGalleryPageSize, (assetGalleryPage + 1) * assetGalleryPageSize)) {
    const referenceButton = textElement(document, 'button', `${asset.fighterSlug ?? 'General'} · ${asset.moveName ?? asset.path} · ${asset.previewOnly || /\.gif$/i.test(asset.url) ? 'REFERENCE PREVIEW · not synchronized' : asset.category}`, 'asset-choice');
    referenceButton.type = 'button';
    referenceButton.dataset.assetUrl = asset.url;
    referenceButton.setAttribute('aria-pressed', String(selectedReferenceUrl === asset.url));
    referenceButton.addEventListener('click', () => {
      selectedReferenceUrl = asset.url;
      const referenceImage = document.createElement('img');
      referenceImage.alt = `${asset.fighterSlug ?? 'Local'} ${asset.moveName ?? asset.category} · reference preview only`;
      referenceImage.addEventListener('error', () => { if (selectedReferenceUrl === asset.url) assetGalleryElements['asset-preview-image'].replaceChildren(textElement(document, 'p', 'Local image unavailable. No external fallback requested.')); }, { once: true });
      referenceImage.src = asset.url;
      assetGalleryElements['asset-preview-image'].replaceChildren(referenceImage);
      assetGalleryElements['asset-preview-caption'].textContent = `${asset.path} · ${asset.previewOnly || /\.gif$/i.test(asset.url) ? 'Reference preview—not synchronized live footage · never synchronized to live motion' : 'Personal local reference artwork · not a telemetry measurement'}`;
      renderAssetGallery();
    });
    assetGalleryElements['asset-list'].append(referenceButton);
    if (previouslyFocusedUrl === asset.url) referenceButton.focus({ preventScroll: true });
  }
  if (!matchingAssets.length) assetGalleryElements['asset-list'].append(textElement(document, 'p', 'No local reference images match these filters.'));
}

// Fetching the local catalog does not start or configure any Switch/network operation.
async function loadAssetGallery() {
  try {
    const catalogResponse = await fetch('/api/assets');
    if (!catalogResponse.ok) throw new Error('Local asset catalog unavailable');
    const catalog = await catalogResponse.json();
    localReferenceAssets = (catalog.assets ?? []).filter(asset => approvedLocalImagePath(asset.url)?.startsWith('/local-assets/'));
    const fighterSlugs = [...new Set(localReferenceAssets.map(asset => asset.fighterSlug).filter(Boolean))].sort();
    for (const fighterSlug of fighterSlugs) { const option = textElement(document, 'option', fighterSlug); option.value = fighterSlug; assetGalleryElements['asset-fighter'].append(option); }
    assetGalleryElements['asset-notice'].textContent = `${catalog.notice ?? 'Personal local reference display; no redistribution license granted.'} Catalog counts: ${JSON.stringify(catalog.counts ?? {})}. SVG assets are excluded.`;
    renderAssetGallery();
  } catch (error) { assetGalleryElements['asset-notice'].textContent = `${error.message}. Original fighter-letter placeholders remain available.`; }
}

// The per-launch capability is supplied by the local homepage, never stored in a cookie or external service.
const capability = document.querySelector('meta[name="autosmash-capability"]').content;
const elements = Object.fromEntries(['settings','target','rate','example','notice','connection','send','receive','send-bytes','receive-bytes','rtt','jitter','last-seen','freshness','gaps','session','peer-session','example-out','example-in','counts','chart','build','upload','smash-closed','build-status','upload-status','output'].map(name => [name, document.getElementById(name)]));
let initialized = false;
let latest;
let actionPending = false;

// Every mutation is a JSON same-origin request carrying this launch's secret capability.
async function mutate(endpoint, body) {
  const response = await fetch(endpoint, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Autosmash-Capability': capability }, body: JSON.stringify(body) });
  const result = await response.json();
  if (!response.ok) throw new Error(result.error ?? 'The operation failed.');
  return result;
}

// Numbers are formatted for readability; session identifiers and payload integers remain exact text.
function decimal(value, digits = 1) { return readableNumber(value, digits); }

// Avatar letters are original placeholders; failed or absent approved images leave the placeholder intact.
function renderAvatar(container, label, imagePath) {
  container.replaceChildren(textElement(document, 'span', String(label ?? '?').slice(0, 2).toUpperCase(), 'avatar-letter'));
  const approvedPath = approvedLocalImagePath(imagePath);
  if (!approvedPath || unavailableLocalImagePaths.has(approvedPath)) return;
  const image = document.createElement('img');
  image.alt = `${label} · approved local image`;
  image.addEventListener('error', () => { unavailableLocalImagePaths.add(approvedPath); if (unavailableLocalImagePaths.size > 256) unavailableLocalImagePaths.delete(unavailableLocalImagePaths.values().next().value); image.remove(); }, { once: true });
  image.src = approvedPath;
  container.append(image);
}

// Raw fields retain their exact keys, values and available metadata, including future additive fields.
function renderRawFields(container, sample) {
  container.replaceChildren();
  for (const [fieldName, fieldValue] of Object.entries(sample)) {
    const definition = STREAM_FIELD_DEFINITIONS[fieldName];
    const fieldLabel = textElement(document, 'dt', `${definition?.label ?? fieldName} (${fieldName})`);
    fieldLabel.title = [definition?.description, definition?.unit].filter(Boolean).join(' · ');
    container.append(fieldLabel, textElement(document, 'dd', fieldValue === null ? 'Not streamed / unavailable (raw: null)' : typeof fieldValue === 'object' ? JSON.stringify(fieldValue) : String(fieldValue)));
  }
}

// Canvas axes use observed coordinate ranges only; neither plot invents stage geometry or missing samples.
function plotSeries(canvas, series, { horizontalLabel = '', verticalLabel = '', includeZero = false } = {}) {
  const drawingContext = canvas.getContext('2d');
  const canvasWidth = canvas.width;
  const canvasHeight = canvas.height;
  drawingContext.clearRect(0, 0, canvasWidth, canvasHeight);
  const allPoints = series.flatMap(line => line.points).filter(point => Number.isFinite(point.x) && Number.isFinite(point.y));
  drawingContext.font = '14px system-ui';
  drawingContext.fillStyle = '#a5b7d3';
  if (!allPoints.length) { drawingContext.fillText('No supported values streamed in this window', 24, 45); return; }
  const minimumX = Math.min(...allPoints.map(point => point.x));
  const maximumX = Math.max(...allPoints.map(point => point.x));
  const minimumY = Math.min(...allPoints.map(point => point.y), ...(includeZero ? [0] : []));
  const maximumY = Math.max(...allPoints.map(point => point.y), ...(includeZero ? [0] : []));
  const horizontalPadding = Math.max(1, (maximumX - minimumX) * 0.1);
  const verticalPadding = Math.max(1, (maximumY - minimumY) * 0.1);
  const leftBoundary = minimumX - horizontalPadding;
  const rightBoundary = maximumX + horizontalPadding;
  const bottomBoundary = minimumY - verticalPadding;
  const topBoundary = maximumY + verticalPadding;
  const horizontalPosition = value => 75 + (value - leftBoundary) / (rightBoundary - leftBoundary) * (canvasWidth - 100);
  const verticalPosition = value => canvasHeight - 45 - (value - bottomBoundary) / (topBoundary - bottomBoundary) * (canvasHeight - 70);
  for (let gridIndex = 0; gridIndex <= 4; gridIndex++) {
    const gridValue = bottomBoundary + (topBoundary - bottomBoundary) * gridIndex / 4;
    const gridPosition = verticalPosition(gridValue);
    drawingContext.strokeStyle = '#28364c';
    drawingContext.beginPath(); drawingContext.moveTo(75, gridPosition); drawingContext.lineTo(canvasWidth - 25, gridPosition); drawingContext.stroke();
    drawingContext.fillText(gridValue.toFixed(1), 5, gridPosition + 5);
  }
  drawingContext.fillText(`${leftBoundary.toFixed(1)} → ${rightBoundary.toFixed(1)} ${horizontalLabel}`, 75, canvasHeight - 12);
  drawingContext.fillText(verticalLabel, 75, 18);
  for (const line of series) {
    drawingContext.strokeStyle = line.color;
    drawingContext.fillStyle = line.color;
    drawingContext.lineWidth = 2;
    drawingContext.beginPath();
    let previousPointAvailable = false;
    for (const point of line.points) {
      if (!Number.isFinite(point.x) || !Number.isFinite(point.y)) { previousPointAvailable = false; continue; }
      const x = horizontalPosition(point.x), y = verticalPosition(point.y);
      if (previousPointAvailable && !line.scatter) drawingContext.lineTo(x, y); else drawingContext.moveTo(x, y);
      previousPointAvailable = true;
    }
    drawingContext.stroke();
    for (const point of line.points) {
      if (!Number.isFinite(point.x) || !Number.isFinite(point.y)) continue;
      const x = horizontalPosition(point.x), y = verticalPosition(point.y);
      drawingContext.beginPath(); drawingContext.arc(x, y, line.scatter ? 7 : 2, 0, Math.PI * 2); drawingContext.fill();
      if (point.label) drawingContext.fillText(String(point.label), x + 11, y - 9);
    }
  }
}

// The focused inspector and history always refer to the same displayed (live or frozen) snapshot.
function renderObservations() {
  const displayedMetrics = observationViewModel.snapshot?.telemetry;
  observationElements['pause-view'].textContent = observationViewModel.paused ? 'Resume live view' : 'Pause view';
  observationElements['pause-view'].setAttribute('aria-pressed', String(observationViewModel.paused));
  observationElements['view-state'].textContent = !displayedMetrics ? 'Snapshot unavailable · disconnected. Old observations have been cleared.' : observationViewModel.paused ? 'PAUSED SNAPSHOT · network and bounded history collection continue. Ages below are frozen.' : `LIVE VIEW · updated ${new Date(snapshotReceivedAt).toLocaleTimeString()} · network polling remains active`;
  const gameContext = displayedMetrics?.gameContext;
  observationElements['phase-label'].textContent = gameContext?.phaseLabel ?? 'Context not streamed';
  observationElements['stage-label'].textContent = gameContext?.stageLabel ?? (gameContext?.stageName ? `${gameContext.stageName} · native stage ID ${gameContext.stageIdentifier ?? 'unavailable'}` : `Stage native ID ${gameContext?.stageIdentifier ?? 'not streamed'} · name / variant not verified`);
  observationElements['context-summary'].textContent = gameContext ? `Entries ${gameContext.fighterEntryCount ?? 'not streamed'} · ready/go ${gameContext.readyGo ?? 'not streamed'} · result mode ${gameContext.resultMode ?? 'not streamed'} · context age ${decimal(gameContext.ageMs, 0)} ms` : 'Waiting for an always-on context heartbeat.';
  renderAvatar(observationElements['stage-avatar'], 'Stage', gameContext?.stageImageUrl);
  observationElements['game-context'].textContent = gameContext ? `Unavailable: ${(gameContext.unavailableFields ?? []).join('; ') || 'See explicit field availability below'}` : 'Context unsupported / not streamed.';
  renderRawFields(document.getElementById('context-raw'), gameContext ?? {});
  const allObservations = displayedMetrics?.fighterObservations ?? [];
  const situationControl = observationElements['situation-filter'];
  const selectedSituation = situationControl.value;
  const currentSituations = [...new Map(allObservations.map(sample => [String(sample.situationKind), sample.situationLabel ?? `Unknown native situation ${sample.situationKind}`])).entries()];
  situationControl.replaceChildren(textElement(document, 'option', 'All situations'));
  situationControl.firstChild.value = 'all';
  for (const [nativeIdentifier, situationLabel] of currentSituations) { const option = textElement(document, 'option', `${situationLabel} (${nativeIdentifier})`); option.value = nativeIdentifier; situationControl.append(option); }
  situationControl.value = currentSituations.some(([nativeIdentifier]) => nativeIdentifier === selectedSituation) ? selectedSituation : 'all';
  const filteredObservations = visibleFighters(allObservations, { query: observationElements['fighter-filter'].value, situation: situationControl.value, sort: observationElements['fighter-sort'].value });
  observationElements['fighter-count'].textContent = `${allObservations.length}`;
  const fighterCards = observationElements['fighter-cards'];
  const previousFocusedElement = document.activeElement;
  const previouslyFocusedEntry = previousFocusedElement?.dataset?.entry;
  if (!filteredObservations.some(sample => sample.playerEntryIdentifier === focusedEntryIdentifier)) focusedEntryIdentifier = filteredObservations[0]?.playerEntryIdentifier ?? null;
  fighterCards.replaceChildren();
  for (const sample of filteredObservations) {
    const fighterCard = document.createElement('button');
    fighterCard.type = 'button';
    fighterCard.className = 'fighter-card';
    fighterCard.dataset.entry = String(sample.playerEntryIdentifier);
    fighterCard.setAttribute('aria-pressed', String(sample.playerEntryIdentifier === focusedEntryIdentifier));
    const avatar = textElement(document, 'span', '', 'fighter-avatar');
    renderAvatar(avatar, sample.fighterName, sample.fighterImageUrl);
    fighterCard.append(avatar, textElement(document, 'small', `PLAYER ENTRY ${sample.playerEntryIdentifier} · P${sample.playerEntryIdentifier + 1}`), textElement(document, 'h3', sample.fighterName ?? `Unknown fighter kind ${sample.fighterKind}`), textElement(document, 'strong', `${decimal(sample.damagePercent)}%`, 'damage-value'), textElement(document, 'span', `${sample.remainingStocks ?? 'Not streamed'} stocks · ${sample.situationLabel ?? 'Unknown situation'}`), textElement(document, 'span', `${sample.statusLabel ?? 'Unknown status'} · ${sample.motionLabel ?? 'Motion not streamed'}`), textElement(document, 'small', `(${decimal(sample.positionX)}, ${decimal(sample.positionY)}) world units · age ${decimal(sample.ageMs, 0)} ms`));
    fighterCard.addEventListener('click', () => { focusedEntryIdentifier = sample.playerEntryIdentifier; renderObservations(); });
    fighterCards.append(fighterCard);
    if (previouslyFocusedEntry === String(sample.playerEntryIdentifier)) fighterCard.focus({ preventScroll: true });
  }
  if (!filteredObservations.length) fighterCards.append(textElement(document, 'p', allObservations.length ? 'No fighters match these filters.' : 'No fresh primary fighter observations. Waiting for an active battle.', 'empty-state'));
  const spatialPoints = filteredObservations.map(sample => ({ x: sample.positionX, y: sample.positionY, label: `P${sample.playerEntryIdentifier + 1} ${sample.fighterName ?? ''}` }));
  plotSeries(observationElements['spatial-chart'], [{ points: spatialPoints, color: '#5be3bf', scatter: true }], { horizontalLabel: 'X · world units', verticalLabel: 'Y · world units' });
  observationElements['spatial-summary'].textContent = filteredObservations.map(sample => `P${sample.playerEntryIdentifier + 1}: X ${decimal(sample.positionX, 2)}, Y ${decimal(sample.positionY, 2)} world units; facing raw ${sample.facingDirection ?? 'not streamed'}`).join(' · ') || 'No positions streamed.';
  const focusedSample = filteredObservations.find(sample => sample.playerEntryIdentifier === focusedEntryIdentifier);
  matchedFocusedFighterSlug = localReferenceAssets.find(asset => asset.url === focusedSample?.fighterImageUrl)?.fighterSlug ?? null;
  assetGalleryElements['asset-focused'].disabled = !matchedFocusedFighterSlug;
  observationElements['focused-heading'].textContent = focusedSample ? `P${focusedSample.playerEntryIdentifier + 1} · ${focusedSample.fighterName ?? 'Unknown fighter'}` : 'Focused fighter · no sample';
  observationElements['focused-summary'].textContent = focusedSample ? `Native fighter kind ${focusedSample.fighterKind} · object ${focusedSample.fighterObjectIdentifier} · sequence ${focusedSample.sampleSequence} · age ${decimal(focusedSample.ageMs, 0)} ms` : 'Select a live fighter card. Absent fighters have no current detail.';
  const expectedFighterFields = ['playerEntryIdentifier', 'fighterObjectIdentifier', 'fighterKind', 'fighterName', 'statusKind', 'statusLabel', 'situationKind', 'situationLabel', 'positionX', 'positionY', 'facingDirection', 'damagePercent', 'animationFrame', 'motionIdentifier', 'motionLabel', 'remainingStocks', 'velocityX', 'velocityY', 'sampleSequence', 'ageMs'];
  renderRawFields(observationElements['fighter-raw'], focusedSample ? { ...Object.fromEntries(expectedFighterFields.map(fieldName => [fieldName, null])), ...focusedSample } : {});
  const historyMetric = observationElements['history-metric'].value;
  const historySamples = focusedSample ? observationViewModel.history(focusedEntryIdentifier).slice(-Number(observationElements['history-window'].value)) : [];
  const historyStart = historySamples[0]?.receivedAt ?? 0;
  const supportedCount = historySamples.filter(sample => Number.isFinite(sample[historyMetric])).length;
  plotSeries(observationElements['fighter-history'], [{ color: '#7caaff', points: historySamples.map(sample => ({ x: (sample.receivedAt - historyStart) / 1000, y: sample[historyMetric] })) }], { horizontalLabel: 'seconds since first receipt in window', verticalLabel: observationElements['history-metric'].selectedOptions[0].textContent });
  observationElements['history-summary'].textContent = `${supportedCount} supported / ${historySamples.length} distinct observations · maximum 240 per fighter. Desktop receipt time, not game frames; motion changes can reset animation frame. Missing values leave gaps. ${observationViewModel.paused ? 'History display frozen.' : ''}`;
}


// The two rate lines use at most 240 server samples, representing a minute of recent history.
function drawChart(history) {
  const canvas = elements.chart;
  const context = canvas.getContext('2d');
  const width = canvas.width;
  const height = canvas.height;
  context.clearRect(0, 0, width, height);
  const maximum = Math.max(10, ...history.flatMap(sample => [sample.sendPps, sample.receivePps]));
  context.font = '12px system-ui';
  context.fillStyle = '#a5b7d3';
  for (let line = 0; line <= 4; line++) {
    const y = 15 + line * (height - 35) / 4;
    context.strokeStyle = '#25344b';
    context.beginPath(); context.moveTo(50, y); context.lineTo(width - 10, y); context.stroke();
    context.fillText(String(Math.round(maximum * (1 - line / 4))), 6, y + 4);
  }
  for (const [key, color] of [['sendPps', '#5be3bf'], ['receivePps', '#7caaff']]) {
    context.strokeStyle = color; context.lineWidth = 2; context.beginPath();
    history.forEach((sample, index) => {
      const x = 50 + (index + 240 - history.length) / 239 * (width - 60);
      const y = height - 20 - sample[key] / maximum * (height - 35);
      if (index === 0) context.moveTo(x, y); else context.lineTo(x, y);
    });
    context.stroke();
  }
}

// Polling is sequential rather than overlapping, so a slow server cannot build up pending browser requests.
async function poll() {
  try {
    const response = await fetch('/api/metrics');
    if (!response.ok) throw new Error('Dashboard metrics are unavailable.');
    latest = await response.json();
    const { telemetry: metrics, operations } = latest;
    for (const [fieldName, definition] of Object.entries(STREAM_FIELD_DEFINITIONS)) {
      const fieldElement = document.getElementById(fieldName);
      if (fieldElement) fieldElement.title = `${definition.label}: ${definition.description} (${definition.unit})`;
    }
    if (!initialized) {
      elements.target.value = metrics.target;
      elements.rate.value = metrics.rate;
      elements.example.value = metrics.outgoingExample;
      initialized = true;
    }
    elements.connection.textContent = metrics.socketError ? `UDP recovering: ${metrics.socketError}` : !metrics.target ? 'Waiting for a Switch address' : metrics.stale ? 'Waiting / stale · check plugin, IP and firewall' : 'Live · two-way telemetry';
    elements.connection.className = `badge ${metrics.stale ? 'stale' : 'live'}`;
    elements.send.textContent = decimal(metrics.sendPps);
    elements.receive.textContent = decimal(metrics.receivePps);
    elements['send-bytes'].textContent = `${decimal(metrics.sendBytesPerSecond, 0)} B/s`;
    elements['receive-bytes'].textContent = `${decimal(metrics.receiveBytesPerSecond, 0)} B/s`;
    elements.rtt.textContent = decimal(metrics.rttMs, 2);
    elements.jitter.textContent = `jitter ${decimal(metrics.jitterMs, 2)} ms`;
    elements['last-seen'].textContent = metrics.lastSeenAgeMs === null ? '—' : `${decimal(metrics.lastSeenAgeMs / 1000)}s`;
    elements.freshness.textContent = metrics.stale ? 'Waiting / stale (>3s)' : 'Fresh packet';
    elements.gaps.textContent = `${metrics.observedGaps} observed gaps`;
    elements.session.textContent = metrics.session;
    elements['peer-session'].textContent = metrics.peerSession ?? '—';
    elements['example-out'].textContent = metrics.outgoingExample;
    elements['example-in'].textContent = metrics.incomingExample ?? '—';
    renderRawFields(document.getElementById('telemetry-raw'), Object.fromEntries(Object.entries(metrics).filter(([fieldName]) => !['gameContext', 'fighterObservations'].includes(fieldName))));
    metricsConnected = true;
    snapshotReceivedAt = Date.now();
    observationViewModel.ingest(latest, snapshotReceivedAt);
    renderObservations();
    elements.counts.textContent = `Sent ${metrics.sent} · received ${metrics.received} · rejected ${metrics.rejected} · reordered/duplicates ${metrics.reorderedOrDuplicate}`;
    elements['build-status'].textContent = `Build: ${operations.buildStatus} · ${operations.artifact}`;
    elements['upload-status'].textContent = `Upload: ${operations.uploadStatus}`;
    elements.output.textContent = operations.output || 'Ready. No build or upload has been requested.';
    document.getElementById('native-logs').textContent = (metrics.logs ?? []).slice(-128).map(log => `${log.id} ${log.truncated ? '[truncated] ' : ''}${log.text}`).join('\n') || 'Waiting for native ASLG logs.';
    document.getElementById('native-log-status').textContent = `Bounded native log tail · sender dropped ${metrics.logDropped ?? '0'} · local retention 256 records`; 
    elements.build.disabled = operations.busy || actionPending;
    elements.upload.disabled = operations.busy || actionPending || !elements['smash-closed'].checked || !metrics.target;
    drawChart(metrics.history ?? []);
  } catch (error) {
    metricsConnected = false;
    latest = null;
    observationViewModel.disconnect();
    renderObservations();
    drawChart([]);
    for (const identifier of ['send', 'receive', 'send-bytes', 'receive-bytes', 'rtt', 'jitter', 'last-seen', 'session', 'peer-session', 'example-out', 'example-in', 'counts']) elements[identifier].textContent = 'Unavailable · disconnected';
    document.getElementById('telemetry-raw').replaceChildren();
    elements.gaps.textContent = 'Unavailable · disconnected';
    elements.freshness.textContent = 'Snapshot cleared';
    elements.connection.textContent = `Desktop disconnected: ${error.message}`;
    elements.connection.className = 'badge stale';
    elements.build.disabled = true;
    elements.upload.disabled = true;
  } finally { setTimeout(poll, 250); }
}

// Apply changes without reloading the page or implicitly building or uploading anything.
elements.settings.addEventListener('submit', async event => {
  event.preventDefault();
  try {
    await mutate('/api/configure', { target: elements.target.value.trim(), rate: Number(elements.rate.value), example: elements.example.value });
    elements.notice.textContent = 'Settings applied. Streaming starts independently of incoming packets.';
  } catch (error) { elements.notice.textContent = error.message; }
});

// Buttons express separate actions; upload confirmation is cleared after every attempt.
async function requestOperation(endpoint, body) {
  actionPending = true;
  elements.build.disabled = true;
  elements.upload.disabled = true;
  try { await mutate(endpoint, body); elements.notice.textContent = 'Operation requested. Follow the output below.'; }
  catch (error) { elements.notice.textContent = error.message; }
  finally { actionPending = false; }
}
elements.build.addEventListener('click', () => requestOperation('/api/build', {}));
elements.upload.addEventListener('click', () => {
  const smashClosed = elements['smash-closed'].checked;
  elements['smash-closed'].checked = false;
  requestOperation('/api/upload', { smashClosed });
});
elements['smash-closed'].addEventListener('change', () => { elements.upload.disabled = !metricsConnected || actionPending || !elements['smash-closed'].checked || !latest?.telemetry.target || latest?.operations.busy; });

// View controls never call configure, build, upload or stop the sequential metrics poll.
observationElements['pause-view'].addEventListener('click', () => { observationViewModel.setPaused(!observationViewModel.paused); renderObservations(); });
for (const identifier of ['fighter-filter', 'situation-filter', 'fighter-sort', 'history-metric', 'history-window']) observationElements[identifier].addEventListener(identifier === 'fighter-filter' ? 'input' : 'change', renderObservations);
// Gallery filters and paging never trigger network mutation or automatically select a motion preview.
for (const identifier of ['asset-category', 'asset-fighter']) assetGalleryElements[identifier].addEventListener('change', () => { assetGalleryPage = 0; renderAssetGallery(); });
assetGalleryElements['asset-focused'].addEventListener('click', () => { if (!matchedFocusedFighterSlug) return; assetGalleryElements['asset-fighter'].value = matchedFocusedFighterSlug; assetGalleryPage = 0; renderAssetGallery(); });
assetGalleryElements['asset-previous'].addEventListener('click', () => { assetGalleryPage = Math.max(0, assetGalleryPage - 1); renderAssetGallery(); });
assetGalleryElements['asset-next'].addEventListener('click', () => { assetGalleryPage++; renderAssetGallery(); });
loadAssetGallery();
poll();
