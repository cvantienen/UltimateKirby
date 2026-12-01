"""Shared source and bundled-tool locations for standalone launch commands."""
from pathlib import Path
import sys
import os
try:
    import tomllib
except ModuleNotFoundError:
    import tomli as tomllib

TOOLS_ROOT = Path(__file__).resolve().parent
for folder in ("workbench_app", "release", "sequences", "maintenance"):
    path = str(TOOLS_ROOT / folder)
    if path not in sys.path:
        sys.path.insert(0, path)

HELPER_FOLDERS = {
    "build_variants.py": "release",
    "upload_switch.py": "release",
    "upload_all_switches.py": "release",
    "upload_sequences.py": "sequences",
    "sync_sequences.py": "sequences",
    "sequence_sources.py": "sequences",
    "sequence_validation.py": "sequences",
}

def helper_path(root: Path, name: str) -> Path:
    return root / HELPER_FOLDERS[name] / name


def resource_root() -> Path:
    return Path(os.environ.get("KIRBY_ASSIST_RESOURCE_ROOT", TOOLS_ROOT)).resolve()
