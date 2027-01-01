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
fn delayed_scan_and_guard_share_the_same_configured_contact_deadline() {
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
    assert!(Envelope { forecast: 5. }.with_delivery_delay(5.).includes(threat));
    assert!(!Envelope { forecast: 5. }.with_delivery_delay(4.).includes(threat));
    assert!(!Envelope { forecast: 0. }.with_delivery_delay(12.).includes(threat));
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
fn moving_capsule_can_raise_guard_before_the_last_four_updates() {
    use crate::shared::observations::projectile_geometry::body_contact;
    let scan = Envelope { forecast: 6. }.with_delivery_delay(6.);
    let hit = Hitbox { start: [30.3, 1., 0.], end: [34., 5., 0.], radius: 1., velocity: [-3., 0.] };
    let time = body_contact(hit, [0.; 3], [0.; 2], [1., 2., 1.], scan.forecast, [None; 2]);
    assert!(time.is_some_and(|t| t > 9. && t < 10.));
    let incoming = IncomingAssessment::ObservedGeometry { source: Some(2), time, hit: true };
    assert!(scan.includes(incoming));
    assert!(!Envelope { forecast: 6. }.includes(incoming));
    assert!(!Envelope { forecast: 6. }.with_delivery_delay(13.).includes(incoming));
}

#[test]
fn invalid_contact_times_never_override_a_measured_threat() {
    let hit = |time| IncomingAssessment::ObservedGeometry { source: Some(2), time: Some(time), hit: true };
    let valid = hit(2.);
    for invalid in [f32::NAN, f32::INFINITY, -1.] {
        assert!(!hit(invalid).contact_within(0., LOOKAHEAD_FRAMES));
        assert!(!valid.contact_within(0., invalid));
        assert_eq!(hit(invalid).merge(valid), valid);
        assert_eq!(valid.merge(hit(invalid)), valid);
    }
}

#[test]
fn shared_attack_warning_respects_air_lead_and_delivery_cutoff() {
    use crate::fighters::native_states::situation::{AIR, GROUND};
    let hit = |time| IncomingAssessment::ObservedGeometry { source: Some(4), time: Some(time), hit: true };
    let forecast = Envelope { forecast: 5. };
    for (situation, delay, boundary) in [(GROUND, 3., 8.), (AIR, 3., 4.), (AIR, 0., 1.)] {
        let window = forecast.contact_window(situation, delay);
        assert!(window.includes(hit(boundary)));
        assert!(!window.includes(hit(boundary.next_up())));
        assert!(!forecast.contact_window(situation, 13.).includes(hit(0.)));
        assert!(!Envelope { forecast: 0. }.contact_window(situation, delay).includes(hit(0.1)));
    }
}
