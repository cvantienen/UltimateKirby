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
  pendingEditorAction = null,
  lastResultId = null;
$("release").value = INITIAL.version;
$("cargo").value = INITIAL.cargo_home;
$("sourceFile").value = INITIAL.source_file;
$("destinationFile").value = INITIAL.destination_file;
$("fighter").value = INITIAL.fighter;
let servers;
const isFtp = (name) => name.startsWith("ftp-");
const mcpNames = (list = servers) => Object.keys(list).filter((name) => !isFtp(name));
function updateServers(next) {
  if (JSON.stringify(servers) === JSON.stringify(next)) return;
  const names = Object.keys(next), grouped = mcpNames(next);
  if (!servers || JSON.stringify(Object.keys(servers)) !== JSON.stringify(names)) {
    const defaults = {
      target: INITIAL.target || "",
      source: INITIAL.source || "local",
      destination: INITIAL.destination || "local",
      editorEndpoint: INITIAL.editor_endpoint || "local",
    };
    for (const [id, initial] of Object.entries(defaults)) {
      const select = $(id);
      const selected = servers ? select.value : isFtp(initial) ? "" : initial;
      select.replaceChildren(id === "target"
        ? new Option("Choose FTP or Switch MCP", "")
        : new Option("Computer", "local"));
      if (id === "target") {
        select.add(new Option("FTP · enter IP address", "direct"));
        if (grouped.length) select.add(new Option("All MCP servers", "all"));
      }
      const editor = id === "editorEndpoint";
      if (editor) select.options[0].text = "Computer · non-live";
      for (const name of names) {
        const label = id === "target" ? `${isFtp(name) ? "FTP" : "Switch MCP"} · ${name}` : name;
        select.add(new Option(editor ? label + " · non-live" : label, name));
      }
      if (editor) select.add(new Option("Live Editor · TCP", "live"));
      if (id === "destination" && grouped.length) select.add(new Option("All MCP servers", "both"));
      select.value = selected;
      if (select.selectedIndex < 0) {
        if (id !== "target") select.add(new Option("Choose an endpoint", ""));
        select.value = "";
      }
      if (servers && !select.value && selected) select.dispatchEvent(new Event("input"));
    }
    if (servers) invalidate();
  }
  if (servers) $("ready").checked = false;
  servers = next;
  $("servers").replaceChildren();
  if (!names.length) $("servers").textContent = "No named servers configured. Use FTP by IP address for uploads.";
  for (const name of names) {
    const card = document.createElement("div");
    card.className = servers[name] === "Ready" ? "server ready" : "server";
    const title = document.createElement("strong"), status = document.createElement("span");
    title.textContent = name;
    status.textContent = servers[name];
    card.append(title, status);
    $("servers").append(card);
  }
}
$("ftpHost").value = INITIAL.ftp_host || "";
$("ftpPort").value = INITIAL.ftp_port || 5000;
for (const id of ["target", "ftpHost", "ftpPort"]) {
  $(id).addEventListener("input", () => {
    $("directFtp").hidden = $("target").value !== "direct";
    $("ready").checked = false;
  });
}
updateServers(INITIAL.servers || {});
$("directFtp").hidden = $("target").value !== "direct";
$("syncScope").value = INITIAL.scope;
$("fighterField").hidden = INITIAL.scope !== "fighter";
for (const id of INITIAL.fighters) $("fighterIds").append(new Option(id, id));
const localHelpers = ["build.py", "sequence_validation.py", "sequence_sources.py"];
for (const helper of INITIAL.helpers)
  if (localHelpers.includes(helper)) $("helper").add(new Option(helper, helper));
if ($("helper").options.length) $("helper").selectedIndex = 0;
$("editorFile").value = INITIAL.editor_file;
$("editorId").value = INITIAL.editor_file
  .split("/")
  .pop()
  .replace(/\.toml$/, "");
