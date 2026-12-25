use super::*;
use crate::{frame_clock::TICK, live::observations::{ACTIVE, RESULT}, transport::{DROPS, ENDS, FAILURES, FRAMES, FULL, SESSION}};

fn observe(tick: Option<u32>, mapper: bool) {
    unsafe { pulse(mapper, &mut Reader { tick }) };
}

#[test]
fn warmup_transition_and_repeated_callbacks_never_duplicate_ticks() {
    TICK.set(Some(0));
    observe(None, true);
    observe(None, false);
    assert!(FRAMES.with(|f| f.borrow().is_empty()));
    crate::reader::CHANGING.set(true);
    observe(Some(0), true);
    crate::reader::CHANGING.set(false);
    observe(Some(0), false);
    ACTIVE.set(None);
    observe(Some(0), true);
    assert_eq!(packet_fence(), None);
    ACTIVE.set(Some(true));
    observe(Some(0), false);
    let generation = packet_fence().unwrap().0;
    TICK.set(Some(1));
    observe(Some(1), true);
    assert_eq!(FRAMES.take(), [(1, generation, 1, 0), (1, generation, 2, 1)]);
}

#[test]
fn repeated_unknown_scene_counts_once_and_does_not_invent_results() {
    ACTIVE.set(None);
    for _ in 0..60 { observe(None, true); }
    assert_eq!(FAILURES.get(), 0);
    ACTIVE.set(Some(true));
    TICK.set(Some(2));
    observe(Some(2), true);
    ACTIVE.set(None);
    for _ in 0..60 { observe(Some(2), false); }
    assert_eq!(FAILURES.get(), 1);
    assert_eq!(packet_fence(), None);
    assert!(ENDS.take().is_empty());
}

#[test]
fn missed_intermission_cannot_join_distinct_stages() {
    TICK.set(Some(3));
    observe(Some(3), true);
    let first = packet_fence().unwrap().0;
    crate::native::STAGE.set(2);
    TICK.set(Some(4));
    observe(Some(4), false);
    let second = packet_fence().unwrap().0;
    assert_ne!(first, second);
    assert_eq!(ENDS.take(), [(1, first, None)]);
    assert_eq!(FRAMES.take(), [(1, first, 1, 3), (1, second, 1, 4)]);
}

#[test]
fn a_stale_tick_cannot_end_the_previous_battle() {
    TICK.set(Some(3));
    observe(Some(3), true);
    let first = packet_fence().unwrap().0;
    crate::native::STAGE.set(2);
    TICK.set(Some(5));
    observe(Some(4), false);
    assert!(ENDS.take().is_empty());
    assert_eq!(packet_fence(), None);
    crate::native::STAGE.set(1);
    observe(Some(5), true);
    assert_eq!(packet_fence().unwrap().0, first);
}

#[test]
fn a_crossed_tick_is_not_committed_or_enriched() {
    TICK.set(Some(4));
    crate::CHANGE_TICK.set(true);
    observe(Some(4), false);
    assert_eq!(packet_fence(), None);
    assert_eq!(FAILURES.get(), 1);
    assert!(FRAMES.take().is_empty());
    crate::CHANGE_TICK.set(false);
    observe(Some(5), true);
    assert_eq!(FRAMES.take(), [(1, packet_fence().unwrap().0, 1, 5)]);
}

#[test]
fn reconnect_and_verified_results_fence_a_new_generation() {
    TICK.set(Some(9));
    observe(Some(9), true);
    let first = packet_fence().unwrap();
    SESSION.set(0);
    assert_eq!(packet_fence(), None);
    observe(Some(9), true);
    SESSION.set(2);
    observe(Some(9), false);
    let next = packet_fence().unwrap();
    assert_ne!(first.0, next.0);
    assert_eq!(FRAMES.take(), [(1, first.0, 1, 9), (2, next.0, 1, 9)]);
    RESULT.set(true);
    observe(None, true);
    observe(None, false);
    assert_eq!(packet_fence(), None);
    assert_eq!(ENDS.take(), [(2, next.0, Some(5))]);
    RESULT.set(false);
    observe(Some(9), true);
    let third = packet_fence().unwrap();
    assert_ne!(next.0, third.0);
    ACTIVE.set(Some(false));
    observe(None, true);
    assert!(ENDS.take().is_empty());
    CAPTURE.with_borrow_mut(|c| c.ending = Some(std::time::Instant::now() - std::time::Duration::from_secs(4)));
    observe(None, true);
    assert_eq!(ENDS.take(), [(2, third.0, None)]);
}

#[test]
fn idle_then_incomplete_rankings_retry_without_reopening_packet_fence() {
    use crate::live::observations::RANKED;
    TICK.set(Some(7));
    observe(Some(7), true);
    let generation = packet_fence().unwrap().0;
    ACTIVE.set(Some(false));
    observe(None, true);
    RESULT.set(true);
    RANKED.set(false);
    observe(None, false);
    assert!(ENDS.take().is_empty());
    assert_eq!(packet_fence(), None);
    RANKED.set(true);
    FULL.set(true);
    observe(None, true);
    assert!(ENDS.take().is_empty());
    FULL.set(false);
    RANKED.set(false);
    RESULT.set(false);
    observe(None, false);
    assert_eq!(ENDS.take(), [(1, generation, Some(5))]);
}

#[test]
fn a_full_queue_drops_once_and_does_not_suspend_or_repeat_the_tick() {
    TICK.set(Some(40));
    FULL.set(true);
    observe(Some(40), true);
    FULL.set(false);
    observe(Some(40), false);
    assert_eq!(DROPS.get(), 1);
    assert!(FRAMES.take().is_empty());
    TICK.set(Some(41));
    observe(Some(41), false);
    assert_eq!(FRAMES.take(), [(1, packet_fence().unwrap().0, 2, 41)]);
}

#[test]
fn mapper_packets_are_drained_once_only_in_their_session() {
    use crate::recording::{ControllerObservation, ControllerState, LocalPacket};
    TICK.set(Some(1));
    observe(Some(1), true);
    let now = std::time::Instant::now();
    let packet = LocalPacket {
        fence: packet_fence().unwrap(),
        observation: ControllerObservation {
            detached: true, index: 0, object: 0, update: 0, current: false,
            captured: now, mapped_captured: Some(now),
            physical: Some(ControllerState::default()), mapped: Some(ControllerState::default()),
        },
    };
    recorder::local_packet(packet);
    TICK.set(Some(2));
    observe(Some(2), true);
    let has_packet = || crate::transport::LAST_FRAME.with_borrow(|bytes| bytes[13] & 1 != 0);
    assert!(has_packet());
    TICK.set(Some(3));
    observe(Some(3), false);
    assert!(!has_packet());
    recorder::local_packet(packet);
    SESSION.set(2);
    observe(Some(3), true);
    assert!(!has_packet());
}
