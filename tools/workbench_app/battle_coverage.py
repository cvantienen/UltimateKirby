"""Audit a streamed .bin or legacy battle_*_part-*.bin files, optionally gzip-compressed.

--gzip writes a byte-preserving copy of one audited input; gunzip restores its archive ID.
"""
import argparse
from collections import Counter, defaultdict
import csv
import gzip
import json
import shutil
from pathlib import Path
import re

from workbench_battle import (CRITICAL_COUNTERS, decode, MAX_ARCHIVE_PARTS, MAX_BYTES, MAX_MATCH_BYTES, read_match,
                              RESERVE_QUERIES, SET_MAGIC)

# Pinned FIGHTER_STATUS_KIND values and the work groups in fields.rs.
STATUS_WORK = {
    0x1b: (*range(384, 389), 182, 183, 184, *range(668, 674)),  # guard on
    0x1d: (389,),  # guard off
    0x1e: (*range(380, 384), *range(178, 182), *range(665, 668)),  # guard damage
    **dict.fromkeys((0x1f, 0x20, 0x21), range(409, 413)),  # grounded dodge
    0x22: range(413, 417), 0x23: range(417, 421),  # air dodge / slide
    0x27: range(399, 403), 0x36: range(403, 406),  # jab / aerial
    **dict.fromkeys((0x2e, 0x31, 0x34), range(406, 409)),  # smash hold
    0x49: range(390, 399), 0x77: (421, 422),  # damage fly / cliff wait
}
WORK_IDS = set(RESERVE_QUERIES).union(*STATUS_WORK.values())


def complete_work(fighter, fields):
    return (fields.get('status_changing') is False
            and all(key in fields for key in RESERVE_QUERIES)
            and all(key in fields for key in STATUS_WORK.get(fighter['status'], ())))


def compress_archive(source, destination):
    with source.open('rb') as stream, destination.open('xb') as output:
        try:
            with gzip.GzipFile(filename='', mode='wb', fileobj=output, mtime=0, compresslevel=6) as archive:
                shutil.copyfileobj(stream, archive, 1024 * 1024)
        except OSError:
            destination.unlink(missing_ok=True)
            raise


def _open_part(path):
    return gzip.open(path, 'rb') if path.suffix == '.gz' else path.open('rb')


def read_parts(paths):
    paths = list(map(Path, paths))
    if len(paths) == 1:
        path = paths[0]
        with _open_part(path) as stream:
            if stream.read(8) == SET_MAGIC:
                for number, raw, data in read_match(stream):
                    if number > MAX_ARCHIVE_PARTS or stream.tell() > MAX_MATCH_BYTES:
                        raise ValueError('Streamed match exceeds archive limits')
                    yield f'{path.name}#part-{number:04d}', data
                    del raw, data
                return
    parts = {}
    for path in paths:
        match = re.search(r'_match-(\d+)_stage-(-?\d+)_part-(\d+)_', path.name)
        if not match or (path.suffix != '.gz' and path.stat().st_size > MAX_BYTES):
            raise ValueError(f'Invalid battle part: {path}')
        generation, stage, part = map(int, match.groups())
        if part in parts:
            raise ValueError(f'Duplicate part {part}')
        parts[part] = path, generation, stage
    if not parts or sorted(parts) != list(range(1, len(parts) + 1)):
        raise ValueError('Expected contiguous parts beginning with part 1')
    for number in sorted(parts):
        path, generation, stage = parts[number]
        with _open_part(path) as stream:
            data = decode(stream.read(MAX_BYTES + 1))
        summary = data['summary']
        if (int(summary['generation']), summary['stage']) != (generation, stage):
            raise ValueError(f'Filename disagrees with header: {path}')
        yield path.name, data


def native_fields(row):
    fields = defaultdict(dict)
    for q in row['queries']:
        if q['source'] != 'native' or q['update'] != row['update']:
            continue
        if q['query'] in WORK_IDS:
            fields[q['object']][q['query']] = q['value']
        elif q['name'] in ('status_changing', 'previous_motion_frame', 'motion_looped'):
            fields[q['object']][q['name']] = q['value']
    return fields


def motion_step(a, b):
    """A direct native predecessor corroborates progression, even at a non-unit rate."""
    if (not a or a['status'] != b['status'] or a['motion'] != b['motion']
            or a['stopped'] or b['stopped'] or b['previous_motion_frame'] != a['frame']):
        return None
    if b['motion_looped']:
        return 'loop' if b['frame'] < a['frame'] else None
    if b['frame'] <= a['frame']:
        return None
    if a['rate'] == b['rate'] == 1 and b['frame'] == a['frame'] + 1:
        return 'unit'
    return 'variable'


