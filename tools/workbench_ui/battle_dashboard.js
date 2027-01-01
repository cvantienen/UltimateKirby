"use strict";

const nativeInputCache = new WeakMap();
function gameInputs(row, id) {
  let byObject = nativeInputCache.get(row);
  if (!byObject) {
    byObject = new Map();
    for (const q of row.queries ?? []) {
      if (q.source !== 'native' || q.update !== row.update ||
          (q.provenance !== 'game_consumed_input' && q.name !== 'fighter_entry_id')) continue;
      if (!byObject.has(q.object)) byObject.set(q.object, {buttons:new Map(), values:new Map()});
      const {buttons, values} = byObject.get(q.object);
      if (q.name === 'effective_button_on') buttons.set(q.button_name ?? q.args?.[0] ?? '?', q.value);
      else values.set(q.name, q.value);
    }
    nativeInputCache.set(row, byObject);
  }
  const {buttons, values} = byObject.get(id) ?? {buttons:new Map(), values:new Map()};
  const sticks = ['effective_stick', 'sub_stick'].flatMap(key => [values.get(key+'_x'), values.get(key+'_y')]);
  const complete = buttons.size === 18 && [...buttons.values()].every(v=>typeof v === 'boolean') && sticks.every(finite);
  return {sticks, buttons, complete, entry:values.get('fighter_entry_id'),
    held:values.get('input_buttons'), pressed:values.get('input_triggers'), released:values.get('input_releases')};
}
function inputCoverage(row) {
  const active = row.fighters.filter(combat);
  return `${active.filter(f => gameInputs(row, f.id).complete).length}/${active.length} active`;
}
function nativeInputLabel(input) {
  const hex = n => Number.isInteger(n) ? `0x${(n >>> 0).toString(16)}` : '—';
  return `Held ${hex(input.held)} · Press ${hex(input.pressed)} · Release ${hex(input.released)}`;
}

function drawPad(parent, sticks, buttons, scale = 1) {
  const pad = node("div", "", parent);
  pad.className = "gamepad";
  for (const i of [0, 2]) {
    const svg = $("stick-template").content.firstElementChild.cloneNode(true);
    const x = sticks?.[i], y = sticks?.[i + 1];
    const known = finite(x) && finite(y);
    const label = `${i ? "Secondary" : "Main"} stick: ${known ? `${x}, ${y}` : "unavailable"}`;
    svg.setAttribute("aria-label", label);
    const dot = svg.querySelector(".thumb");
    if (known) {
      const radius = 14 / Math.max(scale, Math.hypot(x, y));
      dot.setAttribute("cx", x * radius);
      dot.setAttribute("cy", -y * radius);
      svg.querySelector("text").remove();
    } else dot.remove();
    pad.append(svg);
  }
  const keys = node("div", "", pad);
  keys.className = "buttons";
  for (const [name, pressed] of buttons) {
    const key = node("span", `${name}${pressed == null ? " ?" : pressed ? " ●" : ""}`, keys);
    key.classList.toggle("pressed", Boolean(pressed));
  }
  if (!buttons.size) keys.textContent = "Buttons unavailable";
}

function channelPad(parent, channel, input) {
  const bits = new Map();
  if (/^(0x[\da-f]+|\d+)$/i.test(input.buttons)) {
    const mask = BigInt(input.buttons);
    for (let bit = 0; bit < 64; bit++) {
      if (mask & (1n << BigInt(bit))) bits.set(`Bit ${bit}`, true);
    }
    if (!mask) bits.set("No set bits", false);
  }
  drawPad(parent, input.sticks, bits, channel === "Mapped" ? 128 : 1);
}

// A synchronized poll travels in a later frame. Match its original observation
// within this recording window, including the generation when a new match starts.
function inputPolls(row) {
  if (row.match_class === 'spectating' || row.update == null || row.global_counter == null) return [];
  const polls = [];
  for (const carrier of records) {
    if (carrier.generation !== row.generation || carrier.is_frame === false) continue;
    for (const poll of carrier.synchronized_inputs ?? []) {
      if (poll.update === row.update && poll.global_counter === row.global_counter && poll.object != null)
        polls.push(poll);
    }
  }
  return polls;
}

