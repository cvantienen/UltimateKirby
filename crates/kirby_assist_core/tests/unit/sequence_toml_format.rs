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
