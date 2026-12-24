use crate::live_input::LiveConfig;
use crate::sequence_config::Catalog;

#[test]
fn startup_recovers_valid_templates_but_validation_is_strict() {
    let valid = "[template.valid]\nstart_delay=0\nactions='wait:1'\n";
    let source = format!("{valid}[template.invalid]\nactions='wait:1, unsupported_move'\n");
    assert!(Catalog::parse_templates(&source).is_err());
    let (catalog, warnings) = Catalog::load_templates(&source).unwrap();
    assert_eq!(catalog, Catalog::parse_templates(valid).unwrap());
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("[template.invalid]"));
}

#[test]
fn templates_never_admit_globals_or_fighter_data() {
    for invalid in [
        "[settings]",
        "[menu]\ntheme=3",
        "[kirby.settings]",
        "[kirby.x.test]\nactions='wait:1'",
    ] {
        let source = format!("[template.valid]\nstart_delay=0\nactions='wait:1'\n{invalid}");
        assert!(Catalog::parse_templates(&source).is_err());
        assert!(Catalog::load_templates(&source).is_err());
    }
}

#[test]
fn universal_formats_agree_on_valid_values_and_reject_unsafe_conversions() {
    let settings = "player_index=7\nauto_tech=true\ntech_cooldown_frames=65535\n\
                    tech_lookahead_frames=3\nturbo_walk_strength=0.375\n\
                    sequence_input_delay_frames=120\n";
    let legacy = LiveConfig::parse(&format!("{settings}auto_di_mode=escape")).unwrap();
    let toml =
        LiveConfig::from_toml_table(&format!("{settings}auto_di_mode='escape'").parse().unwrap())
            .unwrap();
    assert_eq!(legacy.player_index, toml.player_index);
    assert_eq!(legacy.controls.auto_tech, toml.controls.auto_tech);
    assert_eq!(legacy.controls.tech_cooldown, toml.controls.tech_cooldown);
    assert_eq!(
        legacy.sequence_input_delay_frames,
        toml.sequence_input_delay_frames
    );
    assert_eq!(legacy.lookahead, toml.lookahead);
    assert_eq!(legacy.assist, toml.assist);
    assert_eq!(legacy.auto_di, toml.auto_di);
    for invalid in [
        "player_index=-1",
        "tech_cooldown_frames=65536",
        "auto_walk_ledge_percent=nan",
        "tech_lookahead_frames=inf",
        "auto_di_survival_speed=-inf",
        "sequence_input_delay_frames=121",
    ] {
        assert!(LiveConfig::parse(invalid).is_err(), "{invalid}");
        assert!(
            LiveConfig::from_toml_table(&invalid.parse().unwrap()).is_err(),
            "{invalid}"
        );
    }
    for invalid in [
        "auto_tech='true'",
        "auto_walk_ledge_percent='50'",
        "player_index=1.0",
        "tech_cooldown_frames=true",
        "control_layout=false",
    ] {
        assert!(
            LiveConfig::from_toml_table(&invalid.parse().unwrap()).is_err(),
            "{invalid}"
        );
    }
}
