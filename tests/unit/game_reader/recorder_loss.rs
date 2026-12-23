use super::*;

#[test]
fn invalid_chunk_order_cannot_block_later_matches_forever() {
    let mut writer = MatchWriter::default();
    let orphan = MatchQuality { generation: 1, chunk_index: 2, ..Default::default() };
    for _ in 0..2 {
        assert!(matches!(writer.save_at("", b"", orphan, Duration::ZERO), Err(SaveError::Io(_))));
    }
    assert!(matches!(writer.save_at("", b"", orphan, Duration::ZERO), Err(SaveError::LostPrefix)));
    let next = MatchQuality { generation: 2, ..orphan };
    assert!(matches!(writer.save_at("", b"", next, Duration::ZERO), Err(SaveError::Io(_))));
}

#[test]
fn skyline_file_results_distinguish_missing_from_collision() {
    use std::io::Error;
    for error in [Error::from_raw_os_error(0x402), Error::other("Result code: 1026")] {
        assert!(filesystem::already_exists(&error));
        assert!(!filesystem::is_not_found(&error));
    }
    assert!(!filesystem::already_exists(&Error::other("Result code: 514")));
}
fn sample(now: Instant, generation: u64, update: u64) -> MatchSample {
    MatchSample { generation, update, captured: now, local: 1, context: Default::default(), stage_id: None,
        roster_ids: [None; 16], fighters: [None; 16] }
}
#[test]
fn quality_uses_the_roster_of_each_accepted_sample() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    for (update, missing) in [(1, 2), (2, 0), (3, 1)] {
        let mut frame = sample(now, 1, update);
        frame.context.unresolved_entries = missing;
        state.observe(frame, now);
    }
    assert_eq!(state.quality.as_ref().unwrap().unresolved_roster_entries, 3);
}

#[test]
fn contention_retains_update_once_and_never_crosses_generation() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.contend(&sample(now, 1, 2), None);
    service.contend(&sample(now, 2, 9), Some(Details { queries: &[query(now, 9); 5], ..Default::default() }));
    service.drain(&mut state);
    state.observe(sample(now, 1, 3), now);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 1);
    assert_eq!(buffer.metrics().omitted_queries, 0);
    assert_eq!(buffer.as_bytes()[15] & 1, 1);
    let packet = &buffer.as_bytes()[super::super::recording::HEADER_LEN..];
    assert_eq!(u16::from_le_bytes(packet[53..55].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(packet[75..83].try_into().unwrap()), 2);
}
#[test]
fn busy_loss_slot_is_retried_once_without_blocking_other_updates() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.contend(&sample(now, 1, 2), None);
    let busy = service.losses[0].lock().unwrap();
    service.contend(&sample(now, 1, 3), None);
    service.drain(&mut state);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_callbacks, 1);
    drop(busy);
    service.drain(&mut state);
    service.drain(&mut state);
    state.observe(sample(now, 1, 4), now);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_callbacks, 2);
}

#[test]
fn rejected_and_missing_updates_have_distinct_ranges_without_inferred_times() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    state.observe(sample(now, 1, 1), now);
    state.observe(sample(now, 1, 4), now);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 3);
    assert_eq!(buffer.as_bytes()[15], (1 << 1) | (1 << 6));
    let first = &buffer.as_bytes()[super::super::recording::HEADER_LEN..];
    assert_eq!(u16::from_le_bytes(first[53..55].try_into().unwrap()), 7);
    let offset = u32::from_le_bytes(first[..4].try_into().unwrap()) as usize;
    let second = &first[offset..];
    assert_eq!(second[51], 7);
    assert_eq!(u16::from_le_bytes(second[53..55].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(second[75..83].try_into().unwrap()), 2);
    assert_eq!(u64::from_le_bytes(second[83..91].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(second[91..99].try_into().unwrap()), 0);
}
#[test]
fn queue_exhaustion_reports_unlocated_lower_bound() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    for update in 1..=9 { service.contend(&sample(now, 2, update), None); }
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.drain(&mut state);
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 0);
    let packet = &buffer.as_bytes()[super::super::recording::HEADER_LEN..];
    assert_eq!(u16::from_le_bytes(packet[53..55].try_into().unwrap()), 8);
    assert_eq!(u64::from_le_bytes(packet[59..67].try_into().unwrap()), 1);
}

#[test]
fn configured_budget_is_the_reserved_payload_limit() {
    for mib in [1, 18, 24] {
        let (buffer, spares) = configured_buffers(mib, true).unwrap();
        let bytes = mib as usize * 1024 * 1024;
        assert_eq!(buffer.payload_limit() + spares.iter().map(Recording::payload_limit).sum::<usize>(), bytes);
        assert!(buffer.allocated_capacity() >= buffer.payload_limit());
        assert!(buffer.allocated_capacity() <= buffer.payload_limit() + 4096);
    }
    assert!(configured_buffers(0, true).is_err());
    assert!(configured_buffers(25, true).is_err());
}

fn query(now: Instant, update: u64) -> super::super::recording::QueryObservation {
    super::super::recording::QueryObservation { object: 1, update, captured: now,
        query: 5, value_type: 1, args: [0; 5], value: 1 }
}

fn geometry(now: Instant, update: u64) -> super::super::recording::GeometryObservation {
    super::super::recording::GeometryObservation { object: 1, update, captured: now,
        kind: 1, availability: 1, args: [0; 2], node: 0, floats: [0.; 11], ints: [0; 4] }
}

#[test]
fn reused_poll_details_are_reported_without_replacing_retained_details() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    enrich_state(&mut state, sample(now, 1, 1), Details { queries: &[query(now, 1)], ..Default::default() });
    let retained = state.buffer.as_ref().unwrap().as_bytes().to_vec();
    enrich_state(&mut state, sample(now, 1, 1), Details::default());
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_callbacks, 0);
    enrich_state(&mut state, sample(now, 1, 1), Details { queries: &[query(now, 1)], geometry: &[geometry(now, 1)], ..Default::default() });
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 1);
    assert_eq!(buffer.metrics().omitted_queries, 1);
    assert_eq!(buffer.metrics().records, 1);
    assert!(buffer.as_bytes().len() > retained.len());
    assert_eq!(buffer.as_bytes()[15] & 2, 2);
    assert_eq!(buffer.as_bytes()[121] & (2 | 8), 2 | 8);
    // Query/coverage/geometry coverage from the first poll remain untouched.
    assert_eq!(&buffer.as_bytes()[301..retained.len()], &retained[301..]);
}

#[test]
fn invalid_query_preserves_valid_detached_input_without_double_counting() {
    let now = Instant::now();
    let frame = sample(now, 7, 1);
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(frame, now);
    let mut invalid = query(now, 1);
    invalid.value_type = 0;
    let observation = ControllerObservation {
        index: 0, object: 0, update: 0, captured: now, mapped_captured: Some(now),
        physical: Some(Default::default()), mapped: Some(Default::default()),
        detached: true, current: false,
    };
    state.queue.try_packets().unwrap().push(LocalPacket { fence: (7, 0), observation });
    enrich_state(&mut state, frame, Details { queries: &[invalid], ..Default::default() });
    state.ended(now);
    let buffer = state.take_job(now + SAVE_GRACE, false).unwrap();
    assert!(buffer.details_attached(7, 1));
    assert_eq!(buffer.as_bytes()[13] & 1, 1);
    assert_eq!(buffer.metrics().omitted_queries, 1);
    assert_eq!(buffer.metrics().omitted_controllers, 0);
    assert_eq!(buffer.as_bytes()[121] & 4, 0);
}

#[test]
fn rejected_geometry_reports_count_time_and_coverage_without_wrong_update() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    let mut detail = geometry(now, 2);
    detail.availability = 0;
    enrich_state(&mut state, sample(now, 1, 1), Details {
        geometry: &[detail], geometry_coverage: GeometryCoverage { dropped: 3, unavailable: 2, deduplicated: 0 },
        ..Default::default()
    });
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.as_bytes()[121] & 8, 8);
    let packet = &buffer.as_bytes()[super::super::recording::HEADER_LEN..];
    assert_eq!(packet[52] & 8, 8);
    let known = u16::from_le_bytes(packet[53..55].try_into().unwrap());
    assert_eq!(known & 2, 0);
    assert_eq!(known & 4, 4);
    assert_eq!(u64::from_le_bytes(packet[59..67].try_into().unwrap()), 1);
    assert_eq!(buffer.as_bytes()[15] & 8, 8);
    assert_eq!(buffer.metrics().omitted_queries, 0);
}

#[test]
fn retained_geometry_reports_dropped_and_unavailable_details() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    enrich_state(&mut state, sample(now, 1, 1), Details {
        geometry: &[geometry(now, 1)], geometry_coverage: GeometryCoverage { dropped: 2, unavailable: 1, deduplicated: 0 },
        ..Default::default()
    });
    let buffer = state.buffer.as_ref().unwrap();
    assert!(buffer.details_attached(1, 1));
    let reasons = (1 << (LossReason::QueueOverflow as u8 - 1)) | (1 << (LossReason::Invalid as u8 - 1));
    assert_eq!(buffer.as_bytes()[15] & reasons, reasons);
    assert_eq!(buffer.as_bytes()[121] & 8, 8);
    assert_eq!(buffer.metrics().omitted_callbacks, 0);
}

