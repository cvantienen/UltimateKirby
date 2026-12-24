"""The build guide must not require a deployed preferences file."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def test_standard_guide_matches_deployment():
    guide = (ROOT / 'docs/src/BUILD.md').read_text(encoding='utf-8')
    assert 'compiled gameplay defaults' in guide and 'off by default' in guide
    assert 'battle_log_enabled' not in guide
    assert '--diagnostic' not in guide