function playerHud(row) {
  const polls = inputPolls(row);
  const cards = document.createDocumentFragment();
  $('input-summary').textContent = row.noFrame ? 'No battle frame' :
    `${row.match_class === 'spectating' ? 'Spectating · ' : ''}${inputCoverage(row)} with buttons + both sticks · game inputs only${row.is_frame === false ? ' · last frame' : ''}`;
  for (const {slot, fighter, id} of fighterSlots(row)) {
    const card = node("div", "", cards);
    card.className = "hud";
    card.style.setProperty("--player", colors[slot % colors.length]);
    const f = combat(fighter) ? fighter : null;
    node("span", finite(f?.damage) ? `${f.damage.toFixed(1)}%` : "—", card).className = "damage";
    const input = gameInputs(row, id);
    const entry = fighter?.battle?.entry ?? input.entry;
    node('strong', `${fighter?.name ?? '—'} #${id ?? '—'}`, card);
    node('p', `Entry ${entry ?? '—'} · Slot ${slot} · Stocks ${fighter?.stocks ?? '—'}`, card);
    if (!f) {
      node('p', fighter ? `${fighter.status_name ?? fighter.status} · Lifecycle only · Inputs unavailable` : 'Not observed', card);
      continue;
    }
    node('p', `${f.status_name ?? f.status ?? '—'} · Shield ${f.shield?.map(n => scalarText(n, 1)).join(' / ') ?? '—'}`, card);
    node("p", `Velocity ${scalarText(f.vx, 2)}, ${scalarText(f.vy, 2)}`, card);
    if (f.recovery) {
      const term = value => value == null ? "—" : value ? "on" : "off";
      node("p", `Jumps left ${f.recovery.jumps_remaining ?? "—"} · Up special term ${term(f.recovery.up_special_term)} · Air dodge term ${term(f.recovery.air_dodge_term)}`, card);
    }
    node('p', nativeInputLabel(input), card);
    drawPad(card, input.sticks, input.buttons);
    for (const poll of polls) {
      if (poll.object !== id || (entry != null && poll.entry !== entry)) continue;
      const inputs = node("details", "", card);
      node("summary", `Entry ${poll.entry} · Controller ${poll.index} · Input tick ${poll.global_counter}`, inputs);
      node("p", `NPad ${poll.npad} · Style ${poll.style} · Assistance flags ${poll.flags ?? "unreported"}`, inputs);
      for (const channel of ["Physical", "Assisted", "Mapped"]) {
        const state = poll[channel.toLowerCase()];
        node("p", state ? channel : `${channel} unavailable`, inputs);
        if (state) channelPad(inputs, channel, state);
      }
    }
  }
  $("players").replaceChildren(cards);
  if (!$("players").childElementCount) $("players").textContent = "No fighters observed";
}

