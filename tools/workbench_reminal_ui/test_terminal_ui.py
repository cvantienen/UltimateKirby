"""Headless frontend tests: no builds, receivers or device connections."""
import asyncio
from pathlib import Path
import sys
import threading
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import pytest
from textual.widgets import Input, Select, TextArea, TabbedContent, TabPane, Button, Checkbox, Collapsible, DataTable, Static
from workbench import Workbench
from workbench_history import History
from workbench_reminal_ui.app import TerminalWorkbench
from workbench_reminal_ui.backend import Backend
from workbench_reminal_ui.widgets import Confirm, LogPane


@pytest.fixture
def model(tmp_path, monkeypatch):
    import workbench
    monkeypatch.setattr(workbench, 'version', lambda: '1.2.3')
    return Workbench(History(tmp_path / 'state'))


@pytest.mark.asyncio
async def test_idle_start_and_navigation(model):
    app = TerminalWorkbench(model)
    app.backend.telemetry.start = Mock(side_effect=AssertionError('Unexpected receiver start'))
    model.lan.perform = Mock(side_effect=AssertionError('Unexpected LAN request'))
    async with app.run_test(size=(110, 45)) as pilot:
        await pilot.pause()
        assert app.backend.controller.thread is None
        assert not app.backend.live.thread.is_alive()
        for tab in ['overview', 'monitor', 'sequences', 'deploy']:
            app.query_one('#menu', TabbedContent).active = tab
            await pilot.pause()
        for widget_id in ['lan_host', 'telemetry_endpoint', 'lan-connect', 'telemetry-connect']:
            assert any(ancestor.id == 'settings' for ancestor in app.query_one('#' + widget_id).ancestors_with_self)
        for widget_id in ['silent_host', 'diagnostic_host']:
            assert any(ancestor.id == 'ftp-settings' for ancestor in app.query_one('#' + widget_id).ancestors_with_self)
        app.query_one('#menu', TabbedContent).active = 'monitor'
        app.query_one('#telemetry-connections-open', Button).press()
        await pilot.pause()
        assert app.query_one('#menu', TabbedContent).active == 'monitor'
        assert app.query_one('#monitor-menu', TabbedContent).active == 'settings'
        await pilot.press('f1')
        await pilot.pause()
        assert isinstance(app.screen, Confirm)
        await pilot.press('escape')
        await pilot.pause()
        assert not app.screen.is_modal
    app.backend.close()
    app.backend.telemetry.start.assert_not_called()
    model.lan.perform.assert_not_called()


@pytest.mark.asyncio
async def test_benchmark_controls_route_explicitly_and_stop_on_backend_close(model):
    app = TerminalWorkbench(model)
    app.backend.benchmark.start = Mock(return_value={'status': 'Running'})
    app.backend.benchmark.stop = Mock(return_value={'status': 'Stopped'})
    async with app.run_test(size=(110, 45)) as pilot:
        app.query_one('#menu', TabbedContent).active = 'monitor'
        app.query_one('#monitor-menu', TabbedContent).active = 'settings'
        await pilot.pause()
        assert app.query_one('#benchmark_rate', Input).value == '1000'
        assert app.dispatch('benchmark-start', {'host': '192.168.1.128', 'rate': 1000})['status'] == 'Running'
        app.backend.benchmark.start.assert_called_once_with('192.168.1.128', rate=1000)
        app.dispatch('benchmark-stop', {})
        app.backend.benchmark.stop.assert_called_once()
    app.backend.close()
    assert app.backend.benchmark.stop.call_count == 2


@pytest.mark.asyncio
async def test_transfer_preview_invalidation_and_confirmation(model):
    app = TerminalWorkbench(model)
    app.backend.run = Mock(return_value={'saved': True})
    async with app.run_test(size=(130, 55)) as pilot:
        app.query_one('#menu', TabbedContent).active = 'sequences'
        app.query_one('#sequence-menu', TabbedContent).active = 'transfer'
        app.transfer_plan = 'valid-token'
        app.transfer_form = app.transfer_values()
        app.query_one('#destination', Select).value = 'diagnostic'
        app.query_one('#commit', Button).press()
        await pilot.pause()
        assert not app.screen.is_modal
        app.backend.run.assert_not_called()
        app.transfer_form = app.transfer_values()
        app.query_one('#commit', Button).press()
        await pilot.pause()
        assert isinstance(app.screen, Confirm)
        await pilot.press('escape')
        await pilot.pause()
        app.backend.run.assert_not_called()
        app.query_one('#commit', Button).press()
        await pilot.pause()
        await pilot.click('#confirm')
        await app.workers.wait_for_complete()
        data = app.backend.run.call_args.args[0]
        assert data['action'] == 'commit'
        assert data['plan_id'] == 'valid-token'
        assert data['confirmed'] is True
        assert app.transfer_plan is None
    app.backend.close()


@pytest.mark.asyncio
async def test_editing_invalidates_exact_draft_preview(model):
    app = TerminalWorkbench(model)
    async with app.run_test(size=(120, 50)) as pilot:
        app.query_one('#editor_text', TextArea).load_text('draft')
        await pilot.pause()
        app.editor_plan = {'plan_id': 'token'}
        app.editor_preview_text = 'draft'
        app.query_one('#editor_text', TextArea).load_text('changed draft')
        app.lan_preview_text = 'old complete file'
        app.query_one('#lan_text', TextArea).load_text('new complete file')
        await pilot.pause()
        assert app.editor_plan is None
        assert app.lan_preview_text is None
    app.backend.close()


