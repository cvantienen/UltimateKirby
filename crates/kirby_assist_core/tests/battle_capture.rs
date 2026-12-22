//! Execute the production recorder transaction with copied native boundary fixtures.
#![allow(dead_code)]
use std::sync::atomic::AtomicUsize;

#[path = "../../../src/game_reader/sampling.rs"]
mod sampling;
#[allow(unused_imports)]
#[path = "../../../src/game_reader/recording.rs"]
mod recording;
#[path = "../../../src/game_reader/battle_capture.rs"]
mod battle_capture;

mod frame_clock {
    thread_local! { pub static TICK: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
    pub fn counter() -> Option<u32> { TICK.get() }
}
mod recorder {
    thread_local! { pub static TAIL: std::cell::Cell<Option<(u64, u64, u64)>> = const { std::cell::Cell::new(None) }; }
    pub fn unread_tail(generation: u64, first: u64, last: u64) {
        assert!(TAIL.replace(Some((generation, first, last))).is_none());
    }
    thread_local! { pub static LAST_COUNTER: std::cell::Cell<(Option<u32>, Option<u32>)> = const { std::cell::Cell::new((None, None)) }; }
    pub enum CaptureAction { Enrich, Retry, Backpressure, Suspended }
    thread_local! { pub static FULL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    pub fn enabled() -> bool { true }
    pub fn phase(_: bool) {}
    pub fn ended(_: Option<super::recording::MatchResult>) {}
    pub fn observe(_: super::sampling::MatchSample, _: &[super::sampling::ObjectSample], _: u64, _: bool, tick: Option<u32>, observed: Option<u32>) -> CaptureAction {
        LAST_COUNTER.set((tick, observed));
        if FULL.get() { CaptureAction::Backpressure } else { CaptureAction::Enrich }
    }
    pub fn enrich(_: super::sampling::MatchSample, _: &[super::recording::QueryObservation], _: &[super::recording::ControllerObservation], _: super::recording::Coverage, _: &[super::recording::GeometryObservation], _: super::recording::GeometryCoverage) {
        super::CROSSED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
mod native { pub fn stage_id() -> i32 { 1 } }
mod reader {
    thread_local! { pub static CHANGING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    pub struct SampleLease;
    impl SampleLease { pub fn install(_: Option<super::sampling::MatchSample>) -> Self { Self } }
    use super::sampling::{FighterSample, MatchSample, CAPACITY};
    pub struct Reader { pub tick: Option<u32> }
    impl Reader {
        pub fn clear() {}
        pub fn read(&mut self, _: Option<i32>) -> Option<(MatchSample, u64)> {
            let mut fighter = FighterSample::identity_only(1, 0, 0);
            fighter.situation = 0;
            fighter.motion = 1;
            fighter.rate = 1.;
            fighter.additional.readiness.status_changing = Some(CHANGING.get());
            let mut fighters = [None; CAPACITY];
            fighters[0] = Some(fighter);
            let mut roster_ids = [None; CAPACITY];
            roster_ids[0] = Some(1);
            Some((MatchSample { fighters, roster_ids, generation: 0, update: 0, local: u32::MAX,
                captured: std::time::Instant::now(), context: Default::default(), stage_id: Some(1) }, 0))
        }
    }
    pub fn timing_matches(_: &FighterSample) -> bool { true }
}
mod objects {
    pub fn collect(_: &mut Vec<super::sampling::ObjectSample>) {}
}
mod queries {
    pub struct RecordingCapture;
    impl RecordingCapture { pub fn enter() -> Self { Self } }
    pub fn capture_recording_details(_: &super::sampling::MatchSample) {
        if super::CHANGE_TICK.get() {
            super::frame_clock::TICK.set(Some(5));
        }
    }
    pub fn finish(_: super::sampling::MatchSample) { super::FINISHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
}
mod live {
    pub mod observations {
        thread_local! {
            pub static ACTIVE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(Some(true)) };
            pub static RESULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        pub fn recording_result() -> Option<bool> { Some(RESULT.get()) }
        pub fn recording_match_result() -> Option<crate::recording::MatchResult> { None }
        pub fn recording_active() -> Option<bool> { ACTIVE.get() }
        pub fn roster_with_missing_entries() -> Option<([Option<u32>; 16], u64)> {
            let mut ids = [None; 16]; ids[0] = Some(1); Some((ids, 0))
        }
        pub fn fighter_stock_count(_: u32) -> Option<u64> { Some(3) }
    }
}
static FINISHED: AtomicUsize = AtomicUsize::new(0);
static CROSSED: AtomicUsize = AtomicUsize::new(0);
thread_local! { static CHANGE_TICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
