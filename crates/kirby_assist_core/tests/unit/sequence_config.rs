use super::*;
use crate::shared::native_input::*;
/// Constructs a parsed input action from the supplied arguments.
fn input(buttons: u32, stick: [f32; 2], frames: u8, relative: bool) -> Action {
    Action::Input {
        buttons,
        stick,
        frames,
        relative,
    }
}

/// Parses the supplied source into the module’s validated representation.
fn parse(actions: &str) -> Sequence {
    Catalog::parse(&format!(
        "[kirby.drop.custom]\nstart_delay=0\nactions = {actions}"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
#[test]
fn retired_recipe_tilt_metadata_is_rejected() {
    for key in ["auto_tilt", "auto_tilts", "tilt_turn"] {
        assert!(
            Catalog::parse_toml(&format!(
                "[lucina.neutral.custom]\nstart_delay=0\nactions='down_tilt'\n{key}='down'\n"
            ))
            .is_err(),
            "{key}"
        );
        assert!(
            Catalog::parse(&format!(
                "[lucina.neutral.custom]\nstart_delay=0\nactions=down_tilt\n{key}=down\n"
            ))
            .is_err(),
            "{key}"
        );
    }
}

#[test]
fn direction_spellings_are_unique_and_the_canonical_one_round_trips() {
    for (index, direction) in Direction::ALL.iter().enumerate() {
        let spellings = direction.spellings();
        assert_eq!(*direction as usize, index, "ALL must follow enum order");
        assert_eq!(direction.token(), spellings[0]);
        for spelling in spellings {
            assert_eq!(Direction::from_token(spelling), Some(*direction));
        }
    }
    let mut all: Vec<_> = Direction::ALL.into_iter().flat_map(Direction::spellings)
        .collect();
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count, "a spelling maps to two directions");
    assert_eq!(Direction::from_token("sideways"), None);
}

#[test]
fn only_saved_ledge_geometry_directions_need_a_ledge() {
    for direction in Direction::ALL {
        let needs = !matches!(
            direction,
            Direction::Opponent
                | Direction::AwayFromOpponent
                | Direction::Facing
                | Direction::Backward
        );
        for action in [
            Action::Face(direction),
            Action::Walk {
                direction,
                units: 1.0,
                strength: 0.5,
                min_gap: None,
            },
            Action::Run {
                direction,
                units: 1.0,
            },
            Action::Drift {
                direction,
                strength: 0.5,
                frames: 1,
            },
        ] {
            assert_eq!(action.needs_ledge(), needs, "{action:?}");
        }
    }
    assert!(Action::IfFacingLedge { away: true }.needs_ledge());
    assert!(!Action::IfFacingOpponent { away: true }.needs_ledge());
    assert!(!Action::Wait(1).needs_ledge());
}

#[test]
fn replacing_one_fighter_ignores_other_fighters_and_preserves_library_counts() {
    let original = Catalog::parse(
        "[kirby.drop.first]\nstart_delay=0\nactions=jab\n[bowser.roll.first]\nstart_delay=0\nactions=wait:7\n",
    )
    .unwrap();
    let bowser = original.find(15, PresetSlot::Roll, "first");
    let mut library = SequenceLibrary::from_catalog(original);
    let replacement = Catalog::parse(
        "[kirby.drop.new]\nstart_delay=0\nactions=wait:2,jab\n[bowser.roll.other]\nstart_delay=0\nactions=wait:9\n[bowser.settings]\n",
    )
    .unwrap();
    library.replace_fighter(6, replacement);
    assert_eq!(library.len(), 2);
    assert_eq!(library.action_slots(), 3);
    assert_eq!(
        library.for_fighter(15).find(15, PresetSlot::Roll, "first"),
        bowser
    );
    assert!(!library.tuning.contains_key(&15));
    assert!(library
        .for_fighter(6)
        .find(6, PresetSlot::Drop, "new")
        .is_some());
    library.replace_fighter(6, Catalog::default());
    assert_eq!(library.len(), 1);
    assert_eq!(library.action_slots(), 1);
}

#[test]
fn unsupported_universal_bindings_fail_and_fighter_bindings_stay_separate() {
    let error = Catalog::parse("# saved binding\n\n[universal.x.old]\nold invalid text ignored")
        .unwrap_err();
    assert_eq!(error, "line 3: unknown fighter universal");
    let source="[kirby.x.custom]\nstart_delay=0\nactions=short_hop\n[yoshi.x.custom]\nstart_delay=2\nactions=grab\n[kirby.y.custom]\nstart_delay=1\nactions=shield\n";
    let c = Catalog::parse(source).unwrap();
    assert_eq!(c.len(), 3);
    assert_ne!(c.entries()[0].fighter_kind, c.entries()[1].fighter_kind);
    assert_ne!(c.entries()[0].sequence, c.entries()[1].sequence);
    assert!(Catalog::parse("[kirby.x.bad]\nstart_delay=oops\nactions=grab").is_err());
}
#[test]
fn unsupported_button_headers_fail_before_their_bodies_are_read() {
    for header in [
        "universal.y.old",
        "universal.button_x.old",
        "universal.button-y.old",
        "universal.button x.old",
        "universal.BUTTON Y.old",
        "kirby.l.old",
        "kirby.R.old",
        "kirby.zl.old",
        "kirby.ZR.old",
        "kirby.lz.old",
        "kirby.rz.old",
    ] {
        let error =
            Catalog::parse(&format!("# saved binding\n\n[{header}]\ninvalid body")).unwrap_err();
        assert!(
            error.starts_with("line 3: unknown fighter")
                || error.starts_with("line 3: unknown situation"),
            "{header}: {error}"
        );
    }
}

#[test]
fn unsupported_builtin_assignments_fail_but_short_hop_actions_remain_valid() {
    for token in [
        "short_hop",
        "auto_defense_hold",
        "auto_defense_toggle",
        "auto_spacing",
        "auto_spacing_toggle",
    ] {
        let error = Catalog::parse(&format!(
            "# saved binding\n[kirby.x.old]\nname=Old binding\nbuiltin={token}"
        ))
        .unwrap_err();
        assert_eq!(error, "line 4: unknown built-in button action", "{token}");
    }
    assert_eq!(
        parse("short_hop").actions()[0],
        input(MAPPER_X, [0.0; 2], 1, true)
    );
}

#[test]
fn file_facing_inputs_and_special_strength_are_explicit_and_bounded() {
    let s = parse("facing_input:a:1:-0.5:1, side_special:2:0.5");
    assert_eq!(s.actions()[0], input(MAPPER_A, [1.0, -0.5], 1, true));
    assert_eq!(s.actions()[1], input(MAPPER_B, [0.5, 0.0], 2, true));
    assert!(Catalog::parse("[kirby.neutral.bad]\nstart_delay=0\nactions=full_hop").is_err());
    assert!(Catalog::parse("[kirby.neutral.bad]\nstart_delay=0\nactions=up_special:1:2").is_err());
}

#[test]
fn timeline_accepts_ordered_multi_move_air_specials_and_explicit_durations() {
    let sequence = parse("short_hop, wait:2, up_special:3, wait:6, down_special, wait, grab");
    assert_eq!(sequence.len, 7);
    assert_eq!(sequence.actions()[0], input(MAPPER_X, [0.0; 2], 1, true));
    assert_eq!(sequence.actions()[1], Action::Wait(2));
    assert_eq!(sequence.actions()[2], input(MAPPER_B, [0.0, 1.0], 3, true));
    assert_eq!(sequence.actions()[4], input(MAPPER_B, [0.0, -1.0], 1, true));
}
#[test]
fn timeline_raw_inputs_preserve_signed_axes_and_button_chords() {
    let sequence = parse("input:a+x:-1:0.5:3, cstick:0:-1:1, press:zr:8, press:b, stick:1:0:4");
    assert_eq!(
        sequence.actions()[0],
        input(MAPPER_A | MAPPER_X, [-1.0, 0.5], 3, false)
    );
    assert_eq!(
        sequence.actions()[1],
        Action::CStick {
            stick: [0.0, -1.0],
            frames: 1
        }
    );
    assert_eq!(sequence.actions()[2], input(MAPPER_ZR, [0.0; 2], 8, false));
}
#[test]
fn timeline_universal_actions_validate_for_every_configured_fighter_without_hitbox_data() {
    let profiles = FighterProfiles::default();
    let mut checked = 0;
    for kind in 0..crate::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        if !profiles
            .profile(kind)
            .is_some_and(|p| p.fighter_kind == kind)
        {
            continue;
        }
        let mut catalog = Catalog::parse("[kirby.neutral.everything]\nstart_delay=0\nactions = neutral_air, forward_air, back_air, up_air, down_air, jab, forward_tilt, up_tilt, down_tilt, forward_smash, up_smash, down_smash, neutral_special, side_special, up_special, down_special, dash_attack, shield, roll_forward, roll_backward, spot_dodge, air_dodge, grab").unwrap();
        catalog.entries[0].fighter_kind = kind;
        catalog.validate(&profiles).unwrap();
        checked += 1;
    }
    assert!(checked > 70);
}
#[test]
fn timeline_numeric_keys_are_order_independent_and_duplicates_invalid() {
    let catalog = Catalog::parse("[kirby.roll.custom]\nstart_delay = 7\ntimeout = 200\nspatial_timeout = 15\nactions = dash_attack:3:2\nname = My attack").unwrap();
    let sequence = catalog.entries()[0].sequence;
    assert_eq!(
        (
            sequence.start_delay,
            sequence.timeout,
            sequence.spatial_timeout
        ),
        (7, 200, 15)
    );
    assert_eq!(sequence.actions()[0], input(0, [1.0, 0.0], 3, true));
    assert_eq!(sequence.actions()[1], input(MAPPER_A, [1.0, 0.0], 2, true));
    assert!(
        Catalog::parse("[kirby.roll.custom]\nstart_delay=1\nstart_delay=2\nactions=jab").is_err()
    );
}
#[test]
fn timeline_file_menus_require_explicit_delays_and_have_no_code_fallback() {
    assert!(Catalog::parse("[kirby.neutral.custom]\nactions=jab")
        .unwrap_err()
        .contains("requires start_delay"));
    assert!(Catalog::parse("[kirby.neutral.custom]\nstart_delay=0\nactions=code:nair").is_err());
    let catalog = Catalog::parse("[kirby.neutral.first]\nstart_delay=0\ndefault=true\nactions=jab\n[kirby.neutral.second]\nstart_delay=2\ndefault=true\nactions=up_special").unwrap();
    assert!(catalog
        .validate(&FighterProfiles::default())
        .unwrap_err()
        .contains("multiple defaults"));
}

#[test]
fn timeline_bounds_unknown_names_and_nonfinite_axes_are_rejected() {
    for actions in [
        "up_special:0",
        "input:a:NaN:0:1",
        "input:a:2:0:1",
        "press:bad:2",
        "jab,,jab",
        "cstick:0:1:256",
        "unknown",
        "walk:away_from_opponent:5:0.5:2",
    ] {
        assert!(
            Catalog::parse(&format!(
                "[kirby.neutral.custom]\nstart_delay=0\nactions={actions}"
            ))
            .is_err(),
            "{actions}"
        );
    }
    let long = vec!["jab"; MAX_ACTIONS + 1].join(",");
    assert!(Catalog::parse(&format!(
        "[kirby.neutral.custom]\nstart_delay=0\nactions={long}"
    ))
    .is_err());
    assert!(Catalog::parse(
        "[kirby.neutral.custom]\nstart_delay=0\nactions=jab\n[kirby.neutral.custom]\nstart_delay=0\nactions=up_special"
    )
    .is_err());
}
/// Regression test for validation of the complete deployed catalog.
#[test]
fn timeline_deployment_validates_all_recipes() {
    let catalog = Catalog::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/legacy_sequences.txt"
    )))
    .unwrap();
    let lucina = catalog
        .tuning
        .get(&crate::fighters::fighter_kinds::LUCINA)
        .unwrap();
    assert!(crate::assistance::counter::Config::for_fighter(
        crate::fighters::fighter_kinds::LUCINA,
        *lucina
    )
    .is_some());
    let gamewatch = catalog
        .tuning
        .get(&crate::fighters::fighter_kinds::MR_GAME_AND_WATCH)
        .unwrap();
    assert_eq!(
        gamewatch.0[crate::fighters::fighter_tuning::REFLECT_DEFAULT],
        Some(1.0)
    );
    assert!(crate::fighters::game_and_watch::Config::for_fighter(
        crate::fighters::fighter_kinds::MR_GAME_AND_WATCH,
        *gamewatch
    )
    .is_some());
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
}

