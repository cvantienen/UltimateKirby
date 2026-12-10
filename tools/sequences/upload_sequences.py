#!/usr/bin/env python3
"""Compatibility entry point for explicit directional TOML config sync; no staging."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths
from sync_sequences import main
if __name__ == '__main__':
    main()