$("editorFile").addEventListener("input", () => {
  $("editorId").value = $("editorFile")
    .value.split("/")
    .pop()
    .replace(/\.toml$/, "");
});
function chooseFighterPath() {
  const root =
    $("editorEndpoint").value === "local"
      ? INITIAL.repo
      : "/ultimate/kirby_assist";
  $("editorFile").value =
    root + "/fighters/" + $("editorId").value.trim() + ".toml";
}
$("editorEndpoint").addEventListener("change", chooseFighterPath);
$("editorId").addEventListener("input", chooseFighterPath);
function syncLoadedFighter() {
  if (liveTarget() || !editorLoadId || !editorFighter || dirty())
    return showError("Save or revert your draft before syncing the file.");
  const local = $("editorEndpoint").value === "local";
  const destination = local ? mcpNames()[0] || "" : "local";
  if (local && !Object.keys(servers).length) return showError("No servers configured for transfer.");
  $("source").value = $("editorEndpoint").value;
  const path = $("editorFile").value;
  const standard = path.endsWith("/fighters/" + editorFighter + ".toml");
  $("sourceFile").value = standard
    ? path.slice(0, path.lastIndexOf("/fighters/"))
    : path;
  $("destination").value = destination;
  $("destinationFile").value =
    (local ? "/ultimate/kirby_assist" : INITIAL.repo) +
    (standard ? "" : "/fighters/" + editorFighter + ".toml");
  $("syncScope").value = "fighter";
  $("fighterField").hidden = false;
  $("fighter").value = editorFighter;
  invalidate();
  tab("sequences");
}
$("srcVersion").textContent = "source " + INITIAL.version;
$("projectRoot").textContent = INITIAL.project_root;
$("lanHost").value = INITIAL.lan_editor.host || "";
let liveSession = null,
  lanBusy = false,
  lanGeneration = 0,
  lanState = INITIAL.lan_editor,
  presetBusy = false;