#[test]
fn mode_swap_assignments_keep_authored_slots_and_independent_r3_choices() {
    let source = "[kirby.dpad_up.swap]\nname=My swap\nbuiltin=l_mode_swap\ndefault=true\n[kirby.r3.explicit]\nname=My R3\nbuiltin=normal\n";
    let catalog = Catalog::parse(source).unwrap();
    assert_eq!(catalog.entries()[0].slot, PresetSlot::DpadUp);
    assert_eq!(catalog.entries()[0].choice, "swap");
    assert_eq!(catalog.entries()[0].name.as_deref(), Some("My swap"));
    assert!(catalog.entries()[0].default);
    assert_eq!(catalog.entries()[1].slot, PresetSlot::R3);
    catalog.validate(&FighterProfiles::default()).unwrap();
}

#[test]
fn excess_templates_are_rejected_before_recipe_allocation() {
    let source = (0..=MAX_TEMPLATES)
        .map(|i| format!("[template.t{i}]\nactions=a\n"))
        .collect::<String>();
    assert_eq!(
        Catalog::parse(&source).unwrap_err(),
        "at most 64 generic templates are allowed"
    );
    assert_eq!(
        Catalog::parse("[template.t]\nstart_delay=0\nactions=a\n")
            .unwrap()
            .templates
            .len(),
        1
    );
}