#[test]
fn rejected_first_sample_keeps_initial_missing_update_count() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    let mut first = sample(now - Duration::from_secs(1), 1, 10);
    first.local = super::super::recording::NO_LOCAL_FIGHTER;
    state.observe(first, now);
    let mut next = sample(now, 1, 11);
    next.local = super::super::recording::NO_LOCAL_FIGHTER;
    state.observe(next, now);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().records, 1);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_callbacks, 10);
    assert_eq!(state.buffer.as_ref().unwrap().as_bytes()[15] & (1 << 6), 1 << 6);
}

#[test]
fn contended_geometry_preserves_detail_and_overflow_counts() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.contend(&sample(now, 1, 1), Some(Details {
        geometry: &[geometry(now, 1); 2],
        geometry_coverage: GeometryCoverage { dropped: 3, unavailable: 1, deduplicated: 0 },
        ..Default::default()
    }));
    service.drain(&mut state);
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.as_bytes()[121] & 8, 8);
    assert_eq!(u64::from_le_bytes(buffer.as_bytes()[315..323].try_into().unwrap()), 2);
    assert_eq!(buffer.as_bytes()[15] & 8, 8);
}

#[test]
fn contended_end_discards_old_packets_and_losses_before_new_match() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    let queue = Arc::clone(&state.queue);
    let mut packets = queue.packets.lock().unwrap();
    packets.push(super::LocalPacket { fence: (1, 1),
        observation: super::super::recording::ControllerObservation {
            detached: false, mapped_captured: None, index: 0, object: 1, update: 1,
            captured: now, current: false, physical: None, mapped: None } });
    queue.contention.store(3, Ordering::Relaxed);
    state.ended(now);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_controllers, 3);
    assert_eq!(state.buffer.as_ref().unwrap().as_bytes()[13] & 64, 64);
    drop(packets);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    state.complete(buffer, Ok(()));
    state.observe(sample(now, 2, 1), now);
    enrich_state(&mut state, sample(now, 2, 1), Details::default());
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_controllers, 0);
    assert!(queue.packets.lock().unwrap().drain(None, now).0.iter().all(Option::is_none));
    assert_eq!(queue.contention.load(Ordering::Relaxed), 0);
}

#[test]
fn ending_a_different_recorder_cannot_steal_mapper_losses() {
    let now = Instant::now();
    let make = || State::new(Recording::new(4096).unwrap(), now);
    let service = Service::new(make());
    let mut other = make();
    other.observe(sample(now, 1, 1), now);
    let _busy = service.queue.packets.lock().unwrap();
    service.queue.contention.store(3, Ordering::Relaxed);
    other.ended(now);
    let buffer = other.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_controllers, 0);
    assert_eq!(buffer.as_bytes()[15], 0);
    assert_eq!(service.state.lock().unwrap().queue.take_drops(), 3);
}

#[test]
fn contended_result_survives_idle_and_a_new_active_callback() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 7, 1), now);
    service.signal(ENDED | IDLE | 5);
    service.signal(INTERRUPTED);
    service.signal(ACTIVE);
    service.apply_events(&mut state);
    assert!(service.active());
    assert_eq!(state.buffer.as_ref().unwrap().as_bytes()[120], 5);
    assert_eq!(state.status().quality.unwrap().end_reason, Some(EndReason::Ended));
    assert!(state.take_job(now + SAVE_GRACE * 2, service.active()).is_none());
    drop(state);
    service.signal(IDLE);
    assert!(!service.active());
    let mut state = service.state.lock().unwrap();
    let job = state.take_job(now + SAVE_GRACE * 2, false).unwrap();
    state.complete(job, Ok(()));
    assert_eq!(state.status().quality.unwrap().metrics.records, 1);
}

#[test]
fn quality_report_detects_broken_record_framing() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 7, 1), now);
    state.ended(now);
    let buffer = state.take_job(now + SAVE_GRACE * 2, false).unwrap();
    let quality = state.status().quality.unwrap();
    let report = quality_report(buffer.as_bytes(), quality);
    assert!(report.contains("framing_valid=true"));
    assert!(report.contains("missing_roster_observations=1"));
    assert!(report.contains("observation_coverage_complete=false"));

    let mut damaged = buffer.as_bytes().to_vec();
    damaged[super::super::recording::HEADER_LEN..][..4].copy_from_slice(&1u32.to_le_bytes());
    let report = quality_report(&damaged, quality);
    assert!(report.contains("framing_valid=false"));
}


#[test]
fn scoped_coverage_ignores_only_intentionally_uninstrumented_details() {
    let now = Instant::now();
    let mut buffer = Recording::new(4096).unwrap();
    let observation = sample(now, 7, 1);
    buffer.begin(&observation).unwrap();
    buffer.append(&observation).unwrap();
    buffer.attach_observations(7, 1, &[], &[], Default::default()).unwrap();
    buffer.finish(EndReason::Ended).unwrap();
    let quality = MatchQuality { generation: 7, end_reason: Some(EndReason::Ended),
        metrics: buffer.metrics(), ..Default::default() };
    assert!(quality_report(buffer.as_bytes(), quality).contains("observation_coverage_complete=true"));
    buffer.note_geometry_loss(7, super::super::recording::GeometryCoverage {
        dropped: 1, unavailable: 0, deduplicated: 0 });
    assert!(quality_report(buffer.as_bytes(), quality).contains("observation_coverage_complete=false"));
}

#[test]
fn identity_only_fighters_count_as_incomplete_only_during_combat() {
    use super::super::sampling::FighterSample;
    use kirby_assist_core::fighters::native_states::status;

    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    let mut observation = sample(now, 1, 1);
    for (slot, status) in [status::STANDBY, status::REBIRTH, status::WAIT].into_iter().enumerate() {
        let id = (slot + 1) as u32;
        observation.roster_ids[slot] = Some(id);
        observation.fighters[slot] = Some(FighterSample::identity_only(id, 0, status));
    }

    state.observe(observation, now);
    state.ended(now);
    let quality = state.status().quality.unwrap();
    assert_eq!(quality.metrics.missing_fighters, 0);
    assert_eq!(quality.incomplete_fighters, 1);
}

#[test]
fn full_recording_stops_capture_and_waits_for_match_end_before_saving() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    state.spares.push(Recording::new(512).unwrap());
    let mut update = 1;
    loop {
        let observation = sample(now, 7, update);
        state.observe(observation, now);
        if state.capture_action(&observation) == CaptureAction::Suspended { break; }
        update += 1;
        assert!(update < 100);
    }
    let bytes = state.buffer.as_ref().unwrap().as_bytes().to_vec();
    assert!(state.buffer.as_ref().unwrap().truncated());
    state.observe(sample(now, 7, update + 1), now);
    let header = super::super::recording::HEADER_LEN;
    assert_eq!(&state.buffer.as_ref().unwrap().as_bytes()[header..], &bytes[header..]);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().records, 6);
    assert!(state.queued.is_empty());
    assert!(state.take_job(now + Duration::from_secs(1), false).is_none());
    state.ended(now);
    assert!(state.take_job(now + SAVE_GRACE, true).is_none());
    let buffer = state.take_job(now + SAVE_GRACE, false).unwrap();
    assert_eq!(buffer.finish_reason(), Some(EndReason::Truncated));
    assert!(buffer.metrics().records > 0);
}

#[test]
fn failed_save_retry_cannot_run_during_the_next_match() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.spares.push(Recording::new(4096).unwrap());
    state.observe(sample(now, 1, 1), now);
    state.ended(now);
    let first = state.take_job(now + SAVE_GRACE, false).unwrap();
    let bytes = first.as_bytes().to_vec();
    state.complete(first, Err(SaveError::Io(std::io::ErrorKind::Interrupted.into())));
    let later = Instant::now() + Duration::from_secs(6);
    state.phase(true, now);
    assert!(state.take_job(later, false).is_none());
    state.phase(false, now);
    assert!(state.take_job(later, true).is_none());
    let retry = state.take_job(later, false).unwrap();
    assert_eq!(retry.as_bytes(), bytes);
}

#[test]
fn delayed_exit_rejects_late_polls_and_other_generations() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 7, 1), now);
    state.buffer.as_mut().unwrap().attach_observations(7, 1, &[], &[], Coverage::default()).unwrap();
    for (generation, physical_ms, mapped_ms) in [(7, 250, 250), (7, 251, 251), (7, 240, 251), (8, 10, 11)] {
        let observation = ControllerObservation {
            index: 0, detached: true, object: 0, update: 0, current: false,
            captured: now + Duration::from_millis(physical_ms),
            mapped_captured: Some(now + Duration::from_millis(mapped_ms)),
            physical: Some(Default::default()), mapped: Some(Default::default()),
        };
        state.queue.try_packets().unwrap().push(LocalPacket { fence: (generation, 0), observation });
    }
    state.phase(false, now + Duration::from_secs(2));
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_controllers, 3);
    assert_eq!(buffer.captured_duration(), Duration::from_millis(250));
}

