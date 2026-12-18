use super::*;
fn sample(now: Instant, generation: u64, update: u64) -> MatchSample {
    MatchSample { generation, update, captured: now, local: 1, stage_id: None,
        roster_ids: [None; 16], fighters: [None; 16] }
}
#[test]
fn atomic_contention_retains_update_once_and_never_crosses_generation() {
    let now = Instant::now();
    let service = Service { lifecycle: AtomicU64::new(ACTIVE), state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
        losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.contend(&sample(now, 1, 2), 0, 0, 1);
    service.contend(&sample(now, 2, 9), 5, 1, 2 | 4);
    service.drain(&mut state);
    state.observe(sample(now, 1, 3), now);
    state.ended(now);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 1);
    assert_eq!(buffer.metrics().omitted_queries, 0);
    assert_eq!(buffer.bytes()[15] & 1, 1);
    let packet = &buffer.bytes()[128..];
    assert_eq!(u16::from_le_bytes(packet[49..51].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(packet[71..79].try_into().unwrap()), 2);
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
    assert_eq!(buffer.bytes()[15], (1 << 1) | (1 << 6));
    let first = &buffer.bytes()[128..];
    assert_eq!(u16::from_le_bytes(first[49..51].try_into().unwrap()), 7);
    let offset = u32::from_le_bytes(first[..4].try_into().unwrap()) as usize;
    let second = &first[offset..];
    assert_eq!(second[47], 7);
    assert_eq!(u16::from_le_bytes(second[49..51].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(second[71..79].try_into().unwrap()), 2);
    assert_eq!(u64::from_le_bytes(second[79..87].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(second[87..95].try_into().unwrap()), 0);
}
#[test]
fn atomic_queue_exhaustion_reports_unlocated_lower_bound() {
    let now = Instant::now();
    let service = Service { lifecycle: AtomicU64::new(ACTIVE), state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
        losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
    for update in 1..=9 { service.contend(&sample(now, 2, update), 0, 0, 1); }
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.drain(&mut state);
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 0);
    let packet = &buffer.bytes()[128..];
    assert_eq!(u16::from_le_bytes(packet[49..51].try_into().unwrap()), 8);
    assert_eq!(u64::from_le_bytes(packet[55..63].try_into().unwrap()), 1);
}

#[test]
fn configured_budget_is_the_reserved_payload_limit() {
    for mib in [1, 18, 24] {
        let (buffer, spare) = configured_buffers(mib).unwrap();
        let bytes = mib as usize * 1024 * 1024;
        let index = (bytes / 2 / 256) * std::mem::size_of::<Option<u32>>();
        assert_eq!(buffer.payload_limit() + spare.payload_limit() + 2 * index, bytes);
        assert!(buffer.allocated_capacity() >= buffer.payload_limit());
        assert!(buffer.allocated_capacity() <= buffer.payload_limit() + 4096);
    }
    assert!(configured_buffers(0).is_err());
    assert!(configured_buffers(25).is_err());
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
    enrich_state(&mut state, sample(now, 1, 1), &[query(now, 1)], &[], Default::default(), &[], Default::default());
    let retained = state.buffer.as_ref().unwrap().bytes().to_vec();
    enrich_state(&mut state, sample(now, 1, 1), &[], &[], Default::default(), &[], Default::default());
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_callbacks, 0);
    enrich_state(&mut state, sample(now, 1, 1), &[query(now, 1)], &[], Default::default(), &[geometry(now, 1)], Default::default());
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.metrics().omitted_callbacks, 1);
    assert_eq!(buffer.metrics().omitted_queries, 1);
    assert_eq!(buffer.metrics().records, 1);
    assert!(buffer.bytes().len() > retained.len());
    assert_eq!(buffer.bytes()[15] & 2, 2);
    assert_eq!(buffer.bytes()[121] & (2 | 8), 2 | 8);
    // Query/coverage/geometry coverage from the first poll remain untouched.
    assert_eq!(&buffer.bytes()[169..retained.len()], &retained[169..]);
}

#[test]
fn rejected_geometry_reports_count_time_and_coverage_without_wrong_update() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    let mut detail = geometry(now, 2);
    detail.availability = 0;
    enrich_state(&mut state, sample(now, 1, 1), &[], &[], Default::default(), &[detail],
        super::super::recording::GeometryCoverage { dropped: 3, unavailable: 2, deduplicated: 0 });
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.bytes()[121] & 8, 8);
    let packet = &buffer.bytes()[128..];
    assert_eq!(packet[48] & 8, 8);
    let known = u16::from_le_bytes(packet[49..51].try_into().unwrap());
    assert_eq!(known & 2, 0);
    assert_eq!(known & 4, 4);
    assert_eq!(u64::from_le_bytes(packet[55..63].try_into().unwrap()), 1);
    assert_eq!(buffer.bytes()[15] & 8, 8);
    assert_eq!(buffer.metrics().omitted_queries, 0);
}

