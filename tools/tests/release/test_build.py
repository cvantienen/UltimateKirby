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


class BuildTests(unittest.TestCase):
    def test_source_backup_excludes_private_files_without_reading_them(self):
        private = [".cargo-home/config.toml", ".venv/token.txt", "venv/token.txt", ".kilo/session.json",
                   ".cargo/credentials.toml", ".env", ".env.local", "nested/credentials.toml",
                   ".netrc", "private.key", "certificate.p12", "tools/ui/node_modules/package/index.js"]
        with tempfile.TemporaryDirectory() as temporary:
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

    def test_desktop_path_resolves_installed_cargo_without_changing_parent_environment(self):
        import os
        with tempfile.TemporaryDirectory() as directory:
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
        with tempfile.TemporaryDirectory() as directory, \
                patch.object(builder.shutil, "which", return_value=None), \
                patch.object(builder.Path, "home", return_value=Path(directory)):
            with self.assertRaisesRegex(RuntimeError, "Cargo was not found"):
                builder.cargo_command({"PATH": ""})

    def test_standard_package_uses_default_cargo_build_and_preserves_config(self):
        import json
        from types import SimpleNamespace
        config = b"tech_debug = true\nplayer_index = 0\n"
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "deployment" / builder.CONFIG
            source.parent.mkdir(parents=True)
            source.write_bytes(config)
            binary = root / "target/aarch64-skyline-switch/release/libkirby_assist.nro"
            binary.parent.mkdir(parents=True)
            binary.write_bytes(b"\0" * 16 + b"NRO0" + b"fixture")
            with patch.object(builder, "ROOT", root), patch.object(builder, "cargo_command", return_value=("cargo", {})), \
                    patch.object(builder, "assemble", return_value=b"[kirby.roll.example]\nactions=wait:1\n"), \
                    patch.object(builder, "write_generated"), patch("sequence_validation.validate_sequences"), \
                    patch.object(builder, "standard_release_summary", return_value=b"fixture"), \
                    patch.object(builder, "documentation_files", return_value={}), \
                    patch.object(builder.subprocess, "run", return_value=SimpleNamespace(returncode=0)) as run:
                output = builder.build_standard({})
            run.assert_called_once_with(["cargo", "skyline", "build", "--release"], cwd=root, env={}, check=True)
            self.assertEqual(output.name, f"kirby_assist-{builder.RELEASE_VERSION}-Standard.zip")
            self.assertEqual((root / "releases/Standard" / builder.CONFIG).read_bytes(), config)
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
        with tempfile.TemporaryDirectory() as directory:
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
        with tempfile.TemporaryDirectory() as directory:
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
                for file in (builder.PLUGIN, builder.CONFIG, builder.SEQUENCES, Path(builder.RELEASE_SUMMARY_NAME)):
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