#[test]
fn idle_tail_accepts_delayed_results_but_eventually_saves_without_them() {
    for result in [true, false] {
        let now = Instant::now();
        let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
        let mut state = service.state.lock().unwrap();
        state.observe(sample(now, 1, 1), now);
        service.publish_event(ACTIVE);
        service.publish_event(IDLE | EXIT_COUNTER | (450 << EXIT_SHIFT));
        service.apply_events(&mut state);
        let idle = state.inactive_since;
        assert!(state.take_job(idle + Duration::from_secs(2), false).is_none());
        if result {
            service.publish_event(IDLE | ENDED | 2);
            service.apply_events(&mut state);
            let saved = state.take_job(idle + Duration::from_secs(3), false).unwrap();
            assert_eq!(saved.finish_reason(), Some(EndReason::Ended));
            assert_eq!(saved.as_bytes()[120], 2);
        } else {
            let saved = state.take_job(idle + Duration::from_secs(9), false).unwrap();
            assert_eq!(saved.finish_reason(), Some(EndReason::Interrupted));
            assert_eq!(saved.as_bytes()[120], 0);
        }
    }
}

#[test]
fn first_idle_counter_survives_a_later_result_and_counter_reset() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.publish_event(ACTIVE);
    service.publish_event(IDLE | EXIT_COUNTER | (683 << EXIT_SHIFT));
    service.publish_event(IDLE | ENDED | EXIT_COUNTER | 1);
    service.apply_events(&mut state);
    assert_eq!(state.match_quality().unwrap().exit_counter, Some(683));
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(u64::from_le_bytes(buffer.as_bytes()[248..256].try_into().unwrap()), (1 << 32) | 683);
}

#[test]
fn opening_reports_retain_earlier_timestamps_and_zero_counter_provenance() {
    use std::{io::Write, process::{Command, Stdio}};
    let now = Instant::now();
    let mut state = State::new(Recording::new(8192).unwrap(), now);
    let mut opening = [None; 8];
    for index in 0..2 {
        let captured = now - Duration::from_millis(8 - index);
        opening[index as usize] = Some(ControllerObservation {
            index: index as i32, detached: true, captured,
            mapped_captured: Some(captured + Duration::from_micros(100)),
            physical: Some(Default::default()), mapped: Some(Default::default()),
            current: false, object: 0, update: 0,
        });
    }
    state.opening = Some(opening);
    let first = sample(now, 7, 1);
    state.observe(first, now);
    state.record_tick(None);
    state.buffer.as_mut().unwrap().record_raw_tick(0);
    enrich_state(&mut state, first, Details::default());
    state.ended(Instant::now());
    let quality = state.match_quality().unwrap();
    let buffer = state.buffer.as_mut().unwrap();
    seal_quality(buffer, quality);
    let decoder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/workbench_app");
    let mut child = Command::new("python3").args(["-B", "-c", r#"
import sys
sys.path.insert(0,sys.argv[1])
from workbench_battle import decode
result = decode(sys.stdin.buffer.read())
first, = result['records']
assert first['time_us'] == 8000 and first['global_counter'] == 0
assert result['summary']['coverage']['opening_mapper_reports'] == 2
assert [p['time_us'] for p in first['controllers']] == ['0','1000']
assert [p['mapped_time_us'] for p in first['controllers']] == ['100','1100']
assert all(p['before_first_sample'] and p['sample_association']=='same_counter' and p['update'] is None
           for p in first['controllers'])
"#]).arg(decoder).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn slow_mapper_polls_and_final_detached_inputs_survive_the_binary_round_trip() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let now = Instant::now();
    let origin = now - Duration::from_millis(100);
    let mut state = State::new(Recording::new(8192).unwrap(), now);
    let mut observation = sample(now, 7, 1);
    state.buffer.as_mut().unwrap().begin_at(7, origin).unwrap();
    state.generation = Some(7);
    state.quality = Some(MatchQuality { generation: 7, ..Default::default() });
    state.observe(observation, now);
    state.record_tick(None);
    let buffer = state.buffer.as_mut().unwrap();
    buffer.record_raw_tick(0);
    let packet = |index, ms| ControllerObservation {
        index, detached: true, captured: origin + Duration::from_millis(ms),
        mapped_captured: Some(origin + Duration::from_millis(ms + 1)),
        physical: Some(Default::default()), mapped: Some(Default::default()),
        current: false, object: 0, update: 0,
    };
    // These timestamps predate the callback by 53 and 62 ms. They are
    // historical controller readings and cannot authorize a fighter action.
    let slow = [packet(0, 38), packet(1, 47)];
    buffer.attach_observations(7, 1, &[], &slow, Coverage { scope: 2, ..Default::default() }).unwrap();
    assert!(!buffer.accepts_local_packet(&slow[0], now + Duration::from_millis(250)));
    observation.update = 2;
    observation.captured = Instant::now();
    state.observe(observation, observation.captured);
    state.record_tick(Some(1));
    let buffer = state.buffer.as_mut().unwrap();
    buffer.attach_observations(7, 2, &[], &[], Coverage::default()).unwrap();
    for index in [0, 1] {
        let captured = Instant::now();
        let observation = ControllerObservation {
            captured, mapped_captured: Some(captured), ..packet(index, 0)
        };
        state.queue.try_packets().unwrap().push(LocalPacket { fence: (7, 0), observation });
    }
    // Training may not signal the end until after the final mapper poll ages out.
    state.ended(Instant::now() + Duration::from_secs(2));
    let quality = state.match_quality().unwrap();
    assert_eq!(quality.metrics.omitted_controllers, 0);
    let buffer = state.buffer.as_mut().unwrap();
    seal_quality(buffer, quality);
    let decoder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/workbench_app");
    let mut child = Command::new("python3").args(["-B", "-c", r#"
import sys
sys.path.insert(0,sys.argv[1])
from workbench_battle import decode
result = decode(sys.stdin.buffer.read())
first, last = result['records']
assert [(r['global_counter'], r['counter_source']) for r in (first,last)] == [(0,'raw'),(1,'validated')]
q = result['summary']['quality']
assert q['raw_counter_records'] == '1' and q['missing_counter_records'] == '0'
assert q['fallback_records'] == '1' and q['observation_coverage_complete'] == 'false'
assert result['summary']['coverage']['controller_observations'] == 4
for row in (first,last):
    assert [c['index'] for c in row['controllers']] == [0,1]
    assert row['capture_coverage']['scope'] & 2
    assert all(c['update'] is None and not c['verified_current'] for c in row['controllers'])
assert first['controllers'][0]['time_us'] == '38000'
assert first['controllers'][1]['mapped_time_us'] == '48000'
"#]).arg(decoder).stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn global_counter_requires_supported_build_and_valid_base() {
    assert_eq!(frame_clock::address(b"13.0.5", 0x1000), Some(0x52e9b44));
    assert_eq!(frame_clock::address(b"13.0.4", 0x1000), None);
    assert_eq!(frame_clock::address(b"13.0.5", 0), None);
    assert_eq!(frame_clock::address(b"13.0.5", 3), None);
    assert_eq!(frame_clock::address(b"13.0.5", usize::MAX & !4095), None);
}

#[test]
fn global_counter_warms_up_deduplicates_and_falls_back() {
    let mut clock = frame_clock::Clock::new();
    let base = Instant::now();
    let at = |ms| base + Duration::from_millis(ms);
    for i in 0..4 {
        assert_eq!(clock.poll(Some(i), at(i as u64 * 17)), None);
        assert_eq!(clock.poll(Some(i), at(i as u64 * 17 + 2)), None);
    }
    assert_eq!(clock.poll(Some(4), at(68)), Some(4));
    assert_eq!(clock.poll(Some(4), at(69)), Some(4));
    assert_eq!(clock.poll(Some(7), at(119)), Some(7));
    assert_eq!(clock.poll(Some(7), at(160)), None);
    assert_eq!(clock.poll(None, at(170)), None);
    for i in 0..5 {
        let raw = (u32::MAX - 2).wrapping_add(i);
        assert_eq!(clock.poll(Some(raw), at(180 + i as u64 * 16)), (i == 4).then_some(raw));
    }
    assert_eq!(clock.poll(Some(0), at(260)), None);
    assert_eq!(clock.poll(Some(1), at(261)), None);
}

#[test]
fn counter_index_keeps_fallback_gaps_and_resets_with_buffer() {
    let mut buffer = Recording::new(512 * 1024).unwrap();
    let now = Instant::now();
    buffer.begin(&sample(now, 1, 1)).unwrap();
    for (i, tick) in [None, Some(u32::MAX), Some(0), Some(3), None, Some(1)].into_iter().enumerate() {
        buffer.append(&sample(now, 1, i as u64 + 1)).unwrap();
        buffer.record_tick(tick);
    }
    let ticks: Vec<_> = tick_values(buffer.as_bytes());
    assert_eq!(ticks, [None, Some(u32::MAX), Some(0), Some(3), None, Some(1)]);
    assert_eq!(ticks.len() as u64, buffer.metrics().records);
    buffer.reset();
    assert!(buffer.as_bytes().is_empty());
}

#[test]
fn counter_gap_is_charged_once_and_fallback_breaks_continuity() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.spares.push(Recording::new(4096).unwrap());
    // Wrap, lose the counter, then reset it backwards and resume normally.
    let ticks = [Some(u32::MAX), Some(2), None, Some(100), Some(1), Some(2)];
    for (i, tick) in ticks.into_iter().enumerate() {
        state.observe(sample(now, 1, i as u64 + 1), now);
        state.record_tick(tick);
    }
    assert!(state.queued.is_empty());
    let last = state.buffer.as_ref().unwrap();
    assert_eq!(tick_values(last.as_bytes()), ticks);
    assert_eq!(state.match_quality().unwrap().skipped_ticks, 2);
    let report = quality_report(last.as_bytes(), state.match_quality().unwrap());
    assert!(report.contains("global_counter_skipped=2"));
}

#[test]
fn immediate_rematch_uses_spare_and_saves_both_in_order_after_retry() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.spares.push(Recording::new(4096).unwrap());
    for generation in 1..=2 {
        state.phase(true, now);
        let first = sample(now, generation, 1);
        state.observe(first, now);
        assert_eq!(state.capture_action(&first), CaptureAction::Enrich);
        state.record_tick(Some(generation as u32));
        assert!(state.status().recording);
        assert!(state.take_job(now + SAVE_GRACE, false).is_none());
        state.result(super::super::recording::MatchResult { winners: generation as u8 });
        state.ended(now);
    }
    assert_eq!(state.status().skipped, 0);
    state.phase(true, now);
    state.observe(sample(now, 3, 1), now);
    assert_eq!(state.status().skipped, 1);
    state.result(super::super::recording::MatchResult { winners: 4 });
    state.ended(now);
    let first = state.take_job(now + SAVE_GRACE, false).unwrap();
    state.complete(first, Err(SaveError::Active));
    for generation in 1..=2 {
        let job = state.take_job(now + SAVE_GRACE, false).unwrap();
        assert_eq!(job.generation(), Some(generation));
        assert_eq!(job.as_bytes()[120], generation as u8);
        assert_eq!(tick_values(job.as_bytes()), [Some(generation as u32)]);
        assert_eq!(state.writing_quality.unwrap().generation, generation);
        state.complete(job, Ok(()));
    }
    assert_eq!(state.status().saved, 2);
    assert!(!state.status().pending);
    assert!(!state.spares.is_empty());
}

#[test]
fn completed_mapper_reports_follow_their_clock_even_at_warmup_and_exit() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(8192).unwrap(), now));
    for (update, tick) in [(1, 4), (2, 4), (3, 5), (4, 6)] {
        let mut state = service.state.lock().unwrap();
        let time = Instant::now();
        state.observe(sample(time, 7, update), time);
        state.record_tick((update >= 3).then_some(tick));
        let buffer = state.buffer.as_mut().unwrap();
        if update < 3 { buffer.record_raw_tick(tick); }
        buffer.attach_observations(7, update, &[], &[], Coverage::default()).unwrap();
        let length = buffer.as_bytes().len();
        drop(state);
        let observation = ControllerObservation {
            index: 0, captured: Instant::now(), object: 0, update: 0, detached: true,
            current: false, mapped_captured: Some(Instant::now()),
            physical: Some(Default::default()), mapped: Some(Default::default()),
        };
        service.record_mapper(LocalPacket { fence: (7, 0), observation }, Some(tick));
        let state = service.state.lock().unwrap();
        let buffer = state.buffer.as_ref().unwrap();
        assert!(buffer.as_bytes().len() > length);
        assert_eq!(buffer.as_bytes()[length + 6 + 24], 1 | 2 | 8 | 16 | 32 | 64);
        assert_eq!(buffer.metrics().omitted_controllers, 0);
        let (queued, lost) = service.queue.try_packets().unwrap().drain(Some((7, 0)), Instant::now());
        assert!(queued.iter().all(Option::is_none));
        assert_eq!(lost, 0);
    }
}