@pytest.mark.asyncio
async def test_log_filters_freeze_clear_and_non_overwriting_export(model, tmp_path):
    app = TerminalWorkbench(model)
    async with app.run_test(size=(120, 50)) as pilot:
        pane = app.query_one('#operation-log', LogPane)
        pane.update_text('Alpha\nBeta private\nBeta visible')
        app.query_one('#operation-log-include', Input).value = 'beta'
        app.query_one('#operation-log-exclude', Input).value = 'private'
        await pilot.pause()
        assert pane.display_text == 'Beta visible'
        app.query_one('#operation-log-freeze', Checkbox).value = True
        await pilot.pause()
        pane.update_text('ignored while frozen')
        assert pane.display_text == 'Beta visible'
        destination = tmp_path / 'export.txt'
        app.query_one('#operation-log-path', Input).value = str(destination)
        app.query_one('#operation-log-export', Button).press()
        await pilot.pause()
        assert destination.read_text() == 'Beta visible'
        pane.display_text = 'must not overwrite'
        app.query_one('#operation-log-export', Button).press()
        await pilot.pause()
        assert destination.read_text() == 'Beta visible'
        app.query_one('#operation-log-clear', Button).press()
        await pilot.pause()
        assert pane.display_text == ''
        assert pane.raw == 'Alpha\nBeta private\nBeta visible'
    app.backend.close()


@pytest.mark.asyncio
async def test_settings_validation_is_atomic_and_persistent(model):
    app = TerminalWorkbench(model)
    data = {'silent_host': '10.0.0.1', 'diagnostic_host': '10.0.0.2',
            'silent_port': '5000', 'diagnostic_port': '6000', 'cargo_home': '/tmp/cache'}
    app.dispatch('settings', data)
    assert Workbench(History(model.history.directory)).preferences['diagnostic_port'] == '6000'
    previous = dict(model.preferences)
    with pytest.raises(ValueError):
        app.dispatch('settings', {**data, 'diagnostic_port': '0'})
    assert model.preferences == previous
    for host in ['8.8.8.8', '127.0.0.1', 'localhost', '169.254.1.1']:
        with pytest.raises(ValueError):
            app.dispatch('settings', {**data, 'diagnostic_host': host})
        assert model.preferences == previous
    app.backend.close()


def test_backend_reuses_controller_and_serializes_operations(model):
    backend = Backend(model)
    entered, release = threading.Event(), threading.Event()
    def perform(data):
        entered.set()
        release.wait(3)
        return {'action': data['action']}
    backend.controller.perform = perform
    result = []
    thread = threading.Thread(target=lambda: result.append(backend.run({'action': 'validate'})))
    thread.start()
    assert entered.wait(2)
    try:
        with pytest.raises(RuntimeError, match='already running'):
            backend.run({'action': 'validate'})
    finally:
        release.set()
        thread.join(3)
        backend.close()
    assert result == [{'action': 'validate'}]


@pytest.mark.asyncio
async def test_schema_driven_telemetry_and_history_log(model, tmp_path):
    model.history.perform('example', {'target': 'diagnostic', 'version': '1.2.3'}, lambda: print('retained output'))
    app = TerminalWorkbench(model)
    async with app.run_test(size=(140, 60)) as pilot:
        app.telemetry_schema = {'object': [{'index': 0, 'label': 'Native state'}]}
        app.telemetry_data = {'objects': [{'object_id': '0x1', 'group': 0, 'age_ms': 10, 'stale': False,
                                         'values': [{'display': '5', 'raw': '0x5', 'meaning': 'guard'}]}]}
        app.telemetry_samples.append({'packets_per_second': 12})
        app.update_telemetry()
        table = app.query_one('#telemetry_table', DataTable)
        assert table.row_count == 1
        assert 'guard' in table.get_row_at(0)[3]
        app.query_one('#telemetry_filter', Input).value = 'unmatched'
        await pilot.pause()
        assert table.row_count == 0
        row = app.backend.controller.rows[0]
        assert 'retained output' in app.backend.history_log(row['id'])
        app.backend.controller.rows.append({'id': 'unsafe', 'log': str(tmp_path / 'outside.txt')})
        with pytest.raises(ValueError, match='outside'):
            app.backend.history_log('unsafe')
    app.backend.close()


@pytest.mark.asyncio
async def test_local_fighter_roundtrip_keeps_other_fighters_and_blocks_wrong_selection(model, tmp_path):
    import fighter_editor
    import sequence_transfer
    source = tmp_path / 'sequences.txt'
    original = '[universal.settings]\nx=1\n[kirby.neutral.a]\nstart_delay=0\nactions=a:4\n[yoshi.roll.p]\nstart_delay=0\nactions=b:4\n'
    source.write_text(original)
    app = TerminalWorkbench(model)
    with patch.object(fighter_editor, 'validate_sequences'), patch.object(sequence_transfer, 'validate_sequences'):
        async with app.run_test(size=(130, 55)) as pilot:
            app.query_one('#menu', TabbedContent).active = 'sequences'
            app.query_one('#editor_file', Input).value = str(source)
            app.query_one('#editor-load', Button).press()
            await pilot.pause()
            await app.workers.wait_for_complete()
            app.query_one('#editor_fighter', Select).value = 'kirby'
            app.query_one('#editor-fighter', Button).press()
            await pilot.pause()
            await app.workers.wait_for_complete()
            app.query_one('#editor_text', TextArea).load_text('[kirby.neutral.a]\nstart_delay=0\nactions=a:12\n')
            await pilot.pause()
            app.query_one('#editor_fighter', Select).value = 'yoshi'
            await pilot.pause()
            app.query_one('#editor-preview', Button).press()
            await pilot.pause()
            assert app.editor_plan is None
            app.query_one('#editor_fighter', Select).value = 'kirby'
            await pilot.pause()
            app.query_one('#editor-preview', Button).press()
            await pilot.pause()
            await app.workers.wait_for_complete()
            assert app.editor_plan
            app.query_one('#editor-commit', Button).press()
            await pilot.pause()
            assert isinstance(app.screen, Confirm)
            await pilot.click('#confirm')
            await app.workers.wait_for_complete()
            assert source.read_text() == original.replace('a:4', 'a:12')
            assert app.backend.controller.result['verified']
            assert app.editor_plan is None
    app.backend.close()


