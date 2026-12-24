"""Workbench tests: temporary local files/fake FTP only; no Switch/build operations."""
import contextlib
import ftplib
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
            archive = h.archive(b"payload")
            details = {"target": "switch1", "version": "2.2.2", "artifacts": [archive]}
            def upload_output():
                print(f"  /plugin.nro (7 bytes; SHA-256 {archive['sha256']})")
                print("Uploaded and verified /plugin.nro")
                print("FTP update complete: all 1 files verified by read-back SHA-256.")
                return {"exit_code": 0}
            with contextlib.redirect_stdout(io.StringIO()):
                h.perform("upload", details, upload_output)
                with self.assertRaisesRegex(RuntimeError, "failure"):
                    h.perform("upload", {}, lambda: (_ for _ in ()).throw(RuntimeError("failure")))
            rows = History(Path(folder)).rows()
            self.assertEqual([r["status"] for r in rows], ["success", "failed"])
            self.assertTrue(rows[0]["receipt"]["verified_deployment"])
            self.assertEqual(rows[0]["receipt"]["payloads"][0]["archive"], archive["archive"])
            self.assertEqual(Path(archive["archive"]).read_bytes(), b"payload")
            h.append({"id": "unfinished", "status": "started", "action": "upload",
                      "time": "2026-01-01T00:00:00Z", "log": str(Path(folder) / "logs" / "unfinished.log")})
            self.assertEqual(h.rows()[-1]["status"], "started")

    def test_completion_marker_requires_exact_verified_manifest(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            path = Path(folder) / 'log'
            manifest = '  /plugin.nro (3 bytes; SHA-256 ' + 'a' * 64 + ')\n'
            for output in [manifest + 'FTP update complete: all 1 files verified by read-back SHA-256.\n',
                           manifest + 'Uploaded and verified /other.nro\nFTP update complete: all 1 files verified by read-back SHA-256.\n',
                           manifest + 'Uploaded and verified /plugin.nro\nFTP update complete: all 2 files verified by read-back SHA-256.\n']:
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
        self.assertEqual(workbench.helper("upload_switch.py", "$(not-a-shell)")[-1], "$(not-a-shell)")
        with self.assertRaises(ValueError):
            workbench.helper("../bad.py")
        self.assertEqual(dict(workbench.TARGETS)["192.168.1.106"], "switch1")


    def test_build_delegates_original_flags_and_archives_local_output(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            root = Path(folder)
            release = root / "release"
            release.mkdir()
            (release / "config.txt").write_bytes(b"config")
            app = workbench.Workbench(History(root / "state"))
            with patch.object(workbench, "version", return_value="2.2.2"), patch.object(workbench.upload_switch, "selected_source", return_value=release), patch.object(workbench, "command", return_value={"exit_code": 0}) as run, contextlib.redirect_stdout(io.StringIO()):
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
                 patch.object(workbench.upload_switch, 'selected_source', return_value=release), \
                 patch.object(workbench, 'command', return_value={'exit_code': 0}) as run, \
                 contextlib.redirect_stdout(io.StringIO()):
                app.build_release('', backup=False)
                self.assertIn('--no-backup', run.call_args.args[0])
                app.upload_release('2.2.2', [app.targets()[0]], backup=False)
                self.assertIn('--no-backup', run.call_args.args[0])

    def test_standard_build_tracks_both_plugins(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            root = Path(folder)
            release = root / 'Standard'
            release.mkdir()
            (release / 'libkirby_assist.nro').write_bytes(b'fixture')
            (release / 'libgame_reader.nro').write_bytes(b'reader')
            app = workbench.Workbench(History(root / 'state'))
            with patch.object(workbench, 'version', return_value='2.2.2'), \
                 patch.object(workbench.upload_switch, 'selected_source', return_value=release) as source, \
                 patch.object(workbench, 'command', return_value={'exit_code': 0}) as run, \
                 contextlib.redirect_stdout(io.StringIO()):
                self.assertTrue(app.build_release(''))
                self.assertNotIn('--diagnostic', run.call_args.args[0])
                source.assert_called_once_with('2.2.2')
                self.assertEqual(app.history.rows()[-1]['details']['build'], 'Standard')
                artifacts = app.history.rows()[-1]['result']['artifacts']
                self.assertEqual({Path(item['source']).name for item in artifacts},
                                 {'libkirby_assist.nro', 'libgame_reader.nro'})
                self.assertTrue(app.upload_release('2.2.2', [app.targets()[0]]))
                self.assertNotIn('--diagnostic', run.call_args.args[0])
                self.assertEqual(app.history.rows()[-1]['details']['build'], 'Standard')


    def test_one_switch_upload_rejects_both_before_any_device_operation(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            app = workbench.Workbench(History(Path(folder)))
            app.preferences.update(switch1_host='10.0.0.2', switch2_host='10.0.0.2')
            for verify in (False, True):
                for switch2_port in (5000, 6000):
                    app.preferences['switch2_port'] = switch2_port
                    with self.subTest(verify=verify, port=switch2_port), \
                         patch.object(app, 'execute') as execute:
                        with self.assertRaisesRegex(ValueError, 'select just its saved route'):
                            app.upload_release('2.2.5', app.targets(), verify=verify)
                        execute.assert_not_called()

    def test_one_switch_uploads_only_selected_device(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            app = workbench.Workbench(History(Path(folder)))
            app.preferences.update(switch1_host='10.0.0.2', switch2_host='10.0.0.2')
            for variant in ('switch1', 'switch2'):
                with self.subTest(variant=variant), \
                     patch.object(app, 'execute', return_value={'exit_code': 0}) as execute, \
                     patch.object(workbench.upload_switch, 'selected_source', return_value=Path(folder)), \
                     patch.object(workbench.upload_switch, 'upload_payloads', return_value=[]):
                    self.assertTrue(app.upload_release('2.2.5', [(app.host(variant), variant)]))
                    argv = execute.call_args.args[0]
                    self.assertEqual(execute.call_count, 1)
                    self.assertEqual(argv[argv.index('--target') + 1], variant)
                    self.assertNotIn('-s', argv)
                    self.assertNotIn('-d', argv)
                    self.assertNotIn('--replace-sequences', argv)
                    self.assertNotIn('--smash-closed', argv)

    def test_upload_selected_configuration_adds_explicit_helper_flags(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            app = workbench.Workbench(History(Path(folder)))
            with patch.object(app, 'execute', return_value={'exit_code': 0}) as execute:
                self.assertTrue(app.upload_release('2.2.5', [app.targets()[1]], config_parts=['fighters', 'config']))
            argv = execute.call_args.args[0]
            self.assertIn('--smash-closed', argv)
            self.assertIn('--confirm-config', argv)
            self.assertEqual(argv[argv.index('--config-direction') + 1], 'repo-to-switch')
            self.assertEqual([argv[index + 1] for index, item in enumerate(argv) if item == '--config-part'], ['fighters', 'config'])

    def test_upload_both_attempts_fixed_routes_even_after_one_failure(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as folder:
            app = workbench.Workbench(History(Path(folder)))
            with patch.object(app, 'execute', side_effect=[RuntimeError('first unavailable'), {'exit_code': 0}]), patch.object(app.history, 'perform', side_effect=lambda *args: args[2]()) as execute, contextlib.redirect_stdout(io.StringIO()):
                self.assertFalse(app.upload_release('2.2.2', app.targets()))
            self.assertEqual(execute.call_count, 2)
            first, second = [call.args[1] for call in execute.call_args_list[-2:]]
            self.assertEqual((first["host"], first["target"]), ("192.168.1.106", "switch1"))
            self.assertNotIn("-s", first["command"])
            self.assertEqual((second["host"], second["target"]), ("192.168.1.142", "switch2"))
            self.assertNotIn("-d", second["command"])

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