#[test]
fn retained_geometry_reports_dropped_and_unavailable_details() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    enrich_state(&mut state, sample(now, 1, 1), &[], &[], Default::default(), &[geometry(now, 1)],
        super::super::recording::GeometryCoverage { dropped: 2, unavailable: 1, deduplicated: 0 });
    let buffer = state.buffer.as_ref().unwrap();
    assert!(buffer.details_attached(1, 1));
    let reasons = (1 << (LossReason::QueueOverflow as u8 - 1)) | (1 << (LossReason::Invalid as u8 - 1));
    assert_eq!(buffer.bytes()[15] & reasons, reasons);
    assert_eq!(buffer.bytes()[121] & 8, 8);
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
    assert_eq!(state.buffer.as_ref().unwrap().bytes()[15] & (1 << 6), 1 << 6);
}

#[test]
fn contended_geometry_preserves_detail_and_overflow_counts() {
    let now = Instant::now();
    let service = Service { lifecycle: AtomicU64::new(ACTIVE), state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
        losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 1, 1), now);
    service.contend_details(&sample(now, 1, 1), 0, 0, Default::default(), 2,
        super::super::recording::GeometryCoverage { dropped: 3, unavailable: 1, deduplicated: 0 });
    service.drain(&mut state);
    let buffer = state.buffer.as_ref().unwrap();
    assert_eq!(buffer.bytes()[121] & 8, 8);
    assert_eq!(u64::from_le_bytes(buffer.bytes()[183..191].try_into().unwrap()), 2);
    assert_eq!(buffer.bytes()[15] & 8, 8);
}

#[test]
fn contended_end_discards_old_packets_and_losses_before_new_match() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(4096).unwrap(), now);
    state.observe(sample(now, 1, 1), now);
    let mut packets = LOCAL_PACKETS.lock().unwrap();
    packets.push(super::super::local_packets::Packet { fence: (1, 1),
        observation: super::super::recording::ControllerObservation {
            detached: false, mapped_captured: None, index: 0, object: 1, update: 1,
            captured: now, current: false, physical: None, mapped: None } });
    PACKET_CONTENTION.store(3, Ordering::Relaxed);
    state.ended(now);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_controllers, 3);
    assert_eq!(state.buffer.as_ref().unwrap().bytes()[13] & 64, 64);
    drop(packets);
    let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
    state.complete(buffer, Ok(()));
    state.observe(sample(now, 2, 1), now);
    enrich_state(&mut state, sample(now, 2, 1), &[], &[], Default::default(), &[], Default::default());
    assert_eq!(state.buffer.as_ref().unwrap().metrics().omitted_controllers, 0);
    assert!(LOCAL_PACKETS.lock().unwrap().drain(None, now).0.iter().all(Option::is_none));
    assert_eq!(PACKET_CONTENTION.load(Ordering::Relaxed), 0);
}

