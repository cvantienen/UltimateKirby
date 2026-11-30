"""Packaged macOS startup; the shared web backend stays platform-neutral."""
import os
from pathlib import Path
import runpy
import subprocess
import sys

SUPPORT = Path.home() / "Library/Application Support/Kirby Assist Workbench"

def prepare_environment():
    os.environ["KIRBY_ASSIST_RESOURCE_ROOT"] = str(Path(getattr(sys, "_MEIPASS", Path(__file__).resolve().parents[1] / "tools")))
    os.environ.setdefault("KIRBY_ASSIST_STATE_DIR", str(SUPPORT))
    os.environ.setdefault("KIRBY_ASSIST_LOG_DIR", str(Path(os.environ["KIRBY_ASSIST_STATE_DIR"]) / "logs"))
    os.environ.setdefault("KIRBY_ASSIST_PROJECT_ROOT", str(Path.home() / "UltimateKirby"))
    os.environ["PATH"] = os.pathsep.join([str(Path.home() / ".cargo" / "bin"), os.environ.get("PATH", os.defpath)])


def helper_command(project, name, args):
    os.environ["KIRBY_ASSIST_FROZEN_ROOT"] = str(project)
    return [sys.executable, "--workbench-helper", name.removesuffix(".py"), *map(str, args)]


def run_helper():
    if len(sys.argv) <= 2 or sys.argv[1] != "--workbench-helper":
        return False
    import tool_paths
    module = sys.argv[2]
    if module + ".py" not in tool_paths.HELPER_FOLDERS or module == "build_workbench_macos":
        raise SystemExit("Unknown bundled helper")
    project = os.environ.get("KIRBY_ASSIST_FROZEN_ROOT", "")
    if not project and (SUPPORT / "project-root.txt").is_file():
        project = (SUPPORT / "project-root.txt").read_text().strip()
    if project:
        os.environ["KIRBY_ASSIST_PROJECT_ROOT"] = project
        import sequence_validation
        sequence_validation.PROJECT_ROOT = Path(project).expanduser().resolve()
    sys.argv = [module, *sys.argv[3:]]
    runpy.run_module(module, run_name="__main__")
    return True


def select_project(requested, state_dir, default):
    config = state_dir / "project-root.txt"
    saved = config.read_text().strip() if config.is_file() else ""
    project = requested or Path(saved or os.environ.get("KIRBY_ASSIST_PROJECT_ROOT", default))
    if not requested and (not saved or not (project / "Cargo.toml").is_file()):
        result = subprocess.run(["osascript", "-e", 'POSIX path of (choose folder with prompt "Select your UltimateKirby project folder")'], capture_output=True, text=True, check=False)
        if result.returncode:
            raise RuntimeError("Project folder selection was cancelled")
        project = Path(result.stdout.strip())
    return project.expanduser().resolve()


def save_project(project, state_dir):
    config = state_dir / "project-root.txt"
    config.parent.mkdir(parents=True, exist_ok=True)
    config.write_text(str(project) + "\n")
    os.environ["KIRBY_ASSIST_PROJECT_ROOT"] = str(project)
    os.environ["KIRBY_ASSIST_FROZEN_ROOT"] = str(project)


def show_error(error):
    message = str(error).replace("\\", "\\\\").replace('"', '\\"')
    subprocess.run(["osascript", "-e", f'display dialog "{message}" with title "Kirby Assist Workbench" buttons {{"OK"}} default button "OK"'], check=False)
