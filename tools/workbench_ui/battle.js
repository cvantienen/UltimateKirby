"use strict";
const $ = (id) => document.getElementById(id);
const colors = [
  "#88bfff",
  "#ff9ab6",
  "#9be0b2",
  "#ffd18a",
  "#c6a5ff",
  "#7ad9da",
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
    !/^(portraits\/(full|small)|stages)\/[A-Za-z0-9_.-]+\.png$/.test(path)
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
        $("stage-art").add(new Option(stage.name, url));
        stageAssets.set(stageKey(stage.name), url);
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
  if (follow && playing && !eventLoading && summary && closest &&
      selected > Number(eventButtons.at(-1).dataset.index) &&
      eventStart + eventButtons.length < eventTotal)
    events(0, true);
}
function revealEvent(button) {
  const list = $("events");
  const outer = list.getBoundingClientRect();
  const row = button.getBoundingClientRect();
  if (row.top < outer.top) list.scrollTop -= outer.top - row.top;
  else if (row.bottom > outer.bottom) list.scrollTop += row.bottom - outer.bottom;
}
function clearArena() {
  const canvas = $("arena");
  const ratio = Math.min(3, window.devicePixelRatio || 1);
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
    ctx.fillText(text, a.x, a.y); ctx.restore(); return;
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
function drawScene(ctx, row) {
  const {scene, menu} = row;
  ctx.save();
  ctx.textAlign = "center";
  if (row.noFrame) {
    ctx.fillStyle = "#19283e";
    ctx.fillRect(60, 64, 680, 320);
    ctx.fillStyle = "#91c6ff";
    ctx.font = "bold 14px system-ui";
    ctx.fillText("OBSERVED SCENE", 400, 100);
    ctx.fillStyle = "#eff6ff";
    ctx.font = "bold 28px system-ui";
    ctx.fillText(scene?.phase ?? "Scene unknown", 400, 146);
    ctx.font = "16px system-ui";
    ctx.fillText(`Training: ${scene?.training ?? "unknown"}   ·   Initialized: ${scene?.initialized ?? "unknown"}`, 400, 182);
    ctx.fillText(`Mode: ${scene?.mode ?? "unknown"}   ·   Melee: ${scene?.melee ?? "unknown"}`, 400, 210);
    ctx.fillText("No fighter observations · stock menu page unknown", 400, 246);
  }
  if (layerEnabled("show-overlay") && (row.noFrame || menu?.visible)) {
    const top = row.noFrame ? 276 : 34;
    ctx.fillStyle = "#0b1528ed";
    ctx.fillRect(150, top, 500, 64);
    ctx.fillStyle = "#95e5db";
    ctx.font = "bold 16px system-ui";
    ctx.fillText(`Kirby Assist overlay · ${!menu ? "unknown" : menu.visible ? menu.page ?? "unknown page" : "hidden"}`, 400, top + 25);
    ctx.fillStyle = "#cedeef";
    ctx.font = "14px system-ui";
    ctx.fillText(menu?.visible ? `Fighter kind: ${menu.fighter_kind ?? "unknown"} · selection unknown` : "No visible page reported", 400, top + 48);
  }
  ctx.restore();
}
function renderArena(row, time = row.time_us, next = null) {
  visualTime = time; visualNext = next;
  const ctx = clearArena();
  if (row.noFrame) return drawScene(ctx, row);
  const visible = row.fighters.filter((f) => !hiddenFighters.has(f.id));
  const fighters = $("show-fighters").checked ? visible.filter(observedPosition) : [];
  const objects = $("show-objects").checked ? (row.objects || []).filter((o) =>
    Array.isArray(o.position) && finite(o.position[0]) && finite(o.position[1])) : [];
  const contacts = visible.flatMap(f=>f.surfaces || []).filter(s=>Array.isArray(s.position) && finite(s.position[0]) && finite(s.position[1]));
  const surfaces = $("show-surfaces").checked ? contacts : [];
  const smooth = (playing || tcp?.live) && layerEnabled("smooth-playback") && continuousSamples(row, next);
  const amount = smooth ? Math.max(0, Math.min(1, (time - row.time_us) / (next.time_us - row.time_us))) : 0;
  const sampleOffset = records.findIndex(sample => sample.index === row.index);
  const positions = new Map();
  const animated = new Map();
  const traces = new Map();
  for (const f of fighters) {
    const following = smooth && next.fighters.find((item) => item.id === f.id);
    const visual = continuousFighter(f, following) ? BattleCanvas.visualFighter(f, following, amount, time * 60 / 1e6) : f;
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
  const cameraPoints = [...bounds.map(f=>({...f,height:BattleCanvas.fighterMetrics(f).height})),
    ...objects.map(o=>({x:o.position[0],y:o.position[1]})),
    ...(smooth && $("show-objects").checked ? (next.objects || []).filter(BattleObjects.position).map(o=>({x:o.position[0],y:o.position[1]})) : [])];
  const {x, y, scale: worldScale} = BattleCanvas.camera(cameraPoints, stage);
  const decorative = layerEnabled("show-backdrop");
  const backdrop = decorative && cachedImage(recordedStageArt(row));
  BattleCanvas.drawStage(ctx, stage, backdrop, x, y, decorative);
  if (stage.form === "normal" && !/Battlefield|Final Destination|Training|ShamFight/.test(stage.name)) {
    const floors = surfaces.filter(s=>s.side === "down").sort((a,b)=>a.position[0]-b.position[0]);
    for(let i=1;i<floors.length;i++) {
      const a=floors[i-1].position,b=floors[i].position;
      if(b[0]-a[0] >= 10 && b[0]-a[0] <= 220 && Math.abs(b[1]-a[1])<1) {
        paint("line",{x1:x(a[0]),y1:y(a[1]),x2:x(b[0]),y2:y(b[1]),stroke:"#d5c4a0","stroke-width":8,opacity:0.65,"data-cue":"inferred-contact-span"});
      }
    }
  }
  if ($("show-surfaces").checked) paint("line", {x1: 30, y1: y(0), x2: 770, y2: y(0), stroke: "#67758c", "stroke-dasharray": "5 5"});
  paint("text", {x: 36, y: 24, fill: "#d5deec", "font-size": 12},
    `${stage.name} · ${stage.form} · proportional world XY · illustrative stage`);
  paint("text", {x: 36, y: 438, fill: "#c1ccdc", "font-size": 11},
    "Art / combat cues are illustrative · not confirmed animation, geometry or collision");
  for (const s of surfaces) {
    paint("circle", {cx: x(s.position[0]), cy: y(s.position[1]), r: 4, fill: "#9be0b2"});
    if (Array.isArray(s.normal) && finite(s.normal[0]) && finite(s.normal[1]))
      paint("line", {x1: x(s.position[0]), y1: y(s.position[1]),
        x2: x(s.position[0] + s.normal[0] * 10), y2: y(s.position[1] + s.normal[1] * 10), stroke: "#9be0b2"});
  }
  for (const o of objects) {
    const following = smooth && (next.objects || []).find(item => item.id === o.id);
    const visual = following ? BattleObjects.interpolate(o,following,amount) : o;
    BattleObjects.draw(ctx,visual,x,y,$("show-labels").checked,paint);
  }
  if (layerEnabled("show-effects")) renderRecordedGeometry(row, x, y);
  for (const f of fighters) {
    const color = colors[Number.isInteger(f.slot) && f.slot >= 0 ? f.slot % colors.length : 0];
    const position = positions.get(f.id), px = x(position.x), py = y(position.y);
    const height = BattleCanvas.fighterMetrics(f).height * worldScale;
    const centerY = py - height * 0.5;
    const trace = traces.get(f.id);
    if (trace.length > 1)
      paint("polyline", {points: trace.map((point) => `${x(point.x)},${y(point.y)}`).join(" "),
        fill: "none", stroke: color, "stroke-width": 3, opacity: 0.4, "stroke-linecap": "round",
        "data-cue": "observed-trail"});
    if (layerEnabled("show-effects")) {
      BattleEffects.draw({f,px,py,height,centerY,color,row,time,records,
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
      paint("text", {x: px + 18, y: py - 30, fill: color, "font-size": 13, "font-weight": 700},
        `${f.name} · ${finite(f.damage) ? scalarText(f.damage, 1) + "%" : "damage unknown"}`);
      paint("text", {x: px + 18, y: py - 15, fill: "#d5deec", "font-size": 10},
        `${f.status_name ?? "Status unknown"} · motion f${scalarText(f.frame, 1)} · stocks ${f.stocks ?? "unknown"}`);
    }
    if (finite(f.facing) && f.facing !== 0)
      paint("line", {x1: px, y1: py, x2: px + Math.sign(f.facing) * 20, y2: py, stroke: color, "stroke-width": 3});
  }
  if ($("show-labels").checked && $("show-fighters").checked) visible.slice(0, 8).forEach((f, index) => {
    const width = Math.min(170, 760 / Math.max(1, visible.length)), hx = 20 + index * width;
    const color = colors[(f.slot >= 0 ? f.slot : index) % colors.length];
    paint("rect", {x: hx, y: 385, width: width - 5, height: 35, fill: "#101827", opacity: 0.85});
    const portrait = $("show-portraits").checked && cachedImage(portraitAssets.get(f.kind));
    if (portrait) { ctx.save(); ctx.beginPath(); ctx.rect(hx,385,32,35); ctx.clip(); ctx.drawImage(portrait,hx,385,32,35); ctx.restore(); }
    paint("text", {x: hx + 36, y: 398, fill: color, "font-size": 10}, f.name);
    paint("text", {x: hx + 36, y: 415, fill: "#fff1dd", "font-size": 16, "font-weight": 700},
      `${observedPosition(f) && finite(f.damage) ? f.damage.toFixed(1) + "%" : "?"} · ${f.stocks ?? "?"}`);
  });
  if (row.menu?.visible) drawScene(ctx, row);
}
function renderRecordedGeometry(row, x, y) {
  const details = (row.geometry || []).filter((d) => d.availability === "available" && d.values &&
    !hiddenFighters.has(d.object));
  let localIndex = 0;
  for (const detail of details) {
    const v = detail.values;
    if (detail.kind === "joint" && detail.coordinate_space === "world" &&
        Array.isArray(v.position) && v.position.every(finite)) {
      paint("circle", {cx: x(v.position[0]), cy: y(v.position[1]), r: 3, fill: "#b8e9ff"});
    }
    if (!["attack", "hurtbox"].includes(detail.kind) || !Array.isArray(v.start) ||
        !Array.isArray(v.end) || v.start.length < 3 || v.end.length < 3 ||
        !v.start.every(finite) || !v.end.every(finite) || !finite(v.radius) || v.radius < 0) continue;
    let sx, sy, ex, ey, width;
    if (detail.coordinate_space === "world") {
      sx = x(v.start[0]); sy = y(v.start[1]); ex = x(v.end[0]); ey = y(v.end[1]);
      width = 2 * v.radius * Math.abs(x(1) - x(0));
    } else if (detail.coordinate_space === "local") {
      // Local endpoints need a full bone transform; independent joint positions are insufficient.
      const column = localIndex % 4, line = Math.floor(localIndex / 4);
      const originX = 90 + column * 190, originY = 65 + line * 65;
      const extent = Math.max(1, ...v.start.map(Math.abs), ...v.end.map(Math.abs)) + v.radius;
      const scale = 20 / extent;
      sx = originX + v.start[2] * scale; sy = originY - v.start[1] * scale;
      ex = originX + v.end[2] * scale; ey = originY - v.end[1] * scale;
      width = 2 * v.radius * scale;
      paint("text", {x: originX-70, y: originY+30, fill: "#ffd18a", "font-size": 9},
        `Local ${detail.kind} · ${detail.object} · not world aligned`);
      localIndex++;
    } else continue;
    paint("line", {x1:sx, y1:sy, x2:ex, y2:ey, stroke:detail.kind === "attack" ? "#ff694e" : "#77dbaf",
      "stroke-width": Math.max(1, width), opacity:0.35});
  }
}
function displayValue(value) {
  if (value == null) return "unavailable";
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
}
function renderControllers(row) {
  const parent = $("controller");
  parent.replaceChildren();
  for (const controller of row.controllers || []) {
    const card = node("div", "", parent);
    node("strong", `Controller ${displayValue(controller.index)} · ${readProvenance(controller)} · verified-current ${displayValue(controller.verified_current)}`, card);
    renderControllerChannel(card, "Physical", controller.physical);
    renderControllerChannel(card, "Mapped", controller.mapped);
    if (controller.provenance !== "local_mapper_packet" && controller.mapped_time_us != null)
      node("p", `Post-map timestamp ${displayValue(controller.mapped_time_us)} µs`, card);
    node("p", controller.provenance === "local_mapper_packet"
      ? `Local mapper packet · fighter/sample association unknown · physical timestamp ${displayValue(controller.time_us)} µs · post-map timestamp ${displayValue(controller.mapped_time_us)} µs. Latest-slot capture may omit polls; not remote/CPU physical input.`
      : "Verified-current refers to capture provenance, not inferred input timing. Mapped triggers are unavailable, not zero.", card);
  }
  if (row.input) {
    node("p", `Controller ${row.input.controller} · local fighter ID ${row.local ?? "unknown"}`, parent);
    renderControllerChannel(parent, "Physical", row.input.physical);
    renderControllerChannel(parent, "Mapped", row.input.mapped);
  } else if (!(row.controllers || []).length)
    node("p", "Controller inputs not recorded in this sample.", parent);
}
function renderQueries(row) {
  const parent = $("queries");
  parent.replaceChildren();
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
      node("td", `Typed value (${displayValue(query.value_type)}): ${displayValue(query.value)}`, tr).className = "query-value";
      const provenance = node("td", "", tr);
      node("p", readProvenance(query), provenance);
      if (query.provenance === "attack_command")
        node("p", "ATTACK script call. Contact and target are unconfirmed.", provenance);
      if (query.provenance === "game_consumed_input")
        node("p", "Game-consumed input. Physical origin is unverified.", provenance);
      if (query.enabled_terms)
        node("p", "Enabled in this mask · " + (query.enabled_terms.join(", ") || "none"), provenance);
      if (query.query >= 89) {
        for (const [name, value] of Object.entries(query.arguments ?? {}))
          node("p", name + " · " + displayValue(value), provenance);
      }
      node("p", `raw value bits ${displayValue(query.raw_value)}`, provenance);
      node("p", `Raw argument bits (u64, no inferred semantics): ${displayValue(query.args)}`, provenance);
    }
  }
  if (!(row.queries || []).length)
    node("p", "No available queries recorded in this sample; absence is not a zero or false result.", parent);
  for (const detail of row.geometry || []) {
    const card = node("div", "", parent);
    node("strong", `${displayValue(detail.kind)} ${detail.coordinate_space === 'not_geometry' ? 'indexed observation' : 'geometry'} · ${displayValue(detail.availability)} · ${detail.coordinate_space === 'not_geometry' ? 'not geometry' : `${displayValue(detail.coordinate_space)} coordinates`}`, card);
    node("p", readProvenance(detail), card);
    node("p", `Source ${displayValue(detail.source)} · argument bits ${displayValue(detail.args)}`, card);
    node("p", detail.values == null ? "Native detail unavailable; not a zero result." : JSON.stringify(detail.values), card);
  }
  if (row.geometry_coverage) {
    const coverage = row.geometry_coverage;
    node("p", `Geometry: ${displayValue(coverage.scope)} · dropped ${displayValue(coverage.dropped)} · deduplicated ${displayValue(coverage.deduplicated)} · unavailable ${displayValue(coverage.unavailable)}`, parent);
    node("p", "Attack endpoints are local; joint transforms are independent observations, not inferred hitbox world positions or collision outcomes.", parent);
  }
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
  const coverage = row.capture_coverage;
  node("p", `Available queries: ${(row.queries || []).length} · controller observations: ${(row.controllers || []).length}`, parent);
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
    node("p", `Generation ${displayValue(loss.generation)} · updates ${displayValue(loss.from_update)}–${displayValue(loss.to_update)}`, card);
    node("p", `Observed time range ${displayValue(loss.from_time_us)}–${displayValue(loss.to_time_us)} µs · domain mask ${displayValue(loss.domain)}`, card);
    node("p", `Affected queries ${displayValue(loss.queries)} · controllers ${displayValue(loss.controllers)}. Counts may overlap coverage and header counters; do not add them together.`, card);
  }
  if (!(row.losses || []).length)
    node("p", "No retained loss ranges in this sample; this does not establish complete capture.", parent);
}
function renderSample(row, deferCanvas = playing) {
  currentRow = row || null;
  $("sample-stats").replaceChildren();
  if (!row) {
    $("sample-stats").textContent = "No sample";
    clearArena();
    $("fighters").replaceChildren();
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
  for (const [label, value] of [
    ["Time", seconds(row.time_us)], ["Sample", `${row.index + 1}/${summary.count}`],
    ["Stage", row.stage == null ? "unavailable" : BattleCanvas.stageInfo(row.stage).name + ` · ID ${row.stage}`],
    ["Fighters", row.fighters.length], ["Queries", (row.queries || []).length],
    ["Controllers", (row.controllers || []).length + (row.input ? 1 : 0)],
    ["Loss ranges", (row.losses || []).length], ["Missing updates", gap ?? "unavailable"],
  ]) metric($("sample-stats"), label, value);
  $("seek").value = row.time_us;
  $("clock").textContent =
    `${seconds(row.time_us)} · Sample ${row.index + 1}/${summary.count} · Update ${row.update ?? "—"} · Interval ${interval == null ? "n/a" : (interval / 1000).toFixed(2) + " ms"} · Missing updates ${gap ?? "unknown"}`;
  $("sample-checksum").textContent = row.captured_state_sha256
    ? `Captured-state SHA-256 ${row.captured_state_sha256}` : "";
  $("raw").textContent = JSON.stringify(row, null, 2);
  renderControllers(row);
  if (row.scene?.buttons != null)
    node("p", `Last native mapper buttons: 0x${row.scene.buttons.toString(16).padStart(8, "0")}`, $("controller"));
  renderQueries(row);
  renderCaptureCoverage(row);
  renderLosses(row);
  $("fighters").replaceChildren();
  for (const f of row.fighters) {
    if (fighterChoices.has(f.id)) continue;
    fighterChoices.set(f.id, f.name);
    const label = node("label", "", $("fighter-filters"));
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = true;
    input.onchange = () => {
      if (input.checked) hiddenFighters.delete(f.id);
      else hiddenFighters.add(f.id);
      repaintArena();
    };
    label.append(input, document.createTextNode(` ${f.name} · ${f.id}`));
  }
  const fighters = row.fighters;
  const objects = row.objects || [];
  const missing = (row.roster || []).filter(
    (item) => !row.fighters.some((f) => f.id === item.id),
  );
  $("sample-quality").textContent =
    `${row.fighters.length} fighters observed · ${(row.objects || []).length} attack-observed objects · ${missing.length ? "Unobserved roster IDs: " + missing.map((item) => item.id).join(", ") : "No missing roster fighters in this sample"}${Number(gap) > 0 ? " · Gap before this sample; do not infer intervening actions" : ""}`;
  if (row.is_frame === false) $("sample-quality").textContent = row.noFrame
    ? "Session event · no fighter observations" : "Session event · showing last observed frame, not a new fighter sample";
  const counter = globalCounters[row.index] ?? row.global_counter;
  if (counter != null) {
    $("sample-quality").textContent += counter === "-" ? " · Time-based capture" : " · Global counter " + counter;
  }
  $("previous").disabled = $("first").disabled = tcp?.live || selected === 0;
  $("next").disabled = $("last").disabled = tcp?.live || selected >= summary.count - 1;
  $("jump-time").max = summary.duration_us / 1e6;
  highlightEvent();
  if (!deferCanvas) renderArena(row);
  objects.forEach((o) => {
    const card = node("div", "", $("fighters"));
    card.className = "fighter";
    node("strong", `Attack-observed object ${o.id} · kind ${o.kind}`, card);
    node(
      "p",
      `Owner ${o.owner} · status ${o.status} · position ${o.position.join(", ")} · velocity ${o.velocity.join(", ")} · attacks 0x${o.active_attacks.toString(16)}`,
      card,
    );
  });
  fighters.forEach((f) => {
    const color = colors[Number.isInteger(f.slot) && f.slot >= 0 ? f.slot % colors.length : 0];
    const card = node("div", "", $("fighters"));
    card.className = "fighter";
    card.style.borderColor = color;
    node("h3", `${f.name} · slot ${f.slot} · ID ${f.id}`, card);
    const stats = node("div", "", card);
    stats.className = "fighter-stats";
    metric(stats, "Damage", f.situation === -1 || f.combat_state_available === false || !finite(f.damage) ? "unavailable" : f.damage.toFixed(1) + "%");
    metric(stats, "Stocks", f.stocks);
    metric(stats, "Status", f.status_name ?? f.status ?? "unknown");
    metric(stats, "Status frame", scalarText(f.status_frame, 2));
    if (f.situation !== -1 && f.combat_state_available !== false) {
      metric(stats, "Shield", f.shield ? f.shield.map((v) => scalarText(v, 1)).join(" / ") : "unavailable");
      metric(stats, "Position", `${scalarText(f.x, 2)}, ${scalarText(f.y, 2)}`);
      metric(stats, "Velocity", `${scalarText(f.vx, 2)}, ${scalarText(f.vy, 2)}`);
    }
    for (const surface of f.surfaces || [])
      node("p", `Surface ${surface.side} · ${surface.position.join(", ")} · normal ${surface.normal.join(", ")} · material ${surface.material}`, card);
    if (f.situation === -1 || f.combat_state_available === false) {
      node("p", "Lifecycle packet · combat data unavailable", card);
      return;
    }
    for (const [label, value] of [
      ["Motion / frame", `${f.motion ?? "unknown"} / ${scalarText(f.frame, 2)}`],
      ["Rate", f.rate], ["Facing", f.facing], ["Hitstop", f.hitstop], ["Reaction", f.reaction],
      ["Shield stun", f.shield_stun], ["Hit status", f.hit_status], ["Previous status", f.previous_status],
      ["Situation", f.situation], ["Team", f.team], ["Jumps used / max", f.jumps?.join(" / ")],
      ["Stopped / damage stop", `${displayValue(f.stopped)} / ${displayValue(f.damage_stop)}`],
      ["Captured", f.captured], ["Capture links", f.capture_links?.join(", ")],
      ["Ground mask", f.ground_contact], ["Transition mask", f.transitions],
    ]) metric(stats, label, value ?? "—");
    if (f.battle) {
      for (const [label, value] of Object.entries(f.battle))
        metric(stats, label.replaceAll("_", " "), displayValue(value));
    }

  });
  if (!row.fighters.length)
    node("p", "No fighters observed in this sample.", $("fighters"));
}
let tcp = null;
let downloadToken = null;
const telemetry = data => api("/api/battle/telemetry", data);
async function releaseTCP() {
  const source = tcp;
  tcp = null;
  if (!source) return;
  clearTimeout(source.timer);
  $("scene-status").textContent = "";
  $("record-status").textContent = "Recordings stay in the Workbench state folder under battle-logs.";
  $("event-type").nextElementSibling.hidden = false;
  $("tcp-stop").textContent = "Disconnect";
  $("speed").disabled = false;
  $("speed").dispatchEvent(new Event("choices-state"));
  $("record-download").disabled = true;
  $("tcp-status").textContent = "Disconnected";
  $("tcp-stop").disabled = true;
  const result = await telemetry({operation: "disconnect", token: source.token});
  if (!tcp && source.live) recordingControls(result, source.token);
}
function recordingControls(data, token) {
  downloadToken = !data.recording && data.filename ? token : null;
  $("record-download").disabled = !downloadToken;
  const file = data.filename ? `${data.recording ? "Recording" : "Saved"} · battle-logs/${data.filename}` : "";
  $("record-status").textContent = [data.record_error || data.error, file, data.skipped_ticks ? `Skipped ticks: ${data.skipped_ticks}` : ""].filter(Boolean).join(" · ") || "No recording yet";
}
$("record-download").onclick = () => action(async () => {
  if (!downloadToken) return;
  const response = await fetch("/api/battle/telemetry", {
    method: "POST", headers: {"X-Workbench-Token": BATTLE_TOKEN, "Content-Type": "application/json"},
    body: JSON.stringify({operation: "download", token: downloadToken}),
  });
  if (!response.ok) throw Error((await response.json()).error);
  save(await response.blob(), "game.kbtm");
});
function telemetryRow(sample) {
  const {row, scene, menu, generation, dropped, native_failures, is_frame} = sample;
  return {...(row ?? {noFrame: true, fighters: []}), scene, menu, generation, dropped, native_failures, is_frame,
    index: sample.index ?? (sample.samples != null ? sample.samples - 1 : row.index),
    time_us: sample.sample_us ?? sample.elapsed_us};
}
function bufferLive(data) {
  const incoming = data.recent.map(telemetryRow);
  const latest = incoming.at(-1);
  if (!latest) return;
  const tail = records.at(-1);
  if (tail?.index + 1 !== incoming[0].index) records = [];
  records = records.concat(incoming).slice(-20);
  const now = performance.now();
  const target = latest.time_us - 60000;
  // Keep the display clock monotonic across polls; never project past the newest packet.
  const previous = tcp.clock == null || !tail ? target : Math.min(tail.time_us, tcp.clock + (now - tcp.origin) * 1000);
  tcp.clock = Math.max(records[0].time_us, target, previous);
  tcp.origin = now;
  const boundary = records.findLastIndex((sample, i) => i > 0 && !continuousSamples(records[i-1], sample));
  if (boundary >= 0) tcp.clock = Math.max(tcp.clock, records[boundary].time_us);
}
function drawLive(now) {
  const time = Math.min(records.at(-1).time_us, tcp.clock + Math.max(0, now - tcp.origin) * 1000);
  if (time === tcp.painted) return;
  tcp.painted = time;
  const offset = records.findLastIndex(row => row.time_us <= time);
  renderArena(records[offset], time, records[offset+1]);
}
function showTCP(data, cached = false) {
  const live = tcp.live;
  $("event-type").nextElementSibling.hidden = true;
  if (live) recordingControls(data, tcp.token);
  const label = live ? data.status : "KBTM playback";
  $("tcp-status").textContent = data.error || `${label} · ${data.frames} frames${data.fps == null ? "" : ` · ${data.fps} fps · ${data.bytes} bytes`}`;
  status(data.error || label, Boolean(data.error));
  if (data.session == null) return;
  $("summary").textContent = `Session ${data.session} · Sequence ${data.sequence} · ${seconds(data.elapsed_us)} · Match ${data.generation ?? "—"} · Dropped ${data.dropped} · Native failures ${data.native_failures} · Skipped ticks ${data.skipped_ticks ?? 0}`;
  const entries = Array.from({length: 8}, (_, i) => i).filter(i => data.winner & (1 << i));
  $("match-result").textContent = data.end_generation != null
    ? `Match ${data.end_generation} ended · ${entries.length ? "Top-ranked entries (0-based): " + entries.join(", ") : "Winner unavailable"}`
    : "Waiting for match outcome";
  const scene = data.scene, menu = data.menu;
  $("scene-status").textContent = [
    `Scene: ${scene?.phase ?? "Unknown"}`, `Training: ${scene?.training ?? "unknown"}`,
    `Initialized: ${scene?.initialized ?? "unknown"}`, `Raw mode: ${scene?.mode ?? "unknown"}`,
    `Melee: ${scene?.melee ?? "unknown"}`, `Kirby Assist overlay: ${!menu ? "unknown" :
      menu.visible ? `visible · ${menu.page ?? "unknown page"} · fighter ${menu.fighter_kind ?? "unknown"}` : "hidden"}`,
  ].join(" · ");
  if (live && data.events && data.events.at(-1)?.index !== tcp.lastEvent) {
    tcp.lastEvent = data.events.at(-1)?.index;
    renderEvents({events: data.events, event_start: 0, event_total: data.events.length});
  }
  if ((live && data.samples != null && data.samples === tcp.samples) || (!data.row && !data.samples)) return;
  let row;
  if (live && data.recent?.length) {
    bufferLive(data);
    row = records.at(-1);
  } else {
    const frame = live && data.row === undefined && data.frames === tcp.after ? currentRow : data.row;
    row = telemetryRow({...data, row:frame});
    if (!cached) {
      const {neighbors = [], ...sample} = data;
      tcp.window = [sample, ...neighbors].sort((a,b) => a.index - b.index);
      records = tcp.window.map(telemetryRow);
      if (live) records = [row];
    }
  }
  const index = row.index;
  tcp.samples = data.samples;
  if (tcp.generation !== data.generation || fighterChoices.size > 64) {
    hiddenFighters.clear();
    fighterChoices.clear();
    $("fighter-filters").replaceChildren();
  }
  tcp.generation = data.generation;
  tcp.after = data.frames;
  summary = { count: data.samples ?? data.frames, duration_us: data.duration_us ?? data.elapsed_us };
  pageStart = records[0].index;
  $("seek").max = summary.duration_us;
  for (const id of ["seek", "play", "jump", "jump-time"]) $(id).disabled = live || summary.count < 2;
  renderSample(row, playing || (live && tcp.clock != null));
  if (live && tcp.clock != null) {
    tcp.painted = null;
    drawLive(performance.now());
  } else if (playing && !cached) renderArena(row);
  if (!live && data.samples && !eventLoading && (!eventButtons.length ||
      ($("events-follow").checked && (index < eventStart || index >= eventStart + eventButtons.length))))
    events(0, true);
}
async function pollTCP(source) {
  try {
    const data = await telemetry({operation: "poll", token: source.token, after: source.after, since: source.samples ?? 0});
    if (source !== tcp) return;
    showTCP(data);
    if (!["Closed", "Error"].includes(data.status))
      source.timer = setTimeout(() => pollTCP(source), document.hidden ? 1000 : 33);
  } catch (error) {
    if (source === tcp) {
      releaseTCP().catch(() => {});
      status(error.message, true);
    }
  }
}
async function startTCP(file) {
  await openLog("");
  renderArchive("");
  downloadToken = null;
  $("record-download").disabled = true;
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
  records = [];
  summary = null;
  globalCounters = [];
  currentRow = null;
  hiddenFighters.clear();
  fighterChoices.clear();
  $("stage-art").value = "";
  $("fighter-filters").replaceChildren();
  $("sample-quality").textContent = "";
  $("jump-time").value = "";
  for (const control of [
    "play",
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
  $("seek").value = $("seek").max = 0;
  $("sample-stats").textContent = "No sample";
  $("match-result").classList.remove("confirmed");
  $("match-result").textContent = "Load a recording to view the match outcome.";
  $("warning-count").textContent = "0";
  clearArena();
  $("summary").textContent = "No recording loaded";
  $("events").replaceChildren();
  $("fighters").replaceChildren();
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
    "archive-source", "archive-search", "archive-sort", "tcp-file", "tcp-connect",
    "import",
    "refresh",
    "library",
    "export-raw",
    "export-json",
  ];
  controls.forEach((id) => ($(id).disabled = true));
  try {
    await callback();
  } catch (error) {
    status(error.message, true);
  } finally {
    busy = false;
    controls.forEach((id) => ($(id).disabled = false));
    $("tcp-connect").disabled = BATTLE_OFFLINE;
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
  openLog($("library").value);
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
  "show-trails",
  "smooth-playback",
  "show-overlay",
  "show-backdrop",
])
  if ($(id)) $(id).onchange = () => {
    repaintArena();
  };
document.addEventListener("keydown", (event) => {
  if (
    !summary ||
    !summary.count ||
    busy ||
    event.altKey ||
    event.ctrlKey ||
    event.metaKey ||
    event.target.isContentEditable ||
    /INPUT|SELECT|TEXTAREA|BUTTON/.test(event.target.tagName)
  )
    return;
  const actions = {
    " ": "play",
    ArrowLeft: "previous",
    ArrowRight: "next",
    Home: "first",
    End: "last",
  };
  const id = actions[event.key];
  if (!id) return;
  event.preventDefault();
  if (!$(id).disabled) $(id).click();
});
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
      if (current === eventGeneration) renderEvents(result);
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
loadAssets();
library().catch((error) => status(error.message, true));
setInterval(() => {
  if (!busy && !loading && !document.hidden) library().catch(() => {});
}, 30000);