#[test]
fn contended_result_survives_idle_and_a_new_active_callback() {
    let now = Instant::now();
    let service = Service { lifecycle: AtomicU64::new(ACTIVE),
        state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
        losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
    let mut state = service.state.lock().unwrap();
    state.observe(sample(now, 7, 1), now);
    service.signal(ENDED | IDLE | 5);
    service.signal(INTERRUPTED);
    service.signal(ACTIVE);
    service.apply_events(&mut state);
    assert!(service.active());
    assert_eq!(state.buffer.as_ref().unwrap().bytes()[120], 5);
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
    let report = quality_report(buffer.bytes(), quality);
    assert!(report.contains("framing_valid=true"));
    assert!(report.contains("missing_roster_observations=1"));
    assert!(report.contains("observation_coverage_complete=false"));

    let mut damaged = buffer.bytes().to_vec();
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
    assert!(quality_report(buffer.bytes(), quality).contains("observation_coverage_complete=true"));
    buffer.note_geometry_loss(7, super::super::recording::GeometryCoverage {
        dropped: 1, unavailable: 0, deduplicated: 0 });
    assert!(quality_report(buffer.bytes(), quality).contains("observation_coverage_complete=false"));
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
    state.spare = Some(Recording::new(512).unwrap());
    let mut update = 1;
    loop {
        let observation = sample(now, 7, update);
        state.observe(observation, now);
        if state.capture_action(&observation) == CaptureAction::Suspended { break; }
        update += 1;
        assert!(update < 100);
    }
    let bytes = state.buffer.as_ref().unwrap().bytes().to_vec();
    assert!(state.buffer.as_ref().unwrap().truncated());
    state.observe(sample(now, 7, update + 1), now);
    let header = super::super::recording::HEADER_LEN;
    assert_eq!(&state.buffer.as_ref().unwrap().bytes()[header..], &bytes[header..]);
    assert_eq!(state.buffer.as_ref().unwrap().metrics().records, 10);
    assert!(state.queued.is_none());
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
    state.spare = Some(Recording::new(4096).unwrap());
    state.observe(sample(now, 1, 1), now);
    state.ended(now);
    let first = state.take_job(now + SAVE_GRACE, false).unwrap();
    let bytes = first.bytes().to_vec();
    state.complete(first, Err(SaveError::Io(std::io::ErrorKind::Interrupted.into())));
    let later = Instant::now() + Duration::from_secs(6);
    state.phase(true, now);
    assert!(state.take_job(later, false).is_none());
    state.phase(false, now);
    assert!(state.take_job(later, true).is_none());
    let retry = state.take_job(later, false).unwrap();
    assert_eq!(retry.bytes(), bytes);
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
    assert!(!clock.duplicate(4));
    assert_eq!(clock.poll(Some(4), at(69)), Some(4));
    clock.commit(4);
    assert!(clock.duplicate(4));
    assert_eq!(clock.poll(Some(7), at(119)), Some(7));
    assert!(!clock.duplicate(7));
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
    let mut buffer = Recording::with_ticks(512 * 1024).unwrap();
    let now = Instant::now();
    buffer.begin(&sample(now, 1, 1)).unwrap();
    for (i, tick) in [None, Some(u32::MAX), Some(0), Some(3), None, Some(1)].into_iter().enumerate() {
        buffer.append(&sample(now, 1, i as u64 + 1)).unwrap();
        buffer.record_tick(tick);
    }
    assert_eq!(buffer.ticks().len() as u64, buffer.metrics().records);
    let mut report = String::new();
    append_ticks(&mut report, buffer.ticks());
    assert!(report.contains("global_counter_by_record=-,4294967295,0,3,-,1"));
    assert!(report.contains("fallback_records=2"));
    buffer.reset();
    assert!(buffer.ticks().is_empty());
}

#[test]
fn counter_gap_is_charged_once_and_fallback_breaks_continuity() {
    let now = Instant::now();
    let mut state = State::new(Recording::with_ticks(4096).unwrap(), now);
    state.spare = Some(Recording::with_ticks(4096).unwrap());
    for (i, tick) in [Some(u32::MAX), Some(2), None, Some(100)].into_iter().enumerate() {
        state.observe(sample(now, 1, i as u64 + 1), now);
        state.record_tick(tick);
    }
    assert!(state.queued.is_none());
    let last = state.buffer.as_ref().unwrap();
    assert_eq!(last.ticks(), &[Some(u32::MAX), Some(2), None, Some(100)]);
    let report = quality_report(last.bytes(), state.match_quality().unwrap());
    assert!(report.contains("global_counter_skipped=2"));
}

#[test]
fn immediate_rematch_uses_spare_and_saves_both_in_order_after_retry() {
    let now = Instant::now();
    let mut state = State::new(Recording::with_ticks(4096).unwrap(), now);
    state.spare = Some(Recording::with_ticks(4096).unwrap());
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
        assert_eq!(job.bytes()[120], generation as u8);
        assert_eq!(job.ticks(), &[Some(generation as u32)]);
        assert_eq!(state.writing_quality.unwrap().generation, generation);
        state.complete(job, Ok(()));
    }
    assert_eq!(state.status().saved, 2);
    assert!(!state.status().pending);
    assert!(state.spare.is_some());
}
