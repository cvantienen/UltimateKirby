"""Exact runtime validator contract and fail-before-config-write regressions."""
from pathlib import Path
from types import SimpleNamespace
import subprocess
import pytest
import sequence_validation as validation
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
    assert command[command.index('--bin') + 1] == 'validate_sequences'
    assert '--example' not in command
    assert options['input'] == raw
    assert options['cwd'] == validation.PROJECT_ROOT
    assert options['capture_output'] is True


def test_semantic_rejection_blocks_transfer_and_editor_before_write(tmp_path, monkeypatch):
    def reject(data, owner):
        raise ValueError('Unknown action; no configuration overwritten')
    monkeypatch.setattr(validation, 'validate_semantics', reject)
    source, destination = tmp_path / 'source', tmp_path / 'destination'
    for root in (source, destination):
        (root / 'fighters').mkdir(parents=True)
        (root / 'fighters/kirby.toml').write_text('[kirby.neutral.test]\nactions="unknown_action:1"\n')
    before = (destination / 'fighters/kirby.toml').read_bytes()
    with pytest.raises(ValueError, match='Unknown action'):
        transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(destination)), 'kirby')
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
        (b'[template.jump]\nactions="not_an_action:1"\n', None),
    ):
        with pytest.raises(ValueError, match='No configuration was overwritten'):
            validation.validate_document(raw, owner)
    validation.validate_document(b'[kirby.neutral.test]\nstart_delay=0\nname="Example"\nactions="wait:1"\n', 'kirby')
    validation.validate_document(b'[template.jump]\nstart_delay=0\nname="Jump"\nactions="short_hop:2"\n', None)


def test_web_editor_distance_conditions_survive_runtime_save_and_reload(tmp_path, monkeypatch):
    import shutil
    if not shutil.which('node'):
        pytest.skip('Node required for browser draft checks')
    monkeypatch.setattr(validation, 'validate_semantics', RUNTIME_VALIDATOR)
    monkeypatch.setattr(transfer.tool_paths, 'backup_root', lambda: tmp_path / 'backups')
    path = tmp_path / 'kirby.toml'
    path.write_bytes(b'# unchanged\r\n[kirby.x.test]\r\nstart_delay=0\r\n'
                     b'actions="check:enemy_within:5:7, up_special" # retain\r\n'
                     b'[kirby.y.other]\r\nstart_delay=0\r\nactions="b:4"')
    session = Session(tmp_path / 'edits')
    endpoint = transfer.Endpoint('local', str(path))
    session.load(endpoint)
    loaded = session.get('kirby', session.load_id)['text']
    assert len(session.controls['presets']) >= 50
    assert 'up_special' not in session.controls['steps']['kirby.x.test']
    script = r"""
const fs=require('node:fs'), vm=require('node:vm'), assert=require('node:assert/strict');
const api=vm.runInNewContext(fs.readFileSync('tools/workbench_ui/sequences.js','utf8')+'\nSequenceEditor');
const draft=fs.readFileSync(0,'utf8').replaceAll('\r\n','\n');
const t=api.tables(draft)[0];
const steps=[];
for(const axis of ['', 'y_', 'next_x_'])for(const comparison of ['within','outside']){
  const c=api.checkParts(t.actions.split(',')[0]);
  const updated=api.checkToken({...c,measure:axis,comparison,limit:12.5});
  assert.equal(updated,'check:enemy_'+axis+comparison+':12.5:7');
  assert.equal(api.checkToken(api.checkParts(updated)),updated);
  steps.push(updated);
}
process.stdout.write(api.patch(draft,t,{actions:[...steps,'up_special'].join(', ')}));
"""
    result = subprocess.run(['node', '-e', script], input=loaded, cwd=validation.PROJECT_ROOT,
                            capture_output=True, text=True, check=True)
    preview = session.prepare_text('kirby', result.stdout, session.load_id, 'test')
    assert preview['changes']['changed'] == ['kirby.x.test']
    session.commit(preview['plan_id'], confirmed=True)
    session.load(endpoint)
    assert 'check:enemy_next_x_outside:12.5:7' in session.controls['steps']['kirby.x.test']
    assert path.read_bytes().endswith(b'# retain\r\n[kirby.y.other]\r\nstart_delay=0\r\nactions="b:4"')


def test_projected_catalog_rechecks_retained_files_before_commit(tmp_path, monkeypatch):
    source, target = tmp_path / 'source', tmp_path / 'target'
    for root in [source, target]:
        (root / 'fighters').mkdir(parents=True)
    (source / 'fighters/kirby.toml').write_text('[kirby.settings]\nauto_di_default=true\n')
    kept = target / 'fighters/yoshi.toml'
    kept.write_text('[yoshi.settings]\nauto_di_default=false\n')
    monkeypatch.setattr(validation, 'validate_semantics', RUNTIME_VALIDATOR)
    plan = transfer.prepare(transfer.Endpoint('local', str(source)), transfer.Endpoint('local', str(target)), 'kirby')
    kept.write_text('[yoshi.settings]\nunknown_setting=true\n')
    with pytest.raises(ValueError, match='yoshi.toml'):
        transfer.commit(plan, backup=False)
    assert not (target / 'fighters/kirby.toml').exists()


def test_aggregate_limit_applies_to_individually_valid_fighters(monkeypatch):
    monkeypatch.setattr(validation, 'validate_semantics', RUNTIME_VALIDATOR)
    fighters = ['kirby','yoshi','mario','lucina','link','bowser','peach','samus','pikachu']
    with pytest.raises(ValueError, match='4 MiB'):
        validation.validate_catalog({name + '.toml': (f'[{name}.settings]\nauto_di_default=true\n#'
                                     + ' ' * 490000).encode() for name in fighters})


def test_editor_reports_counter_timing_from_the_active_fighter():
    for owner, expected in [('lucina', 6), ('ike', 9), ('incineroar', 3), ('palutena', 7), ('kirby', None)]:
        controls = RUNTIME_VALIDATOR(f'[{owner}.settings]\n'.encode(), owner, editor=True)
        assert controls['counter_startup'] == expected
        assert all(item['key'] != 'counter_startup' for item in controls['settings'])
