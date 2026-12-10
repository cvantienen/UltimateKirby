use super::*;
use crate::sequence_config::{persist, Catalog};
#[test]
fn retreat_stick_settings_round_trip_and_display_as_percentages() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_ground_retreat_stick", "0.35").unwrap();
    tuning.set("auto_spacing_air_retreat_stick", "0").unwrap();
    tuning.set("auto_spacing_engagement_height", "7.5").unwrap();
    let saved = persist::update_tuning(SOURCE, crate::fighters::fighter_kinds::KIRBY, tuning).unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    let loaded = catalog.tuning[&crate::fighters::fighter_kinds::KIRBY];
    assert_eq!(loaded, tuning);
    let config = loaded.auto_spacing(crate::fighters::fighter_kinds::KIRBY);
    assert_eq!(config.ground_retreat_stick, 0.35);
    assert_eq!(config.air_retreat_stick, 0.);
    assert_eq!(config.engagement_height, 7.5);
    assert_eq!(Tuning::default().auto_spacing(crate::fighters::fighter_kinds::YOSHI).air_retreat_stick, 1.);
    for key in ["auto_spacing_ground_retreat_stick", "auto_spacing_air_retreat_stick"] {
        for invalid in ["-0.01", "1.01", "NaN", "inf"] {
            assert!(Tuning::default().set(key, invalid).is_err());
        }
    }
    let p = crate::fighters::fighter_profiles::presets::MenuPresets::default();
    let mut menu = crate::settings_menu::MenuSelection::new(&p);
    menu.tuning = loaded;
    menu.set_training_category(3);
    menu.tuning_group = 7;
    let body = menu.recipe_panel(&p).body.join("\n");
    assert!(body.contains("Spacing: max ground retreat stick %: 35%"), "{body}");
    assert!(body.contains("Spacing: max air retreat stick %: 0%"), "{body}");
    assert!(body.contains("Spacing: attack vertical gap (units): 7.5"), "{body}");
}

