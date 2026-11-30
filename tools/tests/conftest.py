"""Import tools consistently after feature-folder organization."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
