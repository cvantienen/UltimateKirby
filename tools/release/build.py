#!/usr/bin/env python3
"""Build/package Standard (default) or Diagnostic, optionally uploading after packaging.

Desktop TOML tools require Python 3.11+ with stdlib tomllib. Run it from any working directory; ROOT comes from
this script's location, not the shell's current directory. Cargo/Skyline must
already be installed. An optional --cargo-home can select an isolated cache if
the normal cache has permission problems.
Pass --diagnostic for same-binary passive/live execution controlled by
five independent configs.toml [settings] diagnostic_*_enabled booleans (all default false).
Pass -upload to run the fixed multi-Switch uploader after packaging succeeds.
The repository retains the latest release ZIP/tree for each selected build mode.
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
SOURCE_ARCHIVE_EXCLUDES = {
    ".mod-workbench",
    ".diagnostic-backups",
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
        path.parts[:3] == ("deployment", "ultimate", "kirby_assist")
        or any(part in SOURCE_ARCHIVE_EXCLUDES for part in path.parts)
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


def publish(staged: list[Path], destination: Path) -> None:
    """Keep the previous package recoverable until every replacement succeeds."""
    if destination.is_symlink():
        raise RuntimeError(f"Refusing symlink release directory: {destination}")
    destination.mkdir(parents=True, exist_ok=True)
    backup = Path(tempfile.mkdtemp(prefix=".kirby-previous-", dir=destination))
    moved = []
    try:
        for source in staged:
            target = destination / source.name
            if target.is_symlink() or (target.exists() and target.is_dir() != source.is_dir()):
                raise RuntimeError(f"Unexpected release destination: {target}")
            if target.exists():
                target.rename(backup / source.name)
            moved.append((source, target))
            source.rename(target)
    except BaseException:
        for source, target in reversed(moved):
            if target.exists():
                target.rename(source)
            previous = backup / source.name
            if previous.exists():
                previous.rename(target)
        backup.rmdir()
        raise
    shutil.rmtree(backup)


def build_standard(env: dict[str, str], *, diagnostic=False) -> Path:
    """Compile and package the selected isolated mode; Standard remains default."""
    label, feature = tool_paths.release_mode(diagnostic=diagnostic)
    cargo, env = cargo_command(env)
    if diagnostic:
        summary = (f"Kirby Assist {RELEASE_VERSION}\nBuild: Diagnostic\n"
                   "Diagnostic mode: retained-live\nSame-binary execution toggle: true\n\n"
                   "Five independent Diagnostic feature switches default off: assistance, menu, master switch, recording, ATTACK tracking.\n"
                   "Restart Smash between tests without rebuilding or replacing the NRO.\n"
                   "ATTACK tracking is experimental. Requires NRO Hook; saved-file recovery may occur.\n\n").encode() + read_release_summary()
    else:
        summary = standard_release_summary()
    command = [cargo, "skyline", "build", "--release"]
    target_dir = ROOT / Path(env.get("CARGO_TARGET_DIR") or "target").expanduser()
    if feature:
        target_dir /= feature
        command += ["--features", feature]
    target_dir = target_dir.resolve()
    env["CARGO_TARGET_DIR"] = str(target_dir)
    # Stage 1: Cargo/Skyline compiles Rust and produces the NRO. check=True
    # stops this script on any build failure; it does not package an older NRO
    # as if the current build succeeded. Cargo itself does not create our ZIP.
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    binary = (target_dir / "aarch64-skyline-switch/release/libkirby_assist.nro").read_bytes()
    tool_paths.validate_nro(binary)

    install = f"""Kirby Assist {RELEASE_VERSION} - Standard BUILD

Close Smash fully. Copy atmosphere/ to the SD-card root, replacing only this
mod's plugin. Configuration is not included.
Standard defers its live command hook until common loads, then restores
the GUI/master workers and configuration-controlled battle recorder. Requires NRO
Hook and ONE matching libimgui_smash.nro host; neither host is bundled here.
Recording is enabled only by your configuration, not automatically by this build.
The current native plugin does not implement UDP telemetry transport.
Existing configuration and explicit sequence saves are retained.
Upload with tools/release/upload_switch.py IP -v {RELEASE_VERSION}.
The uploader uploads and verifies the plugin first. Configuration is untouched
unless explicitly transferred afterwards with a reviewed, backed-up plan.
Other files remain untouched. Building uploads only with explicit -upload/--upload.
See the packaged guides for controller mappings, menus and device verification.
"""
    if diagnostic:
        install = f"""Kirby Assist {RELEASE_VERSION} - Diagnostic BUILD

