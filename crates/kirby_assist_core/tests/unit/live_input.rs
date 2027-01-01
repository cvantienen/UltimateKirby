use super::*;

// Behavior tests explicitly enable both tools; auto-mash still starts OFF.
fn active_settings() -> LiveSettings {
    LiveSettings {
        auto_mash: true,
        auto_tech: true,
        ..Default::default()
    }
}

#[test]
fn controller_and_assistance_defaults() {
    let defaults = LiveConfig::default();
    assert!(defaults.auto_sdi);
    assert!(defaults.auto_di.enabled);
    assert!(defaults.controls.auto_tech);
    assert!(!defaults.controls.auto_mash);
    assert!(defaults.assist.enabled && defaults.assist.drop_defense);
    assert_eq!(defaults.auto_di.mode, crate::assistance::survival::auto_di::Mode::Survival);
    assert!(defaults.auto_turn_tilts_c_stick_tilt_mapping && defaults.decision_trace_enabled);
    assert_eq!(defaults.controls.tech_cooldown, 40);
    assert_eq!(defaults.player_index, 0);
    assert!(defaults.controls.takeover);
    assert_eq!(defaults.sequence_input_delay_frames, 0);
    assert_eq!(defaults.turbo.walk_strength, 0.35);
}

#[test]
fn analog_mash_composes_with_button_takeover_and_restores_fresh_physical_input() {
    use crate::manual_controls::{
        ManualOverlay, TurboOutput, LEFT_STICK_DIRECTIONS, RIGHT_STICK_DIRECTIONS, STICK_CLICKS,
    };
    use crate::shared::native_input::{ButtonTrace, MapperButtonOverlay, mapper_buttons};
    let settings = LiveSettings {
        takeover: true,
        ..active_settings()
    };
    let mut controls = RawAutoControls::default();
    let mut buttons = MapperButtonOverlay::default();
    let mut manual = ManualOverlay::default();
    let blocked = RIGHT_STICK_DIRECTIONS | STICK_CLICKS;
    let held = mapper_buttons(ASSIST_BUTTONS) | blocked | LEFT_STICK_DIRECTIONS | (1 << 18);
    let human = ButtonTrace {
        held,
        previous: held,
        ..ButtonTrace::default()
    };
    let physical_stick = [0.2, -0.3];
    for tick in 0..12 {
        controls.update(settings, tick, 7, true);
        controls.update(settings, tick, 7, true);
        let stick = controls.mash_stick().unwrap();
        let assisted = buttons.apply(human, 0, ASSIST_BUTTONS);
        let frame = manual.apply_controls(
            assisted,
            physical_stick,
            TurboOutput { stick: Some(stick) },
            0,
            0,
            blocked,
        );
        assert_eq!(frame.stick, stick);
        assert_eq!(
            frame.buttons.held & (mapper_buttons(ASSIST_BUTTONS) | blocked),
            0
        );
        assert_eq!((frame.buttons.held & LEFT_STICK_DIRECTIONS).count_ones(), 1);
        assert_ne!(frame.buttons.held & (1 << 18), 0, "menu is never owned");
    }
    controls.update(settings, 12, 7, false);
    assert_eq!(controls.mash_stick(), None);
    let assisted = buttons.apply(human, 0, 0);
    let frame = manual.apply_controls(assisted, physical_stick, TurboOutput::default(), 0, 0, 0);
    assert_eq!(frame.stick, physical_stick);
    assert_eq!(frame.buttons.held, human.held);
    assert_eq!(
        manual
            .apply_controls(human, physical_stick, TurboOutput::default(), 0, 0, 0)
            .buttons,
        human
    );
}

#[test]
fn enabled_mash_cycles_the_stick_without_disabling_tech() {
    let table = "auto_mash = true\ntakeover = true".parse().unwrap();
    let config = LiveConfig::from_toml_table(&table).unwrap();
    let mut controls = RawAutoControls::default();
    for tick in 0..4 {
        controls.update(config.controls, tick, 1, true);
        assert!(controls.mash_stick().is_some());
    }
    assert!(config.controls.auto_tech);
}

#[test]
fn control_layout_accepts_default_and_rejects_unknown_names() {
    use crate::shared::native_input::ControlLayout;
    assert_eq!(LiveConfig::default().control_layout, ControlLayout::Default);
    assert_eq!(
        LiveConfig::parse("control_layout = DEFAULT")
            .unwrap()
            .control_layout,
        ControlLayout::Default
    );
    assert!(LiveConfig::parse("control_layout = custom").is_err());
}