@pytest.mark.asyncio
async def test_live_output_and_safe_exit_wait_for_active_operation(model):
    entered, release = threading.Event(), threading.Event()
    app = TerminalWorkbench(model)
    def perform(data):
        print('operation progress')
        entered.set()
        release.wait(3)
        return {'done': True}
    app.backend.controller.perform = perform
    async with app.run_test(size=(120, 50)) as pilot:
        app.request_run('validate', {'file': 'unused'})
        assert await asyncio.to_thread(entered.wait, 2)
        app.refresh_output()
        assert 'operation progress' in app.query_one('#operation-log', LogPane).display_text
        app.action_safe_quit()
        await asyncio.sleep(0.05)
        assert not app.backend.closed
        release.set()
        await app.workers.wait_for_complete()
        assert app.backend.closed


@pytest.mark.asyncio
async def test_upload_confirmation_includes_sequence_sync_consent(model):
    app = TerminalWorkbench(model)
    app.backend.run = Mock(return_value={'targets': ['silent']})
    async with app.run_test(size=(130, 55)) as pilot:
        app.query_one('#menu', TabbedContent).active = 'deploy'
        app.query_one('#ready', Checkbox).value = True
        app.query_one('#upload', Button).press()
        await pilot.pause()
        assert isinstance(app.screen, Confirm)
        app.backend.run.assert_not_called()
        await pilot.click('#confirm')
        await app.workers.wait_for_complete()
        data = app.backend.run.call_args.args[0]
        assert data['sequences_confirmed'] is True
        assert data['ready'] is True
    app.backend.close()


@pytest.mark.asyncio
@pytest.mark.parametrize('button,kind,action,confirmed', [
    ('build', 'run', 'build', True), ('ship', 'run', 'ship', True),
    ('verify', 'run', 'verify', False), ('validate', 'run', 'validate', False),
    ('preview', 'run', 'preview', False), ('breakdown-preview', 'run', 'breakdown-preview', False),
    ('helper-help', 'run', 'helper', False), ('helper-run', 'run', 'helper', True),
    ('lan-connect', 'lan', 'connect', False), ('lan-disconnect', 'lan', 'disconnect', False),
    ('lan-load', 'lan', 'load', False), ('lan-preview', 'lan', 'preview', False),
    ('lan-receive-logs', 'lan', 'receive-logs', False), ('lan-pause-logs', 'lan', 'receive-logs', False),
    ('telemetry-start', 'telemetry-start', None, True),
    ('telemetry-stop', 'telemetry-stop', None, False),
    ('telemetry-connect', 'telemetry-connect', None, True),
    ('settings-save', 'settings', None, False),
])
async def test_menu_actions_route_to_expected_services(model, button, kind, action, confirmed):
    app = TerminalWorkbench(model)
    app.execute = Mock()
    async with app.run_test(size=(130, 55)) as pilot:
        if button == 'lan-connect':
            app.query_one('#lan_token', Input).value = 'A' * 32
        app.query_one('#' + button, Button).press()
        await pilot.pause()
        if confirmed:
            assert isinstance(app.screen, Confirm)
            app.execute.assert_not_called()
            await pilot.click('#confirm')
            await pilot.pause()
        actual_kind, payload = app.execute.call_args.args
        assert actual_kind == kind
        if action:
            assert payload.get('action', payload.get('operation')) == action
        if button in {'lan-receive-logs', 'lan-pause-logs'}:
            assert payload['enabled'] is (button == 'lan-receive-logs')
        if button == 'lan-connect':
            assert payload['token'] == 'A' * 32
            assert app.query_one('#lan_token', Input).value == ''
    app.backend.close()


@pytest.mark.asyncio
async def test_split_and_lan_save_require_current_previews(model):
    app = TerminalWorkbench(model)
    app.execute = Mock()
    async with app.run_test(size=(130, 55)) as pilot:
        app.split_plan = 'split-token'
        app.split_form = app.split_values()
        app.query_one('#breakdown_file', Input).value = 'changed-source'
        app.query_one('#breakdown-commit', Button).press()
        await pilot.pause()
        app.execute.assert_not_called()
        assert not app.screen.is_modal
        app.split_form = app.split_values()
        app.query_one('#breakdown-commit', Button).press()
        await pilot.pause()
        await pilot.click('#confirm')
        await pilot.pause()
        assert app.execute.call_args.args[1]['plan_id'] == 'split-token'
        app.execute.reset_mock()
        app.query_one('#lan_text', TextArea).load_text('complete file')
        await pilot.pause()
        app.query_one('#lan-save', Button).press()
        await pilot.pause()
        app.execute.assert_not_called()
        app.lan_preview_text = 'complete file'
        app.query_one('#lan-save', Button).press()
        await pilot.pause()
        await pilot.click('#confirm')
        await pilot.pause()
        assert app.execute.call_args.args == ('lan', {'operation': 'save', 'text': 'complete file', 'confirmed': True})
    app.backend.close()


def test_receive_logs_routes_to_capture_not_device(model):
    backend = Backend(model)
    backend.live.configure = Mock(return_value={'receiving': True})
    model.lan.perform = Mock(side_effect=AssertionError('Receiver configuration is local'))
    assert backend.lan('receive-logs', enabled=True) == {'receiving': True}
    backend.live.configure.assert_called_once_with(True)
    backend.lan('receive-logs', enabled=False)
    backend.live.configure.assert_called_with(False)
    model.lan.perform.assert_not_called()
    backend.close()


def test_lan_reconnect_reuses_capture_thread_and_never_persists_token(model):
    backend = Backend(model)
    backend.live.thread = Mock()
    backend.live.thread.is_alive.side_effect = [False, True]
    model.lan.perform = Mock(return_value={'connected': True, 'editing': True})
    payload = {'host': '10.0.0.8', 'port': 4244, 'transport': 'udp', 'token': 'A' * 32}
    backend.lan('connect', **payload)
    backend.lan('connect', **payload)
    backend.live.thread.start.assert_called_once()
    assert model.preferences['lan_editor_host'] == '10.0.0.8'
    assert 'token' not in model.preferences
    model.lan.perform.assert_called_with('connect', **payload)
    backend.live.thread.is_alive.side_effect = None
    backend.live.thread.is_alive.return_value = False
    backend.close()


