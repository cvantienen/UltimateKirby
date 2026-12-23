// Included at the crate root so the adapter resolves its production parent paths.
use kirby_assist_core::config::settings::AssistSettings;
use std::sync::{Mutex, OnceLock};
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<kirby_assist_core::sequence_config::SequenceLibrary>> =
    OnceLock::new();
static MASTER_IN_MATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct HostState {
    presentation: PresentationState,
}
struct PresentationState {
    menu_battle_active: bool,
    settings_menu: Option<live_menu::SettingsMenu>,
}
static STATE: Mutex<HostState> = Mutex::new(HostState {
    presentation: PresentationState {
        menu_battle_active: false,
        settings_menu: None,
    },
});
fn settings_for_fighter(_: Option<i32>, base: AssistSettings) -> AssistSettings {
    base
}
