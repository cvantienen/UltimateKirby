#!/usr/bin/env python3
"""Upload/verify a selected plugin FIRST; default never reads or writes configuration.
Optional --config-direction repo-to-switch|switch-to-repo sync runs afterwards,
using per-file previews, rechecks and verified backups. --confirm-config required.
No sequences.txt, config.txt or inactive staging files are transferred.
--dry-run does not connect; --verify-only is read-only and plugin-only.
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
import json
import os
import re
from pathlib import Path, PurePosixPath

PROJECT_ROOT = Path(os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", Path(__file__).resolve().parents[2])).expanduser().resolve()
DEFAULT_RELEASE_ROOT = PROJECT_ROOT.parent
DEPLOYMENT_CONFIG = PROJECT_ROOT / "deployment/ultimate/kirby_assist/config.toml"
PLUGIN = PurePosixPath("atmosphere/contents/01006A800016E000/romfs/skyline/plugins/libkirby_assist.nro")
def verify_standard_summary(summary: bytes, *, diagnostic=False) -> None:
    """Require an unambiguous selected build label before any connection."""
    try:
        text = summary.decode("utf-8")
    except UnicodeDecodeError as error:
        raise RuntimeError("Release summary must be UTF-8 text") from error
    label, _ = tool_paths.release_mode(diagnostic=diagnostic)
    labels = re.findall(r"^Build:[ \t]*([^\r\n]+)", text, re.MULTILINE | re.IGNORECASE)
    if len(labels) != 1 or labels[0].strip() != label:
        raise RuntimeError(f"Release summary must contain exactly one Build: {label} label")


def verify_diagnostic_metadata(path: Path) -> None:
    """Reject legacy no-startup packages even when their Build label matches."""
    if path.is_symlink() or not path.is_file():
        raise RuntimeError(f"Diagnostic validation metadata missing or a symlink: {path}")
    try:
        metadata = json.loads(path.read_text(encoding="utf-8"))
    except (ValueError, UnicodeError) as error:
        raise RuntimeError("Diagnostic validation metadata must be valid JSON") from error
    if (not isinstance(metadata, dict) or metadata.get("build") != "Diagnostic"
            or metadata.get("diagnostic_mode") != "retained-live"
            or metadata.get("same_binary_execution_toggle") is not True):
        raise RuntimeError("Diagnostic requires retained-live same-binary execution metadata; rebuild this package")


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


def upload_payloads(source: Path, *, replace_sequences=False, preserve_sequences=False,
                    plugin_only=True):
    """Freeze only the plugin; configuration is a separate explicit operation."""
    if replace_sequences:
        raise ValueError('Legacy sequence replacement is unsupported; choose --config-direction')
    plugin = source / 'libkirby_assist.nro'
    if plugin.is_symlink() or not plugin.is_file():
        raise RuntimeError(f'Plugin is missing or not a regular file: {plugin}')
    data = plugin.read_bytes()
    if data[0x10:0x14] != b'NRO0':
        raise RuntimeError('libkirby_assist.nro does not have the expected NRO header')
    return ((PLUGIN, data),)


def release_version(value: str) -> str:
    try:
        return tool_paths.release_version(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error


def selected_source(version: str, *, diagnostic=False) -> Path:
    release_version(version)
    label, _ = tool_paths.release_mode(diagnostic=diagnostic)
    source = DEFAULT_RELEASE_ROOT / f"Latestbuild-{version}" / label
    if not source.is_dir() or source.is_symlink() or source.parent.is_symlink():
        raise RuntimeError(f"Selected build folder missing or a symlink: {source}. Build this {label} version first.")
    summary = source / f"RELEASE_SUMMARY-{version}.txt"
    if summary.is_symlink() or not summary.is_file():
        raise RuntimeError(f"Release summary missing or a symlink: {summary}")
    verify_standard_summary(summary.read_bytes(), diagnostic=diagnostic)
    if diagnostic:
        verify_diagnostic_metadata(source / "VALIDATION.json")
    return source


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


def upload_files(source: Path, host: str, *, port=5000, root='/', user='anonymous',
                 password='', dry_run=False, verify_only=False, version=None,
                 replace_sequences=False, preserve_sequences=False, plugin_only=True,
                 config_direction=None, fighter=None, include_menu=False,
                 repo_config=None, config_confirmed=False, smash_closed=False, config_parts=None, diagnostic=False):
    label, feature = tool_paths.release_mode(diagnostic=diagnostic)
    if source.name.startswith("Diagnostic") and source.name != label:
        raise RuntimeError(f"Retired or mismatched build folder: {source.name}; select Diagnostic with --diagnostic")
    if diagnostic and source.name != "Diagnostic":
        raise RuntimeError("Diagnostic uploads require the Diagnostic build folder")
    if feature:
        if version is None:
            raise ValueError(f"{label} uploads require a release version")
        summary = source / f"RELEASE_SUMMARY-{release_version(version)}.txt"
        if summary.is_symlink() or not summary.is_file():
            raise RuntimeError(f"Release summary missing or a symlink: {summary}")
        verify_standard_summary(summary.read_bytes(), diagnostic=diagnostic)
        verify_diagnostic_metadata(source / "VALIDATION.json")
    description = ("Diagnostic (independent feature switches; all default off; ATTACK experimental)"
                   if diagnostic else "Standard")
    print("Build: " + description, flush=True)
    host = ftp_ip(host)
    root_path = PurePosixPath(ftp_root(root))
    payloads = upload_payloads(source, replace_sequences=replace_sequences)
    plan = tuple((str(root_path / remote), data) for remote, data in payloads)
    print('Plugin verification first; unselected configuration files remain untouched.', flush=True)
    if config_parts is not None:
        if not config_parts or not set(config_parts) <= {'fighters', 'config', 'menu'}:
            raise ValueError('Choose fighters, config or menu configuration parts')
        if config_direction != 'repo-to-switch' or fighter or include_menu:
            raise ValueError('Configuration parts require repo-to-switch without fighter/include-menu options')
        print('Replace configuration parts after plugin verification: ' + ', '.join(config_parts), flush=True)
    for remote, data in plan:
        print(f'  {remote} ({len(data)} bytes; SHA-256 {hashlib.sha256(data).hexdigest()})', flush=True)
    if config_direction not in (None, 'repo-to-switch', 'switch-to-repo'):
        raise ValueError('Choose an explicit configuration direction')
    if config_direction and (root != '/' or user != 'anonymous' or password):
        raise ValueError('Optional config sync currently requires default anonymous SD-root FTP')
    if config_direction and verify_only:
        raise ValueError('Verification-only cannot synchronize configuration')
    if config_direction and not dry_run and not config_confirmed:
        raise ValueError('Explicit configuration sync requires --confirm-config')
    if config_direction == 'repo-to-switch' and not dry_run and not smash_closed:
        raise ValueError('Close Smash before replacing device configuration')
    if dry_run:
        print('Dry run: no FTP connection. Optional configuration preview occurs AFTER plugin verification.')
        return
    from lan_network import require_direct_lan_route
    require_direct_lan_route(host)
    # Fast path FIRST: no backup, configuration read, staging or authority inference.
    with ftplib.FTP() as ftp:
        ftp.connect(host, port, timeout=30)
        ftp.login(user, password)
        for remote, data in plan:
            if not verify_only:
                ftp.storbinary(f'STOR {remote}', io.BytesIO(data))
            digest = hashlib.sha256()
            ftp.retrbinary(f'RETR {remote}', digest.update)
            if digest.digest() != hashlib.sha256(data).digest():
                raise RuntimeError(f'Plugin read-back verification failed: {remote}; optional config sync was not started')
            print(f"{'Verified' if verify_only else 'Uploaded and verified'} {remote}", flush=True)
    print('FTP update complete: all 1 files verified by read-back SHA-256.', flush=True)
    print('Plugin verified; ready for testing.', flush=True)
    if config_direction:
        from sequence_transfer import Endpoint, prepare, commit
        from sequence_sources import SOURCE
        from upload_all_switches import TARGETS
        target = next((name for address, name in TARGETS if address == host), 'switch1')
        local = Endpoint('local', str(repo_config or SOURCE.parent))
        remote = Endpoint(target, '/ultimate/kirby_assist', port, host)
        origin, destination = (local, remote) if config_direction == 'repo-to-switch' else (remote, local)
        config_plan = prepare(origin, destination, fighter, include_menu=include_menu,
                              **({'parts': config_parts} if config_parts is not None else {}))
        print(config_plan.description, flush=True)
        print(config_plan.details(), flush=True)
        print(commit(config_plan, PROJECT_ROOT / '.sequence-sync-backups/upload-config'), flush=True)


def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    tool_paths.add_release_mode_options(parser)
    parser.add_argument("ip", type=ftp_ip, help="Switch FTP IP address")
    parser.add_argument("-v", "--version", required=True, type=release_version,
                        help="Built version to select, e.g. 1.1.2")
    parser.add_argument("--port", type=int, default=5000, help="FTP port (default: 5000)")
    parser.add_argument("--root", type=ftp_root, default="/", help="Server's SD-root prefix (default: /)")
    parser.add_argument("--user", default="anonymous", help="FTP login (default: anonymous)")
    parser.add_argument("--password-env", help="Read FTP password from this environment variable")
    parser.add_argument('--config-direction', choices=('repo-to-switch', 'switch-to-repo'))
    parser.add_argument('--fighter', help='only this fighter TOML; omit for the whole configuration folder')
    parser.add_argument('--include-menu', action='store_true', help='explicitly include separate menu.json')
    parser.add_argument('--repo-config', type=Path)
    parser.add_argument('--config-part', action='append', dest='config_parts',
                        choices=('fighters', 'config', 'menu'), help='replace only selected parts; repeat to combine')
    parser.add_argument('--confirm-config', action='store_true')
    parser.add_argument('--smash-closed', action='store_true')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="Check files and print paths without connecting")
    mode.add_argument("--verify-only", action="store_true", help="Compare remote files to the selected build without writing anything")
    options = parser.parse_args(argv)
    if not 1 <= options.port <= 65535:
        parser.error("--port must be 1..65535")
    if options.password_env and options.password_env not in os.environ:
        parser.error(f"Password environment variable is unset: {options.password_env}")
    return options


def main() -> None:
    options = parse_options()
    try:
        upload_files(selected_source(options.version, diagnostic=options.diagnostic), options.ip, port=options.port,
                     root=options.root, user=options.user,
                     password=os.environ[options.password_env] if options.password_env else "",
                     dry_run=options.dry_run, verify_only=options.verify_only,
                     version=options.version,
                     config_direction=options.config_direction, fighter=options.fighter,
                     include_menu=options.include_menu, repo_config=options.repo_config,
                     config_confirmed=options.confirm_config, smash_closed=options.smash_closed,
                     config_parts=options.config_parts, diagnostic=options.diagnostic)
    except (OSError, RuntimeError) as error:
        raise SystemExit(str(error)) from error


if __name__ == "__main__":
    main()
