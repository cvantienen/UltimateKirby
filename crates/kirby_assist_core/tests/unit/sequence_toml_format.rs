use super::*;

#[test]
fn only_auto_react_accepts_active_reactions_and_requires_one() {
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    for slot in PresetSlot::ALL {
        for (property, active) in [
            ("", false),
            ("reaction='off:25:12'", false),
            ("reaction='auto_roll:25:12'", true),
        ] {
            let text = format!(
                "[yoshi.{}.test]\nstart_delay=0\nactions='jab:4'\n{property}\n",
                slot.token()
            );
            let valid = active == (slot == PresetSlot::AutoReact);
            assert_eq!(Catalog::parse_toml(&text).is_ok(), valid, "{text}");
            assert_eq!(Catalog::parse(&text.replace('\'', "")).is_ok(), valid, "{text}");
        }
    }
}

#[test]
fn startup_quarantines_wrong_slot_rules_without_changing_valid_siblings() {
    let valid = "[kirby.roll.keep]\nstart_delay=0\nactions='grab'\n\
                 [kirby.auto_react.keep]\nstart_delay=0\nreaction='auto_roll:30:12'\nactions='jab:4'\n";
    let source = format!(
        "{valid}[kirby.roll.legacy]\nstart_delay=0\nreaction='auto_spot_dodge:25:12'\nactions='grab'\n\
         [kirby.auto_react.disabled]\nstart_delay=0\nreaction='off:25:12'\nactions='grab'\n\
         [kirby.auto_react.missing]\nstart_delay=0\nactions='grab'\n"
    );
    let (catalog, warnings) = Catalog::parse_toml_for_startup(&source).unwrap();
    assert_eq!(catalog, Catalog::parse_toml(valid).unwrap());
    assert_eq!(warnings.len(), 3);
    for section in ["roll.legacy", "auto_react.disabled", "auto_react.missing"] {
        assert!(warnings.iter().any(|warning| warning.contains(section)));
    }
}

#[test]
fn startup_recovery_quarantines_invalid_reactions_and_preserves_valid_manual_recipes() {
    let valid = "[yoshi.attack.manual]\nstart_delay=0\ndefault=true\nreaction='off:25:12'\nactions='input:r:0:0:4'\n[template.manual]\nstart_delay=0\nactions='wait:1'\n";
    for header in ["yoshi.attack.saved", "template.saved"] {
        for reaction in ["'shield_hit:grounded:0:23:19:front:1'", "'unknown'", "true", "[1,2]", "{event='auto_roll'}"] {
            let source = format!("{valid}[{header}]\nstart_delay=0\ndefault=true\nREACTION={reaction}\nactions='input:r:0:0:4'\n");
            assert!(Catalog::parse_toml(&source).is_err());
            let (catalog, warnings) = Catalog::parse_toml_for_startup(&source).unwrap();
            assert_eq!(catalog, Catalog::parse_toml(valid).unwrap(), "{header}: {reaction}");
            assert_eq!(warnings.len(), 1);
            assert!(warnings[0].contains(&format!("[{header}]: invalid reaction; entire recipe disabled")));
            assert!(Catalog::parse_toml(&source).is_err());
        }
    }
}

#[test]
fn startup_recovery_excludes_whole_invalid_action_recipes_and_keeps_valid_entries() {
    let valid = "[kirby.neutral.valid]\nstart_delay=0\nactions='wait:1'\n";
    for property in ["actions='wait:1, unsupported_move, wait:1'", "builtin='unsupported_move'"] {
        let source = format!("{valid}\n[kirby.jump.invalid]\n{property}\n");
        assert!(Catalog::parse_toml(&source).is_err());
        let (catalog, warnings) = Catalog::parse_toml_for_startup(&source).unwrap();
        assert_eq!(catalog, Catalog::parse_toml(valid).unwrap());
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("entire recipe disabled"));
    }
    let (catalog, warnings) = Catalog::parse_toml_for_startup(valid).unwrap();
    assert_eq!(catalog, Catalog::parse_toml(valid).unwrap());
    assert!(warnings.is_empty());
    assert!(Catalog::parse_toml_for_startup("not valid TOML").is_err());
    assert!(Catalog::parse_toml_for_startup("[lucina.settings]\nauto_position=1\n").is_err());
}

#[test]
fn empty_shared_and_foreign_sections_cannot_hide_in_fighter_files() {
    for header in ["settings", "menu", "template", "mario", "mario.neutral"] {
        let source = format!("[{header}]\n[kirby.settings]\ntrip_followup=true\n");
        assert!(Catalog::load_fighter_toml(&source, "kirby").is_err());
        assert!(validate_owner(&source, Some("kirby")).is_err());
    }
}

