const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { JSDOM } = require("../../workbench_ui/node_modules/jsdom");
function dashboard({ fetch, offlineSmoke = false, initial: overrides } = {}) {
  const initial = {
    offline_smoke: offlineSmoke,
    version: "1.2.3",
    target: "all",
    helpers: ["build.py"],
    servers: { silent: "Ready", diagnostic: "Unavailable", lab: "Ready" },
    fighters: ["kirby", "bowser"],
    editor_file: "/repo/fighters/kirby.toml",
    scope: "all",
    lan_editor: { connected: false },
    source: "local",
    destination: "local",
    editor_endpoint: "local",
    ...overrides,
  };
  const html = fs
    .readFileSync(path.join(__dirname, "../../workbench_ui/index.html"), "utf8")
    .replace("__TOKEN__", '"test"')
    .replace("__INITIAL__", JSON.stringify(initial));
  const dom = new JSDOM(html, {
    runScripts: "outside-only",
    url: "http://127.0.0.1:12345/",
  });
  const window = dom.window;
  window.setInterval = () => 1;
  window.fetch = fetch || (() => new Promise(() => {}));
  const vm = require("node:vm");
  vm.runInContext(
    fs.readFileSync(
      path.join(__dirname, "../../workbench_ui/vendor/lucide.js"),
      "utf8",
    ),
    dom.getInternalVMContext(),
  );
  vm.runInContext(
    fs.readFileSync(
      path.join(__dirname, "../../workbench_ui/vendor/chart.js"),
      "utf8",
    ),
    dom.getInternalVMContext(),
  );
  vm.runInContext(
    fs.readFileSync(
      path.join(__dirname, "../../workbench_ui/dashboard.js"),
      "utf8",
    ),
    dom.getInternalVMContext(),
  );
  vm.runInContext(
    [...window.document.scripts].find((script) =>
      /const TOKEN\s*=/.test(script.textContent),
    ).textContent,
    dom.getInternalVMContext(),
  );
  vm.runInContext(
    fs.readFileSync(path.join(__dirname, "../../workbench_ui/sequences.js"), "utf8"),
    dom.getInternalVMContext(),
  );
  vm.runInContext(
    fs.readFileSync(
      path.join(__dirname, "../../workbench_ui/operations.js"),
      "utf8",
    ),
    dom.getInternalVMContext(),
  );
  return window;
}
test("home hides redundant workspace heading and restores tool navigation", () => {
  const w=dashboard();
  w.tab('home');assert.equal(w.document.getElementById('workspace-heading').hidden,true);
  w.tab('workshop');assert.equal(w.document.getElementById('workspace-heading').hidden,false);
  assert.equal(w.document.querySelector('.tab.active').id,'editor');
  w.close();
});

test("persistent tool navigation remembers pages without starting operations", () => {
  const w = dashboard(), d = w.document;
  let requests = 0;
  w.api = async () => { requests++; return {}; };
  for (const button of d.querySelectorAll("#workbenchNav [data-page]")) {
    button.click();
    assert.equal(d.querySelector(".tab.active").id, button.dataset.page);
    assert.equal(button.getAttribute("aria-current"), "page");
    assert.equal(d.querySelectorAll("#workbenchNav .nav-tools .active").length, 1);
  }
  w.tab("sequences");
  w.tab("home");
  w.tab("workshop");
  assert.equal(d.querySelector(".tab.active").id, "sequences");
  w.toggleSidebar();
  assert.equal(d.getElementById("sidebarToggle").getAttribute("aria-expanded"), "false");
  w.toggleSidebar();
  assert.equal(d.getElementById("sidebarToggle").getAttribute("aria-expanded"), "true");
  assert.equal(requests, 0);
  w.close();
});
test("a late failed refresh cannot replace the closed Workbench status", async t => {
  let rejectRefresh;
  const w = dashboard({fetch: url => url === '/api/state'
    ? new Promise((_, reject) => { rejectRefresh = reject; })
    : Promise.resolve({ok:true, json:async () => ({})})});
  t.after(() => w.close());
  await w.closeApp();
  rejectRefresh(new Error('server stopped'));
  await new Promise(resolve => setImmediate(resolve));
  assert.match(w.document.getElementById('status').textContent, /Workbench closed/);
});