#[test]
fn word_normalization_preserves_aliases_without_fragment_allocations() {
    assert_eq!(parser::words_id("  UP-B\t  10 Frames \n"), "up_b_10_frames");
    assert_eq!(parser::words_id("\u{2003}ÉCOLE - テスト"), "École___テスト");
    assert_eq!(parser::words_id(&" \t".repeat(100_000)), "");
}

#[test]
fn universal_duplicate_keys_remain_case_insensitive() {
    assert!(Catalog::parse("[universal.settings]\nfoo=1\nFOO=2\n")
        .unwrap_err()
        .contains("duplicate universal key foo"));
}

#[test]
fn reaction_schema_rejects_retired_events_controls_and_spot_punish_mode() {
    use crate::assistance::reaction_rules::{Rule, Trigger};
    for event in Trigger::ALL {
        let source = format!("{}:30:12", event.token());
        let rule = Rule::parse(&source).unwrap();
        assert_eq!(rule.token(), source);
    }
    for event in [
        "roll",
        "roll_cross",
        "roll_vulnerable",
        "roll_cross_vulnerable",
        "shield_hit",
        "grab_dodged",
        "ledge_regrab",
        "spot_dodge",
        "shield_hit_vulnerable",
        "grab_dodged_vulnerable",
        "spot_dodge_any",
    ] {
        assert!(Rule::parse(&format!("{event}:30:12")).is_err());
        assert!(Rule::parse(&format!("{event}:any:0:30:12:any:1")).is_err());
    }
    for event in Trigger::ALL {
        assert!(Rule::parse(&format!("{}:grounded:0:30:12:any:1", event.token())).is_err());
        assert!(Rule::parse(&format!(
            "{}:grounded:0:30:12:any:1:toggle_x",
            event.token()
        ))
        .is_err());
    }
    for geometry in ["NaN:12", "30:inf", "-1:12", "101:12", "30:-1", "30:101"] {
        assert!(Rule::parse(&format!("auto_roll:{geometry}")).is_err());
    }
    assert!(crate::config::button_bindings::Mode::from_token("spot_punish").is_none());
    assert!(Catalog::parse("[kirby.x.old]\nmode=spot_punish\nactivation=toggle\n").is_err());
}

