use super::*;

#[test]
fn physical_axis_edges_keep_movement_and_action_epochs_distinct() {
    for (axes, epoch, action_epoch) in [
        ([0.3, 0., 0., 0.], 1, 0),
        ([0., 0., -0.3, 0.], 1, 1),
        ([0.2, 0., 0., 0.], 0, 0),
        ([f32::NAN, 0., 0., f32::INFINITY], 0, 0),
    ] {
        let mut input = ManualTakeover::new();
        input.sample(0, [0.; 4]);
        input.sample(0, axes);
        assert_eq!(input.epoch(), epoch);
        assert_eq!(input.action_epoch(), action_epoch);
        input.sample(0, axes);
        assert_eq!(input.epoch(), epoch, "held axes cannot create another edge");
        assert_eq!(input.action_epoch(), action_epoch);
    }
}

#[test]
fn committed_auto_flick_rearms_against_held_manual_direction() {
    let right = 1 << 21;
    let held = ButtonTrace {
        held: right | crate::shared::native_input::MAPPER_A,
        previous: right | crate::shared::native_input::MAPPER_A,
        ..Default::default()
    };
    let mut overlay = ManualOverlay::default();
    let output = TurboOutput {
        stick: Some([1., 0.]),
        ..Default::default()
    };
    let frame = overlay.apply_reaction_controls(
        held,
        [1., 0.],
        output,
        0,
        0,
        crate::shared::native_input::GAMEPLAY_BUTTONS,
        true,
    );
    assert_eq!(
        frame.buttons.held & crate::shared::native_input::MAPPER_A,
        0
    );
    assert_ne!(frame.buttons.pressed & right, 0);
}

#[test]
fn committed_reaction_rearms_held_manual_special_without_leaking_attack() {
    let held = ButtonTrace {
        held: crate::shared::native_input::MAPPER_A | crate::shared::native_input::MAPPER_B,
        previous: crate::shared::native_input::MAPPER_A | crate::shared::native_input::MAPPER_B,
        ..Default::default()
    };
    let mut overlay = ManualOverlay::default();
    let frame = overlay.apply_reaction_controls(
        held,
        [0., 0.],
        TurboOutput {
            stick: Some([0., -1.]),
        },
        0,
        crate::shared::native_input::MAPPER_B,
        crate::policies::ledge_trap::SEQUENCE_BUTTONS,
        true,
    );
    assert_eq!(
        frame.buttons.held & crate::shared::native_input::MAPPER_A,
        0
    );
    assert_eq!(
        frame.buttons.pressed & crate::shared::native_input::MAPPER_B,
        crate::shared::native_input::MAPPER_B
    );
    assert_eq!(
        frame.buttons.previous & crate::shared::native_input::MAPPER_B,
        0
    );
}
