#!/usr/bin/env python3
"""Refresh fighter pages from file menus and canonical fighter facts, without building.

This deliberately supports only the static catalog syntax used in this repo.
Unknown expressions fail before any pages are written; it never executes Rust.
Keep authored notes outside the generated markers. Run --check to detect drift.
"""

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths

import argparse
import configparser
from functools import lru_cache
import json
from pathlib import Path
import re
from sequence_sources import assemble

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "crates/kirby_assist_core/src"
FIGHTERS = CORE / "fighters"
BEGIN = "<!-- BEGIN GENERATED FIGHTER REFERENCE -->"
END = "<!-- END GENERATED FIGHTER REFERENCE -->"
NAMES = {
    "captain": "Captain Falcon", "donkey": "Donkey Kong", "krool": "King K. Rool",
    "littlemac": "Little Mac", "pacman": "Pac-Man", "rob": "R.O.B.",
    "mr_game_and_watch": "Mr. Game & Watch", "bowser_jr": "Bowser Jr.",
    "dr_mario": "Dr. Mario", "rosalina_and_luma": "Rosalina & Luma",
    "ice_climbers": "Ice Climbers (Popo)", "ice_climbers_nana": "Ice Climbers (Nana)",
}

@lru_cache(maxsize=1)
def fighter_data_snapshot():
    snapshot = json.loads((ROOT / "data/Ultimate_stats.json").read_text())
    return {f["kind"]: f for f in snapshot["fighters"]}
ROWS = ["Neutral", "Jump", "Roll", "Attack", "Drop"]
CURRENT_AUTO_EVENTS = frozenset({
    "auto_roll", "auto_spot_dodge", "auto_air_dodge", "auto_shield_grab",
    "auto_grab_dodged", "auto_shield_backup",
})
SHORT_AUTO_EVENTS = CURRENT_AUTO_EVENTS


def trigger_label(trigger):
    if trigger == "auto_grab":
        raise ValueError("Retired auto_grab trigger; use a current reaction event")
    return trigger


def source(path):
    # Remove // comments only outside strings, preserving URLs/menu labels.
    return re.sub(r'"(?:\\.|[^"\\])*"|//[^\n]*',
                  lambda m: "" if m[0].startswith("//") else m[0], path.read_text())


def parse_profile_catalog(profile_source, kind_source):
    match = re.search(r"\bfighter_profiles!\s*\{([^}]*)\}", profile_source, re.S)
    if not match:
        raise ValueError("Missing fighter profile declarations")
    kinds = dict(re.findall(
        r"pub const (\w+): i32 = (0x[\da-fA-F]+|\d+);", kind_source
    ))
    profiles = {}
    for line in match[1].splitlines():
        if not line.strip():
            continue
        entry = re.fullmatch(
            r'\s*(\w+):\s*(\w+),\s*"(\w+)"(?:,\s*FIGHTER_KIND)?;\s*', line
        )
        if not entry:
            raise ValueError("Unsupported fighter profile declaration: " + line.strip())
        module, kind, name = entry.groups()
        if module in profiles:
            raise ValueError("Duplicate fighter profile: " + module)
        if kind not in kinds:
            raise ValueError("Unknown fighter kind: " + kind)
        profiles[module] = (name, int(kinds[kind], 0))
    if not profiles:
        raise ValueError("No registered fighter constructors found; refusing to erase fighter links")
    return profiles


@lru_cache(maxsize=1)
def profile_catalog():
    return parse_profile_catalog(source(FIGHTERS / "fighter_profiles.rs"),
                                 source(FIGHTERS / "fighter_kinds.rs"))


@lru_cache(maxsize=1)
def sequence_catalog():
    parser = configparser.RawConfigParser(strict=True)
    parser.read_string(assemble(ROOT / "deployment/ultimate/kirby_assist/sequences.txt").decode())
    return parser


def file_menu(module):
    name, _ = profile_catalog()[module]
    result = [{"selected": 0, "options": []} for _ in ROWS]
    for section in sequence_catalog().sections():
        parts = section.split(".")
        # Fighter policy sections and button recipes are not ledge-response rows.
        if len(parts) != 3 or parts[1] not in [r.lower() for r in ROWS]:
            continue
        fighter, situation, choice = parts
        if fighter != name: continue
        row = result[[r.lower() for r in ROWS].index(situation)]
        values = sequence_catalog()[section]
        if values.get("reaction", "off").split(":", 1)[0].strip() != "off":
            continue  # Assist rules are not manual ledge choices/defaults.
        if values.getboolean("default", fallback=False): row["selected"] = len(row["options"])
        row["options"].append({"id": choice, "name": values.get("name", choice).strip('"'),
                               "start_delay": values["start_delay"], "actions": values["actions"]})
    return result


