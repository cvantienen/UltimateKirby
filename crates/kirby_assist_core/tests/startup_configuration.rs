//! Compile the production startup adapter on the host, without SD or hooks.
#![allow(dead_code)]
struct HostState {
    settings_menu: Option<settings_menu::SettingsMenu>,
}
static STATE: std::sync::Mutex<HostState> = std::sync::Mutex::new(HostState {
    settings_menu: None,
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
}
#[path = "../../../src/live/config.rs"]
mod config;

#[test]
fn retired_auto_duck_setting_is_inert_and_validated() {
    use kirby_assist_core::live_input::LiveConfig;

    let expected = format!("{:?}", LiveConfig::parse("auto_tech = false").unwrap());
    for value in ["true", "false"] {
        let config =
            LiveConfig::parse(&format!("auto_tech = false\nkirby_auto_duck = {value}")).unwrap();
        assert_eq!(format!("{config:?}"), expected);
    }
    let error = LiveConfig::parse("kirby_auto_duck = maybe").unwrap_err();
    assert!(error.contains("invalid config line 1"));
}
