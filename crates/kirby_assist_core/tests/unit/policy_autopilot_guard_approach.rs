use super::*;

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
    assert!(referenced_imminent_attack(5, m, 12.0, 1.0));
    assert!(!referenced_imminent_attack(5, m, 1.0, 1.0));
    assert!(!referenced_imminent_attack(5, 0, 12.0, 1.0));
    assert!(!referenced_imminent_attack(5, m, f32::NAN, 1.0));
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
    assert!(active_hitbox_contact([0.; 3], [0.; 2], hit, envelope).is_none());
    let contact = active_hitbox_contact_with_air([0.; 3], [0.; 2], hit, envelope, [None, air]).unwrap();
    assert!((4.4..4.5).contains(&contact.in_frames));
    assert!(active_hitbox_contact_with_air([0.; 3], [0.; 2], hit, envelope, [air, air]).is_none());

    let low = Hitbox { start: [0., 17., 0.], end: [0., 17., 0.], ..hit };
    assert!(active_hitbox_contact_with_air([0., 22., 0.], [0.; 2], low, envelope, [air, None]).is_some());
}
