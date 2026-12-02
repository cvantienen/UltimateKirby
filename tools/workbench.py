#!/usr/bin/env python3
"""Local browser build/upload/sequence workbench.

Run python3 tools/workbench.py (or --web / --gui) to open the web UI.
--history prints operation history without starting the UI or device operations.
--project selects a checkout; --state-dir selects local preferences/backups.
Opening the launcher never builds or uploads. Build/upload helpers remain
noninteractive and preserve their validation, confirmation, and backup checks.
"""
from __future__ import annotations

import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import fcntl
import ftplib
import json
import os
import ipaddress
import secrets
import subprocess
import threading
import time
import difflib
import re
from pathlib import Path
import shlex
import sys
import tempfile

import tool_paths
import fighter_editor
import sequence_sources as sources
import sequence_transfer as transfer
from tool_paths import tomllib
import upload_switch
import workbench_history
from workbench_capture import LOG_DIRECTORY
from upload_all_switches import TARGETS
from workbench_history import History, ROOT, STATE, command
import sequence_sources

TOOLS_DIR = tool_paths.resource_root()
PROJECT_ROOT = ROOT
DEFAULT_FILE = ROOT / "deployment/ultimate/kirby_assist/assembled/sequences.txt"

HELPERS = ("build_variants.py", "upload_all_switches.py", "upload_switch.py",
           "upload_sequences.py", "sync_sequences.py", "sequence_validation.py",
           "sequence_sources.py")
# The assembled bundle is the default transfer file. It is the exact file that
# is deployed and is regenerated from the canonical fighter sources.








