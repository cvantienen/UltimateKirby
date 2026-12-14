// Existing regression cases for `live_input`. Kept outside the runtime code.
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
fn diagnostic_switches_are_independent_default_off_and_validate_booleans() {
    for key in ["diagnostic_assistance_enabled", "diagnostic_menu_enabled", "diagnostic_master_switch_enabled", "diagnostic_recording_enabled", "diagnostic_attack_tracking_enabled"] {
        let cfg = LiveConfig::parse(&format!("{key} = true")).unwrap();
        let enabled = [cfg.diagnostic_assistance_enabled, cfg.diagnostic_menu_enabled, cfg.diagnostic_master_switch_enabled, cfg.diagnostic_recording_enabled, cfg.diagnostic_attack_tracking_enabled];
        assert_eq!(enabled.into_iter().filter(|v| *v).count(), 1);
        let cfg = LiveConfig::parse(&format!("{key} = false")).unwrap();
        assert!(!cfg.diagnostic_assistance_enabled && !cfg.diagnostic_menu_enabled && !cfg.diagnostic_master_switch_enabled && !cfg.diagnostic_recording_enabled && !cfg.diagnostic_attack_tracking_enabled);
        assert!(LiveConfig::parse(&format!("{key} = enabled")).is_err());
    }
    for (old, replacement) in [("diagnostic_live_execution", "diagnostic_assistance_enabled"), ("diagnostic_additional_systems", "diagnostic_menu_enabled")] {
        assert!(LiveConfig::parse(&format!("{old} = true")).unwrap_err().contains(replacement));
    }
}

#[test]
fn automatic_damage_sticks_default_off_and_saved_preferences_remain_readable() {
    let defaults = LiveConfig::default();
    assert!(!defaults.auto_sdi);
    assert!(!defaults.auto_di.enabled);
    assert!(!defaults.controls.auto_tech);
    assert!(!defaults.controls.auto_mash);
    let menu = crate::settings_menu::MenuSelection::new(
        &crate::fighters::fighter_profiles::presets::MenuPresets::default(),
    );
    assert!(!menu.auto_tech);

    let saved = LiveConfig::parse("auto_sdi = true\nauto_di = true\nauto_di_mode = escape\nauto_tech = true\nauto_mash = true")
        .unwrap();
    assert!(saved.auto_sdi);
    assert!(saved.auto_di.enabled);
    assert!(saved.controls.auto_tech);
    assert!(saved.controls.auto_mash);
    assert_eq!(
        saved.auto_di.mode,
        crate::shared::survival::auto_di::Mode::Escape
    );
}

#[test]
fn battle_logger_defaults_and_explicit_settings_are_parsed() {
    for config in [LiveConfig::default(), LiveConfig::parse("").unwrap()] {
        assert!(config.battle_log_enabled);
        assert_eq!(config.battle_log_max_mib, 18);
    }
    for limit in [1, 4, 8, 12, 13, 18, 19, 24] {
        let config = LiveConfig::parse(&format!(
            "battle_log_enabled = false\nbattle_log_max_mib = {limit} # MiB"
        ))
        .unwrap();
        assert!(!config.battle_log_enabled);
        assert_eq!(config.battle_log_max_mib, limit);
    }
}

#[test]
fn battle_logger_rejects_invalid_settings_even_when_disabled() {
    for value in ["0", "25", "-1", "1.5", "NaN", "4294967296"] {
        assert!(LiveConfig::parse(&format!(
            "battle_log_enabled = false\nbattle_log_max_mib = {value}"
        ))
        .is_err());
    }
    for value in ["1", "yes", "TRUE"] {
        assert!(LiveConfig::parse(&format!("battle_log_enabled = {value}")).is_err());
    }
    assert!(LiveConfig::parse("battle_log_unknown = true").is_err());
}

