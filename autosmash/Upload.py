#!/usr/bin/env python3
"""Upload an existing AutoSmash build and selected files to the Switch over FTP.

Examples (from the autosmash directory; default FTP port 5000):
    python3 Upload.py.py 192.168.1.106 --dry-run
    python3 Upload.py.py 192.168.1.106 --smash-closed
    python3 Upload.py.py 192.168.1.106 --build /path/to/libautosmash.nro --smash-closed
    python3 Upload.py.py 192.168.1.106 --verify-only
    python3 Upload.py.py 192.168.1.106 --skip-config --smash-closed
    python3 Upload.py.py 192.168.1.106 --files-only --file local.txt ultimate/autosmash/local.txt --smash-closed

Defaults are relative to this script, not the working directory:
    target/aarch64-skyline-switch/release/libautosmash.nro
    config/config.toml
The plugin goes to atmosphere/contents/01006A800016E000/romfs/skyline/plugins/;
configuration goes to ultimate/autosmash/config.toml. Use --skip-config to
preserve settings saved on the Switch. Repeat --file LOCAL SD_PATH for extra
files; SD_PATH must be relative to --root (default /).

Close Smash and start its FTP server before uploading. Uploads overwrite only
selected files, create missing destination directories, and verify every file
by SHA-256 read-back. There are no backups, builds, archive extraction, deletion,
or directory synchronization. Failures can leave a partial update.
--dry-run never connects; --verify-only never writes or creates directories.
FTP is unencrypted; use only on a trusted private LAN.
"""
from __future__ import annotations

import argparse
import ftplib
import hashlib
import io
import os
import ipaddress
from pathlib import Path, PurePosixPath

PROJECT_ROOT = Path(__file__).resolve().parent
DEFAULT_BUILD = PROJECT_ROOT / "target/aarch64-skyline-switch/release/libautosmash.nro"
DEFAULT_CONFIG = PROJECT_ROOT / "config/config.toml"
PLUGIN = PurePosixPath("atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libautosmash.nro")
CONFIG = PurePosixPath("ultimate/autosmash/config.toml")


def ftp_root(value: str) -> str:
    if (not value.startswith("/") or "\\" in value
            or any(ord(char) < 32 or ord(char) == 127 for char in value)
            or any(part in (".", "..") for part in value.split("/"))):
        raise argparse.ArgumentTypeError("FTP root must be an absolute path without traversal/control characters")
    return str(PurePosixPath(value))


