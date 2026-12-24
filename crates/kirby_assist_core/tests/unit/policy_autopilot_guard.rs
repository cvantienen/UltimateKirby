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
