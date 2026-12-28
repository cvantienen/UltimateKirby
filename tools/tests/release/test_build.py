"""Builder packaging tests; no plugin compilation or network connections."""
import contextlib
import hashlib
import io
import json
import pytest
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
                output = builder.create_source_backup()
                self.assertEqual(output.parent, root.parent)
            with zipfile.ZipFile(output) as archive:
                self.assertEqual(set(archive.namelist()), {"project/Cargo.toml", "project/requirements-docs.txt"})

    def test_builder_validates_semver(self):
        for version in ["0.0.0", "1.2.3", "1.2.3-rc.1+build.7", "1.2.3+001", "1.2.3-alpha-beta"]:
            with self.subTest(version=version), patch.object(Path, "read_text", return_value=f'[package]\nversion = "{version}"\n'):
                self.assertEqual(builder.read_release_version(), version)
        for version in ["1.2", "1.2.3.4", "01.2.3", "1.2.3-01", "1.2.3-rc..1", "1.2.3+", "../1.2.3"]:
            with self.subTest(version=version), patch.object(Path, "read_text", return_value=f'[package]\nversion = "{version}"\n'):
                with self.assertRaises(RuntimeError):
                    builder.read_release_version()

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
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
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
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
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
                archive = builder.create_source_backup()
            self.assertEqual(visited, [root])
            with zipfile.ZipFile(archive) as contents:
                self.assertEqual(contents.namelist(), ['project/Cargo.toml'])

    def test_standard_build_flags(self):
        self.assertTrue(builder.parse_options([]).backup)
        self.assertFalse(builder.parse_options(["--no-backup"]).backup)
        self.assertEqual(builder.parse_options(["--cargo-home", "cache"]).cargo_home, Path("cache"))
        for flag in ["--variant", "-v", "--headless", "--upload", "-upload"]:
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                builder.parse_options([flag])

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


@pytest.mark.parametrize("mode", ["backup", "no-backup", "failed-backup"])
def test_main_replaces_only_generated_output(tmp_path, mode):
    root = tmp_path / "project"
    root.mkdir()
    (root / "crates/kirby_assist").mkdir(parents=True)
    (root / "crates/kirby_assist/Cargo.toml").write_text('[package]\ndescription="fixture"\n')
    deployment = root / "deployment"
    source = deployment / "ultimate/kirby_assist/fighters/kirby.toml"
    source.parent.mkdir(parents=True)
    config = b"[kirby.settings]\nenabled=true\n"
    source.write_bytes(config)
    release = deployment / "Standard"
    release.mkdir()
    stale = release / "stale"
    legacy = [deployment / "libkirby_assist.nro", deployment / "Kirby-Assist-Standard-SD.zip"]
    backup = tmp_path / f"kirby_assist-{builder.RELEASE_VERSION}-source.zip"
    for path in [stale, backup, *legacy]:
        path.write_bytes(b"old")
    options = builder.parse_options(["--no-backup"] if mode == "no-backup" else [])
    with patch.object(builder, "ROOT", root), \
         patch.object(builder, "parse_options", return_value=options), \
         patch.object(builder, "cargo_command", return_value=("cargo", {})), \
         patch.object(builder, "compile_plugin", return_value=nro_fixture()):
        if mode == "failed-backup":
            with patch.object(builder, "create_source_backup", side_effect=OSError("backup failed")), \
                 pytest.raises(OSError, match="backup failed"):
                builder.main()
            assert all(path.read_bytes() == b"old" for path in [stale, *legacy])
        else:
            builder.main()
            assert not any(path.exists() for path in [stale, *legacy])
            assert (release / source.relative_to(deployment)).read_bytes() == config
            assert (release / "VALIDATION.json").is_file()
    assert source.read_bytes() == config
    assert not list(deployment.glob(".standard-*"))
    if mode == "backup":
        assert zipfile.is_zipfile(backup)
    else:
        assert backup.read_bytes() == b"old"


@pytest.mark.parametrize("custom", [False, True])
def test_standard_compiles_and_verifies_both_crates(tmp_path, custom):
    names = ("libkirby_assist.nro", "libgame_reader.nro")
    crates = [tmp_path / "crates/kirby_assist", tmp_path / "crates/game_reader"]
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
    plugins = output / "atmosphere/contents/01006A800016E000/romfs/skyline/plugins"
    assert set(output.rglob("*.nro")) == {plugins / name for name in names}
    for name in names:
        assert (plugins / name).read_bytes() == nro_fixture(name.encode())


def test_missing_reader_cannot_publish_stale_pair(tmp_path):
    output = tmp_path / "external/Standard"
    output.mkdir(parents=True)
    old = output / "libkirby_assist.nro"
    old.write_bytes(b"previous")
    reader = tmp_path / "crates/game_reader/target/aarch64-skyline-switch/release/libgame_reader.nro"
    reader.parent.mkdir(parents=True)
    reader.write_bytes(nro_fixture(b"stale"))
    def cargo(command, *, cwd, env, check):
        if cwd == tmp_path / "crates/kirby_assist":
            artifact = cwd / "target/aarch64-skyline-switch/release/libkirby_assist.nro"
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