def version():
    # Re-read so editing the manifest while the launcher stays open is supported.
    return str(tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"])


def helper(name, *args):
    if name not in HELPERS:
        raise ValueError("Unknown helper")
    project_script = tool_paths.helper_path(PROJECT_ROOT / "tools", name)
    script = project_script if project_script.is_file() else tool_paths.helper_path(TOOLS_DIR, name)
    return [sys.executable, str(script), *map(str, args)]


from workbench_broker import BrokerEditorPeer


class LanClient:
    """Explicit diagnostic session; fragment retries never repeat a request."""
    def __init__(self, *, logs_only=False, offline_smoke=False):
        self.logs_only = logs_only
        self.offline_smoke = offline_smoke
        self.capture_path = None
        self.capture_dropped = None
        self.log_session = None
        self.lock = threading.Lock()
        self.state_lock = threading.RLock()
        self.connected = False
        self.host, self.port, self.token = '', 4244, ''
        self.transport = 'udp'
        self.editing = False
        self.revision = None
        self.original = None
        self.preview_text = None
        self.next = 0
        self.generation = 0

    def disconnect(self):
        with self.state_lock:
            self.generation += 1
            self.connected = self.editing = False
            self.token = ''
            self.revision = self.original = self.preview_text = None
            self.next = 0
            self.log_session = None
            self.capture_dropped = None
        return {'connected': False}

    @contextmanager
    def publish(self, generation):
        with self.state_lock:
            if generation != self.generation:
                raise RuntimeError('Session disconnected')
            yield

    def _request(self, method, path, limit, body=b'', revision=None):
        generation = self.generation
        deadline = time.monotonic() + 12
        def remaining():
            if generation != self.generation:
                raise RuntimeError('Session disconnected')
            value = deadline - time.monotonic()
            if value <= 0:
                raise TimeoutError()
            return value
        headers = (f'{method} {path} HTTP/1.1\r\nHost: {self.host}:{self.port}\r\n'
                   f'Connection: close\r\nContent-Length: {len(body)}\r\n')
        if self.token:
            headers += f'X-Kirby-Token: {self.token}\r\n'
        if revision is not None:
            headers += f'X-Kirby-Revision: {revision}\r\n'
        connection = BrokerEditorPeer(remaining, limit + 8196)
        connection.allow_connect = method == 'GET' and path == '/status'
        with connection as peer:
            peer.settimeout(remaining())
            peer.connect((self.host, self.port))
            peer.settimeout(remaining())
            peer.sendall(headers.encode('ascii') + b'\r\n' + body)
            received = b''
            while b'\r\n\r\n' not in received:
                peer.settimeout(remaining())
                chunk = peer.recv(1024)
                if not chunk:
                    raise ValueError('Incomplete HTTP headers')
                received += chunk
                if len(received.split(b'\r\n\r\n', 1)[0]) > 8192:
                    raise ValueError('Oversized HTTP headers')
            head, payload = received.split(b'\r\n\r\n', 1)
            lines = head.decode('ascii').split('\r\n')
            status = re.fullmatch(r'HTTP/1\.[01] ([0-9]{3})(?: [^\r\n]*)?', lines[0])
            if not status:
                raise ValueError('Invalid HTTP status')
            fields = {}
            for line in lines[1:]:
                key, separator, value = line.partition(':')
                key = key.lower()
                if not separator or key in fields:
                    raise ValueError('Invalid or duplicate HTTP header')
                fields[key] = value.strip()
            length = fields.get('content-length', '')
            if not length.isascii() or not length.isdecimal() or int(length) > limit:
                raise ValueError('Missing or oversized Content-Length')
            if fields.get('connection', '').lower() != 'close' or 'transfer-encoding' in fields:
                raise ValueError('Unsupported HTTP framing')
            length = int(length)
            if len(payload) > length:
                raise ValueError('Unexpected HTTP bytes')
            while len(payload) < length:
                peer.settimeout(remaining())
                chunk = peer.recv(min(8192, length - len(payload)))
                if not chunk:
                    raise ValueError('Incomplete HTTP body')
                payload += chunk
            if peer.recv(1):
                raise ValueError('Unexpected trailing response bytes')
        if generation != self.generation:
            raise RuntimeError('Session disconnected')
        code = int(status[1])
        if code != 200:
            if method == 'PUT' and code not in {403, 409}:
                raise ValueError('Save not acknowledged')
            messages = {403: 'Training access revoked or editor closed', 409: 'Stale revision; reconnect and reload before editing'}
            raise RuntimeError(messages.get(code, f'HTTP {code}; redirects and retries are disabled'))
        return payload, fields

    def perform(self, operation, *, background=False, **data):
        if self.offline_smoke and operation != 'disconnect':
            raise RuntimeError('Offline smoke mode blocks device operations')
        if self.logs_only and operation not in {'connect', 'disconnect', 'logs'}:
            raise RuntimeError('Log attachment cannot read or write config; connect the Training editor separately')
        if operation == 'disconnect':
            return self.disconnect()
        if background:
            if not self.lock.acquire(blocking=False):
                return None
        elif not self.lock.acquire(timeout=12):
            raise RuntimeError('A LAN request is still running; wait before retrying')
        save_started = False
        generation = self.generation
        try:
            if operation == 'connect':
                with self.state_lock:
                    self.disconnect()
                    generation = self.generation
                    self.host, self.port = lan_endpoint(data.get('host'), data.get('port'))
                    if self.port != 4244:
                        raise ValueError('Unified Switch UDP endpoint is 4244; desktop broker receives 4245')
                    token = data.get('token', '')
                    if not isinstance(token, str) or (token and not re.fullmatch(r'[A-Za-z0-9_-]{32,128}', token)):
                        raise ValueError('Token must be 32..128 ASCII letters, digits, hyphens or underscores')
                    transport = data.get('transport', 'udp')
                    if transport != 'udp':
                        raise ValueError('Only UDP transport is supported')
                    self.token, self.transport = token, transport
                if self.logs_only:
                    from workbench_broker import BrokerClient
                    if data.get('attach_only'):
                        state = BrokerClient().request('/api/workbench/state')
                        if not state.get('connected') or state.get('target') != self.host:
                            raise RuntimeError('Connect the Switch explicitly before receiving game logs')
                    else:
                        BrokerClient().connect(self.host)
                    with self.publish(generation):
                        self.connected = True
                    return {'connected': True, 'editing': False, 'logs_only': True}
                payload, _ = self._request('GET', '/status', 8191)
                status = json.loads(payload)
                if not isinstance(status, dict) or type(status.get('protocol')) is not int or status['protocol'] != 2 or status.get('training') is not True or type(status.get('editing')) is not bool:
                    raise ValueError('Unsupported protocol or Training not active')
                with self.publish(generation):
                    self.connected, self.editing = True, status['editing']
                return {'connected': True, 'editing': self.editing}
            if not self.connected:
                raise RuntimeError('Connect explicitly first')
            if operation == 'load':
                payload, headers = self._request('GET', '/sequences', 512 * 1024)
                revision = headers.get('x-kirby-revision', '')
                if not re.fullmatch(r'[0-9a-fA-F]{1,128}', revision):
                    raise ValueError('Missing or invalid sequence revision')
                text = payload.decode('utf-8')
                with self.publish(generation):
                    self.original, self.revision, self.preview_text = text, revision, None
                return {'text': text, 'revision': revision}
            if operation in {'preview', 'save'}:
                text = data.get('text')
                if self.original is None or not isinstance(text, str):
                    raise ValueError('Load the complete file first')
                body = text.encode('utf-8')
                if not body.strip() or len(body) > 512 * 1024:
                    raise ValueError('File must be nonempty and at most 512 KiB')
                if operation == 'preview':
                    try:
                        transfer.validate_sequences(body)
                    except Exception:
                        raise RuntimeError('Local sequence validation failed; disconnected, correct the draft and reconnect') from None
                    with self.publish(generation):
                        if not self.connected:
                            raise RuntimeError('Session disconnected')
                        self.preview_text = text
                        original = self.original
                    diff = ''.join(difflib.unified_diff(original.splitlines(True), text.splitlines(True), fromfile='Switch', tofile='draft'))
                    return {'diff': diff[:64000], 'truncated': len(diff) > 64000}
                if data.get('confirmed') is not True or self.preview_text != text:
                    raise RuntimeError('Preview this exact text and explicitly confirm save')
                save_started = True
                payload, _ = self._request('PUT', '/sequences', 8191, body, self.revision)
                result = json.loads(payload)
                if not isinstance(result, dict) or result.get('saved') is not True or result.get('reloaded') is not True:
                    raise ValueError('Save/reload not acknowledged; reload before retrying')
                with self.publish(generation):
                    self.revision = self.original = self.preview_text = None
                return result
            if operation == 'logs':
                from workbench_broker import BrokerClient
                batch = BrokerClient().request('/api/workbench/logs')
                cursor = int(batch['next'])
                session_changed = self.log_session is not None and batch.get('session') != self.log_session
                after = 0 if session_changed or cursor < self.next else self.next
                entries = [{'id': int(entry['id']), 'text': entry['text']} for entry in batch['entries'] if int(entry['id']) > after][:64]
                payload = json.dumps({'entries': entries, 'next': entries[-1]['id'] if entries else cursor,
                                      'dropped': int(batch['dropped'])}).encode()
                result = json.loads(payload)
                def u64(value):
                    return type(value) is int and 0 <= value <= 2**64 - 1
                if not isinstance(result, dict) or not u64(result.get('next')) or not u64(result.get('dropped')):
                    raise ValueError('Invalid log cursor')
                entries = result.get('entries')
                if not isinstance(entries, list) or len(entries) > 64:
                    raise ValueError('Invalid log batch')
                restarted = session_changed or result['next'] < self.next
                previous = 0 if restarted else self.next
                for entry in entries:
                    if not isinstance(entry, dict) or not u64(entry.get('id')) or not isinstance(entry.get('text'), str) or not previous < entry['id'] <= result['next']:
                        raise ValueError('Invalid log entry')
                    previous = entry['id']
                with self.publish(generation):
                    if self.capture_path is not None and (entries or restarted or result['dropped'] != self.capture_dropped):
                        from workbench_capture import append_record
                        try:
                            append_record(self.capture_path, {
                                'received_at': datetime.now(timezone.utc).isoformat(),
                                'source': f'{self.host}:{self.port}', 'generation': generation,
                                **result, 'restarted': restarted})
                        except OSError as error:
                            raise RuntimeError('Diagnostic capture could not be synced to disk; disconnected without advancing the cursor') from error
                    self.capture_dropped = result['dropped']
                    self.log_session = batch.get('session')
                    self.next = result['next']
                return {**result, 'restarted': restarted}
            raise ValueError('Unknown LAN operation')
        except Exception as error:
            self.disconnect()
            # Peer content, draft text and credentials never enter error messages/history.
            if isinstance(error, RuntimeError):
                raise
            if isinstance(error, ConnectionRefusedError):
                reason = 'LAN connection refused; check the address, port, transport and Training diagnostic server'
            elif isinstance(error, TimeoutError):
                reason = 'LAN request timed out; check the address, transport, firewall and Training diagnostic server'
            elif isinstance(error, OSError):
                reason = 'LAN network connection failed; check the address and network connectivity'
            else:
                reason = 'LAN request failed local validation or peer protocol validation'
            if save_started:
                raise RuntimeError(f'{reason}. Save acknowledgment lost or invalid; disk may have changed. Reconnect and reload; never retry automatically') from None
            raise RuntimeError(f'{reason}; disconnected, reconnect manually') from None
        finally:
            self.lock.release()


def lan_endpoint(host, port):
    if not isinstance(host, str):
        raise ValueError('Use the Switch numeric private IPv4 address')
    try:
        address = ipaddress.IPv4Address(host.strip())
    except ipaddress.AddressValueError:
        raise ValueError('Use a numeric private IPv4 address, not a hostname or URL') from None
    if not any(address in ipaddress.IPv4Network(network) for network in ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16')):
        raise ValueError('Only RFC1918 private IPv4 addresses are allowed')
    if isinstance(port, bool) or not isinstance(port, (str, int)) or not str(port).isascii() or not str(port).isdecimal() or not 1 <= int(port) <= 65535:
        raise ValueError('LAN port must be an integer from 1 to 65535')
    return str(address), int(port)


class Workbench:
    def __init__(self, history: History, *, offline_smoke=False):
        self.history = history
        self.offline_smoke = offline_smoke
        self.preferences_path = history.directory / "preferences.json"
        self.preferences = {}
        self.noninteractive = False
        self.lan = LanClient(offline_smoke=offline_smoke)
        self.log_client = LanClient(logs_only=True, offline_smoke=offline_smoke)
        from workbench_capture import LOG_DIRECTORY
        self.log_client.capture_path = LOG_DIRECTORY / 'diagnostic.txt'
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


    def port(self, target):
        port = int(self.preferences.get(target + "_port", 5000))
        if not 1 <= port <= 65535:
            raise ValueError("FTP port must be 1..65535")
        return port

    def host(self, target):
        saved = self.preferences.get(target + "_host")
        host = str(saved or next(host for host, name in TARGETS if name == target))
        host, _ = lan_endpoint(host, self.port(target))
        return host

    def targets(self):
        return tuple((self.host(name), name) for name in ("silent", "diagnostic"))

    def validate_release_targets(self, targets):
        if not targets or any(target not in self.targets() for target in targets):
            raise ValueError("Only the saved Switch/variant routes may be used")
        if len({host for host, _ in targets}) != len(targets):
            raise ValueError(
                "Both variants require different Switch IPv4 addresses, even with different FTP ports. "
                "For one Switch, choose Silent only or Diagnostic only; only one variant can be installed at a time.")

    def prepare_silent_sequences(self):
        """Download and validate Silent's active file without mutating repository files."""
        endpoint = transfer.Endpoint("silent", transfer.ACTIVE, self.port("silent"), self.host("silent"))
        downloaded = transfer.read(endpoint)
        if downloaded is None:
            raise RuntimeError("Silent active sequences.txt is missing; repository was not changed")
        current = sources.assemble(sources.SOURCE)
        restored = sources.restore_comments(current, downloaded)
        transfer.validate_sequences(restored)
        plan = sources.plan_breakdown(sources.SOURCE, restored)
        plan["origin"] = endpoint.label()
        plan["original"] = current
        plan["original_files"] = {str(path): path.read_bytes() for path in [sources.SOURCE, *sources.SOURCE.parent.joinpath('fighters').glob('*.txt')] if path.is_file()}
        plan["original_fighters"] = {str(path): data for path, data in ((Path(name), value) for name, value in plan["original_files"].items()) if path != sources.SOURCE}
        return {key: value for key, value in plan.items() if key != "original_files"}

    def rollback_silent_sequences(self, plan):
        """Restore split sources and assembled output after an unsuccessful deployment."""
        current = sources.assemble(sources.SOURCE)
        if current == plan["original"]:
            return
        rollback = Path(tempfile.mkdtemp(
            prefix="silent-sync-rollback-", dir=self.history.directory))
        sources.replace_sources(sources.SOURCE, plan["original"], rollback, expected=current)
        for filename, data in plan.get("original_fighters", {}).items():
            path = Path(filename)
            if path.exists() and path.is_file():
                sources.write_generated(data, path)
        for path in sources.SOURCE.parent.joinpath('fighters').glob('*.txt'):
            if str(path) not in plan.get("original_fighters", {}):
                path.unlink()
        sources.write_generated(plan["original"])

    @contextmanager
    def stage_silent_sequences(self, plan):
        """Temporarily expose a reviewed Silent snapshot to build/upload preflight."""
        current = sources.assemble(sources.SOURCE)
        if current != plan["original"]:
            raise RuntimeError("Repository sequence sources changed after Silent preview; nothing overwritten")
        if not plan.get("data"):
            plan["data"] = current
        generated = sources.GENERATED
        previous_generated = generated.read_bytes() if generated.exists() else None
        scratch = Path(tempfile.mkdtemp(prefix="silent-sequence-stage-", dir=self.history.directory))
        sources.replace_sources(sources.SOURCE, plan["data"], scratch / "before")
        try:
            sources.write_generated(plan["data"])
            yield
        finally:
            sources.replace_sources(sources.SOURCE, plan["original"], scratch / "restore")
            for filename, data in plan.get("original_fighters", {}).items():
                path = Path(filename)
                if path.exists():
                    sources.write_generated(data, path)
            for path in sources.SOURCE.parent.joinpath('fighters').glob('*.txt'):
                if str(path) not in plan.get("original_fighters", {}):
                    path.unlink()
            if previous_generated is None:
                generated.unlink(missing_ok=True)
            else:
                sources.write_generated(previous_generated)

    def apply_silent_sequences(self, plan):
        """Apply a reviewed Silent snapshot to split sources and assembled deployment file."""
        current = sources.assemble(sources.SOURCE)
        if current != plan["original"]:
            raise RuntimeError("Repository sequence sources changed after Silent preview; nothing overwritten")
        if current == plan["data"]:
            return {"unchanged": True, "source": plan["origin"], "destination": str(sources.SOURCE)}
        backup_root = self.history.directory / "source-breakdowns"
        backup_root.mkdir(parents=True, exist_ok=True)
        backup = Path(tempfile.mkdtemp(
            prefix=datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S-"), dir=backup_root))
        sources.replace_sources(sources.SOURCE, plan["data"], backup, expected=current)
        try:
            sources.write_generated(plan["data"])
        except BaseException:
            rollback = Path(tempfile.mkdtemp(prefix="silent-sync-rollback-", dir=backup_root))
            sources.replace_sources(sources.SOURCE, current, rollback)
            raise
        print(f"Synchronized Silent active sequences into {plan['fighters']} fighter sources; backup: {backup}")
        return {"source": plan["origin"], "destination": str(sources.SOURCE), "backup": str(backup),
                "fighters": plan["fighters"], "sections": plan["sections"], "bytes": plan["bytes"]}

    def run(self, action, argv, details=None):
        details = {**(details or {}), "command": argv}
        print("\nCommand:", shlex.join(argv))
        return self.history.perform(action, details, lambda: self.execute(argv))

    def execute(self, argv):
        if self.offline_smoke:
            raise RuntimeError('Offline smoke mode blocks helper commands')
        return command(argv, interactive=False) if self.noninteractive else command(argv)


    def build_release(self, variant, cache):
        """Prompt-free build for the web UI; archive only successful outputs."""
        if variant not in ("all", "silent", "diagnostic"):
            raise ValueError("Invalid build variant selection")
        argv = helper("build_variants.py", "--variant", variant)
        if cache:
            argv += ["--cargo-home", str(Path(cache).expanduser())]
        built_version = version()
        variants = ["silent", "diagnostic"] if variant == "all" else [variant]
        details = {"command": argv, "version": built_version, "variants": variants}
        def operation():
            result = self.execute(argv)
            artifacts = []
            for name in variants:
                folder = upload_switch.selected_source(built_version, name)
                for path in sorted(folder.iterdir()):
                    if path.is_file() and not path.is_symlink():
                        artifacts.append({"variant": name, "source": str(path), **self.history.archive(path.read_bytes())})
            return {**result, "artifacts": artifacts}
        self.history.perform("build", details, operation)
        self.preferences["last_built_version"] = built_version
        self.save_preferences()
        return True


    def upload_release(self, release, targets, *, verify=False, sequences_synced=False, sequence_plan=None):
        """Fixed route uploads, per-target history and independent failure handling."""
        upload_switch.release_version(release)
        self.validate_release_targets(targets)
        preserve_sequences = all(name == 'diagnostic' for _, name in targets)
        if not verify and not sequences_synced and not preserve_sequences:
            sequence_plan = self.prepare_silent_sequences()
            with self.stage_silent_sequences(sequence_plan):
                for host, name in targets:
                    preview = helper("upload_switch.py", host, "-v", release,
                                     "-s" if name == "silent" else "-d", "--port", self.port(name),
                                     "--replace-sequences", "--allow-diagnostic-on-silent-ip", "--dry-run")
                    self.run("upload-preview", preview, {"version": release, "target": name, "host": host})
            self.history.perform("silent-sequence-sync", {"source": sequence_plan["origin"], "destination": str(sources.SOURCE)}, lambda: self.apply_silent_sequences(sequence_plan))
            sequences_synced = True
        failures = []
        uploaded = []
        for host, name in targets:
            argv = helper("upload_switch.py", host, "-v", release, "-s" if name == "silent" else "-d", "--port", self.port(name), "--preserve-sequences" if preserve_sequences else "--replace-sequences", "--allow-diagnostic-on-silent-ip")
            if verify:
                argv.append("--verify-only")
            else:
                argv.append("--smash-closed")
            details = {"version": release, "target": name, "host": host, "command": argv}
            def operation(argv=argv, details=details, name=name):
                # Keep local payload snapshots; actual uploaded hashes are read
                # separately from the original helper's output, never guessed.
                details["artifacts"] = [{"remote": "/" + str(path), **self.history.archive(data)}
                    for path, data in upload_switch.upload_payloads(upload_switch.selected_source(release, name), replace_sequences=not preserve_sequences, preserve_sequences=preserve_sequences)]
                return self.execute(argv)
            try:
                self.history.perform("verify" if verify else "upload", details, operation)
                if not verify:
                    uploaded.append(name)
                    if name == "silent" and sequence_plan:
                        sequence_plan["silent_uploaded"] = True
            except (OSError, RuntimeError) as error:
                failures.append(name)
                print(f"{name}: {error}")
                if not verify and name == "silent" and sequence_plan:
                    try:
                        self.rollback_silent_sequences(sequence_plan)
                        sequences_synced = False
                    except (OSError, RuntimeError) as rollback_error:
                        print(f"Repository rollback failed after Silent upload failure: {rollback_error}")
        if failures and not verify and sequences_synced and sequence_plan and not sequence_plan.get("silent_uploaded"):
            try:
                self.rollback_silent_sequences(sequence_plan)
            except (OSError, RuntimeError) as error:
                print(f"Repository rollback failed after upload failure: {error}")
        print("Finished." if not failures else "Failed/unconfirmed targets: " + ", ".join(failures))
        return not failures



    def breakdown_plan(self, endpoint, source=None):
        """Read a combined file and describe the fighter files it would produce."""
        source = Path(source or sources.SOURCE)
        if not sources.is_split_source(source):
            raise RuntimeError(
                "Choose the repository deployment/ultimate/kirby_assist/sequences.txt; "
                "its fighters/ directory receives the individual files")
        data = transfer.read(endpoint)
        if data is None:
            raise RuntimeError(f"No sequence file to break down at {endpoint.label()}")
        transfer.validate_sequences(data)
        if source.resolve() == sources.SOURCE.resolve():
            data = sources.restore_comments(sources.assemble(source), data)
            transfer.validate_sequences(data)
        baseline_files = {str(path): path.read_bytes()
                          for path in [source, *source.parent.joinpath('fighters').glob('*.txt')]
                          if path.is_file()}
        baseline = sources.assemble(source)
        plan = sources.plan_breakdown(source, data)
        current_files = {str(path): path.read_bytes()
                         for path in [source, *source.parent.joinpath('fighters').glob('*.txt')]
                         if path.is_file()}
        if current_files != baseline_files:
            raise RuntimeError('Split source files changed during preview; prepare again')
        plan["original"] = baseline
        plan["original_files"] = baseline_files
        plan["origin"] = endpoint.label()
        return plan

    def breakdown_commit(self, plan):
        """Replace the split sources from a reviewed plan, with backups and readback."""
        source = Path(plan["source"])
        backup_root = self.history.directory / "source-breakdowns"
        backup_root.mkdir(parents=True, exist_ok=True)
        backup = Path(tempfile.mkdtemp(
            prefix=datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S-"), dir=backup_root))
        sources.replace_sources(source, plan["data"], backup,
                                expected=plan["original"], expected_files=plan["original_files"])
        written = len(plan["created"]) + len(plan["updated"])
        print(f"Wrote {written} source files; {len(plan['removed'])} removed. Backup: {backup}")
        return {"source": str(source), "origin": plan.get("origin"), "backup": str(backup),
                "created": [e["fighter"] for e in plan["created"]],
                "updated": [e["fighter"] for e in plan["updated"]],
                "removed": [e["fighter"] for e in plan["removed"]],
                "sections": plan["sections"], "bytes": plan["bytes"]}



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
            print(f"Last VERIFIED {target} upload: {row['details'].get('version')} at {row['time']}")
        print("\nRecent operations (started with no completion = unknown/interrupted):")
        for row in rows[-20:]:
            details = row.get("details", {})
            print(f"{row['id']} | {row['action']} | {row['status']} | {details.get('version','')} {details.get('target','')}")
            if details.get("source") or details.get("destination"):
                print(f"  {details.get('source','')} -> {details.get('destination','')} | {details.get('fighter') or 'whole file'}")
            print("  log:", row["log"])
        print("Full history:", self.history.path)
        print("Artifact snapshots:", self.history.directory / "artifacts")




    def lan_editor_state(self):
        return {"available": True, "connected": self.lan.connected, "listening": False,
                "editing": self.lan.editing,
                "status": "Connected" if self.lan.connected else "Disconnected; connect manually",
                "host": self.preferences.get("lan_editor_host", ""),
                "port": self.preferences.get("lan_editor_port", 4244)}

    def configure_lan_editor(self, host, port):
        """Persist only the numeric Switch endpoint; never the shared secret."""
        host, port = lan_endpoint(host, port)
        previous = dict(self.preferences)
        self.preferences.update(lan_editor_host=host, lan_editor_port=port)
        try:
            self.save_preferences()
        except OSError:
            self.preferences = previous
            raise
        return self.lan_editor_state()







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
    parser.add_argument("--state-dir", type=Path, default=STATE, help="local history/preferences/backups directory")
    parser.add_argument("--history", action="store_true", help="show history and exit; no build/FTP")
    parser.add_argument("--gui", "--web", dest="gui", action="store_true", help="launch the browser GUI (default)")
    parser.add_argument("--project", type=Path, help="UltimateKirby project checkout to operate on")
    parser.add_argument('--offline-smoke', action='store_true',
                        help='enforce local UI/view/capture only; block all operations and device connections')
    args = parser.parse_args()
    try:
        interface = 'history' if args.history else 'web'
        configured_state = Path(os.environ.get("KIRBY_ASSIST_STATE_DIR", STATE)).expanduser().resolve()
        state_dir = args.state_dir.expanduser().resolve() if args.state_dir.expanduser().resolve() != STATE else configured_state
        project = args.project.expanduser().resolve() if args.project else Path(os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", PROJECT_ROOT)).expanduser().resolve()
        manifest = project / "Cargo.toml"
        if not manifest.is_file() or not (project / "deployment/ultimate/kirby_assist/sequences.txt").is_file():
            raise RuntimeError("Select the root of a valid UltimateKirby project checkout (Cargo.toml and the deployment sequence source are required)")
        if not tool_paths.helper_path(project / "tools", "build_variants.py").is_file() and not tool_paths.helper_path(TOOLS_DIR, "build_variants.py").is_file():
            raise RuntimeError("No build helper is available for the selected project")
        if state_dir.is_relative_to(project) and ".mod-workbench" not in state_dir.relative_to(project).parts:
            raise RuntimeError("Keep history in .mod-workbench or outside the project so build source archives cannot include it")
        PROJECT_ROOT = ROOT = project
        DEFAULT_FILE = project / "deployment/ultimate/kirby_assist/assembled/sequences.txt"
        workbench_history.ROOT = project
        workbench_history.STATE = state_dir
        workbench_history.TOOLS_DIR = TOOLS_DIR
        sequence_sources.ROOT = project
        sequence_sources.SOURCE = project / "deployment/ultimate/kirby_assist/sequences.txt"
        sequence_sources.GENERATED = sequence_sources.SOURCE.parent / "assembled/sequences.txt"
        sources.ROOT = project
        sources.SOURCE = sequence_sources.SOURCE
        sources.GENERATED = sequence_sources.GENERATED
        upload_switch.PROJECT_ROOT = project
        upload_switch.DEFAULT_RELEASE_ROOT = project.parent
        upload_switch.DEPLOYMENT_SEQUENCES = sequence_sources.SOURCE
        import sequence_validation
        sequence_validation.PROJECT_ROOT = project
        import build_variants
        build_variants.ROOT = project
        build_variants.RELEASE_VERSION = version()
        build_variants.RELEASE_SUMMARY_NAME = f"RELEASE_SUMMARY-{build_variants.RELEASE_VERSION}.txt"
        with session_lock(state_dir):
            app = Workbench(History(state_dir), offline_smoke=args.offline_smoke)
            if interface == 'history':
                app.show_history()
            else:
                from workbench_gui import launch
                launch(app)
    except (OSError, RuntimeError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
