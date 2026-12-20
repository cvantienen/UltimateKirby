use super::*;

#[test]
fn startup_recovery_retains_settings_and_valid_templates() {
    let valid = "[settings]\nauto_tech=true\n[template.valid]\nstart_delay=0\nactions='wait:1'\n";
    let source = format!("{valid}[template.invalid]\nactions='wait:1, unsupported_move'\n");
    assert!(parse(&source).is_err());
    let (config, catalog, warnings) = parse_for_startup(&source).unwrap();
    assert!(config.controls.auto_tech);
    assert_eq!(catalog, parse(valid).unwrap().1);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("[template.invalid]"));
    assert!(parse_for_startup("[settings]\nauto_tech='true'\n").is_err());
    let source = "[settings]\nauto_tech=true\n[menu]\nscale='large'\n[template.valid]\nstart_delay=0\nactions='wait:1'\n";
    let (config, catalog, warnings) = parse_for_startup(source).unwrap();
    assert!(config.controls.enabled);
    assert!(config.controls.auto_tech);
    assert_eq!(catalog.templates.len(), 1);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("safe appearance defaults"));
}

#[test]
fn shared_settings_templates_and_menu_use_structured_sections() {
    let source = "[settings]\nauto_tech=true\ncontrol_layout='default'\n[menu]\ntheme=3\n[template.defend]\nname='Shared shield'\nstart_delay=0\nactions='shield:4'\n";
    let (config, catalog) = parse(source).unwrap();
    assert!(config.controls.auto_tech);
    assert_eq!(catalog.templates.len(), 1);
    assert!(catalog.entries().is_empty());
    assert_eq!(appearance(source).unwrap().theme, 3);
    assert!(!parse("").unwrap().0.controls.auto_tech);
    for invalid in ["[universal.settings]\nenabled=true", "[kirby.settings]\nauto_walk=true", "[kirby.neutral.test]\nactions='wait:1'", "[settings]\nauto_tech='true'", "[settings]\nplayer_index='0'", "[settings]\ncontrol_layout=true", "[settings]\nplayer_index=1.5", "[settings]\nunknown=true", "menu=2"] {
        assert!(parse(invalid).is_err(), "{invalid}");
    }
    assert!(parse("[menu]\nscale='large'").is_err());
    assert!(with_appearance("[menu]\nscale='large'", Appearance::default()).is_ok());
    assert!(appearance("[menu]\nscale='large'").is_err());
    assert_eq!(appearance("[menu]\nshow_help='true'").unwrap(), Appearance::default());
}

#[test]
fn menu_save_preserves_settings_templates_and_structured_extensions() {
    let source = "[settings]\nauto_tech=true\n[menu]\ntheme=2\nfuture={notes='keep # literal',values=[1,2]}\n[template.defend]\nstart_delay=0\nactions='shield:4'\nfuture={nested=[3,4]}\n";
    let expected = source.parse::<Value>().unwrap();
    let saved = with_appearance(source, Appearance { theme: 4, ..Appearance::default() }).unwrap();
    let actual = saved.parse::<Value>().unwrap();
    assert_eq!(actual["settings"], expected["settings"]);
    assert_eq!(actual["template"], expected["template"]);
    assert_eq!(actual["menu"]["future"], expected["menu"]["future"]);
    assert_eq!(appearance(&saved).unwrap().theme, 4);
    assert!(with_appearance("[settings]\nenabled='true'", Appearance::default()).is_err());
    assert!(with_appearance("[menu]\n", Appearance::default()).is_ok());
}

#[test]
fn appearance_replacement_repairs_invalid_fields_and_preserves_other_sections() {
    let source = "[settings]\nauto_tech=true\n[menu]\nscale='large'\nshow_help='true'\nfuture={notes='keep',values=[1,2]}\n[template.defend]\nstart_delay=0\nactions='shield:4'\nfuture={nested=[3,4]}\n";
    assert!(parse(source).is_err());
    let (_, _, warnings) = parse_for_startup(source).unwrap();
    assert!(warnings.iter().any(|warning| warning.contains("safe appearance defaults")));
    let replacement = Appearance { theme: 4, ..Appearance::default() };
    let saved = with_appearance(source, replacement).unwrap();
    parse(&saved).unwrap();
    assert_eq!(appearance(&saved).unwrap(), replacement);
    let before = source.parse::<Value>().unwrap();
    let after = saved.parse::<Value>().unwrap();
    assert_eq!(after["settings"], before["settings"]);
    assert_eq!(after["template"], before["template"]);
    assert_eq!(after["menu"]["future"], before["menu"]["future"]);
}