test("home activity shows recent outcomes as safe text and clears stale records", () => {
  const w = dashboard(), d = w.document;
  const history = Array.from({length: 4}, (_, index) => ({
    action: index === 3 ? "<img src=x onerror=alert(1)>" : "build",
    status: index === 2 ? "failed" : "success",
    time: "2026-12-14T12:00:00Z", details: {version: `1.0.${index}`},
  }));
  w.updateHome({busy: true, status: "Building", history, lan_editor: {connected: true}});
  assert.match(d.getElementById("home-operation").textContent, /Operation running/);
  assert.match(d.getElementById("home-activity-summary").textContent, /4 recorded operations · 1 failed/);
  assert.equal(d.querySelectorAll("#home-recent li").length, 3);
  assert.match(d.querySelector("#home-recent li").textContent, /1\.0\.3/);
  assert.equal(d.querySelector("#home-recent img"), null);
  w.updateHome({busy: false, status: "Ready", history: []});
  assert.equal(d.getElementById("home-recent").children.length, 0);
  assert.match(d.getElementById("home-activity-summary").textContent, /No recorded operations/);
  w.close();
});

test("grouped editing, transfer and release controls preserve preview and confirmation gates", async () => {
  const w = dashboard(),
    d = w.document,
    calls = [];
  w.run = (action, extra = {}) => calls.push({ action, extra });
  w.tab("editor");
  w.editorLoad();
  assert.equal(calls.at(-1).action, "editor-load");
  w.applyResult({
    result_id: "load",
    action: "editor-load",
    result: {
      load_id: "l",
      fighters: ["kirby"],
      bytes: 12,
      source: "local",
      sha256: "abc",
      draft: '[kirby.x.custom]\nstart_delay=0\nactions="a:1"\n',
    },
  });
  d.getElementById("editorText").value = "updated";
  w.editorPreviewEdit();
  assert.equal(calls.at(-1).action, "editor-preview");
  w.applyResult({
    result_id: "preview",
    action: "editor-preview",
    result: {
      plan_id: "p",
      load_id: "l",
      fighter: "kirby",
      destination: "local",
      requires_ready: false,
      diff: "+updated",
      changes: { added: [], changed: ["x"], removed: [] },
    },
  });
  w.confirm = () => false;
  const count = calls.length;
  w.editorCommit();
  assert.equal(calls.length, count);
  w.confirm = () => true;
  w.editorCommit();
  assert.equal(calls.at(-1).action, "editor-commit");
  assert.equal(calls.at(-1).extra.confirmed, true);
  d.getElementById("editorText").dispatchEvent(new w.Event("input"));
  w.editorCommit();
  assert.equal(calls.length, count + 1);
  w.tab("sequences");
  w.previewTransfer();
  assert.equal(calls.at(-1).action, "preview");
  assert.equal(d.getElementById("commit").disabled, true);
  w.commitTransfer();
  assert.equal(calls.at(-1).action, "preview");
  w.tab("helpers");
  d.getElementById("arguments").value = "--help";
  w.runHelper();
  assert.equal(calls.at(-1).action, "helper");
  w.tab("ship");
  const version = d.getElementById("release").value;
  d.getElementById("release").value = "1.2.3";
  d.getElementById("projectVersion").click();
  assert.equal(d.getElementById("release").value, version);
  w.openServerReadiness();
  assert.equal(d.activeElement.id, "ready");
  assert.equal(d.querySelector(".tab.active").id, "ship");
  w.close();
});
test("changing the fighter file invalidates loaded editor state", () => {
  const w = dashboard(), d = w.document, calls = [];
  w.run = (action, extra) => calls.push({action, extra});
  w.applyResult({result_id:"load",action:"editor-load",result:{
    load_id:"l",fighters:["kirby"],source:"local",
    draft:'[kirby.x.custom]\nstart_delay=0\nactions="a:1"\n',
  }});
  d.getElementById("editorFile").value = "/repo/fighters/bowser.toml";
  d.getElementById("editorFile").dispatchEvent(new w.Event("input"));
  w.editorPreviewEdit();
  assert.equal(calls.length, 0);
  assert.equal(d.getElementById("editorText").disabled, true);
  assert.match(d.getElementById("editorLoaded").textContent, /Source changed/);
  w.editorLoad();
  assert.equal(calls.at(-1).extra.editor_file, "/repo/fighters/bowser.toml");
  w.close();
});
test("automatic reactions are editable but never offered as manual slots", () => {
  const w = dashboard();
  const draft = '[kirby.auto_react.dodge]\nreaction="auto_roll:12:10"\nactions="wait:1"\n' +
    '[kirby.attack.manual]\nreaction="off:23:19"\nactions="a:1"\n';
  w.applyResult({ result_id: "load", action: "editor-load", result: {
    load_id: "l", fighters: ["kirby"], source: "local", draft,
  }});
  const builder = w.document.getElementById("sequenceBuilder");
  const control = (label) => [...builder.querySelectorAll("label")]
    .find((node) => node.firstChild.textContent === label)?.lastElementChild;
  assert.equal(control("Sequence").value, "kirby.attack.manual");
  assert.ok(control("Default for slot"));
  control("Sequence").value = "kirby.auto_react.dodge";
  control("Sequence").onchange();
  assert.equal(control("Default for slot"), undefined);
  assert.ok(!control("New sequence slot").querySelector('option[value="auto_react"]'));
  const distance = control("Max X distance");
  distance.value = "15";
  distance.oninput();
  assert.equal(w.document.getElementById("editorText").value, draft.replace(":12:", ":15:"));
  const undo = w.document.getElementById("sequenceUndo");
  assert.equal(undo.hidden, false);
  undo.click();
  assert.equal(w.document.getElementById("editorText").value, draft);
  assert.equal(w.document.getElementById("sequenceUndo").hidden, true);
  w.close();
});

