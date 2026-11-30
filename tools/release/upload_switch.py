#!/usr/bin/env python3
"""Upload a selected built version after backing up installed files on the SD.

Examples (run from the project root; default FTP port 5000):
    python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 -s
    python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 -d
    python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 -s --dry-run
    python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 -s --verify-only
    python3 tools/release/upload_switch.py 192.0.2.10 -v 1.1.2 -s --root /sdcard

Reads AutoSmashMod/Latestbuild-<version>/silent or /diagnostic (default: silent).
By default reads deployment sequences.txt and uploads an inactive sequences.upload.txt copy.
--preserve-sequences uploads release files only, leaving device sequence files untouched.
--replace-sequences --smash-closed backs up and replaces active sequences.txt.
Source ZIPs stay local and are never read, uploaded, backed up, or verified on the SD.
Never builds, extracts archives, or reads the old UPLOAD folder.
Close Smash and start the Switch FTP server first.
Diagnostic uploads require typing yes only when targeting an IP ending in .106.
Before replacing anything, retrieve all existing selected destination files,
copy them to /ultimate/kirby_assist/bak/, and read back every backup to
verify SHA-256. Failed backup means no installed files are overwritten.
Missing files have nothing to back up; directory listings must confirm absence.
Each run overwrites the previous backup files in that same flat directory.
Only selected installed files and their backup copies are written. No directory sync, deletion, or rename.
--dry-run never connects; --verify-only reads without making backups or changes.
"""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths


import argparse
import ftplib
import hashlib
import io
import os
import re
from pathlib import Path, PurePosixPath

from sequence_validation import validate_sequences
from sequence_sources import assemble

