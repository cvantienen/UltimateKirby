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
import os

import upload_switch


TARGETS = (
    ("192.168.1.106", "switch1"),
    ("192.168.1.142", "switch2"),
)


def deployment_plan(version: str) -> tuple[tuple[str, str], ...]:
    """Return configured device routes; each receives the same explicitly selected package."""
    upload_switch.release_version(version)
    return TARGETS


def parse_options(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    tool_paths.add_release_mode_options(parser)
    parser.add_argument("-v", "--version", required=True, type=upload_switch.release_version)
    parser.add_argument("--config-direction", choices=("repo-to-switch", "switch-to-repo"))
    parser.add_argument("--confirm-config", action="store_true")
    parser.add_argument("--fighter")
    parser.add_argument("--include-menu", action="store_true")
    parser.add_argument("--smash-closed", action="store_true", help="confirm Smash is fully closed on both Switches")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true")
    mode.add_argument("--verify-only", action="store_true")
    options = parser.parse_args(argv)
    return options


def main() -> None:
    if os.environ.get("KIRBY_ASSIST_FROZEN_ROOT"):
        import upload_switch
        from pathlib import Path

        project_root = Path(os.environ["KIRBY_ASSIST_FROZEN_ROOT"]).resolve()
        upload_switch.PROJECT_ROOT = project_root
        upload_switch.DEFAULT_RELEASE_ROOT = project_root.parent
        upload_switch.DEPLOYMENT_CONFIG = project_root / "deployment/ultimate/kirby_assist/config.toml"
    options = parse_options()
    failures: list[str] = []
    uploader = tool_paths.helper_path(tool_paths.TOOLS_ROOT, "upload_switch.py")
    bundled = getattr(sys, "frozen", False) and not uploader.is_file()
    label, feature = tool_paths.release_mode(diagnostic=options.diagnostic)
    for host, target in deployment_plan(options.version):
        print(f"\n=== {host}: {target.upper()} {options.version} {label} ===", flush=True)
        command = [
            sys.executable,
            *( ["--workbench-helper", "upload_switch"] if bundled else [str(uploader)] ),
            host,
            "-v",
            options.version,
        ]
        if feature:
            command.append("--" + feature)
        if options.config_direction:
            command += ['--config-direction', options.config_direction]
        if options.confirm_config:
            command.append('--confirm-config')
        if options.fighter:
            command += ['--fighter', options.fighter]
        if options.include_menu:
            command.append('--include-menu')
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
    print("\nDeployment complete: every configured Switch verified.", flush=True)


if __name__ == "__main__":
    main()
