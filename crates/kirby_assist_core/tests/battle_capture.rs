//! Execute the production recorder transaction with copied native boundary fixtures.
#![allow(dead_code)]
use std::sync::atomic::AtomicUsize;

#[path = "../../../src/game_reader/sampling.rs"]
mod sampling;
#[path = "../../../src/game_reader/recording.rs"]
mod recording;
#[path = "../../../src/game_reader/capture_profile.rs"]
mod capture_profile;
#[path = "../../../src/game_reader/battle_capture.rs"]
mod battle_capture;

#[path = "../../../src/game_reader/frame_clock.rs"]
mod frame_clock;
mod recorder {
    pub(crate) use super::frame_clock;
    pub enum CaptureAction { Enrich, Retry, Suspended }
    pub fn enabled() -> bool { true }
    pub fn phase(_: bool) {}
    pub fn ended(_: Option<super::recording::MatchResult>) {}
    pub fn observe(_: super::sampling::MatchSample, _: &[super::sampling::ObjectSample], _: u64, _: bool, _: Option<u32>) -> CaptureAction { CaptureAction::Enrich }
    pub fn enrich(_: super::sampling::MatchSample, _: &[super::recording::QueryObservation], _: &[super::recording::ControllerObservation], _: super::recording::Coverage, _: &[super::recording::GeometryObservation], _: super::recording::GeometryCoverage) {
        super::CROSSED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
mod native { pub fn stage_id() -> i32 { 1 } }
mod baseline {
    pub struct NativeSource;
    impl NativeSource { pub fn for_recording() -> Self { Self } }
    impl super::sampling::Source for NativeSource {
        fn fighter(&mut self, id: u32) -> Option<super::sampling::FighterSample> {
            let mut fighter = super::sampling::FighterSample::identity_only(id, 0, 0);
            fighter.situation = 0;
            fighter.motion = 1;
            fighter.rate = 1.;
            Some(fighter)
        }
    }
    pub fn recording_timing_matches(_: &super::sampling::FighterSample) -> bool { true }
}
mod objects {
    pub fn collect_if_requested(_: bool) -> [Option<super::sampling::ObjectSample>; 32] { [None; 32] }
    pub fn publish(_: &super::sampling::MatchSample, _: [Option<super::sampling::ObjectSample>; 32]) {}
}
mod cached {
    pub struct SampleLease;
    impl SampleLease { pub fn install(_: Option<super::sampling::MatchSample>) -> Self { Self } }
    pub fn complete() -> bool { true }
}
mod queries {
    pub struct RecordingCapture;
    impl RecordingCapture { pub fn enter() -> Self { Self } }
    pub struct CaptureLease;
    impl CaptureLease { pub fn acquire() -> Self { Self } }
    pub fn capture_recording_details(_: &super::sampling::MatchSample) {
        if super::CHANGE_TICK.get() {
            let pointer = super::TICK_POINTER.load(std::sync::atomic::Ordering::Relaxed) as *mut u32;
            unsafe { pointer.write_volatile(5); }
        }
    }
    pub fn finish(_: super::sampling::MatchSample) { super::FINISHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
}
mod live {
    pub mod observations {
        pub fn recording_result() -> Option<bool> { Some(false) }
        pub fn recording_match_result() -> Option<crate::recording::MatchResult> { None }
        pub fn recording_active() -> Option<bool> { Some(true) }
        pub fn roster_with_missing_entries() -> Option<([Option<u32>; 16], u64)> {
            let mut ids = [None; 16]; ids[0] = Some(1); Some((ids, 0))
        }
        pub fn fighter_stock_count(_: u32) -> Option<u64> { Some(3) }
    }
}
static FINISHED: AtomicUsize = AtomicUsize::new(0);
static CROSSED: AtomicUsize = AtomicUsize::new(0);
static TICK_POINTER: AtomicUsize = AtomicUsize::new(0);
thread_local! { static CHANGE_TICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
