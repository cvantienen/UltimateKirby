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
    assert!(appearance("[menu]\nshow_help='true'").is_err());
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
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("safe appearance defaults"));
    let replacement = Appearance { theme: 4, show_help: false, hide_battle_hud: true, ..Appearance::default() };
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
