use super::*;
use crate::sequence_config::{toml_format::persist, Catalog};
#[test]
fn spacing_attack_choices_round_trip_and_display() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_poke", "2").unwrap();
    tuning.set("auto_spacing_aerial", "1").unwrap();
    let saved = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::KIRBY, tuning).unwrap();
    let catalog = Catalog::parse_toml(&saved).unwrap();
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
}

/// Startup-loaded per-fighter tuning overrides.
const SOURCE: &str = "# keep recipes\n[kirby.neutral.nair]\nstart_delay=0\nactions='neutral_air'\n[yoshi.neutral.grab]\nstart_delay=0\nactions='grab:fighter_range'\n";
#[test]
fn saved_overrides_are_per_fighter_and_preserve_recipes() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_poke", "2").unwrap();
    tuning.set("grab_dodge_lookahead", "3.5").unwrap();
    tuning.set("auto_di_default", "true").unwrap();
    let output = persist::update_tuning(SOURCE, 5, tuning).unwrap();
    assert_eq!(Catalog::parse_toml(&output).unwrap().entries(), Catalog::parse_toml(SOURCE).unwrap().entries());
    let catalog = Catalog::parse_toml(&output).unwrap();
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
    assert_eq!(Catalog::parse_toml(&renamed).unwrap().tuning[&5], tuning);

    let cleared = persist::update_tuning(&output, 5, Tuning::default()).unwrap();
    assert_eq!(Catalog::parse_toml(&cleared).unwrap().entries(), Catalog::parse_toml(SOURCE).unwrap().entries());
    assert_eq!(cleared.matches("[yoshi.settings]").count(), 1);
    assert_eq!(
        Catalog::parse_toml(&cleared).unwrap().tuning[&5],
        Tuning::default()
    );
}
#[test]
fn invalid_tuning_never_changes_a_saved_choice_or_loads_in_either_format() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_poke", "2").unwrap();
    let original = tuning;
    for (key, value) in [
        ("auto_spacing_poke", "4"),
        ("auto_spacing_aerial", "6"),
        ("auto_spacing_aerial", "1.5"),
        ("grab_dodge_lookahead", "-1"),
        ("shield_forecast", "nan"),
        ("auto_spacing_typo", "1"),
        ("grab_range", "20"),
        ("auto_spacing_ground_move", "1"),
    ] {
        let source = format!("[yoshi.settings]\n{key}={value}");
        assert!(tuning.set(key, value).is_err(), "{source}");
        assert_eq!(tuning, original, "{source}");
        assert!(Catalog::parse(&source).is_err(), "{source}");
        assert!(Catalog::parse_toml(&source).is_err(), "{source}");
    }
    for source in [
        "[yoshi.settings]\nshield_forecast=2\nshield_forecast=3",
        "[yoshi.settings]\n[yoshi.settings]",
    ] {
        assert!(Catalog::parse(source).is_err(), "{source}");
        assert!(Catalog::parse_toml(source).is_err(), "{source}");
    }
}

#[test]
fn active_auto_spacing_overrides_roundtrip_independently() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_aerial", "1").unwrap();
    let output = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::YOSHI, tuning).unwrap();
    let loaded = Catalog::parse_toml(&output).unwrap().tuning[&crate::fighters::fighter_kinds::YOSHI];
    assert_eq!(loaded, tuning);
    let config = loaded.auto_spacing(crate::fighters::fighter_kinds::YOSHI);
    assert_eq!(config.aerial, 1);
    assert_eq!(loaded.0[AUTO_SPACING_POKE], None);
}
#[test]
fn auto_spacing_defaults_resolve_by_fighter_and_match_menu() {
    let menu = Values::default();
    for profile in crate::fighters::fighter_profiles::FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        let config = Tuning::default().auto_spacing(kind);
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
fn every_tuning_row_has_unique_metadata_and_round_trips_at_its_limits() {
    use crate::fighters::fighter_kinds::KIRBY;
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
        let toml = persist::update_tuning("", KIRBY, tuning).unwrap();
        assert_eq!(Catalog::parse_toml(&toml).unwrap().tuning[&KIRBY], tuning);
    }
}

#[test]
fn invalid_in_memory_overrides_cannot_be_saved() {
    use crate::fighters::fighter_kinds::KIRBY;
    for (index, value) in [
        (AUTO_DI_DEFAULT, 0.5),
        (AUTO_SPACING_AERIAL, 1.5),
        (GRAB_DODGE_LOOKAHEAD, 9.),
        (SHIELD_FORECAST, f32::NAN),
    ] {
        let mut tuning = Tuning::default();
        tuning.0[index] = Some(value);
        assert!(persist::update_tuning("", KIRBY, tuning).is_err());
    }
}
