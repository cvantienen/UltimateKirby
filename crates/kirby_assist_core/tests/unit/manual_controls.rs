use crate as core_api;
#[path = "mapper_model.rs"]
mod mapper_model;
use mapper_model::{suppress_reserved_taunts};
// Existing regression cases for `manual_controls`. Kept outside the runtime code.
use super::*;

#[test]
fn stick_only_override_works_without_dpad_or_button_ownership_and_restores_input() {
    use crate::shared::native_input::MAPPER_A;
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_A | (1 << 22),
        previous: MAPPER_A | (1 << 22),
        ..ButtonTrace::default()
    };
    let physical = [0.1, -0.8];
    let mash = TurboOutput {
        stick: Some([1.0, 0.0]),
    };
    let frame = overlay.apply_controls(human, physical, mash, 0, 0, 0);
    assert_eq!(frame.stick, [1.0, 0.0]);
    assert_eq!(frame.buttons.held & LEFT_STICK_DIRECTIONS, 1 << 21);
    assert_eq!(frame.buttons.held & MAPPER_A, MAPPER_A);
    assert_ne!(frame.owned_buttons & LEFT_STICK_DIRECTIONS, 0);
    let restored = overlay.apply_controls(human, physical, TurboOutput::default(), 0, 0, 0);
    assert_eq!(restored.stick, physical);
    assert_eq!(restored.buttons.held, human.held);
}
#[test]
fn invalid_assist_stick_releases_direction_history_but_preserves_button_delivery() {
    use crate::shared::native_input::MAPPER_A;
    use crate::shared::native_input::MAPPER_PLUS;
    let physical = [0.1, -0.2];
    let human = ButtonTrace {
        held: MAPPER_PLUS,
        previous: MAPPER_PLUS,
        ..ButtonTrace::default()
    };
    for invalid in [
        [f32::NAN, -1.0],
        [1.0, f32::INFINITY],
        [f32::NEG_INFINITY, 0.0],
    ] {
        let mut overlay = ManualOverlay::default();
        overlay.apply(
            human,
            physical,
            TurboOutput {
                stick: Some([1.0, 0.0]),
            },
        );
        let frame = overlay.apply_controls(
            human,
            physical,
            TurboOutput {
                stick: Some(invalid),
            },
            0,
            MAPPER_A,
            MAPPER_A,
        );
        assert_eq!(frame.stick, physical);
        assert_eq!(frame.buttons.held, MAPPER_PLUS | MAPPER_A);
        assert_eq!(frame.buttons.pressed & MAPPER_A, MAPPER_A);
        assert_eq!(frame.buttons.released & LEFT_STICK_DIRECTIONS, 1 << 21);
        assert_eq!(
            frame.owned_buttons & LEFT_STICK_DIRECTIONS,
            LEFT_STICK_DIRECTIONS
        );
        let released = overlay.apply(
            human,
            physical,
            TurboOutput {
                stick: Some(invalid),
            },
        );
        assert_eq!(released.stick, physical);
        assert_eq!(released.buttons.released & MAPPER_A, MAPPER_A);
        assert_eq!(released.owned_buttons, 0);
    }
}

