"use strict";
const $ = (id) => document.getElementById(id);
const colors = [
  "#88bfff",
  "#ff9ab6",
  "#9be0b2",
  "#ffd18a",
  "#c6a5ff",
  "#7ad9da",
  "#ffae82",
  "#e3ed88",
];
let identity = "",
  summary = null,
  records = [],
  pageStart = 0,
  selected = 0,
  eventStart = 0,
  eventTotal = 0;
let playing = false,
  playOrigin = 0,
  playTime = 0,
  loading = false,
  generation = 0,
  busy = false,
  eventGeneration = 0,
  seekGeneration = 0;
let currentRow = null;
let globalCounters = [];
let eventButtons = [];
let focusedEvent = null;
let eventLoading = false;
let libraryGeneration = 0;
let visualTime = null, visualNext = null;
function repaintArena() {
  if (tcp?.live && tcp.clock != null) { tcp.painted = null; drawLive(performance.now()); }
  else if (currentRow) renderArena(currentRow, visualTime ?? currentRow.time_us, visualNext);
  else menuPlayback.refresh();
}
const portraitAssets = new Map();
const brokenAssets = new Set();
const stageAssets = new Map();
const imageAssets = new Map();
const fighterDefinitions = new Map();
const fighterLoads = new Map();
function loadFighterDefinitions(row) {
  for (const fighter of row.fighters) {
    const kind = BattleCanvas.canonical(fighter.kind), path = fighterDefinitions.get(kind);
    if (!path || fighterLoads.has(kind)) continue;
    fighterLoads.set(kind, api("/ui/battle_assets/" + path).then(definition => {
      if (definition.kind !== kind) throw new Error("Fighter asset kind mismatch");
      BattleCanvas.register(definition);
      repaintArena();
    }).catch(() => {
      $("asset-status").textContent = "Some character definitions unavailable; generic observation markers remain usable.";
    }));
  }
}
const stageKey = (value) => String(value ?? "").toLowerCase().replace(/[^a-z0-9]/g, "");
function cachedImage(url) {
  if (!url || brokenAssets.has(url)) return null;
  if (!imageAssets.has(url)) {
    const image = new Image();
    image.onload = repaintArena;
    image.onerror = () => { brokenAssets.add(url); repaintArena(); };
    image.src = url;
    imageAssets.set(url, image);
  }
  const image = imageAssets.get(url);
  imageAssets.delete(url); imageAssets.set(url,image);
  if (imageAssets.size > 48) {
    const oldest = imageAssets.keys().next().value;
    const evicted = imageAssets.get(oldest);
    evicted.onload = evicted.onerror = null;
    imageAssets.delete(oldest);
  }
  return image.complete && image.naturalWidth > 0 ? image : null;
}
function recordedStageArt(row) {
  if ($("stage-art").value) return $("stage-art").value;
  let mapped = null;
  try { mapped = localStorage.getItem(`battle-stage:${row.stage}`); } catch (_) {}
  return ([...stageAssets.values()].includes(mapped) ? mapped : null) ||
    stageAssets.get(stageKey(row.stage_name ?? row.stage)) ||
    stageAssets.get(stageKey(BattleCanvas.stageInfo(row.stage).name)) || null;
}
function assetURL(path) {
  if (
    typeof path !== "string" ||
    !/^(?:(?:portraits\/(?:full|small)|stages)\/[A-Za-z0-9_-]+\.png|stages\/\d+ - [A-Za-z0-9_-]+\.jpg)$/.test(path)
  )
    return null;
  return (
    "/ui/smash-ultimate-assets/" +
    path.split("/").map(encodeURIComponent).join("/")
  );
}
async function loadAssets() {
  try {
    const manifest = await api("/ui/battle_assets/manifest.json");
    for (const entry of manifest.fighters || [])
      if (Number.isInteger(entry.kind) && /^fighters\/[a-z0-9-]+\.json$/.test(entry.path)) fighterDefinitions.set(entry.kind,entry.path);
    if (currentRow) loadFighterDefinitions(currentRow);
  } catch (_) {
    $("asset-status").textContent = "Character definitions unavailable; generic observation markers remain usable.";
  }
  try {
    const catalog = await api("/ui/smash-ultimate-assets/catalog.json");
    for (const fighter of catalog.fighters || []) {
      const url = assetURL(fighter.path);
      if (url && Number.isInteger(fighter.kind))
        portraitAssets.set(fighter.kind, url);
    }
    for (const stage of catalog.stages || []) {
      const url = assetURL(stage.path);
      if (url) {
        const name = stage.id == null ? stage.name : BattleCanvas.stageInfo(stage.id).name;
        $("stage-art").add(new Option(name, url));
        stageAssets.set(stageKey(name), url);
        if (stage.id != null) stageAssets.set(stageKey(stage.id), url);
      }
    }
    $("asset-status").textContent =
      `${fighterDefinitions.size || BattleCanvas.profiles.length} individually editable character definitions with local portrait HUD. Native stage IDs select full-canvas decorative backgrounds automatically; manual associations override them. Cover scaling preserves aspect ratio and may crop edges. Stage variants, contact spans and poses are illustrative, not calibrated collision geometry.`;
    repaintArena();
  } catch (_) {
    $("asset-status").textContent =
      "Local art unavailable; recorded position markers remain usable.";
  }
}
$("associate-stage").addEventListener("click", () => {
  if (!currentRow || currentRow.stage == null || !$("stage-art").value) {
    status("Select stage art and a sample with a recorded stage ID first.", true); return;
  }
  try {
    localStorage.setItem(`battle-stage:${currentRow.stage}`, $("stage-art").value);
    $("stage-art").value = "";
    repaintArena();
    status(`Saved stage association for ID ${currentRow.stage} in this browser.`);
  } catch (_) { status("Browser storage unavailable; manual stage selection still works.", true); }
});
const hiddenFighters = new Set();
const fighterChoices = new Map();
const seconds = (value) => value == null ? "Time unavailable" : (value / 1e6).toFixed(3) + "s";
function status(text, error = false) {
  $("status").textContent = text;
  $("status").classList.toggle("error", error);
}
async function api(path, data) {
  const response = await fetch(path, {
    headers: {
      "X-Workbench-Token": BATTLE_TOKEN,
      ...(data ? { "Content-Type": "application/json" } : {}),
    },
    ...(data ? { method: "POST", body: JSON.stringify(data) } : {}),
  });
  let result;
  try {
    result = await response.json();
  } catch (_) {
    throw new Error(response.ok ? "Workbench returned an invalid JSON response." : `Request failed (HTTP ${response.status}).`);
  }
  if (!response.ok) throw new Error(result.error || `Request failed (HTTP ${response.status}).`);
  return result;
}
function pause() {
  playing = false;
  $("play").textContent = "Play";
  if (currentRow) renderArena(currentRow);
}
function node(tag, text, parent) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (parent) parent.append(element);
  return element;
}
// Keep native selects as a fallback and use visible buttons for short lists.
for (const select of document.querySelectorAll("select[data-buttons]")) {
  const group = node("div", "", null);
  group.className = "choice-buttons";
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", select.getAttribute("aria-label") || select.labels[0]?.textContent || select.id);
  for (const option of select.options) {
    const button = node("button", option.textContent, group);
    button.type = "button";
    button.dataset.value = option.value;
    button.addEventListener("click", () => {
      select.value = option.value;
      select.dispatchEvent(new Event("change"));
    });
  }
  const sync = () => {
    for (const button of group.children) {
      button.disabled = select.disabled;
      button.setAttribute("aria-pressed", String(button.dataset.value === select.value));
    }
  };
  select.addEventListener("change", sync);
  select.addEventListener("choices-state", sync);
  select.after(group);
  select.hidden = true;
  sync();
}
function query(start = 0, time = null, part = "all") {
  const params = new URLSearchParams({
    id: identity,
    start: String(start),
    event_start: String(eventStart),
    event_type: $("event-type").value,
    part,
  });
  if (time !== null) params.set("time_us", String(Math.round(time)));
  return "/api/battle/log?" + params;
}
function metric(parent, label, value) {
  const card = node("div", "", parent);
  card.className = "metric";
  node("span", label + ": ", card).className = "metric-label";
  node("strong", displayValue(value), card).className = "metric-value";
  return card;
}
function renderAvailableReadSummary(metrics) {
  for (const participant of summary.participants || []) {
    node("div", (participant.name ? participant.name + " · " : "") + `Participant object ${displayValue(participant.object)}: ${displayValue(participant.observed_samples)}/${displayValue(participant.roster_samples)} fighter samples · ${displayValue(participant.missing_samples)} missing · ${displayValue(participant.effective_input_samples)} effective-input samples · ${displayValue(participant.effective_input_complete_samples)} samples with all selected input fields`, metrics).className = "metric";
  }
  const coverage = summary.coverage;
  if (!coverage || !(summary.version >= 4)) return;
  for (const [key, label] of [
    ["query_observations", "Available query observations"],
    ["controller_observations", "Controller observations"],
    ["capture_records", "Capture coverage records"],
    ["query_dropped", "Retained-sample query drops"],
    ["controller_dropped", "Retained-sample controller drops"],
    ["unavailable_queries", "Retained-sample unavailable queries"],
    ["omitted_queries", "Header omitted queries"],
    ["omitted_controllers", "Header omitted controllers"],
    ["omitted_unavailable_queries", "Header unavailable queries"],
  ])
    node("div", `${label}: ${displayValue(coverage[key])}`, metrics).className = "metric";
  node("div", `Omission counts saturated: ${displayValue(coverage.omission_counts_saturated)}`, metrics).className = "metric";
}
function overview() {
  const result = $("match-result");
  if (result) {
    result.replaceChildren();
    const winners = summary.winner_entries;
    const confirmed = Array.isArray(winners) && winners.length > 0;
    result.classList.toggle("confirmed", confirmed);
    node("strong", confirmed ? (winners.length > 1 ? "Recorded tie / shared top rank" : "Recorded winner") : "Match outcome unavailable", result);
    node("p", confirmed
      ? `Native top-ranked player ${winners.length > 1 ? "entries" : "entry"}: ${winners.join(", ")} (0-based). These are player entries, not fighter object IDs.`
      : `Recording finish: ${summary.finish ?? "unknown"}. No authoritative winner was captured; stock changes and the last visible fighter do not establish the result.`, result);
    node("span", `${seconds(summary.duration_us)} captured · ${summary.count ?? 0} observations · format ${summary.version ?? "unknown"}`, result);
  }
  $("summary").replaceChildren();
  const metrics = node("div", "", $("summary"));
  metrics.className = "metrics";
  for (const [name, value] of [
    ["Duration", seconds(summary.duration_us)],
    ["Samples", summary.count],
    ["Finish", summary.finish],
    ["Events", summary.event_count],
    ["Recording SHA-256", summary.recording_sha256 ?? "not available"],
    ["Checksum scope", summary.checksum_scope ?? "not available"],
    ["Gaps", summary.gaps],
    ["Omitted callbacks", summary.omitted_callbacks],
    ["Gap duration", seconds(Number(summary.gap_us || 0))],
    ["Buffer-limit drops", summary.full_drops ?? "unknown"],
  ]) {
    metric(metrics, name, value);
  }
  const details = node("section", "", $("summary"));
  details.className = "recording-notes";
  node("h3", "Capture integrity", details);
  const diagnostics = node("div", "", details);
  diagnostics.className = "metrics";
  while (metrics.children.length > 4) diagnostics.append(metrics.children[4]);
  const coverage = summary.coverage;
  if (coverage) {
    for (const [name, value] of [
      ["Format", summary.version],
      [
        "Mean interval",
        coverage.mean_interval_us == null
          ? "n/a"
          : (coverage.mean_interval_us / 1000).toFixed(2) + " ms",
      ],
      [
        "P95 interval",
        coverage.p95_interval_us == null
          ? "n/a"
          : (coverage.p95_interval_us / 1000).toFixed(2) + " ms",
      ],
      [
        "Max interval",
        coverage.max_interval_us == null
          ? "n/a"
          : (coverage.max_interval_us / 1000).toFixed(2) + " ms",
      ],
      ["Update holes", coverage.update_holes],
      ["Zero-time intervals", coverage.zero_intervals ?? "unknown"],
      ["Samples with stage IDs", coverage.stage_samples ?? "unknown"],
      ["Missing fighter observations", coverage.missing_fighter_observations],
      ["Objects observed", coverage.unique_objects],
      ["Samples with objects", coverage.object_samples],
      ["Samples with surface contacts", coverage.surface_samples],
    ]) {
      metric(diagnostics, name, value);
    }
  }
  if (summary.version >= 6) {
    metric(diagnostics, "Geometry details", coverage?.geometry_observations ?? "unknown");
    metric(diagnostics, "Duplicate geometry reads", coverage?.geometry_deduplicated ?? "unknown");
    metric(diagnostics, "Dropped geometry", coverage?.geometry_dropped ?? "unknown");
    metric(diagnostics, "Unavailable geometry", coverage?.geometry_unavailable ?? "unknown");
  }
  if (summary.quality) {
    const report = node("details", "", details);
    const complete = summary.quality.observation_coverage_complete;
    const label = complete === "true" ? " · complete coverage" : complete === "false" ? " · partial coverage" : "";
    node("summary", "Switch quality report" + label, report);
    const download = node("button", "Save quality report", report);
    download.onclick = () => {
      const text = Object.entries(summary.quality).map(([k,v]) => k + "=" + v + "\n").join("");
      save(new Blob([text], {type:"text/plain"}), exportName(identity, "bin") + ".quality.txt");
    };
    const grid = node("div", "", report);
    grid.className = "metrics";
    for (const [key, value] of Object.entries(summary.quality))
      if (key !== "global_counter_by_record") metric(grid, key.replaceAll("_", " "), value);
  }
  renderAvailableReadSummary(diagnostics);
  if (summary.stage != null) metric(diagnostics, "First observed stage", stageLabel(summary.stage));
  if (summary.generation != null) metric(diagnostics, "Match number", summary.generation);
  if (summary.version >= 5) {
    for (const [label, key] of [["Retained loss ranges", "loss_observations"], ["Loss reason mask", "loss_reasons"], ["Loss domain mask", "loss_domains"], ["Loss details incomplete", "loss_details_incomplete"]])
      node("div", `${label}: ${displayValue(summary.coverage?.[key])}`, diagnostics).className = "metric";
  }
  node(
    "div",
    "Native top-ranked entries (0-based): " +
      (summary.winner_entries == null
        ? "unavailable"
        : summary.winner_entries.join(", ")),
    diagnostics,
  ).className = "metric";
  $("warnings").replaceChildren();
  summary.warnings.forEach((text) => node("li", text, $("warnings")));
  if (summary.coverage?.omission_counts_saturated)
    node("li", "Available-read omission counters saturated; reported counts are lower bounds, not complete totals.", $("warnings"));
  if (!summary.input_recorded && !(summary.coverage?.controller_observations > 0))
    node(
      "li",
      "Controller inputs were not recorded; available metadata may be partial and does not establish input timing.",
      $("warnings"),
    );
  $("warning-count").textContent = $("warnings").children.length;
  $("seek").max = summary.duration_us;
  for (const id of [
    "next",
    "previous",
    "seek",
    "first",
    "last",
    "jump",
    "jump-time",
  ])
    $(id).disabled = !summary.count;
  $("play").disabled = summary.count < 2;
  $("export-raw").disabled = $("export-json").disabled = false;
}
function renderEvents(result) {
  eventTotal = result.event_total;
  eventStart = result.event_start;
  dashboard.markers(result.events);
  $("events").replaceChildren();
  focusedEvent = null;
  eventButtons = result.events.map((event) => {
    const button = node("button", "", $("events"));
    node("span", seconds(event.time_us), button).className = "event-time";
    button.append(document.createTextNode(event.text));
    button.dataset.index = event.index;
    button.disabled = Boolean(tcp?.live);
    button.onclick = () => {
      pause();
      seek(null, event.index);
    };
    return button;
  });
  if (!result.events.length)
    node("p", "No matching observed events.", $("events"));
  $("events-current").disabled = tcp?.live || eventTotal === 0;
  $("events-back").disabled = eventStart === 0;
  $("events-next").disabled = eventStart + result.events.length >= eventTotal;
  $("event-page").textContent = eventTotal
    ? `${eventStart + 1}–${eventStart + result.events.length} of ${eventTotal}`
    : "0 events";
  highlightEvent();
}
function highlightEvent() {
  const follow = $("events-follow").checked;
  let closest = null;
  for (const button of eventButtons) {
    if (Number(button.dataset.index) > selected) break;
    closest = button;
  }
  const active = closest && (follow || Number(closest.dataset.index) === selected)
    ? closest : null;
  if (active !== focusedEvent) {
    focusedEvent?.classList.remove("selected-event");
    active?.classList.add("selected-event");
    if (follow && active) revealEvent(active);
    focusedEvent = active;
  }
  if (follow && !tcp && !eventLoading && summary && eventButtons.length &&
      ((eventStart > 0 && selected < Number(eventButtons[0].dataset.index)) ||
       (eventStart + eventButtons.length < eventTotal && selected > Number(eventButtons.at(-1).dataset.index))))
    events(0, true);
}
function revealEvent(button) {
  const list = $("events");
  const outer = list.getBoundingClientRect();
  const row = button.getBoundingClientRect();
  if (row.top < outer.top) list.scrollTop -= outer.top - row.top;
  else if (row.bottom > outer.bottom) list.scrollTop += row.bottom - outer.bottom;
}
let arenaWidth = 800;
if (typeof ResizeObserver !== "undefined") {
  new ResizeObserver(([entry]) => {
    if (entry.contentRect.width > 0 && arenaWidth !== entry.contentRect.width) {
      arenaWidth = entry.contentRect.width;
      repaintArena();
    }
  }).observe($("arena"));
}
function clearArena() {
  const canvas = $("arena");
  const ratio = Math.min(3, Math.max(1, arenaWidth / 800 * (window.devicePixelRatio || 1)));
  const width = Math.round(800 * ratio), height = Math.round(BattleCanvas.viewport.height * ratio);
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width; canvas.height = height;
  }
  const ctx = canvas.getContext("2d");
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.clearRect(0, 0, 800, BattleCanvas.viewport.height);
  ctx.fillStyle = "#101319"; ctx.fillRect(0, 0, 800, BattleCanvas.viewport.height);
  return ctx;
}
function paint(tag, a, text) {
  const ctx = $("arena").getContext("2d");
  ctx.save();
  ctx.globalAlpha = a.opacity ?? 1;
  ctx.lineWidth = a["stroke-width"] ?? 1;
  ctx.lineCap = a["stroke-linecap"] ?? "round";
  ctx.setLineDash(a["stroke-dasharray"] && a["stroke-dasharray"] !== "none"
    ? a["stroke-dasharray"].split(/[ ,]+/).map(Number) : []);
  ctx.beginPath();
  let path = null;
  if (tag === "line") { ctx.moveTo(a.x1, a.y1); ctx.lineTo(a.x2, a.y2); }
  else if (tag === "circle") ctx.arc(a.cx, a.cy, a.r, 0, Math.PI * 2);
  else if (tag === "ellipse") ctx.ellipse(a.cx, a.cy, a.rx, a.ry, 0, 0, Math.PI * 2);
  else if (tag === "rect") ctx.rect(a.x, a.y, a.width, a.height);
  else if (tag === "path") path = new Path2D(a.d);
  else if (tag === "polyline") a.points.split(" ").forEach((point, index) => {
    const [x, y] = point.split(",").map(Number);
    if (index) ctx.lineTo(x, y); else ctx.moveTo(x, y);
  });
  else if (tag === "text") {
    ctx.fillStyle = a.fill;
    ctx.font = `${a["font-weight"] || 400} ${a["font-size"] || 12}px sans-serif`;
    ctx.fillText(text, a.x, a.y, a.maxWidth ?? 800); ctx.restore(); return;
  }
  if (a.fill && a.fill !== "none") {
    ctx.fillStyle = a.fill; ctx.globalAlpha *= a["fill-opacity"] ?? 1;
    if (path) ctx.fill(path); else ctx.fill();
    ctx.globalAlpha = a.opacity ?? 1;
  }
  if (a.stroke) { ctx.strokeStyle = a.stroke; if (path) ctx.stroke(path); else ctx.stroke(); }
  ctx.restore();
}
const finite = (value) => typeof value === "number" && Number.isFinite(value);
const layerEnabled = (id) => !$(id) || $(id).checked;
const scalarText = (value, digits) => finite(value) ? value.toFixed(digits) : "unknown";
function observedPosition(fighter) {
  return fighter && fighter.combat_state_available !== false && fighter.situation !== -1 && finite(fighter.x) && finite(fighter.y);
}
function continuousSamples(before, after) {
  if (!before || !after || after.index !== before.index + 1 ||
      before.is_frame === false || after.is_frame === false || before.generation !== after.generation ||
      before.dropped !== after.dropped || before.native_failures !== after.native_failures ||
      !finite(before.time_us) || !finite(after.time_us) ||
      after.time_us <= before.time_us || after.time_us - before.time_us >= 250000 ||
      Number(after.update_gap) > 0 || before.stage !== after.stage ||
      (before.losses || []).concat(after.losses || []).some(loss => loss.reason !== 6 && loss.name !== "Excluded scope")) return false;
  const firstTick = before.global_counter ?? globalCounters[before.index];
  const nextTick = after.global_counter ?? globalCounters[after.index];
  if (firstTick != null && nextTick != null && firstTick !== "-" && nextTick !== "-" &&
      ((Number(nextTick) - Number(firstTick)) >>> 0) !== 1) return false;
  try {
    if (before.update != null && after.update != null &&
        BigInt(after.update) !== BigInt(before.update) + 1n) return false;
  } catch (_) { return false; }
  return true;
}
function continuousFighter(before, after) {
  return observedPosition(before) && observedPosition(after) &&
    BattleCanvas.continuousMotion(before, after) &&
    before.id === after.id && before.kind === after.kind && before.slot === after.slot &&
    before.battle?.entry === after.battle?.entry && before.stocks === after.stocks &&
    !/dead|rebirth|entry/i.test(before.status_name || "") &&
    !/dead|rebirth|entry/i.test(after.status_name || "");
}
function fighterTrail(row, fighter, sampleOffset) {
  const points = [fighter];
  let newer = row;
  let current = fighter;
  let offset = sampleOffset;
  while (offset > 0 && points.length < 8) {
    const older = records[--offset];
    const previous = older.fighters.find((item) => item.id === fighter.id);
    if (!continuousSamples(older, newer) || !continuousFighter(previous, current)) break;
    points.unshift(previous);
    newer = older;
    current = previous;
  }
  return points;
}
function observedScene(scene, row, ended) {
  if (!row || row.noFrame) {
    const phase = scene?.phase === "Playing" && ended != null ? "Match ended" : scene?.phase;
    return {...scene, phase: phase ?? "Unknown"};
  }
  const current = scene?.phase === "Playing" ? scene : null;
  const result = {...current, phase: "Playing"};
  for (const query of row.queries ?? []) {
    if (query.object !== 0xffffffff || query.source !== "native") continue;
    switch (query.name) {
      case "training_mode": result.training = query.value; break;
      case "native_mode_initialized": result.initialized = query.value; break;
      case "native_mode_word": result.mode = Number(query.value); break;
      case "native_melee_flag": result.melee = query.value; break;
    }
  }
  if (result.mode !== current?.mode || !result.initialized || result.training !== current?.training)
    result.context = null;
  if (result.mode === 0x07020000 && result.initialized && !result.training) result.context = 'Spectate';
  return result;
}
const situations = ["Ground", "Cliff", "Air", "Water", "Restraint", "Outfield", "Ladder", "Odd"];
function createMenuPlayback() {
  const layouts = new Map([
    ['Menu hub', ['Smash', 'Games & More', 'Spirits', 'Vault', 'Online']],
    ['Smash', ['Smash', 'Squad Strike', 'Tourney', 'Special Smash', 'Rules']],
    ['Games & More', ['Classic Mode', 'Training', 'Mob Smash', 'Home-Run Contest', 'Stage Builder']],
    ['Online', ['Smash', 'Online Tourney', 'Spectate', 'Shared Content']],
    ['Online Smash', ['Quickplay', 'Battle Arenas', 'Background Matchmaking']],
    ['Quickplay', ['Solo', 'Co-op', 'Preferred Rules']],
    ['Battle Arena', ['Create Arena', 'Join Arena']],
    ['Spectate', ['Spectate', 'Replay']],
    ['Training', ['Stage select', 'Fighter select', 'Practice']],
    ['Mob Smash', ['Century Smash', 'All-Star Smash', 'Cruel Smash']],
    ['Home-Run Contest', ['Solo', 'Co-op', 'Versus']],
    ['Controller assignment', ['P1', 'P2', 'P3', 'P4']],
    ['Pause', ['Resume', 'Settings', 'Exit']],
    ['Stage select', []], ['Fighter select', []], ['Battle intro', []], ['Results', []], ['Intermission', []],
  ]);
  for (const name of ['Classic Mode', ...layouts.get('Mob Smash'), ...layouts.get('Home-Run Contest').map(n => `Home-Run Contest (${n})`)])
    layouts.set(name, []);
  const select = $('screen-key'), preview = $('screen-preview'), arena = $('arena');
  for (const key of layouts.keys()) node('option', key, select).value = key;
  select.value = 'Menu hub';
  const assets = new Map();
  let history = new WeakMap(), db, start, hover, lastKey;
  const message = text => { $('screen-message').textContent = text; };
  function keyFor(row) {
    const scene = row.scene;
    if (scene?.phase === 'Results' || (row.end_generation != null && (!scene || scene.phase === 'Playing'))) return 'Results';
    if (scene?.phase === 'Playing') return 'Battle intro';
    if ($('screen-pin').checked) return select.value;
    return layouts.has(scene?.context) ? scene.context : 'Intermission';
  }
  function presets(key) {
    if (key === 'Menu hub') return [[40,83,340,167],[397,83,363,78],[40,264,340,116],[397,175,363,88],[397,277,363,103]];
    if (key === 'Quickplay') return [[90,119,300,168],[410,119,300,168],[180,305,440,70]];
    if (key === 'Battle Arena') return [[200,98,525,125],[200,244,525,125]];
    if (key === 'Controller assignment') return Array.from({length:4}, (_, i) => [32+i*187,110,175,235]);
    if (key === 'Stage select' || key === 'Fighter select') return Array.from({length:24}, (_, i) => [43+i%6*120,83+Math.floor(i/6)*76,112,68]);
    const count = layouts.get(key).length;
    const step = 300 / count;
    return Array.from({length:count}, (_, i) => [78+i*9,86+i*step,623,step-12]);
  }
  function regions(key) {
    const asset = assets.get(key);
    return asset?.image && asset.boxes.length ? asset.boxes : presets(key);
  }
  function move(boxes, index, direction) {
    const center = ([x,y,w,h]) => [x+w/2,y+h/2];
    const [x,y] = center(boxes[index]);
    let best = Infinity, next = index;
    boxes.forEach((box,i) => {
      const [cx,cy] = center(box), dx = cx-x, dy = cy-y;
      const distance = [-dy,dx,dy,-dx][direction];
      const score = distance + Math.abs(direction % 2 ? dy : dx)*2;
      if (distance > 1 && score < best) { best = score; next = i; }
    });
    return next;
  }
  function focus(row, key, boxes) {
    if (!boxes.length || !$('screen-focus').checked) return -1;
    // Reconstruct edges from the loaded playback window, including samples skipped by the display clock.
    const at = records.indexOf(row);
    if (at < 0) return hover ?? 0;
    const cached = history.get(row);
    if (cached?.key === key) return hover ?? cached.index;
    let first = at;
    while (first > 0 && records[first-1].noFrame && keyFor(records[first-1]) === key &&
           records[first-1].index + 1 === records[first].index && !history.has(records[first-1])) first--;
    let previous = first > 0 ? records[first-1] : null;
    let state = history.get(previous);
    if (state?.key !== key || state.count !== boxes.length || previous.index + 1 !== records[first].index) state = null;
    for (let i = first; i <= at; i++) {
      const sample = records[i];
      const buttons = sample.scene?.buttons ?? null;
      const edges = buttons == null ? 0 : buttons & ~(state?.buttons ?? 0) & 15;
      let index = state?.index ?? 0;
      if (edges && !(edges & (edges-1))) index = move(boxes, index, Math.log2(edges));
      state = {key, count:boxes.length, index, buttons};
      history.set(sample, state);
    }
    return hover ?? state.index;
  }
  function artwork(ctx, key, row, active) {
    const image = assets.get(key)?.image, boxes = regions(key);
    const label = (text,x,y,size,width,color='#fff') => {
      ctx.fillStyle = color; ctx.font = `italic 900 ${size}px system-ui`; ctx.fillText(text,x,y,width);
    };
    ctx.save(); ctx.textAlign = 'center';
    if (image) ctx.drawImage(image,0,0,800,450);
    else {
      const sky = ctx.createLinearGradient(0,0,800,450);
      sky.addColorStop(0,'#142757'); sky.addColorStop(1,'#080c1c');
      ctx.fillStyle = sky; ctx.fillRect(0,0,800,450);
      ctx.fillStyle = '#ffffff0d';
      for (let x=-200; x<1000; x+=36) {
        ctx.beginPath(); ctx.moveTo(x,0); ctx.lineTo(x+12,0); ctx.lineTo(x-170,450); ctx.lineTo(x-182,450); ctx.fill();
      }
      ctx.textAlign = 'left'; label(key.toUpperCase(),40,53,30,710);
      ctx.textAlign = 'center';
      if (!boxes.length) {
        const result = key === 'Results';
        const winners = Array.from({length:8},(_,i)=>i).filter(i=>row?.winner & (1<<i));
        ctx.save(); ctx.translate(400,218); ctx.rotate(-0.07);
        for (let i=0; i<4; i++) {
          ctx.strokeStyle = result ? '#ffc550' : '#44e3d9'; ctx.lineWidth = 9-i*2;
          ctx.beginPath(); ctx.arc(0,0,110+i*17,i*1.5,i*1.5+4); ctx.stroke();
        }
        ctx.fillStyle = result ? '#e49426' : '#424bd5'; ctx.fillRect(-420,-56,840,112);
        label(result ? (winners.length ? `TOP ENTRY  ${winners.join(' + ')}` : 'MATCH COMPLETE') :
          key === 'Battle intro' ? 'READY' : key === 'Intermission' ? 'GAME LOGGER' : key.toUpperCase(),0,15,48,710);
        ctx.restore();
      }
    }
    function tile(i, highlighted) {
      const [x,y,w,h] = boxes[i];
      ctx.save(); ctx.translate(x+w/2,y+h/2);
      if (highlighted) {
        const scale = Math.min(1.065,1+2*Math.min(x,y,800-x-w,450-y-h)/Math.max(w,h));
        ctx.scale(scale,scale); ctx.shadowBlur = 18; ctx.shadowColor = '#ffd55c';
      }
      if (image) {
        ctx.drawImage(image,x*image.width/800,y*image.height/450,w*image.width/800,h*image.height/450,-w/2,-h/2,w,h);
        ctx.fillStyle = '#ffdc481f'; ctx.fillRect(-w/2,-h/2,w,h);
      } else {
        const paint = ctx.createLinearGradient(-w/2,0,w/2,h/2);
        paint.addColorStop(0,['#d22e50','#1767cb','#794ac4','#008575','#b95b09'][i%5]); paint.addColorStop(1,'#172653');
        ctx.fillStyle = paint; ctx.fillRect(-w/2,-h/2,w,h);
        ctx.shadowBlur = 0; ctx.fillStyle = '#ffffff1c';
        ctx.beginPath(); ctx.moveTo(-w/2,-h/2); ctx.lineTo(-w/2+w*.35,-h/2); ctx.lineTo(-w/2+w*.2,h/2); ctx.lineTo(-w/2,h/2); ctx.fill();
        label(layouts.get(key)[i] ?? `#${i+1}`,0,8,Math.min(29,h*.44),w-20);
      }
      if (highlighted) {
        ctx.strokeStyle = '#ffdf58'; ctx.lineWidth = 5; ctx.strokeRect(-w/2,-h/2,w,h);
        ctx.strokeStyle = '#fff'; ctx.lineWidth = 1.5; ctx.strokeRect(4-w/2,4-h/2,w-8,h-8);
      }
      ctx.restore();
    }
    if (!image) boxes.forEach((_,i)=>tile(i,false));
    if (active >= 0) tile(active,true);
    if (row) {
      ctx.fillStyle = '#070c20df'; ctx.fillRect(0,418,800,32);
      ctx.textAlign = 'left'; label(`${image ? 'Local screenshot' : 'Illustration'}  /  ${key}${active >= 0 ? '  ·  Simulated focus' : ''}`,16,440,13,560);
      const mask = row.scene?.buttons;
      const keys = ['↑','→','↓','←','X','A','B','Y','L','R','ZL','ZR',null,null,null,null,'L3','R3','+','−'];
      const input = mask == null ? '' : keys.filter((key,i)=>key && mask & (1 << i)).join(' ') || 'Neutral';
      ctx.textAlign = 'right'; label(`${input}  ${seconds(row.time_us ?? 0)}`,780,440,14,190,'#82eee4');
    }
    ctx.restore();
  }
  function draw(ctx,row) {
    const key = keyFor(row);
    if (key !== lastKey) hover = null;
    lastKey = key;
    artwork(ctx,key,row,focus(row,key,regions(key)));
  }
  function point(canvas,e) {
    const r = canvas.getBoundingClientRect();
    return [Math.max(0,Math.min(800,(e.clientX-r.left)*800/r.width)),Math.max(0,Math.min(450,(e.clientY-r.top)*450/r.height))];
  }
  function refresh() {
    if (!currentRow) draw(clearArena(),{noFrame:true,scene:{context:select.value}});
    else if (currentRow.noFrame) repaintArena();
  }
  arena.onpointermove = e => {
    if (currentRow && !currentRow.noFrame || !lastKey) return;
    const [x,y] = point(arena,e);
    const i = regions(lastKey).findIndex(([l,t,w,h])=>x>=l && x<=l+w && y>=t && y<=t+h);
    const next = i < 0 ? null : i;
    if (hover !== next) { hover = next; refresh(); }
  };
  arena.onpointerleave = () => { if (hover != null) { hover = null; refresh(); } };
  function editor(end) {
    const ctx = preview.getContext('2d'), key = select.value;
    artwork(ctx,key,null,-1);
    if (!assets.get(key)?.image) return;
    ctx.lineWidth = 3; ctx.strokeStyle = '#ffdf58'; ctx.font = 'bold 17px system-ui';
    regions(key).forEach(([x,y,w,h],i)=>{
      ctx.strokeRect(x,y,w,h); ctx.fillStyle = '#081222'; ctx.fillRect(x,y,30,24);
      ctx.fillStyle = '#fff'; ctx.fillText(i+1,x+5,y+18);
    });
    if (start && end) ctx.strokeRect(...start,end[0]-start[0],end[1]-start[1]);
  }
  function update() {
    history = new WeakMap();
    start = hover = null;
    const asset = assets.get(select.value);
    $('screen-remove').disabled = !asset;
    $('screen-reset').disabled = $('screen-undo').disabled = !asset?.boxes.length;
    const count = regions(select.value).length;
    message(asset ? `${count} ${asset.boxes.length ? 'custom' : 'preset'} area${count === 1 ? '' : 's'}` : 'Drawn layout');
    editor(); refresh();
  }
  function save(key) {
    const asset = assets.get(key);
    update();
    if (!db) return message('Session only — browser storage unavailable');
    try {
      const tx = db.transaction('screens','readwrite'), store = tx.objectStore('screens');
      if (asset) store.put({blob:asset.blob,boxes:asset.boxes},key); else store.delete(key);
      tx.onabort = () => message('Not saved — browser storage full or unavailable');
    } catch { message('Session only — storage unavailable'); }
  }
  async function decode(blob) {
    if (!['image/png','image/jpeg','image/webp'].includes(blob.type) || blob.size > 8388608) throw Error('Choose a PNG, JPEG or WebP up to 8 MiB');
    const image = await createImageBitmap(blob);
    if (image.width > 4096 || image.height > 2304 || Math.abs(image.width/image.height-16/9) > .03) {
      image.close(); throw Error('Use a 16:9 screenshot up to 4096 × 2304');
    }
    if (image.width <= 1600) return image;
    try {
      return await createImageBitmap(image,{resizeWidth:1600,resizeHeight:900,resizeQuality:'high'});
    } finally { image.close(); }
  }
  $('screen-file').onchange = async e => {
    const key = select.value, blob = e.target.files[0]; e.target.value = '';
    if (!blob) return;
    try {
      const image = await decode(blob);
      assets.get(key)?.image.close(); assets.set(key,{blob,image,boxes:[]}); save(key);
    } catch (error) { message(error.message); }
  };
  preview.onpointerdown = e => {
    if (!assets.has(select.value)) return;
    preview.setPointerCapture(e.pointerId); start = point(preview,e);
  };
  preview.onpointermove = e => { if (start) editor(point(preview,e)); };
  preview.onpointercancel = () => { start = null; editor(); };
  preview.onpointerup = e => {
    if (!start) return;
    const [x,y] = point(preview,e), [l,t] = start, boxes = assets.get(select.value).boxes;
    start = null;
    if (Math.abs(x-l) >= 12 && Math.abs(y-t) >= 12 && boxes.length < 64) {
      boxes.push([Math.min(x,l), Math.min(y,t), Math.abs(x-l), Math.abs(y-t)]); save(select.value);
    } else editor();
  };
  $('screen-undo').onclick = () => { assets.get(select.value).boxes.pop(); save(select.value); };
  $('screen-reset').onclick = () => { assets.get(select.value).boxes = []; save(select.value); };
  $('screen-remove').onclick = () => { assets.get(select.value).image.close(); assets.delete(select.value); save(select.value); };
  select.onchange = $('screen-focus').onchange = $('screen-pin').onchange = update;
  update();
  try {
    const request = window.indexedDB?.open('battle-menu-art',1);
    if (!request) return {draw,refresh};
    request.onerror = () => message('Session only — browser storage unavailable');
    request.onupgradeneeded = () => request.result.createObjectStore('screens');
    request.onsuccess = () => {
      db = request.result;
      const cursor = db.transaction('screens').objectStore('screens').openCursor();
      cursor.onsuccess = () => {
        const item = cursor.result;
        if (!item) return;
        const {key,value} = item; item.continue();
        if (!layouts.has(key)) return;
        decode(value.blob).then(image => {
          if (assets.has(key)) return image.close();
          assets.set(key,{...value,image});
          if (key === select.value) update();
          else if (lastKey === key) { history = new WeakMap(); hover = null; refresh(); }
        }).catch(()=>message('Saved image unavailable'));
      };
    };
  } catch { message('Session only — browser storage unavailable'); }
  return {draw,refresh};
}
function drawScene(ctx, row) {
  const {menu} = row;
  ctx.save();
  ctx.textAlign = "center";
  if (row.noFrame) menuPlayback.draw(ctx, row);
  if (layerEnabled("show-overlay") && menu?.visible) {
    const top = row.noFrame ? 276 : 8;
    if (!row.noFrame) {
      ctx.fillStyle = "#071323e8"; ctx.fillRect(454, top, 338, 23);
      ctx.fillStyle = "#95e5db"; ctx.font = "bold 12px system-ui";
      ctx.fillText(`Assist · ${menu.page ?? "Unknown page"} · Profile ${menu.fighter_kind ?? "—"}`, 623, top + 16, 326);
      ctx.restore();
      return;
    }
    ctx.fillStyle = "#0b1528ed";
    ctx.fillRect(150, top, 500, 64);
    ctx.fillStyle = "#95e5db";
    ctx.font = "bold 16px system-ui";
    ctx.fillText(`Kirby Assist overlay · ${menu.page ?? "unknown page"}`, 400, top + 25);
    ctx.fillStyle = "#cedeef";
    ctx.font = "14px system-ui";
    ctx.fillText(`Assist profile ID: ${menu.fighter_kind ?? "unknown"} · not fighter selection`, 400, top + 48);
  }
  ctx.restore();
}
let cameraState = null;
function cameraContinuous(previous, row) {
  if (previous === row || continuousSamples(previous, row)) return true;
  // A display refresh may span several recorded ticks. Check every intervening edge.
  if (previous.index >= row.index || records[previous.index - pageStart] !== previous ||
      records[row.index - pageStart] !== row) return false;
  for (let i = previous.index - pageStart; i < row.index - pageStart; i++) {
    if (!continuousSamples(records[i], records[i+1])) return false;
  }
  return true;
}
function renderArena(row, time = row.time_us, next = null) {
  visualTime = time; visualNext = next;
  const ctx = clearArena();
  if (row.noFrame) {
    cameraState = null;
    return drawScene(ctx, row);
  }
  const visible = row.fighters.filter((f) => !hiddenFighters.has(f.id));
  const fighters = $("show-fighters").checked ? visible.filter(observedPosition) : [];
  const objects = $("show-objects").checked ? (row.objects || []).filter((o) =>
    Array.isArray(o.position) && finite(o.position[0]) && finite(o.position[1])) : [];
  const contacts = visible.flatMap(f=>f.surfaces || []).filter(s=>Array.isArray(s.position) && finite(s.position[0]) && finite(s.position[1]));
  const surfaces = $("show-surfaces").checked ? contacts : [];
  // Joint transforms belong to the sampled pose, not an interpolated one.
  const smooth = (playing || tcp?.live) && layerEnabled("smooth-playback") &&
    !layerEnabled("show-geometry") && !layerEnabled("show-joints") && continuousSamples(row, next);
  const amount = smooth ? Math.max(0, Math.min(1, (time - row.time_us) / (next.time_us - row.time_us))) : 0;
  const sampleOffset = records[row.index - pageStart] === row ? row.index - pageStart : records.indexOf(row);
  const prior = records[sampleOffset - 1], later = records[sampleOffset + 2];
  const span = smooth ? next.time_us - row.time_us : 0;
  const curve = smooth && continuousSamples(prior, row) && continuousSamples(next, later) &&
    Math.abs(row.time_us - prior.time_us - span) < span * 0.25 &&
    Math.abs(later.time_us - next.time_us - span) < span * 0.25;
  const positions = new Map();
  const animated = new Map();
  const traces = new Map();
  for (const f of fighters) {
    const following = smooth && next.fighters.find((item) => item.id === f.id);
    const previous = curve && prior.fighters.find(item => item.id === f.id);
    const future = curve && later.fighters.find(item => item.id === f.id);
    const visual = continuousFighter(f, following) ? BattleCanvas.visualFighter(f, following, amount, time * 60 / 1e6,
      continuousFighter(previous, f) && previous, continuousFighter(following, future) && future) : f;
    animated.set(f.id, visual);
    positions.set(f.id, {x: visual.x, y: visual.y});
    traces.set(f.id, layerEnabled("show-trails") ? fighterTrail(row, f, sampleOffset) : [f]);
  }
  // Include both endpoints in the viewport so camera fitting cannot counteract smoothing.
  const bounds = fighters.flatMap((f) => {
    const following = smooth && next.fighters.find((item) => item.id === f.id);
    return [...traces.get(f.id), ...(continuousFighter(f, following) ? [following] : [])];
  });
  const stage = BattleCanvas.stageInfo(row.stage);
  const cameraPoints = bounds.map(f => ({x:f.x, y:f.y, height: BattleCanvas.fighterMetrics(f).height}));
  if (!cameraPoints.length) for (const o of objects) cameraPoints.push({x:o.position[0], y:o.position[1]});
  const target = BattleCanvas.camera(cameraPoints, stage);
  const track = (playing || tcp?.live) && layerEnabled("smooth-playback") && cameraState &&
    cameraContinuous(cameraState.row, row);
  const camera = track ? BattleCanvas.follow(cameraState.camera, target, time-cameraState.time) : target;
  cameraState = {camera, row, time};
  const {x, y, scale: worldScale} = camera;
  const decorative = layerEnabled("show-backdrop");
  const backdrop = decorative && cachedImage(recordedStageArt(row));
  BattleCanvas.drawStage(ctx, stage, backdrop, x, y, decorative, time / 1e6);
  if (stage.form === "normal" && !/Battlefield|Final Destination|Training|ShamFight/.test(stage.name)) {
    const floors = surfaces.filter(s=>s.side === "down").sort((a,b)=>a.position[0]-b.position[0]);
    for(let i=1;i<floors.length;i++) {
      const a=floors[i-1].position,b=floors[i].position;
      if(b[0]-a[0] >= 10 && b[0]-a[0] <= 220 && Math.abs(b[1]-a[1])<1) {
        paint("line",{x1:x(a[0]),y1:y(a[1]),x2:x(b[0]),y2:y(b[1]),stroke:"#d5c4a0","stroke-width":8,opacity:0.65,"data-cue":"inferred-contact-span"});
      }
    }
  }
  if (surfaces.length && stage.form === "unknown") {
    paint("line", {x1:30, y1:y(0), x2:770, y2:y(0), stroke:"#67758c", "stroke-dasharray":"5 5"});
    paint("text", {x:34, y:y(0)-5, fill:"#c1ccdc", "font-size":10}, "Y = 0");
  }
  paint("text", {x: 36, y: 24, fill: "#d5deec", "font-size": 12},
    `${stage.name} · ${stage.form}`);
  paint("text", {x: 36, y: 438, fill: "#c1ccdc", "font-size": 11},
    "Illustrative replay · shapes show sampled positions, not confirmed hits");
  for (const s of surfaces) {
    const tint = s.side === "down" ? "#9be0b2" : s.side === "up" ? "#ffd18a" : "#9bcaff";
    paint("circle", {cx: x(s.position[0]), cy: y(s.position[1]), r: 4, fill: tint});
    if (Array.isArray(s.normal) && finite(s.normal[0]) && finite(s.normal[1]))
      paint("line", {x1: x(s.position[0]), y1: y(s.position[1]),
        x2: x(s.position[0] + s.normal[0] * 10), y2: y(s.position[1] + s.normal[1] * 10), stroke: tint});
  }
  for (const o of objects) {
    const following = smooth && (next.objects || []).find(item => item.id === o.id);
    const visual = following ? BattleObjects.interpolate(o,following,amount) : o;
    if (layerEnabled("show-trails")) {
      let end = visual;
      for (let i = sampleOffset; i > 0 && sampleOffset - i < 6; i--) {
        if (!continuousSamples(records[i-1], records[i])) break;
        const older = records[i-1].objects?.find(item => item.id === o.id);
        const observed = records[i].objects?.find(item => item.id === o.id);
        if (!BattleObjects.continuous(older, observed)) break;
        const fade = 1 - (sampleOffset - i) / 6;
        paint("line", {x1:x(older.position[0]), y1:y(older.position[1]), x2:x(end.position[0]), y2:y(end.position[1]),
          stroke:o.id >>> 28 === 4 ? "#a5d7ff" : "#ffd18a", "stroke-width":3*fade, opacity:0.65*fade,
          "data-cue":"object-trail"});
        end = older;
      }
    }
    BattleObjects.draw(ctx,visual,x,y,$("show-labels").checked,paint);
  }

  if (layerEnabled("show-effects")) {
    const drawn = new Set();
    for (const f of fighters) for (const id of f.battle?.capture_targets ?? []) {
      const target = positions.get(id);
      if (!target || id === f.id) continue;
      const pair = `${Math.min(id,f.id)}:${Math.max(id,f.id)}`;
      if (drawn.has(pair)) continue;
      drawn.add(pair);
      const source = positions.get(f.id);
      paint("line", {x1:x(source.x), y1:y(source.y), x2:x(target.x), y2:y(target.y), stroke:"#e7acff",
        "stroke-width":2, "stroke-dasharray":"4 4", "data-cue":"capture-link"});
    }
  }
  const labels = [];
  for (const f of fighters) {
    const color = colors[Number.isInteger(f.slot) && f.slot >= 0 ? f.slot % colors.length : 0];
    const position = positions.get(f.id), px = x(position.x), py = y(position.y);
    const height = BattleCanvas.fighterMetrics(f).height * worldScale;
    const centerY = py - height * 0.5;
    const trace = traces.get(f.id);
    if (trace.length > 1)
      paint("polyline", {points: [...trace, position].map((point) => `${x(point.x)},${y(point.y)}`).join(" "),
        fill: "none", stroke: color, "stroke-width": 3, opacity: 0.4, "stroke-linecap": "round",
        "data-cue": "observed-trail"});
    if (layerEnabled("show-effects")) {
      BattleEffects.draw({f:animated.get(f.id),px,py,height,centerY,color,row,time,records,
        sampleOffset,paint,continuousSamples,continuousFighter});
    }
    if ($("show-portraits").checked) {
      paint("ellipse", {cx: px, cy: py + 3, rx: height * 0.28, ry: height * 0.06, fill: "#080d19", opacity: f.situation === 0 ? 0.3 : 0.08});
      ctx.save(); ctx.translate(px, py);
      const fighterScale = worldScale;
      ctx.scale(fighterScale, fighterScale);
      BattleCanvas.drawFighter(ctx, animated.get(f.id), 0, 0, time * 60 / 1e6);
      ctx.restore();
    } else paint("circle", {cx: px, cy: py, r: 12, fill: color});
    if ($("show-labels").checked) {
      const left = Math.max(6, Math.min(654, px-70));
      const target = Math.max(48, Math.min(369, py-height-14));
      let baseline = target;
      for (let i = 1; labels.some(l => Math.abs(l.left-left) < 144 && Math.abs(l.baseline-baseline) < 22) && i <= 32; i++) {
        baseline = Math.max(48, Math.min(369, target + (i % 2 ? -1 : 1) * Math.ceil(i/2) * 23));
      }
      labels.push({left, baseline, target, color, f});
    }
    if (finite(f.facing) && f.facing !== 0)
      paint("line", {x1: px, y1: py, x2: px + Math.sign(f.facing) * 20, y2: py, stroke: color, "stroke-width": 3});
  }
  for (const {left, baseline, target, color, f} of labels) {
    if (baseline !== target) paint("line", {x1:left+70,y1:baseline,x2:left+70,y2:target,stroke:color,opacity:0.55});
    paint("rect", {x:left, y:baseline-14, width:140, height:20, fill:"#071323", opacity:0.88});
    paint("rect", {x:left, y:baseline-14, width:3, height:20, fill:color});
    paint("text", {x:left+7, y:baseline, fill:color, "font-size":12, "font-weight":700, maxWidth:128},
      `#${f.id} · ${f.status_name ?? "—"} · f${scalarText(f.frame, 1)}`);
  }
  if (layerEnabled("show-geometry") || layerEnabled("show-joints")) renderRecordedGeometry(row, x, y);
  if ($("show-labels").checked && $("show-fighters").checked) {
    const slots = fighterSlots(row);
    const columns = Math.max(1, Math.min(8, slots.length));
    const width = Math.min(188, 760 / columns);
    slots.forEach(({slot, fighter:f, id}, index) => {
      if (hiddenFighters.has(id)) return;
      const hx = 400 + (index%columns-columns/2)*width;
      const top = index < columns ? 385 : 347;
      const color = colors[slot % colors.length];
      paint("rect", {x:hx,y:top,width:width-4,height:36,fill:"#081221",opacity:0.9});
      const portrait = f && width >= 110 && $("show-portraits").checked && cachedImage(portraitAssets.get(f.kind));
      if (portrait) ctx.drawImage(portrait,hx,top,32,35);
      paint("rect", {x:hx,y:top,width:width-4,height:2,fill:color});
      const inset = portrait ? 36 : 5;
      if (combat(f) && finite(f.shield?.[0]) && finite(f.shield?.[1]) && f.shield[1] > 0) {
        const health = Math.max(0, Math.min(1, f.shield[0] / f.shield[1]));
        paint("rect", {x:hx+inset,y:top+33,width:(width-inset-6)*health,height:2,fill:color,opacity:0.8});
      }
      const label = {x:hx+inset, maxWidth:width-inset-6, "font-weight":700};
      paint("text", {...label,y:top+13,fill:color,"font-size":11}, f ? `${f.name} #${f.id}` : `Slot ${slot} · —`);
      const heat = !combat(f) || !finite(f.damage) ? 0 : Math.min(1, Math.max(0, f.damage / 150));
      paint("text", {...label,y:top+30,fill:`rgb(255,${Math.round(241-145*heat)},${Math.round(221-135*heat)})`,"font-size":15},
        `${combat(f) && finite(f.damage) ? f.damage.toFixed(1)+"%" : "—"} · ${f?.stocks ?? "—"}`);
    });
  }
  if (row.menu?.visible) drawScene(ctx, row);
}
function renderRecordedGeometry(row, x, y) {
  let inset = false;
  for (const detail of row.geometry ?? []) {
    if (detail.availability !== "available" || !detail.values || hiddenFighters.has(detail.object)) continue;
    const v = detail.values;
    if (layerEnabled("show-joints") && detail.kind === "joint" && detail.coordinate_space === "world" &&
        finite(v.position?.[0]) && finite(v.position?.[1]))
      paint("circle", {cx:x(v.position[0]), cy:y(v.position[1]), r:2, fill:"#b8e9ff"});
    if (!layerEnabled("show-geometry")) continue;
    const color = {attack:"#ff694e", hurtbox:"#77dbaf", grab:"#fbc966", shield:"#82bbff",
      reflector:"#df97ff", absorber:"#ebacd6", search_world:"#fff1aa"}[detail.kind];
    const shape = color && BattleCanvas.worldShape(detail);
    if (!shape && !inset && detail.kind === "attack" && detail.coordinate_space === "local" &&
        !detail.world_endpoints && detail.shape !== "aabb" && finite(v.radius) && v.radius > 0 &&
        [v.start, v.end].every(p => Array.isArray(p) && p.length === 3 && p.every(finite))) {
      const scale = 25 / (Math.max(1, ...v.start.map(Math.abs), ...v.end.map(Math.abs)) + v.radius);
      paint("rect", {x:8, y:36, width:184, height:78, fill:"#081221", opacity:0.94});
      paint("text", {x:14, y:50, fill:color, maxWidth:172}, `#${detail.object} attack · local XY, not world aligned`);
      paint("line", {x1:100+v.start[0]*scale, y1:83-v.start[1]*scale,
        x2:100+v.end[0]*scale, y2:83-v.end[1]*scale, stroke:color, "stroke-width":2*v.radius*scale});
      inset = true;
    }
    if (!shape) continue;
    const {start, end, radius} = shape;
    const r = radius * Math.abs(x(1)-x(0));
    if (start[0] === end[0] && start[1] === end[1])
      paint("circle", {cx:x(start[0]), cy:y(start[1]), r, fill:color, opacity:0.36});
    else paint("line", {x1:x(start[0]), y1:y(start[1]), x2:x(end[0]), y2:y(end[1]),
      stroke:color, "stroke-width":2*r, opacity:0.36});
  }
}
function displayValue(value) {
  if (value == null) return "—";
  if (Array.isArray(value)) return value.map(displayValue).join(", ");
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}
function readProvenance(read) {
  return `timestamp ${displayValue(read.time_us)} µs · object ${displayValue(read.object)} · update ${displayValue(read.update)}`;
}
function renderControllerChannel(parent, label, input) {
  node("p", input
    ? `${label}: buttons ${displayValue(input.buttons)} · sticks ${displayValue(input.sticks)} · triggers ${input.triggers_available === false ? "unavailable" : displayValue(input.triggers)}`
    : `${label}: not recorded in this sample`, parent);
  if (input) channelPad(parent, label, input);
}
function renderControllers(row) {
  const parent = $("controller");
  parent.replaceChildren();
  for (const controller of row.controllers || []) {
    const card = node("div", "", parent);
    node("strong", `Controller ${displayValue(controller.index)} · ${readProvenance(controller)} · verified-current ${controller.verified_current ?? "unavailable"}`, card);
    if (controller.provenance !== "local_mapper_packet" && controller.mapped_time_us != null)
      node("p", `Post-map timestamp ${displayValue(controller.mapped_time_us)} µs`, card);
    renderControllerChannel(card, "Physical", controller.physical);
    renderControllerChannel(card, "Mapped", controller.mapped);
    node("p", controller.provenance === "local_mapper_packet"
      ? `Local mapper packet · fighter/sample association unknown · physical timestamp ${displayValue(controller.time_us)} µs · post-map timestamp ${displayValue(controller.mapped_time_us)} µs. Latest-slot capture may omit polls; not remote/CPU physical input.`
      : "Verified-current refers to capture provenance, not inferred input timing. Mapped triggers are unavailable, not zero.", card);
  }
  if (row.input) {
    node("p", `Controller ${row.input.controller} · local fighter ID ${row.local ?? "unknown"}`, parent);
    renderControllerChannel(parent, "Physical", row.input.physical);
    renderControllerChannel(parent, "Mapped", row.input.mapped);
  }
  if (row.fighters.length) {
    node('strong', `Game-consumed inputs · ${inputCoverage(row)}`, parent);
    for (const fighter of row.fighters) {
      const input = gameInputs(row, fighter.id);
      node('p', `${fighter.name} #${fighter.id} · ${combat(fighter) ? nativeInputLabel(input) : 'Lifecycle only'}`, parent);
    }
    if (row.match_class === 'spectating') node('p', 'Remote physical controller reports are not transmitted.', parent);
  }
  if (!row.input && !row.controllers?.length && row.scene?.buttons == null && !row.synchronized_inputs?.length) {
    node('p', 'Local controller channels were not recorded in this sample.', parent);
  }
  for (const poll of row.synchronized_inputs ?? []) {
    const card = node('details', '', parent);
    node('summary', `Controller ${poll.index} · Source tick ${poll.global_counter} · Update ${poll.update}`, card);
    node('p', 'This report may arrive after the source frame.', card);
    for (const channel of ['Physical', 'Assisted', 'Mapped'])
      renderControllerChannel(card, channel, poll[channel.toLowerCase()]);
  }
}
function renderQueries(row) {
  const parent = document.createDocumentFragment();
  if ((row.queries || []).length) {
    const table = node("table", "", parent);
    node("caption", "Native query observations", table);
    const header = node("tr", "", node("thead", "", table));
    for (const label of ["Query / source", "Observed value", "Provenance / raw bits"])
      node("th", label, header).scope = "col";
    const body = node("tbody", "", table);
    for (const query of row.queries) {
      const tr = node("tr", "", body);
      node("td", `${query.name ?? "Unknown query"} · query ${displayValue(query.query)} · source ${displayValue(query.source)}`, tr);
      node("td", `Typed value (${displayValue(query.value_type)}): ${displayValue(query.value ?? "unavailable")}`, tr).className = "query-value";
      const provenance = node("td", "", tr);
      node("p", readProvenance(query), provenance);
      if (query.provenance === "attack_command")
        node("p", "ATTACK script call. Contact and target are unconfirmed.", provenance);
      if (query.provenance === "game_consumed_input")
        node("p", "Game-consumed input. Physical origin is unverified.", provenance);
      if (query.enabled_terms)
        node("p", "Enabled in this mask · " + (query.enabled_terms.join(", ") || "none"), provenance);
      if (query.arguments && (tcp || summary.version >= 9 || query.provenance)) {
        for (const [name, value] of Object.entries(query.arguments))
          node("p", name + " · " + displayValue(value), provenance);
      }
      node("p", `raw value bits ${displayValue(query.raw_value)}`, provenance);
      node("p", `Raw argument bits (u64, no inferred semantics): ${displayValue(query.args)}`, provenance);
    }
  }
  if (row.noFrame && row.scene) {
    const scene = observedScene(row.scene, row, row.end_generation);
    node("strong", "Scene observations", parent);
    for (const [key, value] of Object.entries(scene)) {
      if (value != null) node("p", `${key}: ${value}`, parent);
    }
  } else if (!(row.queries || []).length)
    node("p", "No available queries recorded in this sample; absence is not a zero or false result.", parent);
  for (const detail of row.geometry || []) {
    const card = node("div", "", parent);
    node("strong", `${displayValue(detail.kind)} ${detail.coordinate_space === 'not_geometry' ? 'indexed observation' : 'geometry'} · ${displayValue(detail.availability)} · ${detail.coordinate_space === 'not_geometry' ? 'not geometry' : `${displayValue(detail.coordinate_space)} coordinates`}`, card);
    if (detail.world_endpoints) node("p", `World start: ${displayValue(detail.world_endpoints.start)} · End: ${displayValue(detail.world_endpoints.end)}`, card);
    node("p", readProvenance(detail), card);
    node("p", `Source ${displayValue(detail.source)} · argument bits ${displayValue(detail.args)}`, card);
    node("p", detail.values == null ? "Native detail unavailable; not a zero result." : JSON.stringify(detail.values), card);
  }
  if (row.geometry_coverage) {
    const coverage = row.geometry_coverage;
    node("p", `Geometry: ${displayValue(coverage.scope)} · dropped ${displayValue(coverage.dropped)} · deduplicated ${displayValue(coverage.deduplicated)} · unavailable ${displayValue(coverage.unavailable)}`, parent);
    node("p", "Only matched joint transforms place local shapes on stage. Radii are illustrative; overlap does not confirm contact.", parent);
  }
  $("queries").replaceChildren(parent);
}
function captureScope(scope) {
  if (scope == null) return "unavailable";
  const labels = [[1, "scalar leases"], [2, "controller callbacks"], [4, "bounded objects"]]
    .filter(([bit]) => (scope & bit) !== 0)
    .map(([, label]) => label);
  if ((scope & ~7) !== 0) labels.push("unknown bits present; scope cannot be fully interpreted");
  return labels.length ? labels.join(", ") : "no declared scopes";
}
function renderCaptureCoverage(row) {
  const parent = $("capture-coverage");
  parent.replaceChildren();
  if (row.noFrame && row.scene) {
    const sources = ["Mode globals", "Selected controller"];
    if (row.menu) sources.push("Assist overlay");
    for (const [bit, source] of sources.entries())
      node("p", `${source}: ${row.scene.valid & (1 << bit) ? "available" : "unavailable"}`, parent);
    return;
  }
  const coverage = row.capture_coverage;
  const meta = row.recorder_metadata;
  if (meta) node('p', `Game ${meta.game_version} · Reader ${meta.recorder_version} · ABI ${meta.reader_abi}`, parent);
  node('p', `Available queries: ${row.queries?.length ?? 0} · Game inputs: ${inputCoverage(row)} · Local polls: ${row.controllers?.length ?? 0}`, parent);
  for (const issue of row.observation_issues ?? [])
    node('p', `${issue.object === 0xffffffff ? 'Game' : '#'+issue.object} · ${issue.name}: ${issue.reason} × ${issue.count}`, parent);
  if (!coverage) {
    node("p", "Capture scope and available-read drop/unavailable counts were not recorded in this sample.", parent);
    return;
  }
  node("p", `Capture scope mask: ${displayValue(coverage.scope)} · query drops: ${displayValue(coverage.query_dropped)} · controller drops: ${displayValue(coverage.controller_dropped)} · unavailable queries: ${displayValue(coverage.unavailable_queries)}`, parent);
  node("p", `Declared scopes: ${captureScope(coverage.scope)}. Scope flags describe bounded capture, not complete fight coverage.`, parent);
}
function renderLosses(row) {
  const parent = $("losses");
  parent.replaceChildren();
  for (const loss of row.losses || []) {
    const card = node("div", "", parent);
    node("strong", `${loss.name ?? "Unknown capture loss"} · count ${displayValue(loss.count)}${loss.count_lower_bound ? " (lower bound)" : ""}`, card);
    node("p", `Generation ${displayValue(loss.generation)} · updates ${loss.from_update ?? "unavailable"}–${loss.to_update ?? "unavailable"}`, card);
    node("p", `Observed time range ${loss.from_time_us ?? "unavailable"}–${loss.to_time_us ?? "unavailable"} µs · domain mask ${displayValue(loss.domain)}`, card);
    node("p", `Affected queries ${displayValue(loss.queries)} · controllers ${displayValue(loss.controllers)}. Counts may overlap coverage and header counters; do not add them together.`, card);
  }
  if (!(row.losses || []).length)
    node("p", "No retained loss ranges in this sample; this does not establish complete capture.", parent);
}
let heldRow = null;
function fieldName(key) {
  const label = key.replace(/_us$/, " (µs)").replaceAll("_", " ");
  return label.charAt(0).toUpperCase() + label.slice(1);
}
function sampleLines(row, filter, exact) {
  const lines = [];
  function add(key, value) {
    if (exact) {
      const line = `${key}: ${JSON.stringify(value)}`;
      if (line.toLowerCase().includes(filter)) lines.push(line);
      return;
    }
    let label = fieldName(key), text;
    if (key.startsWith("queries[")) {
      label = `${value.object === 0xffffffff ? "Game" : "#"+value.object} · ${fieldName(value.name ?? key)}`;
      if (value.button_name) label += ` · ${value.button_name}`;
      text = displayValue(value.value);
    } else if (value && typeof value === "object" && !Array.isArray(value) && Object.keys(value).length) {
      for (const [field, item] of Object.entries(value)) add(`${key}.${field}`, item);
      return;
    } else text = Array.isArray(value) ? JSON.stringify(value) : displayValue(value);
    const line = `${label}: ${text}`;
    if (!filter || line.toLowerCase().includes(filter)) lines.push(line);
    else {
      const original = `${key}: ${JSON.stringify(value)}`;
      if (original.toLowerCase().includes(filter)) lines.push(original);
    }
  }
  if (row && (!exact || filter)) for (const [key, value] of Object.entries(row)) {
    if (Array.isArray(value) && value.length) value.forEach((item,i) => add(`${key}[${i}]`,item));
    else add(key,value);
  }
  return lines.join("\n");
}
function renderRaw() {
  const row = heldRow ?? currentRow;
  const filter = $("raw-search").value.trim().toLowerCase();
  $("field-state").textContent = [
    heldRow ? `Frozen · sample ${heldRow.index + 1} · ${seconds(heldRow.time_us)}` : "",
    filter ? "Filtered" : "",
  ].filter(Boolean).join(" · ");
  const exact = $("raw-format").checked;
  const raw = $("raw"), top = raw.scrollTop, left = raw.scrollLeft;
  raw.textContent = exact && !filter && row ? JSON.stringify(row, null, 2) :
    sampleLines(row, filter, exact) || (row ? "No matching fields" : "No sample");
  raw.scrollTop = top;
  raw.scrollLeft = left;
  $("sample-checksum").textContent = row?.captured_state_sha256 ? `Captured-state SHA-256 ${row.captured_state_sha256}` : "";
}
$("raw-format").onchange = renderRaw;
$("raw-search").oninput = renderRaw;
$("hold-raw").onclick = () => {
  heldRow = heldRow ? null : currentRow;
  $("hold-raw").setAttribute("aria-pressed", String(Boolean(heldRow)));
  $("hold-raw").textContent = heldRow ? "Resume data" : "Freeze data";
  renderRaw();
};
$("native-reads").ontoggle = ({currentTarget}) => {
  if (currentTarget.isConnected && currentTarget.open && currentRow) renderQueries(currentRow);
};
$("fighter-details").ontoggle = ({currentTarget}) => {
  if (currentTarget.isConnected && currentTarget.open && currentRow) renderFighterDetails(currentRow);
};
function renderSceneStatus(row) {
  const menu = row.menu;
  const scene = observedScene(row.scene, row, row.end_generation);
  $("scene-status").textContent = [
    `Mode: ${scene.context ?? "—"}`, `Phase: ${scene.phase}`, `Training: ${displayValue(scene.training)}`,
    `Initialized: ${displayValue(scene.initialized)}`, `Mode code: ${scene.mode ?? "—"}`, `Melee: ${scene.melee ?? "—"}`,
    ...(scene.observation_status ? [`Read: ${scene.observation_status}`, `Selected: P${scene.selected_player + 1}`,
      `Local pads: ${scene.controller_buttons.flatMap((mask, i) => mask == null ? [] : [`P${i + 1} 0x${mask.toString(16)}`]).join(", ") || "none observed"}`] : []),
    ...(scene.last_menu_module ? [`Last menu module loaded: ${scene.last_menu_module} (#${scene.module_sequence})`] : []),
    ...(menu ? [menu.visible ? `Kirby Assist overlay: visible · ${menu.page ?? "—"} · Assist profile ID ${menu.fighter_kind ?? "—"}` : "Kirby Assist overlay hidden"] : []),
  ].join(" · ");
}
let spectating = false, restoreSources = false;
$("spectator-view").onclick = () => {
  spectating = !spectating;
  if (spectating) restoreSources = !$("sources").hidden;
  if (restoreSources && $("sources").hidden !== spectating) $("sources-toggle").click();
  document.querySelector(".review-grid").classList.toggle("spectating", spectating);
  $("spectator-view").setAttribute("aria-pressed", String(spectating));
  $("spectator-view").textContent = spectating ? "Show dashboard" : "Spectator view";
  if (!spectating && currentRow) {
    renderInspector(currentRow);
    if (tcp?.pendingEvents) {
      renderEvents(tcp.pendingEvents);
      tcp.pendingEvents = null;
    }
    if (window.Chart) $("trend-metric").onchange();
  }
  repaintArena();
};
function renderInspector(row) {
  if (!heldRow) renderRaw();
  renderControllers(row);
  if (row.scene?.buttons != null)
    node('p', `Local HID only · 0x${row.scene.buttons.toString(16).padStart(8, '0')} · not a fighter input`, $('controller'));
  if ($("native-reads").open) renderQueries(row);
  renderCaptureCoverage(row);
  renderLosses(row);
  if ($("fighter-details").open) renderFighterDetails(row);
}
function renderSample(row, deferCanvas = playing) {
  currentRow = row || null;
  if (!row) {
    $("sample-stats").textContent = "No sample";
    menuPlayback.refresh();
    renderFighterDetails({fighters:[]});
    $("raw").textContent = "No observations in this recording";
    $("controller").textContent = "No observations in this recording";
    $("queries").textContent = "No observations in this recording";
    $("capture-coverage").textContent = "No observations in this recording";
    $("losses").textContent = "No observations in this recording";
    $("sample-quality").textContent = "";
    $("clock").textContent = "0.000s";
    return;
  }
  loadFighterDefinitions(row);
  selected = row.index;
  let interval = row.interval_us, gap = row.update_gap;
  if (row.is_frame != null) {
    // Each KBTM frame is decoded as a standalone record, so its internal gap is not a session gap.
    const previous = records[selected - pageStart - 1];
    const adjacent = row.is_frame && previous?.is_frame && previous.index === selected - 1 &&
      previous.generation === row.generation;
    interval = adjacent ? row.time_us - previous.time_us : null;
    gap = null;
    if (adjacent && row.update != null && previous.update != null) {
      const delta = BigInt(row.update) - BigInt(previous.update);
      if (delta > 0n) gap = String(delta - 1n);
    }
  }
  const readings = [
    ["Time", seconds(row.time_us)], ["Sample", `${row.index + 1}/${summary.count}`],
    ["Stage", row.stage == null ? "unavailable" : BattleCanvas.stageInfo(row.stage).name + ` · ID ${row.stage}`],
    ["Fighters", row.fighters.length], ["Queries", (row.queries || []).length],
    ["Game inputs", row.noFrame ? '—' : inputCoverage(row)],
    ["Local reports", (row.controllers || []).length + (row.input ? 1 : 0)],
    ["Loss ranges", (row.losses || []).length], ["Update gaps", gap ?? "—"],
    ["Geometry", row.geometry?.length ?? 0], ["Objects", row.objects?.length ?? 0],
    ["Unavailable", row.capture_coverage?.unavailable_queries], ["Match", row.generation],
  ];
  const stats = $("sample-stats");
  if (!stats.children.length) {
    stats.replaceChildren();
    for (const [label] of readings) metric(stats, label, "—");
  }
  readings.forEach(([, value], index) => {
    const cell = stats.children[index].lastElementChild, text = displayValue(value);
    if (cell.textContent !== text) cell.textContent = cell.title = text;
  });
  renderSceneStatus(row);
  if (!tcp?.live) $("view-title").textContent = "Replay";
  $("view-title").toggleAttribute("data-live", Boolean(tcp?.live && !tcp.closed));
  dashboard.update(row, interval);
  $("clock").textContent =
    `${seconds(row.time_us)}${tcp?.live ? "" : " / " + seconds(summary.duration_us)} · Interval ${interval == null ? "—" : (interval / 1000).toFixed(2) + " ms"} · Tick ${row.global_counter ?? "—"} · Update ${row.update ?? "—"}`;
  if (!spectating) renderInspector(row);
  else if (row.noFrame) $('players').textContent = 'No active fighter observations';
  for (const item of row.roster ?? []) knownSlots.add(item.slot);
  for (const f of row.fighters) knownSlots.add(f.slot);
  for (const f of row.fighters) {
    const caption = ` ${f.name} · ${f.id}`;
    const existing = fighterChoices.get(f.id);
    if (existing) {
      if (existing.data !== caption) existing.data = caption;
      continue;
    }
    const text = document.createTextNode(caption);
    fighterChoices.set(f.id, text);
    const label = node("label", "", $("fighter-filters"));
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = true;
    input.onchange = () => {
      if (input.checked) hiddenFighters.delete(f.id);
      else hiddenFighters.add(f.id);
      cameraState = null;
      repaintArena();
    };
    label.append(input, text);
  }
  const missing = (row.roster || []).filter(
    (item) => !row.fighters.some((f) => f.id === item.id),
  );
  $("sample-quality").textContent = [
    `${(row.objects || []).length} objects`, missing.length ? `Missing IDs: ${missing.map(item => item.id).join(", ")}` : row.roster?.length ? "Roster complete" : "Roster unavailable",
    Number(gap) > 0 ? "Gap before sample" : "",
  ].filter(Boolean).join(" · ");
  if (row.is_frame === false) $("sample-quality").textContent = row.noFrame
    ? [row.scene?.context, row.scene?.phase, "Scene sample"].filter(Boolean).join(" · ") : "Session event · showing last observed frame, not a new fighter sample";
  const counter = globalCounters[row.index] ?? row.global_counter;
  if (counter != null) {
    $("sample-quality").textContent += counter === "-" ? " · Time-based capture" : " · Global counter " + counter;
  }
  $("previous").disabled = $("first").disabled = tcp?.live || selected === 0;
  $("next").disabled = $("last").disabled = tcp?.live || selected >= summary.count - 1;
  $("back-five").disabled = $("first").disabled;
  $("ahead-five").disabled = $("last").disabled;
  $("jump-time").max = summary.duration_us / 1e6;
  highlightEvent();
  if (!deferCanvas) renderArena(row);
}
const slotViews = new Map();
const knownSlots = new Set();
const combat = f => Boolean(f && f.situation !== -1 && f.combat_state_available !== false);
function fighterSlots(row) {
  const roster = new Map((row.roster || []).map(item => [item.slot, item.id]));
  const fighters = new Map(row.fighters.map(f => [f.slot, f]));
  const slots = new Set([...knownSlots, ...roster.keys(), ...fighters.keys()]);
  return [...slots].sort((a,b) => a-b).map(slot => ({slot, fighter:fighters.get(slot), id:fighters.get(slot)?.id ?? roster.get(slot)}));
}
function resetSlots() {
  knownSlots.clear();
  slotViews.clear();
  $("fighters").replaceChildren();
  cameraState = null;
}
function renderFighterDetails(row) {
  const slots = fighterSlots(row);
  for (const [slot, view] of slotViews) if (!slots.some(item => item.slot === slot)) {
    view.column.remove();
    slotViews.delete(slot);
  }
  if (!slots.length) $("fighters").textContent = row.noFrame ? "No fighters observed" : "";
  else if (!slotViews.size) $("fighters").replaceChildren();
  for (const {slot, fighter, id} of slots) {
    if (!slotViews.has(slot)) {
      const column = node("div", "", $("fighters"));
      column.className = "fighter";
      column.style.order = slot;
      column.style.borderColor = colors[slot % colors.length];
      const title = node("h3", "", column);
      const stats = node("div", "", column);
      stats.className = "fighter-stats";
      slotViews.set(slot, {column, title, stats, fields:new Map()});
    }
    const view = slotViews.get(slot);
    const availability = !fighter ? " · Not observed" : combat(fighter) ? "" : " · Lifecycle packet";
    const heading = `Slot ${slot} · ${fighter?.name ?? "—"} · ID ${id ?? "—"}${availability}`;
    if (view.title.textContent !== heading) view.title.textContent = view.title.title = heading;
    const f = combat(fighter) ? fighter : {};
    const battle = f.battle ?? {};
    const {sticks, buttons} = fighter ? gameInputs(row, id) : {sticks:[], buttons:new Map()};
    const held = [...buttons].filter(([, pressed]) => pressed != null);
    const pair = (x,y) => finite(x) && finite(y) ? `${x.toFixed(2)}, ${y.toFixed(2)}` : null;
    const fields = [
      ["Action", fighter?.status_name ?? fighter?.status], ["Damage", finite(f.damage) ? f.damage.toFixed(1)+"%" : null],
      ["Stocks", fighter?.stocks], ["Shield", f.shield?.map(v => scalarText(v,1)).join(" / ")],
      ["Position X, Y", pair(f.x,f.y)], ["Velocity X, Y", pair(f.vx,f.vy)],
      ["Buttons held", held.length ? held.filter(([, pressed]) => pressed).map(([name]) => name).join(", ") || "None observed" : null],
      ["Main stick", pair(sticks[0], sticks[1])], ["Secondary stick", pair(sticks[2], sticks[3])],
      ["Situation", situations[f.situation] ?? f.situation], ["Motion", f.motion], ["Motion frame", finite(f.frame) ? f.frame.toFixed(2) : null],
      ["Playback rate", f.rate], ["Facing", f.facing], ["Hitstop", f.hitstop], ["Reaction", f.reaction],
      ["Shield stun", f.shield_stun], ["Hit status", f.hit_status], ["Previous action", fighter?.previous_status],
      ["Team", fighter?.team], ["Jumps used / max", f.jumps?.join(" / ")], ["Stopped", f.stopped], ["Damage stop", f.damage_stop],
      ["Captured", f.captured], ["Capture links", f.capture_links], ["Ground mask", f.ground_contact], ["Transition mask", f.transitions],
      ["Entry", battle.entry], ["Depth", battle.z], ["Scale", battle.scale], ["Motion end", battle.motion_end],
      ["Can cancel", battle.cancel_enabled], ["Passable floor", battle.passable_ground], ["Hit registered", battle.infliction_hit],
      ["Active attack mask", battle.active_attacks], ["Capture targets", battle.capture_targets], ["Blast zone", battle.dead_area],
    ];
    for (const side of ["down", "left", "right", "up"]) {
      const surface = fighter?.surfaces?.find(s => s.side === side);
      fields.push([`Surface ${side}`, surface && `${surface.position.join(", ")} · normal ${surface.normal.join(", ")} · material ${surface.material}`]);
    }
    for (const [label, value] of fields) {
      if (!view.fields.has(label)) view.fields.set(label, metric(view.stats,label,"—").lastElementChild);
      const cell = view.fields.get(label), text = displayValue(value);
      if (cell.textContent !== text) cell.textContent = cell.title = text;
    }
  }
  $("objects").textContent = (row.objects || []).map(o =>
    `Object ${o.id} · kind ${o.kind} · owner ${o.owner} · status ${o.status} · position ${displayValue(o.position)} · velocity ${displayValue(o.velocity)} · attack mask 0x${o.active_attacks.toString(16)}`
  ).join(" • ") || "Objects · —";
}
let tcp = null;
const telemetry = data => api("/api/battle/telemetry", data);
function updateSources() {
  const locked = busy || Boolean(tcp?.recording || tcp?.recordPending);
  $("tcp-connect").disabled = BATTLE_OFFLINE || locked || Boolean(tcp?.live && !tcp.closed);
  for (const id of ["tcp-file", "library", "import"]) $(id).disabled = locked;
}
async function releaseTCP() {
  const source = tcp;
  tcp = null;
  if (!source) return;
  clearTimeout(source.timer);
  $("scene-status").textContent = "";
  $("record-light").textContent = "Not recording";
  $("record-light").classList.toggle("active", false);
  $("record-status").textContent = "Start recording writes one .kbtm file directly to Downloads.";
  $("event-type").nextElementSibling.hidden = false;
  $("tcp-stop").textContent = "Disconnect";
  $("speed").disabled = false;
  $("speed").dispatchEvent(new Event("choices-state"));
  $("session-coverage").disabled = true;
  $("record-toggle").disabled = true;
  $("record-toggle").textContent = "Start recording";
  $("tcp-status").textContent = "Disconnected";
  $("tcp-stop").disabled = true;
  updateSources();
  const result = await telemetry({operation: "disconnect", token: source.token});
  if (!tcp && source.live) recordingControls(result);
}
$("session-coverage").onclick = () => action(async () => {
  if (!tcp?.live) return;
  const report = await telemetry({operation: "coverage", token: tcp.token});
  save(new Blob([JSON.stringify(report, null, 2)], {type: "application/json"}), `query-coverage-${report.session}.json`);
});
$("record-toggle").onclick = () => action(async () => {
  const source = tcp;
  if (!source?.live) return;
  const operation = source.recording ? "stop_recording" : "start_recording";
  source.recordError = null;
  source.recordPending = true;
  source.recordRevision = (source.recordRevision ?? 0) + 1;
  $("record-toggle").disabled = true;
  $("record-light").textContent = source.recording ? "Stopping…" : "Starting…";
  try {
    const result = await telemetry({operation, token: source.token});
    if (tcp === source) recordingControls(result);
  } catch (error) {
    if (tcp === source) {
      source.recordError = error.message;
      $("record-light").textContent = "Checking recording…";
    }
    throw error;
  } finally {
    source.recordPending = false;
  }
});
function recordingControls(data) {
  if (tcp?.live) {
    tcp.recording = data.recording;
    tcp.closed = data.status === "Closed" || data.status === "Error";
  }
  updateSources();
  $("record-toggle").disabled = !tcp?.live || data.status !== "Live";
  $("record-toggle").textContent = data.recording ? "Stop recording" : "Start recording";
  const directory = data.record_directory || "~/Downloads";
  const file = data.filename ? `${data.recording ? "Recording" : "Saved"} · ${directory}/${data.filename}` : `Save folder: ${directory}`;
  $("record-light").textContent = data.recording ? `● REC · ${data.record_samples} samples` : "Not recording";
  $("record-light").classList.toggle("active", Boolean(data.recording));
  $("record-status").textContent = [data.record_error || tcp?.recordError || data.error, file, data.skipped_ticks ? `Skipped ticks: ${data.skipped_ticks}` : ""].filter(Boolean).join(" · ");
}
function telemetryRow(sample) {
  const {row, scene, menu, generation, dropped, native_failures, is_frame} = sample;
  return {...(row ?? {noFrame: true, fighters: []}), scene, menu, generation, dropped, native_failures, is_frame,
    end_generation: sample.end_generation, winner: sample.winner,
    index: sample.index ?? (sample.samples != null ? sample.samples - 1 : row.index),
    time_us: sample.sample_us ?? sample.elapsed_us};
}
function bufferLive(data) {
  const incoming = data.recent.map(telemetryRow);
  const latest = incoming.at(-1);
  if (!latest) return;
  const tail = records.at(-1);
  const now = performance.now();
  const joined = tail && tcp.clock != null && tail.index + 1 === incoming[0].index &&
    incoming[0].time_us >= tail.time_us && latest.time_us - tail.time_us < 250000;
  const previous = joined ? Math.max(tcp.painted ?? 0, liveTime(now)) : null;
  if (!joined) { tcp.painted = null; cameraState = null; }
  records = (joined ? records.concat(incoming) : incoming).slice(-24);
  // Absorb bursty arrivals by slewing the display clock, not jumping on every poll.
  const interval = joined ? (now - tcp.origin) * 1000 : 0;
  tcp.delay = joined ? Math.min(140000, Math.max(60000, interval * 1.35, tcp.delay * 0.95)) : 60000;
  const target = latest.time_us - tcp.delay;
  const boundary = records.findLastIndex((sample, i) => i > 0 &&
    (sample.generation !== records[i-1].generation || sample.noFrame !== records[i-1].noFrame ||
     sample.stage !== records[i-1].stage || sample.time_us - records[i-1].time_us >= 250000));
  tcp.clock = Math.max(records[Math.max(0, boundary)].time_us,
    previous == null || target - previous > 160000 ? target : previous);
  tcp.rate = joined ? Math.max(0.92, Math.min(1.08, 1 + (target - tcp.clock) / 500000)) : 1;
  tcp.origin = now;
}
function liveTime(now) {
  return Math.min(records.at(-1).time_us, tcp.clock + Math.max(0, now - tcp.origin) * 1000 * tcp.rate);
}
function drawLive(now) {
  const time = liveTime(now);
  if (tcp.painted != null && time < tcp.painted) return;
  const offset = records.findLastIndex(row => row.time_us <= time);
  const row = records[offset];
  if (!row || (time === tcp.painted && row === currentRow)) return;
  tcp.painted = time;
  if (row !== currentRow) renderSample(row, true);
  renderArena(row, time, records[offset+1]);
}
function showTCP(data, cached = false) {
  const live = tcp.live;
  $("event-type").nextElementSibling.hidden = true;
  if (live) {
    recordingControls(data);
    $("view-title").textContent = tcp.closed ? `${data.status} · last received` : data.status;
    if (tcp.closed) $("view-title").removeAttribute("data-live");
    const first = data.recent?.[0]?.index;
    const cursor = tcp.samples ?? 0;
    if (first > cursor) tcp.missed = (tcp.missed ?? 0) + first - cursor;
    $("session-coverage").disabled = data.session == null;
  }
  const label = live ? data.status : "KBTM playback";
  $("tcp-status").textContent = data.error || `${label} · ${data.frames} frames${data.fps == null ? "" : ` · ${data.fps} fps · ${data.bytes} bytes`}`;
  if (live && data.queries_registered)
    $("tcp-status").textContent += ` · ${data.samples} samples · ${data.queries_seen} of ${data.queries_registered} battle query types seen this session`;
  if (live && tcp.missed) $("tcp-status").textContent += ` · Preview missed ${tcp.missed} samples`;
  status(live ? $("tcp-status").textContent : data.error || label, Boolean(data.error));
  if (data.session == null) return;
  $("summary").textContent = `Session ${data.session} · Sequence ${data.sequence} · ${seconds(data.elapsed_us)} · Match ${data.generation ?? "—"} · Session drops ${data.session_drops} · Session read failures ${data.session_failures} · Lifetime drops ${data.dropped} · Lifetime read failures ${data.native_failures} · Skipped ticks ${data.skipped_ticks ?? 0}`;
  if (data.gap_events) $("summary").textContent += ` · ${data.gap_events} counter gaps (largest ${data.longest_gap})`;
  if (live && data.unavailable_queries) $("summary").textContent += ` · ${data.unavailable_queries} unavailable queries over ${data.frames_with_unavailable} samples`;
  const entries = Array.from({length: 8}, (_, i) => i).filter(i => data.winner & (1 << i));
  $("match-result").textContent = data.end_generation != null
    ? `Match ${data.end_generation} ended · ${entries.length ? "Top-ranked entries (0-based): " + entries.join(", ") : "Winner unavailable"}`
    : "Waiting for match outcome";
  if (live && data.events && data.events.at(-1)?.index !== tcp.lastEvent) {
    tcp.lastEvent = data.events.at(-1)?.index;
    const latest = {events:data.events, event_start:0, event_total:data.events.length};
    if (spectating) tcp.pendingEvents = latest;
    else renderEvents(latest);
  }
  if ((live && data.samples != null && data.samples === tcp.samples) || (!data.row && !data.samples)) return;
  let row;
  if (live && data.recent?.length) {
    bufferLive(data);
    row = records.at(-1);
  } else {
    const frame = live && data.row === undefined && data.frames === tcp.after ? currentRow : data.row;
    row = cached ? records[data.index - pageStart] : telemetryRow({...data, row:frame});
    if (!cached) {
      const {neighbors = [], ...sample} = data;
      tcp.window = [sample, ...neighbors].sort((a,b) => a.index - b.index);
      records = live ? [row] : tcp.window.map(item => item === sample ? row : telemetryRow(item));
    }
  }
  const index = row.index;
  tcp.samples = data.samples;
  if (tcp.generation !== data.generation) resetSlots();
  if (tcp.generation !== data.generation || fighterChoices.size > 64) {
    hiddenFighters.clear();
    fighterChoices.clear();
    $("fighter-filters").replaceChildren();
  }
  tcp.generation = data.generation;
  tcp.after = data.frames;
  summary = { count: data.samples ?? data.frames, duration_us: data.duration_us ?? data.elapsed_us };
  pageStart = records[0].index;
  for (const id of ["seek", "play", "jump", "jump-time"]) $(id).disabled = live || summary.count < 2;
  if (live && tcp.clock != null) {
    // Paint once per display refresh, except on first frame or scene replacement.
    if (tcp.painted == null || !currentRow || currentRow.generation !== row.generation || currentRow.noFrame !== row.noFrame ||
        currentRow.index < pageStart || tcp.closed) {
      tcp.painted = null;
      drawLive(tcp.origin);
    }
  } else {
    renderSample(row, playing);
    if (playing && !cached) renderArena(row);
  }
  if (!live && data.samples && !eventLoading && (!eventButtons.length ||
      ($("events-follow").checked && (index < eventStart || index >= eventStart + eventButtons.length))))
    events(0, true);
}
async function pollTCP(source) {
  try {
    const revision = source.recordRevision;
    const started = performance.now();
    const data = await telemetry({operation: "poll", token: source.token, after: source.after, since: source.samples ?? 0});
    if (source !== tcp) return;
    if (source.recordPending || revision !== source.recordRevision) {
      source.timer = setTimeout(() => pollTCP(source), 33);
      return;
    }
    showTCP(data);
    if (!["Closed", "Error"].includes(data.status))
      source.timer = setTimeout(() => pollTCP(source), document.hidden ? 1000 : Math.max(4, 33 - (performance.now() - started)));
  } catch (error) {
    if (source === tcp) {
      $("view-title").textContent = "Error · last received";
      releaseTCP().catch(() => {});
      status(error.message, true);
    }
  }
}
async function startTCP(file) {
  await openLog("");
  renderArchive("");
  $("record-status").textContent = file ? "Local playback" : "Waiting for reader";
  let token;
  try {
    if (!file) {
      const result = await telemetry({operation: "connect", host: $("tcp-host").value.trim()});
      tcp = {token: result.token, live: true};
      $("speed").disabled = true;
      $("speed").dispatchEvent(new Event("choices-state"));
      pollTCP(tcp);
    } else {
      if (!file.name.toLowerCase().endsWith(".kbtm") || !file.size || file.size > 4 * 1024 ** 3)
        throw Error("Choose a nonempty .kbtm up to 4 GiB");
      const block = 4 * 1024 * 1024;
      for (let offset = 0; offset < file.size; offset += block) {
        status(`Indexing KBTM… ${Math.floor(100 * offset / file.size)}%`);
        const content = await readBlock(file.slice(offset, offset + block));
        const final = offset + block >= file.size;
        const result = await telemetry({operation: "archive", token, offset, final, content, window: true});
        token = result.token;
        if (final) {
          tcp = {token, live: false};
          showTCP(result);
        }
      }
    }
    $("tcp-stop").textContent = file ? "Close replay" : "Disconnect";
    $("tcp-stop").disabled = false;
  } catch (error) {
    if (token && !tcp) telemetry({operation: "disconnect", token}).catch(() => {});
    await releaseTCP();
    throw error;
  }
}
$("tcp-connect").disabled = $("tcp-host").disabled = BATTLE_OFFLINE;
if (BATTLE_OFFLINE) $("tcp-status").textContent = "Offline mode · local playback only";
$("tcp-connect").onclick = () => action(() => startTCP());
$("tcp-stop").onclick = () => action(() => openLog(""));
$("tcp-file").onchange = () => {
  const file = $("tcp-file").files[0];
  $("tcp-file").value = "";
  if (file) action(() => startTCP(file));
};
window.addEventListener("pagehide", () => {
  if (tcp) fetch("/api/battle/telemetry", {
    method: "POST", keepalive: true,
    headers: {"X-Workbench-Token": BATTLE_TOKEN, "Content-Type": "application/json"},
    body: JSON.stringify({operation: "disconnect", token: tcp.token}),
  }).catch(() => {});
});
async function seek(time = null, start = 0, resume = false) {
  if (!identity && (!tcp || tcp.live)) return;
  loading = true;
  const request = ++seekGeneration;
  const current = generation;
  cameraState = null;
  try {
    if (tcp) {
      const data = await telemetry({operation: "seek", token: tcp.token, window: true,
        ...(time == null ? {index: start} : {time_us: Math.round(time)})});
      if (tcp && current === generation && request === seekGeneration) {
        showTCP(data);
        if (resume && playing) {
          playTime = Math.max(currentRow.time_us, time);
          playOrigin = performance.now();
        }
      }
      return;
    }
    const result = await api(query(start, time, "records"));
    if (current !== generation || request !== seekGeneration) return;
    records = result.records;
    pageStart = result.start;
    renderSample(records[0]);
    if (resume && playing) {
      playOrigin = performance.now();
      playTime = time == null ? records[0]?.time_us || 0 : Math.max(records[0]?.time_us || 0, time);
    }
  } catch (error) {
    if (current === generation && request === seekGeneration) {
      pause();
      status(error.message, true);
    }
  } finally {
    if (request === seekGeneration) loading = false;
  }
}
async function openLog(id) {
  pause();
  await releaseTCP();
  generation++;
  eventGeneration++;
  eventLoading = false;
  eventButtons = [];
  focusedEvent = null;
  seekGeneration++;
  loading = false;
  identity = id;
  eventStart = 0;
  $("events-follow").checked = true;
  records = [];
  summary = null;
  globalCounters = [];
  currentRow = null;
  $("raw-search").value = "";
  $("field-state").textContent = "";
  if (heldRow) $("hold-raw").click();
  hiddenFighters.clear();
  fighterChoices.clear();
  $("stage-art").value = "";
  $("fighter-filters").replaceChildren();
  $("sample-quality").textContent = "";
  $("jump-time").value = "";
  for (const control of [
    "play",
    "back-five",
    "ahead-five",
    "next",
    "previous",
    "seek",
    "first",
    "last",
    "jump",
    "jump-time",
    "export-raw",
    "export-json",
  ])
    $(control).disabled = true;
  selected = 0;
  eventTotal = 0;
  dashboard.reset();
  $("seek").value = $("seek").max = 0;
  $("sample-stats").textContent = "No sample";
  $("match-result").classList.remove("confirmed");
  $("match-result").textContent = "Load a recording to view the match outcome.";
  $("warning-count").textContent = "0";
  menuPlayback.refresh();
  $("summary").textContent = "No recording loaded";
  $("events").replaceChildren();
  resetSlots();
  renderFighterDetails({fighters:[]});
  $("arena").replaceChildren();
  $("warnings").replaceChildren();
  $("raw").textContent = "No sample";
  $("sample-checksum").textContent = "";
  $("controller").textContent = "No sample";
  $("queries").textContent = "No sample";
  $("capture-coverage").textContent = "No sample";
  $("losses").textContent = "No sample";
  $("event-page").textContent = "0 events";
  $("events-current").disabled = $("events-back").disabled = $("events-next").disabled = true;
  $("view-title").textContent = "Playback";
  $("view-title").removeAttribute("data-live");
  $("clock").textContent = "0.000s";
  if (!id) {
    status("Choose a recording.");
    return;
  }
  const current = generation;
  try {
    const result = await api(query());
    if (current !== generation) return;
    summary = result.summary;
    globalCounters = summary.quality?.global_counter_by_record?.split(",") ?? [];
    const opened = archiveRows.find(row => row.id === id);
    if (opened && summary.participants) {
      opened.roster = summary.participants.map(p => p.name).filter(Boolean).join(" / ");
      opened.stage = summary.stage;
      describeLog($("archive-detail"), opened);
    }
    records = result.records;
    pageStart = 0;
    overview();
    renderEvents(result);
    renderSample(records[0]);
    status(`Loaded ${summary.count.toLocaleString()} samples · ${seconds(summary.duration_us)}`);
  } catch (error) {
    if (current === generation) {
      identity = "";
      status(error.message, true);
    }
  }
}
let archiveRows = [], archiveKey = "";
function matchInfo(name) {
  const date = /^battle_(\d{4}-\d\d-\d\d)_(\d\d)-(\d\d)-(\d\d)(\.\d+)?_UTC/.exec(name);
  const match = /_match-(\d+)_stage-(unknown|\d+)_(\d+)m(\d+)s_(buffer-full|ended|interrupted|shutdown|gap|unfinished)/.exec(name);
  const timestamp = date && Date.parse(date[1]+"T"+date[2]+":"+date[3]+":"+date[4]+(date[5] || "")+"Z");
  return {
    name, date: timestamp || 0, generation: match?.[1],
    stage: match && match[2] !== "unknown" ? Number(match[2]) : null,
    duration_us: match ? (Number(match[3])*60 + Number(match[4]))*1e6 : null,
    finish: match?.[5],
  };
}
function sourceLabel(target) {
  if (!target || target === "local") return "Local";
  return target.replace(/^switch(\d+)$/, "Switch $1");
}
function stageLabel(id) {
  return id == null ? "" : "Stage " + id + " · " + BattleCanvas.stageInfo(id).name;
}
function logDuration(us) {
  if (us == null) return "";
  const s = Math.floor(us / 1e6);
  return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
}
function logDate(ms) {
  return ms ? new Date(ms).toISOString().slice(0,16).replace("T"," ") : "";
}
function archiveRow(log) {
  const name = log.sources?.[0]?.name || "";
  const info = matchInfo(name);
  const recorded = info.date || log.sources?.map(source => matchInfo(source.name).date).find(Boolean);
  return {...info, ...log, date: recorded || (log.saved_at || 0) * 1000, importedDate: !recorded,
          roster: (log.fighters || []).join(" / ")};
}
function logLabel(row) {
  const stamp = logDate(row.date);
  const source = row.sources?.[0];
  return [stamp && stamp.slice(5), source?.part && `Part ${source.part}/${source.parts}`, logDuration(row.duration_us),
          row.roster || (row.stage != null ? "Stage " + row.stage : ""),
          row.generation ? "#" + row.generation : row.name || row.id?.slice(0,8)].filter(Boolean).join(" · ");
}
function describeLog(parent, row) {
  parent.replaceChildren();
  if (!row) return;
  node("strong", row.roster || row.name || row.id.slice(0,12), parent);
  node("span", [logDate(row.date) && (row.importedDate ? "Archived " : "") + logDate(row.date) + " UTC", logDuration(row.duration_us),
    row.finish, row.generation && "Match " + row.generation, stageLabel(row.stage),
    row.bytes && (row.bytes / 1048576).toFixed(2) + " MiB"].filter(Boolean).join(" · "), parent);
  for (const source of row.sources || [])
    node("span", sourceLabel(source.target) + " · " + source.name, parent);
  if (row.id) node("span", "ID " + row.id.slice(0,12) + (row.has_report ? " · Quality report" : ""), parent);
}
function filterLogs(rows, prefix) {
  const search = $(prefix+"-search").value.toLowerCase().trim().split(/\s+/);
  const order = $(prefix+"-sort").value;
  return rows.filter(row => {
    const text = [row.name, row.id, row.roster, row.finish, logDate(row.date), stageLabel(row.stage),
      "match " + row.generation, ...(row.sources || []).map(s => s.name)].join(" ").toLowerCase();
    return search.every(word => text.includes(word));
  }).sort((a,b) => {
    const diff = order === "duration" ? b.duration_us - a.duration_us :
      order === "size" ? b.bytes - a.bytes :
      order === "saved" ? b.saved_at - a.saved_at :
      order === "fighters" ? a.roster.localeCompare(b.roster) :
      order === "stage" ? (a.stage ?? Infinity) - (b.stage ?? Infinity) :
      order === "old" ? a.date - b.date : b.date - a.date;
    return diff || b.date - a.date || b.name.localeCompare(a.name, undefined, {numeric:true});
  });
}
function renderArchive(selectedId = identity) {
  const archive = $("library"), source = $("archive-source").value;
  const rows = filterLogs(archiveRows.filter(row => !source ||
    (row.sources?.length ? row.sources.some(s => (s.target || "local") === source) : source === "local")), "archive");
  const scroll = archive.scrollTop;
  const options = document.createDocumentFragment();
  options.append(new Option("Choose a recording", ""));
  for (const row of rows) options.append(new Option(logLabel(row), row.id));
  if (selectedId && !rows.some(row => row.id === selectedId))
    options.append(new Option("Loaded recording · " + selectedId.slice(0,12), selectedId));
  archive.replaceChildren(options);
  archive.value = selectedId;
  archive.scrollTop = scroll;
  $("archive-count").textContent = rows.length + " of " + archiveRows.length + " recordings · UTC";
  describeLog($("archive-detail"), archiveRows.find(row => row.id === selectedId));
}
async function library(chosen = null) {
  const request = ++libraryGeneration;
  const result = await api("/api/battle/library");
  if (request !== libraryGeneration) return;
  const key = JSON.stringify(result.logs);
  if (archiveKey === key && chosen === null) return;
  archiveKey = key;
  archiveRows = result.logs.map(archiveRow);
  const filter = $("archive-source"), selected = filter.value;
  const targets = new Set(["local"]);
  for (const row of archiveRows)
    for (const source of row.sources || []) targets.add(source.target || "local");
  filter.replaceChildren(new Option("All sources", ""));
  for (const target of targets) filter.add(new Option(sourceLabel(target), target));
  if (targets.has(selected)) filter.value = selected;
  renderArchive(chosen ?? identity);
}
$("archive-search").oninput = $("archive-sort").onchange = $("archive-source").onchange = () => renderArchive();
async function action(callback) {
  if (busy) return;
  busy = true;
  pause();
  const controls = [
    "archive-source", "archive-search", "archive-sort", "refresh",
    "export-raw",
    "export-json",
  ];
  updateSources();
  controls.forEach((id) => ($(id).disabled = true));
  try {
    await callback();
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    controls.forEach((id) => ($(id).disabled = false));
    updateSources();
    $("export-raw").disabled = $("export-json").disabled =
      !identity || !summary;
  }
}
function readBlock(blob) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Unable to read file"));
    reader.onload = () => resolve(String(reader.result).split(",")[1]);
    reader.readAsDataURL(blob);
  });
}
$("import").onchange = () =>
  action(async () => {
    const files = Array.from($("import").files);
    $("import").value = "";
    if (!files.length) return;
    const file = files[0];
    if (files.length !== 1 || (file.name && !file.name.toLowerCase().endsWith(".bin")))
      throw new Error("Choose one battle .bin; quality is embedded in the recording.");
    const blockSize = 24 * 1024 * 1024;
    if (file.size > 4 * 1024 ** 3 || file.size < 256)
      throw new Error("Choose a battle .bin between 256 bytes and 4 GiB");
    const operation = file.size > blockSize ? "import-block" : "import";
    let result;
    for (let offset = 0; offset < file.size; offset += blockSize) {
      const final = offset + blockSize >= file.size;
      status(final ? "Validating local game log…" : `Importing match… ${Math.floor(100 * offset / file.size)}%`);
      const content = await readBlock(file.slice(offset, offset + blockSize));
      result = await api("/api/battle", { operation, name: file.name, content, offset, final, upload: result?.upload });
    }
    await openLog(result.id);
    await library(result.id);
  });
