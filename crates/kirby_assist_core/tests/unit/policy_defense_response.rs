use super::*;
use crate::fighters::native_states::situation::AIR;
use crate::fighters::native_states::situation::GROUND;

#[test]
fn movement_and_attack_states_have_no_extra_defense_lockouts() {
    use crate::fighters::native_states::situation;
    use crate::fighters::native_states::status;
    for (where_, states) in [
        (
            GROUND,
            &[
                status::WAIT,
                status::WALK,
                status::DASH,
                status::TURN_DASH,
                status::RUN,
                status::TURN_RUN,
                status::RUN_BRAKE,
                status::TURN_RUN_BRAKE,
                status::JUMP_SQUAT,
                status::SQUAT,
                status::SQUAT_WAIT,
                status::LANDING,
                status::LANDING_LIGHT,
                status::GUARD_OFF,
                status::ATTACK,
            ][..],
        ),
        (
            AIR,
            &[
                status::JUMP,
                status::JUMP_AERIAL,
                status::FALL,
                status::FALL_AERIAL,
                status::ATTACK_AIR,
                status::ESCAPE_AIR,
                status::ESCAPE_AIR_SLIDE,
            ][..],
        ),
    ] {
        for &state in states {
            assert!(
                native_allowed(crate::fighters::fighter_kinds::KIRBY, state, where_, false, true),
                "{state}"
            );
        }
    }
    for state in [status::DAMAGE, status::CAPTURE_PULLED, status::DEAD] {
        assert!(!native_allowed(
            crate::fighters::fighter_kinds::KIRBY,
            state,
            GROUND,
            false,
            true
        ));
    }
    assert!(!native_allowed(
        crate::fighters::fighter_kinds::KIRBY,
        status::WAIT,
        situation::CLIFF,
        false,
        true
    ));
    assert!(!native_allowed(
        crate::fighters::fighter_kinds::KIRBY,
        status::WAIT,
        GROUND,
        true,
        true
    ));
}

#[test]
fn recovery_admission_does_not_relax_capture_forced_states_or_old_tapes() {
    use crate::fighters::native_states::status;
    let kind = crate::fighters::fighter_kinds::KIRBY;
    for remaining in [10.0, 9.0, 0.0, f32::NAN] {
        let recovery =
            crate::fighters::native_states::airborne_damage_input(status::DAMAGE_FLY, AIR, Some(remaining));
        assert_eq!(
            native_allowed_input(kind, status::DAMAGE_FLY, AIR, false, true, recovery),
            remaining.is_finite() && remaining <= 9.0
        );
    }
    for (state, situation, captured, allowed) in [
        (status::DAMAGE_FLY, AIR, true, true),
        (status::DAMAGE_FLY, AIR, false, false),
        (status::DAMAGE_FLY, GROUND, false, true),
        (status::CAPTURE_WAIT, AIR, false, true),
        (status::DAMAGE_SLEEP_START, AIR, false, true),
    ] {
        assert!(!native_allowed_input(
            kind, state, situation, captured, allowed, true
        ));
    }
    assert!(!native_allowed(kind, status::DAMAGE_FLY, AIR, false, true));
    assert!(crate::fighters::native_states::sequence_interrupted(
        status::DAMAGE_FLY
    ));
}

#[test]
fn lead_and_delivery_delay_share_bounded_prediction_window() {
    assert_eq!(defense_horizon(0.0, 0.0), Some(0.0));
    assert_eq!(defense_horizon(4.0, 3.0), Some(7.0));
    assert_eq!(defense_horizon(30.0, 120.0), Some(40.0));
    assert_eq!(defense_horizon(f32::NAN, 0.0), None);
    assert_eq!(defense_horizon(31.0, 0.0), None);
    assert_eq!(defense_horizon(4.0, -1.0), None);
}

#[test]
fn valid_scaled_bodies_predict_real_contacts_not_root_distance() {
    let body = crate::fighters::auto_counter::Config {
        startup: 1.0,
        input_delay: 3.0,
        margin: 0.0,
        half_width: 2.0,
        height: 8.0,
        half_depth: 2.0,
    };
    let attack = crate::policies::autopilot_guard::Hitbox {
        start: [5.0, 4.0, 0.0],
        end: [5.0, 4.0, 0.0],
        radius: 1.0,
        velocity: [0.0; 2],
    };
    assert_eq!(
        crate::fighters::auto_counter::incoming_contact(body, [0.0; 3], [0.0; 2], attack, 4.0, None),
        None
    );
    let large = scaled_body(body, 2.0).unwrap();
    assert_eq!(
        crate::fighters::auto_counter::incoming_contact(large, [0.0; 3], [0.0; 2], attack, 4.0, None),
        Some(0.0)
    );
    let approaching = crate::policies::autopilot_guard::Hitbox {
        velocity: [-1.0, 0.0],
        ..attack
    };
    assert_eq!(
        crate::fighters::auto_counter::incoming_contact(body, [0.0; 3], [0.0; 2], approaching, 4.0, None),
        Some(2.0)
    );
    assert!(scaled_body(body, f32::NAN).is_none());
    assert!(scaled_body(body, 0.0).is_none());
}