@pytest.mark.asyncio
async def test_failed_operation_releases_frontend_and_preserves_error(model):
    app = TerminalWorkbench(model)
    app.backend.run = Mock(side_effect=RuntimeError('expected operation failure'))
    async with app.run_test(size=(120, 50)) as pilot:
        app.request_run('validate', {'file': 'unused'})
        await pilot.pause()
        await app.workers.wait_for_complete()
        assert not app.running_operation
        assert not app.query_one('#validate', Button).disabled
        app.update_state()
        assert app.operation_status == 'expected operation failure'
    app.backend.close()


@pytest.mark.asyncio
async def test_editor_source_changes_block_old_snapshot_save(model):
    app = TerminalWorkbench(model)
    app.execute = Mock()
    async with app.run_test(size=(130, 55)) as pilot:
        app.loaded_editor_form = app.editor_values()
        app.loaded_editor_fighter = 'kirby'
        app.editor_plan = {'plan_id': 'old-file-token'}
        app.editor_preview_text = ''
        app.query_one('#editor_file', Input).value = '/new/file.txt'
        await pilot.pause()
        assert app.editor_plan is None
        assert app.loaded_editor_fighter is None
        app.query_one('#editor-commit', Button).press()
        app.query_one('#editor-fighter', Button).press()
        await pilot.pause()
        app.execute.assert_not_called()
        assert not app.screen.is_modal
        app.loaded_editor_form = app.editor_values()
        app.editor_plan = {'plan_id': 'old-endpoint-token'}
        app.query_one('#editor_endpoint', Select).value = 'diagnostic'
        await pilot.pause()
        assert app.editor_plan is None
    app.backend.close()


@pytest.mark.asyncio
async def test_all_attack_slots_are_labeled_and_cached_telemetry_ages(model):
    import time
    app = TerminalWorkbench(model)
    async with app.run_test(size=(130, 55)) as pilot:
        app.telemetry_schema = {'attack': [{'index': 0, 'label': 'Damage'}]}
        app.telemetry_data = {'status': 'streaming', 'objects': [
            {'object_id': '0x1', 'group': group, 'age_ms': 10, 'stale': False,
             'values': [{'display': '12', 'raw': '0xc'}]} for group in range(1, 9)]}
        app.receiver_available = True
        app.telemetry_received = time.monotonic() - 1
        app.update_telemetry()
        table = app.query_one('#telemetry_table', DataTable)
        assert table.row_count == 8
        assert all(table.get_row_at(i)[2] == 'Damage' for i in range(8))
        assert all('unavailable' in str(table.get_row_at(i)[4]) for i in range(8))
        assert all(table.get_row_at(i)[3].plain == 'Unknown / unavailable' for i in range(8))
        app.consume_result('telemetry-stop', {}, {'ready': False, 'status': 'Receiver stopped'})
        app.query_one('#telemetry_filter', Input).value = 'damage'
        await pilot.pause()
        assert app.receiver_status == 'Receiver stopped'
        assert table.row_count == 8
        assert all('unavailable' in str(table.get_row_at(i)[4]) for i in range(8))
    app.backend.close()


@pytest.mark.asyncio
async def test_clear_survives_rotated_tail_and_expand_uses_full_screen(model):
    from workbench_reminal_ui.widgets import LogViewer
    app = TerminalWorkbench(model)
    async with app.run_test(size=(80, 24)) as pilot:
        pane = app.query_one('#operation-log', LogPane)
        def publish(text):
            with app.backend.controller.output.lock:
                app.backend.controller.output.text = text
            pane.update_text(text)
        publish('old prefix\nretained boundary')
        pane.query_one('#operation-log-clear', Button).press()
        await pilot.pause()
        app.update_state()
        publish('old prefix\nretained boundary\nnew entry')
        assert pane.display_text.strip() == 'new entry'
        publish('old prefix\nretained boundary\nnew entry\nnext entry')
        publish('retained boundary\nnew entry\nnext entry')
        assert 'retained boundary' not in pane.display_text
        assert 'next entry' in pane.display_text
        first = pane.display_text
        pane.redraw()
        assert pane.display_text == first
        pane.query_one('#operation-log-expand', Button).press()
        await pilot.pause()
        assert isinstance(app.screen, LogViewer)
        assert app.screen.query_one('#expanded-log-text', TextArea).region.height >= 8
        await pilot.press('escape')
        await pilot.pause()
        assert not app.screen.is_modal
    app.backend.close()


@pytest.mark.asyncio
async def test_decoded_freeze_csv_and_numeric_history_gaps(model, tmp_path):
    import time
    import csv
    app = TerminalWorkbench(model)
    async with app.run_test(size=(130, 55)) as pilot:
        app.telemetry_schema = {'attack': [{'index': 0, 'label': 'Damage'}]}
        app.receiver_available = True
        app.telemetry_received = time.monotonic()
        app.telemetry_data = {'objects': [{'object_id': '0x1', 'group': 2, 'age_ms': 0, 'stale': False,
                                          'values': [{'display': '12', 'raw': '0xc'}]}]}
        app.selected_telemetry_field = ('0x1', 2, 0)
        app.record_field_sample()
        assert app.field_samples[-1][1] == 12
        app.query_one('#telemetry_freeze', Checkbox).value = True
        await pilot.pause()
        app.telemetry_data['objects'][0]['values'][0]['display'] = '24'
        app.update_telemetry()
        assert app.telemetry_rows[0][3] == '12'
        app.query_one('#telemetry_export_path', Input).value = str(tmp_path / 'observations.csv')
        app.query_one('#telemetry-export', Button).press()
        await pilot.pause()
        with (tmp_path / 'observations.csv').open() as file:
            rows = list(csv.reader(file))
        assert rows[1][3] == '12'
        assert rows[1][-1] == '0xc'
        app.query_one('#telemetry_freeze', Checkbox).value = False
        await pilot.pause()
        app.receiver_available = False
        app.record_field_sample()
        assert app.field_samples[-1][1] is None
        app.update_telemetry()
        assert app.telemetry_rows[0][3] == '24'
    app.backend.close()


