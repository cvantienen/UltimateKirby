use super::*;

#[test]
fn failed_shared_recovery_does_not_enable_first_run_defaults() {
    let failed = load_shared(Err("rollback unreadable".into())).config;
    assert!(!failed.controls.enabled && !failed.battle_log_enabled);
    let missing = load_shared(Ok(None)).config;
    assert!(missing.controls.enabled && missing.battle_log_enabled);
}

#[test]
fn startup_text_reader_accepts_limit_and_rejects_oversize_without_reading_the_tail() {
    let limit = MAX_FILE_BYTES as usize;
    let source = vec![b'a'; limit];
    assert_eq!(read_bounded_text(source.as_slice()).unwrap().len(), limit);
    let oversized = vec![b'a'; limit + 100];
    let mut reader = oversized.as_slice();
    let error = read_bounded_text(&mut reader).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("exceeds"));
    assert_eq!(reader.len(), 99);
}

#[test]
fn startup_text_reader_preserves_utf8_and_reports_invalid_text_and_io_errors() {
    let source = "auto_tech=false\n# 🦀";
    assert_eq!(read_bounded_text(source.as_bytes()).unwrap(), source);
    assert_eq!(read_bounded_text(&[0xff][..]).unwrap_err().kind(), io::ErrorKind::InvalidData);
    struct FailedRead;
    impl Read for FailedRead {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "read failed"))
        }
    }
    assert_eq!(read_bounded_text(FailedRead).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
}
/// Verifies shared templates remain shared and unrelated menus stay unexpanded.
#[test]
fn startup_keeps_shared_templates_but_never_expands_other_fighter_menus() {
    let (_, mut catalog) = kirby_assist_core::config::document::parse(
        "[template.defend]\nstart_delay=0\nactions='shield:4'\n",
    ).unwrap();
    for (owner, source) in [
        ("bowser", "[bowser.auto_react.spin]\nstart_delay=0\nreaction='auto_roll:30:12'\nactions='up_special:4,drift:opponent:1:69'\n"),
        ("lucina", "[lucina.neutral.poke]\nstart_delay=23\nactions='forward_tilt:1'\n"),
    ] {
        catalog.merge(Catalog::parse_fighter_toml(source, owner).unwrap()).unwrap();
    }
    let (_, profiles, library) = prepare_runtime(LiveConfig::default(), catalog, FighterProfiles::default()).unwrap();
    let mut count = 0;
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(profile) = profiles.profile(kind) else {
            continue;
        };
        count += 1;
        assert!(profile
            .menu_options
            .lists
            .iter()
            .all(|list| list.options.is_empty()));
        assert_eq!(profile.menu_options.templates.len(), 1);
    }
    assert_eq!(count, 90);
    assert_eq!(library.fighter_entries(15), 1);
    assert_eq!(library.fighter_entries(22), 1);
    assert_eq!(library.for_fighter(5).len(), 0);
    assert!(std::ptr::eq(
        profiles
            .profile(15)
            .unwrap()
            .menu_options
            .templates
            .as_ptr(),
        profiles
            .profile(22)
            .unwrap()
            .menu_options
            .templates
            .as_ptr()
    ));
}

#[test]
fn startup_preserves_authored_mode_swap_slots_without_migration() {
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    for r3 in ["", "[kirby.r3.explicit]\nname='My R3'\nbuiltin='normal'\n"] {
        let source = format!("[kirby.dpad_up.swap]\nname='Old swap'\nbuiltin='l_mode_swap'\ndefault=true\n{r3}");
        let original = Catalog::parse_fighter_toml(&source, "kirby").unwrap();
        let (expected_config, _) = kirby_assist_core::config::document::parse("[settings]\nauto_tech=false").unwrap();
        let (config, _, library) = prepare_runtime(expected_config, original.clone(), FighterProfiles::default()).unwrap();
        assert!(!config.controls.auto_tech);
        let preserved = library.for_fighter(kirby_assist_core::fighters::fighter_kinds::KIRBY);
        assert_eq!(preserved.entries(), original.entries());
        assert_eq!(preserved.entries()[0].slot, PresetSlot::DpadUp);
    }
}

