"""Workbench tests: temporary local files/fake MCP only; no Switch/build operations."""
import contextlib
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import sequence_transfer as transfer
from workbench_history import History, receipts
import workbench
import sequence_sources as sources

SOURCE = b"[kirby.neutral.new]\nstart_delay=0\nactions=a:4\n[kirby.settings]\ngrab_range=9\n"
DEST = b"# keep other fighters\n[yoshi.roll.perfect]\nstart_delay=0\nactions=b:4\n[kirby.roll.old]\nstart_delay=0\nactions=r:4\n"


class HistoryAndLauncherTests(unittest.TestCase):
    def test_selected_checkout_state_follows_cli_then_environment_then_project(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder, patch.dict('os.environ', clear=True):
            root = Path(folder).resolve()
            project = root / 'other'
            self.assertEqual(workbench.state_directory(project), root / 'other-workbench-state')
            with patch.dict('os.environ', KIRBY_ASSIST_STATE_DIR=str(root / 'custom')):
                self.assertEqual(History().directory, root / 'custom')
                self.assertEqual(workbench.state_directory(project, root / 'explicit'), root / 'explicit')

    def test_malformed_history_metadata_cannot_crash_controller(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            history = History(Path(directory))
            valid = {'id': 'good', 'action': 'test', 'status': 'started',
                     'time': 'now', 'log': str(history.directory / 'logs' / 'good.log')}
            history.append(valid)
            for event in ({**valid, 'details': None}, {**valid, 'receipt': []},
                          {**valid, 'action': {}}, {**valid, 'id': []}, []):
                history.append(event)
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(history.rows(), [valid])
                controller = __import__('workbench_gui').Controller(workbench.Workbench(history))
                self.assertEqual(controller.snapshot()['history'][0]['id'], 'good')

    def test_journal_restarts_failures_and_exact_receipts(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            h = History(Path(folder))
            archive = {"sha256": hashlib.sha256(b"payload").hexdigest()}
            details = {"target": "switch1", "version": "2.2.2", "artifacts": [archive]}
            def upload_output():
                print(f"  /plugin.nro (7 bytes; SHA-256 {archive['sha256']})")
                print("Uploaded and verified /plugin.nro")
                print("MCP update complete: all 1 files verified by read-back SHA-256.")
                return {"exit_code": 0}
            with contextlib.redirect_stdout(io.StringIO()):
                h.perform("upload", details, upload_output)
                with self.assertRaisesRegex(RuntimeError, "failure"):
                    h.perform("upload", {}, lambda: (_ for _ in ()).throw(RuntimeError("failure")))
            rows = History(Path(folder)).rows()
            self.assertEqual([r["status"] for r in rows], ["success", "failed"])
            self.assertTrue(rows[0]["receipt"]["verified_deployment"])
            self.assertEqual(rows[0]["receipt"]["payloads"][0]["sha256"], archive["sha256"])
            h.append({"id": "unfinished", "status": "started", "action": "upload",
                      "time": "2026-01-01T00:00:00Z", "log": str(Path(folder) / "logs" / "unfinished.log")})
            self.assertEqual(h.rows()[-1]["status"], "started")

    def test_completion_marker_requires_exact_verified_manifest(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            path = Path(folder) / 'log'
            manifest = '  /plugin.nro (3 bytes; SHA-256 ' + 'a' * 64 + ')\n'
            for output in [manifest + 'MCP update complete: all 1 files verified by read-back SHA-256.\n',
                           manifest + 'Uploaded and verified /other.nro\nMCP update complete: all 1 files verified by read-back SHA-256.\n',
                           manifest + 'Uploaded and verified /plugin.nro\nMCP update complete: all 2 files verified by read-back SHA-256.\n']:
                path.write_text(output)
                self.assertFalse(receipts(path)['verified_deployment'])

    def test_planned_manifest_alone_is_not_shipped_and_lock_excludes_second_session(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            path = Path(folder) / "log"
            path.write_text("  /plugin.nro (3 bytes; SHA-256 " + "a" * 64 + ")\n")
            self.assertFalse(receipts(path)["verified_deployment"])
            with workbench.session_lock(Path(folder)):
                with self.assertRaisesRegex(RuntimeError, "already running"):
                    with workbench.session_lock(Path(folder)):
                        self.fail("second instance admitted")

    def test_helpers_keep_fixed_scripts_and_upload_routes(self):
        for name in workbench.HELPERS:
            with self.subTest(helper=name):
                argv = workbench.helper(name, "--help")
                self.assertEqual(Path(argv[1]), workbench.tool_paths.helper_path(workbench.TOOLS_DIR, name))
                self.assertTrue(Path(argv[1]).is_file())
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            project = Path(directory)
            script = project / "tools" / "release" / "build.py"
            script.parent.mkdir(parents=True)
            script.write_text("# selected project helper\n")
            with patch.object(workbench, "PROJECT_ROOT", project):
                self.assertEqual(Path(workbench.helper(script.name)[1]), script)
        self.assertEqual(workbench.helper("build.py", "$(not-a-shell)")[-1], "$(not-a-shell)")
        with self.assertRaises(ValueError):
            workbench.helper("../bad.py")


    def test_build_delegates_original_flags_and_archives_local_output(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            root = Path(folder)
            release = root / "release"
            release.mkdir()
            (release / "config.txt").write_bytes(b"config")
            app = workbench.Workbench(History(root / "state"))
            with patch.object(workbench, "version", return_value="2.2.2"), patch.object(workbench.deployment, "selected_source", return_value=release), patch.object(workbench, "command", return_value={"exit_code": 0}) as run, contextlib.redirect_stdout(io.StringIO()):
                self.assertTrue(app.build_release(""))
            argv = run.call_args.args[0]
            self.assertIn("build.py", Path(argv[1]).name)
            self.assertTrue(argv[-1].endswith("build.py"))
            self.assertNotIn("--upload", argv)
            self.assertEqual(app.preferences["last_built_version"], "2.2.2")
            row = app.history.rows()[-1]
            self.assertEqual(len(row["result"]["artifacts"]), 1)
            self.assertEqual(row["status"], "success")
            self.assertFalse((app.history.directory / 'artifacts').exists())
            with patch.object(workbench, 'version', return_value='2.2.2'), \
                 patch.object(workbench.deployment, 'selected_source', return_value=release), \
                 patch.object(workbench, 'command', return_value={'exit_code': 0}) as run, \
                 contextlib.redirect_stdout(io.StringIO()):
                app.build_release('', backup=False)
                self.assertIn('--no-backup', run.call_args.args[0])

    def test_only_named_ready_targets_are_accepted(self):
        with tempfile.TemporaryDirectory() as directory:
            app = workbench.Workbench(History(Path(directory)))
            app.servers.status = {'switch-desk': 'Ready', 'switch-lab': 'Connecting'}
            app.servers.devices['switch-desk'] = object()
            self.assertEqual(app.targets('switch-desk'), ['switch-desk'])
            with self.assertRaises(RuntimeError):
                app.targets('all')
            with self.assertRaises(ValueError):
                app.targets('192.168.1.1')

    def test_real_child_failure_keeps_its_output_and_failed_status(self):
        import sys
        from workbench_history import command
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            history = History(Path(folder))
            argv = [sys.executable, "-c", "print('test child output');raise SystemExit(7)"]
            with contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaisesRegex(RuntimeError, "exited 7"):
                    history.perform("test", {"command": argv}, lambda: command(argv))
            row = history.rows()[-1]
            self.assertEqual(row["status"], "failed")
            self.assertIn("test child output", Path(row["log"]).read_text())