test("recipe defaults clear built-in defaults only in the selected slot", () => {
  const w = dashboard();
  const text = '[kirby.x.normal]\nbuiltin="normal"\ndefault=true\n' +
    '[kirby.x.custom]\nstart_delay=0\nactions="a:1"\n' +
    '[kirby.y.normal]\nbuiltin="normal"\ndefault=true\n';
  const editor = w.eval("SequenceEditor");
  const updated = editor.setDefault(text, editor.tables(text)[0], true);
  assert.match(updated, /\[kirby.x.normal\]\nbuiltin="normal"\ndefault=false/);
  assert.match(updated, /\[kirby.x.custom\][\s\S]*default = true/);
  assert.ok(updated.endsWith('[kirby.y.normal]\nbuiltin="normal"\ndefault=true\n'));
  assert.equal(editor.tables(updated).length, 1);
  w.close();
});
test("build/upload lock immediately and start a new visible log after explicit readiness", async () => {
  const w = dashboard(),
    d = w.document,
    calls = [];
  let release;
  w.refresh = async () => {};
  let prompt;
  w.confirm = (message) => { prompt = message; return true; };
  w.api = async (path, data) => {
    calls.push({ path, data });
    return new Promise((resolve) => {
      release = resolve;
    });
  };
  await w.run("upload");
  assert.equal(calls.length, 0);
  assert.match(d.getElementById("error").textContent, /ready box/);
  d.getElementById("ready").checked = true;
  d.getElementById("target").value = "lab";
  w.setConsoleOutput("previous operation log");
  d.getElementById("replaceConfig").checked = true;
  const first = w.run("ship");
  await w.run("build");
  assert.equal(d.getElementById("output").textContent, "");
  assert.equal(calls.length, 1);
  assert.equal(calls[0].data.action, "ship");
  assert.equal(calls[0].data.target, "lab");
  assert.equal(d.getElementById("release").disabled, true);
  assert.equal(d.getElementById("editorSave").disabled, true);
  release({});
  await first;
  assert.ok(prompt.includes("on lab?"));
  assert.ok(!prompt.includes("diagnostic"));
  assert.equal(Object.keys(calls[0].data).some(key => /_(host|port)$/.test(key)), false);
  assert.equal(calls[0].data.backup, true);
  assert.equal(calls[0].data.replace_config, true);
  assert.equal(d.getElementById("replaceConfig").checked, false);
  assert.equal(d.getElementById("ready").checked, false);
  w.close();
});
test("a pre-operation state response cannot unlock a newly accepted run", async () => {
  let resolveState;
  const w = dashboard({
      fetch: () =>
        new Promise((resolve) => {
          resolveState = resolve;
        }),
    }),
    d = w.document;
  let writes = 0;
  w.api = async (path, data) => {
    if (data) writes++;
    return {};
  };
  await w.run("build");
  assert.equal(writes, 1);
  resolveState({
    ok: true,
    json: async () => ({
      busy: false,
      status: "Old idle state",
      output: "old log",
      history: [],
      shipped: {},
      lan_editor: { connected: false },
    }),
  });
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(d.getElementById("release").disabled, true);
  assert.equal(d.getElementById("output").textContent, "");
  await w.run("build");
  assert.equal(writes, 1);
  w.close();
});
test("compact console filters, freezes latest output and preserves literal log content", () => {
  const w = dashboard(),
    d = w.document;
  w.setConsoleOutput("build ok\nERROR <img src=x>\nlast line");
  d.getElementById("outputFilter").value = "error";
  d.getElementById("outputFilter").dispatchEvent(new w.Event("input"));
  assert.equal(d.getElementById("output").textContent, "ERROR <img src=x>");
  assert.equal(d.getElementById("output").children.length, 0);
  w.freezeConsole();
  w.setConsoleOutput("ERROR first");
  w.setConsoleOutput("ERROR latest");
  assert.equal(d.getElementById("output").textContent, "ERROR <img src=x>");
  w.freezeConsole();
  assert.equal(d.getElementById("output").textContent, "ERROR latest");
  assert.match(d.getElementById("outputMeta").textContent, /1 visible lines/);
  w.close();
});
test("copy selection is scoped to its log, and visible export uses filtered text", async () => {
  const w = dashboard(),
    d = w.document;
  let copied = "",
    exported;
  Object.defineProperty(w.navigator, "clipboard", {
    value: {
      writeText: async (value) => {
        copied = value;
      },
    },
  });
  w.URL.createObjectURL = (blob) => {
    exported = blob;
    return "blob:test";
  };
  w.URL.revokeObjectURL = () => {};
  w.HTMLAnchorElement.prototype.click = () => {};
  w.setConsoleOutput("first\nsecond");
  const range = d.createRange();
  range.selectNodeContents(d.getElementById("output"));
  w.getSelection().addRange(range);
  await w.copyLog("output", true);
  assert.equal(copied, "first\nsecond");
  w.getSelection().removeAllRanges();
  range.selectNodeContents(d.getElementById("status"));
  w.getSelection().addRange(range);
  copied = "";
  await w.copyLog("output", true);
  assert.equal(copied, "");
  d.getElementById("outputFilter").value = "second";
  w.renderConsole();
  await w.copyLog("output");
  assert.equal(copied, "second");
  w.downloadLog("output");
  assert.equal(exported.size, 6);
  w.close();
});
test("history refresh updates charts and requests the timeline only when data changes", () => {
  const w = dashboard(),
    d = w.document,
    charts = [];
  w.Chart = class {
    static defaults = { font: {} };
    constructor(element, config) {
      Object.assign(this, config);
      charts.push(this);
    }
    update() {}
  };
  const rows = [
    {
      id: "a",
      action: "build",
      status: "success",
      time: "2026-01-01",
      details: { version: "1.0.0" },
    },
    {
      id: "b",
      action: "upload",
      status: "failed",
      time: "2026-01-02",
      details: { version: "1.0.1", target: "silent" },
    },
  ];
  w.drawHistory([], {});
  const filter = d.getElementById("historyFilter");
  let updates = 0;
  filter.addEventListener("historyChanged", () => updates++);
  w.drawHistory(rows, {});
  assert.equal(updates, 1);
  w.drawHistory(rows, {});
  assert.equal(d.getElementById("runsSuccess").textContent, "1");
  assert.equal(d.getElementById("runsFailed").textContent, "1");
  assert.deepEqual(Array.from(charts[1].data.datasets[0].data), [1, 1, 0]);
  filter.value = "silent";
  w.drawHistory(rows, {});
  assert.equal(updates, 1);
  rows[1].status = "success";
  w.drawHistory(rows, {});
  assert.equal(updates, 2);
  assert.equal(filter.value, "silent");
  assert.equal(d.querySelectorAll("table").length, 0);
  w.close();
});
test("server changes refresh named choices, readiness and history without losing valid selections", async () => {
  const state = {busy: false, history: [], shipped: {}, lan_editor: {}, output: "",
    servers: {lab: "Ready", studio: "<b>offline</b>"}};
  const w = dashboard({fetch: async () => ({ok: true, json: async () => state})});
  const get = id => w.document.getElementById(id);
  const choices = id => Array.from(get(id).options, option => option.value);
  get("target").value = "lab";
  get("ready").checked = true;
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(get("target").value, "lab");
  assert.equal(get("ready").checked, false);
  assert.deepEqual(choices("target"), ["", "direct", "all", "lab", "studio"]);
  assert.deepEqual(choices("source"), ["local", "lab", "studio"]);
  assert.deepEqual(choices("editorEndpoint"), [...choices("source"), "live"]);
  assert.deepEqual(choices("destination"), ["local", "lab", "studio", "both"]);
  assert.equal(get("destination").lastChild.textContent, "All MCP servers");
  assert.match(get("servers").textContent, /<b>offline/);
  assert.equal(get("servers").querySelector("b"), null);
  assert.match(get("shipped").textContent, /studio/);
  get("destination").value = "both";
  get("destination").dispatchEvent(new w.Event("change"));
  assert.equal(get("swapEndpoints").disabled, true);
  assert.equal(w.transferSettings().destination, "both");
  w.close();
});
test("Docs opens separately and startup errors do not prevent local use", async () => {
  const url = "http://127.0.0.1:9876/";
  const online = dashboard({initial: {docs_url: url}});
  const link = online.document.getElementById("docs");
  assert.equal(link.hidden, false);
  assert.equal(link.href, url);
  assert.equal(link.target, "_blank");
  online.close();
  const w = dashboard({initial: {docs_url: null, docs_error: "port busy", servers: {}}});
  assert.equal(w.document.getElementById("docs").hidden, true);
  assert.match(w.document.getElementById("docsError").textContent, /port busy/);
  assert.equal(w.document.getElementById("editorEndpoint").value, "local");
  const actions = [];
  w.api = async (_, data) => actions.push(data.action);
  await w.run("verify");
  await w.run("build");
  assert.deepEqual(actions, ["build"]);
  w.close();
});
test("offline refresh keeps remote actions disabled and only exposes local helpers", async () => {
  const w = dashboard({offlineSmoke: true, initial: {helpers: ["device.py", "build.py"]},
    fetch: async () => ({ok: true, json: async () => ({offline_smoke: true, busy: false,
      history: [], shipped: {}, servers: {}, lan_editor: {}, output: ""})})});
  await new Promise(resolve => setImmediate(resolve));
  const d = w.document;
  assert.deepEqual(Array.from(d.querySelectorAll("#helper option"), option => option.value), ["build.py"]);
  assert.equal(d.querySelector("[data-run]:enabled"), null);
  assert.equal(d.getElementById("lanConnect").disabled, true);
  w.close();
});
test("all-server upload excludes FTP and respects the backup opt-out", async () => {
  const w = dashboard({initial: {destination: "ftp-lab", servers: {"ftp-lab": "Configured (FTP)", silent: "Ready", diagnostic: "Unavailable", lab: "Ready"}}}), d = w.document;
  d.getElementById("ready").checked = true;
  assert.equal(d.getElementById("destination").value, "");
  assert.equal(d.getElementById("destination").selectedOptions[0].textContent, "Choose an endpoint");
  d.getElementById("createBackup").checked = false;
  d.getElementById("replaceFighters").checked = true;
  let prompt, request;
  w.confirm = message => { prompt = message; return true; };
  w.api = async (_, data) => { request = data; };
  await w.run("upload");
  assert.match(prompt, /silent, diagnostic, lab/);
  assert.doesNotMatch(prompt, /ftp-lab/);
  assert.match(prompt, /NO recovery backups/);
  assert.equal(request.target, "all");
  assert.equal(request.backup, false);
  w.close();
});
test("local validation never uses a hidden remote endpoint file path", () => {
  const w = dashboard(),
    d = w.document,
    calls = [];
  w.run = (action, extra) => calls.push({ action, extra });
  d.getElementById("source").value = "silent";
  d.getElementById("destination").value = "diagnostic";
  d.getElementById("destinationFile").value = "stale-local-file";
  w.validateFile();
  assert.equal(calls.length, 0);
  assert.match(d.getElementById("error").textContent, /Computer file/);
  d.getElementById("destination").value = "local";
  w.validateFile();
  assert.equal(calls.at(-1).extra.file, "stale-local-file");
  w.close();
});
test("non-JSON API errors retain HTTP context and unavailable state blocks writes until recovery", async () => {
  const w = dashboard({
      fetch: async () => {
        throw Error("offline");
      },
    }),
    d = w.document;
  w.fetch = async () => ({
    ok: false,
    status: 503,
    json: async () => {
      throw Error("bad JSON");
    },
  });
  await assert.rejects(w.api("/api/run", {}), /HTTP 503/);
  await new Promise((resolve) => setImmediate(resolve));
  w.fetch = async () => {
    throw Error("offline");
  };
  await w.refresh();
  assert.equal(d.getElementById("release").disabled, true);
  assert.equal(d.getElementById("badge").textContent, "Unknown");
  let writes = 0;
  w.api = async (path, data) => {
    if (data) {
      writes++;
      return {};
    }
    return {
      busy: false,
      status: "Idle",
      output: "",
      history: [],
      shipped: {},
      lan_editor: { connected: false },
    };
  };
  await w.run("build");
  assert.equal(writes, 0);
  await w.refresh();
  assert.equal(d.getElementById("release").disabled, false);
  assert.equal(d.getElementById("badge").textContent, "Idle");
  w.close();
});
test("Live Editor disconnect cannot resurrect a late connection response", async () => {
  const w = dashboard();
  let resolveConnect;
  w.api = (path, data) =>
    data?.operation === "connect"
      ? new Promise((resolve) => {
          resolveConnect = resolve;
        })
      : Promise.resolve({});
  w.refresh = async () => {};
  w.document.getElementById("lanHost").value = "192.168.1.20";
  w.document.getElementById("lanToken").value = "012345ABCDEF";
  const connect = w.lanConnect();
  await w.lanDisconnect();
  resolveConnect({ connected: true, editing: true, session: "stale" });
  await connect;
  assert.equal(w.document.getElementById("lanConnect").disabled, false);
  assert.equal(w.document.getElementById("lanDisconnect").disabled, true);
  w.close();
});
test("shared MCP group is reachable from editing and transfers without sending requests", () => {
  const w = dashboard(),
    d = w.document;
  let requests = 0;
  w.api = async () => {
    requests++;
    return {};
  };
  for (const page of ["editor", "sequences"]) {
    w.tab(page);
    d.getElementById(page)
      .querySelector('[data-readiness]')
      .click();
    assert.equal(d.querySelector(".tab.active").id, "ship");
    assert.equal(d.activeElement.id, "ready");
  }
  assert.equal(
    d.getElementById("servers").closest("fieldset").id,
    "server-readiness",
  );
  assert.equal(
    d.getElementById("ready").closest("fieldset").id,
    "server-readiness",
  );
  assert.equal(
    d.querySelector("#workbenchNav a").getAttribute("href"),
    "/battle/",
  );
  assert.equal(requests, 0);
  w.close();
});
test("starting a run clears frozen output and opens its console immediately", async () => {
  const w = dashboard(),
    d = w.document;
  w.refresh = async () => {};
  w.api = async () => ({});
  w.setConsoleOutput("old");
  w.freezeConsole();
  w.setConsoleOutput("old pending");
  await w.run("build");
  assert.equal(d.getElementById("output").textContent, "");
  assert.equal(
    d.getElementById("outputFreeze").getAttribute("aria-pressed"),
    "false",
  );
  assert.equal(d.getElementById("operationConsole").tagName, "SECTION");
  w.setConsoleOutput("new");
  assert.equal(d.getElementById("output").textContent, "new");
  w.close();
});
test("static workspace removes monitoring and falls back from retired saved pages", () => {
  const w = dashboard(),
    d = w.document;
  assert.equal(d.querySelectorAll("#workbenchNav [data-section]").length, 3);
  assert.equal(d.querySelectorAll("#workbenchNav [data-page]").length, 6);
  assert.equal(d.querySelector(".tab.active").id, "home");
  for (const name of ["live", "connections", "telemetry", "gameLogs", "raw", "breakdown"]) {
    w.tab(name);
    assert.equal(d.querySelector(".tab.active").id, "home");
    assert.equal(d.getElementById(name), null);
  }
  const ids = [...d.querySelectorAll("[id]")].map((node) => node.id);
  assert.equal(new Set(ids).size, ids.length);
  w.close();
});

