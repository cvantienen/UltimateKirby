#!/usr/bin/env python3
"""Upload selected plugins to both saved routes; plugin-only by default.
Each target is attempted independently. Optional explicit TOML configuration
sync occurs only after that target's plugin has been uploaded and verified.
"""
from __future__ import annotations

import sys as _tool_sys
from pathlib import Path as _ToolPath
_tool_sys.path.insert(0, str(_ToolPath(__file__).resolve().parents[1]))
import tool_paths


import argparse
import subprocess
import sys
from pathlib import Path

import upload_switch
from lan_network import TARGETS, load_routes, saved_route, validate_distinct_hosts


def deployment_plan(version: str):
    upload_switch.release_version(version)
    preferences = load_routes(upload_switch.PROJECT_ROOT)
    routes = [(*saved_route(preferences, name), name) for _, name in TARGETS]
    validate_distinct_hosts([host for host, _, _ in routes])
    return routes


def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    tool_paths.add_release_mode_options(parser)
    parser.add_argument("-v", "--version", required=True, type=upload_switch.release_version)
    parser.add_argument("--config-direction", choices=("repo-to-switch", "switch-to-repo"))
    parser.add_argument("--confirm-config", action="store_true")
    parser.add_argument('--backup', action=argparse.BooleanOptionalAction, default=True)
    parser.add_argument("--fighter")
    parser.add_argument("--smash-closed", action="store_true", help="confirm Smash is fully closed on both Switches")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true")
    mode.add_argument("--verify-only", action="store_true")
    return parser.parse_args(argv)


def main() -> None:
    options = parse_options()
    if options.config_direction == "switch-to-repo":
        raise SystemExit("Import from one Switch at a time with upload_switch.py to avoid overwriting the first import")
    try:
        routes = deployment_plan(options.version)
    except (ValueError, OSError) as error:
        raise SystemExit(f"Invalid saved Switch routes: {error}") from error
    failures: list[str] = []
    uploader = tool_paths.helper_path(tool_paths.TOOLS_ROOT, "upload_switch.py")
    bundled = getattr(sys, "frozen", False) and not uploader.is_file()
    label, feature = tool_paths.release_mode(diagnostic=options.diagnostic)
    for host, port, target in routes:
        print(f"\n=== {host}:{port}: {target.upper()} {options.version} {label} ===", flush=True)
        command = [
            sys.executable,
            *( ["--workbench-helper", "upload_switch"] if bundled else [str(uploader)] ),
            host,
            "-v",
            options.version, "--port", str(port), "--target", target,
        ]
        if feature:
            command.append("--" + feature)
        if options.config_direction:
            command += ['--config-direction', options.config_direction]
        if options.confirm_config:
            command.append('--confirm-config')
        if not options.backup:
            command.append('--no-backup')
        if options.fighter:
            command += ['--fighter', options.fighter]
        if options.smash_closed:
            command.append("--smash-closed")
        if options.dry_run:
            command.append("--dry-run")
        elif options.verify_only:
            command.append("--verify-only")
        result = subprocess.run(command, check=False)
        if result.returncode != 0:
            failures.append(f"{host} ({target}): uploader exited {result.returncode}")
            print(f"FAILED: {failures[-1]}", flush=True)
    if failures:
        raise SystemExit("\nDeployment finished with failures:\n  " + "\n  ".join(failures))
    print("Dry run complete. No devices contacted." if options.dry_run else "Every configured Switch verified.", flush=True)


if __name__ == "__main__":
    main()
