//! Dormant fighter definitions are compact; only a requested identity expands.
use kirby_assist_core::assistance::reaction_rules::{Candidate, Resolved};
use kirby_assist_core::fighters::{fighter_profiles::presets::PresetSlot, fighter_tuning::Tuning};
use kirby_assist_core::sequence_config::{Catalog, MAX_ACTIONS, SequenceLibrary, layout, persist};
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;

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
    let source="[template.held]\nname=Generic press\nstart_delay=3\nactions=hold_until_manual:a:0:0\n[kirby.x.track]\nname=Custom\nstart_delay=4\ntimeout=99\nspatial_timeout=13\nground_only=true\nwhile_held=true\nactions=controller_input:a:0.2:0.6:1:0:4:opponent:facing,wait:2\n[bowser.auto_react.auto]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_special:4,drift:opponent:1:69\n[kirby.y.normal]\nbuiltin=normal\ndefault=true\n[kirby.dpad_up.mode]\nmode=ledge_trap\nactivation=toggle\n[kirby.settings]\nauto_spacing_engagement_range=30\n[bowser.settings]\nauto_spacing_engagement_range=40\n";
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
fn replacing_one_fighter_retains_other_fighters_and_shared_templates() {
    use kirby_assist_core::sequence_config::toml_format::validate_owner;

    let templates = "[template.shared_wait]\nstart_delay=0\nactions='wait:1'\n";
    let (_, mut merged) = kirby_assist_core::config::document::parse(templates).unwrap();
    for fighter in ["kirby", "mario"] {
        let source = format!("[{fighter}.settings]\nauto_spacing_engagement_range=50\n\
                              [{fighter}.neutral.first]\nstart_delay=0\nactions='wait:2'\n");
        validate_owner(&source, Some(fighter)).unwrap();
        let catalog = Catalog::parse_toml(&source).unwrap();
        merged.merge(catalog.clone()).unwrap();
        assert!(merged.entries().contains(&catalog.entries()[0]));
        assert!(catalog.tuning.iter().all(|(kind, tuning)| merged.tuning.get(kind) == Some(tuning)));
    }
    merged.validate(&FighterProfiles::default()).unwrap();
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

const SOURCE: &str = "[universal.settings]\nenabled = true\ntech_cooldown_frames = 35\n[kirby.neutral.first]\nname = Original\nstart_delay = 0\nactions = grab:4\n[yoshi.neutral.first]\nstart_delay = 0\nactions = grab:4\n";
#[test]
fn master_validates_settings_and_rejects_errors() {
    assert!(Catalog::parse(SOURCE)
        .unwrap()
        .universal
        .unwrap()
        .contains("tech_cooldown_frames"));
    assert!(Catalog::parse(&SOURCE.replace("enabled = true", "enabled = invalid")).is_err());
    assert!(
        Catalog::parse(&SOURCE.replace("enabled = true", "enabled = true\nenabled = false"))
            .is_err()
    );
    assert!(Catalog::parse(&format!("{SOURCE}[universal.settings]\nenabled = true\n")).is_err());
}
#[test]
fn saves_create_rename_settings_delete_in_fighter_group() {
    let source = layout::organize(SOURCE).unwrap();
    let sequence = Catalog::parse(&source).unwrap().entries()[0].sequence;
    let added = persist::update_named(
        &source,
        6,
        PresetSlot::Roll,
        "new",
        sequence,
        true,
        Some("New recipe"),
    )
    .unwrap();
    assert!(added.find("[kirby.roll.new]").unwrap() < added.find("[yoshi.neutral.first]").unwrap());
    assert!(added.contains("# ---- New recipe | kirby.roll.new ----"));
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_engagement_range", "12").unwrap();
    let tuned = persist::update_tuning(&added, 6, tuning).unwrap();
    assert!(tuned.find("[kirby.settings]").unwrap() < tuned.find("[kirby.neutral.first]").unwrap());
    let removed = persist::delete(&tuned, 6, PresetSlot::Roll, "new", false).unwrap();
    assert!(!removed.contains("New recipe"));
    assert_eq!(
        Catalog::parse(&removed).unwrap().universal,
        Catalog::parse(SOURCE).unwrap().universal
    );
    assert_eq!(layout::organize(&removed).unwrap(), removed);
}

#[test]
fn default_save_cannot_replace_ledge_defaults_with_an_assist_rule() {
    let source = format!("{SOURCE}[kirby.auto_react.oos]\nstart_delay=0\nreaction=auto_shield_backup:12:18\nactions=up_special:4\n");
    assert!(persist::set_default(&source, 6, PresetSlot::AutoReact, "oos").is_err());
    let saved = persist::set_default(&source, 6, PresetSlot::Neutral, "first").unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    assert!(
        catalog
            .entries()
            .iter()
            .find(|e| e.choice == "first"
                && e.fighter_kind == kirby_assist_core::fighters::fighter_kinds::KIRBY)
            .unwrap()
            .default
    );
    assert!(
        !catalog
            .entries()
            .iter()
            .find(|e| e.choice == "oos")
            .unwrap()
            .default
    );
}

fn bowser_recipes() -> String {
    let mut source = String::from("[bowser.neutral.keep]\nstart_delay=7\ndefault=true\nactions=down_smash:4\n[bowser.y.keep]\nstart_delay=0\ndefault=true\nactions=grab:4\n");
    for event in ["auto_roll", "auto_spot_dodge", "auto_air_dodge"] {
        source.push_str(&format!("[bowser.auto_react.{event}]\nstart_delay=0\nreaction={event}:30:10\nactions=up_special:4,drift:opponent:1:30\n"));
    }
    source
}
#[test]
fn bowser_current_assists_resolve_one_sequence_per_event() {
    let catalog = Catalog::parse(&bowser_recipes()).unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    profiles.validate().unwrap();
    let mut rules = Resolved::default();
    for entry in catalog.entries().iter().filter(|entry| entry.sequence.reaction.active()) {
        rules.add(Candidate { slot: entry.slot as usize, index: 0, sequence: entry.sequence }).unwrap();
    }
    assert_eq!(rules.len, 3);
    for event in 0..3 {
        assert!(rules.simple_sequence(event).is_some());
    }
    let menu = profiles.profile(15).unwrap().menu_options;
    for slot in [PresetSlot::Neutral, PresetSlot::Y] {
        let list = menu.list(slot);
        assert_eq!(list.options[list.selected].id, "keep");
    }
}
#[test]
fn saving_auto_react_does_not_rewrite_manual_ledge_or_button_recipes() {
    let source = bowser_recipes();
    let catalog = Catalog::parse(&source).unwrap();
    let sequence = catalog.find(15, PresetSlot::AutoReact, "auto_roll").unwrap();
    let saved = persist::update_named(
        &source,
        15,
        PresetSlot::AutoReact,
        "auto_roll",
        sequence,
        false,
        Some("Roll response"),
    )
    .unwrap();
    let after = Catalog::parse(&saved).unwrap();
    for slot in [PresetSlot::Neutral, PresetSlot::Y] {
        assert_eq!(after.find(15, slot, "keep"), catalog.find(15, slot, "keep"));
    }
}
