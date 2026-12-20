use super::*;
use crate::sequence_config::{persist, Catalog};
#[test]
fn spacing_settings_round_trip_and_display_in_their_own_units() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_margin", "1.5").unwrap();
    tuning.set("auto_spacing_aggression", "75").unwrap();
    tuning.set("auto_spacing_poke", "2").unwrap();
    tuning.set("auto_spacing_aerial", "1").unwrap();
    for (key, invalid) in [("auto_spacing_poke", "4"), ("auto_spacing_aerial", "6"),
        ("auto_spacing_aerial", "1.5")] {
        assert!(Tuning::default().set(key, invalid).is_err());
    }
    tuning.set("auto_spacing_corner_pressure", "0").unwrap();
    tuning.set("auto_spacing_adaptive", "0").unwrap();
    tuning.set("auto_spacing_bait_interval", "14").unwrap();
    tuning.set("auto_spacing_air_retreat_stick", "0").unwrap();
    tuning.set("auto_spacing_engagement_height", "7.5").unwrap();
    tuning.set("auto_spacing_retreat_forecast", "6.5").unwrap();
    let saved = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::KIRBY, tuning).unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    let loaded = catalog.tuning[&crate::fighters::fighter_kinds::KIRBY];
    assert_eq!(loaded, tuning);
    let config = loaded.auto_spacing(crate::fighters::fighter_kinds::KIRBY);
    assert_eq!(config.poke, 2);
    assert_eq!(config.aerial, 1);
    assert_eq!(config.engagement_height, 7.5);
    for invalid in ["-0.01", "150.01", "NaN", "inf"] {
        assert!(Tuning::default().set("auto_spacing_engagement_range", invalid).is_err());
    }
    for invalid in ["-0.01", "100.01", "NaN", "inf"] {
        assert!(Tuning::default().set("auto_spacing_engagement_height", invalid).is_err());
    }
    let p = crate::fighters::fighter_profiles::presets::MenuPresets::default();
    let mut menu = crate::settings_menu::MenuSelection::new(&p);
    menu.tuning = loaded;
    menu.set_training_category(3);
    menu.tuning_row = COUNT + crate::settings_menu::MenuSelection::tuning_section_index(AUTO_SPACING_ENGAGEMENT_HEIGHT);
    menu.menu_hidden = false;
    menu.input(crate::shared::native_input::MAPPER_L, &p);
    menu.input(crate::shared::native_input::MAPPER_L | crate::settings_menu::MENU_STICK_CLICK, &p);
    menu.input(crate::shared::native_input::MAPPER_L, &p);
    let panel = menu.recipe_panel(&p);
    assert!(panel.rows.iter().any(|row| matches!(&row.widget,
        crate::settings_menu::PanelWidget::Choice { label, value }
        if label == "Spacing: estimated cross-axis coverage (units)" && value == "7.5 units *"
    )));
    let body = panel.body.join("\n");
    assert!(body.contains("Spacing: ground attack: Down tilt"), "{body}");
    assert!(body.contains("Spacing: air attack: Fair / Bair"), "{body}");
    assert!(!body.contains("Spacing: legacy ground retreat"), "{body}");
    assert!(!body.contains("Spacing: max air retreat stick"));
    assert!(!body.contains("Spacing: retreat forecast"));
    assert!(body.contains("Spacing: estimated cross-axis coverage (units): 7.5"), "{body}");
}