def file_assists(module):
    name, _ = profile_catalog()[module]
    rules = []
    for section in sequence_catalog().sections():
        if section.split(".")[0] != name:
            continue
        values = sequence_catalog()[section]
        fields = values.get("reaction", "off").split(":")
        trigger_label(fields[0].strip())
        if fields[0].strip() == "off":
            continue
        simple = fields[0].strip() in SHORT_AUTO_EVENTS
        priority = 1 if simple else int(fields[6])
        rules.append((fields[0], priority, values.get("name", section).strip('"'), section))
    return sorted(rules, key=lambda r: (r[0], r[1]))


def title(module):
    return NAMES.get(module, module.replace("_", " ").title())


def render(module):
    source_name, kind = profile_catalog()[module]
    kind = str(kind)
    menu = file_menu(module)
    assert len(menu) == 5, module
    for row in menu:
        assert row["options"] and 0 <= row["selected"] < len(row["options"]), module
        assert len({c['id'] for c in row['options']}) == len(row['options']), module
    lines = ["# " + title(module), "", BEGIN, "",
             "[All fighters](../FIGHTERS.md) · [Controls](../CONTROLS.md)", "",
             "Native fighter kind **%s** (`%s`). This reference follows the canonical fighter data;" % (kind, module),
             "it is not a device-calibration result. Recipe text and native data are source snapshots,",
             "not your installed or unsaved menu state, native acceptance or runtime guarantees. No fighter-specific file loads during a match.", "",
             "## Saved ledge responses", "",
             "The unified menu starts hidden in every battle; **Minus** opens it. Training enables editing tools in the same menu.",
             "Up/Down selects a row; Left/Right cycles its",
             "choices. Activate the configured Ledge Assist binding to run selected responses; consult Controls for your layout. Bold choices are supplied file defaults, not Rust defaults.", "",
             "| Row | Saved choices, in menu order |", "| --- | --- |"]
    for name, row in zip(ROWS, menu):
        names = [choice['name'] for choice in row['options']]
        choices = ["**%s**" % name if index == row['selected'] else name
                   for index, name in enumerate(names)]
        lines.append("| %s | %s |" % (name, "; ".join(choices)))
    lines += ["", "These names are shown in the menu exactly as authored in the sequence file.",
              "Input timelines hand back control after their last step; the game decides acceptance.",
              "Selecting a choice never changes native moves, hitboxes, physics or animation speed.", "",
              "## Native move reference (not scheduling)", "",
              "These independent game facts do not schedule file inputs. They are inclusive animation-frame spans, not input-to-hit",
              "delays or proof that every phase of a multihit move stays active.", "",
              "| Move | Stored frames |", "| --- | --- |"]
    # Put assist lists beside, never inside, the manual ledge-choice table.
    marker = lines.index("## Native move reference (not scheduling)")
    assists = ["## Saved assist rules", "",
               "These are saved configuration records, not proof that a trigger is currently admitted.",
               "they are not selected ledge/button recipes. Auto react has one sequence per event;",
               "priority numbers describe dormant legacy rule lists, not live arbitration. `auto_grab` is rejected by the current parser; current automatic grabs require your shield. Vulnerable-ledge punishment is retired.", "",
               "Rich shield-pressure and universal held Defense policies are dormant, unlike active ledge guard/OOS.",
               "Known retired saved settings and helper bindings are rejected and require explicit migration;",
               "reserved schema positions do not make retired tuning names loadable or roundtrippable.", "",
               "| Assist trigger | Priority | Saved rule | Section |", "| --- | --- | --- | --- |"]
    rules = file_assists(module)
    for trigger, priority, label, section in rules:
        shown_priority = "—" if trigger in SHORT_AUTO_EVENTS else priority
        assists.append(f"| `{trigger_label(trigger)}` | {shown_priority} | {label} | `{section}` |")
    if not rules:
        assists.append("| — | — | No saved assist rules in the supplied master | — |")
    lines[marker:marker] = assists + [""]
    facts = fighter_data_snapshot().get(int(kind))
    if facts is None:
        raise ValueError(module + " has no matching Ultimate_stats.json record")
    moves_by_name = {}
    for move in facts["moves"]:
        moves_by_name.setdefault(move["name"], []).append(move)
    for move_name in ["Jab 1", "Neutral Air", "Forward Air", "Back Air", "Up Air", "Down Air",
                      "Forward Tilt", "Up Tilt", "Down Tilt", "Dash Attack", "Forward Smash",
                      "Up Smash", "Down Smash"]:
        matches = moves_by_name.get(move_name, [])
        if len(matches) != 1 or not matches[0]["active"]:
            continue
        move = matches[0]
        active = " / ".join(
            str(first) if first == last else f"{first}–{last}"
            for first, last in move["active"]
        )
        raw = move.get("raw", {})
        startup = raw.get("startup", "?")
        total = raw.get("totalframes", move.get("total") or "?")
        landing = raw.get("landinglag", move.get("landing_lag"))
        detail = f"{startup} start; active {active}; {total} total"
        if landing is not None:
            detail += f"; {landing} landing"
        lines.append(f"| {move_name} | {detail} |")
    lines += ["", "### Grab data", "", "| Setting | Fighter data |", "| --- | --- |"]
    for move_name, label in [("Grab", "Standing grab"), ("Dash Grab", "Dash grab"),
                             ("Pivot Grab", "Pivot grab")]:
        matches = moves_by_name.get(move_name, [])
        active = matches[0].get("active", []) if len(matches) == 1 else []
        startup = (f"frames {active[0][0]}–{active[-1][1]}"
                   if active else "Unknown")
        lines.append(f"| {label} | {startup} |")
    stats = {stat["key"]: stat["value"] for stat in facts["stats"]}
    lines.append(f"| Standing reach reference | {stats.get('grabs.grabrange', 'Unknown')} world units |")
    shield_grab = stats.get("outofshield.grabpostshieldstun", "Unknown")
    lines.append(f"| Shield-grab startup | {shield_grab} |")
    lines += ["", "Reach is an approximate root-based reference, not an animated grab/hurtbox model.",
              "The file decides whether to request an explicit range check. No native timing gate",
              "is inferred from this table; input delivery and the game's buffering rules still matter.", "",
              "## Execution and calibration", ""]
    table = {stat["key"]: stat["value"] for stat in facts["stats"]}
    section = ["## Baseline fighter stats", "",
               "From the canonical [Fighter Data catalog](../FIGHTER_DATA.md); baseline facts,",
               "not instance modifiers or a replacement for live observations.", "",
               "| Stat | Fighter data |", "| --- | --- |"]
    for key, label in [("weight.weight", "Weight"), ("walkspeed.walkspeed", "Walk speed"),
                       ("dashandrun.initialdash", "Initial dash"), ("dashandrun.runspeed", "Run speed"),
                       ("airspeed.airspeed", "Air speed"), ("gravityt.gravity", "Gravity"),
                       ("fallspeed.regularfall", "Fall speed"), ("fallspeed.fastfall", "Fast fall"),
                       ("jumpheight.shorthop", "Short-hop height"), ("jumpheight.fullhop", "Full-hop height")]:
        section.append("| %s | %s |" % (label, table.get(key, "Unknown")))
    lines[-2:-2] = section + [""]
    lines += [f"Option definitions and input delays come from `fighters/{source_name}.txt`, assembled into the Switch’s `sequences.txt`. Each option",
              "has an explicit `start_delay`; waits between actions are literal native frames.",
              "No compiled fighter recipe, adaptive-hop policy or native move window schedules them.", "",
              "| Situation / ID | Start delay | Ordered inputs |", "| --- | --- | --- |"]
    for situation, row in zip(ROWS, menu):
        for choice in row["options"]:
            lines.append("| %s / `%s` | %s | `%s` |" % (situation, choice["id"], choice["start_delay"], choice["actions"]))
    related = {"kirby": "KIRBY_YOSHI_LEDGE.md", "yoshi": "KIRBY_YOSHI_LEDGE.md",
               "samus": "SAMUS_LEDGE.md", "dark_samus": "SAMUS_LEDGE.md", "sonic": "SONIC_LEDGE.md",
               "krool": "KROOL_ISABELLE_LEDGE.md", "isabelle": "KROOL_ISABELLE_LEDGE.md",
               "pacman": "PACMAN_MAC_LEDGE.md", "littlemac": "PACMAN_MAC_LEDGE.md",
               "luigi": "FIGHTER_ADDITIONS.md", "captain": "FIGHTER_ADDITIONS.md"}
    if module in related:
        lines += ["", "See [this fighter's detailed execution notes](../%s) for configuration advice," % related[module],
                  "input distinctions and limitations."]
    if module.startswith("ice_climbers"):
        lines += ["", "Nana has a registered native identity, not an extra selectable fighter or partner",
                  "AI/desync tool. The selected-human controller checks still apply."]
    lines += ["", "Spacing, resource requirements, opponent steering, stage geometry and online",
              "input arrival still affect contact. There is no learned-delay compensation.",
              "Use the [diagnostic result card](../CALIBRATION_CARD.md),",
              "[execution/calibration](../FIGHTER_EXECUTION.md) and the",
              "[roster/data catalog notes](../NON_DLC_ROSTER.md)",
              "before treating an option as reliable in a particular setup.", "",
              "## Source and edits", "",
              "Paths are relative to the repository root:", "",
              "- Registration: `crates/kirby_assist_core/src/fighters/fighter_profiles.rs`.",
              "- Stats and move frames: `data/Ultimate_stats.json`.",
              "- Recipes and overrides: `deployment/ultimate/kirby_assist/fighters/<fighter>.txt`; universal settings/templates: `deployment/ultimate/kirby_assist/sequences.txt`.",
              "- Shared input runner: `crates/kirby_assist_core/src/policies/ledge_trap.rs`.",
              "", "[Adding a response](../FIGHTER_CONFIGS.md) explains registration and shared helpers.",
              "Recipes are saved file configuration. External file edits need a Smash restart;",
              "Rust/reference-data changes need a separately authorized build/install.",
              "Refresh this reference with `python3 tools/maintenance/update_fighter_docs.py` after catalog edits,",
              "only when deployment text and canonical data asset reads are authorized. Generation reads",
              "`data/Ultimate_stats.json`; it is not a documentation-only runtime check or device certification.", "", END]
    return "\n".join(lines) + "\n", int(kind)