#[test]
fn turbo_movement_requires_grounded_active_movement() {
    assert!(!turbo_movement_allowed(0, 2, false));
    assert!(!turbo_movement_allowed(
        crate::fighters::native_states::status::DAMAGE_FLY,
        0,
        false
    ));
    assert!(!turbo_movement_allowed(0, 0, true));
    for status in [
        crate::fighters::native_states::status::WAIT,
        crate::fighters::native_states::status::WALK,
        crate::fighters::native_states::status::WALK_BRAKE,
        crate::fighters::native_states::status::TURN,
        crate::fighters::native_states::status::SQUAT,
        crate::fighters::native_states::status::SQUAT_WAIT,
        crate::fighters::native_states::status::SQUAT_F,
        crate::fighters::native_states::status::SQUAT_B,
        crate::fighters::native_states::status::SQUAT_RV,
    ] {
        assert!(turbo_movement_allowed(
            status,
            crate::fighters::native_states::status::WAIT,
            false
        ));
    }
}
#[test]
fn left_stick_trigger_and_attack_release_share_one_consistent_history() {
    use crate::policies::ledge_trap::DPAD_DOWN;
    use crate::policies::ledge_trap::LEDGE_TRIGGER;
    use crate::shared::native_input::MAPPER_A;
    let human = ButtonTrace {
        held: LEDGE_TRIGGER | DPAD_DOWN,
        previous: LEDGE_TRIGGER | DPAD_DOWN,
        pressed: LEDGE_TRIGGER,
        released: LEDGE_TRIGGER,
    };
    let mut overlay = ManualOverlay::default();
    let press = overlay.apply_controls(
        human,
        [0.1, 0.2],
        TurboOutput::default(),
        LEDGE_TRIGGER,
        MAPPER_A,
        MAPPER_A,
    );
    assert_eq!(press.buttons.held, MAPPER_A | DPAD_DOWN);
    assert_eq!(press.buttons.pressed, MAPPER_A);
    assert_eq!(press.buttons.previous & LEDGE_TRIGGER, 0);
    assert_eq!(press.buttons.released & LEDGE_TRIGGER, 0);
    assert_ne!(press.buttons.held & DPAD_DOWN, 0);
    let release = overlay.apply(ButtonTrace::default(), [0.1, 0.2], TurboOutput::default());
    assert_eq!(release.buttons.released, MAPPER_A);
    assert_eq!(release.stick, [0.1, 0.2]);
}
#[test]
fn reserved_taunts_are_removed_from_mapped_result_without_affecting_other_actions() {
    let attack_and_up =
        crate::shared::native_input::MAPPED_ATTACK | crate::shared::native_input::MAPPED_TAUNT_UP;
    let all = attack_and_up
        | crate::shared::native_input::MAPPED_TAUNT_SIDES
        | crate::shared::native_input::MAPPED_TAUNT_DOWN;
    assert_eq!(
        suppress_reserved_taunts(all, DPAD_SIDES),
        attack_and_up | crate::shared::native_input::MAPPED_TAUNT_DOWN
    );
    assert_eq!(
        suppress_reserved_taunts(all, crate::policies::ledge_trap::DPAD_DOWN),
        attack_and_up | crate::shared::native_input::MAPPED_TAUNT_SIDES
    );
    assert_eq!(
        suppress_reserved_taunts(all, DPAD_SIDES | crate::policies::ledge_trap::DPAD_DOWN),
        attack_and_up
    );
    assert_eq!(suppress_reserved_taunts(all, 0), all);
}
#[test]
fn first_reservation_clears_stale_dpad_history_and_takeover_releases_human_attack() {
    use crate::policies::ledge_trap::DPAD_DOWN;
    use crate::shared::native_input::ASSIST_BUTTONS;
    use crate::shared::native_input::MAPPER_A;
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: DPAD_DOWN | DPAD_LEFT | MAPPER_A,
        previous: DPAD_DOWN | DPAD_LEFT | MAPPER_A,
        pressed: DPAD_DOWN,
        released: DPAD_LEFT,
    };
    overlay.apply(human, [0.0, 0.0], TurboOutput::default());
    let setup = overlay.apply_controls(
        human,
        [0.0, 0.0],
        TurboOutput::default(),
        DPAD_SIDES | DPAD_DOWN,
        0,
        ASSIST_BUTTONS,
    );
    for word in [
        setup.buttons.held,
        setup.buttons.previous,
        setup.buttons.pressed,
        setup.buttons.released,
    ] {
        assert_eq!(word & (DPAD_SIDES | DPAD_DOWN), 0);
    }
    assert_eq!(setup.buttons.held & MAPPER_A, 0);
    let press = overlay.apply_controls(
        human,
        [0.0, 0.0],
        TurboOutput::default(),
        DPAD_SIDES | DPAD_DOWN,
        MAPPER_A,
        ASSIST_BUTTONS,
    );
    assert_eq!(press.buttons.pressed & MAPPER_A, MAPPER_A);
}
#[test]
fn menu_navigation_releases_diagonal_buttons_before_normal_taunts_resume() {
    use crate::fighters::fighter_profiles::presets::MenuPresets;
    use crate::settings_menu::MenuSelection;
    use crate::shared::native_input::{ControlLayout, MAPPER_L};
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.show();
    let mut sample = |buttons| {
        menu.set_binding_input(buttons, ControlLayout::Default);
        menu.input(buttons, &presets)
    };
    sample(0);
    sample(MAPPER_L);
    let diagonal = DPAD_LEFT | DPAD_UP;
    assert_eq!(sample(MAPPER_L | diagonal) & diagonal, diagonal);
    assert_ne!(sample(DPAD_UP) & DPAD_UP, 0);
    assert_ne!(sample(0) & DPAD_UP, 0);
    assert_eq!(sample(DPAD_UP) & DPAD_UP, 0);
}
#[test]
fn turbo_starts_crouch_and_creep_on_first_eligible_input_update() {
    let settings = TurboSettings::default();
    for status in crate::fighters::native_states::status::WAIT
        ..=crate::fighters::native_states::status::TURN_RUN_BRAKE
    {
        assert!(turbo_movement_allowed(
            status,
            crate::fighters::native_states::status::WAIT,
            false
        ));
        let mut state = TurboState::default();
        assert_eq!(
            state
                .sample_teabag(settings, 12345, true, 1.0, true, true)
                .stick,
            Some([0.45, -1.0])
        );
    }
}

