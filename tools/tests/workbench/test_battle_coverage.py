import pytest

from battle_coverage import audit, read_parts
from workbench_battle import deferred_status_work, RESERVE_QUERIES


def sample(update, tick, frame, *, changing=False, buttons=0, previous=None, status=39):
    fighter = dict(id=17, kind=6, motion='jab', status=status, rate=1, stopped=False,
                   frame=frame, combat_state_available=True)
    def query(number, name, value):
        return dict(object=17, update=str(update), source='native', query=number, name=name, value=value)
    queries = [query(56, 'status_changing', changing), query(228, 'motion_looped', False),
               query(227, 'previous_motion_frame', frame - 1 if previous is None else previous)]
    if changing:
        queries.append(query(57, 'next_status_kind', 39))
    else:
        queries.extend(query(q, 'work', 0) for q in (*RESERVE_QUERIES, *range(399, 403)))
    packet = dict(index=0, provenance='local_mapper_packet', sample_association='same_counter',
                  physical={'buttons': hex(buttons)}, mapped={'buttons': '0x0'}, global_counter=tick)
    row = dict(update=str(update), global_counter=tick, counter_source='raw', fighters=[fighter],
               queries=queries, controllers=[packet])
    row['deferred_status_work'] = deferred_status_work(row)
    return row


def part(*rows, finish='Interrupted'):
    header = dict(generation='3', stage=7, finish=finish, recording_sha256='test', byte_length=100,
                  first_update=rows[0]['update'], last_update=rows[-1]['update'],
                  full_drops=0, omitted_callbacks=0, omitted_queries=0, omitted_controllers=0,
                  omitted_unavailable_queries=0, missing_fighters=0, gaps=0)
    return 'test', dict(summary=header, records=rows)


def test_transition_crosses_part_and_waits_for_stable_work():
    a = part(sample(1, 8, 2, changing=True), finish='Continued')
    b = part(sample(2, 8, 2, changing=True), sample(3, 9, 3))
    result = audit([a, b])
    assert [event['settled_update'] for event in result['transitions']] == [3, 3]
    assert result['finish'] == 'Interrupted'
    assert result['step_test'] is None


@pytest.mark.parametrize('failure', ['wrong_status', 'missing_jab', 'wrong_object', 'stale', 'gap', 'no_clock'])
def test_unresolved_transition_never_repaired_with_unrelated_data(failure):
    row = sample(2, 10, 4)
    if failure == 'wrong_status':
        row['fighters'][0]['status'] = 0
    elif failure == 'missing_jab':
        row['queries'].pop()
    elif failure == 'wrong_object':
        row['fighters'][0]['id'] = 22
    elif failure == 'stale':
        row['queries'][-1]['update'] = '1'
    elif failure == 'gap':
        row = sample(3, 11, 5)
    else:
        row['global_counter'] = None
    result = audit([part(sample(1, 9, 3, changing=True), row)])
    assert result['transitions'][0]['result'] != 'settled'


def test_same_counter_crouch_exit_does_not_backfill_transient_work():
    wait = sample(1, 730, 29, changing=True, status=18)
    exit_pose = sample(2, 730, 0, changing=True, status=21)
    exit_pose['fighters'][0]['previous_status'] = 18
    for row in (wait, exit_pose):
        row['queries'][-1]['value'] = row['fighters'][0]['status']
        row['deferred_status_work'] = deferred_status_work(row)
    result = audit([part(wait, exit_pose, sample(3, 731, 0, status=21))])
    first, second = result['transitions']
    assert first['result'] == 'superseded_same_counter' and first['superseded_by'] == 21
    assert second['result'] == 'settled'
    assert result['totals']['unresolved_transitions'] == 1
    assert 'unresolved_transitions' in result['continuity_blockers']


def test_match_quality_and_stock_loss_span_a_clean_seam_only():
    a = part(sample(1, 0, 2), finish='Continued')
    b = part(sample(2, 1, 3), finish='Ended')
    a[1]['records'][0]['fighters'][0]['stocks'] = '3'
    b[1]['records'][0]['fighters'][0]['stocks'] = '1'
    b[1]['summary']['quality'] = {'exit_counter': 1}
    b[1]['summary']['omitted_unavailable_queries'] = 3
    result = audit([a, b])
    assert result['quality_report']['critical_failures'] == {}
    assert result['quality_report']['optional_failures'] == {'omitted_unavailable_queries': 3}
    assert result['stock_losses'][0]['lost'] == '2' and result['stock_losses'][0]['attacker'] is None
    b[1]['records'][0]['update'] = '3'
    assert not audit([a, b])['stock_losses']


