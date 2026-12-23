use kirby_assist_core::sequence_config::{persist, Catalog};

#[test]
fn removed_pressure_triggers_are_rejected_without_reinterpreting_them() {
    for token in [
        "enemy_shield",
        "shield_roll",
        "shield_roll_cross",
        "shield_roll_vulnerable",
        "shield_roll_cross_vulnerable",
        "shield_roll_away",
        "shield_roll_away_vulnerable",
        "shield_pressure_vulnerable",
    ] {
        let source = format!(
            "[bowser.auto_react.old_pressure]\nstart_delay=0\nreaction={token}:grounded:0:10:12:front:1\nactions=press:r:1\n"
        );
        assert!(Catalog::parse(&source).is_err(), "accepted {token}");
    }
}

#[test]
fn authored_shield_checks_remain_saveable_without_pressure_rules() {
    let source =
        "[bowser.attack.authored]\nstart_delay=0\nactions=check:enemy_shielding,press:r:1\n";
    let catalog = Catalog::parse(source).unwrap();
    let entry = &catalog.entries()[0];
    let saved =
        persist::update(source, 15, entry.slot, &entry.choice, entry.sequence, false).unwrap();
    let parsed = Catalog::parse(&saved).unwrap();
    assert_eq!(parsed.entries()[0].sequence, entry.sequence);
}