def ftp_ip(value: str) -> str:
    try:
        address = ipaddress.IPv4Address(value)
    except ipaddress.AddressValueError as error:
        raise argparse.ArgumentTypeError("Supply the Switch private IPv4, without ftp:// or a port") from error
    if not any(address in ipaddress.IPv4Network(network)
               for network in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")):
        raise argparse.ArgumentTypeError("Switch IP must be an RFC1918 private IPv4 address")
    return str(address)


def sd_path(value: str) -> PurePosixPath:
    if (not value or value.startswith("/") or value.endswith("/") or "\\" in value or ":" in value
            or any(ord(char) < 32 or ord(char) == 127 for char in value)
            or any(part in ("", ".", "..") for part in value.split("/"))):
        raise argparse.ArgumentTypeError("SD file path must be relative, without traversal/control characters")
    return PurePosixPath(value)


def upload_payloads(build: Path | None, config: Path | None,
                    files: list[list[str]] | None = None) -> tuple[tuple[PurePosixPath, bytes], ...]:
    selected = []
    if config is not None:
        selected.append((config, CONFIG))
    selected.extend((Path(local).expanduser(), sd_path(remote)) for local, remote in files or [])
    if build is not None:
        selected.append((build, PLUGIN))
    if not selected:
        raise RuntimeError("No files selected; provide --file or enable the build/config upload")
    destinations = [remote for _, remote in selected]
    if len(set(destinations)) != len(destinations):
        raise RuntimeError("Multiple selected files have the same SD destination")
    if any(parent in destinations for remote in destinations for parent in remote.parents):
        raise RuntimeError("A selected SD file path is also another file's directory")
    payloads = []
    for path, remote in selected:
        if path.is_symlink() or not path.is_file():
            raise RuntimeError(f"Upload file is missing, not a regular file, or a symlink: {path}")
        data = path.read_bytes()
        if not data:
            raise RuntimeError(f"Upload file is empty: {path}")
        if remote.suffix.lower() == ".nro" and data[0x10:0x14] != b"NRO0":
            raise RuntimeError(f"Upload file does not have the expected NRO header: {path}")
        payloads.append((remote, data))
    # Install plugins last so configuration and extra files are verified first.
    payloads.sort(key=lambda item: item[0].suffix.lower() == ".nro")
    return tuple(payloads)


def ensure_directory(ftp: ftplib.FTP, directory: PurePosixPath, *, create: bool) -> None:
    for path in (*reversed(directory.parents), directory):
        try:
            ftp.cwd(str(path))
        except ftplib.error_perm as error:
            if not create or not str(error).startswith("550"):
                raise RuntimeError(f"Destination directory unavailable: {path}: {error}") from error
            ftp.mkd(str(path))
            ftp.cwd(str(path))


def upload_files(build: Path | None, host: str, *, config: Path | None = DEFAULT_CONFIG,
                 files: list[list[str]] | None = None, port: int = 5000, root: str = "/",
                 user: str = "anonymous", password: str = "", dry_run: bool = False,
                 verify_only: bool = False, smash_closed: bool = False) -> None:
    host = ftp_ip(host)
    root_path = PurePosixPath(ftp_root(root))
    if not 1 <= port <= 65535:
        raise ValueError("FTP port must be 1..65535")
    if dry_run and verify_only:
        raise ValueError("Cannot combine dry-run and verify-only")
    if not (dry_run or verify_only or smash_closed):
        raise RuntimeError("Close Smash, then use --smash-closed before uploading")
    payloads = upload_payloads(build, config, files)
    plan = tuple((str(root_path / remote), data) for remote, data in payloads)
    operation = "verification" if verify_only else "upload"
    print(f"FTP {operation} to {host}:{port}; {len(plan)} selected files:", flush=True)
    for remote, data in plan:
        print(f"  {remote} ({len(data):,} bytes; SHA-256 {hashlib.sha256(data).hexdigest()})", flush=True)
    if dry_run:
        print("Dry run: no FTP connection or remote changes.", flush=True)
        return
    completed: list[str] = []
    current: str | None = None
    upload_started = False
    try:
        with ftplib.FTP() as ftp:
            ftp.connect(host, port, timeout=30)
            ftp.login(user, password)
            for parent in sorted({PurePosixPath(path).parent for path, _ in plan}):
                ensure_directory(ftp, parent, create=not verify_only)
            for remote, data in plan:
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
        state = ("Selected files may be partially updated; no backups were made. " if upload_started
                 else "No files were uploaded; destination directories may have been created. "
                 if not verify_only else "No remote changes were made. ")
        raise RuntimeError(
            f"FTP {operation} stopped; verified {len(completed)}/{len(plan)} files. "
            f"{state}Current file: {current or 'none (preflight/connection/close)'}. {error}"
        ) from error
    print(f"FTP {operation} complete: all {len(plan)} files verified by read-back SHA-256.", flush=True)


def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("ip", type=ftp_ip, help="Switch private LAN IPv4 address")
    parser.add_argument("--build", type=Path, default=DEFAULT_BUILD, help=f"Existing NRO (default: {DEFAULT_BUILD})")
    parser.add_argument("--config", type=Path, default=DEFAULT_CONFIG, help=f"Configuration (default: {DEFAULT_CONFIG})")
    parser.add_argument("--skip-config", action="store_true", help="Preserve configuration on the Switch")
    parser.add_argument("--files-only", action="store_true", help="Upload only explicit --file selections")
    parser.add_argument("--file", nargs=2, action="append", metavar=("LOCAL", "SD_PATH"),
                        help="Additional local file and SD-relative destination; repeat as needed")
    parser.add_argument("--port", type=int, default=5000, help="FTP port (default: 5000)")
    parser.add_argument("--root", type=ftp_root, default="/", help="Server's SD-root prefix (default: /)")
    parser.add_argument("--user", default="anonymous", help="FTP login (default: anonymous)")
    parser.add_argument("--password-env", help="Read FTP password from this environment variable")
    parser.add_argument("--smash-closed", action="store_true", help="Confirm Smash is fully closed; required for uploads")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="Check files and print paths without connecting")
    mode.add_argument("--verify-only", action="store_true", help="Compare selected remote files without writing")
    options = parser.parse_args(argv)
    if not (options.smash_closed or options.dry_run or options.verify_only):
        parser.error("Close Smash, then use --smash-closed before uploading")
    if options.files_only and not options.file:
        parser.error("--files-only requires at least one --file LOCAL SD_PATH")
    if not 1 <= options.port <= 65535:
        parser.error("--port must be 1..65535")
    if options.password_env and options.password_env not in os.environ:
        parser.error(f"Password environment variable is unset: {options.password_env}")
    for _, remote in options.file or []:
        try:
            sd_path(remote)
        except argparse.ArgumentTypeError as error:
            parser.error(str(error))
    return options


def main() -> None:
    options = parse_options()
    try:
        upload_files(None if options.files_only else options.build.expanduser(), options.ip,
                     config=None if options.skip_config or options.files_only else options.config.expanduser(),
                     files=options.file, port=options.port, root=options.root, user=options.user,
                     password=os.environ[options.password_env] if options.password_env else "",
                     dry_run=options.dry_run, verify_only=options.verify_only,
                     smash_closed=options.smash_closed)
    except (OSError, RuntimeError, ValueError, argparse.ArgumentTypeError) as error:
        raise SystemExit(str(error)) from error


if __name__ == "__main__":
    main()