function liveTarget() {
  return $("editorEndpoint").value === "live";
}
function openLiveEditor() {
  if (!liveSession || busy || presetBusy) return;
  if (!liveTarget()) {
    $("editorEndpoint").value = "live";
    $("editorEndpoint").dispatchEvent(new Event("input"));
    chooseFighterPath();
  }
  tab("editor");
}
function showLanSetup(state) {
  if (lanBusy) return;
  lanState = state;
  if (liveSession && (!state.connected || !state.editing || state.available === false)) {
    liveSession = null;
    if (liveTarget()) {
      editorLoadId = null;
      editorInvalidate();
      $("editorLoaded").textContent = "Live session ended. Draft retained. Reconnect and reload before saving.";
    }
  }
  const status = liveSession ? `Connected to ${state.host}:${state.port || 42421} · editing`
    : state.connected ? "Disconnect and reconnect to edit in this tab."
    : state.available === false ? "Live Editor unavailable" : "Disconnected";
  $("lanSetupStatus").textContent = $("liveStatus").textContent =
    [status, state.status].filter(Boolean).join(" · ");
  lanControls();
}
function lanControls() {
  const locked = busy || presetBusy || offlineSmoke;
  $("lanConnect").disabled = locked || lanBusy || lanState.connected || lanState.available === false;
  $("lanDisconnect").disabled = locked || (!lanState.connected && !lanBusy);
  $("lanOpen").disabled = locked || !liveSession;
  for (const id of ["lanHost", "lanToken"]) $(id).disabled = $("lanConnect").disabled;
  $("livePanel").hidden = !liveTarget();
  $("editorReadiness").hidden = liveTarget();
  $("editorFile").readOnly = liveTarget();
  $("loadFighter").disabled = locked || lanBusy || (liveTarget() && !liveSession);
}
async function lanConnect() {
  if ($("lanConnect").disabled) return;
  const host = $("lanHost").value.trim(), token = $("lanToken").value.trim();
  $("lanToken").value = "";
  if (!host || !/^[a-f0-9]{12}$/i.test(token))
    return showError("Enter the Switch address and the 12-character hexadecimal in-game token.");
  const generation = ++lanGeneration;
  stateGeneration++;
  lanBusy = true;
  showError("");
  operationControls();
  try {
    const result = await api("/api/lan", { operation: "connect", host, token });
    if (generation !== lanGeneration) return;
    if (!result.connected || !result.editing || typeof result.session !== "string" || !result.session)
      throw Error("Open Live Editor in-game and reconnect.");
    liveSession = result.session;
    lanState = { host, connected: true, editing: true };
  } catch (e) {
    if (generation === lanGeneration) showError(e.message);
  } finally {
    if (generation === lanGeneration) {
      stateGeneration++;
      lanBusy = false;
      showLanSetup(lanState);
      operationControls();
      await refresh();
    }
  }
}
async function lanDisconnect() {
  if ($("lanDisconnect").disabled) return;
  lanGeneration++;
  stateGeneration++;
  lanBusy = false;
  showLanSetup({ connected: false });
  lanBusy = true;
  operationControls();
  $("lanDisconnect").disabled = true;
  try {
    await api("/api/lan", { operation: "disconnect" });
  } catch (e) {
    showError(e.message);
  } finally {
    stateGeneration++;
    lanBusy = false;
    operationControls();
    await refresh();
  }
}
if (liveTarget()) chooseFighterPath();
showLanSetup(lanState);
function showError(text) {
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
  return {
    version: $("release").value.trim(),
    target: $("target").value,
    cargo_home: $("cargo").value,
    ready: $("ready").checked,
    replace_fighters: $("replaceFighters").checked,
    replace_config: $("replaceConfig").checked,
    backup: $("createBackup").checked,
  };
}
function operationControls() {
  for (const b of document.querySelectorAll("[data-run],#close"))
    b.disabled = busy;
  for (const input of document.querySelectorAll("input,select,textarea"))
    if (
      !["outputFilter", "outputWrap", "outputFollow", "historyFilter"].includes(
        input.id,
      )
    )
      input.disabled = busy;
  const locked = busy || presetBusy || lanBusy || offlineSmoke;
  for (const id of ["editorEndpoint", "editorId", "editorFile"]) $(id).disabled = locked;
  $("sequenceBuilder").disabled = locked || !editorLoadId;
  $("fighterPresets").hidden = !editorFighter;
  $("fighterPresets").disabled = locked;
  $("presetLoad").disabled = !editorLoadId || !$("presetChoice").value;
  $("presetRename").disabled = !$("presetChoice").value;
  $("revertFighter").disabled = locked || !editorLoadId;
  $("swapEndpoints").disabled = busy || $("destination").value === "both";
  $("syncFighter").hidden = liveTarget() || !editorLoadId;
  $("editorText").disabled = locked || !editorLoadId || !editorFighter;
  $("editorPreview").disabled = locked || !editorFighter || !editorLoadId;
  $("editorSave").disabled = locked || !editorPlan || !editorLoadId;
  $("commit").disabled = busy || !planId || !preview.changed_bytes;
  offlineControls();
  lanControls();
}
async function run(action, extra = {}) {
  if (offlineSmoke) {
    showError(
      "Offline smoke mode: operations and device connections are disabled by the server.",
    );
    return;
  }
  if (busy || runPending || lanBusy || presetBusy) return;
  showError("");
  try {
    const live = action.startsWith("editor-") && liveTarget();
    if (live && !liveSession) throw Error("Connect Live Editor first.");
    const request = live ? { ...extra, action } : { ...settings(), ...extra, action };
    if (["ship", "upload", "verify"].includes(action)) {
      if (request.target === "direct") {
        request.ftp_host = $("ftpHost").value.trim();
        request.ftp_port = $("ftpPort").valueAsNumber;
        if (!request.ftp_host || !Number.isInteger(request.ftp_port) || !$("ftpPort").validity.valid)
          throw Error("Enter the Switch’s private IPv4 address and FTP port (1–65535).");
      } else if (!request.target || (request.target === "all" ? !mcpNames().length : !Object.hasOwn(servers, request.target))) {
        throw Error("Choose FTP by IP address or a configured server first.");
      }
    }
    if (["ship", "upload"].includes(action)) {
      if (!request.ready)
        throw Error("Close Smash on selected Switches. Then check the ready box.");
      const devices = request.target === "direct" ? [`FTP ${request.ftp_host}:${request.ftp_port}`]
        : request.target === "all" ? mcpNames() : [request.target];
      const selected = [
        ["replaceFighters", "all packaged fighter TOMLs"],
        ["replaceConfig", "templates.toml if packaged (otherwise unchanged)"],
      ]
        .filter(([id]) => $(id).checked)
        .map(([, label]) => label);
      if (
        !confirm(
          (action === "ship" ? "Build a fresh package. " : "Use the existing package without rebuilding. ") +
            `Upload and verify Standard ${request.version} (libkirby_assist.nro + libgame_reader.nro) on ${devices.join(", ")}? Temporary transaction files will be removed.\n\n` +
            (selected.length
              ? "Then REPLACE from deployment/Standard: " +
                selected.join(", ") +
                (request.backup ? ". Recovery copies are kept outside the project; " : ". NO recovery backups will be created; ") +
                "unselected files stay untouched. Legacy sequences are not migrated."
              : "Fighter and template files remain untouched."),
        )
      )
        return;
    }
    pendingEditorAction = action.startsWith("editor-") ? action : null;
    runPending = true;
    busy = true;
    stateGeneration++;
    operationControls();
    lastOut = "";
    resetConsoleOutput("");
    await api("/api/run", request);
    if (!live && ["ship", "upload", "commit", "editor-commit"].includes(action)) {
      $("ready").checked = false;
      $("replaceFighters").checked = false;
      $("replaceConfig").checked = false;
    }
  } catch (e) {
    if (pendingEditorAction === "editor-commit" && liveTarget()) unacknowledgedSave();
    pendingEditorAction = null;
    showError(e.message);
  } finally {
    if (runPending) {
      runPending = false;
      await refresh();
    }
  }
}
$("projectVersion").addEventListener("click", () => {
  $("release").value = INITIAL.version;
  showError("");
});
function transferSettings() {
  return {
    source: $("source").value,
    destination: $("destination").value,
    source_file: $("sourceFile").value,
    destination_file: $("destinationFile").value,
    scope: $("syncScope").value,
    fighter:
      $("syncScope").value === "fighter" ? $("fighter").value.trim() : "",
  };
}
function invalidate() {
  planId = null;
  preview = null;
  $("commit").disabled = true;
  delete $("preview").dataset.complete;
  $("preview").style.display = "none";
}
for (const id of [
  "source",
  "destination",
  "sourceFile",
  "destinationFile",
  "fighter",
  "syncScope",
])
  $(id).addEventListener("input", invalidate);