#[test]
fn analog_cycle_advances_once_per_update_and_restarts_on_exit_or_reassignment() {
    let mut controls = RawAutoControls::default();
    let settings = active_settings();
    let expected = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]];
    for tick in 0..12 {
        controls.update(settings, tick, 10, true);
        assert_eq!(controls.mash_stick(), Some(expected[(tick % 4) as usize]));
        controls.update(settings, tick, 10, true);
        assert_eq!(controls.mash_stick(), Some(expected[(tick % 4) as usize]));
    }
    controls.update(settings, 12, 10, false);
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 13, 10, true);
    assert_eq!(controls.mash_stick(), Some(expected[0]));
    controls.update(settings, 14, 10, true);
    assert_eq!(controls.mash_stick(), Some(expected[1]));
    controls.update(settings, 14, 11, true);
    assert_eq!(controls.mash_stick(), Some(expected[0]));
}

#[test]
fn analog_mash_reentry_after_duplicate_exit_or_disabled_interval_restarts_cycle() {
    let settings = active_settings();
    let disabled = LiveSettings {
        auto_mash: false,
        ..settings
    };
    for (cancel_tick, cancel_settings, active) in [
        (1, settings, false),
        (1, disabled, true),
        (2, disabled, true),
        (1, LiveSettings { enabled: false, ..settings }, true),
        (2, LiveSettings { enabled: false, ..settings }, true),
    ] {
        let mut controls = RawAutoControls::default();
        controls.update(settings, 0, 1, true);
        controls.update(settings, 1, 1, true);
        assert_eq!(controls.mash_stick(), Some([0.0, 1.0]));
        controls.update(cancel_settings, cancel_tick, 1, active);
        assert_eq!(controls.mash_stick(), None);
        // Cancellation is immediate, but another poll cannot manufacture a flick.
        controls.update(settings, cancel_tick, 1, true);
        assert_eq!(controls.mash_stick(), None);
        controls.update(settings, cancel_tick + 1, 1, true);
        assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
        controls.update(settings, cancel_tick + 2, 1, true);
        assert_eq!(controls.mash_stick(), Some([0.0, 1.0]));
    }
}

#[test]
fn disabling_and_input_clock_reset_cancel_old_stick_output() {
    let mut controls = RawAutoControls::default();
    let settings = active_settings();
    controls.update(settings, 20, 1, true);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
    controls.update(
        LiveSettings {
            enabled: false,
            ..settings
        },
        20,
        1,
        true,
    );
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 20, 1, true);
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 21, 1, true);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
    controls.update(settings, 0, 1, true);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
}

#[test]
fn instruction_scan_requires_a_single_aligned_match() {
    let pattern = [1, 2, 3, 4];
    assert_eq!(
        unique_instruction_offset(&[0, 0, 0, 0, 1, 2, 3, 4], &pattern),
        Some(4)
    );
    assert_eq!(
        unique_instruction_offset(&[1, 2, 3, 4, 1, 2, 3, 4], &pattern),
        None
    );
    assert_eq!(unique_instruction_offset(&[0, 1, 2, 3, 4], &pattern), None);
    assert_eq!(unique_instruction_offset(&pattern, &[]), None);
    assert_eq!(unique_instruction_offset(&[], &pattern), None);
}
#[test]
fn followups_are_independent_kirby_settings_not_global_switches() {
    use crate::fighters::{fighter_kinds::KIRBY, fighter_tuning::{FAIR_FOLLOWUP, TRIP_FOLLOWUP}};
    use crate::sequence_config::Catalog;
    let catalog = Catalog::parse_toml("[kirby.settings]\nfair_followup=false").unwrap();
    assert_eq!(catalog.tuning[&KIRBY].get(FAIR_FOLLOWUP), 0.);
    assert_eq!(catalog.tuning[&KIRBY].get(TRIP_FOLLOWUP), 1.);
    assert!(Catalog::parse_toml("[mario.settings]\ntrip_followup=true").is_err());
}

#[test]
fn hitstop_releases_cached_mash_without_advancing_or_replaying_the_frozen_tick() {
    let mut controls = RawAutoControls::default();
    let settings = active_settings();
    controls.update(settings, 8, 1, true);
    controls.pause_inputs();
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 8, 1, true);
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 9, 1, true);
    assert_eq!(controls.mash_stick(), Some([0.0, 1.0]));
}
