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

#[test]
fn startup_warning_requires_proximity_during_the_active_window() {
    let motion = crate::shared::timing::motion_hash("attack_lw3");
    let envelope = Envelope { warning_x: 12., ..Envelope::default() };
    assert!(referenced_attack_approaches([0.; 2], [0.; 2], [8., 0.], [0.; 2],
        6, motion, 1., 1., envelope));
    assert!(!referenced_attack_approaches([0.; 2], [0.; 2], [8., 0.], [8., 0.],
        6, motion, 1., 1., envelope));
    assert!(referenced_attack_approaches([0.; 2], [0.; 2], [40., 0.], [-8., 0.],
        6, motion, 1., 1., envelope));
    assert!(!referenced_attack_approaches([0.; 2], [0.; 2], [8., 0.], [0.; 2],
        6, u64::MAX, 1., 1., envelope));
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

#[test]
fn native_size_scales_body_contact_without_changing_warning_distances() {
    let base = Envelope::default();
    let hit = Hitbox { start: [10., 8., 0.], end: [10., 8., 0.], radius: 1., velocity: [0.; 2] };
    assert!(!active_hitbox_threat_with([0.; 3], [0.; 2], hit, base));
    let giant = base.scaled_body(2.).unwrap();
    assert!(active_hitbox_threat_with([0.; 3], [0.; 2], hit, giant));
    assert_eq!(giant.forecast, base.forecast);
    assert_eq!(giant.recovery_depth, base.recovery_depth);
    assert_eq!(giant.warning_x, base.warning_x);
    let distant = Hitbox { start: [40., 8., 0.], end: [40., 8., 0.], ..hit };
    assert!(!active_hitbox_threat_with([0.; 3], [0.; 2], distant, giant));
    for invalid in [0., -1., f32::NAN, f32::INFINITY, 10.01] {
        assert!(base.scaled_body(invalid).is_none());
    }
}

#[test]
fn shield_startup_tracks_both_fall_curves_and_prefers_observed_hits() {
    use crate::shared::observations::gameplay::AirPhysics;
    let own = Motion { position: [0.; 2], velocity: [0.; 2], air: None };
    let air = AirPhysics::new(1., 4.);
    let enemy = Motion { position: [0., 6.], air, ..own };
    let forecast = |player| startup_contact(player, enemy, 6,
        crate::shared::timing::motion_hash("attack_lw3"), 1., 1.,
        Envelope { warning_y: 2., forecast: 6., ..Default::default() });
    assert_eq!(forecast(own), Some(3.));
    assert_eq!(forecast(Motion { air, ..own }), None);
    let later = IncomingAssessment::CatalogEstimate { source: Some(1), time: Some(5.) };
    let sooner = IncomingAssessment::CatalogEstimate { source: Some(2), time: Some(3.) };
    let observed = IncomingAssessment::ObservedGeometry { source: Some(3), hit: true, time: Some(6.) };
    assert_eq!(later.merge(sooner), sooner);
    assert_eq!(sooner.merge(observed), observed);
}
