//! Compile the production startup adapter on the host, without SD or hooks.
#![allow(dead_code)]
use kirby_assist_core::{fighters::fighter_profiles::FighterProfiles, sequence_config::Catalog};
struct HostState {
    presentation: PresentationState,
    combat: CombatState,
}
struct CombatState {
    reactions: kirby_assist_core::assistance::reaction_rules::Runtime,
}
struct PresentationState {
    settings_menu: Option<settings_menu::SettingsMenu>,
}
static STATE: std::sync::Mutex<HostState> = std::sync::Mutex::new(HostState {
    presentation: PresentationState { settings_menu: None },
    combat: CombatState { reactions: kirby_assist_core::assistance::reaction_rules::Runtime::new() },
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
    pub fn recover_saved_file() {
        panic!("host startup tests must not access the SD card")
    }
    pub fn missing_saved_file(error: &std::io::Error) -> bool {
        error.kind() == std::io::ErrorKind::NotFound
            || error.raw_os_error() == Some(0x202)
            || error.kind() == std::io::ErrorKind::Other && error.to_string() == "Result code: 514"
    }
}
macro_rules! skyline_log { ($($arg:tt)*) => { println!($($arg)*) }; }
#[path = "../../kirby_assist/src/live/config.rs"]
mod config;

#[test]
fn constructor_and_saved_binding_validation_fit_a_small_loader_stack() {
    std::thread::Builder::new().stack_size(64 * 1024).spawn(|| {
        let mut profiles = FighterProfiles::default();
        profiles.validate().unwrap();
        let saved = "[kirby.y.saved]\nstart_delay=0\ndefault=false\nactions='short_hop,wait:12,neutral_air'\n\
                     [yoshi.dpad_up.swap]\nbuiltin='l_mode_swap'\n";
        let catalog = Catalog::parse_toml(saved).unwrap();
        profiles.add_sequence_choices(&catalog).unwrap();
        profiles.validate().unwrap();
        assert!(profiles.profile(6).is_some());
        assert!(profiles.profile(5).is_some());
        assert_eq!((0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT).filter(|kind|profiles.profile(*kind).is_some()).count(),90);
    }).unwrap().join().unwrap();
}

#[test]
fn roster_sized_toml_catalog_loads_on_the_config_worker_stack() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            kirby_assist_core::fighters::fighter_data::initialize().unwrap();
            kirby_assist_core::fighters::fighter_data::prepare_grab_references().unwrap();
            let mut profiles = FighterProfiles::default();
            let mut catalog = Catalog::default();
            let mut expected = 0;
            for profile in profiles.all_profiles() {
                let name = profile.name;
                let mut source = format!("[{name}.settings]\nshield_forecast = 4\n");
                for slot in ["neutral", "jump", "roll", "attack", "drop"] {
                    for i in 0..5 {
                        source.push_str(&format!(
                            "[{name}.{slot}.option_{i}]\nstart_delay = {i}\nactions = \"shield:4,grab\"\n"
                        ));
                        expected += 1;
                    }
                }
                let document = Catalog::parse_fighter_toml(&source, name).unwrap();
                catalog.merge(document).unwrap();
            }
            assert!(expected > 2000);
            assert_eq!(catalog.len(), expected);
            catalog.validate(&profiles).unwrap();
            profiles.add_sequence_choices(&catalog).unwrap();
            profiles.validate().unwrap();
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn saved_button_defaults_are_independent_for_every_fighter() {
    use kirby_assist_core::fighters::fighter_profiles::{presets::PresetSlot, PROFILE_NAMES};
    use kirby_assist_core::settings_menu::MenuSelection;

    let profiles = FighterProfiles::default();
    let mut catalog = Catalog::default();
    for &name in PROFILE_NAMES {
        let saved = format!(r#"
[{name}.dpad_up.first]
default = true
start_delay = 0
actions = "wait:1"

[{name}.y.second]
default = true
start_delay = 0
actions = "wait:2"

[{name}.dpad_left.third]
default = true
start_delay = 0
actions = "wait:3"

[{name}.dpad_right.fourth]
default = true
start_delay = 0
actions = "wait:4"
"#);
        let invalid = saved.replace(".dpad_up.first]", ".y.first]");
        let duplicate = Catalog::parse_fighter_toml(&invalid, name).unwrap();
        let error = duplicate.validate(&profiles).unwrap_err();
        assert!(error.contains("multiple defaults"), "{name}: {error}");
        catalog.merge(Catalog::parse_fighter_toml(&saved, name).unwrap()).unwrap();
    }
    catalog.validate(&profiles).unwrap();
    for profile in profiles.all_profiles() {
        let presets = &profile.menu_options;
        let mut menu = MenuSelection::new(presets);
        menu.load_saved_recipes(presets, &catalog, profile.fighter_kind);
        menu.input(0, presets);
        assert!(menu.preview_slot.is_none(), "{} started a preview", profile.name);
        for (slot, id) in [
            (PresetSlot::DpadUp, "first"),
            (PresetSlot::Y, "second"),
            (PresetSlot::DpadLeft, "third"),
            (PresetSlot::DpadRight, "fourth"),
        ] {
            let selected = menu.choice(presets, slot, menu.choices[slot as usize])
                .unwrap_or_else(|| panic!("{}: missing {id}", profile.name));
            assert_eq!(selected.id, id, "{}: wrong default for {slot:?}", profile.name);
            assert!(selected.sequence.mode.is_none(), "{}: unexpected mode for {slot:?}", profile.name);
        }
    }
}