test("TCP live sessions bind load, preview and acknowledged save without release flags", async () => {
  const calls = [];
  const state = { busy: false, history: [], shipped: {}, output: "", servers: { "ftp-lab": "Ready" },
    lan_editor: { connected: false, available: true, port: 42421 } };
  const w = dashboard({fetch: async () => ({ok: true, json: async () => state})});
  await new Promise(resolve => setImmediate(resolve));
  const get = id => w.document.getElementById(id);
  assert.match(get("editorEndpoint").querySelector('[value="ftp-lab"]').text, /non-live/);
  w.api = async (path, data) => {
    if (path === "/api/state") return state;
    calls.push(JSON.parse(JSON.stringify(data)));
    if (data.operation === "connect") {
      state.lan_editor = {connected: true, editing: true, host: data.host, port: 42421};
      return {...state.lan_editor, session: "memory-only"};
    }
    if (data.operation === "disconnect") return state.lan_editor = {connected: false};
    if (data.operation === "preset-list") return {presets: []};
    assert.equal(path, "/api/run");
    state.action = state.result_id = data.action;
    state.result = {
      "editor-load": {load_id: "l", fighters: ["kirby"], source: "live", draft: "[kirby.settings]\ngrab_range=9\n"},
      "editor-preview": {load_id: "l", fighter: "kirby", plan_id: "p", destination: "live", requires_ready: false,
        changes: {added: [], changed: ["settings"], removed: []}, diff: "+grab_range=10"},
      "editor-commit": {saved: true},
    }[data.action];
    return {};
  };
  get("lanHost").value = "192.168.1.20";
  get("lanToken").value = "invalid";
  await w.lanConnect();
  assert.equal(calls.length, 0);
  get("lanToken").value = "012345abcDEF";
  await w.lanConnect();
  assert.deepEqual(calls[0], {operation: "connect", host: "192.168.1.20", token: "012345abcDEF"});
  assert.equal(get("lanToken").value, "");
  w.openLiveEditor();
  assert.equal(get("editorFile").readOnly, true);
  await w.editorLoad();
  assert.deepEqual(calls[1], {action: "editor-load", editor_endpoint: "live", editor_fighter: "kirby",
    editor_file: "/ultimate/kirby_assist/fighters/kirby.toml", live_session: "memory-only"});
  const range = get("sequenceBuilder").querySelector('input[type="number"]');
  range.value = "10";
  range.oninput();
  assert.equal(w.dirty(), true);
  await w.editorPreviewEdit();
  assert.deepEqual(calls.at(-1), {action: "editor-preview", load_id: "l", fighter: "kirby", text: "[kirby.settings]\ngrab_range=10\n"});
  w.confirm = () => true;
  await w.editorCommit();
  assert.deepEqual(calls.at(-1), {action: "editor-commit", load_id: "l", plan_id: "p", confirmed: true});
  assert.match(get("editorLoaded").textContent, /acknowledged/);
  assert.equal(w.dirty(), false);
  get("editorText").value += "# unsaved";
  await w.lanDisconnect();
  assert.equal(w.dirty(), true);
  assert.equal(get("editorPreview").disabled, true);
  assert.equal(get("loadFighter").disabled, true);
  assert.ok(!JSON.stringify({...w.localStorage}).includes("memory-only"));
  get("lanToken").value = "012345abcDEF";
  await w.lanConnect();
  w.confirm = () => false;
  await w.editorLoad();
  assert.equal(calls.at(-1).operation, "connect");
  assert.equal(get("editorPreview").disabled, true);
  w.confirm = () => true;
  await w.editorLoad();
  get("editorText").value += "# verify";
  await w.editorPreviewEdit();
  const api = w.api;
  w.api = async (path, data) => {
    if (data?.action === "editor-commit") throw Error("Timeout");
    return api(path, data);
  };
  await w.editorCommit();
  assert.match(get("editorLoaded").textContent, /No live save acknowledgement/);
  assert.equal(get("editorSave").disabled, true);
  assert.equal(get("editorPreview").disabled, true);
  assert.equal(w.dirty(), true);
  w.close();
});

