//! Dormant fighter definitions are compact; only a requested identity expands.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::sequence_config::SequenceLibrary;
use kirby_assist_core::sequence_config::MAX_ACTIONS;

#[test]
fn whole_roster_round_trips_one_fighter_at_a_time_without_static_menu_publication() {
    let source = include_str!("fixtures/legacy_sequences.txt");
    let profiles = FighterProfiles::default();
    let catalog = Catalog::parse(source).unwrap();
    let library = SequenceLibrary::from_catalog(catalog.clone());
    assert_eq!(library.len(), catalog.len());
    assert_eq!(library.templates, catalog.templates);
    assert!(
        library.action_slots() < library.len() * MAX_ACTIONS / 3,
        "dormant definitions must not retain full tapes"
    );
    let mut fighters = 0;
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(profile) = profiles.profile(kind) else {
            continue;
        };
        fighters += 1;
        assert!(
            profile
                .menu_options
                .lists
                .iter()
                .all(|list| list.options.is_empty()),
            "base registry must not publish fighter recipes"
        );
        let active = library.for_fighter(kind);
        let expected: Vec<_> = catalog
            .entries()
            .iter()
            .filter(|e| e.fighter_kind == kind)
            .cloned()
            .collect();
        assert_eq!(active.entries(), expected, "fighter {kind}");
        assert_eq!(library.fighter_entries(kind), expected.len());
        assert!(
            active.templates.is_empty(),
            "templates remain shared, not cloned into fighter snapshots"
        );
        assert_eq!(active.tuning.get(&kind), catalog.tuning.get(&kind));
        assert!(active.tuning.keys().all(|k| *k == kind));
    }
    assert_eq!(fighters, 90);
    for kind in [-1, 0x7fff] {
        assert_eq!(library.for_fighter(kind).len(), 0);
        assert_eq!(library.fighter_entries(kind), 0);
    }
}

#[test]
fn test_prefixed_ids_and_test_names_remain_available_in_library_and_menus() {
    use kirby_assist_core::fighters::fighter_kinds::KIRBY;
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    let source = "[kirby.x.test_custom]\nname=Custom\nstart_delay=0\ndefault=true\nactions=jab\n[kirby.x.named]\nname=Recipe [TeSt]\nstart_delay=0\nactions=shield:4\n[kirby.x.ordinary]\nname=Ordinary\nstart_delay=0\nactions=grab\n";
    let catalog = Catalog::parse(source).unwrap();
    assert_eq!(catalog.len(), 3);
    let library = SequenceLibrary::from_catalog(catalog.clone());
    let active = library.for_fighter(KIRBY);
    assert_eq!(active.entries(), catalog.entries());
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&active).unwrap();
    let menu = profiles.profile(KIRBY).unwrap().menu_options;
    let options = menu.list(PresetSlot::X);
    assert_eq!(
        options.options.iter().map(|option| option.id).collect::<Vec<_>>(),
        ["test_custom", "named", "ordinary"]
    );
    assert_eq!(options.options[options.selected].id, "test_custom");
    assert_eq!(active.entries()[1].name.as_deref(), Some("Recipe [TeSt]"));
}