#[test]
fn battle_logger_settings_survive_catalog_menu_save() {
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    use crate::sequence_config::{layout, persist, Catalog};
    let source = "[universal.settings]\nbattle_log_enabled = false\nbattle_log_max_mib = 3\n[kirby.neutral.first]\nstart_delay = 0\ndefault = true\nactions = grab\n[kirby.neutral.second]\nstart_delay = 0\nactions = wait:2,jab\n";
    let updated = persist::set_default(source, 6, PresetSlot::Neutral, "second").unwrap();
    let saved = layout::for_save(source, updated).unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    let config = LiveConfig::parse(catalog.universal.as_deref().unwrap()).unwrap();
    assert!(!config.battle_log_enabled);
    assert_eq!(config.battle_log_max_mib, 3);

    let bundled = Catalog::parse_toml(include_str!(
        "../../../../deployment/ultimate/kirby_assist/config.toml"
    ))
    .unwrap();
    let config = LiveConfig::parse(bundled.universal.as_deref().unwrap()).unwrap();
    assert!(config.battle_log_enabled);
    assert_eq!(config.battle_log_max_mib, 12);
}

#[test]
fn sequence_input_delay_config_is_opt_in_and_bounded() {
    assert_eq!(
        LiveConfig::parse("").unwrap().sequence_input_delay_frames,
        0
    );
    assert_eq!(
        LiveConfig::parse("sequence_input_delay_frames=6")
            .unwrap()
            .sequence_input_delay_frames,
        6
    );
    for value in ["-1", "121", "NaN", "2.5"] {
        assert!(LiveConfig::parse(&format!("sequence_input_delay_frames={value}")).is_err());
    }
}
#[test]
fn direct_config_selects_one_controller_and_takeover_tools() {
    let config = LiveConfig::parse(include_str!(
        "../../../../deployment/ultimate/kirby_assist/config.txt"
    ))
    .unwrap();
    assert_eq!(config.player_index, 0);
    assert!(config.controls.takeover);
    assert!(!config.controls.auto_mash && config.controls.auto_tech);
}

