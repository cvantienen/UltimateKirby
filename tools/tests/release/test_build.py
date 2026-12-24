"""Builder packaging tests; no plugin compilation or network connections."""
import contextlib
import hashlib
import io
import json
import pytest
import upload_switch
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import build as builder
import sequence_validation
from nro_fixture import nro_fixture

RUNTIME_VALIDATOR = sequence_validation.validate_semantics


class BuildTests(unittest.TestCase):


    def test_source_backup_excludes_private_files_without_reading_them(self):
        private = ["session.kbtm", "frame-12.bin", "deployment/ultimate/kirby_assist/configs.toml", "deployment/ultimate/kirby_assist/fighters/kirby.toml", "deployment/ultimate/kirby_assist/menu.json", ".cargo-home/config.toml", ".venv/token.txt", "venv/token.txt", ".kilo/session.json",
                   ".cargo/credentials.toml", ".env", ".env.local", "nested/credentials.toml",
                   ".netrc", "private.key", "certificate.p12", "tools/ui/node_modules/package/index.js",
                   ".plugin-backups/switch2-before.bin"]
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

    def test_deployment_copy_selects_only_valid_switch_tomls(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / 'deployment/ultimate/kirby_assist'
            (source / 'fighters').mkdir(parents=True)
            (source / 'configs.toml').write_bytes(b'[settings]\nenabled=true\n')
            (source / 'fighters/kirby.toml').write_bytes(b'[kirby.settings]\nenabled=true\n')
            (source / 'fighters/kirby.toml.workbench.bak').write_bytes(b'junk')
            (source / 'battle.jsonl').write_bytes(b'junk')
            output = root / 'output'
            with patch.object(builder, 'ROOT', root):
                builder.copy_deployment(output)
                deployed = output / 'ultimate/kirby_assist'
                self.assertFalse((deployed / 'configs.toml').exists())
                (source / 'templates.toml').write_bytes(b'[template.jump]\nactions="short_hop:2"\n')
                builder.copy_deployment(output)
                self.assertEqual({p.relative_to(deployed).as_posix() for p in deployed.rglob('*') if p.is_file()},
                                 {'templates.toml', 'fighters/kirby.toml'})
                (source / 'fighters/kirby.toml').unlink()
                (source / 'fighters/kirby.toml').symlink_to(source / 'configs.toml')
                with self.assertRaisesRegex(RuntimeError, 'regular file'):
                    builder.copy_deployment(output)

    def test_deployment_copy_requires_runtime_semantics_before_copying(self):
        from types import SimpleNamespace
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            root = Path(directory)
            source = root / 'deployment/ultimate/kirby_assist'
            (source / 'fighters').mkdir(parents=True)
            invalid = b'[kirby.settings]\nnot_a_tuning_key=true\n'
            (source / 'fighters/kirby.toml').write_bytes(invalid)
            output = root / 'output'
            with patch.object(builder, 'ROOT', root), \
                    patch.object(sequence_validation, 'validate_semantics', RUNTIME_VALIDATOR), \
                    patch.object(sequence_validation.subprocess, 'run', return_value=SimpleNamespace(
                        returncode=1, stderr=b'Unknown setting')) as runner:
                with self.assertRaisesRegex(ValueError, 'Unknown setting'):
                    builder.copy_deployment(output)
                self.assertEqual(runner.call_args.kwargs['input'], invalid)
                self.assertFalse(output.exists())

    def test_source_archive_prunes_junk_directories(self):
        import os
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'project'
            root.mkdir()
            (root / 'Cargo.toml').write_bytes(b'source')
            for folder in ('target', 'data', 'deployment', 'node_modules', '.pytest_cache'):
                (root / folder).mkdir()
                (root / folder / 'junk').write_bytes(b'junk')
            (root / 'stale.nro').write_bytes(b'junk')
            visited = []
            walk = os.walk
            def tracked(*args, **kwargs):
                for row in walk(*args, **kwargs):
                    visited.append(Path(row[0]))
                    yield row
            with patch.object(builder, 'ROOT', root), patch.object(builder.os, 'walk', side_effect=tracked):
                archive = builder.create_source_backup(Path(directory) / 'output')
            self.assertEqual(visited, [root])
            with zipfile.ZipFile(archive) as contents:
                self.assertEqual(contents.namelist(), ['project/Cargo.toml'])

    def test_standard_build_flags(self):
        self.assertFalse(builder.parse_options([]).upload)
        self.assertTrue(builder.parse_options(["--upload"]).upload)
        self.assertEqual(builder.parse_options(["--cargo-home", "cache"]).cargo_home, Path("cache"))
        for args in [["--variant", "all"], ["-v", "Standard"], ["--headless"]]:
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                builder.parse_options(args)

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

    def test_failed_source_backup_preserves_previous_external_output(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'project'
            root.mkdir()
            latest = root.parent / f'Latestbuild-{builder.RELEASE_VERSION}'
            (latest / 'Standard').mkdir(parents=True)
            (latest / 'Standard/libkirby_assist.nro').write_bytes(b'old')
            def fake_build(env, *, destination):
                output = destination / 'Standard'
                output.mkdir()
                (output / 'libkirby_assist.nro').write_bytes(b'new')
                return output
            with patch.object(builder, 'ROOT', root), \
                 patch.object(builder, 'parse_options', return_value=builder.parse_options([])), \
                 patch.object(builder, 'build_standard', side_effect=fake_build), \
                 patch.object(builder, 'create_source_backup', side_effect=OSError('backup failed')):
                with self.assertRaisesRegex(OSError, 'backup failed'):
                    builder.main()
            self.assertEqual((latest / 'Standard/libkirby_assist.nro').read_bytes(), b'old')

    def test_main_without_backup_publishes_and_uploads_without_archiving(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / 'project'
            root.mkdir()
            latest = root.parent / f'Latestbuild-{builder.RELEASE_VERSION}'
            latest.mkdir()
            source = latest / f'kirby_assist-{builder.RELEASE_VERSION}-source.zip'
            source.write_bytes(b'existing')
            def fake_build(env, *, destination):
                output = destination / 'Standard'
                output.mkdir()
                (output / 'libkirby_assist.nro').write_bytes(b'new')
                return output
            with patch.object(builder, 'ROOT', root), \
                 patch.object(builder, 'parse_options', return_value=builder.parse_options(['--no-backup', '--upload'])), \
                 patch.object(builder, 'build_standard', side_effect=fake_build), \
                 patch.object(builder, 'create_source_backup') as archive, \
                 patch.object(builder, 'upload_built_release') as upload, \
                 contextlib.redirect_stdout(io.StringIO()):
                builder.main()
            archive.assert_not_called()
            upload.assert_called_once_with(backup=False)
            self.assertEqual(source.read_bytes(), b'existing')
            self.assertEqual((latest / 'Standard/libkirby_assist.nro').read_bytes(), b'new')
            self.assertFalse((root / 'releases').exists())


if __name__ == "__main__":
    unittest.main()


@pytest.mark.parametrize("custom", [False, True])
def test_standard_compiles_and_verifies_both_crates(tmp_path, custom):
    names = ("libkirby_assist.nro", "libgame_reader.nro")
    crates = [tmp_path, tmp_path / "crates/game_reader"]
    calls = []
    def cargo(command, *, cwd, env, check):
        assert check and command == ["cargo", "skyline", "build", "--release"]
        assert cwd == crates[len(calls)]
        target = tmp_path / "alternate" if custom else cwd / "target"
        assert Path(env["CARGO_TARGET_DIR"]) == target
        name = names[len(calls)]
        calls.append(cwd)
        binary = target / "aarch64-skyline-switch/release" / name
        binary.parent.mkdir(parents=True, exist_ok=True)
        binary.write_bytes(nro_fixture(name.encode()))

    env = {"CARGO_TARGET_DIR": "alternate"} if custom else {}
    with patch.object(builder, "ROOT", tmp_path), \
         patch.object(builder, "cargo_command", return_value=("cargo", env)), \
         patch.object(builder, "read_release_summary", return_value=b"fixture"), \
         patch.object(builder, "copy_deployment"), \
         patch.object(builder.subprocess, "run", side_effect=cargo):
        output = builder.build_standard({}, destination=tmp_path / "external")
    assert calls == crates
    assert output == tmp_path / "external/Standard"
    metadata = json.loads((output / "VALIDATION.json").read_text())
    assert metadata["plugins"] == {name: hashlib.sha256(nro_fixture(name.encode())).hexdigest() for name in names}
    assert [path.name for path, _ in upload_switch.upload_payloads(output, builder.RELEASE_VERSION)] == list(names)


def test_missing_reader_cannot_publish_stale_pair(tmp_path):
    output = tmp_path / "external/Standard"
    output.mkdir(parents=True)
    old = output / "libkirby_assist.nro"
    old.write_bytes(b"previous")
    reader = tmp_path / "crates/game_reader/target/aarch64-skyline-switch/release/libgame_reader.nro"
    reader.parent.mkdir(parents=True)
    reader.write_bytes(nro_fixture(b"stale"))
    def cargo(command, *, cwd, env, check):
        if cwd == tmp_path:
            artifact = tmp_path / "target/aarch64-skyline-switch/release/libkirby_assist.nro"
            artifact.parent.mkdir(parents=True, exist_ok=True)
            artifact.write_bytes(nro_fixture())
    with patch.object(builder, "ROOT", tmp_path), \
         patch.object(builder, "cargo_command", return_value=("cargo", {})), \
         patch.object(builder, "read_release_summary", return_value=b"fixture"), \
         patch.object(builder.subprocess, "run", side_effect=cargo), \
         pytest.raises(RuntimeError, match="libgame_reader.nro"):
        builder.build_standard({}, destination=output.parent)
    assert old.read_bytes() == b"previous"
    assert reader.read_bytes() == nro_fixture(b"stale")