#[test]
fn dash_pivot_holds_a_full_reversal_for_two_native_updates_only() {
    let mut pivot = DashPivotAssist::default();
    assert_eq!(pivot.sample(1, 3, 0, false, [1.0, 0.0]).stick, None);
    assert_eq!(
        pivot.sample(2, 3, 0, false, [-0.82, 0.1]).stick,
        Some([-1.0, 0.0])
    );
    // Repeated controller polls on one game update cannot consume the window.
    assert_eq!(
        pivot.sample(2, 3, 0, false, [-0.82, 0.1]).stick,
        Some([-1.0, 0.0])
    );
    assert_eq!(
        pivot.sample(3, 4, 0, false, [-0.82, 0.1]).stick,
        Some([-1.0, 0.0])
    );
    assert_eq!(pivot.sample(4, 4, 0, false, [-0.82, 0.1]).stick, None);
}

#[test]
fn dash_pivot_does_not_rewrite_walk_air_or_hitstop_input() {
    for (status, situation, stopped) in [
        (
            crate::fighters::native_states::status::WALK,
            crate::fighters::native_states::situation::GROUND,
            false,
        ),
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::CLIFF,
            false,
        ),
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::GROUND,
            true,
        ),
    ] {
        let mut pivot = DashPivotAssist::default();
        pivot.sample(1, 3, 0, false, [1.0, 0.0]);
        assert_eq!(
            pivot
                .sample(2, status, situation, stopped, [-1.0, 0.0])
                .stick,
            None
        );
    }
}

#[test]
fn pending_movement_cancels_before_same_tick_cache_on_interruption() {
    for (status, situation, stopped, stick) in [
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::AIR,
            false,
            [-1.0, 0.0],
        ),
        (
            crate::fighters::native_states::status::ATTACK,
            crate::fighters::native_states::situation::GROUND,
            false,
            [-1.0, 0.0],
        ),
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::GROUND,
            true,
            [-1.0, 0.0],
        ),
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::GROUND,
            false,
            [-1.0, -1.0],
        ),
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::GROUND,
            false,
            [0.0, 0.0],
        ),
        (
            crate::fighters::native_states::status::DASH,
            crate::fighters::native_states::situation::GROUND,
            false,
            [-1.0, f32::NAN],
        ),
    ] {
        let mut tool = DashPivotAssist::default();
        tool.sample(1, 3, 0, false, [1.0, 0.0]);
        assert!(tool.sample(2, 3, 0, false, [-1.0, 0.0]).stick.is_some());
        assert_eq!(
            tool.sample(2, status, situation, stopped, stick).stick,
            None
        );
        assert_eq!(tool.sample(3, 0, 0, false, [-0.3, 0.0]).stick, None);
    }
}

