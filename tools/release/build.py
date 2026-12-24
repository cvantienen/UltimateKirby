#!/usr/bin/env python3
"""Build/package the Standard plugin pair, optionally uploading after packaging.

Desktop TOML tools require Python 3.11+ with stdlib tomllib. Run it from any working directory; ROOT comes from
this script's location, not the shell's current directory. Cargo/Skyline must
already be installed. An optional --cargo-home can select an isolated cache if
the normal cache has permission problems.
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
    ".codex",
    ".copilot",
    ".foundry",
    ".ssh",
    ".aws",
    ".azure",
    "site",
    "node_modules",
    ".pytest_cache",
    ".ruff_cache",
    "data",
    "deployment",
    "logs",
}
SOURCE_ARCHIVE_EXCLUDED_FILES = {".DS_Store", ".env", ".netrc", "credentials", "credentials.toml", "id_rsa", "id_ed25519"}


def source_archive_excluded(path: Path) -> bool:
    return (
        path.parts[:3] == ("deployment", "ultimate", "kirby_assist")
        or any(part in SOURCE_ARCHIVE_EXCLUDES for part in path.parts)
        or path.name in SOURCE_ARCHIVE_EXCLUDED_FILES
        or path.name.startswith(".env.")
        or any(part.startswith(".") and part.endswith("-backups") for part in path.parts)
        or (path.name.startswith("frame-") and path.suffix.lower() == ".bin")
        or path.suffix.lower() in (".pem", ".key", ".p12", ".pfx", ".nro", ".pyc", ".pyo", ".zip", ".pending", ".log", ".kbtm")
        or path.name.startswith("Latestbuild-")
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


def compile_plugin(cargo: str, env: dict[str, str], crate: Path, name: str) -> bytes:
    target = (ROOT / Path(env["CARGO_TARGET_DIR"]).expanduser() if env.get("CARGO_TARGET_DIR")
              else crate / "target").resolve()
    artifact = target / "aarch64-skyline-switch/release" / name
    if artifact.is_symlink() or (artifact.exists() and not artifact.is_file()):
        raise RuntimeError(f"Unexpected build artifact: {artifact}")
    # A successful command without a fresh NRO must not reuse a stale output.
    artifact.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=artifact.parent) as staging:
        previous = Path(staging) / name
        if artifact.exists():
            artifact.rename(previous)
        try:
            subprocess.run([cargo, "skyline", "build", "--release"], cwd=crate,
                           env={**env, "CARGO_TARGET_DIR": str(target)}, check=True)
            if artifact.is_symlink() or not artifact.is_file():
                raise RuntimeError(f"Missing build artifact: {artifact}")
            data = artifact.read_bytes()
            tool_paths.validate_nro(data, name)
            return data
        except BaseException:
            if previous.exists():
                previous.replace(artifact)
            raise


def build_standard(env: dict[str, str], *, destination: Path | None = None) -> Path:
    """Build both crates before publishing any part of the Standard release."""
    cargo, env = cargo_command(env)
    summary = standard_release_summary()
    crates = (ROOT, ROOT / "crates/game_reader")
    plugins = {name: compile_plugin(cargo, env, crate, name)
               for name, crate in zip(tool_paths.PLUGIN_NAMES, crates, strict=True)}
    install = f"""Kirby Assist {RELEASE_VERSION} - Standard BUILD

