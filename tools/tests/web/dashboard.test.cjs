const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { JSDOM } = require("../../workbench_ui/node_modules/jsdom");
function dashboard({ fetch, offlineSmoke = false } = {}) {
  const initial = {
    offline_smoke: offlineSmoke,
    version: "1.2.3",
    target: "all",
    helpers: [],
    fighters: ["kirby", "bowser"],
    editor_file: "/repo/fighters/kirby.toml",
    scope: "all",
    lan_editor: { connected: false },
    source: "local",
    destination: "local",
    editor_endpoint: "local",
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
  d.getElementById("helper").add(
    new w.Option("sync_sequences.py", "sync_sequences.py"),
  );
  d.getElementById("helper").value = "sync_sequences.py";
  d.getElementById("arguments").value = "--write";
  w.confirm = () => false;
  const before = calls.length;
  w.runHelper();
  assert.equal(calls.length, before);
  d.getElementById("arguments").value = "--help";
  w.runHelper();
  assert.equal(calls.at(-1).action, "helper");
  w.tab("ship");
  const version = d.getElementById("release").value;
  d.getElementById("release").value = "1.2.3";
  d.getElementById("projectVersion").click();
  assert.equal(d.getElementById("release").value, version);
  w.openFtpSettings();
  assert.equal(d.activeElement.id, "switch1Host");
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
  d.getElementById("target").value = "switch1";
  w.setConsoleOutput("previous operation log");
  d.getElementById("replaceConfig").checked = true;
  const first = w.run("ship");
  await w.run("build");
  assert.equal(d.getElementById("output").textContent, "");
  assert.equal(calls.length, 1);
  assert.equal(calls[0].data.action, "ship");
  assert.equal(calls[0].data.target, "switch1");
  assert.equal(d.getElementById("release").disabled, true);
  assert.equal(d.getElementById("editorSave").disabled, true);
  release({});
  await first;
  assert.ok(prompt.includes("switch1 at " + calls[0].data.switch1_host + ":" + calls[0].data.switch1_port));
  assert.ok(!prompt.includes("switch2 at"));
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
test("history cards and charts use actual outcomes, and timeline search hides unmatched runs", () => {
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
  w.drawHistory(rows, {});
  assert.equal(d.getElementById("runsSuccess").textContent, "1");
  assert.equal(d.getElementById("runsFailed").textContent, "1");
  assert.deepEqual(Array.from(charts[1].data.datasets[0].data), [1, 1, 0]);
  d.getElementById("historyFilter").value = "silent";
  w.filterHistory();
  assert.equal(
    [...d.getElementById("historyRows").children].filter((row) => !row.hidden)
      .length,
    1,
  );
  assert.equal(d.querySelectorAll("table").length, 0);
  w.close();
});
test("helper safety flags after argument termination never bypass confirmation", () => {
  const w = dashboard(),
    d = w.document,
    calls = [];
  w.run = (action, extra) => calls.push({ action, extra });
  d.getElementById("helper").add(
    new w.Option("sync_sequences.py", "sync_sequences.py"),
  );
  d.getElementById("helper").value = "sync_sequences.py";
  w.confirm = () => false;
  for (const args of [
    "-- --help",
    "-- --dry-run",
    "-- --verify-only",
    "--write --help",
  ]) {
    d.getElementById("arguments").value = args;
    w.runHelper();
  }
  assert.equal(calls.length, 0);
  d.getElementById("arguments").value = "--help";
  w.runHelper();
  assert.equal(calls.length, 1);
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
test("Training disconnect cannot resurrect a late connection response", async () => {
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
  const connect = w.lanConnect();
  await w.lanDisconnect();
  resolveConnect({ connected: true });
  await connect;
  assert.equal(w.document.getElementById("lanConnect").disabled, false);
  assert.equal(w.document.getElementById("lanDisconnect").disabled, true);
  w.close();
});
test("shared FTP group is reachable from editing and transfers without sending requests", () => {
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
      .querySelector('[onclick="openFtpSettings()"]')
      .click();
    assert.equal(d.querySelector(".tab.active").id, "ship");
    assert.equal(d.activeElement.id, "switch1Host");
  }
  assert.equal(
    d.getElementById("ready").closest("fieldset").id,
    "ftp-operations",
  );
  assert.equal(
    d.getElementById("switch1Host").closest("fieldset").id,
    "ftp-operations",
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