#[test]
fn movement_handoff_and_missing_ticks_cannot_replay_a_previous_pivot_or_walk() {
    for next_tick in [0, 5] {
        let mut tool = DashPivotAssist::default();
        tool.sample(1, 3, 0, false, [1.0, 0.0]);
        tool.sample(2, 3, 0, false, [-1.0, 0.0]);
        assert_eq!(tool.sample(next_tick, 3, 0, false, [-0.3, 0.0]).stick, None);
    }
    let mut tool = DashPivotAssist::default();
    tool.sample(1, 3, 0, false, [1.0, 0.0]);
    assert_eq!(
        tool.sample(2, 3, 0, false, [0.3, 0.0]).stick,
        Some([0.49, 0.0])
    );
    tool.cancel_pending();
    assert_eq!(tool.sample(3, 1, 0, false, [0.3, 0.0]).stick, None);
}

#[test]
fn full_dash_then_same_direction_ease_becomes_max_walk_without_blocking_run() {
    let mut movement = DashPivotAssist::default();
    assert_eq!(movement.sample(1, 3, 0, false, [1.0, 0.0]).stick, None);
    assert_eq!(
        movement.sample(2, 3, 0, false, [0.3, 0.0]).stick,
        Some([0.49, 0.0])
    );
    assert_eq!(
        movement.sample(3, 1, 0, false, [0.3, 0.0]).stick,
        Some([0.49, 0.0])
    );
    assert_eq!(movement.sample(4, 1, 0, false, [0.0, 0.0]).stick, None);

    let mut running = DashPivotAssist::default();
    assert_eq!(running.sample(1, 3, 0, false, [1.0, 0.0]).stick, None);
    assert_eq!(running.sample(2, 6, 0, false, [1.0, 0.0]).stick, None);
}
#[test]
fn auto_walk_caps_both_sides_without_rescaling_and_preserves_vertical_control() {
    for (input, percent, expected) in [
        ([1.0, 0.0], 35.0, [0.35, 0.0]),
        ([-1.0, -1.0], 35.0, [-0.35, -1.0]),
        ([0.12, 0.7], 49.0, [0.12, 0.7]),
        ([0.0, 0.0], 35.0, [0.0, 0.0]),
        ([1.0, 0.8], 0.0, [0.0, 0.8]),
        ([-1.0, 0.0], 100.0, [-1.0, 0.0]),
        ([1.2, 0.0], 150.0, [1.0, 0.0]),
        ([1.0, 0.0], -10.0, [0.0, 0.0]),
    ] {
        assert_eq!(auto_walk_stick(input, percent), expected);
    }
    assert_eq!(auto_walk_stick([f32::NAN, 0.7], f32::NAN), [0.0, 0.7]);
}
#[test]
fn movement_helpers_yield_to_attacks_jumps_shield_grabs_and_cstick() {
    use crate::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_R, MAPPER_X, MAPPER_Y, MAPPER_ZL, MAPPER_ZR};
    assert!(movement_only(TURBO_TRIGGER, [0.; 2]));
    for button in [MAPPER_A, MAPPER_B, MAPPER_R, MAPPER_Y, MAPPER_X, MAPPER_ZL, MAPPER_ZR, RIGHT_STICK_DIRECTIONS] {
        assert!(!movement_only(TURBO_TRIGGER | button, [0.; 2]));
        assert_eq!(
            auto_walk_input([1.0, -0.7], [0.0; 2], button, 0.0),
            None
        );
    }
    for right in [[0.01, 0.0], [0.21, 0.0], [0.0, -1.0], [f32::NAN, 0.0]] {
        assert_eq!(auto_walk_input([1.0, -0.7], right, 0, 0.0), None);
    }
    assert_eq!(
        auto_walk_input([1.0, -0.7], [0.0; 2], 0, 49.0),
        Some([0.49, -0.7])
    );
}
#[test]
fn walk_cap_clears_full_stick_direction_bits_and_returns_physical_input_on_exit() {
    use crate::shared::native_input::MAPPER_A;
    for direction in [-1.0, 1.0] {
        let mut overlay = ManualOverlay::default();
        let human = ButtonTrace {
            held: MAPPER_A | LEFT_STICK_DIRECTIONS,
            previous: MAPPER_A | LEFT_STICK_DIRECTIONS,
            ..ButtonTrace::default()
        };
        let physical = [direction, 0.0];
        let output = TurboOutput {
            stick: Some(auto_walk_stick(physical, 35.0)),
        };
        let frame = overlay.apply_controls(human, physical, output, (1 << 21) | (1 << 23), 0, 0);
        assert_eq!(frame.stick, [direction * 0.35, 0.0]);
        assert_eq!(frame.buttons.held & LEFT_STICK_DIRECTIONS, 0);
        assert_eq!(frame.buttons.held & MAPPER_A, MAPPER_A);
        assert_ne!(frame.owned_buttons & LEFT_STICK_DIRECTIONS, 0);
        let restored = overlay.apply_controls(human, physical, TurboOutput::default(), 0, 0, 0);
        assert_eq!(restored.stick, physical);
        assert_eq!(restored.buttons.held, human.held);
    }
}
#[test]
fn turbo_binding_creeps_in_facing_immediately_and_stops_on_release() {
    let settings = TurboSettings {
        walk_strength: 0.35,
    };
    for facing in [-1.0, 1.0] {
        let mut state = TurboState::default();
        let first = state.sample_teabag(settings, 0, true, facing, true, true);
        assert_eq!(first.stick, Some([facing * 0.35, -1.0]));
        assert_eq!(
            state
                .sample_teabag(settings, 1, true, facing, true, true)
                .stick,
            Some([facing * 0.35, 0.0])
        );
        assert_eq!(
            state.sample_teabag(settings, 1, false, facing, true, true),
            TurboOutput::default()
        );
        assert_eq!(
            state
                .sample_teabag(settings, 2, true, -facing, true, true)
                .stick,
            Some([-facing * 0.35, -1.0])
        );
        assert_eq!(
            state
                .sample_teabag(settings, 3, true, facing, true, false)
                .stick,
            None
        );
    }
}
#[test]
fn turbo_preserves_configured_strength_through_both_phases() {
    for strength in [0.05, 0.45, 0.46, 0.5, 0.6] {
        let config = crate::live_input::LiveConfig::parse(&format!(
            "turbo_walk_strength = {strength}"
        )).unwrap();
        for facing in [-1.0, 1.0] {
            let mut state = TurboState::default();
            for (tick, y) in [(0, -1.0), (1, 0.0)] {
                let output = state.sample_teabag(config.turbo, tick, true, facing, true, true);
                assert_eq!(output.stick, Some([facing * strength, y]));
                assert_eq!(
                    state.sample_teabag(config.turbo, tick, true, facing, true, true),
                    output,
                );
            }
        }
    }
}

