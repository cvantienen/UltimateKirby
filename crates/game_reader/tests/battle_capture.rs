//! Execute the production recorder transaction with copied native boundary fixtures.
#![allow(dead_code)]

#[path = "../src/game_reader/sampling.rs"]
mod sampling;
#[allow(unused_imports)]
#[path = "../src/game_reader/recording.rs"]
mod recording;
#[path = "../src/game_reader/battle_capture.rs"]
mod battle_capture;
#[path = "../src/game_reader/scene.rs"]
mod scene;
#[path = "../src/game_reader/screens.rs"]
mod screens;
mod hid {
    pub fn selected_hid_buttons(_: u32) -> Option<u64> { None }
}

mod frame_clock {
    thread_local! { pub static TICK: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) }; }
    pub fn counter() -> Option<u32> { TICK.get() }
}
#[path = "support/capture_transport.rs"]
mod transport;
#[path = "../src/game_reader/recorder.rs"]
mod recorder;
mod native {
    thread_local! { pub static STAGE: std::cell::Cell<i32> = const { std::cell::Cell::new(1) }; }
    pub fn stage_id() -> i32 { STAGE.get() }
    pub fn is_training_mode() -> bool { false }
}
mod reader {
    thread_local! {
        pub static CHANGING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        pub static AGE: std::cell::Cell<std::time::Duration> = const { std::cell::Cell::new(std::time::Duration::ZERO) };
    }
    pub struct SampleLease;
    impl SampleLease { pub fn install(_: Option<super::sampling::MatchSample>) -> Self { Self } }
    use super::sampling::{FighterSample, MatchSample, CAPACITY};
    pub struct Reader { pub tick: Option<u32> }
    impl Reader {
        pub fn clear() {}
        pub fn read(&mut self, _: Option<i32>) -> Option<MatchSample> {
            let mut fighter = FighterSample::identity_only(1, 0, 0);
            fighter.situation = 0;
            fighter.motion = 1;
            fighter.rate = 1.;
            fighter.additional.readiness.status_changing = Some(CHANGING.get());
            let mut fighters = [None; CAPACITY];
            fighters[0] = Some(fighter);
            let mut roster_ids = [None; CAPACITY];
            roster_ids[0] = Some(1);
            Some(MatchSample { fighters, roster_ids, generation: 0, update: 0, local: u32::MAX,
                captured: std::time::Instant::now() - AGE.get(), context: Default::default(), stage_id: Some(super::native::stage_id()) })
        }
    }
    pub fn timing_matches(_: &FighterSample) -> bool { true }
}
mod objects {
    pub fn clear() {}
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
    pub fn finish(f: impl FnOnce(super::recording::Details<'_>)) { f(Default::default()); }
}
mod live {
    pub static PLAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    pub mod observations {
        thread_local! {
            pub static ACTIVE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(Some(true)) };
            pub static RESULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
            pub static RANKED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
        }
        pub enum BattlePhase { Idle, Playing, Results }
        pub fn battle_phase() -> Option<BattlePhase> {
            if RESULT.get() { return Some(BattlePhase::Results); }
            ACTIVE.get().map(|active| if active { BattlePhase::Playing } else { BattlePhase::Idle })
        }
        pub fn recording_match_result() -> Option<crate::recording::MatchResult> { RANKED.get().then_some(crate::recording::MatchResult { winners: 5 }) }
        pub fn recording_active() -> Option<bool> { ACTIVE.get() }
    }
}
thread_local! { static CHANGE_TICK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

#[test]
fn context_requires_consistent_native_evidence() {
    let mut mode = scene::ModeObservation {
        initialized: true,
        melee: 0,
        mode: 0x04030200,
    };
    assert_eq!(mode.context_id(1, 255), 8);
    assert_eq!(mode.context_id(2, 1), 0);
    mode.mode = u32::from_le_bytes([2, 1, 1, 7]);
    assert_eq!(mode.context_id(1, 255), 11);
    assert_eq!(mode.context_id(2, 0), 0);
    mode.mode = 0x01000000;
    assert_eq!(mode.context_id(2, 0), 0);
    mode.initialized = false;
    assert_eq!(mode.context_id(1, 0), 0);
}