$("refresh").onclick = () => action(() => library());
$("library").onchange = () => {
  describeLog($("archive-detail"), archiveRows.find(row => row.id === $("library").value));
  action(() => openLog($("library").value));
};
$("sources-toggle").onclick = () => {
  const sources = $("sources");
  sources.hidden = !sources.hidden;
  $("sources-toggle").setAttribute("aria-expanded", String(!sources.hidden));
};
for (const link of document.querySelectorAll("nav a")) link.onclick = () => {
  const target = $(link.hash.slice(1));
  if (target.tagName === "DETAILS") target.open = true;
};
for (const [id, delta] of [["back-five", -5000000], ["ahead-five", 5000000]]) {
  $(id).onclick = () => {
    const time = Math.max(0, Math.min(summary.duration_us, currentRow.time_us + delta));
    seek(time, 0, playing);
  };
}
$("seek").oninput = () => {
  if (playing) pause();
  $("clock").textContent = `${seconds(Number($("seek").value))} / ${seconds(summary.duration_us)}`;
};
$("seek").onchange = () => {
  pause();
  seek(Number($("seek").value));
};
$("previous").onclick = () => {
  pause();
  seek(null, Math.max(0, selected - 1));
};
$("next").onclick = () => {
  pause();
  seek(null, Math.min(summary.count - 1, selected + 1));
};
$("play").onclick = () => {
  if (playing) {
    pause();
    return;
  }
  if (!records.length) return;
  if (selected >= summary.count - 1) {
    const current = generation;
    seek(null, 0).then(() => {
      if (current === generation && summary && selected < summary.count - 1)
        $("play").click();
    });
    return;
  }
  playing = true;
  playOrigin = performance.now();
  playTime = records[selected - pageStart]?.time_us || 0;
  $("play").textContent = "Pause";
};
$("speed").onchange = () => {
  if (!playing || loading) return;
  playTime = visualTime ?? playTime;
  playOrigin = performance.now();
};
$("first").onclick = () => {
  pause();
  seek(null, 0);
};
$("last").onclick = () => {
  pause();
  seek(null, summary.count - 1);
};
$("jump").onclick = () => {
  const value = Number($("jump-time").value);
  if (
    $("jump-time").value === "" ||
    !Number.isFinite(value) ||
    value < 0 ||
    value > summary.duration_us / 1e6
  ) {
    status("Enter a time within the recording duration.", true);
    return;
  }
  pause();
  seek(value * 1e6);
};
for (const id of [
  "show-fighters",
  "show-objects",
  "show-surfaces",
  "show-labels",
  "show-portraits",
  "stage-art",
  "show-effects",
  "show-geometry",
  "show-joints",
  "show-trails",
  "smooth-playback",
  "show-overlay",
  "show-backdrop",
])
  if ($(id)) $(id).onchange = () => {
    cameraState = null;
    repaintArena();
  };
