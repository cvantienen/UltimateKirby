use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::sequence_config::{Action, Catalog, SequenceLibrary};
use kirby_assist_core::settings_menu::MenuSelection;
use kirby_assist_core::fighters::fighter_data::{self, RecoveryObservation};
use kirby_assist_core::shared::timing::motion_hash;
#[test]
fn roster_has_exact_kinds_stats_and_gap_preserving_move_facts() {
    let all = fighter_data::all();
    assert_eq!(all.len(), 90);
    assert!(all.windows(2).all(|p| p[0].kind < p[1].kind));
    for p in all {
        assert!(p.numeric_stat("weight.weight").is_some(), "{}", p.name);
        assert!(
            p.numeric_stat("walkspeed.walkspeed").is_some(),
            "{}",
            p.name
        );
        assert!(p.moves.len() >= 10);
        for m in &p.moves {
            for s in &m.active {
                assert!(s.first > 0 && s.first <= s.last);
            }
            if m.whiff_eligible {
                assert!(m.total.unwrap() > m.last_active().unwrap());
            }
        }
    }
    let kirby = fighter_data::fighter(6).unwrap();
    assert!(
        kirby.move_for_motion(motion_hash("attack_s3_hi")).is_none(),
        "an angled variant must not inherit neutral-angle timing by guesswork"
    );
    let yoshi = fighter_data::fighter(5).unwrap();
    assert_eq!(kirby.numeric_stat("weight.weight"), Some(79.0));
    assert_eq!(yoshi.numeric_stat("airspeed.airspeed"), Some(1.344));
    let bair = yoshi.move_for_motion(motion_hash("attack_air_b")).unwrap();
    assert_eq!(
        bair.active
            .iter()
            .map(|s| (s.first, s.last))
            .collect::<Vec<_>>(),
        vec![(11, 11), (14, 14), (18, 19)]
    );
    assert_eq!(bair.landing_lag, Some(11));
    assert!(fighter_data::fighter(-1).is_none());
    assert!(fighter_data::fighter(0x4d).is_none());
    assert!(fighter_data::fighter(0x77).is_none()); // Random, never Kirby fallback.
}

#[test]
fn fighter_data_is_available_independent_of_match_role() {
    for (kind, expected_name) in [
        (0, "mario"),
        (6, "kirby"),
        (36, "squirtle"),
        (43, "olimar"),
        (81, "piranha_plant"),
        (93, "sora"),
    ] {
        let data = fighter_data::fighter(kind).unwrap();
        assert_eq!(data.name, expected_name);
        assert!(std::ptr::eq(fighter_data::fighter(kind).unwrap(), data));
    }
}

#[test]
fn ordinary_grab_lookup_uses_each_fighters_own_data_including_dlc() {
    for fighter in fighter_data::all() {
        for status in [
            kirby_assist_core::fighters::native_states::CATCH,
            kirby_assist_core::fighters::native_states::CATCH_DASH,
            kirby_assist_core::fighters::native_states::CATCH_TURN,
        ] {
            assert!(
                fighter_data::ordinary_grab(fighter.kind, status).is_some(),
                "missing ordinary grab status {status:#x} for {}",
                fighter.name
            );
        }
    }
    assert_eq!(
        fighter_data::ordinary_grab(6, kirby_assist_core::fighters::native_states::CATCH),
        Some(fighter_data::GrabReference {
            first: 6,
            last: 7,
            reach: Some(12.5),
        })
    );
    assert_eq!(
        fighter_data::ordinary_grab(43, kirby_assist_core::fighters::native_states::CATCH)
            .unwrap()
            .first,
        12
    );
    assert_eq!(
        fighter_data::ordinary_grab(82, kirby_assist_core::fighters::native_states::CATCH_DASH),
        Some(fighter_data::GrabReference {
            first: 8,
            last: 9,
            reach: None,
        }),
        "Joker must not inherit Kirby's dash-grab timing"
    );
    assert!(fighter_data::ordinary_grab(82, kirby_assist_core::fighters::native_states::ESCAPE).is_none());
    assert!(fighter_data::ordinary_grab(0x77, kirby_assist_core::fighters::native_states::CATCH).is_none());
}
#[test]
fn recovery_rejects_contact_active_hits_cancel_and_changed_animations() {
    let m = fighter_data::fighter(6)
        .unwrap()
        .move_for_motion(motion_hash("attack_lw4"))
        .unwrap();
    let o = RecoveryObservation {
        motion: motion_hash("attack_lw4"),
        status: kirby_assist_core::fighters::native_states::status::ATTACK_LW4,
        grounded: true,
        frame: 20.0,
        rate: 1.0,
        end: 50.0,
        cancel: 0.0,
        can_cancel: false,
        active_attack: false,
        registered_contact: false,
        vulnerable: true,
    };
    assert_eq!(m.recovery(o), Some(30.0));
    assert_eq!(
        m.recovery(RecoveryObservation { rate: 0.5, ..o }),
        Some(60.0)
    );
    assert_eq!(
        m.recovery(RecoveryObservation { cancel: 40.0, ..o }),
        Some(20.0)
    );
    for bad in [
        RecoveryObservation { frame: 19.0, ..o },
        RecoveryObservation {
            registered_contact: true,
            ..o
        },
        RecoveryObservation {
            active_attack: true,
            ..o
        },
        RecoveryObservation {
            can_cancel: true,
            ..o
        },
        RecoveryObservation {
            grounded: false,
            ..o
        },
        RecoveryObservation {
            vulnerable: false,
            ..o
        },
        RecoveryObservation { end: 100.0, ..o },
        RecoveryObservation { cancel: 19.0, ..o },
        RecoveryObservation { rate: 0.0, ..o },
        RecoveryObservation {
            status: kirby_assist_core::fighters::native_states::status::ATTACK_LW4_START,
            ..o
        },
    ] {
        assert_eq!(m.recovery(bad), None);
    }
}