In configs.toml [settings], configure diagnostic_assistance_enabled,
diagnostic_menu_enabled, diagnostic_master_switch_enabled,
diagnostic_recording_enabled and diagnostic_attack_tracking_enabled.
All default false. Enable one system at a time and fully restart Smash without
rebuilding/replacing the NRO. ATTACK tracking is experimental; enable last.
Recording additionally respects battle_log_enabled and battle_log_max_mib.
The two former diagnostic settings are removed; migrate before startup.
Command hook waits for common. Requires NRO Hook and matching ImGui host for menu.
Saved-file recovery may occur; explicit saves can start temporary workers.
Close Smash fully and retain verified configuration backups before testing.
No hardware/gameplay validation is implied. Upload only with --diagnostic:
python3 tools/release/upload_switch.py IP -v {RELEASE_VERSION} --diagnostic
Restore Standard afterwards using the uploader without that flag.
"""
    # Stage 2: describe what this script actually checked. SHA-256 identifies
    # bytes for later comparison; it says nothing about in-game input timing.
    validation = {
        "build_id": RELEASE_VERSION,
        "build": label,
        "diagnostic": diagnostic,
        "diagnostic_mode": "retained-live" if diagnostic else None,
        "live_implementations_retained": diagnostic,
        "same_binary_execution_toggle": diagnostic,
        "diagnostic_feature_defaults": {name: False for name in ("assistance", "menu", "master_switch", "recording", "attack_tracking")},
        "independent_diagnostic_feature_switches": diagnostic,
        "gui_available": True,
        "recorder_available": True,
        "persistent_workers_available": True,
        "command_hook_deferred_until_common": True,
        "attack_source_tracking_enabled": not diagnostic,
        "passive_mapper_hook_enabled": False,
        "configuration_startup_enabled": True,
        "native_signature_resolution_enabled": not diagnostic,
        "passive_observe_commands_hook_enabled": False,
        "passive_hook_deferred_until_common": False,
        "passive_hook_invocation_logging_enabled": diagnostic,
        "controller_assistance_enabled": not diagnostic,
        "input_mapper_enabled": not diagnostic,
        "gui_enabled": not diagnostic,
        "recorder_enabled": not diagnostic,
        "persistent_workers_enabled": not diagnostic,
        "startup_install_enabled": True,
        "release_optimized": True,
        "requires_imgui_smash_host": True,
        "explicit_plugin_logging": True,
        "training_live_analysis": True,
        "continuous_udp_stream": False,
        "continuous_udp_startup_enabled": False,
        "plugin_sha256": hashlib.sha256(binary).hexdigest(),
        "hardware_logging_check_performed": False,
        "system_runtime_telemetry_audited": False,
    }
    if feature:
        for field in ("explicit_plugin_logging", "training_live_analysis", "continuous_udp_stream"):
            validation[field] = False
    files = {
        str(PLUGIN): binary,
        "INSTALL.txt": install.encode(),
        RELEASE_SUMMARY_NAME: summary,
        "VALIDATION.json": (json.dumps(validation, indent=2) + "\n").encode(),
    }
    files.update(documentation_files())

    releases = ROOT / "releases"
    releases.mkdir(parents=True, exist_ok=True)
    output = releases / f"kirby_assist-{RELEASE_VERSION}-{label}.zip"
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
    with tempfile.TemporaryDirectory(prefix=f".{label.lower()}-", dir=releases) as temporary:
        staged = Path(temporary) / label
        for relative, data in files.items():
            target = staged / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        archive = Path(temporary) / output.name
        pending.rename(archive)
        publish([staged, archive], releases)
    print(f"Verified {output.name}: {len(binary):,}-byte NRO", flush=True)
    return output

def copy_release_output(source: Path, destination: Path) -> None:
    """Copy the selected plugin and summary; never read configuration."""
    destination.mkdir(parents=True, exist_ok=True)
    # Retire only this known former generated payload; preserve unrelated files.
    obsolete = destination / "fighter_configs.json"
    if obsolete.is_file() or obsolete.is_symlink():
        obsolete.unlink()
    files = (PLUGIN, Path(RELEASE_SUMMARY_NAME), Path("VALIDATION.json"))
    for file in files:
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
    tool_paths.add_release_mode_options(parser)
    parser.add_argument("--cargo-home", type=Path, help="Optional isolated Cargo cache")
    parser.add_argument("-upload", "--upload", action="store_true",
                        help="After a successful selected build, upload using the saved Switch routes")
    return parser.parse_args(argv)


def upload_built_release(*, diagnostic=False) -> None:
    """Run the fixed uploader only after main has packaged the selected build."""
    helper = tool_paths.helper_path(ROOT / "tools", "upload_all_switches.py")
    command = [sys.executable, str(helper), "-v", RELEASE_VERSION]
    if getattr(sys, "frozen", False) and not helper.is_file():
        os.environ["KIRBY_ASSIST_FROZEN_ROOT"] = str(ROOT)
        command = [sys.executable, "--workbench-helper", "upload_all_switches", "-v", RELEASE_VERSION]
    _, feature = tool_paths.release_mode(diagnostic=diagnostic)
    if feature:
        command.append("--" + feature)
    subprocess.run(command, cwd=ROOT, check=True)


def sha256_digest(file_obj: BinaryIO) -> bytes:
    """Hash a file in bounded chunks on Python versions without file_digest."""
    digest = hashlib.sha256()
    for chunk in iter(lambda: file_obj.read(1024 * 1024), b""):
        digest.update(chunk)
    return digest.digest()


def clean_repository_releases(release_zip: Path) -> None:
    """Clean old selected-mode packages without touching the other build mode."""
    releases = ROOT / "releases"
    label = "Diagnostic" if release_zip.name.endswith("-Diagnostic.zip") else "Standard"
    source_label = f"{label}-source" if label != "Standard" else "source"
    for entry in releases.iterdir():
        if entry == release_zip or entry.is_symlink():
            continue
        if label == "Standard" and re.search(r"-Diagnostic[A-Za-z]*-source\.zip$", entry.name):
            continue
        if entry.name in ("diagnostic", "silent") and entry.is_dir() and not entry.is_symlink():
            shutil.rmtree(entry)
        elif entry.is_file() and (
            re.fullmatch(rf"kirby_assist-.+-(?:{label}|{source_label})\.zip", entry.name)
            or re.fullmatch(r"RELEASE_SUMMARY-.+\.txt", entry.name)
        ):
            entry.unlink()


def main() -> None:
    options = parse_options()
    env = os.environ.copy()
    if options.cargo_home:
        env["CARGO_HOME"] = str(options.cargo_home.expanduser().resolve())
    parent_release = ROOT.parent / f"Latestbuild-{RELEASE_VERSION}"
    label, feature = tool_paths.release_mode(diagnostic=options.diagnostic)
    latest_build = parent_release / label
    mode = {"diagnostic": True} if options.diagnostic else {}
    release_zip = build_standard(env, **mode)
    print(f"Kirby Assist {RELEASE_VERSION} {label} build complete", flush=True)
    with tempfile.TemporaryDirectory(prefix=".kirby-publish-", dir=ROOT.parent) as temporary:
        staged = Path(temporary)
        copy_release_output(ROOT / "releases" / label, staged / label)
        source_zip = create_source_backup(staged)
        if feature:
            source_zip.rename(staged / f"kirby_assist-{RELEASE_VERSION}-{label}-source.zip")
        shutil.copy2(release_zip, staged / release_zip.name)
        publish([staged / label, *staged.glob("*.zip")], parent_release)
    print(f"Copied: {label} build to {latest_build}", flush=True)
    clean_repository_releases(release_zip)
    print(f"Published: release and source ZIPs to {parent_release}", flush=True)
    if options.upload:
        print(f"Uploading: {label} build to Switches using saved routes", flush=True)
        upload_built_release(**mode)



if __name__ == "__main__":
    main()
