//! Training compatibility in both builds: reserve Minus for OUR menu and hand the
//! complete controller back to Training for its own menus/save/record shortcuts.
//! No Training-private state, virtual L press or reduced gameplay config.
use crate::policies::ledge_trap::DPAD_DOWN;
use crate::live_input::LiveConfig;
use crate::manual_controls::DPAD_UP;
use crate::shared::native_input::MAPPER_B;
use crate::shared::native_input::MAPPER_PLUS;
use crate::shared::native_input::MAPPER_ZL;
use crate::shared::native_input::MAPPER_ZR;
use crate::settings_menu::menu_toggle_pressed;
use crate::settings_menu::monitor_chord;

/// Training compatibility applies only when it is installed and in use.
pub fn active(installed: bool, training: bool) -> bool {
    installed && training
}

/// The overlay chord, Plus, or one of `pad_buttons` held with D-pad up/down.
fn shortcut(buttons: u32, pad_buttons: u32) -> bool {
    monitor_chord(buttons)
        || buttons & MAPPER_PLUS != 0
        || buttons & pad_buttons != 0 && buttons & (DPAD_UP | DPAD_DOWN) != 0
}

/// Whether the whole controller belongs to Training this frame: a Training
/// shortcut is held, or an earlier handoff (`already`) has not been ended
/// by a fresh Minus press.
pub fn passthrough(buttons: u32, pressed: u32, already: bool) -> bool {
    // Persist the handoff across releases: a Training menu/recording can stay
    // open after its shortcut is released. Fresh Minus resumes and toggles ours.
    shortcut(buttons, MAPPER_B | MAPPER_ZL | MAPPER_ZR)
        || (already && !menu_toggle_pressed(buttons, pressed))
}

/// Default ZL+Up/Down save/load is momentary. Menus, recording/playback and
/// OS-overlay shortcuts can stay open after release and require a Minus resume.
pub fn sticky_shortcut(buttons: u32) -> bool {
    shortcut(buttons, MAPPER_B | MAPPER_ZR)
}

/// Minus is the shared menu event in every build, including Training.
pub fn policy_buttons(physical: u32) -> u32 {
    physical
}

/// All gameplay features retain the same startup/menu settings in Training.
pub fn settings(config: LiveConfig, _test_mode: bool) -> LiveConfig {
    config
}