#[test]
fn shipped_fighter_reactions_have_known_startup() {
    use crate::fighters::fighter_profiles::FighterProfiles;
    use crate::assistance::{opening::Contact, reaction_rules::Trigger};
    use crate::shared::observations::gameplay::{GameplayContext, Opponent};

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../deployment/ultimate/kirby_assist");
    let shared = std::fs::read_to_string(root.join("configs.toml")).unwrap();
    crate::config::document::parse(&shared).unwrap();
    crate::config::document::appearance(&shared).unwrap();
    let profiles = FighterProfiles::default();
    let mut fighters = std::collections::BTreeSet::new();
    let mut missing = Vec::new();
    for item in std::fs::read_dir(root.join("fighters")).unwrap() {
        let path = item.unwrap().path();
        if !path.extension().is_some_and(|ext| ext == "toml") { continue; }
        let text = std::fs::read_to_string(&path).unwrap();
        toml_format::validate_owner(&text, path.file_stem().unwrap().to_str()).unwrap();
        let catalog = Catalog::parse_toml(&text).unwrap();
        catalog.validate(&profiles).unwrap();
        let kind = catalog.entries()[0].fighter_kind;
        assert!(fighters.insert(kind), "duplicate fighter in {path:?}");
        let grab = profiles.profile(kind).unwrap().grab.grab.shield_startup;
        for trigger in Trigger::ALL {
            if trigger.token() == "off" { continue; }
            let mut matches = catalog.entries().iter().filter(|e| e.sequence.reaction.trigger == trigger);
            let entry = matches.next().unwrap_or_else(|| panic!("{path:?} lacks {}", trigger.token()));
            assert!(matches.next().is_none(), "duplicate {} in {path:?}", trigger.token());
            let context = GameplayContext { gameplay: true, can_jump: true, facing: 1.,
                status: crate::fighters::native_states::status::WAIT, ..Default::default() };
            let enemy = Opponent { position: [5., 0.], ..Default::default() };
            let contact = Contact::reaction_recipe(&entry.sequence, kind,
                (grab > 0).then_some(f32::from(grab)), context, enemy);
            if contact.startup.is_none() {
                missing.push(entry.table_name());
            }
        }
    }
    assert_eq!(fighters.len(), profiles.all_profiles().count());
    missing.sort();
    assert!(missing.is_empty(), "unknown automatic startup {missing:?}");
}

