"use strict";
let consoleText = "",
  consoleFrozen = false,
  consolePending = null;
let activityChart = null,
  outcomeChart = null;
function visibleLog(text, filter) {
  const query = filter.trim().toLowerCase();
  return query
    ? text
        .split("\n")
        .filter((line) => line.toLowerCase().includes(query))
        .join("\n")
    : text;
}
function renderConsole() {
  const out = $("output");
  const bottom = out.scrollHeight - out.scrollTop - out.clientHeight < 40;
  const value = visibleLog(consoleText, $("outputFilter").value);
  // Leave a user's selection intact when polling has no visible changes.
  if (out.textContent !== value) out.textContent = value;
  if ($("outputFollow").checked && bottom) out.scrollTop = out.scrollHeight;
  $("outputMeta").textContent =
    `${value ? value.split("\n").length.toLocaleString() : 0} visible lines${consoleFrozen ? " · frozen" : ""}`;
}
function setConsoleOutput(value) {
  if (consoleFrozen) {
    consolePending = value;
    return;
  }
  consoleText = value;
  renderConsole();
}
function resetConsoleOutput(value) {
  consoleFrozen = false;
  consolePending = null;
  $("outputFreeze").textContent = "Freeze";
  $("outputFreeze").setAttribute("aria-pressed", "false");
  setConsoleOutput(value);
}
function freezeConsole() {
  consoleFrozen = !consoleFrozen;
  $("outputFreeze").textContent = consoleFrozen ? "Resume" : "Freeze";
  $("outputFreeze").setAttribute("aria-pressed", String(consoleFrozen));
  if (!consoleFrozen && consolePending !== null) {
    consoleText = consolePending;
    consolePending = null;
  }
  renderConsole();
}
async function copyLog(id, selected = false) {
  const selection = window.getSelection();
  const target = $(id);
  const value = selected
    ? selection &&
      target.contains(selection.anchorNode) &&
      target.contains(selection.focusNode)
      ? selection.toString()
      : ""
    : target.textContent;
  if (!value) {
    showError(
      selected
        ? "Select text inside this log first."
        : "No visible log text to copy.",
    );
    return;
  }
  try {
    await navigator.clipboard.writeText(value);
    $("status").textContent = selected
      ? "Selected log text copied"
      : "Visible log copied";
  } catch (_) {
    showError(
      "Clipboard unavailable. Select the log text and use your system Copy shortcut.",
    );
  }
}
function downloadLog(id) {
  const value = $(id).textContent;
  if (!value) {
    showError("No visible log text to export.");
    return;
  }
  const url = URL.createObjectURL(
    new Blob([value], { type: "text/plain;charset=utf-8" }),
  );
  const link = document.createElement("a");
  link.href = url;
  link.download = "workbench-visible.log";
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
function paintActivity(rows) {
  const completed = rows.filter((row) => row.status === "success").length;
  const failed = rows.filter((row) => row.status === "failed").length;
  $("runsTotal").textContent = rows.length.toLocaleString();
  $("runsSuccess").textContent = completed.toLocaleString();
  $("runsFailed").textContent = failed.toLocaleString();
  $("runsOther").textContent = (
    rows.length -
    completed -
    failed
  ).toLocaleString();
  const recent = rows.slice(-12);
  const totals = [completed, failed, rows.length - completed - failed];
  $("chartEmpty").hidden = rows.length > 0;
  $("activityCharts").hidden = rows.length === 0;
  if (!window.Chart || !rows.length) return;
  if (!activityChart) {
    Chart.defaults.color = "#b8b8b8";
    Chart.defaults.borderColor = "#303030";
    Chart.defaults.font.family = "system-ui";
    activityChart = new Chart($("activityChart"), {
      type: "bar",
      data: {
        labels: [],
        datasets: [
          {
            label: "Recorded operation",
            data: [],
            borderRadius: 4,
            backgroundColor: [],
          },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        animation: false,
        plugins: { legend: { display: false }, tooltip: { callbacks: {} } },
        scales: {
          y: { display: false, min: 0, max: 1.3 },
          x: {
            grid: { display: false },
            ticks: { maxRotation: 0, autoSkip: true, font: { size: 10 } },
          },
        },
      },
    });
    outcomeChart = new Chart($("outcomeChart"), {
      type: "doughnut",
      data: {
        labels: ["Success", "Failed", "Other"],
        datasets: [
          {
            data: totals,
            backgroundColor: ["#57dfb0", "#ff8396", "#bcbcbc"],
            borderWidth: 0,
            spacing: 3,
          },
        ],
      },
      options: {
        responsive: true,
        maintainAspectRatio: false,
        animation: false,
        cutout: "76%",
        plugins: {
          legend: {
            position: "bottom",
            labels: { boxWidth: 8, padding: 10, font: { size: 10 } },
          },
        },
      },
    });
  }
  // Keep tooltip records aligned with each update rather than the first render.
  activityChart.options.plugins.tooltip.callbacks.label = (context) => {
    const row = recent[context.dataIndex];
    return row
      ? `${row.action} · ${row.status} · ${new Date(row.time).toLocaleString()}`
      : "";
  };
  activityChart.data.labels = recent.map(
    (row) => row.details.version || row.action,
  );
  activityChart.data.datasets[0].data = recent.map(() => 1);
  activityChart.data.datasets[0].backgroundColor = recent.map((row) =>
    row.status === "success"
      ? "#57dfb0"
      : row.status === "failed"
        ? "#ff8396"
        : "#bcbcbc",
  );
  outcomeChart.data.datasets[0].data = totals;
  activityChart.update("none");
  outcomeChart.update("none");
}
const workspaceSections = {
  home: { label: "Home", pages: [] },
  workshop: {
    label: "Edit & transfer",
    pages: [
      ["editor", "Fighter editor"],
      ["sequences", "TOML transfers"],
      ["lanEditor", "Live Editor"],
    ],
  },
  releases: {
    label: "Build & releases",
    pages: [
      ["ship", "Build & upload"],
      ["history", "Release activity"],
      ["helpers", "Script tools"],
    ],
  },
};
const sectionPages = new Map(
  Object.entries(workspaceSections).flatMap(([section, info]) =>
    info.pages.map(([page]) => [page, section]),
  ),
);
const lastWorkspacePages = { workshop: "editor", releases: "ship" };
function navigateWorkspace(name) {
  const section = Object.hasOwn(workspaceSections, name)
    ? name
    : sectionPages.get(name);
  const current = section || "home";
  const page =
    current === "home"
      ? "home"
      : Object.hasOwn(workspaceSections, name)
        ? lastWorkspacePages[current]
        : name;
  if (current !== "home") lastWorkspacePages[current] = page;
  document.body.dataset.workspace = current;
  for (const button of document.querySelectorAll("#workbenchNav button")) {
    const active = button.dataset.page
      ? button.dataset.page === page
      : button.dataset.section === current;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  for (const panel of document.querySelectorAll(".tab"))
    panel.classList.toggle("active", panel.id === page);
  $("workspace-title").textContent = workspaceSections[current].label;
  $("workspace-heading").hidden = current === "home";
  const pages = $("workspace-pages");
  pages.replaceChildren();
  pages.hidden = current === "home";
  for (const [id, label] of workspaceSections[current].pages) {
    const button = document.createElement("button");
    button.textContent = label;
    button.classList.toggle("active", id === page);
    button.setAttribute("aria-current", id === page ? "page" : "false");
    button.onclick = () => tab(id);
    pages.append(button);
  }
  try {
    localStorage.setItem("wb-tab", page);
  } catch (_) {}
}
function openServerReadiness() {
  tab("ship");
  $("ready").focus();
  $("server-readiness").scrollIntoView?.({ block: "nearest" });
}
function buildSidebar() {
  for (const [section, info] of Object.entries(workspaceSections)) {
    if (!info.pages.length) continue;
    const group = document.createElement("div");
    group.className = "nav-tools";
    group.setAttribute("role", "group");
    group.setAttribute("aria-label", info.label + " tools");
    for (const [page, label] of info.pages) {
      const button = document.createElement("button");
      button.dataset.page = page;
      button.textContent = label;
      button.onclick = () => tab(page);
      group.append(button);
    }
    document.querySelector(`#workbenchNav [data-section="${section}"]`).after(group);
  }
}
function setSidebar(hidden) {
  document.body.classList.toggle("sidebar-hidden", hidden);
  $("sidebarToggle").setAttribute("aria-expanded", String(!hidden));
  try {
    localStorage.setItem("wb-sidebar-hidden", String(hidden));
  } catch (_) {}
}
function toggleSidebar() {
  setSidebar(!document.body.classList.contains("sidebar-hidden"));
}
function offlineControls() {
  if (!offlineSmoke) return;
  for (const button of document.querySelectorAll(
    "[data-run],#lanConnect,#lanDisconnect",
  ))
    button.disabled = true;
}
function showOfflineSmoke() {
  $("offline-smoke").hidden = !offlineSmoke;
  offlineControls();
}
function updateHome(state) {
  $("home-operation").textContent =
    `${state.busy ? "Operation running" : "No operation running"} · ${state.status}`;
  $("home-live").textContent = state.lan_editor?.connected
    ? (state.lan_editor.editing ? "Live Editor: connected · editing" : "Live Editor: connected · editor closed")
    : "Live Editor: disconnected";
  const rows = state.history || [];
  const failed = rows.filter((row) => row.status === "failed").length;
  $("home-activity-summary").textContent = rows.length
    ? `${rows.length.toLocaleString()} recorded operations · ${failed.toLocaleString()} failed`
    : "No recorded operations yet. Start with a workflow above.";
  const recent = $("home-recent");
  const signature = JSON.stringify(rows.slice(-3));
  if (recent.dataset.signature === signature) return;
  recent.dataset.signature = signature;
  recent.replaceChildren();
  for (const row of rows.slice(-3).reverse()) {
    const item = document.createElement("li");
    const title = document.createElement("strong");
    title.textContent = [row.action, row.details?.version].filter(Boolean).join(" · ");
    const outcome = document.createElement("span");
    outcome.textContent = `${row.status} · ${new Date(row.time).toLocaleString()}`;
    item.append(title, outcome);
    recent.append(item);
  }
}
function initDashboard() {
  if (INITIAL.docs_url && /^https?:\/\//i.test(INITIAL.docs_url)) {
    $("docs").href = INITIAL.docs_url;
    $("docs").hidden = false;
  } else if (INITIAL.docs_error) {
    $("docsError").textContent = "Docs unavailable: " + INITIAL.docs_error;
    $("docsError").hidden = false;
  }
  for (const button of document.querySelectorAll(
    '[onclick="openServerReadiness()"]',
  ))
    button.onclick = openServerReadiness;
  buildSidebar();
  for (const button of document.querySelectorAll("#workbenchNav [data-section]"))
    button.onclick = () => tab(button.dataset.section);
  let saved = "home";
  try {
    saved =
      new URLSearchParams(location.search).get("page") ||
      localStorage.getItem("wb-tab") ||
      "home";
    setSidebar(localStorage.getItem("wb-sidebar-hidden") === "true");
  } catch (_) {}
  navigateWorkspace(saved);
  showOfflineSmoke();
  if (window.lucide) lucide.createIcons();
  $("outputFilter").addEventListener("input", renderConsole);
  $("outputWrap").addEventListener("change", () =>
    $("output").classList.toggle("nowrap", !$("outputWrap").checked),
  );
  $("outputFollow").addEventListener("change", () => {
    if ($("outputFollow").checked)
      $("output").scrollTop = $("output").scrollHeight;
  });
  $("output").addEventListener("scroll", () => {
    $("outputFollow").checked =
      $("output").scrollHeight -
        $("output").scrollTop -
        $("output").clientHeight <
      40;
  });
}