/// Startup-loaded per-fighter tuning overrides.
const SOURCE: &str = "# keep recipes\n[kirby.neutral.nair]\nstart_delay=0\nactions=nair\n[yoshi.neutral.grab]\nstart_delay=0\nactions=grab:fighter_range\n";
/// Regression test for `saved_overrides_are_per_fighter_and_preserve_recipes`.
#[test]
fn saved_overrides_are_per_fighter_and_preserve_recipes() {
    let mut tuning = Tuning::default();
    tuning.set("walk_strength", "0.28").unwrap();
    tuning.set("grab_range", "14.5").unwrap();
    tuning.set("use_range_limits", "true").unwrap();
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
fn retained_auto_spacing_overrides_parse_for_compatibility() {
    for (key, value) in [
        ("auto_spacing_ground_speed", "1"),
        ("auto_spacing_maximum_drift", "0.6"),
        ("auto_spacing_minimum_drift", "0.15"),
        ("auto_spacing_ground_braking", "false"),
        ("auto_spacing_air_braking", "true"),
        ("auto_spacing_braking_distance", "3.5"),
        ("auto_spacing_ground_move", "3"),
        ("auto_spacing_ground_startup", "9"),
        ("auto_spacing_ground_active_frames", "2"),
        ("auto_spacing_ground_reach", "18.5"),
        ("auto_spacing_ground_height", "21"),
        ("auto_spacing_ground_commitment", "40"),
        ("auto_spacing_aerial_move", "5"),
        ("auto_spacing_aerial_startup", "7"),
        ("auto_spacing_aerial_active_frames", "4"),
        ("auto_spacing_aerial_reach", "22"),
        ("auto_spacing_aerial_height", "13.5"),
        ("auto_spacing_aerial_commitment", "31"),
    ] {
        let mut expected = Tuning::default();
        expected.set(key, value).unwrap();
        let source = format!("# saved tuning\n\n[yoshi.settings]\n{key}={value}");
        assert_eq!(Catalog::parse(&source).unwrap().tuning[&crate::fighters::fighter_kinds::YOSHI], expected);
        assert!(Tuning::default().set(key, "invalid").is_err());
    }
    for value in ["10", "invalid"] {
        assert_eq!(Tuning::default().set("auto_defense_lead_frames", value).unwrap_err(),
            "unknown fighter setting auto_defense_lead_frames");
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
    assert_eq!(config.minimum_distance, 14.5);
    assert_eq!(config.engagement_range, 23.5);
}
#[test]
fn auto_spacing_rejects_invalid_fields() {
    for text in [
        "auto_spacing_aerial_move=6",
        "auto_spacing_ground_move=-1",
        "auto_spacing_minimum_distance=NaN",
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
        "auto_spacing_minimum_distance=12\nauto_spacing_minimum_distance=14",
    ] {
        assert!(
            Catalog::parse(&format!("[yoshi.settings]\n{text}")).is_err(),
            "{text}"
        );
    }
}
#[test]
fn active_auto_spacing_saved_lucina_values_survive_new_defaults() {
    for (key, value) in [
        ("auto_spacing_ground_move", "2"),
        ("auto_spacing_aerial_move", "2"),
        ("auto_spacing_ground_speed", "0"),
        ("auto_spacing_maximum_drift", "0.45"),
    ] {
        let source = format!("[lucina.settings]\nauto_spacing_minimum_distance=12\n{key}={value}");
        let catalog = Catalog::parse(&source).unwrap();
        let tuning = catalog.tuning[&crate::fighters::fighter_kinds::LUCINA];
        let i = KEYS.iter().position(|candidate| *candidate == key).unwrap();
        assert_eq!(tuning.0[i], Some(value.parse().unwrap()));
        let saved = persist::update_tuning(&source, crate::fighters::fighter_kinds::LUCINA, tuning).unwrap();
        let loaded = Catalog::parse(&saved).unwrap().tuning[&crate::fighters::fighter_kinds::LUCINA];
        if i == AUTO_SPACING_GROUND_SPEED || i == AUTO_SPACING_MAXIMUM_DRIFT {
            assert_eq!(loaded.0[i], tuning.0[i]);
        } else {
            assert_eq!(loaded.0[i], None);
        }
        assert_eq!(loaded.auto_spacing(crate::fighters::fighter_kinds::LUCINA), tuning.auto_spacing(crate::fighters::fighter_kinds::LUCINA));
    }
    let catalog = Catalog::parse("[lucina.settings]\nauto_spacing_minimum_distance=12\n").unwrap();
    let tuning = catalog.tuning[&crate::fighters::fighter_kinds::LUCINA];
    let config = tuning.auto_spacing(crate::fighters::fighter_kinds::LUCINA);
    assert_eq!(config.minimum_distance, 12.);
    assert_eq!(config.fighter_kind, crate::fighters::fighter_kinds::LUCINA);
    let source = persist::update_tuning("", crate::fighters::fighter_kinds::LUCINA, tuning).unwrap();
    assert!(!source.contains("reactive_retreat"));
    assert_eq!(
        Catalog::parse(&source).unwrap().tuning[&crate::fighters::fighter_kinds::LUCINA],
        tuning
    );
    assert_eq!(Tuning::default().set("auto_defense_lead_frames", "10").unwrap_err(), "unknown fighter setting auto_defense_lead_frames");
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
        assert_eq!(config.minimum_distance, menu[AUTO_SPACING_MINIMUM_DISTANCE]);
        assert_eq!(config.engagement_height, menu[AUTO_SPACING_ENGAGEMENT_HEIGHT]);
        assert_eq!(config.engagement_height, 12.);
        assert_eq!(config.minimum_distance, 15.);
        assert_eq!(config.engagement_range, 20.);
        assert!(Tuning::visible(kind, AUTO_SPACING_ENGAGEMENT_HEIGHT));
        assert!(!Tuning::visible(kind, AUTO_SPACING_GROUND_SPEED));
        assert_eq!(menu[AUTO_SPACING_GROUND_MOVE], 0.);
        assert_eq!(menu[AUTO_SPACING_AERIAL_MOVE], 0.);
    }
}
/// Regression test for `applied_values_change_decisions_and_inputs_only`.
#[test]
fn applied_values_change_decisions_and_inputs_only() {
    let base = AssistSettings::default();
    assert_eq!(
        Tuning::default().apply(base).walk_strength,
        base.walk_strength
    );
    let mut tuning = Tuning::default();
    tuning.set("walk_strength", "0.28").unwrap();
    tuning.set("grab_range", "14.5").unwrap();
    tuning.set("use_range_limits", "true").unwrap();
    let s = tuning.apply(base);
    assert_eq!(s.fighter.grab.standing_range, 14.5);
    assert!(!s.distance_agnostic);
    assert_eq!(
        s.fighter.grab.standing_startup,
        base.fighter.grab.standing_startup
    );
    assert_eq!(s.sequence_overrides, base.sequence_overrides);
    assert_eq!(
        crate::manual_controls::ledge_walk_stick([1.0, -0.6], s.walk_strength),
        [0.26, -0.6]
    );
    assert_eq!(
        crate::manual_controls::ledge_walk_stick([-1.0, 0.0], s.walk_strength),
        [-0.5, 0.0]
    );
    assert_eq!(
        crate::manual_controls::ledge_walk_stick([0.15, 0.0], s.walk_strength),
        [0.15, 0.0]
    );
}
