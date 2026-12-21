import pytest


@pytest.fixture(autouse=True)
def isolate_release_state(monkeypatch, tmp_path):
    monkeypatch.setenv("KIRBY_ASSIST_STATE_DIR", str(tmp_path))
