"""Standard and Diagnostic must share the shipped settings."""
from pathlib import Path
import tomllib

ROOT = Path(__file__).resolve().parents[3]


def test_diagnostic_guide_matches_shared_configuration():
    config = ROOT / "deployment/ultimate/kirby_assist/configs.toml"
    settings = tomllib.loads(config.read_text(encoding="utf-8"))["settings"]
    assert not any(key.startswith("diagnostic_") for key in settings)
    assert "battle_log_detail_stride" not in settings
    guide = (ROOT / "docs/BUILD.md").read_text(encoding="utf-8")
    for key in ("enabled", "battle_log_enabled"):
        assert key in settings and f"`{key}`" in guide
