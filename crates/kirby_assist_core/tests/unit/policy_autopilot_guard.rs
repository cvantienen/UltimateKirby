use super::*;

#[test]
fn threat_seen_during_guard_lockout_is_retained_until_ready() {
    let mut guard = GuardHold::default();
    let clock = GuardClock { status: crate::fighters::native_states::status::LANDING,
        motion: crate::shared::timing::motion_hash("landing"), frame: 1., rate: 1., stopped: false };
    assert!(!guard.sample_when_ready(true, false, true, clock, 4., None));
    assert!(!guard.sample_when_ready(true, false, false,
        GuardClock { frame: 2., ..clock }, 4., None));
    assert!(guard.sample_when_ready(true, true, false,
        GuardClock { status: crate::fighters::native_states::status::WAIT,
            motion: crate::shared::timing::motion_hash("wait"), frame: 1., ..clock }, 4., None));
    assert!(!guard.sample_when_ready(false, true, false,
        GuardClock { frame: 4., ..clock }, 4., None));
    assert!(!guard.sample_when_ready(true, true, false,
        GuardClock { frame: 5., ..clock }, 4., None));
}

/// Approaching and crossing attacks warn; distant retreats do not.
#[test]
fn checks_incoming_and_crossing_attacks_without_reacting_to_distant_retreats() {
    assert!(approaching_active_attack(
        [0.; 2],
        [0.; 2],
        [20., 0.],
        [-2., 0.]
    ));
    assert!(approaching_active_attack(
        [0.; 2],
        [0.; 2],
        [50., 0.],
        [-50., 0.]
    ));
    assert!(!approaching_active_attack(
        [0.; 2],
        [0.; 2],
        [30., 0.],
        [2., 0.]
    ));
    assert!(!approaching_active_attack(
        [0.; 2],
        [0.; 2],
        [0., 50.],
        [0., 0.]
    ));
    assert!(!approaching_active_attack(
        [f32::NAN, 0.],
        [0.; 2],
        [0.; 2],
        [0.; 2]
    ));
}
