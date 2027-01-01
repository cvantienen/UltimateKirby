//! File-only menu and reference-data invariants.
use super::*;
use crate::settings_menu::MenuSelection;

impl FighterProfiles {
    pub(crate) fn with_ledge_recipes() -> Self {
        let mut source = String::new();
        for &name in PROFILE_NAMES {
            for slot in ["neutral", "jump", "roll", "attack", "drop"] {
                source.push_str(&format!("[{name}.{slot}.first]\nstart_delay=2\nactions='shield:4,grab'\n"));
                source.push_str(&format!("[{name}.{slot}.second]\nstart_delay=1\nactions='jab'\n"));
            }
        }
        Self::with_catalog(&crate::sequence_config::Catalog::parse_toml(&source).unwrap())
    }

    pub(crate) fn with_catalog(catalog: &crate::sequence_config::Catalog) -> Self {
        let mut profiles = Self::default();
        profiles.add_sequence_choices(catalog).unwrap();
        profiles
    }
}

#[test]
fn individual_profile_modules_preserve_public_identities() {
    for (profile, name, kind) in [
        (kirby::profile(), "kirby", kirby::FIGHTER_KIND),
        (sonic::profile(), "sonic", sonic::FIGHTER_KIND),
        (
            captain::profile(),
            "captain_falcon",
            crate::fighters::fighter_kinds::CAPTAIN_FALCON,
        ),
        (
            ice_climbers_nana::profile(),
            "ice_climbers_nana",
            crate::fighters::fighter_kinds::ICE_CLIMBERS_NANA,
        ),
        (pyra::profile(), "pyra", pyra::FIGHTER_KIND),
        (mythra::profile(), "mythra", mythra::FIGHTER_KIND),
        (
            sora::profile(),
            "sora",
            crate::fighters::fighter_kinds::SORA,
        ),
    ] {
        assert_eq!(profile.name, name);
        assert_eq!(profile.fighter_kind, kind);
        assert_eq!(profile.grab, FighterGrabData::from_kind(kind));
    }
}

#[test]
fn registered_fighters_have_no_embedded_options_or_scheduling_fallback() {
    let profiles = FighterProfiles::default();
    assert_eq!(profiles.profiles.len(), 90);
    profiles.validate().unwrap();
    for profile in profiles.profiles.values() {
        assert!(profile
            .menu_options
            .lists
            .iter()
            .all(|list| list.options.is_empty()));
        assert!(
            profile
                .apply(AssistSettings {
                    enabled: true,
                    ..AssistSettings::default()
                })
                .enabled
        );
    }
}
#[test]
fn all_profiles_expose_only_the_supplied_ledge_recipes() {
    let profiles = FighterProfiles::with_ledge_recipes();
    profiles.validate().unwrap();
    for profile in profiles.profiles.values() {
        for list in profile.menu_options.lists.iter().take(5) {
            assert_eq!(list.options.len(), 2, "{}", profile.name);
            assert!(list.selected < list.options.len());
            assert!(list.options.iter().all(|choice| choice.sequence.len != 0));
        }
    }
}
#[test]
fn file_menu_rebuild_replaces_removed_sections_instead_of_retaining_choices() {
    let mut profiles = FighterProfiles::with_ledge_recipes();
    let file =
        crate::sequence_config::Catalog::parse_toml("[kirby.neutral.only]\nstart_delay=2\nactions='jab'")
            .unwrap();
    profiles.add_sequence_choices(&file).unwrap();
    let kirby = profiles
        .profile(crate::fighters::fighter_kinds::KIRBY)
        .unwrap();
    assert_eq!(kirby.menu_options.lists[0].options.len(), 1);
    assert_eq!(kirby.menu_options.lists[0].options[0].id, "only");
    assert!(kirby.menu_options.lists[1].options.is_empty());
    assert!(profiles
        .profile(crate::fighters::fighter_kinds::YOSHI)
        .unwrap()
        .menu_options
        .lists
        .iter()
        .all(|list| list.options.is_empty()));
}
#[test]
fn malformed_reactions_never_become_profile_or_refreshed_menu_defaults() {
    use crate::sequence_config::{Catalog, SequenceLibrary};
    use presets::PresetSlot;

    let malformed = "[kirby.neutral.invalid]\nstart_delay=0\ndefault=true\nreaction='unknown'\nactions='input:a:0:0:4'\n";
    let mut stale_profiles = FighterProfiles::default();
    let stale_catalog = Catalog::parse_toml(&malformed.replace("reaction='unknown'\n", "")).unwrap();
    stale_profiles.add_sequence_choices(&stale_catalog).unwrap();
    let stale = &stale_profiles.profile(6).unwrap().menu_options;
    for manual in ["", "[kirby.neutral.manual]\nstart_delay=0\ndefault=true\nactions='shield:4'\n"] {
        let source = format!("{malformed}{manual}");
        let (catalog, warnings) = Catalog::parse_toml_for_startup(&source).unwrap();
        assert_eq!(warnings.len(), 1);
        assert!(catalog.find(6, PresetSlot::Neutral, "invalid").is_none());
        let library = SequenceLibrary::from_catalog(catalog);
        let saved = library.for_fighter(6);
        assert_eq!(saved, Catalog::parse_toml(manual).unwrap());
        let mut profiles = FighterProfiles::default();
        profiles.add_sequence_choices(&saved).unwrap();
        let profile = profiles.profile(6).unwrap();
        let options = profile.menu_options.list(PresetSlot::Neutral).options;
        assert!(options.iter().all(|choice| choice.id != "invalid"));
        let mut startup = MenuSelection::new(&profile.menu_options);
        let mut refreshed = MenuSelection::new(stale);
        refreshed.load_saved_recipes(stale, &saved, 6);
        let expected = saved.find(6, PresetSlot::Neutral, "manual");
        for (menu, presets) in [(&mut startup, &profile.menu_options), (&mut refreshed, stale)] {
            let resolved = menu.settings(presets, AssistSettings::default());
            assert_eq!(resolved.sequence_overrides[PresetSlot::Neutral as usize], expected);
            assert_ne!(menu.choice(presets, PresetSlot::Neutral,
                menu.choices[PresetSlot::Neutral as usize]).unwrap().id, "invalid");
            menu.resolve_reactions(presets).unwrap();
        }
        assert!(Catalog::parse_toml(&source).is_err());
    }
}

