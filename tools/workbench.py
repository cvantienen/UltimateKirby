#!/usr/bin/env python3
"""Local browser build/upload/sequence workbench.

Run python3 tools/workbench.py (or --web / --gui) to open the web UI.
--history prints operation history without starting the UI or device operations.
--project selects a checkout; --state-dir selects local preferences.
Opening the launcher never builds or uploads. Build/upload helpers remain
noninteractive and preserve their validation, confirmation, and backup checks.
"""
from __future__ import annotations

import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile

import tool_paths
import sequence_sources as sources
import sequence_transfer as transfer
from tool_paths import tomllib
import deployment
import switch_mcp
import workbench_history
from live_editor import LiveEditor
from workbench_history import History, ROOT, STATE, command

TOOLS_DIR = tool_paths.resource_root()
PROJECT_ROOT = ROOT
DEFAULT_FILE = ROOT / "deployment/ultimate/kirby_assist"

HELPERS = ("build.py", "sequence_validation.py",
           "sequence_sources.py")
# Configuration files are independent of the build and plugin upload.


def version():
    # Re-read so editing the manifest while the launcher stays open is supported.
    return str(tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"])


def helper(name, *args):
    if name not in HELPERS:
        raise ValueError("Unknown helper")
    project_script = tool_paths.helper_path(PROJECT_ROOT / "tools", name)
    script = project_script if project_script.is_file() else tool_paths.helper_path(TOOLS_DIR, name)
    return [sys.executable, str(script), *map(str, args)]


class Workbench:
    def __init__(self, history: History, *, offline_smoke=False):
        self.history = history
        self.servers = switch_mcp.Servers()
        self.docs_url = None
        self.offline_smoke = offline_smoke
        self.preferences_path = history.directory / "preferences.json"
        self.preferences = {}
        self.noninteractive = False
        self.lan = LiveEditor(history.directory, offline_smoke)
        if self.preferences_path.exists():
            try:
                self.preferences = json.loads(self.preferences_path.read_text())
                if not isinstance(self.preferences, dict):
                    raise ValueError("preferences must be an object")
            except (ValueError, OSError) as error:
                print(f"Preferences could not be read; using defaults: {error}")
                self.preferences = {}

    def save_preferences(self):
        descriptor, name = tempfile.mkstemp(prefix='.preferences-', dir=self.history.directory)
        temp = Path(name)
        try:
            with os.fdopen(descriptor, 'w') as handle:
                json.dump(dict(self.preferences), handle, indent=2)
                handle.flush()
                os.fsync(handle.fileno())
            os.replace(temp, self.preferences_path)
        finally:
            temp.unlink(missing_ok=True)


    def targets(self, target='all'):
        names = [name for name in self.servers.status if not name.startswith('ftp-')] if target == 'all' else [target]
        if not names:
            raise ValueError('No Switch MCP servers configured')
        for name in names:
            self.servers.get(name)
        return names

    def run(self, action, argv, details=None):
        details = {**(details or {}), "command": argv}
        print("\nCommand:", shlex.join(argv))
        return self.history.perform(action, details, lambda: self.execute(argv))

    def execute(self, argv):
        if self.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks helper commands')
        return command(argv, interactive=False) if self.noninteractive else command(argv)


    def build_release(self, cache, *, backup=True):
        """Build both standard plugins and record output paths without duplicate snapshots."""
        label = 'Standard'
        argv = helper("build.py")
        if type(backup) is not bool:
            raise ValueError('Backup must be a boolean')
        if not backup:
            argv.append('--no-backup')
        if cache:
            argv += ["--cargo-home", str(Path(cache).expanduser())]
        built_version = version()
        details = {"command": argv, "version": built_version, "build": label}
        def operation():
            result = self.execute(argv)
            folder = deployment.selected_source(built_version)
            artifacts = [{"build": label, "source": str(path), "bytes": path.stat().st_size}
                         for path in sorted(folder.rglob("*")) if path.is_file() and not path.is_symlink()]
            return {**result, "artifacts": artifacts}
        self.history.perform("build", details, operation)
        self.preferences["last_built_version"] = built_version
        self.preferences["last_built_build"] = label
        self.save_preferences()
        return True


    def upload_release(self, release, targets, *, verify=False, config_parts=None, backup=True, direct_ftp=None):
        """Verify plugins first, then replace explicitly selected configuration files."""
        if self.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks device operations')
        if not targets or type(backup) is not bool:
            raise ValueError('Select named targets and a boolean backup preference')
        if config_parts and (verify or not set(config_parts) <= {'fighters', 'config'}):
            raise ValueError('Configuration replacement requires a targeted upload')
        root = tool_paths.release_root()
        payloads = deployment.upload_payloads(root, tool_paths.release_version(release))
        if direct_ftp is not None and targets != [direct_ftp.name]:
            raise ValueError('Direct FTP requires exactly one matching destination')
        devices = [direct_ftp] if direct_ftp is not None else [self.servers.get(name) for name in targets]
        if not verify:
            for device in devices:
                device.require_closed()
        plans = {}
        config_root = root / 'ultimate/kirby_assist'
        if config_parts and 'config' in config_parts:
            try:
                (config_root / 'templates.toml').lstat()
            except FileNotFoundError:
                print('No packaged templates.toml; leaving Switch templates unchanged.')
                config_parts = [part for part in config_parts if part != 'config']
        if config_parts:
            source = transfer.Endpoint('local', str(config_root))
            destinations = [transfer.Endpoint(device.name, transfer.ACTIVE, device) for device in devices]
            plans = dict(zip(targets, transfer.prepare_many(source, destinations, parts=config_parts)))
        failures = []
        for device in devices:
            def publish():
                if device.name in plans and device.name.startswith('ftp-'):
                    return device.deploy_with_config(payloads, plans[device.name], backup=backup)
                snapshot = deployment.deploy(device, payloads, verify=verify, backup=backup)
                result = {'backup': snapshot, 'verified': True}
                if device.name in plans:
                    result['configuration'] = transfer.commit(plans[device.name], backup=backup)
                return result
            try:
                self.history.perform('verify' if verify else 'upload',
                    {'version': release, 'build': 'Standard', 'target': device.name}, publish)
            except (OSError, RuntimeError, ValueError) as error:
                failures.append(device.name)
                print(f'{device.name}: {error}')
        return not failures

    def show_history(self):
        rows = self.history.rows()
        if not rows:
            print("No workbench operations recorded yet.")
            return
        shipped = {}
        for row in rows:
            details = row.get("details", {})
            if row.get("action") == "upload" and row.get("status") == "success" and row.get("receipt", {}).get("verified_deployment"):
                shipped[details.get("target", "unknown")] = row
        for target, row in shipped.items():
            print(f"Last VERIFIED {target} upload: {row['details'].get('version')} · {row['details'].get('build', 'Standard')} at {row['time']}")
        print("\nRecent operations (started with no completion = unknown/interrupted):")
        for row in rows[-20:]:
            details = row.get("details", {})
            print(f"{row['id']} | {row['action']} | {row['status']} | {details.get('version','')} {details.get('build','')} {details.get('target','')}")
            if details.get("source") or details.get("destination"):
                print(f"  {details.get('source','')} -> {details.get('destination','')} | {details.get('fighter') or 'whole file'}")
            print("  log:", row["log"])
        print("Full history:", self.history.path)
        print("Backups:", tool_paths.backup_root())


    def lan_editor_state(self):
        return self.lan.state()


@contextmanager
def session_lock(directory):
    directory.mkdir(parents=True, exist_ok=True)
    with (directory / "session.lock").open("a") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise RuntimeError("Another workbench is already running with this history directory")
        yield


def main():
    global PROJECT_ROOT, ROOT, STATE, DEFAULT_FILE
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--state-dir", type=Path, default=STATE, help="local history/preferences directory")
    parser.add_argument("--history", action="store_true", help="show history and exit; no build or device operations")
    parser.add_argument("--gui", "--web", dest="gui", action="store_true", help="launch the browser GUI (default)")
    parser.add_argument("--project", type=Path, help="UltimateKirby project checkout to operate on")
    parser.add_argument('--offline-smoke', action='store_true',
                        help='allow local UI and Game Logger playback only; block operations and device connections')
    args = parser.parse_args()
    try:
        interface = 'history' if args.history else 'web'
        configured_state = Path(os.environ.get("KIRBY_ASSIST_STATE_DIR", STATE)).expanduser().resolve()
        state_dir = args.state_dir.expanduser().resolve() if args.state_dir.expanduser().resolve() != STATE else configured_state
        project = args.project.expanduser().resolve() if args.project else Path(os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", PROJECT_ROOT)).expanduser().resolve()
        if args.project and args.state_dir == STATE and 'KIRBY_ASSIST_STATE_DIR' not in os.environ:
            state_dir = project.parent / (project.name + '-workbench-state')
        manifest = project / "Cargo.toml"
        if not manifest.is_file() or not (project / "deployment/ultimate/kirby_assist/fighters").is_dir():
            raise RuntimeError("Select the root of a valid UltimateKirby project checkout (Cargo.toml and the deployment sequence source are required)")
        if not tool_paths.helper_path(project / "tools", "build.py").is_file() and not tool_paths.helper_path(TOOLS_DIR, "build.py").is_file():
            raise RuntimeError("No build helper is available for the selected project")
        if state_dir.is_relative_to(project):
            raise RuntimeError("Keep Workbench state and recovery backups outside the project")
        PROJECT_ROOT = ROOT = project
        DEFAULT_FILE = project / "deployment/ultimate/kirby_assist"
        workbench_history.ROOT = project
        os.environ["KIRBY_ASSIST_PROJECT_ROOT"] = str(project)
        os.environ["KIRBY_ASSIST_STATE_DIR"] = str(state_dir)
        workbench_history.STATE = state_dir
        workbench_history.TOOLS_DIR = TOOLS_DIR
        sources.ROOT = project
        sources.SOURCE = DEFAULT_FILE / "templates.toml"
        import sequence_validation
        sequence_validation.PROJECT_ROOT = project
        import build
        build.ROOT = project
        build.RELEASE_VERSION = version()
        build.RELEASE_SUMMARY_NAME = f"RELEASE_SUMMARY-{build.RELEASE_VERSION}.txt"
        with session_lock(state_dir):
            app = Workbench(History(state_dir), offline_smoke=args.offline_smoke)
            if interface == 'history':
                app.show_history()
            else:
                from workbench_gui import launch
                from workbench_services import documentation
                try:
                    if not app.offline_smoke:
                        app.servers.start()
                    with documentation() as app.docs_url:
                        launch(app)
                finally:
                    app.servers.close()
    except (OSError, RuntimeError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
