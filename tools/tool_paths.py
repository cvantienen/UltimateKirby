"""Shared source and bundled-tool locations for standalone launch commands."""
from pathlib import Path
import sys
import os
import re


def release_version(value: str) -> str:
    """Validate a release folder version using SemVer without path characters."""
    number = r"(?:0|[1-9][0-9]*)"
    prerelease = rf"(?:{number}|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
    if not re.fullmatch(
        rf"{number}\.{number}\.{number}(?:-{prerelease}(?:\.{prerelease})*)?"
        r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?", value
    ):
        raise ValueError("Version must be a semantic version like 1.1.2, without a path or Latestbuild- prefix")
    return value


def release_mode(*, diagnostic=False) -> tuple[str, str | None]:
    """Resolve Standard or the same-binary passive/live Diagnostic package."""
    if not isinstance(diagnostic, bool):
        raise ValueError("Diagnostic selection must be a checkbox boolean")
    return ("Diagnostic", "diagnostic") if diagnostic else ("Standard", None)


def add_release_mode_options(parser) -> None:
    parser.add_argument("--diagnostic", action="store_true",
                        help="Select Diagnostic: same-binary passive/live execution via diagnostic_live_execution (default false)")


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
    "build.py": "release",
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
