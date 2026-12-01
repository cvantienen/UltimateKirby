import pytest


@pytest.fixture(autouse=True)
def offline_sequence_routes(monkeypatch):
    monkeypatch.setattr('lan_network.require_direct_lan_route', lambda host: host)