/// Startup-loaded per-fighter tuning overrides.
const SOURCE: &str = "# keep recipes\n[kirby.neutral.nair]\nstart_delay=0\nactions=nair\n[yoshi.neutral.grab]\nstart_delay=0\nactions=grab:fighter_range\n";
/// Regression test for `saved_overrides_are_per_fighter_and_preserve_recipes`.
#[test]
fn saved_overrides_are_per_fighter_and_preserve_recipes() {
    let mut tuning = Tuning::default();
    tuning.set("auto_walk_ledge_percent", "28").unwrap();
    tuning.set("grab_range", "14.5").unwrap();
    tuning.set("auto_walk_default", "true").unwrap();
    tuning.set("counter_aim_after_activation", "true").unwrap();
    let output = persist::update_tuning(SOURCE, 5, tuning).unwrap();
    assert!(output.starts_with(SOURCE));
    let catalog = Catalog::parse(&output).unwrap();
    assert_eq!(catalog.len(), 2);
    assert_eq!(catalog.tuning.get(&5), Some(&tuning));
    assert!(catalog.tuning.get(&6).is_none());
    let recipe = catalog
        .find(
            5,
            crate::fighters::fighter_profiles::presets::PresetSlot::Neutral,
            "grab",
        )
        .unwrap();
    let renamed = persist::update_named(
        &output,
        5,
        crate::fighters::fighter_profiles::presets::PresetSlot::Neutral,
        "grab",
        recipe,
        false,
        Some("Named grab"),
    )
    .unwrap();
    assert_eq!(Catalog::parse(&renamed).unwrap().tuning[&5], tuning);

    let cleared = persist::update_tuning(&output, 5, Tuning::default()).unwrap();
    assert!(cleared.starts_with(SOURCE));
    assert_eq!(cleared.matches("[yoshi.settings]").count(), 1);
    assert_eq!(
        Catalog::parse(&cleared).unwrap().tuning[&5],
        Tuning::default()
    );
}
/// Regression test for `invalid_settings_reject_before_loading`.
#[test]
fn invalid_settings_reject_before_loading() {
    for text in [
        "walk_strength=NaN",
        "walk_strength=0.9",
        "grab_range=-1",
        "unknown=4",
        "manual_spacing=1",
        "walk_strength=0.2\nwalk_strength=0.3",
    ] {
        assert!(
            Catalog::parse(&format!("[yoshi.settings]\n{text}")).is_err(),
            "{text}"
        );
    }
    assert!(Catalog::parse("[yoshi.settings]\n[yoshi.settings]\n").is_err());
}
#[test]
fn removed_spacing_settings_are_rejected() {
    for key in ["auto_spacing_ground_speed", "auto_spacing_ground_move", "auto_spacing_aerial_startup", "counter_default", "auto_grab_dash_range", "auto_position"] {
        assert!(Tuning::default().set(key, "1").is_err(), "{key}");
    }
}

#[test]
fn active_auto_spacing_overrides_roundtrip_independently() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_minimum_distance", "14.5").unwrap();
    tuning.set("auto_spacing_engagement_range", "23.5").unwrap();
    let output = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::YOSHI, tuning).unwrap();
    let loaded = Catalog::parse(&output).unwrap().tuning[&crate::fighters::fighter_kinds::YOSHI];
    assert_eq!(loaded, tuning);
    let config = loaded.auto_spacing(crate::fighters::fighter_kinds::YOSHI);
    assert_eq!(config.engagement_range, 23.5);
}
#[test]
fn auto_spacing_rejects_invalid_fields() {
    for text in [
        "auto_spacing_aerial_move=6",
        "auto_spacing_ground_move=-1",
        "auto_spacing_ground_startup=0",
        "auto_spacing_ground_active_frames=301",
        "auto_spacing_aerial_reach=-1",
        "auto_spacing_aerial_height=inf",
        "auto_spacing_aerial_commitment=0",
        "auto_spacing_ground_speed=1.01",
        "auto_spacing_maximum_drift=-0.1",
        "auto_spacing_minimum_drift=NaN",
        "auto_spacing_ground_braking=1",
        "auto_spacing_air_braking=maybe",
        "auto_spacing_braking_distance=-1",
        "auto_spacing_braking_distance=NaN",
        "auto_spacing_reactive_retreat_distance=34",
    ] {
        assert!(
            Catalog::parse(&format!("[yoshi.settings]\n{text}")).is_err(),
            "{text}"
        );
    }
}
#[test]
fn auto_spacing_defaults_resolve_by_fighter_and_match_menu() {
    for kind in [
        crate::fighters::fighter_kinds::LUCINA,
        crate::fighters::fighter_kinds::YOSHI,
        crate::fighters::fighter_kinds::KIRBY,
    ] {
        let config = Tuning::default().auto_spacing(kind);
        let menu = Tuning::values(AssistSettings {
            fighter_kind: kind,
            ..AssistSettings::default()
        });
        assert_eq!(config.engagement_height, menu[AUTO_SPACING_ENGAGEMENT_HEIGHT]);
        assert_eq!(config.engagement_height, 12.);
        assert_eq!(config.engagement_range, 20.);
        assert!(Tuning::visible(kind, AUTO_SPACING_ENGAGEMENT_HEIGHT));
    }
}
#[test]
fn fighter_local_tuning_follows_verified_adapters_and_shared_policies_remain_available() {
    use crate::config::button_bindings::Mode;
    use crate::fighters::fighter_kinds::PLAYABLE_KIND_COUNT;
    for kind in -1..=PLAYABLE_KIND_COUNT {
        for index in [CROUCH_RANGE, CROUCH_HEIGHT] {
            assert_eq!(Tuning::visible(kind, index), Mode::IdleCrouch.supports(kind));
        }
        for index in COUNTER_STARTUP..=COUNTER_MARGIN {
            assert_eq!(Tuning::visible(kind, index), crate::fighters::lucina::supports(kind));
        }
        assert_eq!(Tuning::visible(kind, COUNTER_AIM_AFTER_ACTIVATION),
            crate::fighters::lucina::supports(kind));
        for index in REFLECT_DEFAULT..=REFLECT_MAX_HOLD {
            assert_eq!(Tuning::visible(kind, index), crate::fighters::game_and_watch::supports(kind));
        }
        for index in [GRAB_RANGE, SHIELD_FORECAST, TECH_HALF_WIDTH,
            AUTO_SPACING_POKE, AUTO_SPACING_AERIAL, AUTO_WALK_LEDGE_PERCENT] {
            assert!(Tuning::visible(kind, index));
        }
    }
}

