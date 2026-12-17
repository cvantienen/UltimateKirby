"""Builder packaging tests; no plugin compilation or network connections."""
import contextlib
import hashlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import build as builder
from nro_fixture import nro_fixture


class BuildTests(unittest.TestCase):


    def test_source_backup_excludes_private_files_without_reading_them(self):
        private = ["deployment/ultimate/kirby_assist/configs.toml", "deployment/ultimate/kirby_assist/fighters/kirby.toml", "deployment/ultimate/kirby_assist/menu.json", ".cargo-home/config.toml", ".venv/token.txt", "venv/token.txt", ".kilo/session.json",
                   ".cargo/credentials.toml", ".env", ".env.local", "nested/credentials.toml",
                   ".netrc", "private.key", "certificate.p12", "tools/ui/node_modules/package/index.js",
                   ".diagnostic-backups/switch2-before-diagnostic.nro"]
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as temporary:
            root = Path(temporary) / "project"
            root.mkdir()
            (root / "Cargo.toml").write_text("harmless source fixture")
            (root / "requirements-docs.txt").write_text("harmless dependency fixture")
            for relative in private:
                file = root / relative
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text("harmless exclusion fixture")
            with patch.object(builder, "ROOT", root):
                output = builder.create_source_backup(Path(temporary) / "output")
            with zipfile.ZipFile(output) as archive:
                self.assertEqual(set(archive.namelist()), {"project/Cargo.toml", "project/requirements-docs.txt"})

    def test_builder_and_uploader_share_semver_validation(self):
        import argparse
        import upload_switch
        for version in ["0.0.0", "1.2.3", "1.2.3-rc.1+build.7", "1.2.3+001", "1.2.3-alpha-beta"]:
            with self.subTest(version=version), patch.object(Path, "read_text", return_value=f'[package]\nversion = "{version}"\n'):
                self.assertEqual(upload_switch.release_version(builder.read_release_version()), version)
        for version in ["1.2", "1.2.3.4", "01.2.3", "1.2.3-01", "1.2.3-rc..1", "1.2.3+", "../1.2.3"]:
            with self.subTest(version=version), patch.object(Path, "read_text", return_value=f'[package]\nversion = "{version}"\n'):
                with self.assertRaises(RuntimeError):
                    builder.read_release_version()
                with self.assertRaises(argparse.ArgumentTypeError):
                    upload_switch.release_version(version)

    def test_toml_reader_loads_multiline_cargo_description(self):
        self.assertTrue(builder.read_release_summary().strip())

    def test_tool_paths_uses_tomli_when_stdlib_tomllib_is_unavailable(self):
        import builtins
        import runpy
        import sys
        from types import ModuleType
        original = builtins.__import__
        backport = ModuleType("tomli")
        def legacy_import(name, *args, **kwargs):
            if name == "tomllib":
                raise ModuleNotFoundError("No module named 'tomllib'")
            return original(name, *args, **kwargs)
        with patch.dict(sys.modules, {"tomli": backport}), \
                patch.object(builtins, "__import__", side_effect=legacy_import):
            loaded = runpy.run_path(str(Path(builder.tool_paths.__file__)))
        self.assertIs(loaded["tomllib"], backport)

    def test_sha256_digest_reads_large_files_in_chunks(self):
        contents = b"sequence archive" * 100_000
        self.assertEqual(
            builder.sha256_digest(io.BytesIO(contents)),
            hashlib.sha256(contents).digest(),
        )

    def test_standard_build_flags(self):
        self.assertFalse(builder.parse_options([]).upload)
        self.assertTrue(builder.parse_options(["--upload"]).upload)
        self.assertEqual(builder.parse_options(["--cargo-home", "cache"]).cargo_home, Path("cache"))
        for args in [["--variant", "all"], ["-v", "Standard"], ["--headless"]]:
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                builder.parse_options(args)

    def test_diagnostic_package_is_isolated_with_same_binary_metadata(self):
        import json
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            root = Path(directory)
            standard = root / "releases/Standard/keep.txt"
            standard.parent.mkdir(parents=True)
            standard.write_bytes(b"standard")
            binary = root / "target/diagnostic/aarch64-skyline-switch/release/libkirby_assist.nro"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(nro_fixture(b"diagnostic"))
            with patch.object(builder, "ROOT", root), patch.object(builder, "cargo_command", return_value=("cargo", {})), \
                    patch.object(builder, "read_release_summary", return_value=b"description"), \
                    patch.object(builder, "documentation_files", return_value={}), \
                    patch.object(builder.subprocess, "run") as run:
                output = builder.build_standard({}, diagnostic=True)
            self.assertEqual(run.call_args.args[0], ["cargo", "skyline", "build", "--release", "--features",
                             "diagnostic"])
            self.assertEqual(run.call_args.kwargs["env"]["CARGO_TARGET_DIR"],
                             str(root / "target/diagnostic"))
            self.assertEqual(output.name, f"kirby_assist-{builder.RELEASE_VERSION}-Diagnostic.zip")
            self.assertEqual(standard.read_bytes(), b"standard")
            metadata = json.loads((root / "releases/Diagnostic/VALIDATION.json").read_text())
            flat = root / "flat"
            builder.copy_release_output(root / "releases/Diagnostic", flat)
            self.assertEqual(json.loads((flat / "VALIDATION.json").read_text()), metadata)
            import upload_switch
            upload_switch.verify_diagnostic_metadata(flat / "VALIDATION.json")
            self.assertEqual(metadata["build"], "Diagnostic")
            self.assertTrue(metadata["startup_install_enabled"])
            self.assertEqual(metadata["diagnostic_mode"], "retained-live")
            self.assertTrue(metadata["same_binary_execution_toggle"])
            self.assertTrue(metadata["independent_diagnostic_feature_switches"])
            self.assertEqual(metadata["diagnostic_feature_defaults"], {name: False for name in ("assistance", "menu", "master_switch", "recording", "attack_tracking")})
            for field in ("gui_available", "recorder_available", "persistent_workers_available"):
                self.assertTrue(metadata[field])
            for field in ("attack_source_tracking_enabled", "gui_enabled", "recorder_enabled", "persistent_workers_enabled"):
                self.assertFalse(metadata[field])
            self.assertFalse(metadata["explicit_plugin_logging"])
            summary = (root / "releases/Diagnostic" / builder.RELEASE_SUMMARY_NAME).read_bytes()
            import upload_switch
            upload_switch.verify_standard_summary(summary, diagnostic=True)
            with self.assertRaises(RuntimeError):
                upload_switch.verify_standard_summary(summary)


    def test_diagnostic_main_preserves_standard_and_publishes_distinct_source(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            base = Path(directory)
            root = base / "project"
            stage = root / "releases/Diagnostic"
            stage.mkdir(parents=True)
            (root / "Cargo.toml").write_text("fixture")
            for file in (builder.PLUGIN, Path(builder.RELEASE_SUMMARY_NAME), Path("VALIDATION.json")):
                target = stage / file
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(b"diagnostic")
            standard = root / "releases/kirby_assist-0.0.1-Standard.zip"
            standard.write_bytes(b"preserve")
            output = root / "releases" / f"kirby_assist-{builder.RELEASE_VERSION}-Diagnostic.zip"
            output.write_bytes(b"diagnostic package")
            latest = base / f"Latestbuild-{builder.RELEASE_VERSION}"
            (latest / "Standard").mkdir(parents=True)
            (latest / "Standard/keep.txt").write_bytes(b"preserve")
            source = latest / f"kirby_assist-{builder.RELEASE_VERSION}-source.zip"
            source.write_bytes(b"standard source")
            with patch.object(builder, "ROOT", root), \
                    patch.object(builder, "parse_options", return_value=builder.parse_options(["--diagnostic"])), \
                    patch.object(builder, "build_standard", return_value=output), \
                    contextlib.redirect_stdout(io.StringIO()):
                builder.main()
            self.assertEqual(standard.read_bytes(), b"preserve")
            self.assertEqual(source.read_bytes(), b"standard source")
            self.assertEqual((latest / "Standard/keep.txt").read_bytes(), b"preserve")
            self.assertEqual((latest / "Diagnostic/libkirby_assist.nro").read_bytes(), b"diagnostic")
            self.assertTrue((latest / f"kirby_assist-{builder.RELEASE_VERSION}-Diagnostic-source.zip").is_file())
            with patch.object(builder, "ROOT", root):
                builder.clean_repository_releases(standard)
            self.assertTrue(output.is_file())
            self.assertTrue(stage.is_dir())


    def test_only_canonical_diagnostic_flag_is_supported(self):
        import upload_switch
        import upload_all_switches
        for parser, prefix in ((builder.parse_options, []),
                               (upload_switch.parse_options, ["192.168.1.142", "-v", "1.7.6"]),
                               (upload_all_switches.parse_options, ["-v", "1.7.6"])):
            self.assertFalse(parser(prefix).diagnostic)
            self.assertTrue(parser(prefix + ["--diagnostic"]).diagnostic)
            for flag in ("--diagnostic-no-startup", "--diagnostic-retained-live", "--diagnostic-config-only", "--diagnostic-menu"):
                with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                    parser(prefix + [flag])
        with self.assertRaises(ValueError):
            builder.tool_paths.release_mode(diagnostic="true")
        with patch.object(builder.subprocess, "run") as run:
            builder.upload_built_release(diagnostic=True)
        self.assertEqual(run.call_args.args[0][-1], "--diagnostic")

    def test_partial_publish_restores_previous_plugin_and_archive(self):
        with tempfile.TemporaryDirectory() as folder:
            staged, latest = Path(folder) / "staged", Path(folder) / "latest"
            for directory, payload in ((latest, b"old"), (staged, b"new")):
                (directory / "Standard").mkdir(parents=True)
                (directory / "Standard/plugin").write_bytes(payload)
                (directory / "release.zip").write_bytes(payload)
            with self.assertRaises(FileNotFoundError):
                builder.publish([staged / "Standard", staged / "release.zip", staged / "missing"], latest)
            self.assertEqual((latest / "Standard/plugin").read_bytes(), b"old")
            self.assertEqual((latest / "release.zip").read_bytes(), b"old")
            self.assertEqual((staged / "Standard/plugin").read_bytes(), b"new")

    def test_cleanup_preserves_retired_stage_artifacts(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            root = Path(directory)
            releases = root / "releases"
            releases.mkdir()
            output = releases / "kirby_assist-1.7.6-Standard.zip"
            output.write_bytes(b"new")
            for label in ("Diagnostic", "DiagnosticConfig", "DiagnosticRetained", "DiagnosticMenu"):
                (releases / label).mkdir()
                (releases / label / "keep.nro").write_bytes(b"old")
                for suffix in (".zip", "-source.zip"):
                    (releases / ("kirby_assist-0.0.1-" + label + suffix)).write_bytes(b"old archive")
            before = {path.relative_to(releases): path.read_bytes() for path in releases.rglob("*") if path.is_file()}
            with patch.object(builder, "ROOT", root):
                builder.clean_repository_releases(output)
            self.assertEqual(before, {path.relative_to(releases): path.read_bytes() for path in releases.rglob("*") if path.is_file()})

    def test_desktop_path_resolves_installed_cargo_without_changing_parent_environment(self):
        import os
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            home = Path(directory)
            executable = home / ".cargo" / "bin" / ("cargo.exe" if os.name == "nt" else "cargo")
            executable.parent.mkdir(parents=True)
            executable.write_text("fixture")
            executable.chmod(0o755)
            original = {"PATH": "/usr/bin:/bin", "CARGO_HOME": str(home / "cache")}
            with patch.object(builder.shutil, "which", return_value=None), \
                    patch.object(builder.Path, "home", return_value=home):
                cargo, environment = builder.cargo_command(original)
            self.assertEqual(cargo, str(executable))
            self.assertEqual(environment["PATH"].split(os.pathsep)[0], str(executable.parent))
            self.assertEqual(original["PATH"], "/usr/bin:/bin")
            self.assertEqual(environment["CARGO_HOME"], original["CARGO_HOME"])

    def test_missing_cargo_reports_actionable_error(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory, \
                patch.object(builder.shutil, "which", return_value=None), \
                patch.object(builder.Path, "home", return_value=Path(directory)):
            with self.assertRaisesRegex(RuntimeError, "Cargo was not found"):
                builder.cargo_command({"PATH": ""})

    def test_standard_package_does_not_read_or_include_configuration(self):
        import json
        from types import SimpleNamespace
        config = b"tech_debug = true\nplayer_index = 0\n"
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            root = Path(directory)
            binary = root / "target/aarch64-skyline-switch/release/libkirby_assist.nro"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(nro_fixture())
            with patch.object(builder, "ROOT", root), patch.object(builder, "cargo_command", return_value=("cargo", {})), \
                    patch.object(builder, "standard_release_summary", return_value=b"fixture"), \
                    patch.object(builder, "documentation_files", return_value={}), \
                    patch.object(builder.subprocess, "run", return_value=SimpleNamespace(returncode=0)) as run:
                output = builder.build_standard({})
            run.assert_called_once_with(["cargo", "skyline", "build", "--release"], cwd=root, env={"CARGO_TARGET_DIR": str(root / "target")}, check=True)
            self.assertEqual(output.name, f"kirby_assist-{builder.RELEASE_VERSION}-Standard.zip")
            self.assertFalse((root / "releases/Standard/ultimate").exists())
            with zipfile.ZipFile(output) as archive:
                self.assertFalse(any(name.startswith("ultimate/") for name in archive.namelist()))
            metadata = json.loads((root / "releases/Standard/VALIDATION.json").read_text())
            self.assertEqual(metadata["build"], "Standard")
            self.assertTrue(metadata["explicit_plugin_logging"])

    def test_upload_flag_runs_the_fixed_versioned_uploader_command(self):
        with patch.object(builder.subprocess, "run") as run:
            builder.upload_built_release()
        run.assert_called_once_with(
            [
                builder.sys.executable,
                str(builder.ROOT / "tools" / "release" / "upload_all_switches.py"),
                "-v",
                builder.RELEASE_VERSION,
            ],
            cwd=builder.ROOT,
            check=True,
        )

    def test_failed_source_backup_preserves_previous_repository_releases(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            project = Path(directory) / "project"
            stage = project / "releases/Standard"
            stage.mkdir(parents=True)
            old = project / "releases/kirby_assist-0.0.1-Standard.zip"
            old.write_bytes(b"previous release")
            output = project / "releases" / f"kirby_assist-{builder.RELEASE_VERSION}-Standard.zip"
            output.write_bytes(b"new release")
            with patch.object(builder, "ROOT", project), \
                    patch.object(builder, "parse_options", return_value=builder.parse_options([])), \
                    patch.object(builder, "read_release_summary", return_value=b"summary"), \
                    patch.object(builder, "build_standard", return_value=output), \
                    patch.object(builder, "copy_release_output"), \
                    patch.object(builder, "create_source_backup", side_effect=OSError("backup failed")), \
                    contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaisesRegex(OSError, "backup failed"):
                    builder.main()
            self.assertEqual(old.read_bytes(), b"previous release")

    def test_main_builds_and_publishes_one_standard_package(self):
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            base = Path(directory)
            project = base / "project"
            project.mkdir()
            (project / "Cargo.toml").write_text("fixture")
            stage = project / "releases/Standard"
            stage.mkdir(parents=True)
            (project / "releases/kirby_assist-0.0.1-Standard.zip").write_bytes(b"old")
            (project / "releases/diagnostic").mkdir()
            latest = base / f"Latestbuild-{builder.RELEASE_VERSION}"
            latest.mkdir()
            (latest / f"kirby_assist-{builder.RELEASE_VERSION}-source.zip").write_bytes(b"old source")
            (latest / "Standard").mkdir()
            (latest / "Standard/stale.txt").write_bytes(b"old output")
            previous = base / "Latestbuild-0.0.1"
            previous.mkdir()
            (previous / "keep.zip").write_bytes(b"preserve")
            def fake_build(env):
                for file in (builder.PLUGIN, Path(builder.RELEASE_SUMMARY_NAME), Path("VALIDATION.json")):
                    target = stage / file
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(b"fixture")
                output = project / "releases" / f"kirby_assist-{builder.RELEASE_VERSION}-Standard.zip"
                with zipfile.ZipFile(output, "w") as archive:
                    archive.writestr(str(builder.PLUGIN), b"fixture")
                return output
            with patch.object(builder, "ROOT", project), patch.object(builder, "parse_options", return_value=builder.parse_options([])), \
                    patch.object(builder, "read_release_summary", return_value=b"summary"), \
                    patch.object(builder, "build_standard", side_effect=fake_build) as build, \
                    contextlib.redirect_stdout(io.StringIO()):
                builder.main()
            build.assert_called_once()
            latest = base / f"Latestbuild-{builder.RELEASE_VERSION}"
            release_name = f"kirby_assist-{builder.RELEASE_VERSION}-Standard.zip"
            source_name = f"kirby_assist-{builder.RELEASE_VERSION}-source.zip"
            self.assertEqual({p.name for p in latest.iterdir()}, {"Standard", release_name, source_name})
            self.assertEqual((latest / "Standard/libkirby_assist.nro").read_bytes(), b"fixture")
            self.assertFalse((latest / "Standard/stale.txt").exists())
            self.assertEqual((latest / release_name).read_bytes(), (project / "releases" / release_name).read_bytes())
            self.assertEqual({p.name for p in (project / "releases").iterdir()}, {"Standard", release_name})
            self.assertEqual((previous / "keep.zip").read_bytes(), b"preserve")
            with zipfile.ZipFile(latest / source_name) as archive:
                self.assertIsNone(archive.testzip())
                self.assertEqual(archive.read("project/Cargo.toml"), b"fixture")


if __name__ == "__main__":
    unittest.main()


def test_standard_uses_configured_target_directory_and_never_packages_default_artifact(tmp_path):
    default = tmp_path / "target/aarch64-skyline-switch/release/libkirby_assist.nro"
    default.parent.mkdir(parents=True)
    default.write_bytes(nro_fixture(b"stale"))

    def cargo(command, *, cwd, env, check):
        assert check and cwd == tmp_path
        assert Path(env["CARGO_TARGET_DIR"]) == tmp_path / "alternate"
        binary = Path(env["CARGO_TARGET_DIR"]) / "aarch64-skyline-switch/release/libkirby_assist.nro"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(nro_fixture(b"current"))

    with patch.object(builder, "ROOT", tmp_path), \
         patch.object(builder, "cargo_command", return_value=("cargo", {"CARGO_TARGET_DIR": "alternate"})), \
         patch.object(builder, "standard_release_summary", return_value=b"fixture"), \
         patch.object(builder, "documentation_files", return_value={}), \
         patch.object(builder.subprocess, "run", side_effect=cargo):
        output = builder.build_standard({})
    with zipfile.ZipFile(output) as archive:
        assert archive.read(str(builder.PLUGIN)) == nro_fixture(b"current")