#[test]
fn startup_rejects_foreign_recipes_before_attempting_recovery() {
    let source = "[kirby.neutral.valid]\nstart_delay=0\nactions='wait:1'\n\
                  [mario.jump.invalid]\nstart_delay=0\nactions='bogus'\n";
    for error in [
        Catalog::load_fighter_toml(source, "kirby").unwrap_err(),
        Catalog::parse_fighter_toml(source, "kirby").unwrap_err(),
    ] {
        assert!(error.contains("[mario.jump.invalid] does not belong"));
    }
}

#[test]
fn removed_tuning_keys_are_rejected_in_toml() {
    for key in ["auto_spacing_ground_move", "punish_down_reach", "horizontal_range", "auto_position", "auto_grab_dash_range", "counter_default"] {
        assert!(Catalog::parse_toml(&format!("[lucina.settings]\n{key}=1\n")).is_err(), "{key}");
    }
}

#[test]
fn lucina_reaction_labels_match_preserved_authored_tilts() {
    let source = "
[lucina.auto_react.auto_roll]
name = 'Roll > Down tilt'
start_delay = 0
reaction = 'auto_roll:30:12'
actions = 'opponent_input:a:0:-1:4'
[lucina.auto_react.auto_air_dodge]
name = 'Air dodge > Up tilt'
start_delay = 0
reaction = 'auto_air_dodge:30:12'
actions = 'opponent_input:a:0:0.6:4'
";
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
fn mode_activation_is_independent_of_toml_property_order() {
    use crate::config::button_bindings::Activation;
    for properties in [
        "activation='toggle'\nmode='auto_tech'\n",
        "mode='auto_tech'\nactivation='toggle'\n",
        "ACTIVATION='toggle'\nmode='auto_tech'\n",
    ] {
        let source = format!("[kirby.x.walk]\n{properties}");
        let catalog = Catalog::parse_toml(&source).unwrap();
        assert_eq!(catalog.entries()[0].sequence.mode.unwrap().activation, Activation::Toggle);
    }
    assert!(Catalog::parse_toml("[kirby.x.walk]\nactivation='toggle'\n").is_err());
    assert!(Catalog::parse_toml("[kirby.x.walk]\nactivation='toggle'\nACTIVATION='hold'\nmode='auto_tech'\n").is_err());
    assert!(Catalog::parse("[kirby.x.walk]\nactivation=toggle\nmode=auto_tech\n").is_err());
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
    let saved = toml::to_string(&document(source).unwrap()).unwrap();
    assert_eq!(Catalog::parse_toml(&saved).unwrap(), catalog);
}

#[test]
fn numeric_and_boolean_names_remain_strings() {
    for name in ["00123", "true", "false", "1.250", "NaN", "Normal move"] {
        let source = format!("[kirby.neutral.test]\nname='{name}'\nstart_delay=0\nactions='wait:1'\n");
        let catalog = Catalog::parse_toml(&source).unwrap();
        assert_eq!(catalog.entries()[0].name.as_deref(), Some(name));
    }
}

#[test]
fn retired_recipe_spellings_are_not_accepted_as_extensions() {
    for slot in ["neutral_getup", "button_x", "ledge_drop"] {
        assert!(Catalog::parse_toml(&format!("[kirby.{slot}.test]\nstart_delay=0\nactions='wait:1'\n")).is_err());
    }
    assert!(Catalog::parse_toml("[kirby.neutral.test]\nlabel='old'\nstart_delay=0\nactions='wait:1'\n").is_err());
    for action in ["release:1", "face:enemy", "face_opponent", "short_hop_fair", "up_b", "hold:attack:2"] {
        let source = format!("[kirby.neutral.test]\nstart_delay=0\nactions='{action}'\n");
        assert!(Catalog::parse_toml(&source).is_err(), "{action}");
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
    let mut sequence = catalog.entries()[0].sequence;
    sequence.timeout = 23;
    let saved = persist::update_named(
        source,
        catalog.entries()[0].fighter_kind,
        catalog.entries()[0].slot,
        "first",
        sequence,
        false,
        Some("Quoted \"# move\""),
    )
    .unwrap();
    let value = saved.parse::<Value>().unwrap();
    let section = &value["kirby"]["neutral"]["first"];
    assert_eq!(section["future"].as_array().unwrap().len(), 2);
    assert_eq!(section["metadata"]["notes"].as_str(), Some("keep # this"));
    assert_eq!(
        Catalog::parse_toml(&saved).unwrap().entries()[0]
            .name
            .as_deref(),
        Some("Quoted \"# move\"")
    );
    assert_eq!(
        persist::update_named(
            &saved,
            catalog.entries()[0].fighter_kind,
            catalog.entries()[0].slot,
            "first",
            sequence,
            false,
            None
        )
        .unwrap(),
        saved
    );
}

#[test]
fn removed_fighter_settings_are_rejected_in_both_formats() {
    for key in ["auto_spacing_bait_interval", "auto_walk_spacing_percent", "shield_scan_x",
        "reflect_max_hold", "reflect_height", "counter_half_width"] {
        let source = format!("[kirby.settings]\n{key}=10\n");
        assert!(Catalog::parse_toml(&source).is_err(), "{key}");
        assert!(Catalog::parse(&source).is_err(), "{key}");
    }
}

#[test]
fn direct_defaults_deletion_and_tuning_keep_extension_values_and_order() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    let source = "[kirby.settings]\nauto_spacing_engagement_range = 50\nfuture = { value = [1, 2] }\n[kirby.neutral.second]\nname = 'Second'\nstart_delay = 0\ndefault = true\nactions = 'wait:1'\n[kirby.neutral.first]\nstart_delay = 0\nactions = 'wait:2'\nfuture = 1979-05-27\n";
    let mut tuning = Catalog::parse_toml(source).unwrap().tuning[&KIRBY];
    tuning.0[crate::fighters::fighter_tuning::AUTO_SPACING_ENGAGEMENT_RANGE] = Some(0.75);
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
    let sequence = Catalog::parse("[kirby.neutral.test]\nstart_delay=0\nactions=wait:1\n")
        .unwrap()
        .entries()[0]
        .sequence;
    assert!(persist::update_named(
        "",
        KIRBY,
        PresetSlot::Neutral,
        "test",
        sequence,
        false,
        None
    )
    .is_err());
    let saved = persist::update_named("", KIRBY, PresetSlot::Neutral, "test", sequence, true, None)
        .unwrap();
    validate_owner(&saved, Some("kirby")).unwrap();
    assert!(validate_owner(&saved, Some("mario")).is_err());
    assert_eq!(
        Catalog::parse_toml(&saved).unwrap().entries()[0]
            .name
            .as_deref(),
        Some("Custom (saved)")
    );
}

#[test]
fn direct_toml_rejects_semantic_alias_duplicates_and_universal_line_injection() {
    assert!(Catalog::parse_toml(
        "[kirby.neutral.test]\nname = 'One'\nLABEL = 'Two'\nstart_delay = 0\nactions = 'wait:1'\n"
    )
    .is_err());
    assert!(Catalog::parse_toml("[universal.settings]\nplayer_index = '0# ignored'\n").is_err());
    assert!(Catalog::parse_toml(
        "[kirby.neutral.test]\nstart_delay = 0\nactions = 'wait:1'\ntimeout = inf\n"
    )
    .is_err());
}

#[test]
fn saves_keep_existing_table_and_property_case_without_creating_parallel_tables() {
    use crate::fighters::fighter_kinds::KIRBY;
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    use crate::config::fighter::{Tuning, GRAB_RANGE};

    let source = "[kirby.Settings]\nGrab_Range=12\n\
                  [kirby.Neutral.first]\nstart_delay=0\nactions='wait:1'\n\
                  [kirby.Neutral.second]\nstart_delay=0\nactions='wait:2'\n";
    let mut tuning = Tuning::default();
    tuning.0[GRAB_RANGE] = Some(14.);
    let saved = persist::update_tuning(source, KIRBY, tuning).unwrap();
    let saved = persist::set_default(&saved, KIRBY, PresetSlot::Neutral, "second").unwrap();
    let value = saved.parse::<Value>().unwrap();
    let fighter = value["kirby"].as_table().unwrap();
    assert_eq!(fighter.len(), 2);
    assert_eq!(fighter["Settings"]["Grab_Range"].as_float(), Some(14.));
    assert_eq!(fighter["Neutral"]["first"]["default"].as_bool(), Some(false));
    assert_eq!(fighter["Neutral"]["second"]["default"].as_bool(), Some(true));
}

#[test]
fn toml_requires_native_scalar_types_and_separate_shared_settings() {
    for field in ["start_delay='0'", "start_delay=0.0", "start_delay=0\ndefault='true'"] {
        let source = format!("[kirby.neutral.test]\n{field}\nactions='wait:1'");
        assert!(Catalog::parse_fighter_toml(&source, "kirby").is_err());
        assert!(Catalog::load_fighter_toml(&source, "kirby").is_err());
    }
    for source in [
        "[universal.settings]\nenabled=true",
        "[kirby.settings]\nauto_di_default='false'",
        "[kirby.settings]\nauto_spacing_engagement_range='50'",
    ] {
        assert!(Catalog::parse_toml(source).is_err(), "{source}");
    }
}
