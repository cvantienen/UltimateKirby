#!/usr/bin/env python3
"""Build/package Standard, optionally uploading it after packaging.

This supports Python 3.9+; Python versions before 3.11 use the tomli backport
from requirements-docs.txt. Run it from any working directory; ROOT comes from
this script's location, not the shell's current directory. Cargo/Skyline must
already be installed. An optional --cargo-home can select an isolated cache if
the normal cache has permission problems.
Pass -upload to run the fixed multi-Switch uploader after packaging succeeds.
The repository keeps only releases/Standard and the latest release ZIP.
Latestbuild-<version>/ beside the project receives the flat Standard files,
the release ZIP, and a source ZIP; rebuilding replaces that version's outputs.
Source backups omit generated artifacts, dependency caches and private files.
"""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths


import argparse
import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
from pathlib import Path
import subprocess
from typing import BinaryIO
import zipfile
from sequence_sources import assemble, strip_comments, write_generated
from tool_paths import tomllib

ROOT = Path(os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", Path(__file__).resolve().parents[2])).expanduser().resolve()


def read_release_version() -> str:
    """Read the literal version without parsing the full Cargo manifest."""
    manifest = (ROOT / "Cargo.toml").read_text()
    package = re.search(r"(?ms)^\[package\][ \t]*\n(.*?)(?=^\[|\Z)", manifest)
    version = re.search(r'^version\s*=\s*"([^"]+)"', package[1], re.MULTILINE) if package else None
    if version:
        try:
            return tool_paths.release_version(version[1])
        except ValueError:
            pass
    raise RuntimeError("Cargo.toml [package].version must be a literal semantic version")


RELEASE_VERSION = read_release_version()
RELEASE_SUMMARY_NAME = f"RELEASE_SUMMARY-{RELEASE_VERSION}.txt"
PLUGIN = Path("atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro")
CONFIG = Path("ultimate/kirby_assist/config.txt")
SEQUENCES = Path("ultimate/kirby_assist/sequences.txt")
SOURCE_ARCHIVE_EXCLUDES = {
    ".mod-workbench",
    ".sequence-sync-backups",
    ".git",
    ".mypy_cache",
    "releases",
    "target",
    "__pycache__",
    ".venv-docs",
    ".venv",
    "venv",
    ".cargo-home",
    ".cargo",
    ".kilo",
    ".ssh",
    ".aws",
    ".azure",
    "site",
    "node_modules",
}
SOURCE_ARCHIVE_EXCLUDED_FILES = {".DS_Store", ".env", ".netrc", "credentials", "credentials.toml", "id_rsa", "id_ed25519"}


def source_archive_excluded(path: Path) -> bool:
    return (
        any(part in SOURCE_ARCHIVE_EXCLUDES for part in path.parts)
        or path.name in SOURCE_ARCHIVE_EXCLUDED_FILES
        or path.name.startswith(".env.")
        or path.suffix.lower() in (".pem", ".key", ".p12", ".pfx")
    )
def read_release_summary() -> bytes:
    """Use the Cargo package description verbatim, including multiline strings."""
    with (ROOT / "Cargo.toml").open("rb") as manifest:
        description = tomllib.load(manifest).get("package", {}).get("description")
    if not isinstance(description, str) or not description.strip():
        raise RuntimeError("Cargo.toml [package].description must be a nonempty string")
    return description.encode("utf-8")


def standard_release_summary() -> bytes:
    """Label the Standard package while preserving the Cargo description body."""
    heading = f"Kirby Assist {RELEASE_VERSION}\nBuild: Standard\n\n"
    return heading.encode("utf-8") + read_release_summary()


def documentation_files() -> dict[str, bytes]:
    """Package the maintained guides and assets without a hard-coded page list."""
    docs = ROOT / "docs"
    if not (docs / "index.md").is_file():
        raise RuntimeError(f"Documentation homepage missing: {docs / 'index.md'}")
    files = {
        path.relative_to(ROOT).as_posix(): path.read_bytes()
        for path in sorted(docs.rglob("*"))
        if path.is_file() and not path.is_symlink()
        and not any(part.startswith(".") for part in path.relative_to(docs).parts)
    }
    for name in ("mkdocs.yml", "requirements-docs.txt"):
        files[name] = (ROOT / name).read_bytes()
    return files


def cargo_command(env: dict[str, str]) -> tuple[str, dict[str, str]]:
    """Resolve an installed Cargo even when a desktop launcher omits its PATH."""
    environment = env.copy()
    executable = "cargo.exe" if os.name == "nt" else "cargo"
    cargo = shutil.which(executable, path=environment.get("PATH", os.defpath))
    if cargo is None:
        homes = [Path.home() / ".cargo"]
        if environment.get("CARGO_HOME"):
            homes.insert(0, Path(environment["CARGO_HOME"]).expanduser())
        for home in homes:
            candidate = home / "bin" / executable
            if candidate.is_file() and os.access(candidate, os.X_OK):
                cargo = str(candidate)
                break
    if cargo is None:
        raise RuntimeError(
            "Cargo was not found in PATH or ~/.cargo/bin. Install Rust/Cargo and "
            "cargo-skyline, then reopen Workbench. Cargo home selects a cache, not a tool installation."
        )
    cargo = os.path.abspath(cargo)
    environment["PATH"] = os.pathsep.join([
        str(Path(cargo).parent), environment.get("PATH", os.defpath)
    ])
    return cargo, environment


def build_standard(env: dict[str, str]) -> Path:
    """Compile and package the single Standard build."""
    cargo, env = cargo_command(env)
    # Assemble current editable sources before compiling or packaging Standard.
    sequences = assemble(ROOT / "deployment" / SEQUENCES)
    from sequence_validation import validate_sequences
    write_generated(sequences, ROOT / "deployment" / SEQUENCES.parent / "assembled/sequences.txt")
    # Ship the parser-equivalent copy without repo-only comments; the readable
    # assembled artifact above keeps them for review.
    sequences = strip_comments(sequences)
    validate_sequences(sequences)
    summary = standard_release_summary()
    command = [cargo, "skyline", "build", "--release"]
    # Stage 1: Cargo/Skyline compiles Rust and produces the NRO. check=True
    # stops this script on any build failure; it does not package an older NRO
    # as if the current build succeeded. Cargo itself does not create our ZIP.
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    binary = (ROOT / "target/aarch64-skyline-switch/release/libkirby_assist.nro").read_bytes()
    if binary[0x10:0x14] != b"NRO0":
        raise RuntimeError("Build did not produce the expected NRO format")

    config = (ROOT / "deployment" / CONFIG).read_bytes()
    install = f"""Kirby Assist {RELEASE_VERSION} - Standard BUILD

Close Smash fully. Copy atmosphere/ and ultimate/ to the SD-card root,
replacing this mod's plugin/config/sequence file.
The Standard build includes the imgui-smash battle menu, native logging and
shared UDP transport. Reuse ONE matching libimgui_smash.nro host; the host
is not bundled or installed by this packager.
Runtime streams default OFF; enable them explicitly in Connection.
Stream toggles may be used outside Training; Training permission gates remote edits,
not transport availability. The Switch uses UDP 4244 and the computer uses 4245.
Existing configuration and explicit sequence saves are retained.
Upload with tools/release/upload_switch.py IP -v {RELEASE_VERSION}.
The uploader backs up and verifies previous selected installed files before
replacing them. Sequences are staged unless explicitly replaced or preserved.
Other files remain untouched. Building uploads only with explicit -upload/--upload.
See the packaged guides for controller mappings, menus and device verification.
"""
    # Stage 2: describe what this script actually checked. SHA-256 identifies
    # bytes for later comparison; it says nothing about in-game input timing.
    validation = {
        "build_id": RELEASE_VERSION,
        "build": "Standard",
        "release_optimized": True,
        "requires_imgui_smash_host": True,
        "explicit_plugin_logging": True,
        "training_live_analysis": True,
        "continuous_udp_stream": True,
        "continuous_udp_startup_enabled": False,
        "continuous_udp_port": 4244,
        "plugin_sha256": hashlib.sha256(binary).hexdigest(),
        "config_sha256": hashlib.sha256(config).hexdigest(),
        "sequences_sha256": hashlib.sha256(sequences).hexdigest(),
        "hardware_logging_check_performed": False,
        "system_runtime_telemetry_audited": False,
    }
    files = {
        str(PLUGIN): binary,
        str(CONFIG): config,
        str(SEQUENCES): sequences,
        "INSTALL.txt": install.encode(),
        RELEASE_SUMMARY_NAME: summary,
        "VALIDATION.json": (json.dumps(validation, indent=2) + "\n").encode(),
    }
    files.update(documentation_files())

    releases = ROOT / "releases"
    releases.mkdir(parents=True, exist_ok=True)
    output = releases / f"kirby_assist-{RELEASE_VERSION}-Standard.zip"
    # Stage 3: Python compresses the already compiled files here. The ZIP is
    # an SD-card folder bundle, not another program or another compilation.
    pending = output.with_suffix(".zip.pending")
    with zipfile.ZipFile(pending, "w", zipfile.ZIP_DEFLATED) as archive:
        for relative, data in files.items():
            archive.writestr(relative, data)
    # Reopen the finished archive and verify CRCs and every stored file's bytes.
    # This validates packaging, not Switch installation or gameplay behavior.
    with zipfile.ZipFile(pending) as archive:
        if archive.testzip() is not None:
            raise RuntimeError(f"ZIP CRC check failed: {output}")
        for relative, data in files.items():
            if archive.read(relative) != data:
                raise RuntimeError(f"Packaged bytes differ: {relative}")
    stage = releases / "Standard"
    with tempfile.TemporaryDirectory(prefix=".standard-", dir=releases) as temporary:
        staged = Path(temporary) / "Standard"
        for relative, data in files.items():
            target = staged / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        if stage.exists():
            shutil.rmtree(stage)
        shutil.move(str(staged), stage)
    pending.replace(output)
    print(f"Verified {output.name}: {len(binary):,}-byte NRO", flush=True)
    return output

def copy_release_output(source: Path, destination: Path) -> None:
    """Copy Standard's plugin, startup configs and summary to its flat folder."""
    destination.mkdir(parents=True, exist_ok=True)
    # Retire only this known former generated payload; preserve unrelated files.
    obsolete = destination / "fighter_configs.json"
    if obsolete.is_file() or obsolete.is_symlink():
        obsolete.unlink()
    for file in (PLUGIN, CONFIG, SEQUENCES, Path(RELEASE_SUMMARY_NAME)):
        target = destination / file.name
        target.write_bytes((source / file).read_bytes())
    print(f"Copied {source} to {destination}", flush=True)


def create_source_backup(destination: Path) -> Path:
    """Archive the release's source tree without generated build artifacts."""
    destination.mkdir(parents=True, exist_ok=True)
    output = destination / f"kirby_assist-{RELEASE_VERSION}-source.zip"
    source_files = sorted(
        path
        for path in ROOT.rglob("*")
        if path.is_file()
        and not path.is_symlink()
        and (
            path.relative_to(ROOT) == Path("releases") / RELEASE_SUMMARY_NAME
            or not source_archive_excluded(path.relative_to(ROOT))
        )
    )
    if not source_files:
        raise RuntimeError("No source files found to back up")

    # Keep one project directory at the archive root so extraction does not
    # scatter the source files into the user's current directory.
    archive_root = ROOT.name
    pending = output.with_suffix(".zip.pending")
    with zipfile.ZipFile(pending, "w", zipfile.ZIP_DEFLATED) as archive:
        for source in source_files:
            relative = source.relative_to(ROOT)
            archive.write(source, Path(archive_root) / relative)

    with zipfile.ZipFile(pending) as archive:
        if archive.testzip() is not None:
            raise RuntimeError(f"Source ZIP CRC check failed: {output}")
        expected = {
            (Path(archive_root) / source.relative_to(ROOT)).as_posix()
            for source in source_files
        }
        if set(archive.namelist()) != expected:
            raise RuntimeError(f"Source ZIP contents differ: {output}")
    pending.replace(output)
    print(f"Verified source backup {output}: {len(source_files)} files", flush=True)
    return output

def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cargo-home", type=Path, help="Optional isolated Cargo cache")
    parser.add_argument("-upload", "--upload", action="store_true",
                        help="After a successful Standard build, upload using the saved Switch routes")
    options = parser.parse_args(argv)
    return options


def upload_built_release() -> None:
    """Run the fixed uploader only after main has packaged Standard."""
    helper = tool_paths.helper_path(ROOT / "tools", "upload_all_switches.py")
    command = [sys.executable, str(helper), "-v", RELEASE_VERSION]
    if getattr(sys, "frozen", False) and not helper.is_file():
        os.environ["KIRBY_ASSIST_FROZEN_ROOT"] = str(ROOT)
        command = [sys.executable, "--workbench-helper", "upload_all_switches", "-v", RELEASE_VERSION]
    subprocess.run(command, cwd=ROOT, check=True)


def sha256_digest(file_obj: BinaryIO) -> bytes:
    """Hash a file in bounded chunks on Python versions without file_digest."""
    digest = hashlib.sha256()
    for chunk in iter(lambda: file_obj.read(1024 * 1024), b""):
        digest.update(chunk)
    return digest.digest()


def clean_repository_releases(release_zip: Path) -> None:
    """Retain only the current generated package and its unpacked Standard tree."""
    releases = ROOT / "releases"
    for entry in releases.iterdir():
        if entry == release_zip or entry.name == "Standard":
            continue
        if entry.name in ("diagnostic", "silent") and entry.is_dir() and not entry.is_symlink():
            shutil.rmtree(entry)
        elif entry.is_file() and (
            re.fullmatch(r"kirby_assist-.+-(?:Standard|source)\.zip", entry.name)
            or re.fullmatch(r"RELEASE_SUMMARY-.+\.txt", entry.name)
        ):
            entry.unlink()


def main() -> None:
    options = parse_options()
    env = os.environ.copy()
    if options.cargo_home:
        env["CARGO_HOME"] = str(options.cargo_home.expanduser().resolve())
    parent_release = ROOT.parent / f"Latestbuild-{RELEASE_VERSION}"
    latest_build = parent_release / "Standard"
    release_zip = build_standard(env)
    print(f"Kirby Assist {RELEASE_VERSION} Standard build complete", flush=True)
    with tempfile.TemporaryDirectory(prefix=".kirby-publish-", dir=ROOT.parent) as temporary:
        staged = Path(temporary)
        copy_release_output(ROOT / "releases" / "Standard", staged / "Standard")
        create_source_backup(staged)
        shutil.copy2(release_zip, staged / release_zip.name)
        parent_release.mkdir(parents=True, exist_ok=True)
        if latest_build.exists():
            shutil.rmtree(latest_build)
        shutil.move(str(staged / "Standard"), latest_build)
        for archive in staged.glob("*.zip"):
            archive.replace(parent_release / archive.name)
    print(f"Copied: Standard build to {latest_build}", flush=True)
    clean_repository_releases(release_zip)
    print(f"Published: release and source ZIPs to {parent_release}", flush=True)
    if options.upload:
        print("Uploading: Standard build to Switches using saved routes", flush=True)
        upload_built_release()



if __name__ == "__main__":
    main()