function createBattleDashboard() {
  const pins = new Map();
  let events = [], chart, timer, history = [];
  const width = $("panel-width"), height = $("data-height");
  function resize() {
    const grid = document.querySelector(".review-grid");
    grid.style.setProperty("--playback-width", `${width.value}%`);
    grid.style.setProperty("--data-height", `${height.value}dvh`);
  }
  width.oninput = height.oninput = resize;
  $("reset-layout").onclick = () => {
    width.value = width.defaultValue;
    height.value = height.defaultValue;
    resize();
  };
  $("all-data").onclick = () => {
    if (spectating) $("spectator-view").click();
    for (const id of ["fighter-details", "native-reads"]) $(id).open = true;
    if (heldRow) $("hold-raw").click();
    $("raw-search").value = "";
    $("raw-format").checked = true;
    renderRaw();
    if (identity && $("event-type").value !== "all") {
      $("event-type").value = "all";
      $("event-type").dispatchEvent(new Event("change"));
    }
  };
  $("pin-field").onclick = () => {
    const term = $("raw-search").value.trim().toLowerCase();
    if (!term) return $("raw-search").focus();
    if (pins.has(term)) return;
    const card = node("div", "", $("watch"));
    const remove = node("button", "Unpin", card);
    remove.setAttribute("aria-label", `Unpin ${term}`);
    remove.onclick = () => { pins.delete(term); card.remove(); };
    node("strong", term, card);
    pins.set(term, node("pre", "", card));
    updatePins(currentRow);
  };
  function updatePins(row) {
    for (const [term, output] of pins) output.textContent = sampleLines(row, term, false) || "Unavailable";
  }

  function scale(time, redraw = false) {
    const slider = $("seek"), duration = summary?.duration_us;
    $("time-scale").hidden = Boolean(tcp?.live || !duration);
    if ($("time-scale").hidden) return;
    const span = Math.max(1, Math.ceil(duration / Number($("zoom").value)));
    if (redraw || time < +slider.min || time > +slider.max || +slider.max - slider.min !== span) {
      const start = Math.max(0, Math.min(duration - span, Math.round(time - span / 2)));
      slider.min = start;
      slider.max = start + span;
      $("markers").replaceChildren();
      let count = 0;
      for (const event of events) {
        if (!finite(event.time_us) || event.time_us < start || event.time_us > start + span) continue;
        const button = node("button", "", $("markers"));
        button.dataset.type = event.type ?? "sample";
        button.title = `${seconds(event.time_us)} · ${event.text}`;
        button.setAttribute("aria-label", button.title);
        button.style.left = `${100 * (event.time_us - start) / span}%`;
        button.onclick = () => { pause(); seek(null, event.index); };
        count++;
      }
      $("time-bounds").textContent = `${seconds(start)} – ${seconds(start + span)} · ${count} markers from event page`;
    }
    slider.value = time;
    slider.setAttribute("aria-valuetext", seconds(time));
  }
  $("zoom").onchange = () => scale(currentRow?.time_us ?? 0, true);

  function plot() {
    timer = null;
    const metric = $("trend-metric").value;
    const series = new Map();
    function point(label, color, x, y) {
      if (!series.has(label)) series.set(label, {label, borderColor:color, backgroundColor:color, data:[]});
      series.get(label).data.push({x, y:finite(y) ? y : null});
    }
    for (const sample of history) {
      if (metric === "interval" || metric === "unavailable") {
        point(metric, "#b6a1ff", sample.x, sample[metric]);
      } else {
        for (const f of sample.players) point(`Slot ${f.slot} #${f.id}`, colors[f.slot % colors.length], sample.x, f[metric]);
      }
    }
    const datasets = [...series.values()];
    const available = datasets.some(d => d.data.some(p => p.y !== null));
    $("trend-caption").textContent = !window.Chart ? "Chart unavailable" : !available ? "No observed values" :
      `${history.length} displayed samples · seconds · ${datasets.map(d => d.label).join(" / ")}`;
    if (!window.Chart) return;
    if (!chart) chart = new Chart($("trend-chart"), {type:"scatter", data:{datasets:[]}, options:{
      animation:false, maintainAspectRatio:false, parsing:false,
      plugins:{legend:{display:false}}, elements:{point:{radius:2, hitRadius:6}},
      scales:{x:{ticks:{maxTicksLimit:6}}, y:{ticks:{maxTicksLimit:5}}}, color:"#b8b8c2",
    }});
    chart.data.datasets = datasets;
    chart.update("none");
  }
  $("trend-metric").onchange = () => { clearTimeout(timer); plot(); };
  function update(row, interval) {
    playerHud(row);
    updatePins(row);
    scale(row.time_us);
    const previous = history.at(-1);
    if (previous && (row.index <= previous.index || row.generation !== previous.generation || row.time_us < previous.time)) history = [];
    history.push({index:row.index, generation:row.generation, time:row.time_us, x:row.time_us / 1e6,
      interval:finite(interval) ? interval / 1000 : null, unavailable:row.capture_coverage?.unavailable_queries,
      players:row.is_frame === false ? [] : row.fighters.filter(combat).map(f => ({slot:f.slot, id:f.id,
        damage:f.damage, speed:finite(f.vx) && finite(f.vy) ? Math.hypot(f.vx, f.vy) : null}))});
    if (history.length > 180) history.shift();
    if (!spectating && !timer && window.Chart) timer = setTimeout(plot, 100);
    if (!window.Chart) $("trend-caption").textContent = "Chart unavailable";
  }
  function reset() {
    clearTimeout(timer);
    timer = null;
    chart?.destroy();
    chart = null;
    history = [];
    events = [];
    $("players").textContent = "Waiting for fighter observations";
    $("trend-caption").textContent = "No samples";
    $("markers").replaceChildren();
    $("time-scale").hidden = true;
    $("zoom").value = "1";
    $("seek").min = 0;
    $("seek").removeAttribute("aria-valuetext");
    updatePins(null);
  }
  return {update, reset, markers(items) { events = items; scale(currentRow?.time_us ?? 0, true); }};
}
