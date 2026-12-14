use super::*;

#[test]
fn new_toml_saves_drop_retired_tuning_but_keep_live_hidden_estimates() {
    use crate::fighters::fighter_kinds::LUCINA;
    use crate::fighters::fighter_tuning::*;
    let source = "[lucina.settings]\nauto_spacing_ground_move=2\nauto_spacing_aerial_commitment=10\nauto_spacing_minimum_drift=0.2\nauto_spacing_ground_braking=true\npunish_down_reach=12\nauto_spacing_ground_speed=0.7\nauto_spacing_maximum_drift=0.8\n[lucina.roll.test]\nstart_delay=0\nactions=opponent_input:a:0:-1:4\n";
    let before = Catalog::parse(source).unwrap();
    assert_eq!(before.tuning[&LUCINA].0[AUTO_SPACING_GROUND_MOVE], Some(2.));
    let saved = legacy_to_toml(source).unwrap();
    let after = Catalog::parse_toml(&saved).unwrap();
    assert_eq!(after.entries(), before.entries());
    for i in [
        AUTO_SPACING_GROUND_MOVE,
        AUTO_SPACING_AERIAL_COMMITMENT,
        AUTO_SPACING_MINIMUM_DRIFT,
        AUTO_SPACING_GROUND_BRAKING,
        PUNISH_DOWN_REACH,
    ] {
        assert_eq!(after.tuning[&LUCINA].0[i], None);
    }
    assert_eq!(
        after.tuning[&LUCINA].0[AUTO_SPACING_GROUND_SPEED],
        Some(0.7)
    );
    assert_eq!(
        after.tuning[&LUCINA].0[AUTO_SPACING_MAXIMUM_DRIFT],
        Some(0.8)
    );
    assert_eq!(
        legacy_to_toml(&toml_to_legacy(&saved).unwrap()).unwrap(),
        saved
    );
}

#[test]
fn lucina_reaction_labels_match_preserved_authored_tilts() {
    let source = include_str!("../../../../deployment/ultimate/kirby_assist/fighters/lucina.toml");
    let catalog = Catalog::parse_toml(source).unwrap();
    for (choice, name, action) in [
        ("auto_roll", "Roll > Down tilt", "opponent_input:a:0:-1:4"),
        (
            "auto_air_dodge",
            "Air dodge > Up tilt",
            "opponent_input:a:0:0.6:4",
        ),
    ] {
        let entry = catalog
            .entries()
            .iter()
            .find(|entry| entry.choice == choice)
            .unwrap();
        assert_eq!(entry.name.as_deref(), Some(name));
        let expected = Catalog::parse(&format!(
            "[lucina.roll.test]\nstart_delay=0\nactions={action}\n"
        ))
        .unwrap();
        assert_eq!(
            entry.sequence.actions(),
            expected.entries()[0].sequence.actions()
        );
    }
}

#[test]
fn real_toml_roundtrip_and_ownership() {
    let source = "[kirby.neutral.test]\nname = \"Quoted \\\"move\\\"\"\nstart_delay = 0\ndefault = true\nactions = \"wait:1\"\n";
    let catalog = Catalog::parse_toml(source).unwrap();
    assert_eq!(
        catalog.entries()[0].name.as_deref(),
        Some("Quoted \"move\"")
    );
    validate_owner(source, Some("kirby")).unwrap();
    assert!(validate_owner(source, Some("mario")).is_err());
    assert!(validate_owner(source, None).is_err());
    let converted = legacy_to_toml(&toml_to_legacy(source).unwrap()).unwrap();
    assert_eq!(Catalog::parse_toml(&converted).unwrap(), catalog);
}
#[test]
fn legacy_names_preserve_string_type_during_migration() {
    for name in [
        "123",
        "true",
        "false",
        "1.25",
        "NaN",
        "Normal move",
        "\"123\"",
    ] {
        let source = format!("[kirby.neutral.test]\nname={name}\nstart_delay=0\nactions=wait:1\n");
        let expected = Catalog::parse(&source).unwrap();
        let converted = legacy_to_toml(&source).unwrap();
        assert_eq!(Catalog::parse_toml(&converted).unwrap(), expected, "{name}");
    }
}

#[test]
fn legacy_name_aliases_and_case_preserve_literal_labels() {
    for key in ["name", "NAME", "label", "LABEL"] {
        for name in ["00123", "true", "1.250", "\"123\""] {
            let source = format!(
                "[kirby.neutral.test]\n{key}={name}\nstart_delay=0\nactions=wait:1\n"
            );
            let expected = Catalog::parse(&source).unwrap();
            let converted = legacy_to_toml(&source).unwrap();
            assert_eq!(Catalog::parse_toml(&converted).unwrap(), expected, "{key}={name}");
        }
    }
}

