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
const portraitAssets = new Map();
const brokenAssets = new Set();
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
    const catalog = await api("/ui/smash-ultimate-assets/catalog.json");
    for (const fighter of catalog.fighters || []) {
      const url = assetURL(fighter.path);
      if (url && Number.isInteger(fighter.kind))
        portraitAssets.set(fighter.kind, url);
    }
    for (const stage of catalog.stages || []) {
      const url = assetURL(stage.path);
      if (url) $("stage-art").add(new Option(stage.name, url));
    }
    $("asset-status").textContent =
      `${portraitAssets.size} fighter portraits available. Select stage art manually; backdrop is illustrative, not calibrated geometry or verified stage-ID mapping.`;
    if (currentRow) renderSample(currentRow);
  } catch (_) {
    $("asset-status").textContent =
      "Local art unavailable; recorded position markers remain usable.";
  }
}
const hiddenFighters = new Set();
const fighterChoices = new Map();
const seconds = (value) => (value / 1e6).toFixed(3) + "s";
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
  const result = await response.json();
  if (!response.ok) throw new Error(result.error || "Request failed");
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
function query(start = 0, time = null) {
  const params = new URLSearchParams({
    id: identity,
    start: String(start),
    event_start: String(eventStart),
    event_type: $("event-type").value,
  });
  if (time !== null) params.set("time_us", String(Math.round(time)));
  return "/api/battle/log?" + params;
}
function renderAvailableReadSummary(metrics) {
  for (const participant of summary.participants || []) {
    node("div", `Participant object ${displayValue(participant.object)}: ${displayValue(participant.observed_samples)}/${displayValue(participant.roster_samples)} fighter samples · ${displayValue(participant.missing_samples)} missing · ${displayValue(participant.effective_input_samples)} effective-input samples · ${displayValue(participant.effective_input_complete_samples)} samples with all selected input fields`, metrics).className = "metric";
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
    const metric = node("div", name + ": " + value, metrics);
    metric.className = "metric";
  }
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
      node("div", name + ": " + value, metrics).className = "metric";
    }
  }
  renderAvailableReadSummary(metrics);
  if (summary.version >= 5) {
    for (const [label, key] of [["Retained loss ranges", "loss_observations"], ["Loss reason mask", "loss_reasons"], ["Loss domain mask", "loss_domains"], ["Loss details incomplete", "loss_details_incomplete"]])
      node("div", `${label}: ${displayValue(summary.coverage?.[key])}`, metrics).className = "metric";
  }
  node(
    "div",
    "Native top-ranked entries (0-based): " +
      (summary.winner_entries == null
        ? "unavailable"
        : summary.winner_entries.join(", ")),
    metrics,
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
  for (const event of result.events) {
    const button = node(
      "button",
      seconds(event.time_us) + " · " + event.text,
      $("events"),
    );
    button.dataset.index = event.index;
    button.classList.toggle("selected-event", event.index === selected);
    button.onclick = () => {
      pause();
      seek(null, event.index);
    };
  }
  if (!result.events.length)
    node("p", "No matching observed events.", $("events"));
  $("events-back").disabled = eventStart === 0;
  $("events-next").disabled = eventStart + result.events.length >= eventTotal;
  $("event-page").textContent = eventTotal
    ? `${eventStart + 1}–${eventStart + result.events.length} of ${eventTotal}`
    : "0 events";
}
function svg(tag, attributes, text) {
  const element = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [key, value] of Object.entries(attributes))
    element.setAttribute(key, String(value));
  if (text) element.textContent = text;
  $("arena").append(element);
  return element;
}
const finite = (value) => typeof value === "number" && Number.isFinite(value);
const layerEnabled = (id) => !$(id) || $(id).checked;
const scalarText = (value, digits) => finite(value) ? value.toFixed(digits) : "unknown";
function observedPosition(fighter) {
  return fighter && fighter.situation !== -1 && finite(fighter.x) && finite(fighter.y);
}
function continuousSamples(before, after) {
  if (!before || !after || after.index !== before.index + 1 ||
      !finite(before.time_us) || !finite(after.time_us) ||
      after.time_us <= before.time_us || after.time_us - before.time_us >= 250000 ||
      Number(after.update_gap) > 0 || before.stage !== after.stage) return false;
  try {
    if (before.update != null && after.update != null &&
        BigInt(after.update) !== BigInt(before.update) + 1n) return false;
  } catch (_) { return false; }
  return true;
}
function continuousFighter(before, after) {
  return observedPosition(before) && observedPosition(after) &&
    before.id === after.id && before.kind === after.kind && before.slot === after.slot &&
    before.battle?.entry === after.battle?.entry && before.stocks === after.stocks &&
    !/dead|rebirth|entry/i.test(before.status_name || "") &&
    !/dead|rebirth|entry/i.test(after.status_name || "");
}
function fighterTrail(row, fighter) {
  const points = [fighter];
  let newer = row;
  let current = fighter;
  let offset = records.findIndex((sample) => sample.index === row.index);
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
function renderArena(row, time = row.time_us, next = null) {
  $("arena").replaceChildren();
  const visible = row.fighters.filter((f) => !hiddenFighters.has(f.id));
  const fighters = $("show-fighters").checked ? visible.filter(observedPosition) : [];
  const objects = $("show-objects").checked ? (row.objects || []).filter((o) =>
    Array.isArray(o.position) && finite(o.position[0]) && finite(o.position[1])) : [];
  const surfaces = $("show-surfaces").checked ? visible.flatMap((f) => f.surfaces || [])
    .filter((s) => Array.isArray(s.position) && finite(s.position[0]) && finite(s.position[1])) : [];
  const smooth = playing && layerEnabled("smooth-playback") && continuousSamples(row, next);
  const amount = smooth ? Math.max(0, Math.min(1, (time - row.time_us) / (next.time_us - row.time_us))) : 0;
  const positions = new Map();
  const traces = new Map();
  for (const f of fighters) {
    const following = smooth && next.fighters.find((item) => item.id === f.id);
    positions.set(f.id, continuousFighter(f, following)
      ? {x: f.x + (following.x - f.x) * amount, y: f.y + (following.y - f.y) * amount}
      : {x: f.x, y: f.y});
    traces.set(f.id, layerEnabled("show-trails") ? fighterTrail(row, f) : [f]);
  }
  // Include both endpoints in the viewport so camera fitting cannot counteract smoothing.
  const bounds = fighters.flatMap((f) => {
    const following = smooth && next.fighters.find((item) => item.id === f.id);
    return [...traces.get(f.id), ...(continuousFighter(f, following) ? [following] : [])];
  });
  const xs = [...bounds.map((f) => f.x), ...objects.map((o) => o.position[0]), ...surfaces.map((s) => s.position[0])];
  const ys = [...bounds.map((f) => f.y), ...objects.map((o) => o.position[1]), ...surfaces.map((s) => s.position[1])];
  const left = Math.min(-120, ...xs) - 20, right = Math.max(120, ...xs) + 20;
  const bottom = Math.min(-60, ...ys) - 20, top = Math.max(120, ...ys) + 20;
  const x = (value) => 30 + ((value - left) / (right - left)) * 740;
  const y = (value) => 330 - ((value - bottom) / (top - bottom)) * 300;
  const backdrop = $("stage-art").value;
  if (backdrop && !brokenAssets.has(backdrop)) {
    const image = svg("image", {href: backdrop, x: 0, y: 0, width: 800, height: 360,
      preserveAspectRatio: "xMidYMid slice", opacity: 0.48});
    image.addEventListener("error", () => {
      brokenAssets.add(backdrop);
      if (currentRow) renderSample(currentRow);
    });
  }
  svg("line", {x1: 30, y1: y(0), x2: 770, y2: y(0), stroke: "#67758c", "stroke-dasharray": "5 5"});
  svg("text", {x: 36, y: 24, fill: "#d5deec", "font-size": 12},
    "Telemetry map · auto-fit world XY · y=0 is not a platform");
  svg("text", {x: 36, y: 344, fill: "#c1ccdc", "font-size": 11},
    "Art / combat cues are illustrative · not confirmed animation, geometry or collision");
  for (const s of surfaces) {
    svg("circle", {cx: x(s.position[0]), cy: y(s.position[1]), r: 4, fill: "#9be0b2"});
    if (Array.isArray(s.normal) && finite(s.normal[0]) && finite(s.normal[1]))
      svg("line", {x1: x(s.position[0]), y1: y(s.position[1]),
        x2: x(s.position[0] + s.normal[0] * 10), y2: y(s.position[1] + s.normal[1] * 10), stroke: "#9be0b2"});
  }
  for (const o of objects) {
    svg("rect", {x: x(o.position[0]) - 4, y: y(o.position[1]) - 4, width: 8, height: 8, fill: "#ffd18a"});
    if ($("show-labels").checked)
      svg("text", {x: x(o.position[0]) + 8, y: y(o.position[1]), fill: "#ffd18a", "font-size": 11},
        `Object ${o.id} · kind ${o.kind}`);
  }
  for (const f of fighters) {
    const color = colors[Number.isInteger(f.slot) && f.slot >= 0 ? f.slot % colors.length : 0];
    const position = positions.get(f.id), px = x(position.x), py = y(position.y);
    const trace = traces.get(f.id);
    if (trace.length > 1)
      svg("polyline", {points: trace.map((point) => `${x(point.x)},${y(point.y)}`).join(" "),
        fill: "none", stroke: color, "stroke-width": 3, opacity: 0.4, "stroke-linecap": "round",
        "data-cue": "observed-trail"});
    if (layerEnabled("show-effects")) {
      const shield = Array.isArray(f.shield) && finite(f.shield[0]) && finite(f.shield[1]) && f.shield[1] > 0
        ? Math.max(0, Math.min(1, f.shield[0] / f.shield[1])) : null;
      if (/guard|shield/i.test(f.status_name || ""))
        svg("ellipse", {cx: px, cy: py - 16, rx: 30, ry: 34, fill: color, "fill-opacity": 0.13,
          stroke: color, "stroke-width": 2, "stroke-dasharray": shield == null ? "4 4" : "none", "data-cue": "inferred-shield"});
      if (shield != null) {
        svg("path", {d: `M ${px - 22} ${py + 13} h 44`, stroke: "#273448", "stroke-width": 4});
        svg("path", {d: `M ${px - 22} ${py + 13} h ${44 * shield}`, stroke: color, "stroke-width": 4,
          "data-cue": "shield-health"});
      }
      const previousRow = records.find((sample) => sample.index === row.index - 1);
      const previous = previousRow?.fighters.find((item) => item.id === f.id);
      const damageRise = continuousSamples(previousRow, row) && continuousFighter(previous, f) &&
        finite(f.damage) && finite(previous.damage) && f.damage > previous.damage;
      const age = Math.max(0, time - row.time_us);
      if (damageRise && age < 180000) {
        const progress = age / 180000;
        for (let i = 0; i < 8; i++) {
          const angle = i * Math.PI / 4, inner = 20 + progress * 12, outer = inner + 10;
          svg("line", {x1: px + Math.cos(angle) * inner, y1: py - 16 + Math.sin(angle) * inner,
            x2: px + Math.cos(angle) * outer, y2: py - 16 + Math.sin(angle) * outer,
            stroke: "#ffe0a1", "stroke-width": 3, opacity: 1 - progress, "data-cue": "inferred-damage-spark"});
        }
      }
      if ((f.damage_stop === true || (finite(f.reaction) && f.reaction > 0) || /damage/i.test(f.status_name || "")) &&
          finite(f.vx) && finite(f.vy) && Math.hypot(f.vx, f.vy) > 0) {
        const length = Math.hypot(f.vx, f.vy), scale = Math.min(55 / length, 8);
        const dx = f.vx * scale, dy = -f.vy * scale;
        svg("path", {d: `M ${px} ${py} l ${dx} ${dy} m ${-dx * 0.22 - dy * 0.15} ${-dy * 0.22 + dx * 0.15} l ${dx * 0.22 + dy * 0.15} ${dy * 0.22 - dx * 0.15} l ${-dx * 0.22 + dy * 0.15} ${-dy * 0.22 - dx * 0.15}`,
          fill: "none", stroke: "#ffd18a", "stroke-width": 2, "data-cue": "inferred-knockback"});
      }
      if (finite(f.battle?.active_attacks) && f.battle.active_attacks > 0)
        svg("ellipse", {cx: px, cy: py - 16, rx: 28, ry: 25, fill: "none", stroke: "#ffb36b",
          "stroke-width": 2, "stroke-dasharray": "3 6", "data-cue": "inferred-attack-activity"});
      if (f.stopped === true || f.damage_stop === true)
        svg("path", {d: `M ${px - 8} ${py - 48} v 9 m 6 -9 v 9`, stroke: "#ffe0a1", "stroke-width": 3,
          "data-cue": "observed-stop"});
    }
    const portrait = $("show-portraits").checked && portraitAssets.get(f.kind);
    if (portrait && !brokenAssets.has(portrait)) {
      svg("circle", {cx: px, cy: py, r: 22, fill: color, opacity: 0.22});
      const image = svg("image", {href: portrait, x: px - 28, y: py - 48, width: 56, height: 56,
        preserveAspectRatio: "xMidYMid meet", "data-fighter": f.id,
        "data-world-x": position.x, "data-world-y": position.y});
      image.addEventListener("error", () => {
        brokenAssets.add(portrait);
        if (currentRow) renderSample(currentRow);
      });
    } else svg("circle", {cx: px, cy: py, r: 12, fill: color,
      "data-fighter": f.id, "data-world-x": position.x, "data-world-y": position.y});
    if ($("show-labels").checked) {
      svg("text", {x: px + 18, y: py - 30, fill: color, "font-size": 13, "font-weight": 700},
        `${f.name} · ${finite(f.damage) ? scalarText(f.damage, 1) + "%" : "damage unknown"}`);
      svg("text", {x: px + 18, y: py - 15, fill: "#d5deec", "font-size": 10},
        `${f.status_name ?? "Status unknown"} · stocks ${f.stocks ?? "unknown"}`);
    }
    if (finite(f.facing) && f.facing !== 0)
      svg("line", {x1: px, y1: py, x2: px + Math.sign(f.facing) * 20, y2: py, stroke: color, "stroke-width": 3});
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
  for (const query of row.queries || []) {
    const card = node("div", "", parent);
    node("strong", `${query.name ?? "Unknown query"} · query ${displayValue(query.query)} · source ${displayValue(query.source)}`, card);
    node("p", readProvenance(query), card);
    node("p", `Typed value (${displayValue(query.value_type)}): ${displayValue(query.value)} · raw value bits ${displayValue(query.raw_value)}`, card);
    node("p", `Raw argument bits (u64, no inferred semantics): ${displayValue(query.args)}`, card);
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
function renderSample(row) {
  currentRow = row || null;
  if (!row) {
    $("arena").replaceChildren();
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
  selected = row.index;
  $("seek").value = row.time_us;
  $("clock").textContent =
    `${seconds(row.time_us)} · Sample ${row.index + 1}/${summary.count} · Update ${row.update} · Stage ${row.stage ?? "not recorded"} · Interval ${row.interval_us == null ? "n/a" : (row.interval_us / 1000).toFixed(2) + " ms"} · Missing updates ${row.update_gap ?? "0"}${row.captured_state_sha256 ? " · Captured-state SHA-256 " + row.captured_state_sha256 : ""}`;
  $("raw").textContent = JSON.stringify(row, null, 2);
  renderControllers(row);
  renderQueries(row);
  renderCaptureCoverage(row);
  renderLosses(row);
  $("fighters").replaceChildren();
  $("arena").replaceChildren();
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
      renderSample(currentRow);
    };
    label.append(input, document.createTextNode(` ${f.name} · ${f.id}`));
  }
  const visibleFighters = row.fighters.filter((f) => !hiddenFighters.has(f.id));
  const fighters = $("show-fighters").checked ? visibleFighters : [];
  const objects = $("show-objects").checked ? row.objects || [] : [];
  const missing = (row.roster || []).filter(
    (item) => !row.fighters.some((f) => f.id === item.id),
  );
  $("sample-quality").textContent =
    `${row.fighters.length} fighters observed · ${(row.objects || []).length} attack-observed objects · ${missing.length ? "Unobserved roster IDs: " + missing.map((item) => item.id).join(", ") : "No missing roster fighters in this sample"}${Number(row.update_gap) > 0 ? " · Gap before this sample; do not infer intervening actions" : ""}`;
  $("previous").disabled = $("first").disabled = selected === 0;
  $("next").disabled = $("last").disabled = selected >= summary.count - 1;
  $("jump-time").max = summary.duration_us / 1e6;
  for (const button of $("events").querySelectorAll("button"))
    button.classList.toggle(
      "selected-event",
      Number(button.dataset.index) === selected,
    );
  renderArena(row);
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
    const color = colors[f.slot % colors.length];
    const card = node("div", "", $("fighters"));
    card.className = "fighter";
    card.style.borderColor = color;
    if (f.situation === -1)
      node(
        "p",
        "Lifecycle packet: combat scalars and position unavailable; zeros are placeholders.",
        card,
      );
    if (f.battle && f.situation !== -1)
      node(
        "p",
        `Entry ${f.battle.entry} · depth ${f.battle.z} · scale ${f.battle.scale} · motion end ${f.battle.motion_end} · cancel ${f.battle.cancel_enabled} · passable ground ${f.battle.passable_ground ?? "unknown"} · hit infliction ${f.battle.infliction_hit} · attacks 0x${f.battle.active_attacks.toString(16)} · capture targets ${f.battle.capture_targets.map((v) => v ?? "none").join(", ")} · dead-area ${f.battle.dead_area}`,
        card,
      );
    (f.surfaces || []).forEach((s) =>
      node(
        "p",
        `Surface ${s.side} · position ${s.position.join(", ")} · normal ${s.normal.join(", ")} · material ${s.material}`,
        card,
      ),
    );
    node("strong", `${f.name} · slot ${f.slot} · ID ${f.id}`, card);
    node(
      "p",
      `${f.status_name} (${f.status}) · previous status ${f.previous_status ?? "unknown"} · situation ${f.situation ?? "unknown"} · team ${f.team ?? "unknown"} · stocks ${f.stocks ?? "unknown"}`,
      card,
    );
    if (f.situation === -1) return;
    node("p", `Damage ${scalarText(f.damage, 1)}% · facing ${f.facing} · animation rate ${f.rate ?? "unknown"}`, card);
    node(
      "p",
      `Position ${scalarText(f.x, 2)}, ${scalarText(f.y, 2)} · velocity ${scalarText(f.vx, 2)}, ${scalarText(f.vy, 2)} · motion ${f.motion} · animation frame ${scalarText(f.frame, 2)}`,
      card,
    );
    node(
      "p",
      `Shield ${f.shield ? f.shield.map((v) => scalarText(v, 1)).join("/") : "unknown"} · jumps ${f.jumps ? f.jumps.join("/") + " used/max" : "unknown"} · stopped ${f.stopped ?? "unknown"} · damage stop ${f.damage_stop ?? "unknown"}`,
      card,
    );
    node("p", `Captured ${f.captured ?? "unknown"} · capture links ${f.capture_links ? f.capture_links.join(", ") : "unknown"} · ground contact mask ${f.ground_contact ?? "unknown"} · transition mask ${f.transitions ?? "unknown"}`, card);
    node("p", `Hitstop ${f.hitstop ?? "not recorded"} · reaction ${f.reaction ?? "not recorded"} · shield stun ${f.shield_stun ?? "not recorded"} · hit status ${f.hit_status ?? "not recorded"}`, card);
  });
  if (!row.fighters.length)
    node("p", "No fighters observed in this sample.", $("fighters"));
}
async function seek(time = null, start = 0, resume = false) {
  if (!identity) return;
  loading = true;
  const request = ++seekGeneration;
  const current = generation;
  const eventsCurrent = eventGeneration;
  try {
    const result = await api(query(start, time));
    if (current !== generation || request !== seekGeneration) return;
    records = result.records;
    pageStart = result.start;
    summary = result.summary;
    if (eventsCurrent === eventGeneration) renderEvents(result);
    renderSample(records[0]);
    if (resume && playing) {
      playOrigin = performance.now();
      playTime = records[0]?.time_us || 0;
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
  generation++;
  eventGeneration++;
  seekGeneration++;
  loading = false;
  identity = id;
  eventStart = 0;
  records = [];
  summary = null;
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
  $("summary").textContent = "No recording loaded";
  $("events").replaceChildren();
  $("fighters").replaceChildren();
  $("arena").replaceChildren();
  $("warnings").replaceChildren();
  $("raw").textContent = "No sample";
  $("controller").textContent = "No sample";
  $("queries").textContent = "No sample";
  $("capture-coverage").textContent = "No sample";
  $("losses").textContent = "No sample";
  $("event-page").textContent = "0 events";
  $("events-back").disabled = $("events-next").disabled = true;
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
    records = result.records;
    pageStart = 0;
    overview();
    renderEvents(result);
    renderSample(records[0]);
    status(
      "Recording loaded. Analysis is local; playback uses recorded timestamps.",
    );
  } catch (error) {
    if (current === generation) {
      identity = "";
      status(error.message, true);
    }
  }
}
async function library(chosen = identity) {
  const result = await api("/api/battle/library");
  $("library").replaceChildren(new Option("Choose a recording", ""));
  for (const log of result.logs)
    $("library").add(
      new Option(
        `${log.saved_at ? new Date(log.saved_at * 1000).toLocaleString() + " · " : ""}${log.id.slice(0, 12)} · ${(log.bytes / 1024).toFixed(1)} KiB`,
        log.id,
      ),
    );
  $("library").value = chosen;
  if (result.limited) status("Showing the 500 newest archived logs.");
}
async function action(callback) {
  if (busy) return;
  busy = true;
  pause();
  const controls = [
    "remote-list",
    "download",
    "import",
    "refresh",
    "library",
    "target",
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
    $("export-raw").disabled = $("export-json").disabled =
      !identity || !summary;
    if (BATTLE_OFFLINE)
      $("remote-list").disabled = $("download").disabled = true;
  }
}
$("remote-list").onclick = () =>
  action(async () => {
    status("Listing saved game logs over FTP…");
    const target = $("target").value;
    const result = await api("/api/battle", { operation: "list", target });
    $("remote-file").replaceChildren(new Option("Choose a game log", ""));
    result.files.forEach((name) =>
      $("remote-file").add(new Option(name, name)),
    );
    $("remote-file").dataset.target = target;
    status(
      `${result.files.length} logs in ${result.directory}. Choose one to download.`,
    );
  });
$("target").onchange = () => {
  $("remote-file").replaceChildren(new Option("List logs for this device", ""));
};
$("download").onclick = () =>
  action(async () => {
    if (
      !$("remote-file").value ||
      $("remote-file").dataset.target !== $("target").value
    )
      throw new Error("List and choose a log for the selected Switch first");
    status("Downloading and validating battle log…");
    const result = await api("/api/battle", {
      operation: "download",
      target: $("target").value,
      name: $("remote-file").value,
    });
    await library(result.id);
    await openLog(result.id);
  });
$("import").onchange = () =>
  action(async () => {
    const file = $("import").files[0];
    if (!file) return;
    if (file.size > 18 * 1024 * 1024 || file.size < 128)
      throw new Error("Choose a battle .bin between 128 bytes and 18 MiB");
    status("Importing and validating local battle log…");
    const content = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onerror = () => reject(new Error("Unable to read file"));
      reader.onload = () => resolve(String(reader.result).split(",")[1]);
      reader.readAsDataURL(file);
    });
    const result = await api("/api/battle", { operation: "import", content });
    await library(result.id);
    await openLog(result.id);
    $("import").value = "";
  });
