"""Shared imports and offline defaults for tool tests."""
from pathlib import Path
import sys

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tool_paths


@pytest.fixture(autouse=True)
def offline_workflow(request, monkeypatch):
    """Keep workflow tests offline. Validator tests restore the real runner."""
    if request.path.parent.name not in {"release", "sequences", "workbench"}:
        return
    monkeypatch.setattr("lan_network.require_direct_lan_route", lambda host: host)
    monkeypatch.setattr("sequence_validation.validate_semantics", lambda data, owner, **kwargs: None)
