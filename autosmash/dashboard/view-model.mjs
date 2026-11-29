// Histories are browser-only, bounded to eight primary entries and 240 distinct observations each.
export const MAXIMUM_HISTORY_SAMPLES = 240;
export const MAXIMUM_FIGHTER_ENTRIES = 8;

// Missing native values are never converted into plausible zeroes.
export function readableNumber(value, digits = 1) {
  return typeof value === 'number' && Number.isFinite(value) ? value.toFixed(digits) : 'Not streamed';
}

// Optional artwork must be an approved local image, not a remote request or arbitrary URL scheme.
export function approvedLocalImagePath(value) {
  if (typeof value !== 'string' || !value.startsWith('/') || value.startsWith('//') || /[?#\\\s]/.test(value)) return null;
  try {
    const decodedPath = decodeURIComponent(value);
    if (/[\\\u0000-\u001f\u007f%]/.test(decodedPath) || decodedPath.startsWith('//')) return null;
    if (decodedPath.split('/').some(segment => segment === '.' || segment === '..')) return null;
    if (value.startsWith('/local-assets/')) {
      const encodedSegments = value.slice('/local-assets/'.length).split('/');
      if (encodedSegments.some(segment => !segment || /[\/\\]/.test(decodeURIComponent(segment)))) return null;
      return /\.(?:png|webp|jpg|jpeg|gif)$/i.test(decodedPath) ? value : null;
    }
    return /^\/(?!\/)[A-Za-z0-9_/-]+\.(?:png|webp|jpg|jpeg|svg)$/i.test(value) ? value : null;
  } catch { return null; }
}

// All incoming labels and diagnostic values enter the DOM as text, never interpreted markup.
export function textElement(documentObject, tagName, text, className) {
  const createdElement = documentObject.createElement(tagName);
  createdElement.textContent = String(text ?? 'Not streamed');
  if (className) createdElement.className = className;
  return createdElement;
}

// Filtering and sorting never mutate the telemetry snapshot or infer unknown native identifiers.
export function visibleFighters(observations = [], { query = '', situation = 'all', sort = 'entry' } = {}) {
  const normalizedQuery = query.trim().toLocaleLowerCase();
  const matchingFighters = observations.filter(observation => {
    const searchableText = [observation.fighterName, observation.playerEntryIdentifier, observation.fighterKind, observation.statusLabel, observation.situationLabel].join(' ').toLocaleLowerCase();
    return searchableText.includes(normalizedQuery) && (situation === 'all' || String(observation.situationKind) === situation);
  });
  return matchingFighters.sort((first, second) => {
    if (sort === 'damage') return (second.damagePercent ?? -Infinity) - (first.damagePercent ?? -Infinity);
    if (sort === 'name') return String(first.fighterName ?? '').localeCompare(String(second.fighterName ?? ''));
    return first.playerEntryIdentifier - second.playerEntryIdentifier;
  });
}

// A new desktop/peer session or fighter object cannot inherit another object's time series.
export function createObservationViewModel() {
  let sessionIdentity;
  let newestSnapshot = null;
  let displayedSnapshot = null;
  let paused = false;
  let connected = false;
  const fighterHistories = new Map();
  let displayedHistories = new Map();
  const copyHistories = () => new Map([...fighterHistories].map(([entry, history]) => [entry, history.samples.slice()]));
  return {
    ingest(snapshot, receivedAt = Date.now()) {
      const telemetry = snapshot.telemetry;
      const nextSessionIdentity = JSON.stringify([telemetry.session ?? null, telemetry.peerSession ?? null]);
      if (nextSessionIdentity !== sessionIdentity) {
        fighterHistories.clear();
        displayedHistories.clear();
        displayedSnapshot = null;
        sessionIdentity = nextSessionIdentity;
      }
      for (const observation of telemetry.fighterObservations ?? []) {
        const entryIdentifier = observation.playerEntryIdentifier;
        if (!Number.isInteger(entryIdentifier) || entryIdentifier < 0 || entryIdentifier >= MAXIMUM_FIGHTER_ENTRIES) continue;
        let fighterHistory = fighterHistories.get(entryIdentifier);
        if (!fighterHistory || fighterHistory.objectIdentifier !== observation.fighterObjectIdentifier) {
          fighterHistory = { objectIdentifier: observation.fighterObjectIdentifier, samples: [], lastSequence: null };
          fighterHistories.set(entryIdentifier, fighterHistory);
        }
        if (observation.sampleSequence == null || observation.sampleSequence === fighterHistory.lastSequence) continue;
        fighterHistory.lastSequence = observation.sampleSequence;
        fighterHistory.samples.push({ receivedAt, damagePercent: observation.damagePercent, velocityX: observation.velocityX, velocityY: observation.velocityY, animationFrame: observation.animationFrame });
        if (fighterHistory.samples.length > MAXIMUM_HISTORY_SAMPLES) fighterHistory.samples.shift();
      }
      newestSnapshot = snapshot;
      connected = true;
      if (!paused || !displayedSnapshot) {
        displayedSnapshot = snapshot;
        displayedHistories = copyHistories();
      }
    },
    setPaused(nextPaused) {
      paused = nextPaused;
      if (!paused && connected) {
        displayedSnapshot = newestSnapshot;
        displayedHistories = copyHistories();
      }
    },
    disconnect() {
      connected = false;
      newestSnapshot = null;
      displayedSnapshot = null;
      displayedHistories.clear();
    },
    get snapshot() { return connected ? displayedSnapshot : null; },
    get paused() { return paused; },
    history(entryIdentifier) { return (displayedHistories.get(entryIdentifier) ?? []).slice(); },
  };
}
