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


class FakeFTP:
    def __init__(self, files):
        self.files = files
        self.commands = []
        self.fail_active = False
        self.fail_backup = False
        self.failed = False

    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass

    def retrbinary(self, command, consume):
        self.commands.append(command)
        path = command.removeprefix("RETR ")
        if path not in self.files:
            raise ftplib.error_perm("550 absent")
        consume(self.files[path])

    def nlst(self, folder):
        return list(self.files)

    def storbinary(self, command, data):
        self.commands.append(command)
        path = command.removeprefix("STOR ")
        if path.endswith(".bak") and self.fail_backup:
            raise OSError("backup denied")
        payload = data.read()
        if path == transfer.ACTIVE and self.fail_active and not self.failed:
            self.failed = True
            self.files[path] = payload[:4]
            raise OSError("connection interrupted")
        self.files[path] = payload


class SequenceStageTests(unittest.TestCase):
    def test_temporary_stage_restores_sources_and_cleans_scratch_on_failure(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            source = root / "sequences.txt"
            source.write_bytes(SOURCE)
            generated = root / "assembled/sequences.txt"
            generated.parent.mkdir()
            generated.write_bytes(b"previous generated")
            history = History(root / "state")
            app = workbench.Workbench(history)
            def replace(path, data, backup):
                path.write_bytes(data)
            def generate(data):
                generated.write_bytes(data)
            with patch.object(sources, "SOURCE", source), patch.object(sources, "GENERATED", generated), \
                    patch.object(sources, "assemble", side_effect=lambda path: path.read_bytes()), \
                    patch.object(sources, "replace_sources", side_effect=replace), \
                    patch.object(sources, "write_generated", side_effect=generate):
                with self.assertRaisesRegex(RuntimeError, "preview failed"):
                    with app.stage_device_sequences({"original": SOURCE, "data": DEST}):
                        self.assertEqual(source.read_bytes(), DEST)
                        raise RuntimeError("preview failed")
            self.assertEqual(source.read_bytes(), SOURCE)
            self.assertEqual(generated.read_bytes(), b"previous generated")
            self.assertEqual(list(history.directory.glob("device-sequence-stage-*")), [])


class TransferTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / "source.txt"
        self.destination = self.root / "destination.txt"
        self.source.write_bytes(SOURCE)
        self.destination.write_bytes(DEST)
        self.local = transfer.Endpoint("local", str(self.source))
        self.dest = transfer.Endpoint("local", str(self.destination))
        self.validator = patch.object(transfer, "validate_sequences")
        self.validator.start()
        self.addCleanup(self.validator.stop)

    def test_local_fighter_merge_preserves_others_and_copies_settings(self):
        plan = transfer.prepare(self.local, self.dest, "kirby")
        result = transfer.commit(plan, self.root / "backups")
        data = self.destination.read_bytes()
        self.assertIn(b"[yoshi.roll.perfect]\nstart_delay=0\nactions=b:4", data)
        self.assertIn(b"[kirby.settings]", data)
        self.assertNotIn(b"kirby.roll.old", data)
        self.assertEqual(self.source.read_bytes(), SOURCE)
        self.assertEqual((Path(result["backup"]) / "destination-before.txt").read_bytes(), DEST)

    def test_source_or_destination_changed_after_preview_blocks_mutation(self):
        for changed_path in [self.source, self.destination]:
            self.source.write_bytes(SOURCE)
            self.destination.write_bytes(DEST)
            plan = transfer.prepare(self.local, self.dest)
            changed_path.write_bytes(b"changed")
            before = self.destination.read_bytes()
            with self.assertRaisesRegex(RuntimeError, "changed after preview"):
                transfer.commit(plan, self.root / "backups")
            self.assertEqual(self.destination.read_bytes(), before)
            self.assertFalse((self.root / "backups").exists())

    def test_invalid_merge_is_rejected_before_write(self):
        with patch.object(transfer, "validate_sequences", side_effect=[None, None, RuntimeError("invalid merge")]):
            with self.assertRaisesRegex(RuntimeError, "invalid merge"):
                transfer.prepare(self.local, self.dest, "kirby")
        self.assertEqual(self.destination.read_bytes(), DEST)

    def test_new_local_whole_file_and_atomic_replace_failure(self):
        self.destination.unlink()
        plan = transfer.prepare(self.local, self.dest)
        transfer.commit(plan, self.root / "backups")
        self.assertEqual(self.destination.read_bytes(), SOURCE)
        self.destination.write_bytes(DEST)
        plan = transfer.prepare(self.local, self.dest)
        with patch.object(transfer.os, "replace", side_effect=OSError("rename denied")):
            with self.assertRaises(OSError):
                transfer.commit(plan, self.root / "backups")
        self.assertEqual(self.destination.read_bytes(), DEST)
        self.assertEqual(list(self.root.glob("*.workbench-*")), [])

    def test_remote_preview_readonly_backup_failure_and_failed_write_rollback(self):
        remote = transfer.Endpoint("switch1", transfer.ACTIVE)
        ftp = FakeFTP({transfer.ACTIVE: DEST})
        with patch.object(transfer, "connect", return_value=ftp):
            plan = transfer.prepare(self.local, remote, "kirby")
            self.assertFalse(any(c.startswith("STOR") for c in ftp.commands))
            ftp.fail_backup = True
            with self.assertRaises(OSError):
                transfer.commit(plan, self.root / "backups")
            self.assertEqual(ftp.files[transfer.ACTIVE], DEST)
            self.assertNotIn("STOR " + transfer.ACTIVE, ftp.commands)
            ftp.fail_backup = False
            ftp.fail_active = True
            with self.assertRaisesRegex(RuntimeError, "original restored and verified"):
                transfer.commit(plan, self.root / "backups")
            self.assertEqual(ftp.files[transfer.ACTIVE], DEST)

    def test_switch_to_local_and_remote_to_remote_whole_file(self):
        source = transfer.Endpoint("switch2", transfer.ACTIVE)
        destination = transfer.Endpoint("switch1", transfer.ACTIVE)
        a, b = FakeFTP({transfer.ACTIVE: SOURCE}), FakeFTP({transfer.ACTIVE: DEST})
        with patch.object(transfer, "connect", side_effect=lambda endpoint: a if endpoint.kind == "switch2" else b):
            local_plan = transfer.prepare(source, self.dest)
            transfer.commit(local_plan, self.root / "backups")
            self.assertEqual(self.destination.read_bytes(), SOURCE)
            remote_plan = transfer.prepare(source, destination)
            transfer.commit(remote_plan, self.root / "backups")
            self.assertEqual(b.files[transfer.ACTIVE], SOURCE)
            self.assertFalse(any(c.startswith("STOR") for c in a.commands))

    def test_unchanged_no_write_and_invalid_endpoints(self):
        self.destination.write_bytes(SOURCE)
        plan = transfer.prepare(self.local, self.dest)
        result = transfer.commit(plan, self.root / "backups")
        self.assertTrue(result["unchanged"])
        self.assertFalse((self.root / "backups").exists())
        with self.assertRaises(ValueError):
            transfer.Endpoint("switch1", "/arbitrary.nro")
        with self.assertRaises(ValueError):
            transfer.Endpoint("switch1", transfer.ACTIVE, 0)
        with self.assertRaises(RuntimeError):
            transfer.prepare(self.local, self.local)


class HistoryAndLauncherTests(unittest.TestCase):
    def test_malformed_history_metadata_cannot_crash_controller(self):
        with tempfile.TemporaryDirectory() as directory:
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
        with tempfile.TemporaryDirectory() as folder:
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
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'log'
            manifest = '  /plugin.nro (3 bytes; SHA-256 ' + 'a' * 64 + ')\n'
            for output in [manifest + 'FTP update complete: all 1 files verified by read-back SHA-256.\n',
                           manifest + 'Uploaded and verified /other.nro\nFTP update complete: all 1 files verified by read-back SHA-256.\n',
                           manifest + 'Uploaded and verified /plugin.nro\nFTP update complete: all 2 files verified by read-back SHA-256.\n']:
                path.write_text(output)
                self.assertFalse(receipts(path)['verified_deployment'])

    def test_planned_manifest_alone_is_not_shipped_and_lock_excludes_second_session(self):
        with tempfile.TemporaryDirectory() as folder:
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
        with tempfile.TemporaryDirectory() as directory:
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
        with tempfile.TemporaryDirectory() as folder:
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

    def test_one_switch_upload_rejects_both_before_any_device_operation(self):
        with tempfile.TemporaryDirectory() as folder:
            app = workbench.Workbench(History(Path(folder)))
            app.preferences.update(switch1_host='10.0.0.2', switch2_host='10.0.0.2')
            for verify in (False, True):
                for switch2_port in (5000, 6000):
                    app.preferences['switch2_port'] = switch2_port
                    with self.subTest(verify=verify, port=switch2_port), \
                         patch.object(app, 'prepare_device_sequences') as prepare, \
                         patch.object(app, 'execute') as execute:
                        with self.assertRaisesRegex(ValueError, 'select just its saved route'):
                            app.upload_release('2.2.5', app.targets(), verify=verify)
                        prepare.assert_not_called()
                        execute.assert_not_called()

    def test_one_switch_uploads_only_selected_device(self):
        with tempfile.TemporaryDirectory() as folder:
            app = workbench.Workbench(History(Path(folder)))
            app.preferences.update(switch1_host='10.0.0.2', switch2_host='10.0.0.2')
            for variant in ('switch1', 'switch2'):
                with self.subTest(variant=variant), \
                     patch.object(app, 'prepare_device_sequences') as prepare, \
                     patch.object(app, 'execute', return_value={'exit_code': 0}) as execute, \
                     patch.object(workbench.upload_switch, 'selected_source', return_value=Path(folder)), \
                     patch.object(workbench.upload_switch, 'upload_payloads', return_value=[]):
                    self.assertTrue(app.upload_release('2.2.5', [(app.host(variant), variant)],
                                                       sequences_synced=True))
                    prepare.assert_not_called()
                    argv = execute.call_args.args[0]
                    self.assertEqual(execute.call_count, 1)
                    self.assertNotIn('-s', argv)
                    self.assertNotIn('-d', argv)
                    self.assertIn('--replace-sequences', argv)
                    self.assertIn('--smash-closed', argv)

    def test_upload_both_attempts_fixed_routes_even_after_one_failure(self):
        with tempfile.TemporaryDirectory() as folder:
            app = workbench.Workbench(History(Path(folder)))
            sequence_plan = {"origin": "switch1", "original": sources.assemble(sources.SOURCE), "data": sources.assemble(sources.SOURCE), "original_fighters": {}}
            with patch.object(app, "run"), patch.object(app, "prepare_device_sequences", return_value=sequence_plan), patch.object(app, "apply_device_sequences", return_value={}), patch.object(app.history, "perform", side_effect=lambda *args: args[2]()) as execute, contextlib.redirect_stdout(io.StringIO()):
                app.upload_release("2.2.2", app.targets())
            self.assertEqual(execute.call_count, 3)
            first, second = [call.args[1] for call in execute.call_args_list[-2:]]
            self.assertEqual((first["host"], first["target"]), ("192.168.1.106", "switch1"))
            self.assertNotIn("-s", first["command"])
            self.assertEqual((second["host"], second["target"]), ("192.168.1.142", "switch2"))
            self.assertNotIn("-d", second["command"])

    def test_real_child_failure_keeps_its_output_and_failed_status(self):
        import sys
        from workbench_history import command
        with tempfile.TemporaryDirectory() as folder:
            history = History(Path(folder))
            argv = [sys.executable, "-c", "print('test child output');raise SystemExit(7)"]
            with contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaisesRegex(RuntimeError, "exited 7"):
                    history.perform("test", {"command": argv}, lambda: command(argv))
            row = history.rows()[-1]
            self.assertEqual(row["status"], "failed")
            self.assertIn("test child output", Path(row["log"]).read_text())
