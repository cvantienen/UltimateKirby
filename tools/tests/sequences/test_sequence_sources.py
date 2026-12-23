"""Independent TOML configuration regressions; no network access."""
import pytest
import sequence_sources as sources


def test_removed_import_option_cannot_write_files(tmp_path, monkeypatch):
    source = tmp_path / 'configs.toml'
    monkeypatch.setattr('sys.argv', ['sequence_sources.py', '--source', str(source), '--import-file', 'old.txt'])
    with pytest.raises(SystemExit) as rejected:
        sources.main()
    assert rejected.value.code == 2
    assert not source.exists()


def test_editor_section_offsets_preserve_crlf_and_skip_preamble():
    raw = b'# heading\r\n[Mr-Game.neutral.test]\r\nactions="wait:1"\r\n'
    assert sources.sections(raw) == [('mr_game', len(b'# heading\r\n'), len(raw))]


def test_wrong_owner_or_legacy_unquoted_file_rejected():
    with pytest.raises(ValueError):
        sources.validate_toml(b'[kirby.neutral.test]\nactions=attack:1\n', 'kirby')
    with pytest.raises(ValueError, match='belong'):
        sources.validate_toml(b'[yoshi.settings]\nenabled=true\n', 'kirby')


def test_folder_read_rejects_oversized_files_before_parsing(tmp_path):
    source = tmp_path / 'configs.toml'
    source.write_bytes(b'[settings]\n'.ljust(sources.MAX_BYTES, b' '))
    assert sources.config_files(source)['configs.toml'] == source.read_bytes()
    with source.open('ab') as stream:
        stream.write(b' ')
    with pytest.raises(ValueError, match='512 KiB'):
        sources.config_files(source)


def test_general_tables_and_structured_extensions_stay_in_one_file(tmp_path):
    source = tmp_path / 'configs.toml'
    source.write_bytes(b'[settings]\nenabled=true\n[menu]\nscale=100\n[template.jump]\nactions="short_hop:2"\n')
    files = sources.config_files(source)
    assert files == {'configs.toml': sources.assemble(source)}
    parsed = sources.validate_toml(files['configs.toml'])
    assert set(parsed) == {'settings', 'menu', 'template'}
    assert parsed['menu']['scale'] == 100
    assert parsed['template']['jump']['actions'] == 'short_hop:2'
    sources.validate_toml(b'[menu.extension]\ncolors=[1, 2]\n[template.jump]\nactions="short_hop:2"\n')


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