def test_schema_projection_covers_all_groups_and_unavailable_fields():
    from workbench_reminal_ui.telemetry import observation_rows
    field = {'index': 0, 'name': 'value', 'label': 'Value', 'kind': 'Float', 'source': 'native'}
    schema = {key: [field] for key in ['object', 'attack', 'input', 'policy', 'feature']}
    schema['features'] = [{'label': f'Tool {i}'} for i in range(18)]
    rows = observation_rows(schema, {}, 0, True, reference=True, available_only=True)
    assert {r['group'] for r in rows} == set(range(29))
    assert all(r['state'] == 'schema' and r['value'] is None for r in rows)
    data = {'objects': [{'object_id': '42', 'group': 0, 'age_ms': 10, 'stale': False, 'values': [None]}]}
    rows = observation_rows(schema, data, 0, True)
    assert len(rows) == 1 and rows[0]['state'] == 'unavailable'
    assert not observation_rows(schema, data, 0, True, available_only=True)
    data['objects'][0]['values'][0] = {'display': '0', 'raw': '0x0'}
    assert observation_rows(schema, data, 0, True)[0]['value']['display'] == '0'
    assert observation_rows(schema, data, 1000, True)[0]['value'] is None
    assert not observation_rows(schema, data, 0, True, object_id='other')


@pytest.mark.asyncio
async def test_telemetry_selectors_reference_freeze_and_chart_controls(model):
    import time
    app = TerminalWorkbench(model)
    app.backend.polling = True
    async with app.run_test(size=(100, 35)) as pilot:
        app.telemetry_schema = {'object': [{'index': 0, 'name': 'damage', 'label': 'Damage', 'kind': 'Float', 'source': 'native'}]}
        app.telemetry_data = {'packets_per_second': 12, 'bytes_per_second': 2048, 'objects': [
            {'object_id': oid, 'group': 0, 'age_ms': 0, 'stale': False, 'values': [{'display': '12', 'raw': '0xc'}]}
            for oid in ['42', '43']]}
        app.receiver_available = True
        app.telemetry_received = time.monotonic()
        app.update_telemetry()
        app.query_one('#telemetry_object_select', Select).value = '42'
        await pilot.pause()
        assert {r[0] for r in app.telemetry_rows} == {'42'}
        app.query_one('#telemetry_graph', Select).value = '42|0|0'
        await pilot.pause()
        assert app.selected_telemetry_field == ('42', 0, 0)
        assert 'native' in app.query_one('#telemetry_details', TextArea).text
        app.query_one('#telemetry_schema_mode', Checkbox).value = True
        await pilot.pause()
        assert app.telemetry_rows[0][3] == '— (schema)'
        app.query_one('#telemetry_schema_mode', Checkbox).value = False
        app.query_one('#telemetry_freeze', Checkbox).value = True
        await pilot.pause()
        snapshot, received, available = app.telemetry_frozen
        app.telemetry_frozen = (snapshot, received - 2, available)
        app.update_telemetry()
        assert app.telemetry_rows[0][3] == 'Unknown / unavailable'
        app.telemetry_samples.append({'packets_per_second': 5})
        app.field_samples.append((time.monotonic(), 12))
        app.query_one('#telemetry-clear-charts', Button).press()
        await pilot.pause()
        assert not app.telemetry_samples and not app.field_samples
    app.backend.close()


def test_assistance_analysis_distinguishes_proposal_from_delivery():
    from workbench_reminal_ui.telemetry import assistance_summary
    def record(group, values):
        return {'object_id': '0x1', 'group': group, 'age_ms': 0, 'stale': False, 'values': values}
    def value(display, raw):
        return {'display': display, 'raw': raw}
    policy = [value('true', '0x1'), value('4', '0x4'), value('4', '0x4')]
    detail = [value('true', '0x1'), value('false', '0x0'), value('16', '0x10')]
    schema = {'features': [{'label': 'Test tool', 'description': 'Input-only assistance', 'owner': 4,
                            'safety': None, 'configured_index': 20}], 'feature_group_start': 11}
    data = {'objects': [record(10, policy), record(11, detail)]}
    summary, rows = assistance_summary(schema, data, '0x1', 0, True)
    assert rows[0][1] == 'Enabled preference'
    assert rows[0][2] == 'Selected proposal (not delivery)'
    assert 'Required hold not pressed' in rows[0][5]
    assert 'do not confirm game execution' in summary
    data['objects'][0]['values'] += [None] * 8 + [value('123', '0x7b'), value('-1', '0xffffffffffffffff'), value('0', '0x0')]
    summary, _ = assistance_summary(schema, data, '0x1', 0, True)
    assert 'Policy native frame: 123' in summary
    assert 'Proposed stick X (quantized; not delivery): -1' in summary
    _, stale_rows = assistance_summary(schema, data, '0x1', 1000, True)
    assert stale_rows[0][2] == 'Unknown / stale'
    assert stale_rows[0][1] == 'Unknown'