def audit(parts, controller_indices=(0,), expected_steps=None, timeline=None):
    """Stream decoded parts, retaining only adjacent observations and per-part totals."""
    if not controller_indices or any(i not in range(8) for i in controller_indices):
        raise ValueError('Specify expected mapper indices in 0..7')
    counts = Counter(dict.fromkeys((
        'missing_updates', 'skipped_counters', 'counter_resets', 'unavailable',
        'unmatched_or_incomplete_packets', 'unknown_status_phase', 'incomplete_stable_work',
        'unresolved_transitions', 'motion_unit', 'motion_variable', 'motion_loop',
    ), 0))
    reports, transitions, opening = [], [], []
    critical, optional = Counter(), Counter()
    stock_losses = []
    prior_stocks = {}
    first_counter = None
    missing = {i: [] for i in controller_indices}
    update = 0
    identity = finish = tick = None
    pending = []
    poses, prior, packets = {}, {}, Counter()
    first_update = last_update = None
    if timeline:
        timeline.writerow(['counter', 'first_update', 'last_update',
                           *(f'mapper_{i}_reports' for i in missing),
                           'motion_evidence', 'object', 'kind', 'previous_frame', 'frame', 'evidence_update'])
    witness = edge = None
    steps, split = [], []
    pressed_poses = {}
    held = None
    eligible = False
    streak, longest, start = 0, 0, None
    window = None
    inconclusive = []

    def finalize_tick():
        nonlocal streak, longest, window, start
        if timeline:
            evidence = witness or dict(mode='initial' if first_update == 1 else 'inconclusive')
            timeline.writerow([tick, first_update, last_update, *(packets[i] for i in missing),
                               *(evidence.get(k) for k in ('mode', 'object', 'kind', 'before', 'after', 'update'))])
        for index in missing:
            if index not in packets:
                missing[index].append(tick)
        if witness:
            if not streak:
                start = (tick - 1) & 0xffffffff
            streak += 1
            counts['motion_' + witness['mode']] += 1
            if streak > longest:
                longest = streak
                window = dict(first_counter=start, last_counter=tick, steps=streak)
        else:
            if eligible:
                inconclusive.append(tick)
            streak = 0

    for name, data in parts:
        header = data['summary']
        current = (header['generation'], header['stage'])
        if not data['records'] or (identity and (current != identity or finish != 'Continued')):
            raise ValueError(f'Empty or unrelated battle part: {name}')
        identity, finish = current, header['finish']
        for field in ('full_drops', 'omitted_callbacks', 'omitted_queries', 'omitted_controllers',
                      'omitted_unavailable_queries', 'missing_fighters', 'gaps'):
            counts[field] += int(header[field])
        report = header.get('quality_report', {})
        for key, value in report.get('critical_failures', {}).items():
            if key in CRITICAL_COUNTERS:
                critical[key] = max(critical[key], value)
            elif key not in ('starts_after_first_update', 'end_not_confirmed'):
                critical[key] += value
        optional.update(report.get('optional_failures', {}))
        for key in ('hit_observations', 'shield_observations', 'contact_conflicts',
                    'owner_change_observations', 'unresolved_projectile_owners', 'synchronized_input_observations',
                    'ground_contact_observations', 'recorder_metadata_observations'):
            counts[key] += header.get('coverage', {}).get(key, 0)
        reports.append(dict(file=name, sha256=header['recording_sha256'], first=int(header['first_update']),
                            last=int(header['last_update']), bytes=header['byte_length'], quality_report=report,
                            recorder_metadata=header.get('recorder_metadata')))
        stock_losses.extend(dict(file=name, **event) for event in data.get('events', ()) if event['type'] == 'stock')
        # A part boundary has no adjacent sample inside either decoder. Only compare
        # counts across a clean seam; elapsed clocks restart in each part.
        first = data['records'][0]
        clean = not any(critical_key in report.get('critical_failures', {}) for critical_key in
                        ('loss_details_incomplete', 'omitted_callbacks', 'gaps', 'full_drops')) and not any(
                            item['severity'] == 'critical' for item in report.get('loss_reasons', ()))
        if clean and int(first['update']) == update + 1:
            for fighter in first['fighters']:
                key = (fighter['id'], fighter.get('slot'), fighter['kind'])
                before = prior_stocks.get(key)
                if before is not None and 'stocks' in fighter and int(fighter['stocks']) < int(before):
                    stock_losses.append(dict(file=name, fighter=fighter['id'], type='stock', index=0,
                                             before=before, after=fighter['stocks'], from_update=str(update),
                                             to_update=first['update'], lost=str(int(before) - int(fighter['stocks'])),
                                             attacker=None))
        prior_stocks = {(f['id'], f.get('slot'), f['kind']): f['stocks']
                        for f in data['records'][-1]['fighters'] if clean and 'stocks' in f}
        for row in data['records']:
            number, counter = int(row['update']), row['global_counter']
            if update == 0:
                first_counter = counter
            if number <= update:
                raise ValueError(f'Overlapping updates at {name} update {number}')
            contiguous = number == update + 1
            counts['missing_updates'] += number - update - 1
            counts['observations'] += 1
            counts[row['counter_source']] += 1
            update = number
            delta = None if tick is None or counter is None else (counter - tick) & 0xffffffff
            if delta != 0:
                if tick is not None:
                    finalize_tick()
                first_update = number
                eligible = delta == 1
                prior = poses if eligible and contiguous else {}
                poses = {}
                witness = None
                packets.clear()
                counts['counter_groups'] += int(counter is not None)
                if delta is not None and delta > 1:
                    if delta >= 0x80000000:
                        counts['counter_resets'] += 1
                    else:
                        counts['skipped_counters'] += delta - 1
            if not contiguous or counter is None:
                poses, prior, witness, streak = {}, {}, None, 0

            last_update = number
            fields = native_fields(row)
            fighters = {(f['id'], f['kind']): f for f in row['fighters']}
            current_poses = {}
            for key, f in fighters.items():
                q = fields[f['id']]
                if not f['combat_state_available']:
                    continue
                if q.get('status_changing') is False:
                    if not complete_work(f, q):
                        counts['incomplete_stable_work'] += 1
                    if 'previous_motion_frame' in q and 'motion_looped' in q:
                        current_poses[key] = {**f, **q}
                elif not any(t['object'] == f['id'] for t in row['deferred_status_work']):
                    counts['unknown_status_phase'] += 1
            for event in pending[:]:
                key = event['object'], event['kind']
                q = fields[key[0]]
                if (not contiguous or key not in fighters or not fighters[key]['combat_state_available']
                        or delta not in (0, 1) or ((counter - event['counter']) & 0xffffffff) > 1):
                    event['result'] = 'discontinuity'
                elif q.get('status_changing') is True and any(
                        t['object'] == key[0] and t['next_status'] == event['next_status']
                        for t in row['deferred_status_work']):
                    continue
                elif (counter == event['counter'] and q.get('status_changing') is True
                      and fighters[key].get('previous_status') == event['next_status']
                      and fighters[key]['status'] != event['next_status']
                      and any(t['object'] == key[0] and t['next_status'] == fighters[key]['status']
                              for t in row['deferred_status_work'])):
                    # A second native transition can preempt the first before
                    # a stable poll. Never credit the later status's work to it.
                    event.update(result='superseded_same_counter', superseded_update=number,
                                 superseded_by=fighters[key]['status'])
                elif (fighters[key]['status'] == event['next_status']
                      and complete_work(fighters[key], q)):
                    event.update(result='settled', settled_update=number, settled_counter=counter)
                else:
                    event['result'] = 'missing_work_or_changed_target'
                pending.remove(event)
            for deferred in row['deferred_status_work']:
                kind = next(f['kind'] for f in fighters.values() if f['id'] == deferred['object'])
                event = dict(deferred, kind=kind, update=number, counter=counter, result='no_followup')
                pending.append(event)
                transitions.append(event)

            # Compare the same mapper phase across counters. Pausing can produce
            # a second, different mapper pose without incrementing the counter.
            # Preserve that evidence separately, and use the later pose next.
            if delta != 0:
                poses = current_poses
            tick = counter
            for packet in row['controllers']:
                if packet.get('provenance') != 'local_mapper_packet':
                    continue
                counts['mapper_packets'] += 1
                if packet.get('before_first_sample'):
                    opening.append(dict(index=packet['index'], raw_counter=packet['global_counter'],
                                        lead_us=int(row['time_us']) - int(packet['time_us']),
                                        mapped_lead_us=int(row['time_us']) - int(packet['mapped_time_us']),
                                        physical=packet['physical'], mapped=packet['mapped']))
                if (counter is None or packet.get('sample_association') != 'same_counter'
                        or packet.get('global_counter') != counter or not packet['physical'] or not packet['mapped']):
                    counts['unmatched_or_incomplete_packets'] += 1
                    continue
                if packet['index'] == 0:
                    for key, pose in current_poses.items():
                        mode = motion_step(prior.get(key), pose)
                        if mode and (not witness or mode == 'unit'):
                            witness = dict(object=key[0], kind=key[1], mode=mode,
                                           before=prior[key]['frame'], after=pose['frame'], update=number)
                        if 0 in packets and motion_step(poses.get(key), pose):
                            split.append(dict(counter=tick, update=number, object=key[0],
                                              before=poses[key]['frame'], after=pose['frame']))
                    poses = current_poses
                packets[packet['index']] += 1
                if expected_steps is None or packet['index'] != 0 or packet.get('before_first_sample'):
                    continue
                # Training speed "1 Frame (Press ZL)", short isolated taps on P1.
                down = bool(int(packet['physical']['buttons'], 16) & (1 << 10))
                if down and held is False:
                    edge = dict(press=number, counter=tick)
                    pressed_poses = current_poses
                    steps.append(edge)
                elif not down and edge is not None:
                    # Compare the actual press and release callbacks. The first
                    # callback on the new tick can still show the pre-step pose.
                    links = [dict(object=k[0], kind=k[1], before=pressed_poses[k]['frame'], after=p['frame'])
                             for k, p in current_poses.items() if motion_step(pressed_poses.get(k), p) == 'unit']
                    edge.update(release=number, end=tick, links=links)
                    edge = None
                held = down
    if not reports:
        raise ValueError('No recordings')
    if tick is not None:
        finalize_tick()
    exit_counter = header.get('quality', {}).get('exit_counter')
    exit_delta = ((exit_counter - tick) & 0xffffffff
                  if exit_counter is not None and tick is not None else None)
    boundaries = dict(first_counter=first_counter, last_counter=tick, exit_counter=exit_counter,
                      exit_delta=exit_delta, opening_reports=opening)
    blockers = []
    if first_counter != 0:
        blockers.append('start_not_at_zero')
    if finish not in ('Interrupted', 'Ended') or exit_delta != 0:
        blockers.append('unverified_end')
    if counts['counter_groups'] <= 1 or inconclusive:
        blockers.append('incomplete_motion_chain')
    if any(missing.values()):
        blockers.append('missing_mapper')
    blockers.extend(key for key in (
        'missing_updates', 'skipped_counters', 'counter_resets', 'unavailable',
        'unmatched_or_incomplete_packets', 'omitted_callbacks', 'omitted_controllers',
        'full_drops', 'missing_fighters', 'gaps') if counts[key])
    counts['unresolved_transitions'] = sum(t['result'] != 'settled' for t in transitions)
    blockers.extend(key for key in (
        'omitted_queries', 'omitted_unavailable_queries', 'unknown_status_phase',
        'incomplete_stable_work', 'unresolved_transitions') if counts[key])
    check = None
    if expected_steps is not None:
        passed = (expected_steps > 0 and len(steps) == expected_steps
                  and all(s.get('links') and s['end'] == ((s['counter'] + 1) & 0xffffffff) for s in steps)
                  and all(a['end'] == b['counter'] for a, b in zip(steps, steps[1:]))
                  and not any(counts[k] for k in ('missing_updates', 'counter_resets', 'skipped_counters',
                              'unavailable', 'unmatched_or_incomplete_packets', 'omitted_controllers',
                              'full_drops', 'omitted_callbacks')))
        check = dict(expected=expected_steps, verified=passed, steps=steps)
        if not passed:
            blockers.append('step_test_failed')
    for key in blockers:
        bucket = optional if key in ('omitted_queries', 'omitted_unavailable_queries', 'unknown_status_phase',
                                     'incomplete_stable_work', 'unresolved_transitions') else critical
        bucket.setdefault(key, counts.get(key, 1))
    if finish != 'Ended':
        critical['end_not_confirmed'] = 1
    stock_losses.sort(key=lambda event: int(event['to_update']))
    return dict(finish=finish, totals=dict(counts), missing_mapper_counters=missing, step_test=check,
                quality_report=dict(critical_failures=dict(critical), optional_failures=dict(optional),
                                    status='critical' if critical else 'optional' if optional else 'no_reported_failures'),
                stock_losses=stock_losses,
                boundaries=boundaries, continuity_blockers=blockers,
                longest_motion_window=window, inconclusive_counters=inconclusive, same_counter_advances=split,
                transitions=transitions, parts=reports)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('files', type=Path, nargs='+')
    parser.add_argument('--controllers', type=int, nargs='+', default=[0])
    parser.add_argument('--steps', type=int, help='Number of isolated P1 ZL taps in a controlled one-frame test')
    parser.add_argument('--timeline', type=Path, help='Write one evidence row per observed counter to a new CSV')
    parser.add_argument('--gzip', type=Path, help='Save one input losslessly as a new .gz file')
    args = parser.parse_args()
    if args.gzip and (len(args.files) != 1 or args.files[0].suffix == '.gz' or args.gzip.suffix != '.gz'):
        parser.error('--gzip requires one uncompressed input and a .gz output')
    if args.timeline:
        with args.timeline.open('x', newline='', encoding='utf-8') as stream:
            result = audit(read_parts(args.files), args.controllers, args.steps, csv.writer(stream))
    else:
        result = audit(read_parts(args.files), args.controllers, args.steps)
    if args.gzip:
        compress_archive(args.files[0], args.gzip)
    print(json.dumps(result, indent=2))