#[test]
fn every_registered_fighter_requires_a_matching_profile_and_valid_grab_data() {
    let mut catalog = FighterProfiles::default();
    for &name in PROFILE_NAMES {
        let kind = profile_kind(name).unwrap();
        let mut removed = catalog.profiles.remove(&kind).unwrap();
        assert!(catalog.validate().is_err(), "{name}");
        let reach = removed.grab.grab.standing_range;
        removed.grab.grab.standing_range = f32::NAN;
        catalog.profiles.insert(kind, removed);
        assert!(catalog.validate().is_err(), "{name}");
        catalog.profiles.get_mut(&kind).unwrap().grab.grab.standing_range = reach;
    }
    catalog.validate().unwrap();
}

#[test]
fn profile_grab_facts_follow_the_matching_reference_row() {
    use crate::fighters::{
        fighter_data::ordinary_grab,
        native_states::{CATCH, CATCH_DASH, CATCH_TURN},
    };
    let profiles = FighterProfiles::default();

    for profile in profiles.profiles.values() {
        let grab_data = profile.grab.grab;

        for (status, startup) in [
            (CATCH, grab_data.standing_startup),
            (CATCH_DASH, grab_data.dash_startup),
            (CATCH_TURN, grab_data.pivot_startup),
        ] {
            let Some(reference) = ordinary_grab(profile.fighter_kind, status) else { continue };
            assert_eq!(startup, reference.first, "{} status {status:#x}", profile.name);
            if status == CATCH {
                assert_eq!(grab_data.standing_active_frames, reference.last - reference.first + 1, "{}", profile.name);
                assert_eq!(grab_data.standing_range, reference.reach.unwrap_or(0.), "{}", profile.name);
            }
        }

        let reference_shield_grab = profile
            .fighter_data()
            .and_then(|reference| reference.stat("outofshield.grabpostshieldstun"))
            .and_then(|frame| frame.parse::<u8>().ok())
            .filter(|frame| (1..=120).contains(frame));
        if let Some(reference_frame) = reference_shield_grab {
            assert_eq!(
                grab_data.shield_startup, reference_frame,
                "{}",
                profile.name
            );
        }
    }

    assert!(profiles.profile(-1).is_none());
    assert!(profiles
        .profile(crate::fighters::fighter_kinds::PLAYABLE_KIND_COUNT)
        .is_none());
}

use crate::fighters::capabilities::{supports, Capability};
#[test]
fn registered_fighters_only_expose_the_two_confirmed_followups_on_kirby() {
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        for capability in [Capability::FairFollowup, Capability::TripFollowup] {
            assert_eq!(supports(kind, capability), kind == crate::fighters::fighter_kinds::KIRBY);
        }
    }
}

#[test]
fn counter_windows_use_the_defensive_start_and_require_an_unambiguous_down_special() {
    use crate::assistance::autopilot_guard::counter_window;
    for profile in FighterProfiles::default().all_profiles() {
        let startup = match profile.name {
            "incineroar" => Some(3.),
            "lucario" | "littlemac" => Some(5.),
            "marth" | "lucina" => Some(6.),
            "shulk" | "corrin" | "palutena" => Some(7.),
            "roy" | "chrom" | "greninja" | "bayonetta" => Some(8.),
            "ike" => Some(9.),
            _ => None,
        };
        let kind = profile.fighter_kind;
        assert_eq!(supports(kind, Capability::DownSpecialCounter), startup.is_some(), "{}", profile.name);
        for delay in [0., 1.5, 12.] {
            assert_eq!(counter_window(kind, delay), startup.map(|s| 0.0..=s + delay + 10.), "{}", profile.name);
        }
        for delay in [-1., f32::NAN, 12.01] {
            assert!(counter_window(kind, delay).is_none());
        }
    }
    assert!(counter_window(-1, 0.).is_none());
}