#[test]
fn rejects_invalid_toml_and_semantics() {
    assert!(Catalog::parse_toml("[kirby.neutral.test]\nactions = wait:1\n").is_err());
    assert!(Catalog::parse_toml(
        "[kirby.neutral.test]\nstart_delay = 0\nactions = \"unknown_action\"\n"
    )
    .is_err());
    assert!(
        Catalog::parse_toml("[kirby.neutral.test]\nstart_delay = 0\nactions = [\"wait:1\"]\n")
            .is_err()
    );
    assert!(Catalog::parse_toml(
        "[kirby.neutral.test]\nstart_delay = 0\nstart_delay = 1\nactions = \"wait:1\"\n"
    )
    .is_err());
}

#[test]
fn direct_toml_semantics_preserve_literal_names_and_extensions() {
    let source = "[kirby.neutral.first]\nname = '\"Edge #1\"'\nstart_delay = 0\nactions = 'wait:1'\nfuture = [1, 2]\nmetadata = { notes = 'keep # this' }\n";
    let catalog = Catalog::parse_toml(source).unwrap();
    assert_eq!(catalog.entries()[0].name.as_deref(), Some("\"Edge #1\""));
    assert!(toml_to_legacy(source).is_err());
    let mut sequence = catalog.entries()[0].sequence;
    sequence.timeout = 23;
    let saved = persist::update_named(source, catalog.entries()[0].fighter_kind, catalog.entries()[0].slot, "first", sequence, false, Some("Quoted \"# move\"")).unwrap();
    let value = saved.parse::<Value>().unwrap();
    let section = &value["kirby"]["neutral"]["first"];
    assert_eq!(section["future"].as_array().unwrap().len(), 2);
    assert_eq!(section["metadata"]["notes"].as_str(), Some("keep # this"));
    assert_eq!(Catalog::parse_toml(&saved).unwrap().entries()[0].name.as_deref(), Some("Quoted \"# move\""));
    assert_eq!(persist::update_named(&saved, catalog.entries()[0].fighter_kind, catalog.entries()[0].slot, "first", sequence, false, None).unwrap(), saved);
}

#[test]
fn direct_defaults_deletion_and_tuning_keep_extension_values_and_order() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    let source = "[kirby.settings]\nauto_spacing_ground_speed = 0.5\nfuture = { value = [1, 2] }\n[kirby.neutral.second]\nlabel = 'Second'\nstart_delay = 0\ndefault = true\nactions = 'wait:1'\n[kirby.neutral.first]\nstart_delay = 0\nactions = 'wait:2'\nfuture = 1979-05-27\n";
    let mut tuning = Catalog::parse_toml(source).unwrap().tuning[&KIRBY];
    tuning.0[crate::fighters::fighter_tuning::AUTO_SPACING_GROUND_SPEED] = Some(0.75);
    let saved = persist::update_tuning(source, KIRBY, tuning).unwrap();
    let saved = persist::set_default(&saved, KIRBY, PresetSlot::Neutral, "first").unwrap();
    let catalog = Catalog::parse_toml(&saved).unwrap();
    assert_eq!(catalog.entries()[0].choice, "second");
    assert!(!catalog.entries()[0].default);
    assert!(catalog.entries()[1].default);
    let value = saved.parse::<Value>().unwrap();
    assert!(value["kirby"]["neutral"]["first"]["future"].is_datetime());
    assert!(value["kirby"]["settings"]["future"].is_table());
    let saved = persist::delete(&saved, KIRBY, PresetSlot::Neutral, "first", false).unwrap();
    let saved = persist::delete(&saved, KIRBY, PresetSlot::Neutral, "second", false).unwrap();
    assert!(Catalog::parse_toml(&saved).unwrap().entries().is_empty());
    validate_owner(&saved, Some("kirby")).unwrap();
}

#[test]
fn direct_toml_creation_validates_limits_bindings_and_owner() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    let sequence = Catalog::parse("[kirby.neutral.test]\nstart_delay=0\nactions=wait:1\n").unwrap().entries()[0].sequence;
    assert!(persist::update_named("", KIRBY, PresetSlot::Neutral, "test", sequence, false, None).is_err());
    let saved = persist::update_named("", KIRBY, PresetSlot::Neutral, "test", sequence, true, None).unwrap();
    validate_owner(&saved, Some("kirby")).unwrap();
    assert!(validate_owner(&saved, Some("mario")).is_err());
    assert_eq!(Catalog::parse_toml(&saved).unwrap().entries()[0].name.as_deref(), Some("Custom (saved)"));
}

#[test]
fn direct_toml_rejects_semantic_alias_duplicates_and_universal_line_injection() {
    assert!(Catalog::parse_toml("[kirby.neutral.test]\nname = 'One'\nLABEL = 'Two'\nstart_delay = 0\nactions = 'wait:1'\n").is_err());
    assert!(Catalog::parse_toml("[universal.settings]\nplayer_index = '0# ignored'\n").is_err());
    assert!(Catalog::parse_toml("[kirby.neutral.test]\nstart_delay = 0\nactions = 'wait:1'\ntimeout = inf\n").is_err());
}
