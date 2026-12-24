#!/usr/bin/env python3
"""Upload/verify the Standard plugin pair FIRST; default never reads or writes configuration.
Optional --config-direction repo-to-switch|switch-to-repo sync runs afterwards,
using per-file previews, rechecks and optional host recovery copies. --confirm-config required.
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
import secrets
from pathlib import Path, PurePosixPath

PROJECT_ROOT = Path(os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", Path(__file__).resolve().parents[2])).expanduser().resolve()
DEFAULT_RELEASE_ROOT = PROJECT_ROOT.parent
PLUGIN_DIR = PurePosixPath("atmosphere/contents/01006A800016E000/romfs/skyline/plugins")


def regular_bytes(path: Path) -> bytes:
    if path.is_symlink() or not path.is_file():
        raise RuntimeError(f"Release file missing or not a regular file: {path}")
    return path.read_bytes()


def verify_standard_summary(summary: bytes) -> None:
    try:
        text = summary.decode("utf-8")
    except UnicodeDecodeError as error:
        raise RuntimeError("Release summary must be UTF-8 text") from error
    labels = re.findall(r"^Build:[ \t]*([^\r\n]*)", text, re.MULTILINE | re.IGNORECASE)
    if len(labels) != 1 or labels[0].strip() != "Standard":
        raise RuntimeError("Release summary must contain exactly one Build: Standard label")


def unique_keys(entries):
    result = {}
    for key, value in entries:
        if key in result:
            raise RuntimeError(f"Duplicate key in release metadata: {key}")
        result[key] = value
    return result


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


def upload_payloads(source: Path, version: str | None = None):
    """Freeze and validate exactly the two plugins before opening FTP."""
    if source.name != "Standard" or source.is_symlink() or source.parent.is_symlink() or not source.is_dir():
        raise RuntimeError(f"Expected a regular Standard build folder: {source}")
    try:
        metadata = json.loads(regular_bytes(source / "VALIDATION.json"), object_pairs_hook=unique_keys)
    except ValueError as error:
        raise RuntimeError("Standard validation metadata must be valid JSON") from error
    if not isinstance(metadata, dict) or metadata.get("build") != "Standard":
        raise RuntimeError("Expected Standard build metadata")
    build_id = metadata.get("build_id")
    if not isinstance(build_id, str) or (version is not None and build_id != version):
        raise RuntimeError("Release version does not match metadata")
    verify_standard_summary(regular_bytes(source / f"RELEASE_SUMMARY-{release_version(build_id)}.txt"))
    hashes = metadata.get("plugins")
    if not isinstance(hashes, dict) or set(hashes) != set(tool_paths.PLUGIN_NAMES):
        raise RuntimeError("Release metadata must identify both Standard plugins")
    payloads = []
    for name in tool_paths.PLUGIN_NAMES:
        data = regular_bytes(source / name)
        tool_paths.validate_nro(data, name)
        if hashes[name] != hashlib.sha256(data).hexdigest():
            raise RuntimeError(f"{name} SHA-256 does not match release metadata")
        payloads.append((PLUGIN_DIR / name, data))
    if payloads[0][1] == payloads[1][1]:
        raise RuntimeError("Standard plugins cannot be identical")
    return tuple(payloads)


def release_version(value: str) -> str:
    try:
        return tool_paths.release_version(value)
    except ValueError as error:
        raise argparse.ArgumentTypeError(str(error)) from error


def selected_source(version: str) -> Path:
    source = DEFAULT_RELEASE_ROOT / f"Latestbuild-{release_version(version)}" / "Standard"
    upload_payloads(source, version)
    return source


def read_plugin(ftp, path):
    from lan_network import read_ftp_file
    return read_ftp_file(ftp, path, limit=64 * 1024 * 1024)


def verify_remote(ftp, path, expected):
    data = read_plugin(ftp, path)
    if data is None or hashlib.sha256(data).digest() != hashlib.sha256(expected).digest():
        raise RuntimeError(f"Plugin read-back verification failed: {path}")


def backup_plugins(originals, host, port, token):
    folder = PROJECT_ROOT.parent / (PROJECT_ROOT.name + '-workbench-state') / 'plugin-recovery' / f'{host}-{port}-{token}'
    if folder.parent.is_symlink() or folder.parent.parent.is_symlink():
        raise RuntimeError(f"Unexpected recovery directory: {folder.parent}")
    folder.mkdir(parents=True, mode=0o700)
    for path, data in originals.items():
        if data is not None:
            target = folder / PurePosixPath(path).name
            with target.open('xb') as stream:
                stream.write(data)
            if regular_bytes(target) != data:
                raise RuntimeError(f"Plugin backup verification failed: {target}")
    print(f"Previous plugins backed up: {folder}", flush=True)


def publish_plugins(ftp, plan, host, port, backup):
    token = secrets.token_hex(12)
    originals = {path: read_plugin(ftp, path) for path, _ in plan}
    if all(originals[path] == data for path, data in plan):
        return
    if backup and any(data is not None for data in originals.values()):
        backup_plugins(originals, host, port, token)
    pending = {}
    moved = {}
    replacing = {}
    try:
        for path, data in plan:
            staged = f'{path}.{token}.pending'
            pending[path] = staged
            ftp.storbinary('STOR ' + staged, io.BytesIO(data))
            verify_remote(ftp, staged, data)
        for path, data in plan:
            if read_plugin(ftp, path) != originals[path]:
                raise RuntimeError(f'Destination changed before overwrite: {path}')
            if originals[path] is not None:
                moved[path] = f'{path}.{token}.rollback'
                ftp.rename(path, moved[path])
                verify_remote(ftp, moved[path], originals[path])
            # A rename may succeed even if its response is lost.
            replacing[path] = data
            ftp.rename(pending[path], path)
            del pending[path]
        for path, data in plan:
            verify_remote(ftp, path, data)
    except BaseException as error:
        failures = []
        for path in reversed(originals):
            if path not in moved and path not in replacing:
                continue
            try:
                current = read_plugin(ftp, path)
                if path in moved:
                    previous = read_plugin(ftp, moved[path])
                    if current == originals[path] and previous is None:
                        continue
                    if previous != originals[path]:
                        raise RuntimeError('Recovery copy changed; refusing to remove live plugin')
                if current is not None:
                    if current != replacing.get(path):
                        raise RuntimeError('Destination changed; refusing to remove it')
                    ftp.delete(path)
                if path in moved:
                    ftp.rename(moved[path], path)
                if read_plugin(ftp, path) != originals[path]:
                    raise RuntimeError('Restored plugin differs from original')
            except Exception as failure:
                failures.append(f'{moved.get(path, path)}: {failure}')
        if failures:
            raise RuntimeError(f'{error}; manual recovery required: ' + '; '.join(failures)) from error
        raise
    finally:
        for staged in pending.values():
            try:
                ftp.delete(staged)
            except ftplib.all_errors:
                pass
    for previous in moved.values():
        try:
            ftp.delete(previous)
        except ftplib.all_errors as error:
            raise RuntimeError(f'Pair verified; retained recovery file {previous}: {error}') from error


def upload_files(source: Path, host: str, *, port=5000, root='/', user='anonymous',
                 password='', dry_run=False, verify_only=False, version=None,
                 config_direction=None, fighter=None, target=None,
                 repo_config=None, config_confirmed=False, smash_closed=False, config_parts=None, backup=True):
    if type(backup) is not bool:
        raise ValueError('Backup must be a boolean')
    print("Build: Standard", flush=True)
    host = ftp_ip(host)
    root_path = PurePosixPath(ftp_root(root))
    payloads = upload_payloads(source, version)
    plan = tuple((str(root_path / remote), data) for remote, data in payloads)
    print('Plugin verification first; unselected configuration files remain untouched.', flush=True)
    if config_parts is not None:
        if not config_parts or not set(config_parts) <= {'fighters', 'config'}:
            raise ValueError('Choose fighters or config (templates only)')
        if config_direction != 'repo-to-switch' or fighter:
            raise ValueError('Configuration parts require repo-to-switch without fighter options')
        print('Replace configuration parts after plugin verification: ' + ', '.join(config_parts), flush=True)
    for remote, data in plan:
        print(f'  {remote} ({len(data)} bytes; SHA-256 {hashlib.sha256(data).hexdigest()})', flush=True)
    if config_direction not in (None, 'repo-to-switch', 'switch-to-repo'):
        raise ValueError('Choose an explicit configuration direction')
    if config_direction:
        from lan_network import TARGETS
        if target is None:
            target = next((name for address, name in TARGETS if address == host), None)
        if target not in ('switch1', 'switch2'):
            raise ValueError('Specify --target switch1 or switch2 for a custom configuration route')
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
    with ftplib.FTP() as ftp:
        ftp.connect(host, port, timeout=30)
        ftp.login(user, password)
        if verify_only:
            for path, data in plan:
                verify_remote(ftp, path, data)
        else:
            publish_plugins(ftp, plan, host, port, backup)
    print('FTP update complete: both plugins verified by read-back SHA-256.', flush=True)
    if config_direction:
        from sequence_transfer import Endpoint, prepare, commit
        from sequence_sources import SOURCE
        local = Endpoint('local', str(repo_config or SOURCE.parent))
        remote = Endpoint(target, '/ultimate/kirby_assist', port, host)
        origin, destination = (local, remote) if config_direction == 'repo-to-switch' else (remote, local)
        config_plan = prepare(origin, destination, fighter,
                              **({'parts': config_parts} if config_parts is not None else {}))
        print(config_plan.description, flush=True)
        print(config_plan.details(), flush=True)
        backup_root = PROJECT_ROOT.parent / (PROJECT_ROOT.name + '-workbench-state') / 'config-recovery'
        print(commit(config_plan, backup_root if backup else None), flush=True)


def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ip", type=ftp_ip, help="Switch FTP IP address")
    parser.add_argument("-v", "--version", required=True, type=release_version,
                        help="Built version to select, e.g. 1.1.2")
    parser.add_argument("--port", type=int, default=5000, help="FTP port (default: 5000)")
    parser.add_argument("--root", type=ftp_root, default="/", help="Server's SD-root prefix (default: /)")
    parser.add_argument("--user", default="anonymous", help="FTP login (default: anonymous)")
    parser.add_argument("--password-env", help="Read FTP password from this environment variable")
    parser.add_argument('--target', choices=('switch1', 'switch2'), help='Device label for custom FTP routes')
    parser.add_argument('--config-direction', choices=('repo-to-switch', 'switch-to-repo'))
    parser.add_argument('--fighter', help='only this fighter TOML; omit for the whole configuration folder')
    parser.add_argument('--repo-config', type=Path)
    parser.add_argument('--config-part', action='append', dest='config_parts',
                        choices=('fighters', 'config'), help='config selects templates.toml only; repeat to combine')
    parser.add_argument('--confirm-config', action='store_true')
    parser.add_argument('--backup', action=argparse.BooleanOptionalAction, default=True,
                        help='Keep external recovery copies; --no-backup still stages and verifies writes')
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
        upload_files(selected_source(options.version), options.ip, port=options.port,
                     root=options.root, user=options.user,
                     password=os.environ[options.password_env] if options.password_env else "",
                     dry_run=options.dry_run, verify_only=options.verify_only,
                     version=options.version,
                     config_direction=options.config_direction, fighter=options.fighter, target=options.target,
                     repo_config=options.repo_config,
                     config_confirmed=options.confirm_config, smash_closed=options.smash_closed,
                     config_parts=options.config_parts, backup=options.backup)
    except (*ftplib.all_errors, RuntimeError, ValueError, argparse.ArgumentTypeError) as error:
        raise SystemExit(str(error)) from error


if __name__ == "__main__":
    main()
