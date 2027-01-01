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
    assert_eq!(toml.player_index, 7);
    assert_eq!(toml.sequence_input_delay_frames, 120);
    assert_eq!(toml.controls.tech_cooldown, u16::MAX);
    assert_eq!(toml.turbo.walk_strength, 0.375);
    assert_eq!(legacy.player_index, toml.player_index);
    assert_eq!(legacy.controls.auto_tech, toml.controls.auto_tech);
    assert_eq!(legacy.controls.tech_cooldown, toml.controls.tech_cooldown);
    assert_eq!(
        legacy.sequence_input_delay_frames,
        toml.sequence_input_delay_frames
    );
    assert_eq!(legacy.assist, toml.assist);
    assert_eq!(legacy.auto_di, toml.auto_di);
    for invalid in [
        "auto_tehc=false",
        "ledge_trap=1",
        "auto_sdi=1",
        "player_index=-1",
        "player_index=8",
        "sequence_input_delay_frames=-1",
        "sequence_input_delay_frames=2.5",
        "turbo_walk_strength=0.7",
        "tech_lookahead_frames=6",
        "tech_cooldown_frames=65536",
        "turbo_walk_strength=nan",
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
        "turbo_walk_strength='0.5'",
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

#[test]
fn typed_settings_apply_independent_switches_and_report_invalid_keys() {
    let table = "enabled=false\nauto_tech=false\nauto_mash=true\nledge_trap=false\n\
        auto_sdi=false\nauto_di=true\nauto_di_mode='escape'\nsequence_input_delay_frames=6";
    let config = LiveConfig::from_toml_table(&table.parse().unwrap()).unwrap();
    assert!(!config.controls.enabled && !config.controls.auto_tech && config.controls.auto_mash);
    assert!(!config.assist.enabled && !config.auto_sdi && config.auto_di.enabled);
    assert_eq!(config.auto_di.mode, crate::assistance::survival::auto_di::Mode::Escape);
    assert_eq!(config.sequence_input_delay_frames, 6);
    for key in ["auto_tehc", "diagnostic_assistance_enabled", "ledge_throw_outward"] {
        let source = format!("auto_tech=true\n{key}=false");
        let error = LiveConfig::from_toml_table(&source.parse().unwrap()).unwrap_err();
        assert!(error.contains(key), "{error}");
        assert!(!LiveConfig::KEYS.contains(&key));
    }
}

#[test]
fn desktop_import_reports_source_lines_and_uses_the_last_assignment() {
    for (source, expected) in [
        ("enabled=true\n\n# note\nauto_tech=maybe # why", "invalid config line 4: auto_tech=maybe"),
        ("auto_tech", "invalid config line 1: auto_tech"),
        ("nope=1", "invalid config line 1: nope=1"),
        ("turbo_walk_strength=0.7", "turbo_walk_strength must be 0.05..0.6"),
        ("player_index=8", "player_index must be 0..7"),
    ] {
        assert_eq!(LiveConfig::parse(source).unwrap_err(), expected);
    }
    assert!(LiveConfig::parse("auto_di_mode=Survival").is_err());
    let source = "tech_cooldown_frames=9\ntech_cooldown_frames=12 # override";
    assert_eq!(LiveConfig::parse(source).unwrap().controls.tech_cooldown, 12);
}