PROJECT_ROOT = Path(os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", Path(__file__).resolve().parents[2])).expanduser().resolve()
DEFAULT_RELEASE_ROOT = PROJECT_ROOT.parent
DEPLOYMENT_SEQUENCES = PROJECT_ROOT / "deployment/ultimate/kirby_assist/sequences.txt"
PLUGIN = PurePosixPath("atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro")
CONFIG = PurePosixPath("ultimate/kirby_assist/config.txt")
SEQUENCES = PurePosixPath("ultimate/kirby_assist/sequences.upload.txt")
ACTIVE_SEQUENCES = PurePosixPath("ultimate/kirby_assist/sequences.txt")
SUMMARY = PurePosixPath("ultimate/kirby_assist/RELEASE_SUMMARY.txt")

# Reject legacy SD log sinks regardless of the selected build label.
LOG_MARKERS = (
    b"sd:/ultimate/kirby_assist/status.log",
    b"sd:/ultimate/kirby_assist/performance.log",
)


def verify_build_variant(binary: bytes, summary: bytes) -> str:
    """Reject legacy SD log sinks before FTP; variant labels no longer imply logging."""
    try:
        text = summary.decode("utf-8")
    except UnicodeDecodeError as error:
        raise RuntimeError("Release summary must be UTF-8 text") from error
    labels = re.findall(r"^Build:[ \t]*([^\r\n]+)", text, re.MULTILINE | re.IGNORECASE)
    if len(labels) > 1:
        raise RuntimeError("Release summary contains multiple Build labels")
    expected = labels[0].strip().lower() if labels else None
    if expected not in (None, "silent", "diagnostic"):
        raise RuntimeError("Release summary Build label must be SILENT or DIAGNOSTIC")
    if any(marker in binary for marker in LOG_MARKERS):
        raise RuntimeError("SD diagnostic logging is forbidden in every build; refusing upload")
    variant = expected or "silent"
    print(f"Local build check passed: {variant.upper()} label; SD log markers absent. "
          "Binary marker checks do not prove runtime Training isolation.", flush=True)
    return variant


def ftp_root(value: str) -> str:
    if (not value.startswith("/") or "\\" in value
            or any(ord(char) < 32 or ord(char) == 127 for char in value)
            or any(part in (".", "..") for part in value.split("/"))):
        raise argparse.ArgumentTypeError("FTP root must be an absolute path without traversal/control characters")
    return str(PurePosixPath(value))


def ftp_ip(value: str) -> str:
    from lan_network import private_ipv4
    try:
        return private_ipv4(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError("Supply the Switch RFC1918 private IPv4, without ftp:// or a port") from error


def upload_payloads(source: Path, *, replace_sequences: bool = False, preserve_sequences: bool = False) -> tuple[tuple[PurePosixPath, bytes], ...]:
    """Read prepared binaries/config and current deployment sequences; ignore source ZIPs."""
    summary = source / "RELEASE_SUMMARY.txt"
    candidates = list(source.glob("RELEASE_SUMMARY-*.txt"))
    if summary.exists() or summary.is_symlink():
        candidates.append(summary)
    if len(candidates) != 1:
        raise RuntimeError(f"Place exactly one RELEASE_SUMMARY.txt or RELEASE_SUMMARY-<version>.txt in {source}")
    paths = (source / "config.txt", candidates[0], source / "libkirby_assist.nro")
    payloads = []
    for path, remote in zip(paths, (CONFIG, SUMMARY, PLUGIN)):
        if path.is_symlink() or not path.is_file():
            raise RuntimeError(f"Required upload file is missing, not a regular file, or a symlink: {path}")
        data = path.read_bytes()
        if not data.strip():
            raise RuntimeError(f"Upload file is empty: {path}")
        payloads.append((remote, data))
    if payloads[-1][1][0x10:0x14] != b"NRO0":
        raise RuntimeError("libkirby_assist.nro does not have the expected NRO header")
    verify_build_variant(payloads[-1][1], payloads[1][1])
    if preserve_sequences and replace_sequences:
        raise ValueError('Cannot preserve and replace sequences together')
    if not preserve_sequences:
        sequence_path = DEPLOYMENT_SEQUENCES
        if sequence_path.is_symlink() or not sequence_path.is_file():
            raise RuntimeError(f"Required deployment sequence file is missing or not a regular file: {sequence_path}")
        sequence_bytes = assemble(sequence_path)
        # Validate the frozen upload bytes before backup, verification or FTP writes.
        validate_sequences(sequence_bytes)
        payloads.insert(-1, (ACTIVE_SEQUENCES if replace_sequences else SEQUENCES, sequence_bytes))
    # Source archives and obsolete profiles are not part of the upload allowlist.
    # Freeze only selected payload bytes before connecting.
    return tuple(payloads)


def release_version(value: str) -> str:
    if not re.fullmatch(r"[0-9]+(?:\.[0-9]+){1,3}(?:[-+][A-Za-z0-9][A-Za-z0-9.-]*)?", value):
        raise argparse.ArgumentTypeError("Version must look like 1.1.2, without a path or Latestbuild- prefix")
    return value


def selected_source(version: str, variant: str) -> Path:
    source = DEFAULT_RELEASE_ROOT / f"Latestbuild-{version}" / variant
    if not source.is_dir() or source.is_symlink() or source.parent.is_symlink():
        raise RuntimeError(f"Selected build folder missing or a symlink: {source}. Build this version/variant first.")
    return source


def verify_selection(payloads, version: str | None, variant: str | None) -> None:
    summary = next(data for remote, data in payloads if remote == SUMMARY).decode("utf-8")
    if variant is not None:
        labels = re.findall(r"^Build:[ \t]*([^\r\n]+)", summary, re.MULTILINE | re.IGNORECASE)
        if len(labels) != 1 or labels[0].strip().lower() != variant:
            raise RuntimeError(f"Selected {variant.upper()} folder must contain a matching Build label")
    if version is not None:
        versions = re.findall(r"^Kirby Assist[ \t]+([^\s]+)[ \t]*$", summary, re.MULTILINE)
        if versions != [version]:
            raise RuntimeError(f"Selected version {version} does not match the release summary")


def read_existing(ftp: ftplib.FTP, remote: str) -> bytes | None:
    data = io.BytesIO()
    try:
        ftp.retrbinary(f"RETR {remote}", data.write)
    except (ftplib.error_perm, ftplib.error_temp) as error:
        if str(error)[:3] not in ("450", "550"):
            raise
        # Switch servers may use 450 or 550 for missing files, but also for
        # permission/transient errors. Only skip when a successful parent
        # listing confirms this filename is absent; never silently skip a denial.
        name = PurePosixPath(remote).name
        entries = ftp.nlst(str(PurePosixPath(remote).parent))
        if any(PurePosixPath(entry.rstrip("/")).name == name for entry in entries):
            raise RuntimeError(f"Existing destination cannot be read for backup: {remote}") from error
        print(f"Not installed, no backup needed: {remote}", flush=True)
        return None
    return data.getvalue()


def backup_installed(ftp: ftplib.FTP, plan, backup: PurePosixPath) -> None:
    # Fetch every original before making any backup or replacing any installed file.
    originals = []
    for remote, _ in plan:
        try:
            data = read_existing(ftp, remote)
        except (OSError, EOFError, ftplib.Error, RuntimeError) as error:
            raise RuntimeError(f"Reading installed file for backup failed: {remote}: {error}") from error
        if data is not None:
            originals.append((remote, data))
    if not originals:
        print("No selected files previously installed; no backup required.", flush=True)
        return
    base = backup
    try:
        ftp.cwd(str(base))
    except (ftplib.error_perm, ftplib.error_temp) as error:
        if str(error)[:3] not in ("450", "550"):
            raise RuntimeError(f"Checking backup directory failed: {base}: {error}") from error
        try:
            ftp.mkd(str(base))
        except ftplib.Error as mkdir_error:
            raise RuntimeError(f"Creating backup directory failed: {base}: {mkdir_error}") from mkdir_error
    print(f"Backing up installed files to {backup}", flush=True)
    for remote, data in originals:
        destination = str(backup / PurePosixPath(remote).name)
        ftp.storbinary(f"STOR {destination}", io.BytesIO(data))
        digest = hashlib.sha256()
        ftp.retrbinary(f"RETR {destination}", digest.update)
        if digest.digest() != hashlib.sha256(data).digest():
            raise RuntimeError(f"Backup read-back verification failed: {destination}")
        print(f"Backed up and verified {remote} -> {destination}", flush=True)
    print("All existing selected files backed up and verified; starting replacements.", flush=True)


def upload_files(source: Path, host: str, *, port: int = 5000, root: str = "/",
                 user: str = "anonymous", password: str = "", dry_run: bool = False,
                 verify_only: bool = False, version: str | None = None,
                 variant: str | None = None, replace_sequences: bool = False,
                 preserve_sequences: bool = False,
                 allow_diagnostic_on_silent_ip: bool = False) -> None:
    host = ftp_ip(host)
    root_path = PurePosixPath(ftp_root(root))
    payloads = upload_payloads(source, replace_sequences=replace_sequences, preserve_sequences=preserve_sequences)
    verify_selection(payloads, version, variant)
    plan = tuple((str(root_path / remote), data) for remote, data in payloads)
    operation = "verification" if verify_only else "update"
    backup = root_path / "ultimate/kirby_assist/bak"
    print(f"Source: {source}\nFTP {operation} to {host}:{port}; {len(plan)} selected files:", flush=True)
    if preserve_sequences:
        print('Device sequence files are untouched; this release uses the current device sequences.txt.', flush=True)
    else:
        print(f"Sequences source (current deployment): {DEPLOYMENT_SEQUENCES}", flush=True)
        print("Active sequences.txt will be backed up and replaced." if replace_sequences else
              "Active sequences.txt is preserved; sequences.upload.txt is a separate, inactive copy.", flush=True)
    for remote, data in plan:
        print(f"  {remote} ({len(data):,} bytes; SHA-256 {hashlib.sha256(data).hexdigest()})", flush=True)
    if not verify_only:
        print(f"Existing selected files will be backed up and verified in: {backup}", flush=True)
    if dry_run:
        print("Dry run: no FTP connection or remote changes.", flush=True)
        return
    binary = next(data for remote, data in payloads if remote == PLUGIN)
    summary = next(data for remote, data in payloads if remote == SUMMARY)
    variant = verify_build_variant(binary, summary)
    if (not verify_only and host.endswith(".106") and not allow_diagnostic_on_silent_ip
            and variant == "diagnostic"):
        try:
            answer = input("Are you sure you want to upload diagnostic? Type yes to continue [default: no]: ")
        except (EOFError, KeyboardInterrupt):
            answer = ""
        if answer.strip().lower() != "yes":
            print("Upload cancelled. No FTP connection or remote changes.", flush=True)
            return
    from lan_network import require_direct_lan_route
    require_direct_lan_route(host)
    total = len(plan)
    completed: list[str] = []
    current: str | None = None
    upload_started = False
    try:
        with ftplib.FTP() as ftp:
            ftp.connect(host, port, timeout=30)
            ftp.login(user, password)
            # Installed destination directories must already exist.
            for parent in sorted({str(PurePosixPath(path).parent) for path, _ in plan}):
                try:
                    ftp.cwd(parent)
                except (ftplib.error_perm, ftplib.error_temp) as error:
                    raise RuntimeError(
                        f"Destination directory unavailable: {parent}. "
                        "Check the FTP root/permissions; if missing, create this directory once manually. "
                        f"Server: {error}"
                    ) from error
            if not verify_only:
                backup_installed(ftp, plan, backup)
            for remote, data in plan:  # Plugin last, after config and summary.
                current = remote
                if not verify_only:
                    upload_started = True
                    ftp.storbinary(f"STOR {remote}", io.BytesIO(data))
                digest = hashlib.sha256()
                ftp.retrbinary(f"RETR {remote}", digest.update)
                if digest.digest() != hashlib.sha256(data).digest():
                    raise RuntimeError(f"Read-back verification failed for {remote}")
                completed.append(remote)
                print(f"{'Verified' if verify_only else 'Uploaded and verified'} {remote}", flush=True)
                current = None
    except (OSError, EOFError, ftplib.Error, RuntimeError) as error:
        state = ("The selected destinations may be partially updated. " if upload_started
                 else "No installed files were uploaded or changed. ")
        raise RuntimeError(
            f"FTP {operation} stopped; verified {len(completed)}/{total} files. "
            f"{state}Current file: {current or 'none (preflight/connection/close)'}. "
            f"Backup location (may be incomplete if backup failed): {backup}. "
            f"Only selected destinations and this backup directory may have been written. {error}"
        ) from error
    print(f"FTP {operation} complete: all {total} files verified by read-back SHA-256.", flush=True)



def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ip", type=ftp_ip, help="Switch FTP IP address")
    parser.add_argument("-v", "--version", required=True, type=release_version,
                        help="Built version to select, e.g. 1.1.2")
    variants = parser.add_mutually_exclusive_group()
    variants.add_argument("-s", "--silent", dest="variant", action="store_const", const="silent",
                          help="Upload silent variant (default)")
    variants.add_argument("-d", "--diagnostic", dest="variant", action="store_const", const="diagnostic",
                          help="Upload diagnostic variant (requires confirmation)")
    parser.set_defaults(variant="silent")
    parser.add_argument("--port", type=int, default=5000, help="FTP port (default: 5000)")
    parser.add_argument("--root", type=ftp_root, default="/", help="Server's SD-root prefix (default: /)")
    parser.add_argument("--user", default="anonymous", help="FTP login (default: anonymous)")
    parser.add_argument("--password-env", help="Read FTP password from this environment variable")
    sequence_mode = parser.add_mutually_exclusive_group()
    sequence_mode.add_argument("--replace-sequences", action="store_true", help="back up and replace active sequences.txt instead of staging an inactive copy")
    sequence_mode.add_argument("--preserve-sequences", action="store_true", help="upload/verify release files only; do not read or write active or staged sequences")
    parser.add_argument("--allow-diagnostic-on-silent-ip", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--smash-closed", action="store_true", help="confirm Smash is fully closed; required for active sequence replacement")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="Check files and print paths without connecting")
    mode.add_argument("--verify-only", action="store_true", help="Compare remote files to the selected build without writing anything")
    options = parser.parse_args(argv)
    if options.replace_sequences and not options.smash_closed and not (options.dry_run or options.verify_only):
        parser.error("Close Smash, then use --replace-sequences --smash-closed")
    if not 1 <= options.port <= 65535:
        parser.error("--port must be 1..65535")
    if options.password_env and options.password_env not in os.environ:
        parser.error(f"Password environment variable is unset: {options.password_env}")
    return options


def main() -> None:
    options = parse_options()
    try:
        upload_files(selected_source(options.version, options.variant), options.ip, port=options.port,
                     root=options.root, user=options.user,
                     password=os.environ[options.password_env] if options.password_env else "",
                     dry_run=options.dry_run, verify_only=options.verify_only,
                     version=options.version, variant=options.variant,
                     replace_sequences=options.replace_sequences,
                     preserve_sequences=options.preserve_sequences,
                     allow_diagnostic_on_silent_ip=options.allow_diagnostic_on_silent_ip)
    except (OSError, RuntimeError) as error:
        raise SystemExit(str(error)) from error


if __name__ == "__main__":
    main()