#[test]
fn analog_mash_composes_with_button_takeover_and_restores_fresh_physical_input() {
    use crate::manual_controls::{
        ManualOverlay, TurboOutput, LEFT_STICK_DIRECTIONS, RIGHT_STICK_DIRECTIONS, STICK_CLICKS,
    };
    use crate::shared::native_input::mapper_buttons;
    use crate::shared::native_input::ButtonTrace;
    use crate::shared::native_input::MapperButtonOverlay;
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
        let requested = controls.update(settings, tick, 7, true, false);
        assert_eq!(
            requested, 0,
            "analog mash must never press an action button"
        );
        assert_eq!(controls.update(settings, tick, 7, true, false), requested);
        let stick = controls.mash_stick().unwrap();
        let assisted = buttons.apply(human, requested, ASSIST_BUTTONS);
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
    assert_eq!(controls.update(settings, 12, 7, false, false), 0);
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
fn bundled_config_keeps_analog_mash_and_extended_prediction() {
    let config = LiveConfig::parse(include_str!(
        "../../../../deployment/ultimate/kirby_assist/config.txt"
    ))
    .unwrap();
    assert!(config.assist.enabled);
    assert_eq!(config.assist.horizontal_range, 20.0);
    assert_eq!(config.assist.vertical_range, 10.0);
    assert_eq!(config.assist.follow_range, 40.0);
    assert_eq!(config.assist.follow_vertical_range, 48.0);
    assert!(!config.assist.auto_position);
    assert!(config.assist.manual_spacing);
    assert_eq!(config.assist.walk_strength, 0.35);
    assert_eq!(config.assist.stand_distance, 10.0);
    assert_eq!(config.assist.move_strength, 0.65);
    assert_eq!(
        config.assist.grab_button,
        crate::shared::native_input::MAPPER_R
    );
    assert_eq!(config.turbo.walk_strength, 0.35);
    assert_eq!(config.lookahead, 5.0);
}

fn assert_unsupported_setting(key: &str, value: &str) {
    let source = format!("auto_tech = true\n\n# saved setting\n {key} = {value} # migrate");
    assert_eq!(
        LiveConfig::parse(&source).unwrap_err(),
        format!("invalid config line 4: {key} = {value}")
    );
}

#[test]
fn retired_dpad_shortcut_flags_are_rejected() {
    for key in ["dpad_b_reverse", "dpad_slide"] {
        for value in ["true", "false", "invalid"] {
            assert_unsupported_setting(key, value);
        }
    }
}

#[test]
fn retired_combo_and_ledge_timing_settings_are_rejected() {
    for (key, value) in [
        ("combo_enabled", "true"),
        ("combo_starter", "grab"),
        ("combo_max_start_percent", "30"),
        ("combo_grab_range", "8"),
        ("combo_fair_range", "12"),
        ("ledge_nair_hit_lead_frames", "3"),
        ("ledge_stone_hit_lead_frames", "4"),
        ("ledge_stone_startup_frames", "5"),
        ("ledge_drop_request_timeout_frames", "6"),
        ("turbo_phase_frames", "2"),
        ("ledge_throw_outward", "false"),
    ] {
        assert_unsupported_setting(key, value);
        assert_unsupported_setting(key, "invalid");
    }
}

#[test]
fn retired_tech_debug_is_rejected_regardless_of_value() {
    for value in ["true", "false", "invalid"] {
        assert_unsupported_setting("tech_debug", value);
    }
}

#[test]
fn analog_mash_to_tech_keeps_the_existing_zr_release_and_cooldown() {
    let settings = LiveSettings {
        takeover: true,
        ..active_settings()
    };
    let mut controls = RawAutoControls::default();
    for tick in 0..8 {
        assert_eq!(controls.update(settings, tick, 1, true, false), 0);
        assert!(controls.mash_stick().is_some());
    }
    assert_eq!(
        controls.update_with_buttons(settings, 8, 1, false, true, HID_ZR),
        0
    );
    assert_eq!(controls.mash_stick(), None);
    assert_eq!(controls.update(settings, 9, 1, false, true), HID_ZR);
    assert_eq!(controls.update(settings, 10, 1, false, true), 0);
}

#[test]
fn one_update_tech_opportunity_is_not_delayed_when_zr_is_released() {
    let settings = LiveSettings {
        takeover: true,
        ..active_settings()
    };
    let mut controls = RawAutoControls::default();
    assert_eq!(
        controls.update_with_buttons(settings, 0, 1, false, true, 0),
        HID_ZR
    );
    assert_eq!(
        controls.update_with_buttons(settings, 1, 1, false, false, HID_ZR),
        0
    );
    assert_eq!(
        controls.update_with_buttons(settings, 2, 1, false, true, 0),
        0
    );
}

#[test]
fn retired_ledge_move_and_timing_settings_are_rejected() {
    assert!(
        LiveConfig::parse("ledge_trap = true")
            .unwrap()
            .assist
            .enabled
    );
    assert_unsupported_setting("ledge_getup_attack", "FORWARD_TILT");
    assert_unsupported_setting("ledge_grab_buffer_frames", "99");
}

#[test]
fn retired_throw_setting_is_rejected_and_bundled_capture_is_manual() {
    assert!(!LiveConfig::default().assist.throw_outward);
    for value in ["true", "false", "maybe"] {
        assert_unsupported_setting("ledge_throw_outward", value);
    }
    let supplied = LiveConfig::parse(include_str!(
        "../../../../deployment/ultimate/kirby_assist/config.txt"
    ))
    .unwrap();
    assert!(!supplied.assist.throw_outward);
}

#[test]
fn retired_aerial_settings_are_rejected_and_active_ledge_settings_remain_valid() {
    for (key, value) in [
        ("ledge_jump_response", "fair"),
        ("ledge_fair_range", "11.0"),
        ("ledge_fair_vertical_range", "10.0"),
        ("ledge_fair_delay_frames", "0.0"),
        ("ledge_fair_lead_frames", "4.0"),
        ("ledge_fair_jump_squat_buffer", "true"),
        ("ledge_fair_buffer_frame", "1.0"),
    ] {
        assert_unsupported_setting(key, value);
    }
    let config = LiveConfig::parse("ledge_trap = true\nledge_grab_button = l").unwrap();
    assert!(config.assist.enabled);
    assert_eq!(
        config.assist.grab_button,
        crate::shared::native_input::MAPPER_L
    );
    assert!(!config.controls.auto_mash);
    assert!(!config.controls.auto_tech);
}
#[test]
fn retired_button_mash_settings_are_rejected_and_analog_mash_remains_active() {
    for (key, value) in [
        ("alternate_mash", "true"),
        ("mash_buttons_per_frame", "4"),
        ("mash_interval_frames", "3"),
    ] {
        assert_unsupported_setting(key, value);
    }
    let config = LiveConfig::parse("auto_mash = true\ntakeover = true").unwrap();
    let mut controls = RawAutoControls::default();
    for tick in 0..4 {
        assert_eq!(controls.update(config.controls, tick, 1, true, false), 0);
        assert!(controls.mash_stick().is_some());
    }
    assert!(!config.controls.auto_tech);
}

#[test]
fn startup_config_handles_comments_toggles_and_rejects_mistakes() {
    let config = LiveConfig::parse(
        "# Pro Controller\nenabled = false\nauto_tech = false\nplayer_index = 2\ntech_lookahead_frames = 4 # prediction\n",
    ).unwrap();
    assert!(!config.controls.enabled);
    assert!(!config.controls.auto_tech);
    assert!(!config.controls.auto_mash);
    assert_eq!(config.player_index, 2);
    assert_eq!(config.lookahead, 4.0);
    for invalid in [
        "enabled = yes",
        "ledge_trap = yes",
        "ledge_follow_range = NaN",
        "ledge_follow_vertical_range = 101",
        "ledge_auto_position = yes",
        "ledge_stand_distance = 1",
        "ledge_move_strength = 1.1",
        "ledge_grab_button = ZR",
        "ledge_anti_air_range = NaN",
        "ledge_anti_air_height = 41",
        "ledge_grab_button = A",
        "ledge_trap_range = NaN",
        "ledge_tilt_range = NaN",
        "ledge_grab_range = 21",
        "ledge_trap_range = 21",
        "ledge_trap_vertical_range = 0",
        "turbo_phase_frames = 0",
        "turbo_phase_frames = 11",
        "turbo_walk_strength = NaN",
        "turbo_walk_strength = 0.9",
        "npad_id = 8",
        "npad_id = -1",
        "tech_lookahead_frames = NaN",
        "tech_lookahead_frames = 6",
        "auto_tehc = false",
        "enabled",
    ] {
        assert!(LiveConfig::parse(invalid).is_err(), "accepted {invalid}");
    }
}

#[test]
fn control_layout_parses_explicit_presets_and_rejects_unknown_names() {
    use crate::shared::native_input::ControlLayout;
    assert_eq!(LiveConfig::default().control_layout, ControlLayout::Default);
    assert_eq!(
        LiveConfig::parse("control_layout = brother")
            .unwrap()
            .control_layout,
        ControlLayout::Brother
    );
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
        assert_eq!(controls.update(settings, tick, 10, true, false), 0);
        assert_eq!(controls.mash_stick(), Some(expected[(tick % 4) as usize]));
        controls.update(settings, tick, 10, true, false);
        assert_eq!(controls.mash_stick(), Some(expected[(tick % 4) as usize]));
    }
    controls.update(settings, 12, 10, false, false);
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 13, 10, true, false);
    assert_eq!(controls.mash_stick(), Some(expected[0]));
    controls.update(settings, 14, 10, true, false);
    assert_eq!(controls.mash_stick(), Some(expected[1]));
    controls.update(settings, 14, 11, true, false);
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
    ] {
        let mut controls = RawAutoControls::default();
        controls.update(settings, 0, 1, true, false);
        controls.update(settings, 1, 1, true, false);
        assert_eq!(controls.mash_stick(), Some([0.0, 1.0]));
        controls.update(cancel_settings, cancel_tick, 1, active, false);
        assert_eq!(controls.mash_stick(), None);
        // Cancellation is immediate, but another poll cannot manufacture a flick.
        controls.update(settings, cancel_tick, 1, true, false);
        assert_eq!(controls.mash_stick(), None);
        controls.update(settings, cancel_tick + 1, 1, true, false);
        assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
        controls.update(settings, cancel_tick + 2, 1, true, false);
        assert_eq!(controls.mash_stick(), Some([0.0, 1.0]));
    }
}