#[test]
fn turbo_direct_callers_keep_bounded_finite_sticks() {
    for (strength, expected) in [(-1.0, 0.05), (1.0, 0.6), (f32::NAN, 0.25),
        (f32::INFINITY, 0.25)] {
        let mut state = TurboState::default();
        let output = state.sample_teabag(
            TurboSettings { walk_strength: strength }, 0, true, 1.0, true, true,
        );
        assert_eq!(output.stick, Some([expected, -1.0]));
    }
}

#[test]
fn l_assist_and_turbo_binding_have_independent_consumed_bits() {
    use crate::policies::ledge_trap::LEDGE_TRIGGER;
    use crate::shared::native_input::MAPPER_L;
    use crate::shared::native_input::MAPPER_X;
    assert_eq!(LEDGE_TRIGGER, MAPPER_L);
    assert_eq!(LEDGE_TRIGGER & TURBO_TRIGGER, 0);
    for held in [LEDGE_TRIGGER, TURBO_TRIGGER, LEDGE_TRIGGER | TURBO_TRIGGER] {
        let mut overlay = ManualOverlay::default();
        let human = ButtonTrace {
            held,
            previous: held,
            ..ButtonTrace::default()
        };
        let frame = overlay.apply_controls(
            human,
            [0.2, 0.0],
            TurboOutput::default(),
            LEDGE_TRIGGER | TURBO_TRIGGER,
            0,
            0,
        );
        assert_eq!(frame.buttons.held & (MAPPER_L | TURBO_TRIGGER), 0);
        assert_eq!(frame.buttons.pressed & MAPPER_L, 0);
        assert_eq!(frame.stick, [0.2, 0.0]);
        let jump = overlay.apply_controls(
            human,
            [0.0, 0.0],
            TurboOutput::default(),
            LEDGE_TRIGGER | TURBO_TRIGGER,
            MAPPER_X,
            MAPPER_X,
        );
        assert_eq!(jump.buttons.pressed & MAPPER_X, MAPPER_X);
    }
}