def test_feature_specific_proposals_override_shared_owner_masks():
    from workbench_reminal_ui.telemetry import assistance_summary
    def value(display, raw='0x1'):
        return {'display': display, 'raw': raw}
    def record(group, values):
        return {'object_id': '0x1', 'group': group, 'age_ms': 0, 'stale': False, 'values': values}
    features = [{'label': name, 'description': 'Input only', 'owner': 4,
                 'safety': None, 'configured_index': 16 + i} for i, name in enumerate(['First', 'Second'])]
    schema = {'features': features, 'feature_group_start': 11}
    data = {'objects': [record(10, [value('true'), value('4', '0x4'), value('4', '0x4')]),
                        record(11, [value('true'), None, None, value('true'), value('true')]),
                        record(12, [value('true'), None, None, value('false', '0x0'), value('false', '0x0')])]}
    _, rows = assistance_summary(schema, data, '0x1', 0, True)
    assert rows[0][2] == 'Selected proposal (not delivery)'
    assert rows[1][2] == 'No current proposal'
    data['objects'] = data['objects'][:1]
    _, rows = assistance_summary(schema, data, '0x1', 0, True)
    assert all(row[2] == 'Unknown / stale' for row in rows)


def test_assistance_missing_fields_and_unknown_blockers_are_not_false():
    from workbench_reminal_ui.telemetry import assistance_summary, observation_rows
    def record(group, values):
        return {'object_id': '0x1', 'group': group, 'age_ms': 0, 'stale': False, 'values': values}
    def value(display, raw):
        return {'display': display, 'raw': raw}
    schema = {'features': [{'label': 'Tool', 'description': 'Input only', 'owner': 4,
                            'safety': None, 'configured_index': 16}], 'feature_group_start': 11}
    policy = [value('true', '0x1'), value('4', 'malformed'), value('4', '0x4')] + [None] * 13 + [value('true', '0x1')]
    detail = [None, value('true', '0x1'), value('32', '0x20')]
    data = {'objects': [record(10, policy), record(11, detail), record(9, [None] * 14)]}
    summary, rows = assistance_summary(schema, data, '0x1', 0, True)
    assert rows[0][1] == 'Enabled preference'
    assert rows[0][2] == 'Proposed; selection unknown'
    assert 'Unknown constraint bits: 0x20' in rows[0][5]
    assert 'Final mapped buttons: Unknown / unavailable' in summary
    assert 'Final mapped left stick: Unknown / unavailable, Unknown / unavailable' in summary
    detail[2] = value('invalid', 'invalid')
    _, rows = assistance_summary(schema, data, '0x1', 0, True)
    assert 'Constraint evidence unavailable' in rows[0][5]
    data['objects'][0].pop('age_ms')
    _, rows = assistance_summary(schema, data, '0x1', 0, True)
    assert rows[0][1] == 'Unknown'
    fields = {'policy': [{'index': 0, 'name': 'valid'}]}
    assert observation_rows(fields, {'objects': [data['objects'][0]]}, 0, True)[0]['state'] == 'unavailable'


@pytest.mark.asyncio
async def test_receiver_restart_clears_old_schema_and_frozen_observations(model):
    import time
    from textual.widgets import Static
    app = TerminalWorkbench(model)
    app.polling = True
    async with app.run_test(size=(130, 55)) as pilot:
        await pilot.pause()
        app.telemetry_schema = {'object': [{'index': 0, 'label': 'Old schema'}]}
        app.telemetry_data = {'session': 'old', 'packets_per_second': 42, 'bytes_per_second': 1024,
                              'gaps': '7', 'objects': []}
        app.telemetry_session = 'old'
        app.telemetry_received = time.monotonic() - 2
        app.receiver_available = False
        app.update_telemetry()
        assert 'Packets/s —' in str(app.query_one('#telemetry_metrics', Static).content)
        app.telemetry_frozen = (app.telemetry_data, time.monotonic(), True)
        app.selected_telemetry_field = ('old', 0, 0)
        app.consume_result('telemetry-start', {}, {'ready': False, 'status': 'Starting'})
        assert app.telemetry_schema == {}
        assert app.telemetry_data == {}
        assert app.telemetry_received is None
        assert app.telemetry_session is None
        assert app.telemetry_frozen is None
        assert app.selected_telemetry_field is None
        app.telemetry_session = 'old'
        app.telemetry_frozen = ({'session': 'old'}, time.monotonic(), True)
        app.telemetry_previous['old'] = '0x1'
        app.field_samples.append((time.monotonic(), 42))
        app.accept_telemetry({'session': 'new', 'objects': []})
        assert app.telemetry_session == 'new'
        assert app.telemetry_frozen is None
        assert not app.telemetry_previous and not app.field_samples
        assert list(app.telemetry_samples) == [{'session': 'new', 'objects': []}]
    app.backend.close()


@pytest.mark.asyncio
async def test_compact_dashboard_preserves_safe_actions_and_navigation(model):
    app = TerminalWorkbench(model)
    async with app.run_test(size=(120, 45)) as pilot:
        from textual.widgets import Static
        app.query_one('#menu', TabbedContent).active = 'deploy'
        await pilot.pause()
        assert len(app.query('#mascot')) == 0
        assert 'Build + upload…' in str(app.query_one('#ship', Button).label)
        assert 'Build only…' in str(app.query_one('#build', Button).label)
        assert app.query_one('#ship', Button).region.height == 1
        assert app.query_one('#operation-log', LogPane).region.height == 8
        assert len(app.query('#telemetry-pages TabPane')) == 4
        assert len(app.query('#stream-pages TabPane')) == 3
        assert not app.query_one('#ship', Button).has_class('-warning')
        assert not app.query_one('#verify', Button).has_class('-success')
        assert not app.query_one('#telemetry-start', Button).has_class('-primary')
        assert 'KIRBY ASSIST' in app.query_one('#welcome-text', Static).content
        app.query_one('#menu', TabbedContent).active = 'monitor'
        app.query_one('#monitor-menu', TabbedContent).active = 'telemetry'
        await pilot.resize_terminal(80, 24)
        await pilot.pause()
        app.action_toggle_output()
        await pilot.pause()
        for page in ['observations', 'assistance', 'charts', 'wire-reference']:
            app.query_one('#telemetry-pages', TabbedContent).active = page
            await pilot.pause()
            assert app.query_one('#telemetry-pages', TabbedContent).region.width <= 80
        app.query_one('#monitor-menu', TabbedContent).active = 'streams'
        for page in ['live-stream', 'raw-telemetry-stream', 'raw-diagnostic-stream']:
            app.query_one('#stream-pages', TabbedContent).active = page
            await pilot.pause()
            assert app.query_one('#stream-pages', TabbedContent).region.width <= 80
    app.backend.close()