$("refresh").onclick = () => action(() => library());
$("library").onchange = () => openLog($("library").value);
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
$("speed").onchange = pause;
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
])
  if ($(id)) $(id).onchange = () => {
    if (currentRow) renderSample(currentRow);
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
  if (playing && !loading && records.length) {
    const time = Math.min(
      summary.duration_us,
      playTime + (now - playOrigin) * 1000 * Number($("speed").value),
    );
    if (
      time > records[records.length - 1].time_us &&
      records[records.length - 1].index < summary.count - 1
    )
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
      if (row.index !== selected) renderSample(row);
      renderArena(row, time, records[low]);
      if (time >= summary.duration_us) pause();
    }
  }
  requestAnimationFrame(tick);
}
requestAnimationFrame(tick);
async function events(offset) {
  eventStart = offset;
  const current = ++eventGeneration;
  const log = identity;
  try {
    const result = await api(query(selected));
    if (current === eventGeneration && log === identity) renderEvents(result);
  } catch (error) {
    if (current === eventGeneration && log === identity)
      status(error.message, true);
  }
}
$("event-type").onchange = () => {
  if (identity) events(0);
};
$("events-back").onclick = () => events(Math.max(0, eventStart - 100));
$("events-next").onclick = () => events(eventStart + 100);
function save(blob, name) {
  const url = URL.createObjectURL(blob),
    link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
$("export-raw").onclick = () =>
  action(async () => {
    const response = await fetch("/api/battle/raw?id=" + identity, {
      headers: { "X-Workbench-Token": BATTLE_TOKEN },
    });
    if (!response.ok) throw new Error("Original recording unavailable");
    save(await response.blob(), "battle-" + identity.slice(0, 12) + ".bin");
  });
$("export-json").onclick = () =>
  action(async () => {
    status("Exporting complete analysis…");
    const all = [],
      timeline = [],
      log = identity,
      snapshot = summary;
    for (let start = 0; start < snapshot.count; start += 250) {
      const result = await api(
        "/api/battle/log?" +
          new URLSearchParams({ id: log, start: String(start) }),
      );
      all.push(...result.records);
    }
    for (let start = 0; start < snapshot.event_count; start += 100) {
      const result = await api(
        "/api/battle/log?" +
          new URLSearchParams({
            id: log,
            event_start: String(start),
            event_type: "all",
          }),
      );
      timeline.push(...result.events);
    }
    save(
      new Blob(
        [
          JSON.stringify(
            { id: log, summary: snapshot, records: all, events: timeline },
            null,
            2,
          ),
        ],
        { type: "application/json" },
      ),
      "battle-" + log.slice(0, 12) + ".json",
    );
    status("Complete analysis JSON exported.");
  });
if (BATTLE_OFFLINE) {
  $("remote-list").disabled = $("download").disabled = true;
  status("Offline smoke: local imports and playback only; FTP disabled.");
}
loadAssets();
library().catch((error) => status(error.message, true));
setInterval(() => api("/api/battle/library").catch(() => {}), 30000);
