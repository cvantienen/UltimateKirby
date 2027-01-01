"use strict";
// The TOML draft is the only save buffer. Patch one property in one table,
// retaining unrelated settings, comments and table order.
const SequenceEditor = (() => {
  const slots = [
    "neutral",
    "jump",
    "roll",
    "attack",
    "drop",
    "x",
    "y",
    "dpad_up",
    "dpad_down",
    "dpad_left",
    "dpad_right",
    "l3",
    "r3",
  ];
  const measures = {
    "": "Horizontal (X)",
    y_: "Vertical (Y)",
    next_x_: "Predicted X (+1 frame)",
  };
  const refs = ["screen", "facing", "opponent"];
  const directions = [
    "opponent",
    "away_from_opponent",
    "facing",
    "backward",
    "inward",
    "outward",
    "saved_ledge",
    "away_from_ledge",
  ];
  const distance = /^enemy_(y_|next_x_)?(within|outside)$/;
  const title = (s) => s.replaceAll("_", " ").replace(/^./, (c) => c.toUpperCase());
  const property = (key) =>
    new RegExp(
      "^([ \\t]*" +
        key +
        '[ \\t]*=[ \\t]*)("(?:[^"\\\\]|\\\\.)*"|\\x27[^\\x27]*\\x27|[^#\\s]+)(?=[ \\t]*(?:#.*)?$)',
      "im",
    );
  function read(body, key, fallback) {
    const value = body.match(property(key))?.[2];
    if (value === undefined) return fallback;
    if (value.startsWith("'")) return value.slice(1, -1);
    if (value.startsWith('"')) return JSON.parse(value);
    return value === "true" || value === "false" ? value === "true" : Number(value.replaceAll("_", ""));
  }
  function sections(text) {
    const headers = [...text.matchAll(/^[ \t]*\[([^\]\n]+)\][ \t]*(?:#.*)?$/gm)];
    return headers.map((h, i) => {
      const start = h.index + h[0].length,
        end = headers[i + 1]?.index ?? text.length;
      return { id: h[1], start, end, body: text.slice(start, end) };
    });
  }
  function tables(text, includeBuiltins = false) {
    return sections(text)
      .filter(({ id }) => id.split(".").length === 3)
      .map((section) => {
        const [, slot, choice] = section.id.split("."),
          reaction = read(section.body, "reaction", "").split(":");
        return {
          ...section, slot, choice, reaction,
          automatic: slot === "auto_react" || !["", "off"].includes(reaction[0]),
          actions: read(section.body, "actions", null),
        };
      })
      .filter((t) => t.choice && (typeof t.actions === "string" ||
        includeBuiltins && typeof read(t.body, "builtin", null) === "string"));
  }
  function patch(text, table, changes) {
    let body = table.body;
    for (const [key, value] of Object.entries(changes)) {
      const re = property(key),
        encoded = JSON.stringify(value);
      if (re.test(body)) body = body.replace(re, (_, prefix) => prefix + encoded);
      else {
        if (new RegExp("^[ \\t]*" + key + "\\s*=", "im").test(body))
          throw Error("Edit this " + key + " value in TOML.");
        body = "\n" + key + " = " + encoded + (body || "\n");
      }
    }
    return text.slice(0, table.start) + body + text.slice(table.end);
  }
  function setDefault(text, table, value) {
    if (table.automatic) return text;
    for (const other of tables(text, true).reverse()) {
      if (other.automatic) continue;
      if (other.id === table.id) text = patch(text, other, { default: value });
      else if (value && table.slot === other.slot && read(other.body, "default", false))
        text = patch(text, other, { default: false });
    }
    return text;
  }
  function checkParts(token) {
    const [, condition, first = "0", second = "0"] = token.split(":");
    const match = condition.match(distance);
    return match
      ? {
          measure: match[1] || "",
          comparison: match[2],
          limit: first,
          wait: second,
        }
      : { condition, wait: first };
  }
  function checkPartsIfDistance(token) {
    if (!token?.startsWith("check:")) return;
    const c = checkParts(token);
    return c.comparison ? c : undefined;
  }
  function checkToken(c) {
    return c.condition
      ? "check:" + c.condition + ":" + c.wait
      : ["check", "enemy_" + c.measure + c.comparison, c.limit, c.wait].join(":");
  }
  let settingsSchema = [],
    counterStartup = null,
    presets = [],
    localTemplates = {},
    canonical = new Map(),
    selected = "",
    index = 0,
    undo = null,
    copied = "",
    pick = "";
  const draft = () => $("editorText").value;
  const el = (tag, text) => {
    const n = document.createElement(tag);
    if (text !== undefined) n.textContent = text;
    return n;
  };
  function button(parent, text, fn) {
    const b = el("button", text);
    b.type = "button";
    b.onclick = fn;
    parent.append(b);
    return b;
  }
  function field(parent, label, input) {
    const wrap = el("label", label);
    wrap.append(input);
    parent.append(wrap);
    return input;
  }
  function select(parent, label, choices, value, fn) {
    const s = el("select");
    const options = Array.isArray(choices) ? choices.map((v) => [v, title(v)]) : Object.entries(choices);
    if (!options.some(([key]) => key === value)) options.unshift([value, value]);
    for (const [key, text] of options) s.add(new Option(text, key));
    s.value = value;
    s.onchange = () => fn(s.value);
    return field(parent, label, s);
  }
  function number(parent, label, value, min, max, fn, step = 1) {
    const n = el("input");
    Object.assign(n, { type: "number", min, max, step, required: true, value });
    n.oninput = () => {
      editorInvalidate();
      if (n.validity.valid) fn(n.valueAsNumber);
    };
    field(parent, label, n);
  }
  function toggle(parent, label, value, fn) {
    const n = el("input");
    n.type = "checkbox";
    n.checked = value;
    n.onchange = () => fn(n.checked);
    field(parent, label, n);
  }
  function commit(text, redraw = true) {
    if (text === draft()) {
      if (redraw) render();
      return;
    }
    undo = { text: draft(), selected, index };
    $("editorText").value = text;
    editorInvalidate();
    if (redraw) render();
    else $("sequenceUndo").hidden = false;
  }
  function steps(t) {
    const saved = canonical.get(t.id);
    const raw = saved?.original === t.actions ? saved.steps : t.actions;
    return raw
      .split(",")
      .map((x) => x.trim())
      .filter(Boolean);
  }
  function load(result) {
    settingsSchema = result.settings || [];
    counterStartup = result.counter_startup ?? null;
    presets = result.presets || [];
    localTemplates = result.templates || {};
    canonical = new Map(
      tables(draft()).map((t) => [t.id, { original: t.actions, steps: result.steps?.[t.id] ?? t.actions }]),
    );
    selected = "";
    index = 0;
    undo = null;
    copied = "";
    pick = "";
    render();
  }
  function describe(token) {
    const [op, arg] = token.split(":");
    if (op === "check") {
      const c = checkParts(token);
      if (c.condition) return title(c.condition);
      return measures[c.measure] + " " + (c.comparison === "within" ? "≤" : "≥") + " " + c.limit;
    }
    if (op === "range")
      return arg === "fighter_range"
        ? "Wait for grab reach"
        : arg === "fighter_range_instant"
          ? "Check grab reach now"
          : "Range · " + arg;
    const preset = presets.find((p) => p.token === token);
    return preset?.name || title(op) + (arg ? " · " + arg : "");
  }

  function editAction(parent, token, reaction, update) {
    const parts = token.split(":"),
      [op, arg] = parts;
    const set = (i, v, redraw = true) => {
      parts[i] = String(v);
      update(parts.join(":"), redraw);
    };
    const num = (i, label, min, max, step = 1) =>
      number(parent, label, parts[i], min, max, (v) => set(i, v, false), step);
    const axis = (i, label) => num(i, label, -1, 1, "any");
    const hold = (i, label = "Hold (frames)") => num(i, label, 1, 255);
    const strength = (i, min = 0, max = 1) => num(i, "Stick strength", min, max, "any");
    const gap = (i) => num(i, "Stop gap", 0, 60, "any");
    const ref = (i, label) => select(parent, label, refs, parts[i] || "screen", (v) => set(i, v));
    const direction = () =>
      select(parent, "Direction", reaction ? directions.slice(0, 4) : directions, arg, (v) => {
        if (op === "walk" && v !== "opponent") parts.length = 4;
        set(1, v);
      });
    const buttons = () => {
      const box = el("div");
      box.className = "seq-buttons";
      const chosen = new Set(arg === "none" ? [] : arg.split("+"));
      for (const key of ["a", "b", "x", "y", "l", "r", "zl", "zr"]) {
        const b = button(box, key.toUpperCase(), () => {
          if (chosen.has(key)) chosen.delete(key);
          else chosen.add(key);
          if (!chosen.size && (op === "tap" || op.endsWith("until_manual"))) {
            chosen.add(key);
            return;
          }
          set(1, [...chosen].join("+") || "none");
        });
        b.setAttribute("aria-pressed", chosen.has(key));
      }
      parent.append(box);
    };
    if (op === "check") {
      const c = checkParts(token);
      const change = (k, v, redraw) => {
        c[k] = v;
        update(checkToken(c), redraw);
      };
      if (!c.condition) {
        select(parent, "Measure", measures, c.measure, (v) => change("measure", v, true));
        select(
          parent,
          "Comparison",
          { within: "At most (≤)", outside: "At least (≥)" },
          c.comparison,
          (v) => change("comparison", v, true),
        );
        number(parent, "Distance", c.limit, 0, 100, (v) => change("limit", v, false), "any");
      }
      number(parent, "Wait limit (0 = now)", c.wait, 0, 255, (v) => change("wait", v, false));
      return;
    }
    switch (op) {
      case "input":
      case "facing_input":
      case "opponent_input":
      case "hold_until_manual":
      case "facing_hold_until_manual": {
        buttons();
        const manual = op.endsWith("manual"),
          reference = op.startsWith("facing") ? "facing" : op === "opponent_input" ? "opponent" : "screen";
        select(parent, "Stick reference", manual ? refs.slice(0, 2) : refs, reference, (r) =>
          set(0, (r === "screen" ? "" : r + "_") + (manual ? "hold_until_manual" : "input")),
        );
        if (arg !== "none" && reference !== "opponent")
          toggle(parent, "Until manual input", manual, (on) => {
            if (on) parts.pop();
            else parts.push("4");
            set(0, (reference === "facing" ? "facing_" : "") + (on ? "hold_until_manual" : "input"));
          });
        axis(2, "Left X");
        axis(3, "Left Y");
        if (!manual) hold(4);
        break;
      }
      case "controller_input":
        buttons();
        axis(2, "Left X");
        axis(3, "Left Y");
        axis(4, "Right X");
        axis(5, "Right Y");
        hold(6);
        parts[7] ??= "screen";
        parts[8] ??= "screen";
        ref(7, "Left reference");
        ref(8, "Right reference");
        break;
      case "tap": {
        const quick = {
          "a:0:0": "A",
          "b:0:0": "B",
          "x:0:0": "Jump",
          "r:0:0": "Grab",
          "zr:0:0": "Shield",
          "a:0.6:0": "Forward tilt",
          "a:0:0.6": "Up tilt",
          "a:0:-0.6": "Down tilt",
        };
        const chord = parts.slice(1, 4).join(":");
        select(parent, "Tap input", quick, chord, (v) => {
          parts.splice(1, 3, ...v.split(":"));
          update(parts.join(":"));
        });
        buttons();
        axis(2, "Left X");
        axis(3, "Left Y");
        hold(4, "Hold per tap");
        hold(5, "Release per tap");
        num(6, "Repeat for (frames)", 1, 3600);
        break;
      }
      case "stick":
      case "cstick":
        axis(1, "X");
        axis(2, "Y");
        hold(3);
        break;
      case "face":
        direction();
        break;
      case "walk":
        direction();
        num(2, "Distance", 0, 100, "any");
        strength(3, 0.1, 0.95);
        if (arg === "opponent") {
          toggle(parent, "Use stop gap", parts.length === 5, (on) => {
            if (on) parts.push("0");
            else parts.pop();
            update(parts.join(":"));
          });
          if (parts.length === 5) gap(4);
        }
        break;
      case "run":
        direction();
        num(2, "Distance", 0, 100, "any");
        break;
      case "drift":
        direction();
        strength(2);
        hold(3, "Duration");
        break;
      case "drift_to_opponent":
      case "walk_to_opponent":
        strength(1, 0.1, op === "walk_to_opponent" ? 0.95 : 1);
        hold(2, "Max frames");
        gap(3);
        break;
      case "chase_if_far":
        num(1, "Stop gap", 0, 100, "any");
        strength(2);
        hold(3, "Max frames");
        break;
      case "run_to_ledge":
        parts[3] ??= "1";
        parts[4] ??= "6";
        parts[5] ??= "180";
        num(1, "Inward offset", 0, 200, "any");
        strength(2, 0.3);
        num(3, "Tolerance", 0, 20, "any");
        num(4, "Brake distance", 0, 100, "any");
        num(5, "Timeout", 1, 3600);
        break;
      case "range":
        if (Number.isFinite(Number(arg))) num(1, "Maximum X distance", 0, 60, "any");
        break;
      case "wait":
        num(1, "Delay (frames)", 0, 255);
        break;
      case "shield_until_block":
        hold(1, "Max wait");
        break;
      case "shield_until_manual":
        button(parent, "Use timed shield", () => update("facing_input:zr:0:0:4"));
        break;
      default:
        if (!presets.some((p) => p.token === token)) {
          const raw = el("input");
          raw.value = token;
          raw.onchange = () => update(raw.value);
          field(parent, "Saved action", raw);
        }
    }
  }

  function render() {
    const host = $("sequenceBuilder");
    host.replaceChildren();
    host.hidden = !editorFighter;
    if (!editorFighter) return;
    try {
      workspace(host);
    } catch (e) {
      host.replaceChildren(el("p", "Check the raw TOML draft. " + e.message));
    }
  }
  function fighterSettings(host, sequences) {
    host.append(el("h3", "Fighter settings"));
    const groups = sections(draft()).filter((section) => !sequences.some((t) => t.id === section.id));
    const tableId = `${editorFighter}.settings`;
    const settings = groups.find(group => group.id === tableId);
    if (counterStartup) {
      const saved = groups.some(group => group.id.startsWith(editorFighter + ".y.") &&
        read(group.body, "builtin", null) === "counter_hold" && read(group.body, "default", false));
      const binding = saved ? "Saved on Y." : "Assign it to Y in the game menu.";
      host.append(el("p", `Hold to counter activates on frame ${counterStartup}. ${binding}`));
    }
    const inherited = settingsSchema.filter(({key}) => !property(key).test(settings?.body || ""));
    if (inherited.length) {
      const panel = el("details");
      panel.append(el("summary", `Inherited settings (${inherited.length})`));
      host.append(panel);
      const grids = new Map();
      for (const item of inherited) {
        if (!grids.has(item.group)) {
          const grid = el("div");
          grid.className = "seq-grid";
          grids.set(item.group, grid);
          panel.append(el("h4", item.group), grid);
        }
        const grid = grids.get(item.group);
        const override = (value) => {
          const text = draft();
          const current = sections(text).find(s => s.id === tableId);
          commit(current ? patch(text, current, {[item.key]: value}) :
            `${text.trimEnd()}\n\n[${tableId}]\n${item.key} = ${JSON.stringify(value)}\n`);
        };
        const control = item.toggle ? el("select") : el("input");
        if (item.toggle) {
          for (const value of [true, false]) control.add(new Option(value ? "On" : "Off", String(value)));
          control.value = String(!!item.base);
        } else {
          Object.assign(control, {type: "number", min: item.min, max: item.max, step: "any", value: item.base, required: true});
        }
        field(grid, item.label, control);
        control.title = item.hint;
        button(control.parentElement, "Override", () => {
          if (control.reportValidity()) override(item.toggle ? control.value === "true" : control.valueAsNumber);
        });
      }
    } else if (!groups.length) host.append(el("p", "No separate settings. Add settings in raw fighter TOML."));
    for (const group of groups) {
      const builtin = read(group.body, "builtin", null);
      if (["counter_hold", "counter_toggle"].includes(builtin)) continue;
      const panel = el("details"), grid = el("div");
      panel.open = group.id.endsWith(".settings");
      grid.className = "seq-grid";
      panel.append(el("summary", group.id), grid);
      host.append(panel);
      for (const [, key] of group.body.matchAll(/^[ \t]*([a-zA-Z0-9_-]+)[ \t]*=/gm)) {
        if (group.id === tableId && /^(counter_|reflect_)/.test(key)) continue;
        const value = read(group.body, key, null);
        const update = (v) => {
          const current = sections(draft()).find((s) => s.id === group.id);
          commit(patch(draft(), current, { [key]: v }), false);
        };
        if (typeof value === "boolean") toggle(grid, title(key), value, update);
        else if (Number.isFinite(value)) number(grid, title(key), value, "", "", update, "any");
        else if (typeof value === "string") {
          const input = field(grid, title(key), el("input"));
          input.value = value;
          input.oninput = () => update(input.value);
        } else grid.append(el("span", title(key) + " · edit in raw TOML"));
      }
    }
  }
  function workspace(host) {
    const all = tables(draft());
    fighterSettings(host, all);
    host.append(el("h3", "Sequences"));
    const t =
      all.find((t) => t.id === selected) ||
      all.find((t) => !t.automatic && !["neutral", "jump", "roll", "attack", "drop"].includes(t.slot)) ||
      all.find((t) => !t.automatic) ||
      all[0];
    selected = t?.id || "";
    const toolbar = el("div");
    toolbar.className = "actions";
    host.append(toolbar);
    const label = (t) => {
      const name = read(t.body, "name", t.choice);
      return title(t.slot) + " · " + name + (name !== t.choice ? " (" + t.choice + ")" : "");
    };
    if (t)
      select(toolbar, "Sequence", Object.fromEntries(all.map((t) => [t.id, label(t)])), selected, (v) => {
        selected = v;
        index = 0;
        render();
      });
    const slot = select(toolbar, "New sequence slot", slots, t?.automatic ? "x" : t?.slot || "x", () => {});
    function create(copy) {
      const choice = prompt("Sequence ID (lowercase letters, digits and underscores)");
      if (choice === null) return;
      const id = [editorFighter, slot.value, choice].join(".");
      if (!/^[a-z][a-z0-9_]*$/.test(choice) || draft().includes("[" + id + "]"))
        return showError("Enter a unique lowercase sequence ID.");
      const text =
        draft() +
        "\n[" +
        id +
        "]\nname = " +
        JSON.stringify(title(choice)) +
        "\nstart_delay = " +
        (copy ? read(t.body, "start_delay", 0) : 0) +
        "\nactions = " +
        JSON.stringify(copy ? steps(t).join(", ") : "wait:1") +
        "\n";
      const extra = {};
      if (copy)
        for (const k of ["timeout", "spatial_timeout", "ground_only", "while_held"]) {
          const v = read(t.body, k, null);
          if (v !== null && (k !== "while_held" || slots.indexOf(slot.value) >= 5)) extra[k] = v;
        }
      commit(patch(text, tables(text).at(-1), extra), false);
      selected = id;
      index = 0;
      render();
    }
    button(toolbar, "New sequence", () => create(false));
    if (t) button(toolbar, "Copy to slot", () => create(true));

    const settings = el("div");
    settings.className = "seq-grid";
    host.append(settings);
    function change(key, value, redraw = false) {
      const current = tables(draft()).find((a) => a.id === t.id);
      commit(patch(draft(), current, { [key]: value }), redraw);
    }
    const undoButton = button(toolbar, "Undo edit", () => {
      const old = undo;
      if (!old) return;
      undo = null;
      selected = old.selected;
      index = old.index;
      $("editorText").value = old.text;
      editorInvalidate();
      render();
    });
    undoButton.id = "sequenceUndo";
    undoButton.hidden = !undo;
    if (!t) return;
    const actions = steps(t),
      { reaction, automatic } = t;
    const name = el("input");
    name.value = read(t.body, "name", t.choice);
    name.maxLength = 64;
    name.required = true;
    name.oninput = () => {
      editorInvalidate();
      name.setCustomValidity(name.value.trim() ? "" : "Enter a sequence name.");
      if (name.value.trim()) change("name", name.value);
    };
    name.onchange = () => {
      const option = toolbar.querySelector("select")?.selectedOptions[0];
      if (option && name.value.trim())
        option.text = title(t.slot) + " · " + name.value + " (" + t.choice + ")";
    };
    field(settings, "Name", name);
    const timing = (k, label, min, fallback) =>
      number(settings, label, read(t.body, k, fallback), min, 3600, (v) => change(k, v));
    timing("start_delay", "Start delay", 0, 0);
    timing("timeout", "Sequence timeout", 1, 3600);
    if (actions.some((a) => /^(face:|walk:|run:|range:fighter_range$)/.test(a)))
      timing("spatial_timeout", "Movement / reach timeout", 1, 60);
    if (automatic) {
      field(settings, "Reaction", el("strong", title(reaction[0])));
      for (const [i, label] of [
        [1, "Max X distance"],
        [2, "Max height difference"],
      ])
        number(
          settings,
          label,
          reaction[i],
          0,
          100,
          (v) => {
            reaction[i] = v;
            change("reaction", reaction.join(":"));
          },
          "any",
        );
    } else {
      toggle(settings, "Stop if airborne", read(t.body, "ground_only", false), (v) =>
        change("ground_only", v),
      );
      if (slots.indexOf(t.slot) >= 5 || t.slot.startsWith("button"))
        toggle(settings, "Loop while held", read(t.body, "while_held", false), (v) =>
          change("while_held", v),
        );
      toggle(settings, "Default for slot", read(t.body, "default", false), (v) =>
        commit(
          setDefault(
            draft(),
            tables(draft()).find((s) => s.id === selected),
            v,
          ),
        ),
      );
    }
    const layout = el("div"),
      list = el("div"),
      form = el("div");
    layout.className = "seq-layout";
    list.className = "seq-steps";
    layout.append(list, form);
    host.append(layout);
    index = Math.min(index, Math.max(0, actions.length - 1));
    function drawSteps() {
      list.replaceChildren();
      list.append(el("strong", "Steps · " + actions.length + " / 32"));
      actions.forEach((a, i) => {
        const b = button(list, i + 1 + ". " + describe(a), () => {
          index = i;
          render();
        });
        b.setAttribute("aria-pressed", i === index);
      });
      const active = list.querySelector('[aria-pressed="true"]');
      if (active) list.scrollTop = Math.max(0, active.offsetTop - list.clientHeight / 2);
    }
    drawSteps();
    function saveSteps(next = index, redraw = true) {
      if (actions.length > 32) {
        showError("Sequences allow 32 expanded steps.");
        render();
        return;
      }
      index = next;
      change("actions", actions.join(", "), redraw);
      if (!redraw) {
        drawSteps();
        code.textContent = actions[index];
      }
    }
    const tools = el("div");
    tools.className = "actions";
    form.append(tools);
    const picker = el("select");
    const groups = new Map();
    for (const p of [...presets, { name: "Delay / wait", group: "Timing", token: "wait:1" }]) {
      if (automatic && p.ledge) continue;
      if (!groups.has(p.group)) {
        const group = el("optgroup");
        group.label = p.group;
        picker.append(group);
        groups.set(p.group, group);
      }
      const name = p.token.startsWith("check:enemy_within:")
        ? "Distance at most (≤)"
        : p.token.startsWith("check:enemy_outside:")
          ? "Distance at least (≥)"
          : p.token.startsWith("range:")
            ? describe(p.token)
            : p.name;
      groups.get(p.group).append(new Option(name, p.token));
    }
    const chosen = pick || actions[index];
    if (Array.from(picker.options).some((o) => o.value === chosen)) picker.value = chosen;
    picker.onchange = () => {
      pick = picker.value;
    };
    field(tools, "Action to insert or replace", picker);
    function insert(i, value) {
      actions.splice(i, 0, value);
      saveSteps(i);
    }
    button(tools, "Insert before", () => insert(index, picker.value));
    button(tools, "Insert after", () => insert(index + 1, picker.value));
    const replace = (token) => {
      const next = checkPartsIfDistance(token),
        old = checkPartsIfDistance(actions[index]);
      actions[index] = next && old ? checkToken({ ...old, comparison: next.comparison }) : token;
      saveSteps();
    };
    if (actions.length) button(tools, "Replace step", () => replace(picker.value));
    const code = el("code", actions[index] || "");
    form.append(code);
    const fields = el("div");
    fields.className = "seq-grid";
    form.append(fields);
    if (actions.length && !actions[index].startsWith("wait:")) {
      let hasDelay = /^wait:\d+$/.test(actions[index - 1]);
      const value = hasDelay ? actions[index - 1].split(":")[1] : 0;
      number(fields, "Delay before (frames)", value, 0, 255, (frames) => {
        if (hasDelay && frames) actions[index - 1] = "wait:" + frames;
        else if (hasDelay) {
          index--;
          actions.splice(index, 1);
        } else if (frames) {
          actions.splice(index, 0, "wait:" + frames);
          index++;
        } else return;
        hasDelay = frames > 0;
        saveSteps(index, false);
      });
    }
    if (actions.length)
      editAction(fields, actions[index], automatic, (token, redraw = true) => {
        actions[index] = token;
        saveSteps(index, redraw);
      });
    const edit = el("div");
    edit.className = "actions";
    form.append(edit);
    const move = (i) => {
      actions.splice(i, 0, ...actions.splice(index, 1));
      saveSteps(i);
    };
    if (index > 0) button(edit, "Move up", () => move(index - 1));
    if (index + 1 < actions.length) button(edit, "Move down", () => move(index + 1));
    if (actions.length) {
      button(edit, "Duplicate", () => insert(index + 1, actions[index]));
      button(edit, "Copy step", () => {
        copied = actions[index];
        render();
      });
      if (actions.length > 1)
        button(edit, "Delete step", () => {
          actions.splice(index, 1);
          saveSteps();
        });
    }
    if (copied) {
      button(edit, "Paste before", () => insert(index, copied));
      button(edit, "Paste after", () => insert(index + 1, copied));
    }
    const more = el("div");
    more.className = "actions";
    host.append(more);
    const templates = Object.entries(localTemplates).map(([name, actions]) => ({
      name: "Template · " + name,
      actions,
    }));
    const sources = [
      ...all
        .filter((a) => a.id !== selected)
        .map((a) => ({ name: label(a), actions: steps(a).join(", ") })),
      ...templates,
    ];
    if (sources.length) {
      const source = select(
        more,
        "Use steps from",
        Object.fromEntries(sources.map((s, i) => [String(i), s.name])),
        "0",
        () => {},
      );
      button(more, "Replace all steps", () => {
        if (confirm("Replace all steps in " + t.id + "?")) {
          index = 0;
          change("actions", sources[source.value].actions, true);
        }
      });
    }
    if (!automatic)
      button(more, "Delete sequence", () => {
        if (!confirm("Remove " + t.id + " from this draft?")) return;
        commit(draft().slice(0, draft().lastIndexOf("\n", t.start - 1) + 1) + draft().slice(t.end));
      });
  }
  function fromText() {
    undo = null;
    render();
  }
  return {
    load,
    render,
    fromText,
    tables,
    patch,
    checkToken,
    checkParts,
    setDefault,
  };
})();
