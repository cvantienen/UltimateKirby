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
  $("summary").replaceChildren();
  const metrics = node("div", "", $("summary"));
  metrics.className = "metrics";
  for (const [name, value] of [
    ["Duration", seconds(summary.duration_us)],
    ["Samples", summary.count],
    ["Finish", summary.finish],
    ["Events", summary.event_count],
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
    node("p", "Verified-current refers to capture provenance, not inferred input timing. Mapped triggers are unavailable, not zero.", card);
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
    `${seconds(row.time_us)} · Sample ${row.index + 1}/${summary.count} · Update ${row.update} · Stage ${row.stage ?? "not recorded"} · Interval ${row.interval_us == null ? "n/a" : (row.interval_us / 1000).toFixed(2) + " ms"} · Missing updates ${row.update_gap ?? "0"}`;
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
  const surfaces = $("show-surfaces").checked
    ? visibleFighters.flatMap((f) => f.surfaces || [])
    : [];
  const positioned = fighters.filter((f) => f.situation !== -1);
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
  const xs = [
      ...positioned.map((f) => f.x),
      ...objects.map((o) => o.position[0]),
      ...surfaces.map((s) => s.position[0]),
    ],
    ys = [
      ...positioned.map((f) => f.y),
      ...objects.map((o) => o.position[1]),
      ...surfaces.map((s) => s.position[1]),
    ];
  const left = Math.min(-120, ...xs) - 20,
    right = Math.max(120, ...xs) + 20,
    bottom = Math.min(-60, ...ys) - 20,
    top = Math.max(120, ...ys) + 20;
  const x = (value) => 30 + ((value - left) / (right - left)) * 740,
    y = (value) => 330 - ((value - bottom) / (top - bottom)) * 300;
  const backdrop = $("stage-art").value;
  if (backdrop && !brokenAssets.has(backdrop)) {
    const image = svg("image", {
      href: backdrop,
      x: 0,
      y: 0,
      width: 800,
      height: 360,
      preserveAspectRatio: "xMidYMid slice",
      opacity: 0.3,
    });
    image.addEventListener("error", () => {
      brokenAssets.add(backdrop);
      if (currentRow) renderSample(currentRow);
    });
  }
  svg("line", {
    x1: 30,
    y1: y(0),
    x2: 770,
    y2: y(0),
    stroke: "#465064",
    "stroke-dasharray": "5 5",
  });
  svg(
    "text",
    { x: 36, y: 24, fill: "#aeb8c8", "font-size": 13 },
    "Position map · auto-fit axes · dashed line is y=0, not a platform",
  );
  surfaces.forEach((s) => {
    svg("circle", {
      cx: x(s.position[0]),
      cy: y(s.position[1]),
      r: 4,
      fill: "#9be0b2",
    });
    svg("line", {
      x1: x(s.position[0]),
      y1: y(s.position[1]),
      x2: x(s.position[0] + s.normal[0] * 10),
      y2: y(s.position[1] + s.normal[1] * 10),
      stroke: "#9be0b2",
    });
  });
  objects.forEach((o) => {
    svg("rect", {
      x: x(o.position[0]) - 4,
      y: y(o.position[1]) - 4,
      width: 8,
      height: 8,
      fill: "#ffd18a",
    });
    if ($("show-labels").checked)
      svg(
        "text",
        {
          x: x(o.position[0]) + 8,
          y: y(o.position[1]),
          fill: "#ffd18a",
          "font-size": 11,
        },
        `Object ${o.id} · kind ${o.kind}`,
      );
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
    if (f.situation !== -1) {
      const portrait =
        $("show-portraits").checked && portraitAssets.get(f.kind);
      if (portrait && !brokenAssets.has(portrait)) {
        svg("circle", {
          cx: x(f.x),
          cy: y(f.y),
          r: 22,
          fill: color,
          opacity: 0.25,
        });
        const image = svg("image", {
          href: portrait,
          x: x(f.x) - 24,
          y: y(f.y) - 40,
          width: 48,
          height: 48,
          preserveAspectRatio: "xMidYMid meet",
        });
        image.addEventListener("error", () => {
          brokenAssets.add(portrait);
          if (currentRow) renderSample(currentRow);
        });
      } else svg("circle", { cx: x(f.x), cy: y(f.y), r: 12, fill: color });
      if ($("show-labels").checked)
        svg(
          "text",
          { x: x(f.x) + 16, y: y(f.y) - 12, fill: color, "font-size": 13 },
          `${f.name} · ${f.damage.toFixed(1)}%`,
        );
      svg("line", {
        x1: x(f.x),
        y1: y(f.y),
        x2: x(f.x) + Math.sign(f.facing) * 20,
        y2: y(f.y),
        stroke: color,
        "stroke-width": 3,
      });
    }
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
    node("p", `Damage ${f.damage.toFixed(1)}% · facing ${f.facing} · animation rate ${f.rate ?? "unknown"}`, card);
    node(
      "p",
      `Position ${f.x.toFixed(2)}, ${f.y.toFixed(2)} · velocity ${f.vx.toFixed(2)}, ${f.vy.toFixed(2)} · motion ${f.motion} · animation frame ${f.frame.toFixed(2)}`,
      card,
    );
    node(
      "p",
      `Shield ${f.shield ? f.shield.map((v) => v.toFixed(1)).join("/") : "unknown"} · jumps ${f.jumps ? f.jumps.join("/") + " used/max" : "unknown"} · stopped ${f.stopped ?? "unknown"} · damage stop ${f.damage_stop ?? "unknown"}`,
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
])
  $(id).onchange = () => {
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
