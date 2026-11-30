import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[2]
REPO = TOOLS.parent


class PackagedPathTests(unittest.TestCase):
    def test_selected_project_root_is_used_by_core_helper_modules(self):
        with tempfile.TemporaryDirectory() as directory:
            project = Path(directory)
            (project / "Cargo.toml").write_text('[package]\nname = "fixture"\nversion = "1.2.3"\n')
            env = {**os.environ, "KIRBY_ASSIST_PROJECT_ROOT": str(project)}
            check = """
import build_variants, sequence_sources, sequence_validation, upload_switch, workbench_history
project = Path(os.environ['KIRBY_ASSIST_PROJECT_ROOT']).resolve()
assert sequence_validation.PROJECT_ROOT == project
from unittest.mock import patch
from types import SimpleNamespace
with patch.object(sequence_validation.subprocess, 'run', return_value=SimpleNamespace(returncode=0, stdout=b'checked', stderr=b'')) as run:
    sequence_validation.validate_sequences(b'[universal.settings]\\nenabled=true\\n')
    sequence_validation.organize_sequences(b'[universal.settings]\\nenabled=true\\n')
    for call in run.call_args_list:
        assert call.kwargs['cwd'] == project
        assert str(project / 'crates/kirby_assist_core/Cargo.toml') in call.args[0]
workbench_history.ROOT = project
sequence_sources.ROOT = project
sequence_sources.SOURCE = project / 'deployment/ultimate/kirby_assist/sequences.txt'
upload_switch.PROJECT_ROOT = project
upload_switch.DEPLOYMENT_SEQUENCES = sequence_sources.SOURCE
build_variants.ROOT = project
assert build_variants.ROOT == sequence_sources.ROOT == upload_switch.PROJECT_ROOT == workbench_history.ROOT == project
assert sequence_sources.SOURCE == project / 'deployment/ultimate/kirby_assist/sequences.txt'
assert upload_switch.DEPLOYMENT_SEQUENCES == sequence_sources.SOURCE
"""
            result = subprocess.run([sys.executable, "-c", f"import os; from pathlib import Path; import tool_paths;\n{check}"], cwd=REPO,
                                    env={**env, "PYTHONPATH": str(TOOLS)}, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_frozen_helper_updates_validator_imported_before_project_selection(self):
        with tempfile.TemporaryDirectory() as directory:
            project = Path(directory).resolve()
            check = """
import os, sys, workbench, sequence_validation
from unittest.mock import patch
project = Path(os.environ['TEST_PROJECT'])
sequence_validation.PROJECT_ROOT = Path('/bundle/Contents')
os.environ['KIRBY_ASSIST_FROZEN_ROOT'] = str(project)
with patch.object(sys, 'frozen', True, create=True), patch.object(sys, 'argv', ['Workbench', '--workbench-helper', 'build_variants', '--help']), patch('runpy.run_module') as run:
    workbench.main()
    assert sequence_validation.PROJECT_ROOT == project
    run.assert_called_once_with('build_variants', run_name='__main__')
"""
            result = subprocess.run([sys.executable, "-c", "from pathlib import Path; import tool_paths;\n" + check], cwd=REPO,
                                    env={**os.environ, "TEST_PROJECT": str(project), "PYTHONPATH": str(TOOLS)},
                                    capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)

    def test_packager_includes_the_toml_stdlib_import(self):
        builder = (TOOLS / 'release' / 'build_workbench_macos.py').read_text()
        self.assertIn('"tomllib"', builder)
        self.assertIn('"build_variants"', builder)

    def test_frozen_helper_routes_run_through_the_bundled_entrypoint(self):
        check = "import sys, workbench; workbench.IS_FROZEN=True; print(workbench.helper('build_variants.py', '--variant', 'silent'))"
        result = subprocess.run([sys.executable, "-c", "import tool_paths;\n" + check], cwd=REPO,
                                env={**os.environ, "PYTHONPATH": str(TOOLS)}, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("--workbench-helper", result.stdout)
        self.assertIn("build_variants", result.stdout)
        self.assertIn("--variant", result.stdout)


if __name__ == "__main__":
    unittest.main()