def test_connection_states_distinguish_channels_capture_and_stale_evidence():
    from workbench_reminal_ui.connections import connection_summary, telemetry_channel
    lan = {'host': '192.168.1.2', 'port': 4242, 'connected': False}
    live = {'receiving': True, 'dropped': 3}
    data = {'status': 'streaming', 'session': 'old', 'objects': []}
    summary = connection_summary(lan, live, True, 'Ready', '192.168.1.2:4244', data, 1000, True)
    assert 'Unified Kirby telemetry · Switch UDP 4244' in summary
    assert 'Event capture: Paused / inactive' in summary
    assert 'Stale / retained observations' in summary
    assert 'FROZEN snapshot' in summary
    assert 'Fresh observations' not in summary
    assert 'unknown' in telemetry_channel('192.168.1.2:4243')
    assert 'unknown' in telemetry_channel(None)


def test_archive_source_is_recorded_endpoint_not_filename_or_live_state():
    from workbench_reminal_ui.connections import archive_summary
    summary = archive_summary('{"source":"192.168.1.2:4244","received_unix_us":123,"decoded":{}}\npartial')
    assert '192.168.1.2:4244' in summary
    assert '123' in summary
    assert 'ARCHIVE' in summary and 'Not a live connection indicator' in summary
    assert 'Training' not in summary
    event = archive_summary('{"source":"192.168.1.2:4242","received_at":"old","entries":[]}')
    assert '4242' in event and 'old' in event
    assert 'unavailable' in archive_summary('unstructured text')


@pytest.mark.asyncio
async def test_connection_summary_uses_confirmed_subscription_and_log_thaw(model):
    from textual.widgets import Static
    app = TerminalWorkbench(model)
    app.polling = True
    async with app.run_test(size=(90, 45)) as pilot:
        app.query_one('#telemetry_endpoint', Input).value = '192.168.1.8:4244'
        app.update_connection_summary()
        assert 'none confirmed' in str(app.query_one('#home-connections', Static).content)
        app.consume_result('telemetry-connect', {'endpoint': '192.168.1.8:4244'}, {})
        app.query_one('#telemetry_endpoint', Input).value = '192.168.1.9:4243'
        app.update_connection_summary()
        summary = str(app.query_one('#monitor-connections', Static).content)
        assert '192.168.1.8:4244' in summary and '192.168.1.9' not in summary
        assert 'Continuous diagnostic' in summary
        pane = app.query_one('#operation-log', LogPane)
        pane.update_text('old')
        app.query_one('#operation-log-freeze', Checkbox).value = True
        await pilot.pause()
        pane.update_text('old\nnew during freeze')
        assert pane.display_text == 'old'
        app.query_one('#operation-log-freeze', Checkbox).value = False
        await pilot.pause()
        assert pane.display_text == 'old\nnew during freeze'
        assert app.screen.has_class('compact')
    app.backend.close()


@pytest.mark.asyncio
async def test_four_workflows_relocate_controls_once_and_keep_keyboard_access(model):
    app = TerminalWorkbench(model)
    app.polling = True
    async with app.run_test(size=(110, 45)) as pilot:
        menu = app.query_one('#menu', TabbedContent)
        assert [pane.id for pane in menu.query(TabPane) if pane.parent.parent == menu] == [
            'overview', 'monitor', 'sequences', 'deploy']
        groups = {
            ('monitor', 'settings'): ['lan_host', 'lan_port', 'lan_token', 'lan-connect', 'lan-disconnect',
                                      'telemetry_endpoint', 'telemetry-start', 'telemetry-stop', 'telemetry-connect'],
            ('monitor', 'streams'): ['lan-receive-logs', 'lan-pause-logs', 'live-log', 'telemetry-log', 'diagnostic-log'],
            ('sequences', 'fighter-editor'): ['editor_endpoint', 'editor_file', 'editor-load', 'editor_fighter',
                                             'editor-fighter', 'editor-preview', 'editor-commit', 'editor-discard', 'editor_text', 'editor_diff'],
            ('sequences', 'lan-editor'): ['connections-open', 'lan-load', 'lan-preview', 'lan-save', 'lan_status', 'lan_text', 'lan_diff'],
            ('sequences', 'transfer'): ['source', 'source_file', 'destination', 'destination_file', 'fighter', 'validate', 'preview', 'commit'],
            ('sequences', 'advanced'): ['breakdown_endpoint', 'breakdown_file', 'breakdown_destination',
                                       'breakdown-preview', 'breakdown-commit', 'helper', 'arguments', 'helper-help', 'helper-run'],
            ('deploy', 'release-pipeline'): ['version', 'bump', 'target', 'ship', 'build', 'upload', 'verify'],
            ('deploy', 'ftp-settings'): ['silent_host', 'silent_port', 'diagnostic_host', 'diagnostic_port', 'cargo_home', 'settings-save'],
            ('deploy', 'activity'): ['activity-chart', 'history_filter', 'history_table', 'current-log', 'history_details'],
        }
        for (section, page), controls in groups.items():
            for control in controls:
                assert len(app.query('#' + control)) == 1
                widget = app.query_one('#' + control)
                ancestors = {ancestor.id for ancestor in widget.ancestors_with_self}
                assert {section, page} <= ancestors, control
        assert app.query_one('#split', Collapsible).collapsed
        assert app.query_one('#helpers', Collapsible).collapsed
        for key, section in [('ctrl+2', 'monitor'), ('ctrl+3', 'sequences'), ('ctrl+4', 'deploy'), ('ctrl+1', 'overview')]:
            await pilot.press(key)
            await pilot.pause()
            assert menu.active == section
            assert app.focused == app.query_one('#menu > ContentTabs')
        for button, section in [('home-monitor', 'monitor'), ('home-edit', 'sequences'), ('home-build', 'deploy')]:
            app.action_section('overview')
            app.query_one('#' + button, Button).press()
            await pilot.pause()
            assert menu.active == section
        app.action_section('sequences')
        app.query_one('#sequence-menu', TabbedContent).active = 'lan-editor'
        app.query_one('#connections-open', Button).press()
        await pilot.pause()
        assert menu.active == 'monitor'
        assert app.query_one('#monitor-menu', TabbedContent).active == 'settings'
    app.backend.close()