function swapEndpoints() {
  if ($("destination").value === "both") return;
  for (const [a, b] of [
    ["source", "destination"],
    ["sourceFile", "destinationFile"],
  ])
    [$(a).value, $(b).value] = [$(b).value, $(a).value];
  invalidate();
}
$("syncScope").addEventListener("change", () => {
  $("fighterField").hidden = $("syncScope").value !== "fighter";
  for (const id of ["sourceFile", "destinationFile"])
    $(id).value = $(id).value.replace(/\/fighters\/[a-z0-9_]+\.toml$/, "");
  invalidate();
});
for (const [endpoint, file] of [
  ["source", "sourceFile"],
  ["destination", "destinationFile"],
])
  $(endpoint).addEventListener("change", () => {
    $(file).value =
      $(endpoint).value === "local"
        ? INITIAL.repo || INITIAL.file
        : "/ultimate/kirby_assist";
    $("swapEndpoints").disabled = busy || offlineSmoke || $("destination").value === "both";
    const other = $(
      endpoint === "source" ? "destinationFile" : "sourceFile",
    ).value;
    if (other && /\/fighters\/[a-z0-9_]+\.toml$/.test(other))
      $(file).value += "/fighters/" + other.split("/").pop();
    invalidate();
  });
function previewTransfer() {
  if (!$("source").value || !$("destination").value)
    return showError("Select a source and destination first.");
  if ($("syncScope").value === "fighter" && !$("fighter").value.trim())
    return showError("Choose the fighter to sync.");
  invalidate();
  run("preview", transferSettings());
}
function validateFile() {
  if ($("source").value !== "local" && $("destination").value !== "local") {
    showError(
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
  if (preview.form.destination === "both" && /\bftp-/i.test(preview.destination))
    return showError("Unexpected FTP destination. Preview an individual server instead.");
  if (preview.requires_ready && !$("ready").checked) {
    showError(
      "Close Smash on involved Switches and check the shared readiness box under Build & releases.",
    );
    return;
  }
  if (
    confirm(
      `Replace ${preview.form.destination === "both" ? mcpNames().join(", ") : preview.destination}?\n\n${preview.description}\n\nThis overwrites the selected saved data. Replaced files are backed up; temporary transfer files are removed.\n\nContinue?`,
    )
  )
    run("commit", { plan_id: planId, confirmed: true });
}
function runHelper() {
  const name = $("helper").value,
    args = $("arguments").value;
  if (!localHelpers.includes(name)) return showError("Choose a local helper first.");
  run("helper", { helper: name, arguments: args });
}
async function fighterPreset(operation) {
  if (busy || lanBusy || presetBusy || offlineSmoke || !editorFighter) return;
  const fighter = editorFighter, selected = $("presetChoice").value,
    name = $("presetName").value, text = $("editorText").value;
  const data = { operation: "preset-" + operation, fighter };
  if (operation === "save" || operation === "rename") {
    if (!/^[A-Za-z0-9][A-Za-z0-9 _-]{0,63}$/.test(name))
      return showError("Use 1–64 ASCII letters, digits, spaces, underscores or hyphens. Start with a letter or digit.");
    if (Array.from($("presetChoice").options).some((option) => option.value === name))
      return showError("That preset already exists. Choose a new name.");
    if (operation === "save") Object.assign(data, { name, text });
    else data.new_name = name;
  }
  if (operation === "load" || operation === "rename") {
    if (!selected) return showError("Select a preset first.");
    data.name = selected;
  }
  if (operation === "load" && (!editorLoadId || (dirty() && !confirm("Replace unsaved edits with this preset?")))) return;
  presetBusy = true;
  operationControls();
  showError("");
  try {
    const result = await api("/api/lan", data);
    if (editorFighter !== fighter) return;
    const choices = $("presetChoice");
    choices.replaceChildren(...result.presets.map((n) => new Option(n, n)));
    if (operation === "load") {
      if (!editorLoadId || text !== $("editorText").value || typeof result.text !== "string")
        throw Error("Draft or session changed. Preset not applied.");
      $("editorText").value = result.text;
      editorInvalidate();
      SequenceEditor.fromText();
    }
    const created = operation === "save" || operation === "rename";
    if (created) $("presetName").value = "";
    if (result.presets.includes(created ? name : selected)) choices.value = created ? name : selected;
    $("presetStatus").textContent = `${fighter} · ` + ({
      list: `${result.presets.length} local presets`, save: `Saved ${name} locally. Target unchanged.`,
      rename: `Renamed ${selected} to ${name}.`, load: `Switched draft to ${selected}. Target unchanged.`,
    })[operation];
  } catch (e) {
    showError(e.message);
  } finally {
    presetBusy = false;
    operationControls();
  }
}
function editorInvalidate() {
  editorPlan = null;
  $("editorSave").disabled = true;
  $("editorDiff").style.display = "none";
}
function dirty() {
  return editorBaseline !== null && $("editorText").value !== editorBaseline;
}
window.addEventListener("beforeunload", (e) => {
  if (dirty()) {
    e.preventDefault();
    e.returnValue = "";
  }
});
function editorLoad() {
  if (!$("editorEndpoint").value) return showError("Select an editor source first.");
  if (
    busy ||
    lanBusy || presetBusy ||
    (dirty() && !confirm("Discard unsaved edits and load this file?"))
  )
    return;
  editorInvalidate();
  const request = { editor_endpoint: $("editorEndpoint").value, editor_file: $("editorFile").value };
  if (liveTarget()) {
    if (!liveSession) return showError("Connect Live Editor first.");
    const fighter = $("editorId").value.trim();
    if (!/^[a-z0-9_]+$/.test(fighter)) return showError("Enter a valid fighter ID.");
    chooseFighterPath();
    Object.assign(request, { editor_file: $("editorFile").value, editor_fighter: fighter, live_session: liveSession });
  }
  return run("editor-load", request);
}
function editorPreviewEdit() {
  if (busy || presetBusy || !editorLoadId || !editorFighter) return;
  const invalid = $("sequenceBuilder").querySelector("input:invalid");
  if (invalid) {
    invalid.reportValidity();
    return;
  }
  editorInvalidate();
  return run("editor-preview", {
    load_id: editorLoadId,
    fighter: editorFighter,
    text: $("editorText").value,
  });
}
function editorRevert() {
  if (
    busy || presetBusy || !editorLoadId || editorBaseline === null ||
    (dirty() && !confirm("Revert all edits since the last load or save?"))
  )
    return;
  $("editorText").value = editorBaseline;
  SequenceEditor.fromText();
  editorInvalidate();
  run("editor-discard", { load_id: editorLoadId });
}
function editorCommit() {
  if (busy || presetBusy || !editorPlan || !editorLoadId) return;
  if (editorPlan.requires_ready && !$("ready").checked) {
    showError(
      "Close Smash on that Switch and check the shared readiness box under Build & releases.",
    );
    return;
  }
  const c = editorPlan.changes;
  const note = liveTarget() ? "Write this draft to the running game and wait for acknowledgement."
    : "Other fighters and templates are preserved. Replaced files are backed up; temporary transfer files are removed.";
  if (
    confirm(
      `Save ${editorPlan.fighter} to ${editorPlan.destination}?\n\n${c.added.length} added, ${c.changed.length} changed, ${c.removed.length} deleted sections.\n\n${note}\n\nContinue?`,
    )
  ) {
    const plan_id = editorPlan.plan_id;
    editorInvalidate();
    if (liveTarget()) $("editorLoaded").textContent = "Save requested. If not acknowledged, reconnect and reload to verify.";
    return run("editor-commit", { load_id: editorLoadId, plan_id, confirmed: true });
  }
}
function unacknowledgedSave() {
  editorLoadId = null;
  liveSession = null;
  editorInvalidate();
  $("editorLoaded").textContent = "No live save acknowledgement. Draft retained. Reconnect and reload to verify before saving again.";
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
  if (state.action === "editor-load") {
    if (liveTarget() && !liveSession) return;
    editorInvalidate();
    $("presetChoice").replaceChildren();
    $("presetName").value = "";
    editorLoadId = result.load_id;
    editorFighter = result.fighters[0];
    editorBaseline = (result.draft || "").replaceAll("\r\n", "\n");
    $("editorText").value = editorBaseline;
    $("editorLoaded").textContent = "Editing " + result.source;
    $("presetStatus").textContent = `${editorFighter} · Refresh to list local presets.`;
    SequenceEditor.load(result);
    operationControls();
  } else if (state.action === "editor-preview") {
    if (result.load_id !== editorLoadId || result.fighter !== editorFighter)
      return;
    if (!result.plan_id) return;
    editorPlan = result;
    $("editorSave").disabled = false;
    drawDiff(
      result.diff + (result.diff_truncated ? "\n… diff truncated …" : ""),
    );
  } else if (state.action === "editor-commit") {
    if (!editorLoadId) return;
    editorPlan = null;
    editorBaseline = $("editorText").value;
    $("editorSave").disabled = true;
    $("editorDiff").style.display = "none";
    $("editorLoaded").textContent =
      liveTarget() ? `Live save acknowledged · ${editorFighter}.` : `Saved ${state.editor ? state.editor.source : ""}.`;
    if (state.editor) editorLoadId = state.editor.load_id;
  } else if (state.action === "commit") {
    const rows = result.destinations || [result];
    $("preview").textContent = rows
      .map(
        (r) =>
          r.destination +
          " · " +
          (r.unchanged ? "Already identical" : "Verified · backup " + r.backup),
      )
      .join("\n");
    $("preview").dataset.complete = "true";
  }
}
for (const id of ["editorEndpoint", "editorFile", "editorId"])
  $(id).addEventListener("input", () => {
    editorLoadId = null;
    pendingEditorAction = null;
    operationControls();
    $("editorLoaded").textContent =
      "Source changed. Load the selected file before saving.";
    editorInvalidate();
  });
$("editorText").addEventListener("input", () => {
  editorInvalidate();
  SequenceEditor.fromText();
});
function shippedCards(target_el, shipped) {
  target_el.replaceChildren();
  for (const target of Object.keys(servers)) {
    const record = Object.hasOwn(shipped, target) && shipped[target];
    const card = document.createElement("div");
    card.className = "shipped" + (record ? " live" : "");
    card.append(target);
    const v = document.createElement("strong");
    v.textContent = record
      ? `${record.details.version} · ${record.details.build || "Standard"}`
      : "none verified";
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
  const signature = JSON.stringify([rows, shipped, Object.keys(servers)]);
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
    title.textContent = [
      r.action,
      r.details.version,
      r.details.build,
      r.details.target,
    ]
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
        $("operationConsole").scrollIntoView?.({ block: "nearest" });
      } catch (e) {
        showError(e.message);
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
    if (runPending || lanBusy || generation !== stateGeneration) return;
    busy = state.busy;
    offlineSmoke = !!state.offline_smoke;
    $("status").textContent = state.status;
    $("badge").textContent = busy ? "Working" : "Idle";
    $("badge").classList.toggle("busy", busy);
    updateServers(state.servers || {});
    showLanSetup(state.lan_editor);
    // The workbench state is shared by tabs. Only accept our own requested editor action.
    if (!busy) {
      if (pendingEditorAction === "editor-commit" && liveTarget() &&
          (state.action !== pendingEditorAction || !state.result)) {
        if (state.action === pendingEditorAction && state.lan_editor?.connected && liveSession) {
          editorInvalidate();
          $("editorLoaded").textContent = `Save not applied: ${state.status}. Draft retained. Reload if the SD file changed.`;
        } else unacknowledgedSave();
      }
      if (!state.action?.startsWith("editor-") || state.action === pendingEditorAction)
        applyResult(state);
      pendingEditorAction = null;
    }
    const form = transferSettings(),
      matches =
        state.preview &&
        Object.entries(state.preview.form).every(
          ([key, value]) => form[key] === value,
        );
    planId = matches ? state.plan_id : null;
    preview = matches ? state.preview : null;
    $("preview").style.display =
      preview || $("preview").dataset.complete ? "block" : "none";
    operationControls();
    showOfflineSmoke();
    if (preview) {
      const files = preview.files.filter((f) => f.status !== "unchanged");
      const lines = files.map((f) =>
        [
          f.device,
          f.status.toUpperCase(),
          f.path,
          f.bytes.toLocaleString() + " bytes",
        ]
          .filter(Boolean)
          .join(" · "),
      );
      $("preview").textContent = [
        preview.source + " → " + preview.destination,
        preview.description,
        files.length
          ? preview.changed_bytes.toLocaleString() + " bytes to copy"
          : "Already identical",
        ...lines,
      ].join("\n");
    }
    if (lastOut !== null && lastOut !== state.output) {
      setConsoleOutput(state.output);
      lastOut = state.output;
    }
    if (busy && lastOut === null) lastOut = "";
    drawHistory(state.history, state.shipped);
    updateHome(state);
  } catch (e) {
    if (runPending || lanBusy || generation !== stateGeneration) return;
    busy = true;
    operationControls();
    $("status").textContent = "Workbench unavailable · operation state unknown";
    $("badge").textContent = "Unknown";
    $("badge").classList.remove("busy");
    showError("Workbench connection: " + e.message);
    $("home-operation").textContent =
      "Workbench unavailable · operation state unknown";
  } finally {
    polling = false;
  }
}
async function closeApp() {
  if (busy || presetBusy || lanBusy || (dirty() && !confirm("Close the workbench with unsaved edits?")))
    return;
  try {
    await api("/api/close", {});
    stateGeneration++;
    $("status").textContent = "Workbench closed. You can close this tab.";
    clearInterval(timer);
    for (const button of document.querySelectorAll("button"))
      button.disabled = true;
  } catch (e) {
    showError(e.message);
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
