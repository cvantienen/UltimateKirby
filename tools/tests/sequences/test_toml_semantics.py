"""Exact runtime validator contract and fail-before-config-write regressions."""
from pathlib import Path
from types import SimpleNamespace
import subprocess
import pytest
import sequence_validation as validation
import sequence_sources as sources
import sequence_transfer as transfer
from fighter_editor import Session

RUNTIME_VALIDATOR = validation.validate_semantics


def test_frozen_bytes_and_exact_owner_are_sent_to_runtime(monkeypatch):
    observed = []
    def run(command, **options):
        observed.append((command, options))
        return SimpleNamespace(returncode=0, stderr=b'')
    monkeypatch.setattr(validation.subprocess, 'run', run)
    raw = b'[kirby.neutral.test]\nactions="wait:1"\n'
    RUNTIME_VALIDATOR(raw, 'kirby')
    command, options = observed[0]
    assert command[-3:] == ['--toml', '--owner', 'kirby']
    assert '--offline' in command and '+stable' in command
    assert options['input'] == raw
    assert options['cwd'] == validation.PROJECT_ROOT
    assert options['capture_output'] is True


def test_semantic_rejection_blocks_transfer_import_and_editor_before_write(tmp_path, monkeypatch):
    def reject(data, owner):
        raise ValueError('Unknown action; no configuration overwritten')
    monkeypatch.setattr(validation, 'validate_semantics', reject)
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root in (source, destination):
        (root / 'fighters').mkdir(parents=True)
        (root / 'configs.toml').write_text('[settings]\nenabled=true\n')
        (root / 'fighters/kirby.toml').write_text('[kirby.neutral.test]\nactions="unknown_action:1"\n')
    before = (destination / 'fighters/kirby.toml').read_bytes()
    with pytest.raises(ValueError, match='Unknown action'):
        transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), 'kirby')
    assert (destination / 'fighters/kirby.toml').read_bytes() == before
    with pytest.raises(ValueError, match='Unknown action'):
        sources.plan_breakdown(destination / 'configs.toml', b'[settings]\nenabled=true\n[kirby.neutral.test]\nactions=unknown_action:1\n')
    assert (destination / 'fighters/kirby.toml').read_bytes() == before
    editor = Session(tmp_path / 'editor')
    endpoint = transfer.Endpoint('local', str(destination / 'fighters/kirby.toml'))
    editor.loaded(before, endpoint)
    with pytest.raises(ValueError, match='Unknown action'):
        editor.prepare_text('kirby', '[kirby.neutral.test]\nactions="unknown_action:2"\n', editor.load_id, 'request')
    assert (destination / 'fighters/kirby.toml').read_bytes() == before


def test_exact_runtime_rejects_invalid_action_and_unknown_setting(monkeypatch):
    monkeypatch.setattr(validation, 'validate_semantics', RUNTIME_VALIDATOR)
    for raw, owner in (
        (b'[kirby.neutral.test]\nstart_delay=0\nactions="not_an_action:1"\n', 'kirby'),
        (b'[kirby.neutral.test]\nstart_delay=0\nname=""\nactions="wait:1"\n', 'kirby'),
        (b'[kirby.settings]\nnot_a_tuning_key=true\n', 'kirby'),
        (b'[settings]\nnot_a_tuning_key=true\n', None),
        (b'[menu]\nscale="large"\n', None),
    ):
        with pytest.raises(ValueError, match='No configuration was overwritten'):
            validation.validate_document(raw, owner)
    validation.validate_document(b'[kirby.neutral.test]\nstart_delay=0\nname="Example"\nactions="wait:1"\n', 'kirby')
    validation.validate_document(b'[settings]\nenabled=true\n[menu]\nscale=100\n[template.jump]\nstart_delay=0\nname="Jump"\nactions="jump:2"\n', None)