#[test]
fn applied_values_change_manual_caps_without_changing_recipe_inputs() {
    let base = AssistSettings::default();
    let mut tuning = Tuning::default();
    tuning.set("auto_walk_ledge_percent", "28").unwrap();
    tuning.set("auto_walk_spacing_percent", "100").unwrap();
    tuning.set("grab_range", "14.5").unwrap();
    let settings = tuning.apply(base);
    assert_eq!(settings.auto_walk_ledge_percent, 28.);
    assert_eq!(settings.auto_walk_spacing_percent, base.auto_walk_spacing_percent);
    assert_eq!(settings.fighter.grab.standing_range, 14.5);
    assert_eq!(settings.sequence_overrides, base.sequence_overrides);
}

#[test]
fn every_tuning_row_has_unique_metadata_and_round_trips_at_its_limits() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::sequence_config::toml_format;
    for upper in [false, true] {
        let mut tuning = Tuning::default();
        for (i, key) in KEYS.iter().enumerate() {
            assert!(!KEYS[..i].contains(key) && !RETIRED_KEYS.contains(key), "{key}");
            assert!(!LABELS[i].is_empty() && !HINTS[i].is_empty(), "{key}");
            assert!(Tuning::section(i) < SECTIONS.len(), "{key}");
            let (lo, hi, step) = Tuning::bounds(i);
            assert!(lo < hi && step > 0. && step <= hi - lo, "{key}");
            let value = if upper { hi } else { lo };
            let text = if Tuning::is_bool(i) { upper.to_string() } else { value.to_string() };
            tuning.set(key, &text).unwrap();
            let reset = Tuning::body_dimension(i) && value == 0.;
            assert_eq!(tuning.0[i], (!reset).then_some(value), "{key}");
            for bad in [lo - step, hi + step, f32::NAN, f32::INFINITY] {
                assert!(Tuning::default().set(key, &bad.to_string()).is_err(), "{key}");
            }
        }
        let text = persist::update_tuning("", KIRBY, tuning).unwrap();
        assert_eq!(Catalog::parse(&text).unwrap().tuning[&KIRBY], tuning);
        let toml = toml_format::persist::update_tuning("", KIRBY, tuning).unwrap();
        assert_eq!(Catalog::parse_toml(&toml).unwrap().tuning[&KIRBY], tuning);
    }
}

#[test]
fn invalid_in_memory_overrides_cannot_be_saved_in_either_format() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::sequence_config::toml_format;
    for (index, value) in [
        (AUTO_DI_DEFAULT, 0.5),
        (AUTO_SPACING_AERIAL, 1.5),
        (GRAB_DODGE_LOOKAHEAD, 9.),
        (TECH_HALF_WIDTH, f32::NAN),
    ] {
        let mut tuning = Tuning::default();
        tuning.0[index] = Some(value);
        assert!(persist::update_tuning("", KIRBY, tuning).is_err());
        assert!(toml_format::persist::update_tuning("", KIRBY, tuning).is_err());
    }
}
