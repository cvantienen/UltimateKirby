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
                        help="Select Diagnostic: five independent feature switches, all off by default")


def validate_nro(data: bytes) -> None:
    """Validate the NRO image length and its three file-backed segments."""
    import struct

    if len(data) < 0x80 or data[0x10:0x14] != b"NRO0":
        raise RuntimeError("libkirby_assist.nro does not have the expected NRO header")
    image_size = struct.unpack_from("<I", data, 0x18)[0]
    if not 0x80 <= image_size <= len(data):
        raise RuntimeError("libkirby_assist.nro has an invalid or truncated image")
    if image_size != len(data) and data[image_size:image_size + 4] != b"ASET":
        raise RuntimeError("libkirby_assist.nro has unexpected trailing data")
    end = 0
    for header in (0x20, 0x28, 0x30):
        offset, size = struct.unpack_from("<II", data, header)
        if offset < end or size == 0 or offset + size > image_size:
            raise RuntimeError("libkirby_assist.nro has invalid segment bounds")
        end = offset + size
    text_offset, text_size = struct.unpack_from("<II", data, 0x20)
    if text_offset != 0 or text_size < 0x80:
        raise RuntimeError("libkirby_assist.nro has an invalid text segment")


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
