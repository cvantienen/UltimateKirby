#!/usr/bin/env python3
"""Build both Standard plugins and publish the local SD card tree.

Desktop TOML tools require Python 3.11+ with stdlib tomllib. Run it from any working directory; ROOT comes from
this script's location, not the shell's current directory. Cargo/Skyline must
already be installed. An optional --cargo-home can select an isolated cache if
the normal cache has permission problems.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path
from typing import BinaryIO

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
from tool_paths import tomllib

ROOT = tool_paths.project_root()


def read_release_version() -> str:
    """Read the literal version without parsing the full Cargo manifest."""
    manifest = (ROOT / "crates/kirby_assist/Cargo.toml").read_text()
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
    with (ROOT / "crates/kirby_assist/Cargo.toml").open("rb") as manifest:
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


def publish(staged: Path, destination: Path) -> None:
    """Swap complete trees so readers never see an absent or mixed release."""
    if destination.is_symlink() or (destination.exists() and not destination.is_dir()):
        raise RuntimeError(f"Unexpected release destination: {destination}")
    if not destination.exists():
        staged.rename(destination)
        return

    # os.replace cannot overwrite a non-empty directory. The staging context
    # removes the previous tree after the filesystem exchanges the names.
    import ctypes
    libc = ctypes.CDLL(None, use_errno=True)
    source, target = os.fsencode(staged), os.fsencode(destination)
    if sys.platform == "darwin":
        result = libc.renamex_np(source, target, 0x2)  # RENAME_SWAP
    elif sys.platform == "linux" and hasattr(libc, "renameat2"):
        result = libc.renameat2(-100, source, -100, target, 0x2)  # AT_FDCWD, RENAME_EXCHANGE
    else:
        raise RuntimeError("Atomic directory exchange is unavailable on this platform")
    if result != 0:
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), destination)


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


def build_standard(env: dict[str, str], *, destination: Path | None = None,
                   backup: bool = False) -> Path:
    """Build both crates before publishing any part of the Standard release."""
    cargo, env = cargo_command(env)
    summary = standard_release_summary()
    crates = (ROOT / "crates/kirby_assist", ROOT / "crates/game_reader")
    plugins = {name: compile_plugin(cargo, env, crate, name)
               for name, crate in zip(tool_paths.PLUGIN_NAMES, crates, strict=True)}
    install = f"""Kirby Assist {RELEASE_VERSION} - Standard BUILD

Close Smash fully. Back up both plugins before replacing them together:
atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro
atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libgame_reader.nro
Never mix releases. Keep NRO Hook and one matching libimgui_smash.nro host;
neither dependency is bundled. Preserve all other plugins and configuration.
The ultimate/ folder contains local configuration; copy only if explicitly intended.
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
        **{tool_paths.PLUGIN_DIR / name: data for name, data in plugins.items()},
        "INSTALL.txt": install.encode(),
        RELEASE_SUMMARY_NAME: summary,
        "VALIDATION.json": (json.dumps(validation, indent=2) + "\n").encode(),
    }
    release = tool_paths.release_root(ROOT)
    output = destination / "Standard" if destination is not None else release
    if output.parent.is_symlink():
        raise RuntimeError(f"Refusing symlink release directory: {output.parent}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".standard-", dir=output.parent) as temporary:
        staged = Path(temporary) / "Standard"
        (staged / tool_paths.PLUGIN_DIR).mkdir(parents=True)
        for relative, data in files.items():
            target = staged / relative
            target.write_bytes(data)
            if target.read_bytes() != data:
                raise RuntimeError(f"Packaged bytes differ: {relative}")
        copy_deployment(staged)
        if backup:
            create_source_backup()
        publish(staged, output)
    if output == release:
        for name in ("libkirby_assist.nro", "Kirby-Assist-Standard-SD.zip"):
            (release.parent / name).unlink(missing_ok=True)
    print("Verified Standard: " + ", ".join(plugins), flush=True)
    return output


def copy_deployment(destination: Path) -> None:
    """Include only deployable TOMLs, never recordings or recovery files."""
    from sequence_validation import validate_catalog
    from sequence_sources import read_config
    source = ROOT / "deployment/ultimate/kirby_assist"
    fighters = source / "fighters"
    if (source.is_symlink() or fighters.is_symlink()
            or source.resolve() != ROOT.resolve() / "deployment/ultimate/kirby_assist" or not fighters.is_dir()):
        raise RuntimeError("Deployment configuration directories must be present and not symlinks")
    templates = source / "templates.toml"
    paths = sorted(fighters.glob("*.toml"))
    if templates.exists() or templates.is_symlink():
        paths.insert(0, templates)
    files = {}
    for path in paths:
        if path.is_symlink() or not path.is_file():
            raise RuntimeError(f"Deployment configuration must be a regular file: {path}")
        files[path.relative_to(source).as_posix()] = read_config(path)
    validate_catalog(files)
    for path, data in files.items():
        target = destination / "ultimate/kirby_assist" / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        if target.read_bytes() != data:
            raise RuntimeError(f"Deployment copy differs: {path}")


def create_source_backup() -> Path:
    """Archive the release's source tree without generated build artifacts."""
    output = tool_paths.backup_root(ROOT) / f"kirby_assist-{RELEASE_VERSION}-source.zip"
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
    return parser.parse_args(argv)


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
    latest_build = build_standard(env, backup=options.backup)
    print(f"Kirby Assist {RELEASE_VERSION} Standard build complete: {latest_build}", flush=True)
    if not options.backup:
        print("Source backup skipped; existing backups untouched.", flush=True)


if __name__ == "__main__":
    main()