#[test]
fn startup_settings_use_only_central_section_or_rust_defaults() {
    let (config, _) = kirby_assist_core::config::document::parse("").unwrap();
    assert!(!config.controls.auto_tech);
    let (config, _) = kirby_assist_core::config::document::parse("[settings]\nauto_tech=true\n").unwrap();
    assert!(config.controls.auto_tech);
    assert!(kirby_assist_core::config::document::parse("[universal.settings]\nauto_tech=true").is_err());
}

#[test]
fn bad_fighter_files_keep_the_admitted_catalog_and_allow_later_files() {
    let profiles = FighterProfiles::default();
    let mut catalog = Catalog::parse_toml("").unwrap();
    let kirby = "[kirby.neutral.first]\nstart_delay=0\nactions='wait:1'\n";
    merge_fighter_file(&mut catalog, &profiles, "kirby", kirby).unwrap();
    let admitted = catalog.clone();
    assert!(merge_fighter_file(&mut catalog, &profiles, "kirby", "invalid TOML").is_err());
    assert!(merge_fighter_file(&mut catalog, &profiles, "lucina", kirby).is_err());
    assert!(merge_fighter_file(&mut catalog, &profiles, "kirby", kirby).is_err());
    assert_eq!(catalog, admitted);
    let lucina = "[lucina.neutral.second]\nstart_delay=0\nactions='wait:1'\n";
    merge_fighter_file(&mut catalog, &profiles, "lucina", lucina).unwrap();
    assert_eq!(catalog.len(), 2);
}

/// Exercise the same split files and merge order as the runtime. The legacy
/// fixture cannot detect a broken fighter file or silent startup recovery.
#[test]
fn shipped_toml_loads_all_fighters_and_automatic_responses_without_recovery() {
    use kirby_assist_core::assistance::reaction_rules::Trigger;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../deployment/ultimate/kirby_assist");
    let toml_files = |folder: &std::path::Path| {
        std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(toml_files(&dir), [dir.join("configs.toml")].into());
    let fighters = dir.join("fighters");
    let expected = kirby_assist_core::fighters::fighter_profiles::PROFILE_NAMES.iter()
        .map(|name| fighters.join(format!("{name}.toml"))).collect();
    assert_eq!(toml_files(&fighters), expected);
    let shared = std::fs::read_to_string(dir.join("configs.toml")).unwrap();
    let (config, mut catalog, warnings) =
        kirby_assist_core::config::document::parse_for_startup(&shared).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    let mut bytes = shared.len() as u64;
    let profiles = FighterProfiles::default();
    for profile in profiles.all_profiles() {
        let owner = profile.name;
        let file = dir.join("fighters").join(format!("{owner}.toml"));
        let source = read_bounded_text(std::fs::File::open(&file)
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()))).unwrap();
        bytes += source.len() as u64;
        let warnings = merge_fighter_file(&mut catalog, &profiles, owner, &source)
            .unwrap_or_else(|error| panic!("{owner}: {error}"));
        assert!(warnings.is_empty(), "{owner}: {warnings:?}");
        let strict = Catalog::parse_toml(&source).unwrap();
        for event in Trigger::AUTO_EVENTS {
            let mut matches = strict.entries().iter()
                .filter(|e| e.sequence.reaction.trigger == event);
            let entry = matches.next().unwrap_or_else(|| panic!("{owner} missing {event:?}"));
            assert_eq!(entry.slot, kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot::AutoReact, "{owner} {event:?}");
            assert!(matches.next().is_none(), "{owner} duplicate {event:?}");
            if event == Trigger::AutoShieldGrab {
                assert!(entry.sequence.ground_only, "{owner} standing grab");
            }
        }
    }
    assert!(bytes <= MAX_AGGREGATE_BYTES);
    let count = catalog.len();
    let (_, _, library) = prepare_runtime(config, catalog, profiles).unwrap();
    assert_eq!(library.len(), count);
}
