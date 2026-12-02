"""Builder packaging tests; no plugin compilation or network connections."""
import contextlib
import hashlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import build_variants as builder


class BuildTests(unittest.TestCase):
    def test_source_backup_excludes_private_files_without_reading_them(self):
        private = [".cargo-home/config.toml", ".venv/token.txt", "venv/token.txt", ".kilo/session.json",
                   ".cargo/credentials.toml", ".env", ".env.local", "nested/credentials.toml",
                   ".netrc", "private.key", "certificate.p12"]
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

    def test_defaults_and_variant_selection_are_build_only(self):
        self.assertEqual(builder.parse_options([]).variant, "all")
        options = builder.parse_options(["--cargo-home", "/private/tmp/kirby-assist-build-cargo"])
        self.assertEqual(options.variant, "all")
        self.assertEqual(options.cargo_home, Path("/private/tmp/kirby-assist-build-cargo"))
        self.assertEqual(builder.parse_options(["-v", "diagnostic"]).variant, "diagnostic")
        self.assertEqual(builder.parse_options(["-v", "all"]).variant, "all")
        self.assertTrue(builder.parse_options(["-upload"]).upload)
        self.assertTrue(builder.parse_options(["--upload"]).upload)
        for args in [["-u", "192.0.2.10"], ["--upload", "192.0.2.10"],
                     ["-v", "silent", "-upload"], ["-v", "diagnostic", "--upload"]]:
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

    def test_only_diagnostic_enables_the_independent_stream(self):
        self.assertEqual(builder.variant_features(False), ["imgui-menu"])
        self.assertEqual(builder.variant_features(True), ["imgui-menu", "diagnostic-stream"])

    def test_variants_package_identical_runtime_configuration(self):
        import json
        import tempfile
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
            with patch.object(builder, "ROOT", root), \
                    patch.object(builder, "assemble", return_value=b"[kirby.roll.example]\nactions=wait:1\n"), \
                    patch.object(builder, "write_generated"), \
                    patch("sequence_validation.validate_sequences"), \
                    patch.object(builder, "variant_release_summary", return_value=b"fixture"), \
                    patch.object(builder, "documentation_files", return_value={}), \
                    patch.object(builder.subprocess, "run", return_value=SimpleNamespace(returncode=0)):
                for variant in ("silent", "diagnostic"):
                    builder.build_variant(variant, {})
                    stage = root / "releases" / variant
                    self.assertEqual((stage / builder.CONFIG).read_bytes(), config)
                    metadata = json.loads((stage / "VALIDATION.json").read_text())
                    self.assertTrue(metadata["continuous_udp_stream"])
                    self.assertFalse(metadata["continuous_udp_startup_enabled"])
                    self.assertEqual(metadata["extended_diagnostic_detail"], variant == "diagnostic")
                    with zipfile.ZipFile(root / "releases" / f"kirby_assist-{builder.RELEASE_VERSION}-{variant}.zip") as archive:
                        instructions = archive.read("INSTALL.txt").decode()
                    self.assertIn("Runtime streams default OFF in both variants", instructions)
                    self.assertIn("Stream toggles may be used outside Training", instructions)
                    self.assertIn("Training permission gates remote edits", instructions)
                    self.assertNotIn("silent excludes it", instructions)

    def test_packaging_rejects_each_sd_sink_but_allows_training_ram_messages(self):
        self.assertFalse(any(builder.verify_no_sd_logging(b"tech observation: Training RAM").values()))
        for marker in builder.LOG_MARKERS:
            with self.subTest(marker=marker), self.assertRaisesRegex(RuntimeError, "SD diagnostic logging"):
                builder.verify_no_sd_logging(b"NRO fixture" + marker)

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

    def test_uploader_checks_the_same_diagnostic_markers_as_packager(self):
        import upload_switch
        self.assertEqual(upload_switch.LOG_MARKERS, builder.LOG_MARKERS)

    def run_packaging(self, base, selection):
        project = base / "project"
        project.mkdir(exist_ok=True)
        (project / "Cargo.toml").write_text("# source fixture")
        def fake_build(variant, env):
            stage = project / "releases" / variant
            for file, data in ((builder.PLUGIN, f"{variant} NRO".encode()),
                               (builder.CONFIG, f"{variant} config".encode()),
                               (builder.SEQUENCES, b"# sequences"),
                               (Path(builder.RELEASE_SUMMARY_NAME), builder.variant_release_summary(variant))):
                target = stage / file
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
        with patch.object(builder, "ROOT", project), \
                patch.object(builder, "parse_options", return_value=builder.parse_options(["-v", selection])), \
                patch.object(builder, "read_release_summary", return_value=b"summary"), \
                patch.object(builder, "build_variant", side_effect=fake_build) as build, \
                contextlib.redirect_stdout(io.StringIO()):
            builder.main()
        self.assertFalse(hasattr(builder, "ftplib"))
        return base / f"Latestbuild-{builder.RELEASE_VERSION}", build

    def test_both_variants_package_shared_config_without_fighter_json(self):
        with tempfile.TemporaryDirectory() as temporary:
            latest, build = self.run_packaging(Path(temporary), "all")
            self.assertEqual([call.args[0] for call in build.call_args_list], ["silent", "diagnostic"])
            source_name = f"kirby_assist-{builder.RELEASE_VERSION}-source.zip"
            expected = {"libkirby_assist.nro", "config.txt", "sequences.txt", builder.RELEASE_SUMMARY_NAME, source_name}
            self.assertEqual({path.name for path in latest.iterdir()}, {"silent", "diagnostic"})
            for variant in ("silent", "diagnostic"):
                folder = latest / variant
                self.assertEqual({path.name for path in folder.iterdir()}, expected)
                self.assertEqual((folder / "libkirby_assist.nro").read_bytes(), f"{variant} NRO".encode())
                self.assertEqual((folder / "config.txt").read_bytes(), f"{variant} config".encode())
                self.assertEqual((folder / "sequences.txt").read_bytes(), b"# sequences")
                self.assertFalse((folder / "fighter_configs.json").exists())
                self.assertEqual((folder / builder.RELEASE_SUMMARY_NAME).read_bytes(),
                                 f"Kirby Assist {builder.RELEASE_VERSION}\nBuild: {variant.upper()}\n\nsummary".encode())
                with zipfile.ZipFile(folder / source_name) as archive:
                    self.assertIsNone(archive.testzip())
                    self.assertIn("project/Cargo.toml", archive.namelist())
            self.assertEqual((latest / "silent" / source_name).read_bytes(),
                             (latest / "diagnostic" / source_name).read_bytes())

    def test_refresh_removes_obsolete_fighter_json_but_preserves_unrelated_files(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary)
            latest, _ = self.run_packaging(base, "diagnostic")
            folder = latest / "diagnostic"
            (folder / "fighter_configs.json").write_bytes(b"obsolete generated profile")
            (folder / "notes.txt").write_bytes(b"preserve user notes")
            self.run_packaging(base, "diagnostic")
            self.assertFalse((folder / "fighter_configs.json").exists())
            self.assertEqual((folder / "notes.txt").read_bytes(), b"preserve user notes")

    def test_single_variant_refresh_preserves_other_variant_and_legacy_root_files(self):
        with tempfile.TemporaryDirectory() as temporary:
            base = Path(temporary)
            latest, _ = self.run_packaging(base, "all")
            original_silent = {path.name: path.read_bytes() for path in (latest / "silent").iterdir()}
            legacy = latest / "libkirby_assist.nro"
            legacy.write_bytes(b"preserve historical output")
            _, build = self.run_packaging(base, "diagnostic")
            self.assertEqual([call.args[0] for call in build.call_args_list], ["diagnostic"])
            self.assertEqual({path.name: path.read_bytes() for path in (latest / "silent").iterdir()}, original_silent)
            self.assertEqual(legacy.read_bytes(), b"preserve historical output")


if __name__ == "__main__":
    unittest.main()