#[test]
fn mapper_does_not_claim_a_different_clock_or_generation() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 7, 1), now);
    state.record_tick(Some(42));
    let buffer = state.buffer.as_mut().unwrap();
    buffer.attach_observations(7, 1, &[], &[], Coverage::default()).unwrap();
    let length = buffer.as_bytes().len();
    drop(state);
    for (generation, tick) in [(7, None), (7, Some(41)), (6, Some(42))] {
        let observation = ControllerObservation {
            index: 0, captured: Instant::now(), object: 0, update: 0, detached: true,
            current: false, mapped_captured: Some(Instant::now()),
            physical: Some(Default::default()), mapped: Some(Default::default()),
        };
        service.record_mapper(LocalPacket { fence: (generation, 0), observation }, tick);
    }
    let state = service.state.lock().unwrap();
    assert_eq!(state.buffer.as_ref().unwrap().as_bytes().len(), length);
    let (queued, lost) = service.queue.try_packets().unwrap().drain(Some((7, 0)), Instant::now());
    assert_eq!(queued.into_iter().flatten().count(), 2);
    assert_eq!(lost, 1);
}

#[test]
fn idle_closes_the_match_and_drains_packets_before_the_save_grace() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.phase(false, now);
    assert!(!state.pending());
    assert!(state.take_job(now + SAVE_GRACE, false).is_none());

    state.phase(true, now);
    state.observe(sample(now, 1, 1), now);
    state.capture_error = Some("prior warning");
    state.queue.try_packets().unwrap().push(LocalPacket {
        fence: (1, 0),
        observation: ControllerObservation {
            index: 0, captured: now, object: 1, update: 1, detached: true,
            current: false, mapped_captured: None, physical: None, mapped: None,
        },
    });
    state.phase(false, now);
    assert!(!state.buffer.as_ref().unwrap().is_active());
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_controllers, 1);
    assert!(state.pending() && state.capture_error.is_none() && state.generation.is_none());
    let (packets, dropped) = state.queue.try_packets().unwrap().drain(Some((2, 0)), now);
    assert!(packets.iter().all(Option::is_none));
    assert_eq!(dropped, 0);
    assert!(state.take_job(now, false).is_none());
    assert!(state.take_job(now + SAVE_GRACE, true).is_none());
    state.phase(false, now + SAVE_GRACE);
    assert!(state.take_job(now + SAVE_GRACE, false).is_some());
}

#[test]
fn worker_and_status_readers_cannot_block_an_active_capture() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(512).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.spares.push(Recording::new(512).unwrap());
    let slot = service.transfer.lock().unwrap();
    let report = service.report.lock().unwrap();
    for update in 1..=5 {
        state.observe_objects(sample(now, 7, update), now, &[], true, true);
        service.offer_part(&mut state, now);
        service.publish_status(&state);
    }
    assert!(slot.job.is_none());
    assert_eq!(state.queued.len(), 1);
    drop(slot);
    drop(report);
    service.offer_part(&mut state, now);
    // The writer can take a job while the capture thread owns its state.
    let (first, quality) = service.next_save().unwrap();
    assert_eq!(quality.chunk_index, 0);
    assert_eq!(first.metrics().records, 4);
    let mut slot = service.transfer.lock().unwrap();
    slot.done = Some((first, Ok(Arc::from("part-0001"))));
    service.collect_save(&mut state);
    state.observe_objects(sample(now, 7, 6), now, &[], true, true);
    assert_eq!(state.status().records, 6);
    assert_eq!(state.saved, 0);
    drop(slot);
    service.collect_save(&mut state);
    service.publish_status(&state);
    assert_eq!(service.report.lock().unwrap().saved, 0);
    assert_eq!(state.spares.len(), 1);
    assert_eq!(state.skipped, 0);
    assert!(service.next_save().is_none());
    service.publish_event(ENDED | IDLE | 1);
    drop(state);
    assert!(service.next_save().is_none());
    service.state.lock().unwrap().inactive_since = now - SAVE_GRACE;
    let (tail, _) = service.next_save().unwrap();
    assert_eq!(tail.metrics().records, 2);
    assert_eq!(tail.finish_reason(), Some(EndReason::Ended));
    assert_eq!(tail.as_bytes()[120], 1);
}

#[test]
fn streaming_hands_off_only_one_sealed_chunk_and_preserves_the_active_match() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    state.spares.push(Recording::new(512).unwrap());
    state.observe(sample(now, 7, 1), now);
    state.rotate_chunk(&sample(now, 7, 2), &[], true);
    assert!(state.queued.is_empty(), "below the rotation threshold");
    for update in 2..=4 { state.observe(sample(now, 7, update), now); }
    state.rotate_chunk(&sample(now, 8, 5), &[], true);
    assert!(state.queued.is_empty(), "generation changed");

    let bytes = state.buffer.as_ref().unwrap().as_bytes().len();
    state.rotate_chunk(&sample(now, 7, 5), &[], true);
    state.rotate_chunk(&sample(now, 7, 6), &[], true);
    assert_eq!(state.last_observed_update, Some(4));
    assert_eq!(state.last_capture, Some(now));
    assert!(state.spares.is_empty());
    assert!(state.take_ready_job(now, true, false).is_none());
    let sealed = state.take_ready_job(now, true, true).unwrap();
    assert_eq!(sealed.finish_reason(), Some(EndReason::Continued));
    assert_eq!(sealed.as_bytes()[14], 6);
    assert_eq!(state.writing_quality.unwrap().chunk_index, 0);
    assert_eq!(state.match_quality().unwrap().chunk_index, 1);
    assert_eq!(sealed.generation(), Some(7));
    assert_eq!(sealed.as_bytes().len(), bytes);
    assert_eq!(state.writing_quality.unwrap().generation, 7);
    assert_eq!(state.buffer.as_ref().unwrap().generation(), Some(7));
    assert!(state.buffer.as_ref().unwrap().is_active());
    assert!(state.take_ready_job(now, true, true).is_none());
}

