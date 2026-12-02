"""Shared offline runner and bounded production-source contracts for live checks."""

from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "crates/kirby_assist_core/Cargo.toml"


def source_section(path, start, end=None):
    source = (ROOT / path).read_text(encoding="utf-8")
    first = source.find(start)
    if first < 0:
        raise SystemExit(f"Live contract missing in {path}: {start}")
    last = source.find(end, first + len(start)) if end else len(source)
    if last < 0:
        raise SystemExit(f"Live contract boundary missing in {path}: {end}")
    return source[first:last]


def require_order(source, *markers):
    position = 0
    for marker in markers:
        found = source.find(marker, position)
        if found < 0:
            raise SystemExit(f"Live contract missing or out of order: {marker}")
        position = found + len(marker)


def run_targets(*targets):
    command = ["cargo", "test", "--offline", "--manifest-path", str(MANIFEST)]
    for target in targets:
        command.extend(["--test", target])
    subprocess.run(command, cwd=ROOT, check=True)