test("local presets save the full draft, rename and switch without writing a fighter", async () => {
  const w = dashboard(), calls = [], get = id => w.document.getElementById(id);
  const draft = '[kirby.settings]\nenabled=true # keep\n[kirby.x.combo]\nactions="a:1"\n';
  w.api = async (path, data) => {
    assert.equal(path, "/api/lan");
    calls.push(JSON.parse(JSON.stringify(data)));
    if (data.operation === "preset-list") return {presets: []};
    if (data.operation === "preset-load") return {presets: ["Second"], text: draft.replace("a:1", "a:2")};
    return {presets: [data.new_name || data.name]};
  };
  w.applyResult({result_id: "load", action: "editor-load", result: {load_id: "l", fighters: ["kirby"], source: "local", draft}});
  await w.fighterPreset("list");
  get("sequenceBuilder").querySelector('input[type="checkbox"]').click();
  for (const invalid of ["-First", "é", "a".repeat(65), "a/b"]) {
    get("presetName").value = invalid;
    await w.fighterPreset("save");
    assert.equal(calls.at(-1).operation, "preset-list");
  }
  get("presetName").value = "First";
  await w.fighterPreset("save");
  assert.deepEqual(calls.at(-1), {operation: "preset-save", name: "First", fighter: "kirby", text: draft.replace("true", "false")});
  assert.equal(w.dirty(), true);
  get("presetName").value = "First";
  await w.fighterPreset("save");
  assert.match(get("error").textContent, /already exists/);
  get("presetName").value = "Second";
  await w.fighterPreset("rename");
  assert.deepEqual(calls.at(-1), {operation: "preset-rename", name: "First", new_name: "Second", fighter: "kirby"});
  w.confirm = () => false;
  await w.fighterPreset("load");
  assert.equal(calls.at(-1).operation, "preset-rename");
  w.confirm = () => true;
  await w.fighterPreset("load");
  assert.deepEqual(calls.at(-1), {operation: "preset-load", name: "Second", fighter: "kirby"});
  assert.equal(get("editorText").value, draft.replace("a:1", "a:2"));
  assert.equal(get("sequenceBuilder").querySelector('input[type="checkbox"]').checked, true);
  assert.equal(get("editorSave").disabled, true);
  assert.equal(w.dirty(), true);
  w.close();
});


