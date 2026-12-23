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
    let player = Motion { position: [0.; 2], velocity: [0.; 2], air: None };
    let contact = |x, vx, motion| {
        let enemy = Motion { position: [x, 0.], velocity: [vx, 0.], air: None };
        startup_contact(player, enemy, 6, motion, 1., 1., envelope)
    };
    assert!(contact(8., 0., motion).is_some());
    assert!(contact(8., 8., motion).is_none());
    assert!(contact(40., -8., motion).is_some());
    assert!(contact(8., 0., u64::MAX).is_none());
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

#[test]
fn guard_uses_earliest_credible_source_and_prefers_geometry_on_ties() {
    use IncomingAssessment::*;
    let startup = PredictedStrike { source: 2, time: 5. };
    let measured = |time| ObservedGeometry { source: Some(3), time: Some(time), hit: true };
    assert_eq!(measured(8.).merge(startup), startup);
    assert_eq!(startup.merge(measured(5.)), measured(5.));
    assert!(!startup.imminent(0.));
    assert!(startup.imminent(1.));
    assert!(measured(5.).imminent(1.));
    assert!(!measured(5.1).imminent(1.));
}

#[test]
fn multihit_guard_forecasts_the_next_span_without_extending_the_prior_hit() {
    use crate::fighters::native_states::status;
    use crate::shared::observations::projectile_geometry::BodyBounds;
    let player = Motion { position: [0.; 2], velocity: [0.; 2], air: None };
    let body = BodyBounds { origin: [0.; 3], dimensions: [3., 12., 3.] };
    let strike = Strike {
        kind: crate::fighters::fighter_kinds::YOSHI, status: status::ATTACK_AIR,
        motion: crate::shared::timing::motion_hash("attack_air_b"),
        frame: 12., rate: 1., facing: 1., scale: 1., z: 0.,
        movement: Motion { position: [6., 0.], ..player },
    };
    assert_eq!(strike.contact(player, body, 2.), Some(2.));
    assert_eq!(strike.contact(player, body, 1.), None);
    assert_eq!(Strike { frame: 14., ..strike }.contact(player, body, 5.), None);
    assert_eq!(Strike { frame: 20., ..strike }.contact(player, body, 5.), None);
}

#[test]
fn moving_strike_can_enter_reach_midway_through_its_active_window() {
    use crate::fighters::{fighter_data, native_states::status};
    use crate::shared::observations::projectile_geometry::BodyBounds;
    let kind = 6;
    let reach = fighter_data::spacing_reach(kind, status::ATTACK_LW3, false);
    let player = Motion { position: [0.; 2], velocity: [0.; 2], air: None };
    let body = BodyBounds { origin: [0.; 3], dimensions: [3., 12., 3.] };
    let strike = Strike {
        kind, status: status::ATTACK_LW3, motion: crate::shared::timing::motion_hash("attack_lw3"),
        frame: 1., rate: 1., facing: 1., scale: 1., z: 0.,
        movement: Motion { position: [-reach - 3.5, 0.], velocity: [1., 0.], ..player },
    };
    assert!((strike.contact(player, body, 5.).unwrap() - 3.5).abs() < 0.001);
    assert_eq!(strike.contact(player, body, 3.), None);
    assert_eq!(Strike { facing: -1., ..strike }.contact(player, body, 5.), None);
    assert_eq!(Strike { frame: 4., ..strike }.contact(player, body, 5.), None);
}

#[test]
fn reliability_audit_invalid_warning_envelopes_fail_closed() {
    for invalid in [f32::NAN, f32::INFINITY, -1.0] {
        for field in 0..3 {
            let mut envelope = Envelope::default();
            match field {
                0 => envelope.forecast = invalid,
                1 => envelope.warning_x = invalid,
                _ => envelope.warning_y = invalid,
            }
            assert!(!approaching_active_attack_with(
                [0.; 2], [0.; 2], [1.; 2], [-1.; 2], envelope
            ));
        }
    }
    assert!(!approaching_active_attack_with(
        [-f32::MAX, 0.], [-f32::MAX, 0.],
        [f32::MAX, 0.], [f32::MAX, 0.], Envelope::default()
    ));
}

#[test]
fn reliability_audit_invalid_attack_forecast_fails_closed() {
    let motion = crate::shared::timing::motion_hash("attack_air_f");
    for forecast in [f32::NAN, f32::INFINITY, -1.] {
        assert!(!referenced_imminent_attack_with(5, motion, 12., 1., forecast));
    }
}
/// Verified fair startup warns, while unknown motions remain unpredicted.
#[test]
fn verified_fair_startup_is_warned_and_unknown_motion_is_not_invented() {
    let m = crate::shared::timing::motion_hash("attack_air_f");
    let imminent = |motion, frame| referenced_imminent_attack_with(5, motion, frame, 1., LOOKAHEAD_FRAMES);
    assert!(imminent(m, 12.0));
    assert!(!imminent(m, 1.0));
    assert!(!imminent(0, 12.0));
    assert!(!imminent(m, f32::NAN));
}
/// Extended and descending hitboxes are detected even with distant roots.
#[test]
fn extended_and_descending_hitboxes_are_seen_without_close_roots() {
    let long = Hitbox {
        start: [8.0, 10.0, 0.0],
        end: [35.0, 10.0, 0.0],
        radius: 3.0,
        velocity: [-1.0, 0.0],
    };
    assert!(active_hitbox_threat([0.0; 3], [0.0; 2], long));
    let falling = Hitbox {
        start: [0.0, 40.0, 0.0],
        end: [0.0, 40.0, 0.0],
        radius: 3.0,
        velocity: [0.0, -5.0],
    };
    assert!(active_hitbox_threat([0.0; 3], [0.0; 2], falling));
    assert!(!active_hitbox_threat(
        [0.0; 3],
        [0.0; 2],
        Hitbox {
            velocity: [0.0, 5.0],
            ..falling
        }
    ));
    assert!(!active_hitbox_threat(
        [0.0; 3],
        [0.0; 2],
        Hitbox {
            start: [0.0, 10.0, 40.0],
            end: [0.0, 10.0, 40.0],
            ..long
        }
    ));
}
#[test]
fn active_geometry_forecasts_source_fall_and_defender_fall() {
    use crate::shared::observations::gameplay::AirPhysics;
    let air = AirPhysics::new(0.4, 3.);
    let hit = Hitbox { start: [0., 23., 0.], end: [0., 23., 0.], radius: 1., velocity: [0.; 2] };
    let envelope = Envelope::default();
    assert!(active_hitbox_contact_with_air([0.; 3], [0.; 2], hit, envelope, [None; 2]).is_none());
    let contact = active_hitbox_contact_with_air([0.; 3], [0.; 2], hit, envelope, [None, air]).unwrap();
    assert!((4.4..4.5).contains(&contact.in_frames));
    assert!(active_hitbox_contact_with_air([0.; 3], [0.; 2], hit, envelope, [air, air]).is_none());

    let low = Hitbox { start: [0., 17., 0.], end: [0., 17., 0.], ..hit };
    assert!(active_hitbox_contact_with_air([0., 22., 0.], [0.; 2], low, envelope, [air, None]).is_some());
}
