use super::*;
fn sample(now: Instant, generation: u64, update: u64) -> MatchSample {
    MatchSample { generation, update, captured: now, local: 1, stage_id: None,
        roster_ids: [None; 16], fighters: [None; 16] }
}
#[test]
fn atomic_contention_retains_update_once_and_never_crosses_generation() {
    let now = Instant::now();
    let service = Service { state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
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
    let service = Service { state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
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
