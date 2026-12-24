use super::*;
use crate::sequence_config::{persist, Catalog};
#[test]
fn spacing_attack_choices_round_trip_and_display() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_poke", "2").unwrap();
    tuning.set("auto_spacing_aerial", "1").unwrap();
    for (key, invalid) in [("auto_spacing_poke", "4"), ("auto_spacing_aerial", "6"),
        ("auto_spacing_aerial", "1.5")] {
        assert!(Tuning::default().set(key, invalid).is_err());
    }
    let saved = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::KIRBY, tuning).unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    let loaded = catalog.tuning[&crate::fighters::fighter_kinds::KIRBY];
    assert_eq!(loaded, tuning);
    let config = loaded.auto_spacing(crate::fighters::fighter_kinds::KIRBY);
    assert_eq!(config.poke, 2);
    assert_eq!(config.aerial, 1);
    let p = crate::fighters::fighter_profiles::presets::MenuPresets::default();
    let mut menu = crate::settings_menu::MenuSelection::new(&p);
    menu.tuning = loaded;
    menu.set_training_category(3);
    menu.tuning_row = COUNT + crate::settings_menu::MenuSelection::tuning_section_index(AUTO_SPACING_POKE);
    menu.menu_hidden = false;
    menu.input(crate::shared::native_input::MAPPER_L, &p);
    menu.input(crate::shared::native_input::MAPPER_L | crate::settings_menu::MENU_STICK_CLICK, &p);
    menu.input(crate::shared::native_input::MAPPER_L, &p);
    let panel = menu.recipe_panel(&p);
    let body = panel.body.join("\n");
    assert!(body.contains("Spacing: ground attack: Down tilt"), "{body}");
    assert!(body.contains("Spacing: air attack: Fair / Bair"), "{body}");
    assert!(!body.contains("Spacing: legacy ground retreat"), "{body}");
    assert!(!body.contains("Spacing: max air retreat stick"));
    assert!(!body.contains("Spacing: retreat forecast"));
    assert!(!body.contains("cross-axis coverage"), "{body}");
}

/// Startup-loaded per-fighter tuning overrides.
const SOURCE: &str = "# keep recipes\n[kirby.neutral.nair]\nstart_delay=0\nactions=neutral_air\n[yoshi.neutral.grab]\nstart_delay=0\nactions=grab:fighter_range\n";
#[test]
fn saved_overrides_are_per_fighter_and_preserve_recipes() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_poke", "2").unwrap();
    tuning.set("grab_dodge_lookahead", "3.5").unwrap();
    tuning.set("auto_di_default", "true").unwrap();
    let output = persist::update_tuning(SOURCE, 5, tuning).unwrap();
    assert!(output.starts_with(SOURCE));
    let catalog = Catalog::parse(&output).unwrap();
    assert_eq!(catalog.len(), 2);
    assert_eq!(catalog.tuning.get(&5), Some(&tuning));
    assert!(!catalog.tuning.contains_key(&6));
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
#[test]
fn invalid_settings_reject_before_loading() {
    for text in [
        "walk_strength=NaN",
        "walk_strength=0.9",
        "grab_dodge_lookahead=-1",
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
    tuning.set("auto_spacing_aerial", "1").unwrap();
    let output = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::YOSHI, tuning).unwrap();
    let loaded = Catalog::parse(&output).unwrap().tuning[&crate::fighters::fighter_kinds::YOSHI];
    assert_eq!(loaded, tuning);
    let config = loaded.auto_spacing(crate::fighters::fighter_kinds::YOSHI);
    assert_eq!(config.aerial, 1);
    assert_eq!(loaded.0[AUTO_SPACING_POKE], None);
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
        assert_eq!(config.fighter_kind, kind);
        assert_eq!(config.poke as f32, menu[AUTO_SPACING_POKE]);
        assert_eq!(config.aerial as f32, menu[AUTO_SPACING_AERIAL]);
    }
}
#[test]
fn fighter_local_tuning_follows_verified_adapters_and_shared_policies_remain_available() {
    use crate::fighters::fighter_kinds::PLAYABLE_KIND_COUNT;
    for kind in -1..=PLAYABLE_KIND_COUNT {
        for index in [GRAB_DODGE_LOOKAHEAD, SHIELD_FORECAST,
            AUTO_SPACING_POKE, AUTO_SPACING_AERIAL] {
            assert!(Tuning::visible(kind, index));
        }
    }
}

#[test]
fn retired_geometry_and_startup_overrides_are_rejected_in_both_formats() {
    for key in [
        "grab_range", "auto_grab_close_range", "shield_body_half_width", "shield_body_height",
        "shield_body_half_depth", "tech_half_width", "tech_floor_origin", "tech_ceiling_padding",
        "tech_wall_low", "tech_wall_mid", "tech_wall_high", "grab_dodge_padding", "grab_dodge_height",
        "auto_spacing_engagement_range", "auto_spacing_engagement_height", "crouch_range",
        "crouch_height", "counter_margin", "counter_aim_after_activation", "reflect_default", "reflect_margin", "counter_startup", "reflect_startup",
    ] {
        let source = format!("[kirby.settings]\n{key}=4\n");
        assert!(Tuning::default().set(key, "4").is_err(), "{key}");
        assert!(Catalog::parse(&source).is_err(), "{key}");
        assert!(Catalog::parse_toml(&source).is_err(), "{key}");
    }
}

#[test]
fn every_tuning_row_has_unique_metadata_and_round_trips_at_its_limits() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::sequence_config::toml_format;
    for upper in [false, true] {
        let mut tuning = Tuning::default();
        for (i, key) in KEYS.iter().enumerate() {
            assert!(!KEYS[..i].contains(key), "{key}");
            assert!(!LABELS[i].is_empty() && !HINTS[i].is_empty(), "{key}");
            assert!(Tuning::section(i) < SECTIONS.len(), "{key}");
            let (lo, hi, step) = Tuning::bounds(i);
            assert!(lo < hi && step > 0. && step <= hi - lo, "{key}");
            let value = if upper { hi } else { lo };
            let text = if Tuning::is_bool(i) { upper.to_string() } else { value.to_string() };
            tuning.set(key, &text).unwrap();
            assert_eq!(tuning.0[i], Some(value), "{key}");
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
        (SHIELD_FORECAST, f32::NAN),
    ] {
        let mut tuning = Tuning::default();
        tuning.0[index] = Some(value);
        assert!(persist::update_tuning("", KIRBY, tuning).is_err());
        assert!(toml_format::persist::update_tuning("", KIRBY, tuning).is_err());
    }
}
