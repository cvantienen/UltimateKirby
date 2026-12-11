//! File-only menu and reference-data invariants.
use super::*;
use crate::{live_input::LiveConfig, settings_menu::MenuSelection};

impl FighterProfiles {
    pub(crate) fn from_test_file() -> Self {
        let catalog = crate::sequence_config::Catalog::parse(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/legacy_sequences.txt"
        )))
        .unwrap();
        let mut profiles = Self::default();
        profiles.add_sequence_choices(&catalog).unwrap();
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
fn startup_builds_every_fighter_and_five_menus_from_the_file_only() {
    let profiles = FighterProfiles::from_test_file();
    profiles.validate().unwrap();
    for profile in profiles.profiles.values() {
        for list in profile.menu_options.lists.iter().take(5) {
            assert!(!list.options.is_empty(), "{}", profile.name);
            assert!(list.selected < list.options.len());
            assert!(list.options.iter().all(|choice| choice.sequence.len != 0));
        }
    }
}
#[test]
fn non_ledge_numeric_settings_cannot_override_selected_file_scheduling() {
    for (key, value) in [
        ("ledge_nair_hit_lead_frames", "19"),
        ("ledge_stone_startup_frames", "13"),
        ("ledge_stone_hit_lead_frames", "1"),
    ] {
        let source = format!("ledge_trap=true\n{key}={value}");
        assert_eq!(
            LiveConfig::parse(&source).unwrap_err(),
            format!("invalid config line 2: {key}={value}")
        );
    }
    let config = LiveConfig::parse("ledge_trap=true").unwrap();
    let profiles = FighterProfiles::from_test_file();
    let profile = profiles
        .profile(crate::fighters::fighter_kinds::KIRBY)
        .unwrap();
    let menu = MenuSelection::new(&profile.menu_options);
    let a = menu.settings(&profile.menu_options, profile.apply(config.assist));
    let b = menu.settings(
        &profile.menu_options,
        profile.apply(AssistSettings {
            enabled: true,
            ..AssistSettings::default()
        }),
    );
    assert_eq!(a.sequence_overrides, b.sequence_overrides);
}
#[test]
fn file_menu_rebuild_replaces_removed_sections_instead_of_retaining_choices() {
    let mut profiles = FighterProfiles::from_test_file();
    let file =
        crate::sequence_config::Catalog::parse("[kirby.neutral.only]\nstart_delay=2\nactions=jab")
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
fn retired_ledge_timing_keys_are_rejected_in_older_config_files() {
    for key in [
        "ledge_nair_hit_lead_frames",
        "ledge_stone_hit_lead_frames",
        "ledge_stone_startup_frames",
        "ledge_drop_request_timeout_frames",
        "ledge_roll_hit_window_frames",
        "ledge_grab_buffer_frames",
        "ledge_getup_attack",
    ] {
        assert_eq!(
            LiveConfig::parse(&format!("# saved setting\n{key}=retired")).unwrap_err(),
            format!("invalid config line 2: {key}=retired")
        );
    }
}

#[test]
fn invalid_fighter_grab_data_fails_before_hooks_install() {
    let mut catalog = FighterProfiles::default();
    catalog
        .profiles
        .get_mut(&crate::fighters::fighter_kinds::KIRBY)
        .unwrap()
        .grab
        .grab
        .standing_range = f32::NAN;
    assert!(catalog.validate().is_err());
}

#[test]
fn profile_grab_facts_follow_the_matching_reference_row() {
    let profiles = FighterProfiles::default();

    for profile in profiles.profiles.values() {
        let grab_data = profile.grab.grab;

        if let Some(reference) = crate::fighters::fighter_data::ordinary_grab(
            profile.fighter_kind,
            crate::fighters::native_states::CATCH,
        ) {
            assert_eq!(
                grab_data.standing_startup, reference.first,
                "{}",
                profile.name
            );
            assert_eq!(
                grab_data.standing_active_frames,
                reference.last - reference.first + 1,
                "{}",
                profile.name
            );
            assert_eq!(
                grab_data.standing_range,
                reference.reach.unwrap_or(0.0),
                "{}",
                profile.name
            );
        }

        for (status, reference_frame, profile_frame) in [
            (
                crate::fighters::native_states::CATCH_DASH,
                crate::fighters::fighter_data::ordinary_grab(
                    profile.fighter_kind,
                    crate::fighters::native_states::CATCH_DASH,
                ),
                grab_data.dash_startup,
            ),
            (
                crate::fighters::native_states::CATCH_TURN,
                crate::fighters::fighter_data::ordinary_grab(
                    profile.fighter_kind,
                    crate::fighters::native_states::CATCH_TURN,
                ),
                grab_data.pivot_startup,
            ),
        ] {
            if let Some(reference) = reference_frame {
                assert_eq!(
                    profile_frame, reference.first,
                    "{} status {status:#x}",
                    profile.name
                );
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
