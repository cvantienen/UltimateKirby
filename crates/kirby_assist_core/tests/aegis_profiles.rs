//! Playable registrations are distinct from read-only DLC reference records.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::fighters::game_and_watch as projectile_reflect;
use kirby_assist_core::sequence_config::Action;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::sequence_config::SequenceLibrary;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::settings_menu::MenuSelection;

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
    let file = Catalog::parse(include_str!(
        "fixtures/legacy_sequences.txt"
    ))
    .unwrap();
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
        assert!(
            !projectile_reflect::supports(kind),
            "swap/foresight must not be treated as a reflector"
        );
    }
}
