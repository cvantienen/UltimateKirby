#!/usr/bin/env python3
"""Build/package logging variants, optionally uploading both after packaging.

This supports Python 3.9+; Python versions before 3.11 use the tomli backport
from requirements-docs.txt. Run it from any working directory; ROOT comes from
this script's location, not the shell's current directory. Cargo/Skyline must
already be installed. An optional --cargo-home can select an isolated cache if
the normal cache has permission problems.
Pass -upload to run the fixed multi-Switch uploader after both builds succeed.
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
}
SOURCE_ARCHIVE_EXCLUDED_FILES = {".DS_Store", ".env", ".netrc", "credentials", "credentials.toml", "id_rsa", "id_ed25519"}


def source_archive_excluded(path: Path) -> bool:
    return (
        any(part in SOURCE_ARCHIVE_EXCLUDES for part in path.parts)
        or path.name in SOURCE_ARCHIVE_EXCLUDED_FILES
        or path.name.startswith(".env.")
        or path.suffix.lower() in (".pem", ".key", ".p12", ".pfx")
    )
# Forbidden legacy SD sinks in every variant; live RAM messages are allowed.
LOG_MARKERS = (
    b"sd:/ultimate/kirby_assist/status.log",
    b"sd:/ultimate/kirby_assist/performance.log",
)


def verify_no_sd_logging(binary: bytes) -> dict[str, bool]:
    markers = {marker.decode(): marker in binary for marker in LOG_MARKERS}
    if any(markers.values()):
        raise RuntimeError(f"SD diagnostic logging is forbidden in every build: {markers}")
    return markers


def read_release_summary() -> bytes:
    """Use the Cargo package description verbatim, including multiline strings."""
    with (ROOT / "Cargo.toml").open("rb") as manifest:
        description = tomllib.load(manifest).get("package", {}).get("description")
    if not isinstance(description, str) or not description.strip():
        raise RuntimeError("Cargo.toml [package].description must be a nonempty string")
    return description.encode("utf-8")


def variant_release_summary(variant: str) -> bytes:
    """Label the packaged summary while preserving the Cargo description body."""
    if variant not in ("silent", "diagnostic"):
        raise ValueError("Release summary requires a single build variant")
    heading = f"Kirby Assist {RELEASE_VERSION}\nBuild: {variant.upper()}\n\n"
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


def variant_features(diagnostic: bool) -> list[str]:
    """Return compile-time features for one release variant."""
    return ["imgui-menu"] + (["diagnostic-stream"] if diagnostic else [])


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


def build_variant(name: str, env: dict[str, str]) -> Path:
    """Compile once, then snapshot the result before the next build overwrites it."""
    cargo, env = cargo_command(env)
    # Assemble current editable sources before compiling or packaging either variant.
    sequences = assemble(ROOT / "deployment" / SEQUENCES)
    from sequence_validation import validate_sequences
    write_generated(sequences, ROOT / "deployment" / SEQUENCES.parent / "assembled/sequences.txt")
    # Ship the parser-equivalent copy without repo-only comments; the readable
    # assembled artifact above keeps them for review.
    sequences = strip_comments(sequences)
    validate_sequences(sequences)
    diagnostic = name == "diagnostic"
    summary = variant_release_summary(name)
    command = [cargo, "skyline", "build", "--release", "--no-default-features"]
    command += ["--features", ",".join(variant_features(diagnostic))]
    # Stage 1: Cargo/Skyline compiles Rust and produces the NRO. check=True
    # stops this script on any build failure; it does not package an older NRO
    # as if the current build succeeded. Cargo itself does not create our ZIP.
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    # Keep the exact output bytes in memory before building the other variant,
    # since both feature selections use this same target filename.
    binary = (ROOT / "target/aarch64-skyline-switch/release/libkirby_assist.nro").read_bytes()
    if binary[0x10:0x14] != b"NRO0":
        raise RuntimeError("Build did not produce the expected NRO format")
    markers = verify_no_sd_logging(binary)

    # Runtime configuration is identical; only diagnostic-stream differs.
    config = (ROOT / "deployment" / CONFIG).read_bytes()
    install = f"""Kirby Assist {RELEASE_VERSION} - {name.upper()} BUILD

