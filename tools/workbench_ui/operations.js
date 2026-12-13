"use strict";
let busy = false,
  runPending = false,
  planId = null,
  preview = null,
  lastHistory = "",
  lastOut = "",
  polling = false,
  stateGeneration = 0,
  offlineSmoke = !!INITIAL.offline_smoke;
let editorLoadId = null,
  editorFighter = null,
  editorBaseline = null,
  editorPlan = null,
  lastResultId = null;
let breakdownPlan = null;
$("release").value = INITIAL.version;
$("target").value = INITIAL.target;
$("cargo").value = INITIAL.cargo_home;
$("switch1Port").value = INITIAL.switch1_port;
$("switch2Port").value = INITIAL.switch2_port;
$("switch1Host").value = INITIAL.switch1_host;
$("switch2Host").value = INITIAL.switch2_host;
$("sourceFile").value = INITIAL.source_file;
$("destinationFile").value = INITIAL.destination_file;
$("fighter").value = INITIAL.fighter;
for (const id of ["source", "destination", "editorEndpoint"])
  for (const [value, text] of [
    ["local", "Repository config folder / fighter TOML"],
    ["switch1", "Switch 1 · config folder"],
    ["switch2", "Switch 2 · config folder"],
  ])
    $(id).add(new Option(text, value));
$("source").value = INITIAL.source;
$("destination").value = INITIAL.destination;
for (const helper of INITIAL.helpers)
  $("helper").add(new Option(helper, helper));
$("editorEndpoint").value = INITIAL.editor_endpoint;
$("editorFile").value = INITIAL.editor_file;
$("breakdownEndpoint").add(new Option("Local legacy export", "local"));
$("breakdownEndpoint").value = INITIAL.breakdown_endpoint;
$("breakdownFile").value = INITIAL.breakdown_file;
$("breakdownDestination").value = INITIAL.breakdown_destination;
$("srcVersion").textContent = "source " + INITIAL.version;
$("projectRoot").textContent = INITIAL.project_root;
$("lanHost").value = INITIAL.lan_editor.host;
let lanConnected = false,
  lanBusy = false,
  lanGeneration = 0;
