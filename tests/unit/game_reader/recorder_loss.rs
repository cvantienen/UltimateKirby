use super::*;
fn sample(now: Instant, generation: u64, update: u64) -> MatchSample {
    MatchSample { generation, update, captured: now, local: 1, context: Default::default(), stage_id: None,
        roster_ids: [None; 16], fighters: [None; 16] }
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
        let (buffer, spare) = configured_buffers(mib).unwrap();
        let bytes = mib as usize * 1024 * 1024;
        assert_eq!(buffer.payload_limit() + spare.payload_limit(), bytes);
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
    state.spare = Some(Recording::new(512).unwrap());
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
    state.spare = Some(Recording::new(4096).unwrap());
    // Wrap, lose the counter, then reset it backwards and resume normally.
    let ticks = [Some(u32::MAX), Some(2), None, Some(100), Some(1), Some(2)];
    for (i, tick) in ticks.into_iter().enumerate() {
        state.observe(sample(now, 1, i as u64 + 1), now);
        state.record_tick(tick);
    }
    assert!(state.queued.is_none());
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
    state.spare = Some(Recording::new(4096).unwrap());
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
    assert!(state.spare.is_some());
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
fn streaming_hands_off_only_one_sealed_chunk_and_preserves_the_active_match() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    state.spare = Some(Recording::new(512).unwrap());
    state.observe(sample(now, 7, 1), now);
    state.rotate_chunk(&sample(now, 7, 2), true);
    assert!(state.queued.is_none(), "below the rotation threshold");
    for update in 2..=4 { state.observe(sample(now, 7, update), now); }
    state.rotate_chunk(&sample(now, 8, 5), true);
    assert!(state.queued.is_none(), "generation changed");

    let bytes = state.buffer.as_ref().unwrap().as_bytes().len();
    state.rotate_chunk(&sample(now, 7, 5), true);
    state.rotate_chunk(&sample(now, 7, 6), true);
    assert_eq!(state.last_observed_update, Some(4));
    assert_eq!(state.last_capture, Some(now));
    assert!(state.spare.is_none());
    assert!(state.take_ready_job(now, true, false).is_none());
    let sealed = state.take_ready_job(now, true, true).unwrap();
    assert_eq!(sealed.finish_reason(), Some(EndReason::Interrupted));
    assert_eq!(sealed.generation(), Some(7));
    assert_eq!(sealed.as_bytes().len(), bytes);
    assert_eq!(state.writing_quality.unwrap().generation, 7);
    assert_eq!(state.buffer.as_ref().unwrap().generation(), Some(7));
    assert!(state.buffer.as_ref().unwrap().is_active());
    assert!(state.take_ready_job(now, true, true).is_none());
}

#[test]
fn rotation_preserves_missing_updates_across_chunks() {
    let now = Instant::now();
    let first = now - Duration::from_millis(5);
    let mut state = State::new(Recording::new(512).unwrap(), first);
    for update in 1..=4 { state.observe(sample(first, 1, update), first); }
    state.spare = Some(Recording::new(512).unwrap());
    state.record_tick(Some(u32::MAX));
    let next = sample(now, 1, 9);
    state.rotate_chunk(&next, true);
    assert_eq!(state.queued.as_ref().unwrap().1.end_reason, Some(EndReason::Interrupted));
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
}

#[test]
fn rotation_preserves_truncated_quality() {
    let now = Instant::now();
    let mut state = State::new(Recording::new(512).unwrap(), now);
    for update in 1..=7 { state.observe(sample(now, 1, update), now); }
    assert!(state.buffer.as_ref().unwrap().truncated());
    state.spare = Some(Recording::new(512).unwrap());
    state.rotate_chunk(&sample(now, 1, 8), true);
    let (buffer, quality) = state.queued.as_ref().unwrap();
    assert_eq!(quality.end_reason, buffer.finish_reason());
    assert_eq!(quality.end_reason, Some(EndReason::Truncated));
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
