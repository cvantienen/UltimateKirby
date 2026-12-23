//! Compile the production startup adapter on the host, without SD or hooks.
#![allow(dead_code)]
use kirby_assist_core::{fighters::fighter_profiles::FighterProfiles, sequence_config::Catalog};
struct HostState {
    presentation: PresentationState,
    combat: CombatState,
}
struct CombatState {
    reactions: kirby_assist_core::policies::reaction_rules::Runtime,
}
struct PresentationState {
    settings_menu: Option<settings_menu::SettingsMenu>,
}
static STATE: std::sync::Mutex<HostState> = std::sync::Mutex::new(HostState {
    presentation: PresentationState { settings_menu: None },
    combat: CombatState { reactions: kirby_assist_core::policies::reaction_rules::Runtime::new() },
});
mod logging {
    pub fn retain_startup(message: &str) {
        assert!(message.contains("original catalog preserved"));
        assert!(message.contains("kirby"));
        assert!(message.contains("Old swap") && message.contains("My R3"));
    }
}
mod settings_menu {
    #[derive(Default)]
    pub struct SettingsMenu;
    impl SettingsMenu {
        pub fn load_appearance(&mut self) {
            panic!("host startup tests must not access the SD card")
        }
    }
    pub fn recover_saved_file() -> Result<(), String> {
        panic!("host startup tests must not access the SD card")
    }
    pub fn missing_saved_file(error: &std::io::Error) -> bool {
        error.kind() == std::io::ErrorKind::NotFound
            || error.raw_os_error() == Some(0x202)
            || error.kind() == std::io::ErrorKind::Other && error.to_string() == "Result code: 514"
    }
}
macro_rules! skyline_log { ($($arg:tt)*) => { println!($($arg)*) }; }
#[path = "../../../src/live/config.rs"]
mod config;

#[test]
fn retired_auto_duck_setting_is_rejected_regardless_of_value() {
    use kirby_assist_core::live_input::LiveConfig;

    assert!(!LiveConfig::parse("auto_tech = false").unwrap().controls.auto_tech);
    for value in ["true", "false", "maybe"] {
        let error = LiveConfig::parse(&format!(
            "auto_tech = false\n\n# saved setting\nkirby_auto_duck = {value}"
        )).unwrap_err();
        assert_eq!(error, format!("invalid config line 4: kirby_auto_duck = {value}"));
    }
}

#[test]
fn constructor_and_saved_binding_validation_fit_a_small_loader_stack() {
    std::thread::Builder::new().stack_size(64 * 1024).spawn(|| {
        let mut profiles = FighterProfiles::default();
        profiles.validate().unwrap();
        let saved = "[kirby.y.saved]\nstart_delay=0\ndefault=false\nactions=short_hop,wait:12,neutral_air\n[yoshi.dpad_up.mode]\nmode=auto_tech\nactivation=toggle\n";
        let catalog = Catalog::parse(saved).unwrap();
        profiles.add_sequence_choices(&catalog).unwrap();
        profiles.validate().unwrap();
        assert!(profiles.profile(6).is_some());
        assert!(profiles.profile(5).is_some());
        assert_eq!((0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT).filter(|kind|profiles.profile(*kind).is_some()).count(),90);
    }).unwrap().join().unwrap();
}

#[test]
fn full_deployment_catalog_loads_on_the_temporary_config_worker_stack() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            kirby_assist_core::fighters::fighter_data::initialize().unwrap();
            kirby_assist_core::fighters::fighter_data::prepare_grab_references().unwrap();
            let catalog = Catalog::parse(include_str!(
                "fixtures/legacy_sequences.txt"
            ))
            .unwrap();
            assert!(catalog.len() > 1000);
            let mut profiles = FighterProfiles::default();
            profiles.add_sequence_choices(&catalog).unwrap();
            profiles.validate().unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn bowser_dpad_up_and_y_defaults_are_independent_and_not_legacy_modes() {
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    use kirby_assist_core::settings_menu::MenuSelection;
    const SAVED: &str = "[bowser.dpad_up.grab]\nname=Grab\nstart_delay=0\ndefault=true\nactions=check:enemy_within:45:0,drift:opponent:1:1,opponent_input:r:0:0:1\n[bowser.y.menu_custom]\nname=Neutral air dodge\nstart_delay=0\ndefault=true\nground_only=false\nactions=wait:1,shield:1\n[bowser.dpad_left.saved]\nstart_delay=0\ndefault=true\nactions=b:4\n[bowser.dpad_right.saved]\nstart_delay=0\ndefault=true\nactions=side_special:4\n";
    // Putting Grab under Y is the configuration mistake found in the repo.
    let invalid = SAVED.replace("bowser.dpad_up.grab", "bowser.y.grab");
    assert!(Catalog::parse(&invalid)
        .unwrap()
        .validate(&FighterProfiles::default())
        .unwrap_err()
        .contains("multiple defaults"));
    std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| {
            let catalog = Catalog::parse(SAVED).unwrap();
            let mut profiles = FighterProfiles::default();
            profiles.add_sequence_choices(&catalog).unwrap();
            let presets = profiles.profile(15).unwrap().menu_options;
            let mut menu = MenuSelection::new(&presets);
            menu.input(0, &presets);
            assert!(menu.preview_slot.is_none());
            for (slot, id) in [
                (PresetSlot::DpadUp, "grab"),
                (PresetSlot::Y, "menu_custom"),
                (PresetSlot::DpadLeft, "saved"),
                (PresetSlot::DpadRight, "saved"),
            ] {
                let list = presets.list(slot);
                let selected = &list.options[menu.choices[slot as usize]];
                assert_eq!(selected.id, id);
                assert!(selected.sequence.mode.is_none());
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
