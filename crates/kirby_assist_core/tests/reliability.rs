use kirby_assist_core::live_input::{LiveSettings, RawAutoControls, HID_ZR};
use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput};
use kirby_assist_core::shared::native_input::ButtonTrace;
use kirby_assist_core::shared::native_input::MAPPER_A;
use kirby_assist_core::shared::native_input::MAPPER_ZR;
use kirby_assist_core::shared::controller::input::arbitrate;
use kirby_assist_core::shared::controller::input::ButtonSet;
use kirby_assist_core::shared::controller::input::ControllerFrame;
use kirby_assist_core::shared::controller::input::InputPermissions;
use kirby_assist_core::shared::controller::input::InputRecipe;

#[test]
fn one_native_history_releases_ledge_attack_and_creates_a_fresh_tech_edge() {
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_A | MAPPER_ZR,
        previous: MAPPER_A | MAPPER_ZR,
        ..ButtonTrace::default()
    };
    let ledge = overlay.apply_controls(
        human,
        [0.0, 0.0],
        TurboOutput::default(),
        0,
        MAPPER_A,
        MAPPER_A | MAPPER_ZR,
    );
    assert_eq!(ledge.buttons.held, MAPPER_A);
    let tech = overlay.apply_controls(
        human,
        [0.0, 0.0],
        TurboOutput::default(),
        0,
        MAPPER_ZR,
        MAPPER_A | MAPPER_ZR,
    );
    assert_eq!(tech.buttons.pressed & MAPPER_ZR, MAPPER_ZR);
    assert_eq!(tech.buttons.released & MAPPER_A, MAPPER_A);
    assert_eq!(tech.buttons.previous & MAPPER_ZR, 0);
}

#[test]
fn raw_scheduler_cancellation_wins_even_on_an_identical_native_tick() {
    let mut controls = RawAutoControls::default();
    let settings = LiveSettings {
        auto_mash: true,
        auto_tech: true,
        ..Default::default()
    };
    controls.update(settings, 1, 1, true, false);
    assert!(controls.mash_stick().is_some());
    assert_eq!(controls.update(settings, 1, 1, false, false), 0);
    assert!(controls.mash_stick().is_none());
    assert_eq!(controls.update(settings, 2, 1, false, true), HID_ZR);
    assert_eq!(controls.update(settings, 2, 1, false, false), 0);
}

#[test]
fn arbitration_reports_only_buttons_actually_added() {
    let human = ControllerFrame {
        buttons: ButtonSet::ATTACK,
        ..ControllerFrame::default()
    };
    let result = arbitrate(
        human,
        InputRecipe::buttons(ButtonSet::ATTACK),
        InputPermissions::default(),
    );
    assert_eq!(result.added_buttons, ButtonSet::EMPTY);
    assert_eq!(result.frame, human);
}

#[test]
fn paused_scheduler_does_not_replay_a_cached_tech_press_when_the_clock_is_still_frozen() {
    let mut controls = RawAutoControls::default();
    let settings = LiveSettings {
        auto_tech: true,
        ..Default::default()
    };
    assert_eq!(controls.update(settings, 1, 1, false, true), HID_ZR);
    let remaining = controls.tech_cooldown_remaining();
    controls.pause_inputs();
    assert_eq!(controls.update(settings, 1, 1, false, true), 0);
    assert_eq!(controls.tech_cooldown_remaining(), remaining);
}

#[test]
fn additive_tech_request_is_applied_without_takeover_or_reserved_dpad() {
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_A,
        previous: MAPPER_A,
        ..ButtonTrace::default()
    };
    let press = overlay.apply_controls(human, [0.2, 0.0], TurboOutput::default(), 0, MAPPER_ZR, 0);
    assert_eq!(press.buttons.held, MAPPER_A | MAPPER_ZR);
    assert_eq!(press.buttons.pressed, MAPPER_ZR);
    let release = overlay.apply_controls(human, [0.2, 0.0], TurboOutput::default(), 0, 0, 0);
    assert_eq!(release.buttons.released, MAPPER_ZR);
    assert_eq!(release.buttons.held, MAPPER_A);
}