def test_generation_failure_counts_are_not_summed_across_parts():
    parts = [part(sample(i + 1, i, i + 2), finish='Continued' if i < 2 else 'Ended') for i in range(3)]
    for (_, data), count in zip(parts, (2, 2, 3)):
        data['summary']['quality_report'] = {'critical_failures': {'snapshot_rejected': count}}
    assert audit(parts)['quality_report']['critical_failures']['snapshot_rejected'] == 3


def test_unknown_target_is_not_a_deferral():
    row = sample(1, 5, 4, changing=True)
    row['queries'][-1]['value'] = -1
    assert deferred_status_work(row) == []


def test_paused_pose_before_motion_is_not_a_step_witness():
    rows = [sample(1, 0, 2), sample(2, 0, 3, buttons=1024), sample(3, 1, 3)]
    result = audit([part(*rows)], expected_steps=1)
    assert result['same_counter_advances'][0]['after'] == 3
    assert result['inconclusive_counters'] == [1]
    assert not result['step_test']['verified']


def test_distinguish_loop_variable_speed_and_unobserved_mapper():
    rows = [sample(1, 0, 4), sample(2, 1, 4.25, previous=4),
            sample(3, 2, 0, previous=4.25), sample(4, 3, 1)]
    rows[2]['queries'][1]['value'] = True
    rows[-1]['controllers'] = []
    result = audit([part(*rows)])
    assert result['totals']['motion_variable'] == result['totals']['motion_loop'] == 1
    assert result['missing_mapper_counters'] == {0: [3]}
    assert result['inconclusive_counters'] == [3]


@pytest.mark.parametrize('fault', [None, 'counter_gap', 'missed_step', 'stale_motion', 'wrong_input',
                                  'missing_update', 'orphan', 'missing_mapped'])
def test_controlled_steps_allow_late_pose_across_seam_and_counter_wrap(fault):
    a = part(sample(1, 0xffffffff, 4), sample(2, 0xffffffff, 4, buttons=1024), finish='Continued')
    late = sample(4, 0, 5)
    if fault == 'stale_motion':
        late['queries'][2]['value'] = 2
    elif fault == 'wrong_input':
        a[1]['records'][1]['controllers'][0]['physical']['buttons'] = '0x20'
    elif fault == 'orphan':
        late['controllers'][0]['global_counter'] = 7
    elif fault == 'missing_mapped':
        late['controllers'][0]['mapped'] = None
    b = part(sample(3, 0, 4, buttons=1024), late, sample(5, 0, 5, buttons=1024),
             sample(7 if fault == 'missing_update' else 6, 2 if fault == 'counter_gap' else 1, 6))
    result = audit([a, b], expected_steps=3 if fault == 'missed_step' else 2)
    assert result['step_test']['verified'] is (fault is None)
    if fault is None:
        assert result['totals']['motion_unit'] == 2
        assert result['longest_motion_window']['steps'] == 2


def test_missing_part_and_unrelated_recordings_are_rejected(tmp_path):
    path = tmp_path / 'battle_match-3_stage-7_part-0002_ended.bin'
    path.touch()
    with pytest.raises(ValueError, match='contiguous'):
        list(read_parts([path]))
    with pytest.raises(ValueError, match='unrelated'):
        audit([part(sample(1, 1, 2)), part(sample(2, 2, 3))])


@pytest.mark.parametrize('exit_tick, expected', [(None, False), (9, False), (1, True)])
def test_boundary_check_keeps_pre_sample_packets_separate(exit_tick, expected):
    first = sample(1, 0, 3)
    first['time_us'] = 1700
    first['controllers'][0].update(before_first_sample=True, time_us='0', mapped_time_us='200')
    name, data = part(first, sample(2, 1, 4))
    data['summary']['quality'] = {'exit_counter': exit_tick}
    result = audit([(name, data)])
    assert (not result['continuity_blockers']) is expected
    assert result['boundaries']['opening_reports'][0]['mapped_lead_us'] == 1500
    assert result['missing_mapper_counters'] == {0: []}