#[test]
fn tech_is_one_press_with_cooldown_and_no_timer_bypass() {
    let mut controls = RawAutoControls::default();
    let settings = LiveSettings {
        tech_cooldown: 4,
        ..active_settings()
    };
    assert_eq!(controls.update(settings, 0, 1, false, true), HID_ZR);
    assert_eq!(controls.update(settings, 1, 1, false, false), 0);
    assert_eq!(controls.update(settings, 2, 1, false, true), 0);
    assert_eq!(controls.update(settings, 3, 1, false, false), 0);
    assert_eq!(controls.update(settings, 4, 1, false, true), HID_ZR);
    assert_eq!(controls.update(settings, 5, 1, false, true), 0);
}

#[test]
fn tech_opportunity_that_starts_during_cooldown_fires_when_ready() {
    let settings = LiveSettings {
        tech_cooldown: 4,
        ..active_settings()
    };
    let mut controls = RawAutoControls::default();
    assert_eq!(controls.update(settings, 0, 1, false, true), HID_ZR);
    assert_eq!(controls.update(settings, 1, 1, false, false), 0);
    assert_eq!(controls.update(settings, 2, 1, false, true), 0);
    assert_eq!(controls.update(settings, 3, 1, false, true), 0);
    assert_eq!(controls.update(settings, 4, 1, false, true), HID_ZR);
    assert_eq!(controls.update(settings, 4, 1, false, true), HID_ZR);
    for tick in 5..8 {
        assert_eq!(controls.update(settings, tick, 1, false, true), 0);
    }
    assert_eq!(controls.update(settings, 8, 1, false, true), HID_ZR);
}