document.addEventListener("keydown", (event) => {
  if (
    tcp?.live ||
    !summary ||
    !summary.count ||
    busy ||
    event.altKey ||
    event.ctrlKey ||
    event.metaKey ||
    event.target.isContentEditable ||
    event.target.closest?.("summary, [tabindex=\"0\"]") ||
    /INPUT|SELECT|TEXTAREA|BUTTON/.test(event.target.tagName)
  )
    return;
  const actions = {
    " ": "play",
    ArrowLeft: event.shiftKey ? "back-five" : "previous",
    ArrowRight: event.shiftKey ? "ahead-five" : "next",
    Home: "first",
    End: "last",
  };
  const id = actions[event.key];
  if (!id) return;
  event.preventDefault();
  if (!$(id).disabled) $(id).click();
});
// Fetch the next KBTM window before reaching its edge. A manual seek supersedes it.
async function preloadReplay(source) {
  const last = source.window.at(-1);
  const request = seekGeneration;
  source.preloading = true;
  try {
    const data = await telemetry({operation:"seek", token:source.token, index:last.index + 1, window:true});
    if (source !== tcp || request !== seekGeneration || source.window.at(-1) !== last) return;
    const {neighbors = [], ...head} = data;
    const extra = [head, ...neighbors].filter(s => s.index > last.index).sort((a,b) => a.index - b.index);
    if (!extra.length || extra.some((s, i) => s.index !== last.index + 1 + i)) {
      source.failedWindow = last;
      return;
    }
    const trim = Math.max(0, selected - pageStart - 12);
    source.window = source.window.slice(trim).concat(extra);
    records = records.slice(trim).concat(extra.map(telemetryRow));
    pageStart = records[0].index;
  } catch {
    // The normal seek at the boundary reports errors and keeps the last sample visible.
    if (source === tcp && request === seekGeneration) source.failedWindow = last;
  } finally {
    source.preloading = false;
  }
}
function tick(now) {
  if (tcp?.live && tcp.clock != null && records.length) drawLive(now);
  if (playing && !loading && records.length) {
    const time = Math.min(
      summary.duration_us,
      playTime + (now - playOrigin) * 1000 * Number($("speed").value),
    );
    const beyondPage = tcp ? tcp.window.at(-1).next_us != null && time >= tcp.window.at(-1).next_us :
      time > records.at(-1).time_us && records.at(-1).index < summary.count - 1;
    if (beyondPage)
      seek(time, 0, true);
    else {
      let low = 0,
        high = records.length;
      while (low < high) {
        const mid = (low + high) >> 1;
        if (records[mid].time_us <= time) low = mid + 1;
        else high = mid;
      }
      const row = records[Math.max(0, low - 1)];
      if (row.index !== selected) {
        if (tcp) showTCP(tcp.window[row.index - pageStart], true);
        else renderSample(row);
      }
      renderArena(row, time, records[low]);
      if (tcp && !tcp.preloading && tcp.failedWindow !== tcp.window.at(-1) && tcp.window.at(-1).next_us != null &&
          tcp.window.at(-1).index - selected <= 7) preloadReplay(tcp);
      if (time >= summary.duration_us) pause();
    }
  }
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);
async function events(offset, around = false) {
  const current = ++eventGeneration;
  eventLoading = true;
  const log = identity;
  try {
    if (tcp) {
      if (tcp.live) return;
      const start = around ? Math.floor(selected / 25) * 25 : offset;
      const result = await telemetry({operation: "events", token: tcp.token, start});
      if (current !== eventGeneration) return;
      if ($("events-follow").checked && Math.floor(selected / 25) * 25 !== start)
        return events(0, true);
      renderEvents(result);
      return;
    }
    const params = new URLSearchParams(query(selected, null, "events").split("?")[1]);
    params.set("event_start", String(offset));
    if (around) params.set("event_index", String(selected));
    const result = await api("/api/battle/log?" + params);
    if (current === eventGeneration && log === identity) {
      $("events").scrollTop = 0;
      renderEvents(result);
      if (around) {
        const currentButton = focusedEvent ||
          eventButtons.find((button) => Number(button.dataset.index) >= selected);
        if (currentButton) revealEvent(currentButton);
      }
    }
  } catch (error) {
    if (current === eventGeneration && log === identity)
      status(error.message, true);
  } finally {
    if (current === eventGeneration) eventLoading = false;
  }
}
$("event-type").onchange = () => {
  if (identity) events(0);
};
$("events-current").onclick = () => events(0, true);
function pageEvents(offset) {
  $("events-follow").checked = false;
  events(offset);
}
$("events-follow").onchange = () => {
  if ((identity || (tcp && !tcp.live)) && $("events-follow").checked) events(0, true);
  else highlightEvent();
};
$("events-back").onclick = () => pageEvents(Math.max(0, eventStart - (tcp ? 25 : 100)));
$("events-next").onclick = () => pageEvents(eventStart + (tcp ? 25 : 100));
function save(blob, name) {
  const url = URL.createObjectURL(blob),
    link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
function exportName(id, extension) {
  const row = archiveRows.find(item => item.id === id);
  const name = row?.name?.replace(/\.bin$/i, "").replace(/-[0-9a-f]{12}$/, "").slice(0, 140) ||
    (row?.generation ? "battle_match-" + row.generation : "battle");
  const part = row?.sources?.[0]?.part;
  return name + (part ? "_part-" + String(part).padStart(4, "0") + "_" : "-") + id.slice(0, 12) + "." + extension;
}
$("export-raw").onclick = () =>
  action(async () => {
    const response = await fetch("/api/battle/raw?id=" + identity, {
      headers: { "X-Workbench-Token": BATTLE_TOKEN },
    });
    if (!response.ok) throw new Error("Original recording unavailable");
    save(await response.blob(), exportName(identity, "bin"));
  });
$("export-json").onclick = () =>
  action(async () => {
    status("Exporting complete analysis…");
    const log = identity, snapshot = summary;
    // Serialize one page at a time to avoid retaining every decoded object.
    const parts = ['{"id":', JSON.stringify(log), ',"summary":', JSON.stringify(snapshot)];
    for (const [part, count, pageSize, cursor] of [
      ["records", snapshot.count, 250, "start"],
      ["events", snapshot.event_count, 100, "event_start"],
    ]) {
      parts.push(',"' + part + '":[');
      for (let start = 0; start < count; start += pageSize) {
        const params = new URLSearchParams({ id: log, part, [cursor]: String(start) });
        if (part === "events") params.set("event_type", "all");
        const page = (await api("/api/battle/log?" + params))[part];
        if (page.length !== Math.min(pageSize, count - start))
          throw new Error("Incomplete " + part + " page. Refresh the recording before exporting.");
        if (start) parts.push(",");
        parts.push(JSON.stringify(page).slice(1, -1));
      }
      parts.push("]");
    }
    parts.push("}");
    save(new Blob(parts, { type: "application/json" }), exportName(log, "json"));
    status("Complete analysis JSON exported.");
  });
const dashboard = createBattleDashboard();
const menuPlayback = createMenuPlayback();
renderFighterDetails({fighters:[]});
loadAssets();
library().catch((error) => status(error.message, true));
setInterval(() => {
  if (!busy && !loading && !document.hidden) library().catch(() => {});
}, 30000);