function showLanSetup(state) {
  lanConnected = state.connected;
  $("lanSetupStatus").textContent = state.connected
    ? `Connected to ${state.host}:${state.port} · editor ${state.editing ? "open" : "closed at connection"}`
    : "Disconnected · connect explicitly to a compatible Training editor";
  lanControls();
}
function lanControls() {
  $("lanConnect").disabled = busy || lanBusy || lanConnected || offlineSmoke;
  $("lanDisconnect").disabled =
    busy || offlineSmoke || (!lanConnected && !lanBusy);
  for (const id of ["lanHost", "lanToken"])
    $(id).disabled = busy || lanBusy || lanConnected || offlineSmoke;
}
async function lanConnect() {
  if (busy || lanBusy || lanConnected || offlineSmoke) return;
  const generation = lanGeneration;
  lanBusy = true;
  lanControls();
  try {
    const result = await api("/api/lan", {
      operation: "connect",
      host: $("lanHost").value,
      port: 4244,
      transport: "udp",
      token: $("lanToken").value,
    });
    if (generation === lanGeneration) lanConnected = !!result.connected;
  } catch (e) {
    if (generation === lanGeneration) error(e.message);
  } finally {
    $("lanToken").value = "";
    lanBusy = false;
    await refresh();
    lanControls();
  }
}
async function lanDisconnect() {
  lanGeneration++;
  lanConnected = false;
  lanControls();
  try {
    await api("/api/lan", { operation: "disconnect" });
  } catch (e) {
    error(e.message);
  }
  await refresh();
}
showLanSetup(INITIAL.lan_editor);
function error(text) {
  const e = $("error");
  e.className = "";
  e.textContent = text;
  e.style.display = text ? "block" : "none";
}
async function api(path, data) {
  const response = await fetch(path, {
    method: data ? "POST" : "GET",
    headers: {
      "X-Workbench-Token": TOKEN,
      ...(data ? { "Content-Type": "application/json" } : {}),
    },
    ...(data ? { body: JSON.stringify(data) } : {}),
  });
  let result;
  try {
    result = await response.json();
  } catch (_) {
    throw Error(
      response.ok
        ? "Workbench returned an invalid JSON response."
        : `Request failed (HTTP ${response.status}).`,
    );
  }
  if (!response.ok)
    throw Error(result.error || `Request failed (HTTP ${response.status}).`);
  return result;
}
function settings() {
  if (!["standard", "diagnostic"].includes($("diagnosticStage").value))
    throw Error("Choose Standard or Diagnostic.");
  return {
    version: $("release").value.trim(),
    target: $("target").value,
    cargo_home: $("cargo").value,
    diagnostic: $("diagnosticStage").value === "diagnostic",
    ready: $("ready").checked,
    replace_fighters: $("replaceFighters").checked,
    replace_config: $("replaceConfig").checked,
    replace_menu: $("replaceMenu").checked,
    switch1_host: $("switch1Host").value,
    switch2_host: $("switch2Host").value,
    switch1_port: $("switch1Port").value,
    switch2_port: $("switch2Port").value,
  };
}
function operationControls() {
  for (const b of document.querySelectorAll("[data-run],#bump,#close"))
    b.disabled = busy;
  for (const input of document.querySelectorAll("input,select,textarea"))
    if (
      !["outputFilter", "outputWrap", "outputFollow", "historyFilter"].includes(
        input.id,
      )
    )
      input.disabled = busy;
  $("editorFighter").disabled = busy || !editorLoadId;
  $("editorOpen").disabled = busy || !editorLoadId || !$("editorFighter").value;
  $("editorText").disabled = busy || !editorFighter;
  $("editorPreview").disabled = busy || !editorFighter;
  $("editorSave").disabled = busy || !editorPlan;
  $("commit").disabled = busy || !planId;
  $("breakdownCommit").disabled = busy || !breakdownPlan;
  lanControls();
}
async function run(action, extra = {}) {
  if (offlineSmoke) {
    error(
      "Offline smoke mode: operations and device connections are disabled by the server.",
    );
    return;
  }
  if (busy || runPending || lanBusy) return;
  error("");
  try {
    if (["ship", "upload"].includes(action) && !$("ready").checked)
      throw Error(
        "Close Smash and open FTP on selected Switches. Then check the ready box.",
      );
    if (["ship", "upload"].includes(action)) {
      const selected = [
        ["replaceFighters", "all local fighter TOMLs"],
        ["replaceConfig", "config.toml (shared settings + templates)"],
        ["replaceMenu", "menu.json preferences"],
      ]
        .filter(([id]) => $(id).checked)
        .map(([, label]) => label);
      if (
        !confirm(
          `Upload and verify ${$("diagnosticStage").value === "diagnostic" ? "Diagnostic (independent feature switches; all default off; ATTACK experimental; may recover saved files)" : "Standard"} on selected Switches?\n\n` +
            (selected.length
              ? "Then REPLACE from local sources: " +
                selected.join(", ") +
                ". Selected files are backed up; unselected files stay untouched. Legacy sequences are not migrated."
              : "Configuration and menu files remain untouched."),
        )
      )
        return;
    }
    const request = { ...settings(), ...extra, action };
    runPending = true;
    busy = true;
    stateGeneration++;
    operationControls();
    lastOut = "";
    resetConsoleOutput("");
    $("operationConsole").open = true;
    await api("/api/run", request);
  } catch (e) {
    error(e.message);
  } finally {
    if (runPending) {
      runPending = false;
      await refresh();
    }
  }
}
$("release").addEventListener("keydown", (event) => {
  if (event.key === "Enter") {
    event.preventDefault();
    run("ship");
  }
});
function bump() {
  const match = $("release")
    .value.trim()
    .match(/^(\d+)\.(\d+)\.(\d+)$/);
  if (!match) {
    error("Use a version like 2.2.5 before bumping.");
    return;
  }
  $("release").value = `${match[1]}.${match[2]}.${Number(match[3]) + 1}`;
  error("");
}
function transferSettings() {
  return {
    source: $("source").value,
    destination: $("destination").value,
    source_file: $("sourceFile").value,
    destination_file: $("destinationFile").value,
    fighter: $("fighter").value.trim(),
    include_menu: $("includeMenu").checked,
  };
}
function invalidate() {
  planId = null;
  preview = null;
  $("commit").disabled = true;
  $("preview").style.display = "none";
}
for (const id of [
  "source",
  "destination",
  "sourceFile",
  "destinationFile",
  "fighter",
  "includeMenu",
])
  $(id).addEventListener("input", invalidate);