#[test]
fn disabling_and_input_clock_reset_cancel_old_stick_output() {
    let mut controls = RawAutoControls::default();
    let settings = active_settings();
    controls.update(settings, 20, 1, true, false);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
    controls.update(
        LiveSettings {
            enabled: false,
            ..settings
        },
        20,
        1,
        true,
        false,
    );
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 20, 1, true, false);
    controls.update(settings, 21, 1, true, false);
    assert_eq!(controls.mash_stick(), Some([0.0, 1.0]));
    controls.update(settings, 0, 1, true, false);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
}

#[test]
fn per_tool_settings_and_tech_priority_cancel_mash_stick() {
    let mut controls = RawAutoControls::default();
    let settings = LiveSettings {
        auto_tech: false,
        ..active_settings()
    };
    assert_eq!(controls.update(settings, 0, 1, false, true), 0);
    assert_eq!(controls.mash_stick(), None);
    controls.update(settings, 1, 1, true, false);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
    controls.update(
        LiveSettings {
            auto_mash: false,
            ..settings
        },
        2,
        1,
        true,
        false,
    );
    assert_eq!(controls.mash_stick(), None);
    let mut controls = RawAutoControls::default();
    assert_eq!(controls.update(active_settings(), 0, 1, true, true), HID_ZR);
    assert_eq!(controls.mash_stick(), None);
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
fn retired_ledge_measurements_are_rejected() {
    for source in [
        "ledge_roll_dash_range = 10.0",
        "ledge_roll_smash_range = 10.0",
        "ledge_roll_distance = auto",
        "ledge_roll_distance = 25.0",
        "ledge_tilt_range = 10.0",
        "ledge_grab_range = 8.0",
        "ledge_anti_air_range = 12.0",
        "ledge_anti_air_height = 18.0",
    ] {
        let (key, value) = source.split_once(" = ").unwrap();
        assert_unsupported_setting(key, value);
    }

    for source in [
        "ledge_roll_dash_range = NaN",
        "ledge_roll_smash_range = inf",
        "ledge_roll_smash_range = 0.0",
        "ledge_roll_distance = NaN",
        "ledge_roll_distance = 1",
        "ledge_roll_distance = 101",
        "ledge_roll_distance = wrong",
        "ledge_tilt_range = NaN",
        "ledge_grab_range = 21",
        "ledge_anti_air_range = inf",
        "ledge_anti_air_height = 41",
    ] {
        let (key, value) = source.split_once(" = ").unwrap();
        assert_unsupported_setting(key, value);
    }
}
#[test]
fn manual_spacing_config_rejects_nonfinite_and_dash_strength_settings() {
    for source in [
        "ledge_walk_strength = NaN",
        "ledge_walk_strength = 0.46",
        "ledge_walk_strength = 0.0",
        "ledge_roll_smash_range = inf",
        "ledge_manual_spacing = maybe",
    ] {
        assert!(LiveConfig::parse(source).is_err(), "{source}");
    }
    let config =
        LiveConfig::parse("ledge_manual_spacing = true\nledge_walk_strength = 0.4").unwrap();
    assert!(config.assist.manual_spacing);
    assert_eq!(config.assist.walk_strength, 0.4);
}
#[test]
fn player_slot_accepts_canonical_key_and_rejects_legacy_alias() {
    assert_eq!(LiveConfig::default().player_index, 0);
    assert_eq!(
        LiveConfig::parse("player_index = 0").unwrap().player_index,
        0
    );
    assert_eq!(
        LiveConfig::parse("player_index = 3").unwrap().player_index,
        3
    );
    assert!(LiveConfig::parse("npad_id = 2").is_err());
    for invalid in ["player_index = 8", "player_index = -1"] {
        assert!(LiveConfig::parse(invalid).is_err());
    }
}

#[test]
fn retired_turbo_switches_are_rejected() {
    for key in ["r3_turbo", "l3_turbo", "dpad_turbo"] {
        for value in ["true", "false", "maybe"] {
            assert_unsupported_setting(key, value);
        }
    }
}

#[test]
fn fair_first_hit_followup_has_a_startup_disable_option() {
    assert!(LiveConfig::default().kirby_fair1_smash);
    assert!(
        !LiveConfig::parse("kirby_fair1_smash = false")
            .unwrap()
            .kirby_fair1_smash
    );
}

#[test]
fn trip_and_sdi_defaults_disable_independently_and_reject_bad_values() {
    let defaults = LiveConfig::parse("").unwrap();
    assert!(defaults.down_tilt_trip_smash && !defaults.auto_sdi);
    let disabled = LiveConfig::parse("down_tilt_trip_smash = false\nauto_sdi = false").unwrap();
    assert!(!disabled.down_tilt_trip_smash && !disabled.auto_sdi);
    assert!(LiveConfig::parse("auto_sdi = fastest").is_err());
    assert!(LiveConfig::parse("down_tilt_trip_smash = maybe").is_err());
}

#[test]
fn standalone_turn_tilts_parse_selected_directions_without_a_recipe() {
    for (directions, expected) in [
        ("f", [false, true, false]),
        ("u,d", [true, false, true]),
        ("f,u,d", [true, true, true]),
    ] {
        let config = LiveConfig::parse(&format!(
            "auto_turn_tilts_active = true\nauto_turn_tilts = {directions}\nauto_turn_tilts_c_stick_tilt_mapping = true"
        ))
        .unwrap();
        assert!(config.auto_turn_tilts_active);
        assert!(config.auto_turn_tilts_c_stick_tilt_mapping);
        assert_eq!(
            [
                config.auto_turn_tilts.down,
                config.auto_turn_tilts.forward,
                config.auto_turn_tilts.up
            ],
            expected
        );
    }
    assert!(!LiveConfig::default().auto_turn_tilts_active);
    assert_unsupported_setting("auto_turn_tilit_active", "true");
    assert!(
        LiveConfig::parse("auto_turn_tilts_active = true\nauto_turn_tilts = sideways").is_err()
    );
}

#[test]
fn retired_roll_window_is_rejected_regardless_of_value() {
    for value in ["0", "1", "13", "99", "retired"] {
        assert_unsupported_setting("ledge_roll_hit_window_frames", value);
    }
}

#[test]
fn config_errors_name_the_offending_line_and_validation_group() {
    let error = |source: &str| LiveConfig::parse(source).unwrap_err();
    assert_eq!(
        error("enabled = true\n\n# note\nauto_tech = maybe # why"),
        "invalid config line 4: auto_tech = maybe"
    );
    assert_eq!(error("auto_tech"), "invalid config line 1: auto_tech");
    assert_eq!(error("nope = 1"), "invalid config line 1: nope = 1");
    for (source, message) in [
        (
            "ledge_walk_strength = 0.5",
            "ledge walk strength must be finite 0.1..0.45",
        ),
        (
            "ledge_roll_smash_range = 21",
            "invalid config line 1: ledge_roll_smash_range = 21",
        ),
        (
            "ledge_trap_vertical_range = 21",
            "ledge trap ranges must be finite and 1..20",
        ),
        (
            "ledge_grab_range = 0.5",
            "invalid config line 1: ledge_grab_range = 0.5",
        ),
        (
            "ledge_move_strength = 0",
            "invalid ledge follow, position, or grab buffer settings",
        ),
        (
            "ledge_roll_distance = 1",
            "invalid config line 1: ledge_roll_distance = 1",
        ),
        (
            "ledge_anti_air_height = 0",
            "invalid config line 1: ledge_anti_air_height = 0",
        ),
        (
            "turbo_phase_frames = 11",
            "invalid config line 1: turbo_phase_frames = 11",
        ),
        (
            "turbo_walk_strength = 0.7",
            "turbo_walk_strength must be 0.05..0.6",
        ),
        (
            "player_index = 8",
            "player_index must be 0..7; tech_lookahead_frames must be 1..5",
        ),
        (
            "auto_di_survival_speed = 31",
            "auto_di_survival_speed must be finite and 0.1..30",
        ),
    ] {
        assert_eq!(error(source), message, "{source}");
    }
}

#[test]
fn config_choices_keep_their_original_case_rules_and_later_keys_win() {
    use crate::shared::native_input::MAPPER_L;
    use crate::shared::native_input::MAPPER_ZL;
    assert!(LiveConfig::parse("auto_di_mode = Survival").is_err());
    assert_eq!(
        LiveConfig::parse("auto_di_mode = escape")
            .unwrap()
            .auto_di
            .mode,
        crate::shared::survival::auto_di::Mode::Escape
    );
    for (value, button) in [("l", MAPPER_L), ("Zl", MAPPER_ZL)] {
        let config = LiveConfig::parse(&format!("ledge_grab_button = {value}")).unwrap();
        assert_eq!(config.assist.grab_button, button);
    }
    assert_unsupported_setting("ledge_roll_distance", "AUTO");
    let config = LiveConfig::parse("tech_cooldown_frames = 9\ntech_cooldown_frames = 12").unwrap();
    assert_eq!(config.controls.tech_cooldown, 12);
}
