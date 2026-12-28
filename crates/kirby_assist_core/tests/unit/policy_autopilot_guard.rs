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
fn delayed_scan_reaches_measured_contact_without_advancing_the_trigger() {
    use crate::shared::observations::projectile_geometry::body_contact;
    let scan = |forecast, delay| {
        let center = [12., 1., 0.];
        let hit = Hitbox { start: center, end: center, radius: 1., velocity: [-1., 0.] };
        let horizon = Envelope { forecast }.with_delivery_delay(delay).forecast;
        body_contact(hit, [0.; 3], [0.; 2], [1., 2., 1.], horizon, [None; 2])
    };
    assert_eq!(scan(5., 0.), None);
    assert_eq!(scan(0., 12.), None);
    let time = scan(5., 6.);
    assert_eq!(time, Some(10.));
    let threat = IncomingAssessment::ObservedGeometry { source: Some(2), time, hit: true };
    assert!(threat.imminent(6.));
    assert!(!threat.imminent(5.));
    assert!(!threat.contact_within(6., 1.));
    assert!(threat.contact_within(9., 1.));
}

#[test]
fn simultaneous_measured_contacts_choose_the_same_source_in_either_order() {
    let hit = |source| IncomingAssessment::ObservedGeometry { source, time: Some(3.), hit: true };
    for other in [Some(8), None] {
        assert_eq!(hit(other).merge(hit(Some(0))), hit(Some(0)));
        assert_eq!(hit(Some(0)).merge(hit(other)), hit(Some(0)));
    }
}

#[test]
fn legacy_estimates_never_override_a_real_contact() {
    use IncomingAssessment::*;
    let measured = ObservedGeometry { source: Some(3), time: Some(5.), hit: true };
    for estimate in [PredictedStrike { source: 2, time: 1. }, CatalogEstimate { source: Some(2), time: Some(1.) }] {
        assert_eq!(measured.merge(estimate), measured);
        assert_eq!(estimate.merge(measured), measured);
        assert!(!estimate.requires_guard());
        assert!(!estimate.imminent(1.));
        assert!(estimate.contact().is_none());
    }
    assert!(measured.imminent(1.));
    assert!(!measured.imminent(0.));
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
