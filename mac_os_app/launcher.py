"""macOS bundle entry point, separate from the standalone browser launcher."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import tool_paths
import runtime


def main():
    runtime.prepare_environment()
    if runtime.run_helper():
        return
    import workbench
    workbench.main(platform_adapter=runtime)


if __name__ == "__main__":
    main()
