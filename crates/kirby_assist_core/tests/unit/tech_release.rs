use super::*;
fn tumble(frame: f32, delay: f32) -> TechContext {
    TechContext {
        object: 1, status: status::DAMAGE_FLY, motion: 7, frame, rate: 1.,
        stopped: false, remaining_stop: 0, contact_in: Some(4.),
        input_delay: delay, previous_guard: false, prepare_guard: false,
    }
}

#[test]
fn cooldown_keeps_held_shield_aliases_released_until_the_collision_ends() {
    use crate::manual_controls::{ManualOverlay, TurboOutput};
    use crate::shared::native_input::ButtonTrace;
    use crate::shared::native_input::MAPPER_L;
    use crate::shared::native_input::MAPPER_R;
    use crate::shared::native_input::MAPPER_ZL;
    use crate::shared::native_input::MAPPER_ZR;

    let shoulders = MAPPER_L | MAPPER_R | MAPPER_ZL | MAPPER_ZR;
    let human = ButtonTrace {
        held: MAPPER_ZL | MAPPER_ZR,
        previous: MAPPER_ZL | MAPPER_ZR,
        ..ButtonTrace::default()
    };
    let mut input = TechInput::default();
    let mut overlay = ManualOverlay::default();
    let context = tumble(27.0, 0.0);
    input.sample(
        true,
        true,
        40,
        TechContext {
            previous_guard: true,
            ..context
        },
    );
    overlay.apply_controls(human, [0.0; 2], TurboOutput::default(), 0, 0, shoulders);
    assert!(input.sample(true, true, 40, context).press);
    overlay.apply_controls(
        human,
        [0.0; 2],
        TurboOutput::default(),
        0,
        MAPPER_ZR,
        shoulders,
    );
    input.mapped_press();
    for frame in 28..=31 {
        let out = input.sample(true, true, 40, tumble(frame as f32, 0.0));
        assert!(out.owns_guard && !out.press);
        let trace =
            overlay.apply_controls(human, [0.0; 2], TurboOutput::default(), 0, 0, shoulders);
        assert_eq!(trace.buttons.held & shoulders, 0);
        assert_eq!(
            trace.buttons.pressed & shoulders,
            0,
            "held physical shields must not fabricate another GUARD edge"
        );
    }
    let ended = input.sample(
        true,
        true,
        40,
        TechContext {
            status: crate::fighters::native_states::status::PASSIVE,
            contact_in: None,
            ..context
        },
    );
    assert_eq!(ended, TechOutput::default());
    assert_eq!(input.cooldown_remaining(), 0.0);
}

#[test]
fn native_surface_contact_requests_a_fresh_guard_without_a_forecast_ray() {
    use crate::fighters::native_states::situation;
    use crate::fighters::native_states::status;
    for (kind, location, floor, wall, ceiling) in [
        (status::DAMAGE_FLY, situation::GROUND, true, false, false),
        (status::STOP_WALL, situation::AIR, false, true, false),
        (status::STOP_CEIL, situation::AIR, false, false, true),
    ] {
        let mut input = TechInput::default();
        let contact = native_contact_due(kind, location, false, floor, wall, ceiling);
        let ctx = TechContext {
            status: kind,
            contact_in: contact.then_some(0.0),
            prepare_guard: contact,
            ..tumble(20.0, 0.0)
        };
        let output = input.sample(true, true, 40, ctx);
        assert!(output.press && output.owns_guard, "status {kind}");
        input.mapped_press();
        assert!(!input.sample(true, true, 40, ctx).press);
    }
}

#[test]
fn ordinary_tumble_retains_its_existing_arrival_window_and_missing_contact_never_presses() {
    let mut input = TechInput::default();
    let ordinary = TechContext {
        status: crate::fighters::native_states::status::DAMAGE_FLY,
        contact_in: Some(8.0),
        ..tumble(20.0, 0.0)
    };
    assert!(input.sample(true, true, 40, ordinary).press);
    let mut input = TechInput::default();
    assert!(
        !input
            .sample(
                true,
                true,
                40,
                TechContext {
                    contact_in: None,
                    ..tumble(27.0, 0.0)
                }
            )
            .press
    );
    assert!(!input.sample(false, true, 40, tumble(27.0, 0.0)).press);
}

#[test]
fn floor_tech_can_buffer_before_last_two_hitstop_frames() {
    let mut input = TechInput::default();
    let ctx = TechContext {
        status: crate::fighters::native_states::status::DAMAGE_FLY_METEOR,
        stopped: true,
        remaining_stop: 5,
        contact_in: Some(6.0),
        ..tumble(4.0, 0.0)
    };
    assert!(input.sample(true, true, 40, ctx).press);
    input.mapped_press();
    assert!(!input.sample(true, true, 40, ctx).press);
    assert_eq!(input.cooldown_remaining(), 40.0);
}
