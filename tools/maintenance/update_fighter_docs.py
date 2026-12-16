#!/usr/bin/env python3
"""Refresh the fighter index and downloadable reference tables from source data.

Reads fighter identities, the canonical stats catalog, and the registered
fighter TOML files. Use --check to verify reference output without writing.
"""

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths

import argparse
import csv
from io import StringIO
from functools import lru_cache
import tomllib
import json
from pathlib import Path
import re
from sequence_sources import assemble

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "crates/kirby_assist_core/src"
FIGHTERS = CORE / "fighters"
BEGIN = "<!-- BEGIN GENERATED FIGHTER INDEX -->"
END = "<!-- END GENERATED FIGHTER INDEX -->"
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


def title(module):
    return NAMES.get(module, module.replace("_", " ").title())


REFERENCE = ROOT / "docs/reference"
STATS = {
    "weight.weight": "Weight",
    "walkspeed.walkspeed": "Walk speed",
    "dashandrun.initialdash": "Initial dash",
    "dashandrun.runspeed": "Run speed",
    "airspeed.airspeed": "Air speed",
    "gravityt.gravity": "Gravity",
    "fallspeed.regularfall": "Fall speed",
    "fallspeed.fastfall": "Fast fall",
    "jumpheight.shorthop": "Short-hop height",
    "jumpheight.fullhop": "Full-hop height",
    "grabs.grabrange": "Standing grab reach (world units)",
    "outofshield.grabpostshieldstun": "Shield-grab startup",
}
MOVES = (
    "Jab 1", "Neutral Air", "Forward Air", "Back Air", "Up Air", "Down Air",
    "Forward Tilt", "Up Tilt", "Down Tilt", "Dash Attack", "Forward Smash",
    "Up Smash", "Down Smash", "Grab", "Dash Grab", "Pivot Grab",
)


def csv_text(header, rows):
    output = StringIO(newline="")
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(header)
    writer.writerows(rows)
    return output.getvalue()


def read_fighter_document(profile):
    path = ROOT / "deployment/ultimate/kirby_assist/fighters" / f"{profile}.toml"
    document = tomllib.loads(assemble(path).decode())
    if set(document) != {profile}:
        raise ValueError(f"{path.name}: expected one independent {profile} configuration")
    return document[profile]


def recipe_rows(identity, document):
    for slot, choices in document.items():
        if slot == "settings":
            continue
        for choice, values in choices.items():
            if not isinstance(values, dict):
                raise ValueError(f"Unsupported fighter table: {identity[1]}.{slot}.{choice}")
            yield (*identity, slot, choice, values.get("name", values.get("label", choice)),
                   str(values.get("default", False)).lower(), values.get("start_delay", ""),
                   values.get("timeout", ""), values.get("spatial_timeout", ""),
                   values.get("ground_only", ""), values.get("while_held", ""),
                   values.get("reaction", ""), values.get("builtin", ""),
                   values.get("actions", ""))


def fact_rows(identity, facts):
    stats = {stat["key"]: stat["value"] for stat in facts["stats"]}
    for key, name in STATS.items():
        yield (*identity, "stat", name, stats.get(key, ""), "", "", "", "")
    moves = {}
    for move in facts["moves"]:
        moves.setdefault(move["name"], []).append(move)
    for name in MOVES:
        matches = moves.get(name, [])
        if len(matches) != 1 or not matches[0]["active"]:
            continue
        move = matches[0]
        active = " / ".join(str(first) if first == last else f"{first}-{last}"
                            for first, last in move["active"])
        raw = move.get("raw", {})
        yield (*identity, "move", name, "", raw.get("startup", ""), active,
               raw.get("totalframes", move.get("total")), raw.get("landinglag", move.get("landing_lag")))


def outputs():
    profiles = profile_catalog()
    identities = [(title(module), *profiles[module]) for module in sorted(profiles, key=title)]
    if len({kind for _, _, kind in identities}) != len(identities):
        raise ValueError("Duplicate native fighter kind")
    facts = fighter_data_snapshot()
    recipe_data, fact_data, tuning_data = [], [], []
    index = [BEGIN, "", "| Fighter | Profile (kind) | Fighter | Profile (kind) |", "| --- | --- | --- | --- |"]
    roster = []
    for identity in identities:
        name, profile, kind = identity
        if kind not in facts:
            raise ValueError(f"{profile} has no matching Ultimate_stats.json record")
        document = read_fighter_document(profile)
        recipe_data.extend(recipe_rows(identity, document))
        fact_data.extend(fact_rows(identity, facts[kind]))
        for key, value in document.get("settings", {}).items():
            tuning_data.append((*identity, key, json.dumps(value, ensure_ascii=False)))
        roster.append((name, f"`{profile}` ({kind})"))
    for i in range(0, len(roster), 2):
        cells = [cell for entry in roster[i:i + 2] for cell in entry]
        index.append("| " + " | ".join((cells + ["", ""])[:4]) + " |")
    index.extend(["", END])

    hub = ROOT / "docs/FIGHTERS.md"
    before, marker, rest = hub.read_text().partition(BEGIN)
    _, end, after = rest.partition(END)
    if not marker or not end:
        raise ValueError("Missing generated roster markers in docs/FIGHTERS.md")
    identity_header = ("fighter", "profile", "native_kind")
    return {
        hub: before + "\n".join(index) + after,
        REFERENCE / "fighter-recipes.csv": csv_text(identity_header + (
            "slot", "id", "label", "saved_default", "start_delay", "timeout", "spatial_timeout",
            "ground_only", "while_held", "reaction", "builtin", "actions",
        ), recipe_data),
        REFERENCE / "fighter-facts.csv": csv_text(identity_header + (
            "category", "item", "value", "startup", "inclusive_active_spans", "total", "landing_lag",
        ), fact_data),
        REFERENCE / "fighter-overrides.csv": csv_text(identity_header + ("key", "value"), tuning_data),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Check without modifying pages")
    args = parser.parse_args()
    generated = outputs()  # Resolve/validate everything before modifying a page.
    changed = [p for p, text in generated.items() if not p.exists() or p.read_text() != text]
    if args.check and changed:
        raise SystemExit("Stale fighter references: " + ", ".join(str(p.relative_to(ROOT)) for p in changed))
    if not args.check:
        for path in changed:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(generated[path])
    print("%s %d download tables and roster; %d changed." % ("Checked" if args.check else "Refreshed", len(generated)-1, len(changed)))


if __name__ == "__main__":
    main()