#[test]
fn turbo_binding_restores_facing_walk_cancel_at_one_update_per_phase() {
    assert_eq!(TURBO_TRIGGER, 1 << 16);
    assert_eq!(TURBO_TRIGGER & crate::settings_menu::MENU_STICK_CLICK, 0);
    for facing in [-1.0, 1.0] {
        let mut tool = TurboState::default();
        let settings = TurboSettings {
            walk_strength: 0.35,
        };
        let crouch = tool.sample_teabag(settings, 0, true, facing, true, true);
        assert_eq!(crouch.stick, Some([facing * 0.35, -1.0]));
        assert_eq!(
            tool.sample_teabag(settings, 0, true, facing, true, true),
            crouch
        );
        assert_eq!(
            tool.sample_teabag(settings, 1, true, facing, true, true)
                .stick,
            Some([facing * 0.35, 0.0])
        );
        assert_eq!(
            tool.sample_teabag(settings, 2, true, facing, true, true)
                .stick,
            Some([facing * 0.35, -1.0])
        );
        assert_eq!(
            tool.sample_teabag(settings, 3, false, facing, true, true),
            TurboOutput::default()
        );
        assert_eq!(
            tool.sample_teabag(settings, 4, true, facing, true, false)
                .stick,
            None
        );
    }
}

#[test]
fn menu_owned_buttons_block_human_presses_without_erasing_explicit_recipe_inputs() {
    use crate::shared::native_input::MAPPER_A;
    use crate::shared::native_input::MAPPER_B;
    use crate::shared::native_input::MAPPER_L;
    use crate::shared::native_input::MAPPER_R;
    use crate::shared::native_input::MAPPER_X;
    use crate::shared::native_input::MAPPER_Y;
    use crate::shared::native_input::MAPPER_ZL;
    use crate::shared::native_input::MAPPER_ZR;
    for button in [
        MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_Y, MAPPER_L, MAPPER_R, MAPPER_ZL, MAPPER_ZR,
    ] {
        let human = ButtonTrace {
            held: button,
            pressed: button,
            ..ButtonTrace::default()
        };
        let mut overlay = ManualOverlay::default();
        assert_eq!(
            overlay
                .apply_controls(human, [0.0; 2], TurboOutput::default(), button, 0, 0)
                .buttons
                .held
                & button,
            0
        );
        let frame = overlay.apply_controls(
            human,
            [0.0; 2],
            TurboOutput::default(),
            button,
            button,
            button,
        );
        assert_eq!(frame.buttons.held & button, button);
        let released =
            overlay.apply_controls(human, [0.0; 2], TurboOutput::default(), button, 0, button);
        assert_eq!(released.buttons.held & button, 0);
    }
}

#[test]
fn held_walk_stop_preserves_retreat_and_only_applies_at_known_ledge_height() {
    use crate::policies::ledge_trap::LedgeSpot;
    for inward in [-1.0, 1.0] {
        let spot = LedgeSpot {
            edge: [0.0; 2],
            inward,
        };
        let toward = [-inward * 0.3, -0.4];
        assert_eq!(
            stop_walk_at_ledge(toward, [inward * 8.0, 0.0], [0.0; 2], spot, 8.0),
            [0.0, -0.4]
        );
        let retreat = [inward * 0.3, -0.4];
        assert_eq!(
            stop_walk_at_ledge(retreat, [inward * 4.0, 0.0], [0.0; 2], spot, 8.0),
            retreat
        );
        assert_eq!(
            stop_walk_at_ledge(toward, [inward * 12.0, 0.0], [0.0; 2], spot, 8.0),
            toward
        );
        assert_eq!(
            stop_walk_at_ledge(toward, [inward * 10.0, 0.0], [-inward, 0.0], spot, 8.0),
            [0.0, -0.4]
        );
        assert_eq!(
            stop_walk_at_ledge(toward, [inward * 8.0, 20.0], [0.0; 2], spot, 8.0),
            toward
        );
    }
}