@pytest.mark.asyncio
async def test_preview_shortcut_tracks_relocated_editor_and_advanced_split(model):
    app = TerminalWorkbench(model)
    app.execute = Mock()
    app.polling = True
    async with app.run_test(size=(100, 40)) as pilot:
        app.action_section('sequences')
        editor = app.query_one('#sequence-menu', TabbedContent)
        for page, kind, action in [('transfer', 'run', 'preview'), ('lan-editor', 'lan', 'preview')]:
            editor.active = page
            await pilot.press('ctrl+s')
            await pilot.pause()
            assert app.execute.call_args.args[0] == kind
            payload = app.execute.call_args.args[1]
            assert payload.get('action', payload.get('operation')) == action
        editor.active = 'advanced'
        app.execute.reset_mock()
        await pilot.press('ctrl+s')
        await pilot.pause()
        app.execute.assert_not_called()
        app.query_one('#split', Collapsible).collapsed = False
        await pilot.press('ctrl+s')
        await pilot.pause()
        assert app.execute.call_args.args[1]['action'] == 'breakdown-preview'
        app.action_section('overview')
        app.execute.reset_mock()
        await pilot.press('ctrl+s')
        await pilot.pause()
        app.execute.assert_not_called()
    app.backend.close()


@pytest.mark.asyncio
async def test_home_refresh_is_live_evidence_not_last_operation_or_archive(model):
    import time
    app = TerminalWorkbench(model)
    app.polling = True
    app.backend.streams = Mock(return_value={'telemetry': '', 'diagnostic': '', 'live': ''})
    async with app.run_test(size=(110, 45)) as pilot:
        state = app.backend.controller.snapshot()
        state['status'] = 'Complete: old build'
        state['shipped'] = {'silent': {'details': {'version': '1.2.3'}, 'time': 'yesterday'}}
        state['lan_editor'] = {**state['lan_editor'], 'connected': False}
        app.backend.controller.snapshot = Mock(return_value=state)
        app.backend.live.snapshot = Mock(return_value={'receiving': True, 'dropped': 2, 'error': ''})
        app.telemetry_endpoint = '192.168.1.2:4244'
        app.telemetry_data = {'status': 'streaming', 'session': 'retained', 'objects': []}
        app.receiver_available = True
        app.telemetry_received = time.monotonic() - 2
        app.update_state()
        home = str(app.query_one('#overview-state', Static).content)
        summary = str(app.query_one('#home-connections', Static).content)
        assert 'Idle · no active operation' in home
        assert 'historical receipt, not current device status' in home
        assert 'yesterday' in home
        assert 'Stale / retained observations' in summary
        assert 'Event capture: Paused / inactive' in summary
        assert 'paused / inactive' in str(app.query_one('#live_log_status', Static).content)
        app.running_operation = True
        app.update_state()
        assert 'Current work: Running' in str(app.query_one('#overview-state', Static).content)
        app.running_operation = False
        app.polling = False
        app.backend.telemetry.snapshot = Mock(return_value={'ready': True, 'status': 'Ready'})
        app.backend.telemetry_request = Mock(side_effect=[{'object': []}, {'status': 'streaming', 'session': 'new', 'objects': []}])
        app.refresh_backend()
        await app.workers.wait_for_complete()
        assert 'Fresh observations' in str(app.query_one('#home-connections', Static).content)
        app.backend.telemetry.snapshot = Mock(side_effect=RuntimeError('refresh failed'))
        app.refresh_backend()
        await app.workers.wait_for_complete()
        assert 'Inactive / unavailable' in str(app.query_one('#home-connections', Static).content)
        assert 'refresh failed' in str(app.query_one('#home-connections', Static).content)
        app.backend.telemetry.snapshot.side_effect = None
    app.backend.close()


@pytest.mark.asyncio
async def test_compact_relocated_forms_and_advanced_controls_remain_focusable(model):
    app = TerminalWorkbench(model)
    app.polling = True
    async with app.run_test(size=(110, 45)) as pilot:
        app.action_toggle_output()
        for width in (80, 50):
            await pilot.resize_terminal(width, 28)
            await pilot.pause()
            for section, submenu, page, control in [
                ('monitor', 'monitor-menu', 'settings', 'telemetry_endpoint'),
                ('sequences', 'sequence-menu', 'lan-editor', 'lan-save'),
                ('sequences', 'sequence-menu', 'advanced', 'helper-run'),
                ('deploy', 'release-menu', 'ftp-settings', 'diagnostic_host'),
                ('deploy', 'release-menu', 'release-pipeline', 'upload'),
            ]:
                app.action_section(section)
                app.query_one('#' + submenu, TabbedContent).active = page
                if page == 'advanced':
                    app.query_one('#helpers', Collapsible).collapsed = False
                await pilot.pause()
                widget = app.query_one('#' + control)
                widget.focus()
                widget.scroll_visible(animate=False)
                await pilot.pause()
                assert app.focused == widget
                assert widget.region.width > 0
                assert widget.region.right <= width
                assert widget.region.y >= 0 and widget.region.bottom <= app.size.height
            app.action_section('overview')
            await pilot.pause()
            app.query_one('#outcome-cards').scroll_visible(animate=False)
            await pilot.pause()
            assert app.query_one('#outcome-cards').region.height == 8
        await pilot.resize_terminal(110, 45)
        await pilot.pause()
        assert not app.screen.has_class('compact')
    app.backend.close()