test("FTP-only servers require explicit selection and remain selectable", async () => {
  const ftp = "ftp-lab";
  const w = dashboard({initial: {servers: {[ftp]: "Configured (FTP)"}, target: ftp,
    source: ftp, destination: ftp, editor_endpoint: ftp}});
  const get = id => w.document.getElementById(id);
  assert.match(get("servers").textContent, /Configured \(FTP\)/);
  assert.equal(get("target").querySelector('[value="all"]'), null);
  assert.equal(get("destination").querySelector('[value="both"]'), null);
  for (const id of ["target", "source", "destination", "editorEndpoint"]) {
    assert.notEqual(get(id).value, ftp);
    get(id).value = ftp;
    assert.equal(get(id).value, ftp);
  }
  get("ready").checked = true;
  let request;
  w.confirm = text => text.includes(ftp);
  w.api = async (_, data) => { request = data; };
  await w.run("upload");
  assert.equal(request.target, ftp);
  w.close();
});

test('inherited fighter settings only become overrides on explicit request', () => {
  const w = dashboard(), d = w.document;
  const draft = '[kirby.x.custom]\nstart_delay=0\nactions="a:1"\n';
  w.applyResult({result_id:'load', action:'editor-load',result:{load_id:'l',fighters:['kirby'],source:'local',draft,
    settings:[{key:'grab_range',label:'Grab range',group:'Grab',min:1,max:40,base:12}]}});
  const number = d.querySelector('#sequenceBuilder details input[type=number]');
  number.value = '19';
  assert.equal(d.getElementById('editorText').value, draft);
  number.parentElement.querySelector('button').click();
  assert.match(d.getElementById('editorText').value, /\[kirby.settings\]\ngrab_range = 19/);
  w.close();
});

