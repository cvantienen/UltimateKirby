"""Explicit TOML import regressions; no assembly or network."""
from pathlib import Path
import tomllib
import pytest
import sequence_sources as sources

LEGACY = b'''# preserved heading
[settings]
enabled=true
[template.jump]
actions=jump:2,wait:3
[kirby.settings]
name=My Kirby
weight=0.5
[kirby.neutral.test]
actions=attack:1
position=ground
'''


def test_local_converter_quotes_text_and_preserves_types_and_comments(tmp_path):
    converted = sources.legacy_to_toml(LEGACY)
    parsed = tomllib.loads(converted.decode())
    assert parsed['kirby']['settings'] == {'name': 'My Kirby', 'weight': 0.5}
    assert parsed['settings']['enabled'] is True
    assert parsed['template']['jump']['actions'] == 'jump:2,wait:3'
    assert b'# preserved heading' in converted
    source = tmp_path / 'configs.toml'
    plan = sources.plan_breakdown(source, LEGACY)
    assert set(plan['data']) == {'configs.toml', 'fighters/kirby.toml'}
    sources.replace_sources(source, plan['data'], tmp_path / 'backup', expected_files={})
    assert sources.config_files(source) == plan['data']
    assert not (tmp_path / 'assembled').exists()
    assert sources.assemble(source) == plan['data']['configs.toml']


def test_import_rechecks_and_preserves_menu_and_other_files(tmp_path):
    source = tmp_path / 'configs.toml'
    source.write_bytes(b'[settings]\nenabled=false\n')
    menu = tmp_path / 'unrelated.json'
    menu.write_text('{"selected": 2}')
    plan = sources.plan_breakdown(source, LEGACY)
    source.write_bytes(b'[settings]\nenabled=true\n')
    with pytest.raises(RuntimeError, match='changed'):
        sources.replace_sources(source, plan['data'], tmp_path / 'backup', expected_files=plan['original_files'])
    plan = sources.plan_breakdown(source, LEGACY)
    old = source.read_bytes()
    sources.replace_sources(source, plan['data'], tmp_path / 'backup', expected_files=plan['original_files'])
    assert (tmp_path / 'backup/configs.toml').read_bytes() == old
    assert menu.read_text() == '{"selected": 2}'


def test_wrong_owner_or_legacy_unquoted_file_rejected():
    with pytest.raises(ValueError):
        sources.validate_toml(b'[kirby.neutral.test]\nactions=attack:1\n', 'kirby')
    with pytest.raises(ValueError, match='belong'):
        sources.validate_toml(b'[yoshi.settings]\nenabled=true\n', 'kirby')


def test_string_escape_roundtrip():
    original = 'C:\\profiles\\"kirby"'
    converted = sources.legacy_to_toml('[kirby.settings]\nname=' + original + '\n')
    assert tomllib.loads(converted.decode())['kirby']['settings']['name'] == original


def test_general_tables_and_structured_extensions_stay_in_one_file(tmp_path):
    bundle = b'[settings]\nenabled=true\n[menu]\nscale=100\n[template.jump]\nactions=jump:2\n[kirby.settings]\nenabled=true\n'
    plan = sources.plan_breakdown(tmp_path / 'configs.toml', bundle)
    parsed = sources.validate_toml(plan['data']['configs.toml'])
    assert set(parsed) == {'settings', 'menu', 'template'}
    assert parsed['menu']['scale'] == 100
    assert parsed['template']['jump']['actions'] == 'jump:2'
    assert set(plan['data']) == {'configs.toml', 'fighters/kirby.toml'}
    sources.validate_toml(b'[menu.extension]\ncolors=[1, 2]\n[template.jump]\nactions="jump:2"\n')


@pytest.mark.parametrize('raw', [b'[universal.settings]\nenabled=true\n', b'[kirby.settings]\nenabled=true\n', b'menu=1\n'])
def test_general_file_rejects_legacy_mixed_and_scalar_owners(raw):
    with pytest.raises(ValueError, match='belong'):
        sources.validate_toml(raw)


def test_old_general_filename_is_not_a_fighter_or_folder(tmp_path):
    import sequence_transfer as transfer
    with pytest.raises(ValueError):
        transfer.Endpoint('local', str(tmp_path / 'config.toml'))
    with pytest.raises(ValueError):
        sources.config_files(tmp_path / 'config.toml')
