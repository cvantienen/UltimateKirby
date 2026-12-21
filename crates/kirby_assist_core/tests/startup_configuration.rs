//! Compile the production startup adapter on the host, without SD or hooks.
#![allow(dead_code)]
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
