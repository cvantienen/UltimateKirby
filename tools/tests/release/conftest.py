import pytest


@pytest.fixture(autouse=True)
def offline_upload_routes(monkeypatch, tmp_path):
    monkeypatch.setenv("KIRBY_ASSIST_STATE_DIR", str(tmp_path))
    monkeypatch.setattr('lan_network.require_direct_lan_route', lambda host: host)


@pytest.fixture(autouse=True)
def mock_runtime_semantics_for_workflow_units(monkeypatch):
    """Workflow fixtures are isolated; exact validator tests restore the runner."""
    monkeypatch.setattr('sequence_validation.validate_semantics', lambda data, owner: None)