#[test]
fn compact_storage_preserves_all_timing_binding_and_reaction_fields() {
    let source="[template.held]\nname=Generic hold\nstart_delay=3\nactions=hold_until_manual:a:0:0\n[kirby.x.track]\nname=Custom\nstart_delay=4\ntimeout=99\nspatial_timeout=13\nground_only=true\nwhile_held=true\nactions=controller_input:a:0.2:0.6:1:0:4:opponent:facing,wait:2\n[bowser.roll.auto]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_b:4,drift:opponent:1:69\n[kirby.y.normal]\nbuiltin=normal\ndefault=true\n[kirby.dpad_up.mode]\nmode=ledge_trap\nactivation=toggle\n[kirby.settings]\nauto_spacing_engagement_range=30\n[bowser.settings]\nauto_spacing_engagement_range=40\n";
    let catalog = Catalog::parse(source).unwrap();
    let library = SequenceLibrary::from_catalog(catalog.clone());
    for kind in [
        kirby_assist_core::fighters::fighter_kinds::KIRBY,
        kirby_assist_core::fighters::fighter_kinds::BOWSER,
    ] {
        let active = library.for_fighter(kind);
        assert_eq!(
            active.entries(),
            catalog
                .entries()
                .iter()
                .filter(|e| e.fighter_kind == kind)
                .cloned()
                .collect::<Vec<_>>()
        );
        assert_eq!(active.tuning.len(), 1);
        assert_eq!(active.tuning.get(&kind), catalog.tuning.get(&kind));
    }
}

#[test]
fn every_registered_fighter_reference_belongs_to_the_same_native_identity() {
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(profile) = profiles.profile(kind) else {
            continue;
        };
        let expected = match profile.name {
            "krool" => "king_k_rool",
            "littlemac" => "little_mac",
            "pacman" => "pac_man",
            "ice_climbers_nana" => "ice_climbers",
            name => name,
        };
        assert_eq!(
            profile.fighter_data().unwrap().name,
            expected,
            "native kind {kind} must not borrow another fighter's facts"
        );
    }
}

#[test]
fn split_toml_roster_matches_legacy_semantics_and_replacing_one_fighter_retains_shared_data() {
    use kirby_assist_core::sequence_config::toml_format::{legacy_to_toml, validate_owner};
    use std::collections::BTreeMap;

    let fixture = concat!(
        include_str!("fixtures/legacy_sequences.txt"),
        "\n[template.shared_wait]\nstart_delay=0\nactions=wait:1\n",
    );
    let converted = legacy_to_toml(fixture).unwrap();
    let mut files = BTreeMap::<&str, String>::new();
    let mut owner = "";
    for line in converted.lines() {
        if let Some(header) = line.strip_prefix('[') {
            owner = header.split('.').next().unwrap();
        }
        let file = files.entry(owner).or_default();
        file.push_str(line);
        file.push('\n');
    }
    let templates = files.remove("template").unwrap();
    let (_, mut merged) = kirby_assist_core::central_config::parse(&templates).unwrap();
    // Legacy universal recipes were represented as runtime settings in the
    // split layout. This test compares templates, tuning and fighter entries.
    files.remove("universal");
    let profiles = FighterProfiles::default();
    for (fighter, source) in files {
        validate_owner(&source, Some(fighter)).unwrap();
        merged.merge(Catalog::parse_toml(&source).unwrap()).unwrap();
    }
    merged.validate(&profiles).unwrap();
    let legacy = Catalog::parse(fixture).unwrap();
    assert_eq!(merged.len(), legacy.len());
    for entry in legacy.entries() {
        let actual = merged.entries().iter().find(|candidate| candidate.fighter_kind == entry.fighter_kind && candidate.slot == entry.slot && candidate.choice == entry.choice).unwrap();
        assert_eq!(actual, entry);
    }
    assert_eq!(merged.templates, legacy.templates);
    assert_eq!(merged.tuning, legacy.tuning);
    let mut library = SequenceLibrary::from_catalog(merged);
    let kirby = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let mario = kirby_assist_core::fighters::fighter_kinds::MARIO;
    let other = library.for_fighter(mario);
    let templates = library.templates.clone();
    let replacement = Catalog::parse_toml("[kirby.x.saved]\nstart_delay=0\nactions=\"wait:3\"\n[kirby.settings]\nauto_spacing_engagement_range=40\n").unwrap();
    library.replace_fighter(kirby, replacement.clone());
    assert_eq!(library.for_fighter(kirby), replacement);
    assert_eq!(library.for_fighter(mario), other);
    assert_eq!(library.templates, templates);
}