test('retired specialist fields stay in saved text without becoming editable actions', () => {
  const w = dashboard(), d = w.document;
  const draft = '[lucina.settings]\ncounter_startup=6\nreflect_default=true\ntilt_turn_down=true\n[lucina.y.old]\nbuiltin="counter_hold"\n';
  w.applyResult({result_id:'loaded', action:'editor-load', result:{load_id:'l', fighters:['lucina'], source:'local', counter_startup:6, draft}});
  const settings = d.getElementById('sequenceBuilder').textContent;
  assert.equal(d.getElementById('editorText').value, draft);
  assert.doesNotMatch(settings, /Counter startup|Reflect default|lucina\.y\.old/);
  assert.match(settings, /Tilt turn down/);
  assert.match(settings, /Hold to counter activates on frame 6\. Assign it to Y/);
  w.applyResult({result_id:'saved', action:'editor-load', result:{load_id:'m', fighters:['lucina'], source:'local',
    counter_startup:6, draft:draft + 'default=true\n'}});
  assert.match(d.getElementById('sequenceBuilder').textContent, /frame 6\. Saved on Y/);
  w.applyResult({result_id:'other', action:'editor-load', result:{load_id:'n', fighters:['mario'], source:'local',
    draft:'[mario.settings]\ntilt_turn_down=true\n'}});
  assert.doesNotMatch(d.getElementById('sequenceBuilder').textContent, /Hold to counter/);
  w.close();
});