for (const [endpoint, file] of [["source", "sourceFile"], ["destination", "destinationFile"]])
  $(endpoint).addEventListener("change", () => {
    $(file).value = $(endpoint).value === "local"
      ? INITIAL.file
      : "/ultimate/kirby_assist";
    invalidate();
  });
function previewTransfer() {
  invalidate();
  run("preview", transferSettings());
}
function validateFile() {
  if ($("source").value !== "local" && $("destination").value !== "local") {
    error(
      "Select a Computer file source or destination to validate a local file.",
    );
    return;
  }
  run("validate", {
    file:
      $("source").value === "local"
        ? $("sourceFile").value
        : $("destinationFile").value,
  });
}
function commitTransfer() {
  if (!planId || !preview) return;
  if (preview.requires_ready && !$("ready").checked) {
    error(
      "Close Smash on involved Switches and check the shared FTP readiness box under Build & releases.",
    );
    return;
  }
  if (
    confirm(
      `Replace ${preview.destination}?\n\n${preview.description}\n\nThis overwrites the selected saved data. A recovery backup is kept.\n\nContinue?`,
    )
  )
    run("commit", { plan_id: planId, confirmed: true });
}
function runHelper() {
  const name = $("helper").value,
    args = $("arguments").value;
  let confirmed = false;
  const imports = name === "sequence_sources.py" &&
    Array.from(args.matchAll(/(?:^|\s)["']?(--[A-Za-z-]+)(?==|\s|["']|$)/g))
      .some((match) => "--import-file".startsWith(match[1]));
  if (
    (["sync_sequences.py", "upload_sequences.py"].includes(name) || imports) &&
    !["--help", "-h"].includes(args.trim())
  ) {
    confirmed = confirm(
      `Run ${name} ${args}?\n\n${imports ? "This can replace repository fighter sources." : "This can replace saved sequences."} Confirm the direction, fighter and destination before continuing.`,
    );
    if (!confirmed) return;
  }
  run("helper", { helper: name, arguments: args, confirmed });
}
function editorSettings() {
  return {
    editor_endpoint: $("editorEndpoint").value,
    editor_file: $("editorFile").value,
  };
}
function editorInvalidate() {
  editorPlan = null;
  $("editorSave").disabled = true;
  $("editorDiff").style.display = "none";
}
function editorLoad() {
  if (busy || lanBusy) return;
  editorLoadId = editorFighter = editorBaseline = null;
  $("editorFighter").replaceChildren();
  $("editorFighter").disabled = true;
  $("editorOpen").disabled = true;
  $("editorText").value = "";
  $("editorText").disabled = true;
  $("editorPreview").disabled = true;
  editorInvalidate();
  run("editor-load", editorSettings());
}
function editorClearFighter() {
  editorFighter = editorBaseline = null;
  $("editorText").value = "";
  $("editorText").disabled = true;
  $("editorPreview").disabled = true;
  editorInvalidate();
}
function editorOpenFighter() {
  if (busy || !editorLoadId || !$("editorFighter").value) return;
  editorClearFighter();
  run("editor-fighter", { fighter: $("editorFighter").value });
}
function editorPreviewEdit() {
  if (
    busy ||
    !editorLoadId ||
    !editorFighter ||
    editorFighter !== $("editorFighter").value
  )
    return;
  editorInvalidate();
  run("editor-preview", {
    fighter: editorFighter,
    text: $("editorText").value,
  });
}
function editorRevert() {
  if (editorBaseline === null) return;
  $("editorText").value = editorBaseline;
  editorInvalidate();
  run("editor-discard");
}
function editorCommit() {
  if (!editorPlan) return;
  if (editorPlan.requires_ready && !$("ready").checked) {
    error(
      "Close Smash on that Switch and check the shared FTP readiness box under Build & releases.",
    );
    return;
  }
  const c = editorPlan.changes;
  if (
    confirm(
      `Save ${editorPlan.fighter} to ${editorPlan.destination}?\n\n${c.added.length} added, ${c.changed.length} changed, ${c.removed.length} deleted sections.\n\nOther fighters and universal settings are preserved. A recovery backup is kept.\n\nContinue?`,
    )
  )
    run("editor-commit", { plan_id: editorPlan.plan_id, confirmed: true });
}
function drawDiff(text) {
  const target = $("editorDiff");
  target.replaceChildren();
  target.style.display = "block";
  if (!text) {
    target.textContent = "No textual change in this fighter.";
    return;
  }
  for (const line of text.split("\n")) {
    const span = document.createElement("span");
    span.textContent = line + "\n";
    if (line.startsWith("+") && !line.startsWith("+++")) span.className = "add";
    else if (line.startsWith("-") && !line.startsWith("---"))
      span.className = "del";
    else if (
      line.startsWith("@@") ||
      line.startsWith("---") ||
      line.startsWith("+++")
    )
      span.className = "hdr";
    target.append(span);
  }
}
function applyResult(state) {
  if (state.result_id === lastResultId) return;
  lastResultId = state.result_id;
  const result = state.result;
  if (!result) return;
  if (state.action === "lan-editor-configure") {
    showLanSetup(result);
  } else if (state.action === "editor-load") {
    editorLoadId = result.load_id;
    $("editorFighter").replaceChildren();
    for (const name of result.fighters)
      $("editorFighter").add(new Option(name, name));
    if (result.fighters.includes(INITIAL.editor_fighter))
      $("editorFighter").value = INITIAL.editor_fighter;
    $("editorFighter").disabled = false;
    $("editorOpen").disabled = false;
    $("editorLoaded").textContent =
      `Loaded ${result.bytes.toLocaleString()} bytes from ${result.source} · ${result.fighters.length} fighters · SHA256 ${result.sha256.slice(0, 16)}…`;
  } else if (state.action === "editor-fighter") {
    editorFighter = result.fighter;
    editorBaseline = result.text;
    $("editorText").value = result.text;
    $("editorText").disabled = false;
    $("editorPreview").disabled = false;
  } else if (state.action === "editor-preview") {
    editorPlan = result;
    $("editorSave").disabled = false;
    drawDiff(
      result.diff + (result.diff_truncated ? "\n… diff truncated …" : ""),
    );
  } else if (state.action === "editor-commit") {
    editorPlan = null;
    editorBaseline = $("editorText").value;
    $("editorSave").disabled = true;
    $("editorDiff").style.display = "none";
    $("editorLoaded").textContent =
      `Saved ${state.editor ? state.editor.source : ""} · reload to continue editing.`;
    if (state.editor) editorLoadId = state.editor.load_id;
  } else if (state.action === "breakdown-commit") {
    breakdownInvalidate();
    error("");
    $("error").className = "info";
    $("error").style.display = "block";
    $("error").textContent =
      `Wrote source files: ${result.created.length} new, ${result.updated.length} replaced, ${result.removed.length} removed.\nBackup: ${result.backup}`;
  }
}
for (const id of ["editorEndpoint", "editorFile"])
  $(id).addEventListener("input", () => {
    editorLoadId = null;
    $("editorFighter").replaceChildren();
    $("editorFighter").disabled = true;
    $("editorOpen").disabled = true;
    $("editorLoaded").textContent =
      "Source changed · read the selected file before editing.";
    editorClearFighter();
  });
$("editorFighter").addEventListener("input", editorClearFighter);
$("editorText").addEventListener("input", editorInvalidate);
function breakdownSettings() {
  return {
    breakdown_endpoint: $("breakdownEndpoint").value,
    breakdown_file: $("breakdownFile").value,
    breakdown_destination: $("breakdownDestination").value,
  };
}
function breakdownInvalidate() {
  breakdownPlan = null;
  $("breakdownCommit").disabled = true;
  $("breakdownPreview").style.display = "none";
}
function breakdownPreview() {
  breakdownInvalidate();
  run("breakdown-preview", breakdownSettings());
}
function breakdownCommitRun() {
  if (!breakdownPlan) return;
  const p = breakdownPlan,
    del = p.removed.length;
  if (
    confirm(
      `Write ${p.created.length + p.updated.length} source files under the repository fighters folder?\n\n` +
        `New ${p.created.length} · Replaced ${p.updated.length} · Deleted ${del} · Unchanged ${p.unchanged.length}\n\n` +
        (del
          ? `DELETES: ${p.removed.map((e) => e.fighter).join(", ")}\n\n`
          : "") +
        "Replaced files are backed up first.\n\nContinue?",
    )
  )
    run("breakdown-commit", { plan_id: p.plan_id, confirmed: true });
}
function drawBreakdown(p) {
  const t = $("breakdownPreview");
  t.replaceChildren();
  t.style.display = "block";
  const head = document.createElement("div");
  head.textContent = `${p.sections.toLocaleString()} sections · ${p.bytes.toLocaleString()} bytes · ${p.fighters} fighters\n`;
  t.append(head);
  for (const [label, key, cls] of [
    ["NEW", "created", "b-new"],
    ["REPLACED", "updated", "b-upd"],
    ["DELETED", "removed", "b-del"],
  ]) {
    if (!p[key].length) continue;
    const s = document.createElement("span");
    s.className = cls;
    s.textContent =
      `\n${label} (${p[key].length}): ` +
      p[key].map((e) => `${e.fighter}[${e.sections}]`).join(", ") +
      "\n";
    t.append(s);
  }
  const u = document.createElement("span");
  u.textContent = `\nUnchanged: ${p.unchanged.length}`;
  t.append(u);
}
for (const id of ["breakdownEndpoint", "breakdownFile", "breakdownDestination"])
  $(id).addEventListener("input", breakdownInvalidate);
function tab(name) {
  navigateWorkspace(name);
}
function shippedCards(target_el, shipped) {
  target_el.replaceChildren();
  for (const target of ["switch1", "switch2"]) {
    const record = shipped[target];
    const card = document.createElement("div");
    card.className = "shipped" + (record ? " live" : "");
    card.append(
      `${target === "switch1" ? "Switch 1" : "Switch 2"} · ${$(target + "Host").value}`,
    );
    const v = document.createElement("strong");
    v.textContent = record ? `${record.details.version} · ${record.details.build || "Standard"}` : "none verified";
    card.append(v);
    const when = document.createElement("span");
    when.textContent = record
      ? new Date(record.time).toLocaleString()
      : "no verified upload yet";
    card.append(when);
    target_el.append(card);
  }
}
function drawHistory(rows, shipped) {
  const signature = JSON.stringify([rows, shipped]);
  if (signature === lastHistory) return;
  lastHistory = signature;
  paintActivity(rows);
  $("historyRows").replaceChildren();
  shippedCards($("shipped"), shipped);
  shippedCards($("shippedMini"), shipped);
  for (const r of [...rows].reverse()) {
    const row = document.createElement("div");
    row.className = "history-row";
    row.dataset.search = JSON.stringify(r).toLowerCase();
    const meta = document.createElement("div");
    meta.className = "meta";
    const title = document.createElement("strong");
    title.textContent = [r.action, r.details.version, r.details.build, r.details.target]
      .filter(Boolean)
      .join(" · ");
    const detail = document.createElement("div");
    detail.textContent = `${r.status} · ${new Date(r.time).toLocaleString()}`;
    detail.className =
      r.status === "success" ? "ok" : r.status === "failed" ? "fail" : "";
    meta.append(title, detail);
    const button = document.createElement("button");
    button.textContent = "View operation output";
    button.className = "small";
    button.onclick = async () => {
      try {
        const result = await api("/api/log?id=" + encodeURIComponent(r.id));
        resetConsoleOutput(result.output);
        lastOut = null;
        $("operationConsole").open = true;
      } catch (e) {
        error(e.message);
      }
    };
    row.append(meta, button);
    $("historyRows").append(row);
  }
  filterHistory();
}
async function refresh() {
  if (polling) return;
  polling = true;
  const generation = stateGeneration;
  try {
    const state = await api("/api/state");
    if (runPending || generation !== stateGeneration) return;
    const wasBusy = busy;
    busy = state.busy;
    $("operationConsoleSummary").textContent =
      `Workbench operation output · ${busy ? "Working" : "Idle"}`;
    if (busy && !wasBusy) $("operationConsole").open = true;
    offlineSmoke = !!state.offline_smoke;
    showOfflineSmoke();
    $("status").textContent = state.status;
    $("badge").textContent = busy ? "Working" : "Idle";
    $("badge").classList.toggle("busy", busy);
    applyResult(state);
    operationControls();
    showLanSetup(state.lan_editor);
    const bform = breakdownSettings(),
      bmatch =
        state.breakdown &&
        Object.entries(state.breakdown.form).every(([k, v]) => bform[k] === v);
    breakdownPlan = bmatch ? state.breakdown : null;
    $("breakdownCommit").disabled = busy || !breakdownPlan;
    if (breakdownPlan) drawBreakdown(breakdownPlan);
    else $("breakdownPreview").style.display = "none";
    const form = transferSettings(),
      matches =
        state.preview &&
        Object.entries(state.preview.form).every(
          ([key, value]) => form[key] === value,
        );
    planId = matches ? state.plan_id : null;
    preview = matches ? state.preview : null;
    $("preview").style.display = preview ? "block" : "none";
    $("commit").disabled = busy || !planId;
    if (preview) {
      $("preview").style.display = "block";
      $("preview").textContent =
        `FROM  ${preview.source}\nTO    ${preview.destination}\n${preview.description}\n${preview.bytes.toLocaleString()} bytes · ${preview.files?.length ?? 1} selected files\n${(preview.files || []).map((f) => `${f.path} · SHA256 ${f.sha256}`).join("\n")}`;
    }
    if (lastOut !== null && lastOut !== state.output) {
      setConsoleOutput(state.output);
      lastOut = state.output;
    }
    if (busy && lastOut === null) lastOut = "";
    drawHistory(state.history, state.shipped);
    lanControls();
    updateHome(state);
  } catch (e) {
    busy = true;
    operationControls();
    $("status").textContent = "Workbench unavailable · operation state unknown";
    $("badge").textContent = "Unknown";
    $("badge").classList.remove("busy");
    error("Workbench connection: " + e.message);
    $("home-operation").textContent =
      "Workbench unavailable · operation state unknown";
  } finally {
    polling = false;
  }
}
async function closeApp() {
  if (busy) return;
  try {
    await api("/api/close", {});
    $("status").textContent = "Workbench closed. You can close this tab.";
    clearInterval(timer);
    for (const button of document.querySelectorAll("button"))
      button.disabled = true;
  } catch (e) {
    error(e.message);
  }
}
function filterHistory() {
  const query = $("historyFilter").value.trim().toLowerCase();
  for (const row of $("historyRows").children)
    row.hidden = !row.dataset.search.includes(query);
}
$("historyFilter").addEventListener("input", filterHistory);
initDashboard();
const timer = setInterval(refresh, 500);
refresh();