#[test]
fn dash_walk_thresholds_are_mirrored_and_invalid_axes_clear_history() {
    for sign in [-1., 1.] {
        let mut tool = DashPivotAssist::default();
        let mut step = |tick, x| tool.sample(tick, status::DASH, situation::GROUND, false, [sign * x, 0.]).stick;
        assert_eq!(step(1, 1.), None);
        assert_eq!(step(2, 0.8), None);
        assert_eq!(step(3, 0.1), Some([sign * 0.49, 0.]));
        assert_eq!(step(4, 1.1), None);
        assert_eq!(step(5, 0.3), None);
    }
}

#[test]
fn only_unreserved_player_jumps_start_a_manual_wait() {
    use crate::shared::native_input::{MAPPER_X, MAPPER_Y, MAPPER_ZL};
    for button in [MAPPER_X, MAPPER_ZL, MAPPER_Y] {
        let mut overlay = ManualOverlay::default();
        let physical = ButtonTrace { held: button, ..Default::default() };
        let mut report = |menu, request, owned| {
            overlay.apply_controls(physical, [0.; 2], TurboOutput::default(), menu, request, owned)
        };
        assert_eq!(report(0, 0, 0).manual_jump(), button != MAPPER_Y);
        assert!(!report(button, 0, 0).manual_jump());
        assert!(!report(0, button, button).manual_jump());
    }
}

#[test]
fn controller_handoff_preserves_real_guard_edges_and_unrelated_jumps() {
    use crate::shared::controller::action_owner::Owner;
    use crate::shared::native_input::*;
    use crate::shared::observations::gameplay::ControllerOutput;
    for (owner, suppressed) in [
        (Owner::Safety, SEQUENCE_GUARD_INPUTS),
        (Owner::OutOfShield, MAPPER_ZR),
        (Owner::RollRead, MAPPER_ZR),
    ] {
        let mut overlay = ManualOverlay::default();
        let mut poll = |owner, held, owned, requested| overlay.apply_for_owner(
            owner, ButtonTrace { held, ..Default::default() }, [0.; 2], 0,
            ControllerOutput { owned, requested, ..Default::default() },
        ).buttons;
        let held = suppressed | MAPPER_ZL;
        poll(None, held, 0, 0);
        poll(Some(owner), held, suppressed, 0);
        let returned = poll(None, held, 0, 0);
        assert_eq!(returned.held, MAPPER_ZL);
        assert_eq!(returned.pressed & suppressed, 0);
        poll(None, 0, 0, 0);
        assert_eq!(poll(None, held, 0, 0).held, held);
        poll(Some(owner), held, suppressed, suppressed);
        assert_eq!(poll(None, held, 0, 0).held, held);
    }
}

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
fn committed_auto_flick_respects_held_manual_direction() {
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
    let frame = overlay.apply_controls(
        held,
        [1., 0.],
        output,
        0,
        0,
        crate::shared::native_input::GAMEPLAY_BUTTONS,
    );
    assert_eq!(
        frame.buttons.held & crate::shared::native_input::MAPPER_A,
        0
    );
    assert_eq!(frame.buttons.pressed & right, 0);
}

#[test]
fn committed_reaction_preserves_held_manual_special_without_leaking_attack() {
    let held = ButtonTrace {
        held: crate::shared::native_input::MAPPER_A | crate::shared::native_input::MAPPER_B,
        previous: crate::shared::native_input::MAPPER_A | crate::shared::native_input::MAPPER_B,
        ..Default::default()
    };
    let mut overlay = ManualOverlay::default();
    let frame = overlay.apply_controls(
        held,
        [0., 0.],
        TurboOutput {
            stick: Some([0., -1.]),
        },
        0,
        crate::shared::native_input::MAPPER_B,
        crate::policies::ledge_trap::SEQUENCE_BUTTONS,
    );
    assert_eq!(
        frame.buttons.held & crate::shared::native_input::MAPPER_A,
        0
    );
    assert_eq!(
        frame.buttons.pressed & crate::shared::native_input::MAPPER_B,
        0
    );
    assert_eq!(
        frame.buttons.previous & crate::shared::native_input::MAPPER_B,
        crate::shared::native_input::MAPPER_B
    );
}