#[test]
fn rotation_rejects_replayed_and_invalid_updates_before_sealing() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    state.spares.push(Recording::new(512).unwrap());
    for update in 1..=4 { state.observe(sample(now, 1, update), now); }
    let mut invalid = sample(now, 1, 5);
    invalid.roster_ids[0] = Some(1);
    invalid.fighters[0] = Some(super::super::sampling::FighterSample::identity_only(2, 0, 0));
    for frame in [sample(now, 1, 4), sample(now, 1, 3), invalid] {
        state.observe_objects(frame, now, &[], true, true);
        assert!(state.queued.is_empty());
    }
    state.observe_objects(sample(now, 1, 6), now, &[], true, true);
    assert_eq!(state.queued.len(), 1);
    assert_eq!(state.match_quality().unwrap().metrics.records, 1);
    let full = state.status().quality.unwrap();
    assert_eq!(full.metrics.records, 5);
    assert_eq!(full.duplicate_updates, 1);
    assert_eq!(full.out_of_order, 1);
    assert_eq!(full.metrics.omitted_callbacks, 3);
}

#[test]
fn unread_tail_and_previously_fenced_polls_survive_teardown() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    let frame = sample(now, 7, 1);
    state.observe(frame, now);
    for generation in [6, 7] {
        state.queue.try_packets().unwrap().push(LocalPacket {
            fence: (generation, 0),
            observation: ControllerObservation {
                index: 0, object: 0, update: 0, captured: now, mapped_captured: Some(now),
                physical: Some(Default::default()), mapped: Some(Default::default()),
                detached: true, current: false,
            },
        });
    }
    enrich_state(&mut state, frame, Details {
        coverage: Coverage { unavailable_queries: 1, ..Default::default() }, ..Default::default()
    });
    service.defer(DeferredLoss::Unread { generation: 6, first: 5, last: 16 });
    service.defer(DeferredLoss::Unread { generation: 7, first: 2, last: 4 });
    service.signal(ENDED | IDLE | 1);
    service.apply_events(&mut state);
    service.drain(&mut state);
    let buffer = state.take_job(Instant::now() + SAVE_GRACE, false).unwrap();
    assert_eq!(buffer.metrics().records, 1);
    assert_eq!(buffer.metrics().omitted_callbacks, 3);
    assert_eq!(buffer.metrics().omitted_controllers, 1);
    assert_eq!(state.skipped, 3);
    assert_eq!(buffer.as_bytes()[120], 1);
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3").args(["-B", "-c", r#"
from workbench_battle import decode
import sys
result = decode(sys.stdin.buffer.read())
row, = result['records']
assert len(row['controllers']) == 1
assert any(str(loss['from_update']) == '2' and str(loss['to_update']) == '4'
           and loss['from_time_us'] is None for loss in row['losses'])
"#]).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/workbench_app"))
        .stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn final_poll_survives_contended_enrichment_and_delayed_idle() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(4096).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    let frame = sample(now, 7, 1);
    state.observe(frame, now);
    service.contend(&frame, Some(Details { queries: &[query(now, 1)], ..Default::default() }));
    service.drain(&mut state);
    let observation = ControllerObservation {
        index: 0, object: 0, update: 0, captured: now, mapped_captured: Some(now),
        physical: Some(Default::default()), mapped: Some(Default::default()),
        detached: true, current: false,
    };
    state.queue.try_packets().unwrap().push(LocalPacket { fence: (7, 0), observation });
    state.ended(now + Duration::from_secs(2));
    let buffer = state.take_job(now + Duration::from_secs(3), false).unwrap();
    assert_eq!(buffer.metrics().omitted_controllers, 0);
    assert_eq!(buffer.metrics().omitted_queries, 1);
    assert!(buffer.details_attached(7, 1));
    assert_eq!(buffer.as_bytes()[13] & 1, 1);
}