#[test]
fn markers_validate_and_save_roundtrip() {
    let source="[yoshi.neutral.test]\nstart_delay=0\nactions=if_facing_ledge, drift:saved_ledge:0.25:4, end_facing, if_back_to_ledge, walk:away_from_ledge:4:0.3, end_facing";
    let c = Catalog::parse(source).unwrap();
    let s = c.entries()[0].sequence;
    let saved = persist::update(source, 5, PresetSlot::Neutral, "test", s, false).unwrap();
    assert_eq!(Catalog::parse(&saved).unwrap().entries()[0].sequence, s);
    for actions in [
        "end_facing",
        "if_facing_ledge, a",
        "if_facing_ledge, if_back_to_ledge, a, end_facing, end_facing",
    ] {
        assert!(Catalog::parse(&format!(
            "[yoshi.neutral.test]\nstart_delay=0\nactions={actions}"
        ))
        .is_err());
    }
}

#[test]
fn named_templates_are_inert_bounded_and_survive_organizing_and_saving() {
    let source="[universal.settings]\nenabled=true\n[template.shield]\nname=Quick shield\nstart_delay=0\nactions=input:zr:0:0:4\n[kirby.neutral.test]\nstart_delay=0\nactions=jab:2\n";
    let c = Catalog::parse(source).unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c.templates.len(), 1);
    assert_eq!(c.templates[0].id, "shield");
    assert_eq!(c.templates[0].name, "Quick shield");
    let organized = layout::organize(source).unwrap();
    let again = Catalog::parse(&organized).unwrap();
    assert_eq!(again.templates, c.templates);
    let updated = persist::update(
        source,
        6,
        PresetSlot::Neutral,
        "test",
        c.entries()[0].sequence,
        false,
    )
    .unwrap();
    assert_eq!(Catalog::parse(&updated).unwrap().templates, c.templates);
    c.validate(&FighterProfiles::default()).unwrap();
}
#[test]
fn templates_cannot_activate_modes_reactions_or_defaults_and_reject_duplicate_ids() {
    for value in [
        "default=true",
        "while_held=true",
        "reaction=auto_roll:30:12",
        "mode=auto_tech",
        "builtin=normal",
    ] {
        assert!(
            Catalog::parse(&format!(
                "[template.bad]\nstart_delay=0\nactions=jab\n{value}\n"
            ))
            .is_err(),
            "{value}"
        );
    }
    assert!(Catalog::parse(
        "[template.a]\nstart_delay=0\nactions=jab\n[template.a]\nstart_delay=0\nactions=grab\n"
    )
    .is_err());
    assert!(Catalog::parse("[template.a.b]\nstart_delay=0\nactions=jab\n").is_err());
    let text = (0..=MAX_TEMPLATES)
        .map(|i| format!("[template.test_{i}]\nstart_delay=0\nactions=jab\n"))
        .collect::<String>();
    assert!(Catalog::parse(&text)
        .unwrap_err()
        .contains("generic templates"));
}
