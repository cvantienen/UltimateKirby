//! Run with rustc --edition=2021 --test tests/standalone.rs on a desktop host.
#![allow(dead_code)]
#[path = "../src/config.rs"]
mod config;
#[path = "../src/game_reader/transport.rs"]
mod transport;

#[path = "../src/game_reader/frame_clock.rs"]
mod frame_clock;

#[test]
fn controller_and_battle_callbacks_share_only_validated_ticks() {
    use std::time::{Duration, Instant};
    let mut clock = frame_clock::Clock::new();
    let start = Instant::now();
    for poll in 0..=4 {
        let time = start + Duration::from_millis(16 * poll);
        let raw = Some((u32::MAX - 3).wrapping_add(poll as u32));
        let expected = (poll == 4).then_some(0);
        assert_eq!(clock.poll(raw, time), expected);
        assert_eq!(clock.poll(raw, time + Duration::from_millis(1)), expected);
    }
    assert_eq!(
        clock.poll(Some(0), start + Duration::from_millis(110)),
        None
    );
    assert_eq!(
        clock.poll(Some(1), start + Duration::from_millis(126)),
        None
    );
}