def outputs():
    modules = list(profile_catalog())
    result, identities = {}, set()
    for module in modules:
        content, kind = render(module)
        assert kind not in identities, "Duplicate native kind"
        identities.add(kind)
        path = ROOT / "docs/fighters" / (module + ".md")
        if path.exists():
            old = path.read_text()
            if BEGIN not in old or END not in old: raise ValueError("Missing generated markers: " + str(path))
            generated = content[content.index(BEGIN):content.index(END) + len(END)]
            content = old[:old.index(BEGIN)] + generated + old[old.index(END) + len(END):]
        result[path] = content
    index = ["<!-- BEGIN INDIVIDUAL FIGHTER LINKS -->", "", "## Individual fighter pages", "",
             "Each registered fighter form has its own source-based reference, including",
             "all five file-authored lists, supplied defaults, input schedules and canonical fighter facts. These tables are repository snapshots, not live menu state.", "",
             "| Fighter | Fighter | Fighter |", "| --- | --- | --- |"]
    links = ["[%s](fighters/%s.md)" % (title(m), m) for m in sorted(modules, key=title)]
    for i in range(0, len(links), 3): index.append("| " + " | ".join((links[i:i+3] + [""] * 3)[:3]) + " |")
    index += ["", "<!-- END INDIVIDUAL FIGHTER LINKS -->"]
    hub = ROOT / "docs/FIGHTERS.md"
    old = hub.read_text()
    begin, end = index[0], index[-1]
    block = "\n".join(index)
    if begin in old:
        updated = old[:old.index(begin)] + block + old[old.index(end) + len(end):]
    else:
        updated = old.replace("## Choose a guide", block + "\n\n## Shared and detailed guides")
    result[hub] = updated
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Check without modifying pages")
    args = parser.parse_args()
    generated = outputs()  # Resolve/validate everything before modifying a page.
    changed = [p for p, text in generated.items() if not p.exists() or p.read_text() != text]
    if args.check and changed:
        raise SystemExit("Stale fighter docs: " + ", ".join(str(p.relative_to(ROOT)) for p in changed))
    if not args.check:
        for path in changed:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(generated[path])
    print("%s %d fighter pages and overview; %d changed." % ("Checked" if args.check else "Refreshed", len(generated)-1, len(changed)))


if __name__ == "__main__":
    main()
