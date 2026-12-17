use kirby_assist_core::shared::controller::action_owner::safety_output_with_deadline;
use kirby_assist_core::fighters::native_states::situation;
use kirby_assist_core::fighters::native_states::status;
use kirby_assist_core::shared::survival::tech_input::{native_contact_due, TechContext, TechInput, TechOutput};

#[test]
fn invalid_situations_cannot_trigger_surface_contacts() {
    for status in [status::STOP_WALL, status::STOP_CEIL] {
        for situation in [-1, situation::CLIFF] {
            assert!(!native_contact_due(status, situation, false, true, true, true));
        }
    }
}

#[test]
fn native_surface_contact_can_trigger_without_a_ray_forecast() {
    assert!(native_contact_due(
        status::DAMAGE_FLY,
        situation::GROUND,
        false,
        true,
        false,
        false
    ));
    assert!(native_contact_due(
        status::STOP_WALL,
        situation::AIR,
        false,
        false,
        true,
        false
    ));
    assert!(native_contact_due(
        status::STOP_CEIL,
        situation::AIR,
        false,
        false,
        false,
        true
    ));
    assert!(!native_contact_due(
        status::DAMAGE_FLY,
        situation::AIR,
        false,
        true,
        false,
        false
    ));
    assert!(!native_contact_due(
        status::DAMAGE_FLY,
        situation::GROUND,
        true,
        true,
        false,
        false
    ));
    assert!(!native_contact_due(
        status::STOP_WALL,
        situation::AIR,
        false,
        false,
        false,
        false
    ));
}

#[test]
fn live_scheduler_releases_held_guard_and_stops_on_native_success() {
    let mut input = TechInput::default();
    let mut ctx = TechContext {
        object: 1, status: status::DAMAGE_FLY, motion: 1, frame: 2., rate: 1.,
        stopped: false, remaining_stop: 0, contact_in: Some(1.), input_delay: 1.,
        previous_guard: true, prepare_guard: true,
    };
    let mut sample = |c| input.sample_with_native_delivery(true, true, 40, c, None, 12, 7, false);
    assert_eq!(sample(ctx), TechOutput { press: false, owns_guard: true });
    ctx.previous_guard = false;
    assert!(sample(ctx).press);
    assert!(sample(ctx).press);
    for success in [status::PASSIVE, status::PASSIVE_FB, status::PASSIVE_WALL,
        status::PASSIVE_WALL_JUMP, status::PASSIVE_CEIL] {
        assert_eq!(sample(TechContext {status: success, ..ctx}), TechOutput::default());
    }
}

#[test]
fn release_phase_keeps_full_neutral_ownership_instead_of_di() {
    let release = TechOutput {
        press: false,
        owns_guard: true,
    };
    let (packet, applied) =
        safety_output_with_deadline(release, None, Some([0.5, 1.0]), None, false);
    assert_eq!(applied, Some(release));
    assert_eq!(packet.stick, Some([0.; 2]));
    assert_eq!(packet.requested, 0);
}