Close Smash fully. Copy atmosphere/ and ultimate/ to the SD-card root, replacing
this mod's plugin/config/sequence file. Install ONE variant at a time: both use the same .nro
name and destination. Do not rename them and install both together.

Use the Player 1 controller (player_index = 0), a registered human fighter, and ZR mapped to Shield.
Compiled fighter catalogs cover the non-DLC roster, including echoes, Pokemon forms and Miis, plus separate Pyra/Mythra identities with editable starter menus.
Existing profiles are retained; new choices use fighter-specific windows and native movement forecasts.
See docs/NON_DLC_ROSTER.md for defaults, projectile/resource exceptions and validation limits.
Gameplay policy is shared between the silent and diagnostic variants.
Fighter menu choices retain compiled fallbacks. sequences.txt may override an
existing choice's actions at startup; config.txt supplies shared settings.
Hold L for ledge autopilot; tap Y for neutral-B reverse. No combo or mode selection.
Automatic mash starts OFF in the supplied config; enable it from the Auto-mash menu row.
Auto-tech and Spot punish are available and start ON in both variants; each has an ON/OFF menu row.
Hold the button assigned to Built-in: Turbo t-bag (L3 by default) for fast crouching; press X for paired X+ZL short hop (both mapped to Jump).
Hold L and click R3 to show/hide the bottom-left menu, which shows mash ON/OFF.
While open, D-pad Up/Down
selects a row and Left/Right cycles its saved options. Assign Built-in: Ledge
trump to a button in Button configs to run the ledge-trump input sequence.
Both builds include the imgui-smash battle menu.
Reuse ONE matching libimgui_smash.nro host (the same library as Online Deluxe).
The host is not bundled or installed by this packager. See docs/LEDGE_MENU.md.
The menu shows saved ledge choices only, with no live statistics or control hints.
Requires A=Attack, X=Jump, R=Grab, ZR=Shield, Tap Jump OFF.
Native readiness and vulnerability gate automatic responses. You space normal
and jump get-up responses; roll approaches automatically. See the controls docs.
Collision coverage and frame-perfect timing require device testing.
Upload separately with tools/release/upload_switch.py IP -v {RELEASE_VERSION} -s (silent)
or -d (diagnostic). Before replacing the installed config, sequences, release
summary and plugin NRO, the uploader saves previous installed
bytes to ultimate/kirby_assist/bak/ and verifies every backup.
It then overwrites and verifies the new files at their original destinations.
The flat bak directory keeps one previous installed set, overwritten each upload.
Other files remain untouched. Building uploads only with explicit -upload/--upload.


Both variants include the shared unified UDP transport and bounded session-only
RAM diagnostics with identical runtime configuration. Neither build creates SD
diagnostic files or writes console logs, including at startup.
Runtime streams default OFF in both variants; use runtime toggles to enable them.
Stream toggles may be used outside Training; Training permission gates remote edits,
not transport availability. The Switch uses UDP 4244 and the computer uses 4245.
Diagnostic-stream selects extended diagnostic detail, not networking existence.
tech_debug is not changed between variants.
Existing configuration and explicit sequence saves are not diagnostic logs.
Old files are not deleted. Skyline/OS/game crash reports are outside this plugin.