Close Smash fully. Back up both plugins before replacing them together:
atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro
atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libgame_reader.nro
Never mix releases. Keep NRO Hook and one matching libimgui_smash.nro host;
neither dependency is bundled. Preserve all other plugins and configuration.
The ultimate/ folder contains local configuration; copy only if explicitly intended.
On a trusted LAN, preview with:
python3 tools/release/upload_switch.py IP -v {RELEASE_VERSION} --dry-run
Remove --dry-run to upload both plugins. Use --verify-only to compare without writing.
Configuration transfer is separate and only starts after both plugins verify.
No hardware or gameplay validation is implied.
"""
    validation = {
        "build_id": RELEASE_VERSION,
        "build": "Standard",
        "plugins": {name: hashlib.sha256(data).hexdigest() for name, data in plugins.items()},
        "release_optimized": True,
        "requires_imgui_smash_host": True,
    }
    files = {
        **plugins,
        "INSTALL.txt": install.encode(),
        RELEASE_SUMMARY_NAME: summary,
        "VALIDATION.json": (json.dumps(validation, indent=2) + "\n").encode(),
    }
    output = destination if destination is not None else ROOT.parent / f"Latestbuild-{RELEASE_VERSION}"
    with tempfile.TemporaryDirectory(prefix=".standard-", dir=ROOT.parent) as temporary:
        staged = Path(temporary) / "Standard"
        staged.mkdir()
        for relative, data in files.items():
            target = staged / relative
            target.write_bytes(data)
            if target.read_bytes() != data:
                raise RuntimeError(f"Packaged bytes differ: {relative}")
        from upload_switch import upload_payloads
        upload_payloads(staged, RELEASE_VERSION)
        copy_deployment(staged)
        publish([staged], output)
    print("Verified Standard: " + ", ".join(plugins), flush=True)
    return output / "Standard"


def copy_deployment(destination: Path) -> None:
    """Include only deployable TOMLs, never recordings or recovery files."""
    from sequence_validation import validate_document
    source = ROOT / "deployment/ultimate/kirby_assist"
    fighters = source / "fighters"
    if (source.is_symlink() or fighters.is_symlink()
            or source.resolve() != ROOT.resolve() / "deployment/ultimate/kirby_assist" or not fighters.is_dir()):
        raise RuntimeError("Deployment configuration directories must be present and not symlinks")
    templates = source / "templates.toml"
    paths = sorted(fighters.glob("*.toml"))
    if templates.exists() or templates.is_symlink():
        paths.insert(0, templates)
    for path in paths:
        if path.is_symlink() or not path.is_file():
            raise RuntimeError(f"Deployment configuration must be a regular file: {path}")
        data = path.read_bytes()
        validate_document(data, None if path == templates else path.stem)
        target = destination / "ultimate/kirby_assist" / path.relative_to(source)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        if target.read_bytes() != data:
            raise RuntimeError(f"Deployment copy differs: {path}")

def create_source_backup(destination: Path) -> Path:
    """Archive the release's source tree without generated build artifacts."""
    destination.mkdir(parents=True, exist_ok=True)
    output = destination / f"kirby_assist-{RELEASE_VERSION}-source.zip"
    source_files = []
    for directory, directories, names in os.walk(ROOT, followlinks=False):
        folder = Path(directory)
        directories[:] = [name for name in directories
                          if not (folder / name).is_symlink()
                          and not source_archive_excluded((folder / name).relative_to(ROOT))]
        source_files.extend(folder / name for name in names
                            if not source_archive_excluded((folder / name).relative_to(ROOT))
                            and not (folder / name).is_symlink()
                            and (folder / name).is_file())
    source_files.sort()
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
    parser.add_argument("--backup", action=argparse.BooleanOptionalAction, default=True,
                        help="Create one external source ZIP (default: enabled)")
    parser.add_argument("-upload", "--upload", action="store_true",
                        help="After a successful selected build, upload using the saved Switch routes")
    return parser.parse_args(argv)


def upload_built_release(*, backup=True) -> None:
    """Run the fixed uploader only after main has packaged the selected build."""
    helper = tool_paths.helper_path(ROOT / "tools", "upload_all_switches.py")
    command = [sys.executable, str(helper), "-v", RELEASE_VERSION]
    if getattr(sys, "frozen", False) and not helper.is_file():
        os.environ["KIRBY_ASSIST_FROZEN_ROOT"] = str(ROOT)
        command = [sys.executable, "--workbench-helper", "upload_all_switches", "-v", RELEASE_VERSION]
    if not backup:
        command.append('--no-backup')
    subprocess.run(command, cwd=ROOT, check=True)


def sha256_digest(file_obj: BinaryIO) -> bytes:
    """Hash a file in bounded chunks on Python versions without file_digest."""
    digest = hashlib.sha256()
    for chunk in iter(lambda: file_obj.read(1024 * 1024), b""):
        digest.update(chunk)
    return digest.digest()


def main() -> None:
    options = parse_options()
    env = os.environ.copy()
    if options.cargo_home:
        env["CARGO_HOME"] = str(options.cargo_home.expanduser().resolve())
    parent_release = ROOT.parent / f"Latestbuild-{RELEASE_VERSION}"
    latest_build = parent_release / "Standard"
    with tempfile.TemporaryDirectory(prefix=".kirby-publish-", dir=ROOT.parent) as temporary:
        staged = Path(temporary)
        output = build_standard(env, destination=staged)
        outputs = [output]
        if options.backup:
            outputs.append(create_source_backup(staged))
        publish(outputs, parent_release)
    print(f"Kirby Assist {RELEASE_VERSION} Standard build complete: {latest_build}", flush=True)
    if not options.backup:
        print("Source backup skipped; existing backups untouched.", flush=True)
    if options.upload:
        print("Uploading: Standard build to Switches using saved routes", flush=True)
        upload_built_release(backup=options.backup)



if __name__ == "__main__":
    main()
