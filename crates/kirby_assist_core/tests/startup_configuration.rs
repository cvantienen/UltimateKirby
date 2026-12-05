//! Compile the production startup adapter on the host, without SD or hooks.
#![allow(dead_code)]
struct HostState {
    presentation: PresentationState,
}
struct PresentationState {
    settings_menu: Option<settings_menu::SettingsMenu>,
}
static STATE: std::sync::Mutex<HostState> = std::sync::Mutex::new(HostState {
    presentation: PresentationState { settings_menu: None },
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
#[path = "../../../src/live/config.rs"]
mod config;

#[test]
fn retired_auto_duck_setting_requires_migration_regardless_of_value() {
    use kirby_assist_core::live_input::LiveConfig;

    assert!(!LiveConfig::parse("auto_tech = false").unwrap().controls.auto_tech);
    for value in ["true", "false", "maybe"] {
        let error = LiveConfig::parse(&format!(
            "auto_tech = false\n\n# saved setting\nkirby_auto_duck = {value}"
        )).unwrap_err();
        assert_eq!(error, "line 4: retired configuration kirby_auto_duck; remove it or migrate to a supported fighter-specific recipe");
    }
}
