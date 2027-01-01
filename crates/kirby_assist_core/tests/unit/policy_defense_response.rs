use super::*;
use crate::fighters::native_states::status;

#[test]
fn response_admission_needs_a_ready_grounded_fighter_and_available_target() {
    let own = GameplayContext {
        gameplay: true, can_act: true, situation: situation::GROUND,
        status: status::WAIT, ..Default::default()
    };
    let target = Opponent { id: 2, status: status::WAIT, ..Default::default() };
    assert!(Response::can_begin(own, target));
    for blocked in [
        GameplayContext { gameplay: false, ..own },
        GameplayContext { can_act: false, ..own },
        GameplayContext { stopped: true, ..own },
        GameplayContext { situation: situation::AIR, ..own },
        GameplayContext { status: status::CATCH, ..own },
        GameplayContext { status: status::DAMAGE_FLY, ..own },
    ] {
        assert!(!Response::can_begin(blocked, target));
    }
    assert!(!Response::can_begin(own, Opponent { status: status::DEAD, ..target }));
}

#[test]
fn fresh_recovery_inputs_require_a_valid_airborne_damage_countdown() {
    use native_states::airborne_damage_input;
    // The last native damage update can report an expired countdown of -1.
    for remaining in [Some(10.), Some(9.), Some(0.), Some(-1.), Some(-1.5), Some(f32::NAN), None] {
        assert_eq!(
            airborne_damage_input(status::DAMAGE_FLY, situation::AIR, remaining),
            remaining.is_some_and(|n| (-1.0..=9.).contains(&n)),
        );
    }
    for state in [status::DAMAGE, status::CAPTURE_PULLED, status::DEAD] {
        assert!(!airborne_damage_input(state, situation::AIR, Some(3.)));
    }
    assert!(!airborne_damage_input(status::DAMAGE_FLY, situation::GROUND, Some(3.)));
}
