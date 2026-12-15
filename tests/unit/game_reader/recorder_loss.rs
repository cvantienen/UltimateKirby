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
        let buffer = configured_buffer(mib).unwrap();
        assert_eq!(buffer.payload_limit(), mib as usize * 1024 * 1024);
        assert!(buffer.allocated_capacity() >= buffer.payload_limit());
        assert!(buffer.allocated_capacity() <= buffer.payload_limit() + 4096);
    }
    assert!(configured_buffer(0).is_err());
    assert!(configured_buffer(25).is_err());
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