#[test]
fn registered_profiles_preserve_availability_without_a_second_identity_table() {
    let profiles = FighterProfiles::default();
    let enabled = AssistSettings { enabled: true, ..Default::default() };
    let disabled = AssistSettings { enabled: false, ..Default::default() };
    for profile in profiles.all_profiles() {
        assert!(profile.apply(enabled).enabled, "{}", profile.name);
        assert!(!profile.apply(disabled).enabled);
        assert_eq!(profile.apply(enabled).fighter_kind, profile.fighter_kind);
    }
    for kind in (-1..=119).filter(|&kind| profiles.profile(kind).is_none()) {
        let mut unknown = profiles.profile(6).unwrap().clone();
        unknown.fighter_kind = kind;
        assert!(!unknown.apply(enabled).enabled, "unknown kind {kind}");
        assert!(!profiles.settings_for_fighter(Some(kind), enabled).enabled);
    }
}

#[test]
fn both_native_aegis_identities_enable_their_own_editable_menus_without_inherited_attacks() {
    let profiles = FighterProfiles::default();
    profiles.validate().unwrap();
    let mut source = String::new();
    for name in ["pyra", "mythra"] {
        for slot in ["neutral", "jump", "roll", "attack", "drop"] {
            source.push_str(&format!("[{name}.{slot}.editable]\nstart_delay=0\ndefault=true\nactions=wait:0\n"));
        }
    }
    let file = Catalog::parse(&source).unwrap();
    file.validate(&profiles).unwrap();
    let library = SequenceLibrary::from_catalog(file);
    for (kind, name, startup) in [
        (90, "pyra", 7),
        (91, "mythra", 6),
    ] {
        let profile = profiles.profile(kind).expect("playable form must exist");
        assert_eq!(profile.name, name);
        assert_eq!(profile.fighter_data().unwrap().name, name);
        let base = profile.apply(AssistSettings {
            enabled: true,
            ..Default::default()
        });
        assert!(base.enabled);
        assert_eq!(base.fighter_kind, kind);
        assert_eq!(profile.grab.grab.standing_startup, startup);
        assert_eq!(profile.grab.grab.standing_range, 12.);
        let selected = library.for_fighter(kind);
        assert_eq!(selected.len(), 5);
        assert!(selected
            .entries()
            .iter()
            .all(|e| e.fighter_kind == kind && e.fighter == name));
        let mut menu = MenuSelection::new(&profile.menu_options);
        menu.load_saved_recipes(&profile.menu_options, &selected, kind);
        let settings = menu.settings(&profile.menu_options, base);
        for slot in 0..5 {
            assert_eq!(
                settings.sequence_overrides[slot].unwrap().actions(),
                &[Action::Wait(0)]
            );
        }
        assert!(!menu
            .resolve_reactions(&profile.menu_options)
            .unwrap()
            .has_simple_events());

    }
}