Neither variant hides the plugin or guarantees indistinguishability/ban protection.
Read docs/BUILD_VARIANTS.md for scope, build commands, and hardware verification steps.
"""
    # Stage 2: describe what this script actually checked. SHA-256 identifies
    # bytes for later comparison; it says nothing about in-game input timing.
    validation = {
        "build_id": RELEASE_VERSION,
        "variant": name,
        "release_optimized": True,
        "cargo_features": variant_features(diagnostic),
        "requires_imgui_smash_host": True,
        "explicit_plugin_logging": False,
        "training_live_analysis": True,
        "continuous_udp_stream": True,
        "continuous_udp_startup_enabled": False,
        "continuous_udp_port": 4244,
        "extended_diagnostic_detail": diagnostic,
        "logging_marker_checks": markers,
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

    # Separate folders prevent a later feature build from overwriting the earlier
    # variant's installable binary. The ZIP contains the same reviewed bytes.
    stage = ROOT / "releases" / name
    for relative, data in files.items():
        target = stage / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    # Remove only legacy generated guide copies after their docs/ replacements
    # have been written. Historical release directories/archives are untouched.
    for legacy_name in ("README.md", "README_BEGINNER.md", "BUILD_VARIANTS.md", "TURBO_CONTROLS.md", "LEDGE_TRAP.md", "LEDGE_TRUMP.md", "ANALOG_MASH.md", "INTEGRATION.md"):
        legacy = stage / legacy_name
        if legacy.is_file():
            legacy.unlink()
    output = ROOT / "releases" / f"kirby_assist-{RELEASE_VERSION}-{name}.zip"
    # Stage 3: Python compresses the already compiled files here. The ZIP is
    # an SD-card folder bundle, not another program or another compilation.
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
        for relative, data in files.items():
            archive.writestr(relative, data)
    # Reopen the finished archive and verify CRCs and every stored file's bytes.
    # This validates packaging, not Switch installation or gameplay behavior.
    with zipfile.ZipFile(output) as archive:
        if archive.testzip() is not None:
            raise RuntimeError(f"ZIP CRC check failed: {output}")
        for relative, data in files.items():
            if archive.read(relative) != data:
                raise RuntimeError(f"Packaged bytes differ: {relative}")
    print(f"Verified {output.name}: {len(binary):,}-byte NRO; SD log markers absent", flush=True)
    return output

def copy_release_output(source: Path, destination: Path) -> None:
    """Copy one variant's plugin, startup configs and summary to its flat folder."""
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
    with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED) as archive:
        for source in source_files:
            relative = source.relative_to(ROOT)
            archive.write(source, Path(archive_root) / relative)

    with zipfile.ZipFile(output) as archive:
        if archive.testzip() is not None:
            raise RuntimeError(f"Source ZIP CRC check failed: {output}")
        expected = {
            (Path(archive_root) / source.relative_to(ROOT)).as_posix()
            for source in source_files
        }
        if set(archive.namelist()) != expected:
            raise RuntimeError(f"Source ZIP contents differ: {output}")
    print(f"Verified source backup {output}: {len(source_files)} files", flush=True)
    return output

def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-v", "--variant", choices=("all", "silent", "diagnostic"), default="all",
                        help="Build variant (default: all — silent and diagnostic)")
    parser.add_argument("--cargo-home", type=Path, help="Optional isolated Cargo cache")
    parser.add_argument("-upload", "--upload", action="store_true",
                        help="After a successful all-variant build, upload using the saved Switch routes")
    options = parser.parse_args(argv)
    if options.upload and options.variant != "all":
        parser.error("-upload requires -v all so neither Switch receives a stale variant")
    return options


def upload_built_release() -> None:
    """Run the fixed uploader only after main has packaged both variants."""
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


def main() -> None:
    options = parse_options()
    summary = read_release_summary()
    summary_path = ROOT / "releases" / RELEASE_SUMMARY_NAME
    summary_path.parent.mkdir(parents=True, exist_ok=True)
    summary_path.write_bytes(summary)
    env = os.environ.copy()
    if options.cargo_home:
        env["CARGO_HOME"] = str(options.cargo_home.expanduser().resolve())
    variants = ("silent", "diagnostic") if options.variant == "all" else (options.variant,)
    latest_build = ROOT.parent / f"Latestbuild-{RELEASE_VERSION}"
    for variant in variants:  # Sequential: Cargo output path is shared.
        build_variant(variant, env)
    # Publish each selected variant separately. A single-variant build never
    # refreshes the other variant or copies its NRO from a shared target path.
    for variant in variants:
        copy_release_output(ROOT / "releases" / variant, latest_build / variant)
    # Source is identical for both feature selections. Archive it once, then
    # copy those exact verified bytes into the other selected variant folder.
    source_archive = create_source_backup(latest_build / variants[0])
    with source_archive.open("rb") as archive_file:
        source_hash = sha256_digest(archive_file)
    for variant in variants[1:]:
        target = latest_build / variant / source_archive.name
        shutil.copy2(source_archive, target)
        with target.open("rb") as archive_file:
            if sha256_digest(archive_file) != source_hash:
                raise RuntimeError(f"Source backup copy differs: {target}")
        print(f"Copied verified source backup to {target}", flush=True)
    if options.upload:
        upload_built_release()
    print(
        "REMINDER: revisit the deferred Training-to-online GPU crash. "
        "Compare fresh boot -> Elite with Training -> online.",
        flush=True,
    )



if __name__ == "__main__":
    main()