#[test]
fn appearance_replacement_does_not_recover_malformed_templates_for_save() {
    for invalid in ["actions='unsupported_move'", "actions='shield:4'\nreaction='unknown'"] {
        let source = format!("[settings]\nauto_tech=true\n[menu]\nscale='large'\n[template.invalid]\nstart_delay=0\n{invalid}\n");
        let (config, catalog, warnings) = parse_for_startup(&source).unwrap();
        assert!(config.controls.auto_tech);
        assert!(catalog.templates.is_empty());
        assert_eq!(warnings.len(), 2);
        let error = with_appearance(&source, Appearance::default()).unwrap_err();
        assert!(!error.contains("menu:"), "{error}");
        assert!(parse(&source).is_err());
    }
}

#[test]
fn central_configuration_loads_settings_appearance_and_templates_together() {
    let source = "[settings]\nauto_tech=true\n[menu]\ntheme=2\n[template.defend]\nstart_delay=0\nactions='shield:4'\n";
    parse(source).unwrap();
    appearance(source).unwrap();
}

#[test]
fn appearance_migrates_deprecated_help_and_repairs_unknown_scalar_preferences() {
    let source = "[settings]\nauto_tech=true\n[menu]\nshow_help=false\nobsolete=true\nfuture={value=7}\n";
    assert!(appearance(source).is_err());
    let saved = with_appearance(source, Appearance::default()).unwrap();
    assert_eq!(appearance(&saved).unwrap(), Appearance::default());
    let document: Value = saved.parse().unwrap();
    assert!(document["menu"].get("show_help").is_none());
    assert!(document["menu"].get("obsolete").is_none());
    assert_eq!(document["menu"]["future"]["value"].as_integer(), Some(7));
    assert!(parse(&saved).unwrap().0.controls.auto_tech);
    assert_eq!(appearance("[menu]\nshow_help=false\n").unwrap(), Appearance::default());
}

#[test]
fn legacy_grab_button_is_validated_but_removed_by_explicit_preference_save() {
    let source = "[settings]\nledge_grab_button='R'\nauto_tech=true\n";
    let (config, _, warnings) = parse_for_startup(source).unwrap();
    assert!(config.controls.auto_tech);
    assert!(warnings.is_empty());
    assert!(parse_for_startup("[menu]\nshow_help=false\n").unwrap().2.is_empty());
    let saved = with_appearance(source, Appearance::default()).unwrap();
    let value: Value = saved.parse().unwrap();
    assert!(value["settings"].get("ledge_grab_button").is_none());
    assert!(parse(&saved).unwrap().0.controls.auto_tech);
    assert!(with_appearance("[settings]\nledge_grab_button='ZR'\n", Appearance::default()).is_err());
}

#[test]
fn universal_formats_agree_on_valid_values_and_reject_unsafe_conversions() {
    let settings = "player_index=7\nauto_tech=true\ntech_cooldown_frames=65535\n\
                    tech_lookahead_frames=3\nauto_walk_ledge_percent=37.5\n\
                    sequence_input_delay_frames=120\n";
    let legacy = LiveConfig::parse(&format!("{settings}auto_di_mode=escape")).unwrap();
    let (toml, _) = parse(&format!("[settings]\n{settings}auto_di_mode='escape'")).unwrap();
    assert_eq!(legacy.player_index, toml.player_index);
    assert_eq!(legacy.controls.auto_tech, toml.controls.auto_tech);
    assert_eq!(legacy.controls.tech_cooldown, toml.controls.tech_cooldown);
    assert_eq!(legacy.sequence_input_delay_frames, toml.sequence_input_delay_frames);
    assert_eq!(legacy.lookahead, toml.lookahead);
    assert_eq!(legacy.assist, toml.assist);
    assert_eq!(legacy.auto_di, toml.auto_di);
    for invalid in [
        "player_index=-1", "tech_cooldown_frames=65536", "auto_walk_ledge_percent=nan",
        "tech_lookahead_frames=inf", "auto_di_survival_speed=-inf", "sequence_input_delay_frames=121",
    ] {
        assert!(LiveConfig::parse(invalid).is_err(), "{invalid}");
        assert!(parse(&format!("[settings]\n{invalid}")).is_err(), "{invalid}");
    }
    for invalid in ["auto_tech='true'", "auto_walk_ledge_percent='50'", "player_index=1.0",
                    "tech_cooldown_frames=true", "control_layout=false"] {
        assert!(parse(&format!("[settings]\n{invalid}")).is_err(), "{invalid}");
    }
}