#[test]
fn streaming_pressure_keeps_the_controller_timeline_and_reports_skipped_details() {
    let mut state = State::new(Recording::new(1280).unwrap(), Instant::now());
    for update in 1..=3 {
        let now = Instant::now();
        let mut frame = sample(now, 7, update);
        frame.roster_ids[0] = Some(1);
        frame.fighters[0] = Some(super::super::sampling::FighterSample::identity_only(1, 0, 0));
        state.observe_objects(frame, now, &[], true, true);
        state.record_tick(Some(update as u32));
        let poll = ControllerObservation {
            index: 0, object: 0, update: 0, captured: now, mapped_captured: Some(now),
            physical: Some(Default::default()), mapped: Some(Default::default()),
            detached: true, current: false,
        };
        let details = Details {
            controllers: &[poll], queries: &[query(now, update); 32],
            geometry: &[geometry(now, update); 5],
            coverage: Coverage { scope: 3, ..Default::default() }, ..Default::default()
        };
        let buffer = state.buffer.as_mut().unwrap();
        assert!(matches!(buffer.attach_batch_with_policy(7, update, details, true, 0),
            Ok(AppendOutcome::Recorded)));
    }
    state.spares.push(Recording::new(1280).unwrap());
    let now = Instant::now();
    state.observe_objects(sample(now, 7, 4), now, &[], true, true);
    let part = state.take_ready_job(now, true, true).unwrap();
    assert!(part.as_bytes().len() <= 1280);
    assert_eq!(part.metrics().dropped_on_full, 3);
    assert_eq!(part.metrics().omitted_callbacks, 0);
    assert_eq!(part.metrics().omitted_controllers, 0);
    assert_eq!(part.metrics().omitted_queries, 96);
    assert_eq!(state.status().records, 4);
    assert_eq!(state.status().quality.unwrap().metrics.dropped_on_full, 3);
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3").args(["-B", "-c", r#"
import sys
from workbench_battle import decode
data = decode(sys.stdin.buffer.read())
assert [r['global_counter'] for r in data['records']] == [1, 2, 3]
assert all(len(r['controllers']) == len(r['fighters']) == 1 for r in data['records'])
coverage = data['summary']['coverage']
assert coverage['query_dropped'] == 96 and coverage['geometry_dropped'] == 15
assert data['summary']['quality']['observation_coverage_complete'] == 'false'
"#]).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/workbench_app"))
        .stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(part.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn lost_stream_prefix_does_not_block_the_next_match() {
    for missing in [false, true] {
        let dir = std::env::temp_dir().join(format!("kirby-prefix-{}-{}",
            std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let mut writer = MatchWriter::default();
        let mut save = |generation, chunk_index, end_reason| {
            let q = MatchQuality { generation, chunk_index, end_reason: Some(end_reason), ..Default::default() };
            writer.save_at(dir.to_str().unwrap(), b"chunk", q, Duration::ZERO)
        };
        let name = save(1, 0, EndReason::Continued).ok().unwrap();
        let temp = dir.join(format!("{name}.tmp"));
        if missing {
            fs::remove_file(&temp).unwrap();
            for _ in 0..2 {
                assert!(matches!(save(1, 1, EndReason::Continued), Err(SaveError::Io(_))));
            }
        } else {
            fs::write(&temp, b"short").unwrap();
        }
        assert!(matches!(save(1, 1, EndReason::Continued), Err(SaveError::LostPrefix)));
        assert!(matches!(save(1, 2, EndReason::Ended), Err(SaveError::LostPrefix)));
        assert!(!dir.join(&*name).exists());
        if !missing { assert_eq!(fs::read(temp).unwrap(), b"short"); }
        assert!(save(2, 0, EndReason::Ended).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn stream_rejects_wrong_generation_and_preserves_a_late_filename_collision() {
    let dir = std::env::temp_dir().join(format!("kirby-set-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    let mut writer = MatchWriter::default();
    let mut save = |bytes: &[u8], generation, chunk_index, end_reason| {
        let q = MatchQuality { generation, chunk_index, end_reason: Some(end_reason), ..Default::default() };
        writer.save_at(dir.to_str().unwrap(), bytes, q, Duration::ZERO)
    };
    let name = save(b"first", 1, 0, EndReason::Continued).ok().unwrap();
    assert!(save(b"wrong", 2, 1, EndReason::Ended).is_err());
    assert!(save(b"duplicate", 1, 0, EndReason::Continued).is_err());
    fs::write(dir.join(&*name), b"unrelated").unwrap();
    let actual = save(b"last", 1, 1, EndReason::Ended).ok().unwrap();
    assert_ne!(name, actual);
    assert_eq!(fs::read(dir.join(&*name)).unwrap(), b"unrelated");
    assert_eq!(fs::read(dir.join(&*actual)).unwrap(),
        b"KBRYSET\0\0\0\0\0\x05\0\0\0first\x01\0\0\0\x04\0\0\0last");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn stalled_stream_retries_without_duplicate_chunks_or_files_across_rematch() {
    let dir = std::env::temp_dir().join(format!("kirby-rematch-{}-{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    let directory = dir.to_str().unwrap();
    let mut writer = MatchWriter::default();
    let mut queue = Backlog::new(1024 * 1024).unwrap();
    let mut bytes = Vec::new();
    for generation in 1..=2 {
        // The writer cannot drain anything until all 200 parts have been captured.
        for chunk_index in 0..200 {
            let mut part = Recording::new(8192).unwrap();
            part.begin_at(generation, Instant::now()).unwrap();
            for tick in chunk_index * 126..(chunk_index + 1) * 126 {
                let mut frame = sample(Instant::now(), generation, u64::from(tick) + 1);
                frame.local = super::super::recording::NO_LOCAL_FIGHTER;
                frame.stage_id = Some(3);
                assert_eq!(part.append(&frame).unwrap(), AppendOutcome::Recorded);
                part.record_tick(Some(tick));
            }
            let end = if chunk_index == 199 { EndReason::Ended } else { EndReason::Continued };
            part.finish(end).unwrap();
            let quality = MatchQuality { generation, chunk_index, stage: Some(3), end_reason: Some(end), ..Default::default() };
            assert!(queue.push(part.as_bytes(), quality));
        }
        while let Some(q) = queue.pop(&mut bytes) {
            if q.chunk_index == 99 {
                let temporary = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
                    .find(|path| path.extension().is_some_and(|ext| ext == "tmp")).unwrap();
                // Simulate an interrupted write and temporary SD unavailability.
                OpenOptions::new().append(true).open(&temporary).unwrap().write_all(b"partial").unwrap();
                let unavailable = dir.with_extension("unavailable");
                fs::rename(&dir, &unavailable).unwrap();
                for _ in 0..5 {
                    assert!(matches!(writer.save_at(directory, &bytes, q, Duration::ZERO), Err(SaveError::Io(_))));
                }
                fs::rename(unavailable, &dir).unwrap();
                let offline = temporary.with_extension("offline");
                fs::rename(&temporary, &offline).unwrap();
                assert!(matches!(writer.save_at(directory, &bytes, q, Duration::ZERO), Err(SaveError::Io(_))));
                fs::rename(&offline, &temporary).unwrap();
            }
            writer.save_at(directory, &bytes, q, Duration::ZERO).ok().unwrap();
        }
        assert_eq!(fs::read_dir(&dir).unwrap().count() as u64, generation);
    }
    let decoded = std::process::Command::new("python3").args(["-B", "-c", r#"
from pathlib import Path
from battle_coverage import read_parts
import sys
for generation, path in enumerate(sorted(Path(sys.argv[1]).iterdir()), 1):
    assert path.suffix == '.bin'
    expected = 0
    for index, (_, part) in enumerate(read_parts([path])):
        assert int(part['summary']['generation']) == generation
        assert part['summary']['finish'] == ('Ended' if index == 199 else 'Continued')
        for row in part['records']:
            assert row['global_counter'] == expected and int(row['update']) == expected + 1
            expected += 1
    assert expected == 25200
"#]).arg(&dir).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/workbench_app"))
        .status().unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(decoded.success());
}

#[test]
fn streamed_duel_saves_and_decodes_every_update_beyond_the_ram_budget() {
    use super::super::sampling::FighterSample;
    let now = Instant::now();
    let (buffer, spares) = configured_buffers(1, true).unwrap();
    let mut state = State::new(buffer, now);
    state.spares = spares;
    let dir = std::env::temp_dir().join(format!("kirby-stream-{}-{}",
        std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&dir).unwrap();
    let mut total = 0;
    let mut writer = MatchWriter::default();
    let mut chunks = 0;
    let mut publish = |state: &mut State, part: Recording| {
        let q = state.writing_quality.unwrap();
        let name = writer.save_at(dir.to_str().unwrap(), part.as_bytes(), q, Duration::from_secs(1))
            .map_err(|_| "failed to append match").unwrap();
        assert_eq!(q.chunk_index, chunks);
        assert_eq!(dir.join(&*name).exists(), q.end_reason != Some(EndReason::Continued));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        chunks += 1;
        total += part.as_bytes().len();
        state.complete(part, Ok(()));
    };
    for update in 1..=120 {
        let now = Instant::now();
        let mut frame = sample(now, 7, update);
        frame.stage_id = Some(3);
        for slot in 0..2 {
            let id = slot as u32 + 1;
            frame.roster_ids[slot] = Some(id);
            let mut fighter = FighterSample::identity_only(id, 0, 0);
            fighter.motion = 1;
            fighter.situation = 0;
            fighter.rate = 1.;
            fighter.facing = if slot == 0 { 1. } else { -1. };
            fighter.damage = update as f32;
            frame.fighters[slot] = Some(fighter);
        }
        state.observe_objects(frame, now, &[], true, true);
        state.record_tick(Some(update as u32));
        let controller = ControllerObservation {
            index: 0, object: 0, update: 0, captured: now, mapped_captured: Some(now),
            physical: Some(Default::default()), mapped: Some(Default::default()),
            detached: true, current: false,
        };
        enrich_state(&mut state, frame, Details {
            queries: &[query(now, update); 256], geometry: &[geometry(now, update); 24],
            controllers: &[controller], coverage: Coverage { scope: 3, ..Default::default() },
            ..Default::default()
        });
        if let Some(part) = state.take_ready_job(now, true, true) {
            assert_eq!(part.finish_reason(), Some(EndReason::Continued));
            publish(&mut state, part);
        }
    }
    let end = Instant::now();
    state.result(MatchResult { winners: 1 });
    state.ended(end);
    assert!(state.take_ready_job(end, false, true).is_none());
    let tail = state.take_ready_job(end + SAVE_GRACE, false, true).unwrap();
    assert_eq!(tail.finish_reason(), Some(EndReason::Ended));
    assert_eq!(tail.as_bytes()[120], 1);
    publish(&mut state, tail);
    assert!(total > 1024 * 1024);
    assert_eq!(state.status().records, 120);
    assert_eq!(state.status().quality.unwrap().metrics.omitted_callbacks, 0);
    assert!(!state.status().pending);
    assert!(chunks >= 3);
    assert_eq!(state.saved, 1);
    let decoded = std::process::Command::new("python3").args(["-B", "-c", r#"
from pathlib import Path
from battle_coverage import read_parts
import sys
files = list(Path(sys.argv[1]).iterdir())
assert len(files) == 1 and files[0].suffix == '.bin'
parts = [data for _, data in read_parts(files)]
assert len(parts) >= 3 and parts[-1]['summary']['winner_entries'] == [0]
assert all(p['summary']['finish'] == 'Continued' for p in parts[:-1])
assert parts[-1]['summary']['finish'] == 'Ended'
rows = [row for part in parts for row in part['records']]
assert len(rows) == 120
for i, row in enumerate(rows, 1):
    assert int(row['update']) == row['global_counter'] == i
    assert [f['damage'] for f in row['fighters']] == [i, i]
    assert [len(row[k]) for k in ('controllers','queries','geometry')] == [1,256,24]
"#]).arg(&dir).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/workbench_app"))
        .status().unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(decoded.success());
    state.phase(true, end);
    state.observe(sample(Instant::now(), 8, 1), Instant::now());
    assert_eq!(state.status().records, 1);
}

#[test]
fn late_filename_collision_preserves_completed_file_and_retries_retained_bytes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(format!(
        "kirby-late-collision-{}-{}", std::process::id(), module_path!().replace(':', "-")
    ));
    fs::create_dir(&dir).unwrap();
    let name = filename(Duration::ZERO, false);
    let completed = dir.join(&name);
    let temporary = dir.join(format!("{name}.tmp"));
    let mut unfinished = Vec::new();
    let directory = dir.to_str().unwrap();
    let result = save_files(directory, b"retained", None, &mut unfinished, || {
        if !completed.exists() && fs::read(&temporary).is_ok_and(|bytes| bytes == b"retained") {
            fs::write(&completed, b"existing").unwrap();
        }
        false
    }, Duration::ZERO);
    assert!(matches!(result, Err(SaveError::Io(e)) if e.kind() == std::io::ErrorKind::AlreadyExists));
    let saved = save_files(directory, b"retained", None, &mut unfinished, || false, Duration::ZERO)
        .map_err(|_| "collision retry failed").unwrap();
    assert_eq!(fs::read(completed).unwrap(), b"existing");
    assert_eq!(fs::read(dir.join(&*saved)).unwrap(), b"retained");
    assert!(!temporary.exists());
    assert!(unfinished.is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn backlog_accepts_exact_packed_capacity_and_rolls_back_one_byte_short() {
    let header = super::super::recording::HEADER_LEN;
    let mut raw = vec![0; header + 32];
    raw[8..10].copy_from_slice(&9u16.to_le_bytes());
    // A single literal followed by an overlapping copy takes five bytes.
    let mut queue = Backlog::new(256 * 1024 + header + 5).unwrap();
    assert!(queue.push(&raw, MatchQuality::default()));
    let mut output = Vec::new();
    queue.pop(&mut output).unwrap();
    assert_eq!(recorder_backlog::expand(&output), raw);
    let mut short = Backlog::new(256 * 1024 + header + 4).unwrap();
    assert!(!short.push(&raw, MatchQuality::default()));
    assert!(short.push(&raw[..header], MatchQuality::default()));
    short.pop(&mut output).unwrap();
    assert_eq!(output, raw[..header]);
}

#[test]
fn blocked_staging_still_seals_the_tail_and_reports_mixed_sd_results() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    state.spares.push(Recording::new(512).unwrap());
    for update in 1..=5 {
        state.observe_objects(sample(now, 7, update), now, &[], true, true);
    }
    let _blocked = state.take_ready_job(now, true, true).unwrap();
    let service = Service::new(state);
    {
        let mut slot = service.transfer.lock().unwrap();
        slot.outstanding = 1;
        slot.saved = 1;
        slot.last_filename = Some(Arc::from("first.bin"));
        slot.failed = 1;
        slot.last_error = Some(std::io::ErrorKind::WriteZero.into());
    }
    service.publish_event(ENDED | IDLE | 1);
    assert!(service.service_idle(false).is_none());
    let status = service.report.lock().unwrap();
    assert!(!status.recording);
    assert_eq!(status.quality.unwrap().end_reason, Some(EndReason::Ended));
    assert_eq!(status.pending_parts, 3);
    assert_eq!(status.last_filename.as_deref(), Some("first.bin"));
    assert_eq!(status.last_error, Some(std::io::ErrorKind::WriteZero));
}

#[test]
fn packed_backlog_round_trips_overlaps_raw_fallback_and_failed_enqueue_in_order() {
    let mut queue = Backlog::new(256 * 1024 + 8192).unwrap();
    let mut random = 1u32;
    let noise: Vec<u8> = (0..4000).map(|_| {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random as u8
    }).collect();
    let mut repeated = b"abc".repeat(5000);
    repeated[8..10].copy_from_slice(&9u16.to_le_bytes());
    let mut decoded = Vec::new();
    let part = |chunk_index| MatchQuality { chunk_index, ..Default::default() };
    for _ in 0..10 {
        assert!(queue.push(&noise, part(1)));
        assert!(queue.push(&repeated, part(2)));
        assert!(!queue.push(&noise, part(3)));
        assert_eq!(queue.pop(&mut decoded).unwrap().chunk_index, 1);
        assert_eq!(decoded, noise);
        assert!(queue.push(&noise, part(3)));
        assert_eq!(queue.pop(&mut decoded).unwrap().chunk_index, 2);
        assert_eq!(decoded[8], 10);
        assert_eq!(recorder_backlog::expand(&decoded), repeated);
        assert_eq!(queue.pop(&mut decoded).unwrap().chunk_index, 3);
        assert_eq!(decoded, noise);
        assert!(queue.pop(&mut decoded).is_none());
    }
}

#[test]
fn staging_recycles_the_buffer_without_reporting_a_save_before_verified_rename() {
    let now = Instant::now();
    let service = Service::new(State::new(Recording::new(512).unwrap(), now));
    let mut state = service.state.lock().unwrap();
    state.spares.push(Recording::new(512).unwrap());
    for update in 1..=5 {
        state.observe_objects(sample(now, 7, update), now, &[], true, true);
    }
    service.offer_part(&mut state, now);
    let (mut buffer, _) = service.next_save().unwrap();
    buffer.reset();
    {
        let mut transfer = service.transfer.lock().unwrap();
        transfer.recycled = Some(buffer);
        transfer.outstanding = 1;
    }
    service.collect_save(&mut state);
    assert_eq!(state.status().saved, 0);
    assert_eq!(state.status().free_buffers, 1);
    assert_eq!(state.status().pending_parts, 1);
    {
        let mut transfer = service.transfer.lock().unwrap();
        transfer.failed += 1;
        transfer.last_error = Some(std::io::ErrorKind::WriteZero.into());
    }
    service.collect_save(&mut state);
    assert_eq!(state.status().failed, 1);
    assert!(state.status().pending);
    {
        let mut transfer = service.transfer.lock().unwrap();
        transfer.outstanding -= 1;
        transfer.saved += 1;
        transfer.last_filename = Some(Arc::from("verified.bin"));
    }
    service.collect_save(&mut state);
    assert_eq!(state.status().last_filename.as_deref(), Some("verified.bin"));
    assert_eq!(state.status().saved, 1);
    assert!(!state.status().pending);
}

#[test]
fn packed_stream_reuses_three_capture_buffers_while_sd_is_stalled() {
    let (buffer, spares) = allocate_buffers(3, STREAM_PART_BYTES).unwrap();
    let mut state = State::new(buffer, Instant::now());
    state.spares = spares;
    let mut queue = Backlog::new(backlog_bytes(18)).unwrap();
    let mut output = Vec::with_capacity(STREAM_PART_BYTES);
    let mut originals = Vec::new();
    for update in 1..=1500 {
        let now = Instant::now();
        state.observe_objects(sample(now, 1, update), now, &[], true, true);
        let active = state.buffer.as_mut().unwrap();
        active.attach_details(1, update, &[query(now, update); 640], &[], Coverage::default(),
            &[geometry(now, update); 68], GeometryCoverage::default()).unwrap();
        if let Some(mut sealed) = state.take_ready_job(now, true, true) {
            let quality = state.writing_quality.take().unwrap();
            assert!(queue.push(sealed.as_bytes(), quality));
            originals.push(sealed.as_bytes().to_owned());
            sealed.reset();
            state.recycle(sealed);
        }
    }
    assert!(originals.len() > 12);
    assert_eq!(state.skipped, 0);
    assert_eq!(state.status().records, 1500);
    for (i, original) in originals.into_iter().enumerate() {
        assert_eq!(queue.pop(&mut output).unwrap().chunk_index as usize, i);
        assert_eq!(recorder_backlog::expand(&output).as_slice(), original.as_slice());
    }
    assert!(queue.pop(&mut output).is_none());
}

#[test]
fn large_stream_preserves_updates_while_the_sd_writer_holds_the_first_part() {
    let now = Instant::now();
    let (buffer, spares) = configured_buffers(24, true).unwrap();
    let mut state = State::new(buffer, now);
    state.spares = spares;
    let mut writing = None;
    // Fill all six buffers with the same 640 queries and 68 shapes per update.
    // This used to fill them after only 346 updates.
    for update in 1..=750 {
        let now = Instant::now();
        let observation = sample(now, 1, update);
        state.observe_objects(observation, now, &[], true, true);
        let active = state.buffer.as_mut().unwrap();
        active.attach_details(1, update, &[query(now, update); 640], &[], Coverage::default(),
            &[geometry(now, update); 68], GeometryCoverage::default()).unwrap();
        assert!(active.is_active());
        if writing.is_none() {
            writing = state.take_ready_job(now, true, true);
        }
    }
    let first = writing.unwrap();
    assert_eq!(first.finish_reason(), Some(EndReason::Continued));
    assert_eq!(first.payload_limit(), 4 * 1024 * 1024);
    assert_eq!(state.queued.len(), 4);
    assert!(state.spares.is_empty());
    assert_eq!(state.status().pending_parts, 5);
    assert_eq!(state.status().free_buffers, 0);
    assert_eq!(state.status().records, 750);
    // A delayed first part must remain first even after a retry.
    state.complete(first, Err(SaveError::Active));
    let mut count = 0;
    for index in 0..5 {
        let next = state.take_ready_job(Instant::now(), true, true).unwrap();
        assert_eq!(state.writing_quality.unwrap().chunk_index, index);
        assert_eq!(next.finish_reason(), Some(EndReason::Continued));
        assert_eq!(next.metrics().omitted_callbacks, 0);
        count += next.metrics().records;
        state.complete(next, Ok(()));
    }
    assert_eq!(count + state.buffer.as_ref().unwrap().metrics().records, 750);
    assert_eq!(state.match_quality().unwrap().chunk_index, 5);
    assert_eq!(state.spares.len(), 5);
    assert_eq!(state.status().free_buffers, 5);
    assert_eq!(state.status().pending_parts, 0);
    assert_eq!(state.status().records, 750);
    assert_eq!(configured_buffers(24, false).unwrap().0.payload_limit(), 12 * 1024 * 1024);
    assert_eq!(state.skipped, 0);
}

#[test]
fn streaming_resumes_a_rematch_after_the_writer_returns_a_spare() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    state.spares.push(Recording::new(512).unwrap());
    let observe = |state: &mut State, generation, update| {
        let mut frame = sample(now, generation, update);
        frame.local = super::super::recording::NO_LOCAL_FIGHTER;
        state.observe_objects(frame, now, &[], true, true);
    };
    for update in 1..=5 { observe(&mut state, 1, update); }
    let writing = state.take_ready_job(now, true, true).unwrap();
    state.ended(now);
    state.phase(true, now);
    observe(&mut state, 2, 1);
    assert_eq!(state.skipped, 1);
    state.complete(writing, Ok(()));
    observe(&mut state, 2, 2);
    let previous = state.take_ready_job(now, true, true).unwrap();
    assert_eq!(previous.generation(), Some(1));
    assert_eq!(previous.finish_reason(), Some(EndReason::Ended));
    let resumed = state.buffer.as_ref().unwrap();
    assert_eq!(resumed.generation(), Some(2));
    assert_eq!(resumed.metrics().records, 1);
    assert_eq!(resumed.metrics().omitted_callbacks, 1);
}

#[test]
fn rotation_preserves_missing_updates_across_chunks() {
    let now = Instant::now();
    let first = now - Duration::from_millis(5);
    let mut state = State::new(Recording::new(512).unwrap(), first);
    for update in 1..=4 { state.observe(sample(first, 1, update), first); }
    state.spares.push(Recording::new(512).unwrap());
    state.record_tick(Some(u32::MAX));
    let next = sample(now, 1, 9);
    state.rotate_chunk(&next, &[], true);
    assert_eq!(state.queued.front().unwrap().1.end_reason, Some(EndReason::Continued));
    state.observe(next, now);
    state.record_tick(Some(2));
    let quality = state.match_quality().unwrap();
    assert_eq!(quality.skipped_ticks, 2);
    assert_eq!(quality.longest_interval_us, 5_000);
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 4);
    let packet = &buffer.as_bytes()[super::super::recording::HEADER_LEN..];
    assert_eq!(packet[51], LossReason::UpdateDiscontinuity as u8);
    assert_eq!(u64::from_le_bytes(packet[75..83].try_into().unwrap()), 5);
    assert_eq!(u64::from_le_bytes(packet[83..91].try_into().unwrap()), 8);
    let packet = ControllerObservation {
        detached: true, captured: now - Duration::from_millis(2), mapped_captured: Some(now),
        index: 0, object: 0, update: 0, current: false,
        physical: Some(Default::default()), mapped: Some(Default::default()),
    };
    assert!(buffer.accepts_local_packet(&packet, now));
    assert!(!buffer.accepts_local_packet(&ControllerObservation {
        captured: first - Duration::from_millis(1), ..packet
    }, now));
    state.observe(sample(now, 1, 10), now);
    state.record_tick(Some(5));
    state.ended(now);
    let quality = state.match_quality().unwrap();
    assert_eq!(quality.skipped_ticks, 4);
    let buffer = state.buffer.as_mut().unwrap();
    seal_quality(buffer, quality);
    assert_eq!(tick_values(buffer.as_bytes()), [Some(2), Some(5)]);
    assert_eq!(buffer.metrics().gaps, 1);
    assert_eq!(u64::from_le_bytes(buffer.as_bytes()[136..144].try_into().unwrap()), 2);
    // A continuation must be independently decodable without its predecessor.
    use std::process::{Command, Stdio};
    let mut child = Command::new("python3").args(["-B", "-c", r#"
import sys
from workbench_battle import decode
summary = decode(sys.stdin.buffer.read())['summary']
assert summary['quality']['global_counter_skipped'] == '2'
assert summary['quality']['observation_coverage_complete'] == 'false'
"#]).current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/workbench_app"))
        .stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
}

#[test]
fn rotation_preserves_truncated_quality() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    for update in 1..=7 { state.observe(sample(now, 1, update), now); }
    assert!(state.buffer.as_ref().unwrap().truncated());
    state.spares.push(Recording::new(512).unwrap());
    state.rotate_chunk(&sample(now, 1, 8), &[], true);
    let (buffer, quality) = state.queued.front().unwrap();
    assert_eq!(quality.end_reason, buffer.finish_reason());
    assert_eq!(quality.end_reason, Some(EndReason::Continued));
    assert_ne!(buffer.as_bytes()[13] & 8, 0);
    assert!(quality.metrics.dropped_on_full > 0);
}

#[test]
fn unavailable_kind_seven_geometry_retains_the_detail_batch() {
    let now = Instant::now();
    for availability in 2..=4 {
        let mut state = State::new(Recording::new(4096).unwrap(), now);
        state.observe(sample(now, 1, 1), now);
        let mut unavailable = geometry(now, 1);
        unavailable.kind = 7;
        unavailable.availability = availability;
        enrich_state(&mut state, sample(now, 1, 1), Details { queries: &[query(now, 1)], geometry: &[unavailable], ..Default::default() });
        let buffer = state.buffer.as_ref().unwrap();
        assert!(buffer.details_attached(1, 1));
        assert_eq!(buffer.metrics().omitted_queries, 0);
        assert_eq!(buffer.metrics().omitted_callbacks, 0);
    }
    let mut invalid = geometry(now, 1);
    invalid.kind = 7;
    let mut buffer = Recording::new(4096).unwrap();
    buffer.begin(&sample(now, 1, 1)).unwrap();
    buffer.append(&sample(now, 1, 1)).unwrap();
    assert!(matches!(buffer.attach_details(1, 1, &[], &[], Default::default(), &[invalid],
        Default::default()), Err(RecordingError::InvalidObservation)));
    invalid.availability = 2;
    invalid.floats[6] = 1.;
    assert!(matches!(buffer.attach_details(1, 1, &[], &[], Default::default(), &[invalid],
        Default::default()), Err(RecordingError::InvalidObservation)));
}

fn tick_values(bytes: &[u8]) -> Vec<Option<u32>> {
    let mut remaining = &bytes[super::super::recording::HEADER_LEN..];
    let mut ticks = Vec::new();
    while !remaining.is_empty() {
        ticks.push((remaining[32] & 16 != 0).then(|| u32::from_le_bytes(remaining[37..41].try_into().unwrap())));
        let length = u32::from_le_bytes(remaining[..4].try_into().unwrap()) as usize;
        assert!((super::super::recording::RECORD_BASE_LEN..=remaining.len()).contains(&length),
            "invalid recording length {length} at record {}", ticks.len());
        remaining = &remaining[length..];
    }
    ticks
}

fn quality_report(bytes: &[u8], quality: MatchQuality) -> String {
    use std::fmt::Write;
    let metrics = quality.metrics;
    let mut records = bytes.get(super::super::recording::HEADER_LEN..).unwrap_or_default();
    let header_u64 = |offset| bytes.get(offset..offset + 8)
        .map(|field| u64::from_le_bytes(field.try_into().unwrap()));
    let mut count = 0;
    let mut previous = None;
    while let Some(prefix) = records.get(..4) {
        let length = u32::from_le_bytes(prefix.try_into().unwrap()) as usize;
        if length < super::super::recording::RECORD_BASE_LEN || length > records.len() { break; }
        let generation = u64::from_le_bytes(records[4..12].try_into().unwrap());
        let update = u64::from_le_bytes(records[12..20].try_into().unwrap());
        let elapsed = u64::from_le_bytes(records[20..28].try_into().unwrap());
        if generation != quality.generation
            || previous.is_some_and(|(last_update, last_elapsed)| update <= last_update || elapsed < last_elapsed)
        {
            break;
        }
        previous = Some((update, elapsed));
        records = &records[length..];
        count += 1;
    }
    let framing_valid = bytes.starts_with(&super::super::recording::MAGIC)
        && bytes.get(8..10) == Some(super::super::recording::VERSION.to_le_bytes().as_slice())
        && bytes.get(10..12) == Some((super::super::recording::HEADER_LEN as u16).to_le_bytes().as_slice())
        && header_u64(32) == Some(quality.generation)
        && header_u64(40) == Some(count) && header_u64(48) == Some(bytes.len() as u64)
        && records.is_empty() && count == metrics.records && count > 0;
    let authoritative_result = bytes.get(13).is_some_and(|flags| flags & (1 << 4) != 0);
    let lossy_or_incomplete = bytes.get(13).is_none_or(|flags| flags & 0b0110_1100 != 0);
    let loss_reasons = bytes.get(15).copied().unwrap_or_default();
    let loss_domains = bytes.get(121).copied().unwrap_or_default();
    // Uninstrumented describes excluded scope, not loss within the capture profile.
    let capture_loss_reasons = loss_reasons & !(1 << (LossReason::Uninstrumented as u8 - 1));
    let coverage_complete = quality.skipped_ticks == 0 && framing_valid && !lossy_or_incomplete && capture_loss_reasons == 0
        && quality.end_reason == Some(EndReason::Ended)
        && metrics.omitted_callbacks == 0 && metrics.gaps == 0 && metrics.dropped_on_full == 0
        && metrics.missing_fighters == 0 && quality.unresolved_roster_entries == 0
        && quality.missing_roster_observations == 0 && quality.missing_stage_observations == 0
        && quality.incomplete_fighters == 0 && quality.stale == 0 && quality.duplicate_updates == 0
        && quality.out_of_order == 0 && metrics.omitted_queries == 0 && metrics.omitted_controllers == 0
        && metrics.omitted_unavailable_queries == 0;
    let mut report = String::new();
    // Preserve the existing report fields for single-file matches.
    report.push_str("part=1\ncontinues=false\n");
    let _ = writeln!(report, "generation={}\nend_reason={:?}\nauthoritative_result={}\nframing_valid={}\nobservation_coverage_complete={}\ndeterministic_replay=unverified\nsimulation_frame_clock=unavailable",
        quality.generation, quality.end_reason, authoritative_result, framing_valid, coverage_complete);
    let _ = writeln!(report, "loss_reason_mask={loss_reasons:#04x}\nloss_domain_mask={loss_domains:#04x}");
    let counters = [
        ("supplemental_detail_stride", 1),
        ("retained_observations", metrics.records),
        ("global_counter_skipped", quality.skipped_ticks),
        ("fighter_callback_observations", quality.fighter_callback_observations),
        ("omitted_observations", metrics.omitted_callbacks),
        ("capture_gaps", metrics.gaps),
        ("gap_microseconds", metrics.gap_microseconds),
        ("longest_capture_interval_us", quality.longest_interval_us),
        ("buffer_full_drops", metrics.dropped_on_full),
        ("missing_fighter_samples", metrics.missing_fighters),
        ("unresolved_roster_entries", quality.unresolved_roster_entries),
        ("missing_roster_observations", quality.missing_roster_observations),
        ("missing_stage_observations", quality.missing_stage_observations),
        ("incomplete_fighter_states", quality.incomplete_fighters),
        ("stale_observations", quality.stale),
        ("duplicate_update_ids", quality.duplicate_updates),
        ("out_of_order_observations", quality.out_of_order),
        ("omitted_queries", metrics.omitted_queries),
        ("unavailable_queries", metrics.omitted_unavailable_queries),
        ("omitted_controller_packets", metrics.omitted_controllers),
    ];
    for (name, value) in counters { let _ = writeln!(report, "{name}={value}"); }
    report
}
