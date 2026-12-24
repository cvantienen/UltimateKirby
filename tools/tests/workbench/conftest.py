import pytest
import sequence_sources as sources
import workbench


@pytest.fixture(autouse=True)
def isolate_repository_sequence_sources(tmp_path, monkeypatch):
    """Prevent CLI import tests from modifying the developer checkout sources."""
    sequences = tmp_path / "deployment" / "ultimate" / "kirby_assist" / "templates.toml"
    sequences.parent.mkdir(parents=True)
    (sequences.parent / "fighters").mkdir()
    monkeypatch.setattr(sources, "ROOT", tmp_path)
    monkeypatch.setattr(sources, "SOURCE", sequences)
    monkeypatch.setattr(workbench, "ROOT", tmp_path)
    monkeypatch.setattr(workbench, "PROJECT_ROOT", tmp_path)
    monkeypatch.setattr(workbench, "DEFAULT_FILE", sequences.parent)
    monkeypatch.setattr(workbench.workbench_history, "ROOT", tmp_path)
    monkeypatch.setattr(workbench.tool_paths, 'backup_root', lambda: tmp_path / 'external')
    monkeypatch.setenv('KIRBY_ASSIST_PROJECT_ROOT', str(tmp_path))
