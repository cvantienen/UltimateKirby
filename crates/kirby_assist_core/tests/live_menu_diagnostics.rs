#![allow(unexpected_cfgs, dead_code)]
// Compile the production menu adapter without the Switch/ImGui runtime.
use kirby_assist_core::{fighter_profiles::FighterProfiles, settings::AssistSettings};
use std::sync::{Mutex, OnceLock};
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<kirby_assist_core::sequence_config::SequenceLibrary>> =
    OnceLock::new();
static SEQUENCES_UPDATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static MASTER_IN_MATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct HostState {
    menu_battle_active: bool,
    settings_menu: Option<live_menu::SettingsMenu>,
}
static STATE: Mutex<HostState> = Mutex::new(HostState {
    menu_battle_active: false,
    settings_menu: None,
});
fn settings_for_fighter(_: Option<i32>, base: AssistSettings) -> AssistSettings {
    base
}
#[path = "../../../src/diagnostics/performance.rs"]
mod performance;
static CONFIGS: Mutex<Vec<kirby_assist_core::diagnostics::modes::Configuration>> =
    Mutex::new(Vec::new());
mod calibration {
    pub fn clear() {}
}
mod logging {
    static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    pub fn observe(training: bool) {
        crate::performance::observe(training);
    }
    pub fn toggle() {
        ACTIVE.fetch_xor(true, std::sync::atomic::Ordering::AcqRel);
    }
    pub fn active() -> bool {
        ACTIVE.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn write_configuration(config: kirby_assist_core::diagnostics::modes::Configuration) {
        super::CONFIGS.lock().unwrap().push(config);
    }
}
#[path = "../../../src/live/settings_menu.rs"]
mod live_menu;

#[test]
fn scene_menu_opens_before_a_fighter_and_survives_match_exit_without_gameplay_scope() {
    let _save_guard = live_menu::save_test_guard();
    PROFILES.get_or_init(|| {
        let catalog = kirby_assist_core::sequence_config::Catalog::parse(
            "[kirby.jump.first]\nstart_delay=0\nactions=short_hop\n[kirby.jump.second]\nstart_delay=0\nactions=nair\n",
        ).unwrap();
        let mut profiles = FighterProfiles::default();
        profiles.add_sequence_choices(&catalog).unwrap();
        profiles
    });
    let mut menu = live_menu::SettingsMenu::default();
    let mut input = live_menu::MenuInput {
        available: true, gameplay: false, bindings_blocked: true, safety_jump: false,
        fighter_kind: None, buttons: 0, physical: 0,
        layout: kirby_assist_core::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [false; 2], training: false,
    };
    menu.input(input);
    assert!(menu.test_view_revision().is_some());
    assert!(logging::active(), "recording starts enabled outside battles");
    input.buttons = kirby_assist_core::native_input::MAPPER_MINUS;
    input.physical = input.buttons;
    menu.input(input);
    assert_ne!(menu.consumed & input.buttons, 0);
    assert!(!menu.ledge_held);
    assert!(menu.diagnostic_selection(6).is_none());
    use kirby_assist_core::native_input::MAPPER_L;
    // Open Categories through the action menu, then select Logs.
    use kirby_assist_core::native_input::{MAPPER_DPAD_LEFT, MAPPER_DPAD_DOWN, MAPPER_DPAD_RIGHT};
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    for buttons in [0, MAPPER_L | MAPPER_DPAD_LEFT | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MAPPER_DPAD_DOWN,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_RIGHT, 0, MAPPER_L | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_LEFT | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MAPPER_DPAD_DOWN,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MAPPER_DPAD_DOWN,
        0, MAPPER_L | MENU_STICK_CLICK] {
        input.buttons = buttons;
        input.physical = buttons;
        menu.input(input);
    }
    assert!(!logging::active(), "Logs toggle pauses recording outside battles");
    menu.input(input);
    assert!(!logging::active(), "held A must not toggle again");
    for buttons in [0, MAPPER_L | MAPPER_DPAD_LEFT | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MAPPER_DPAD_DOWN,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MAPPER_DPAD_DOWN,
        0, MAPPER_L | MENU_STICK_CLICK] {
        input.buttons = buttons;
        input.physical = buttons;
        menu.input_retained_presentation(input);
    }
    assert!(logging::active(), "retained presentation also services recording controls");
    use kirby_assist_core::ledge_trap::DPAD_DOWN;
    use kirby_assist_core::manual_controls::DPAD_RIGHT;
    for buttons in [0, MAPPER_L | MAPPER_DPAD_LEFT | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MAPPER_DPAD_DOWN,
        0, MAPPER_L | MAPPER_DPAD_DOWN, 0, MAPPER_L | MENU_STICK_CLICK,
        0, MAPPER_L | MAPPER_DPAD_LEFT, 0, MAPPER_L | MAPPER_DPAD_LEFT,
        0, MAPPER_L | MAPPER_DPAD_LEFT,
        0, MAPPER_L | MENU_STICK_CLICK] {
        input.buttons = buttons;
        input.physical = buttons;
        menu.input(input);
    }
    // Assists starts at Auto reflect; select the final read-only delay label.
    let mut rows = kirby_assist_core::settings_menu::MenuSelection::new(
        &kirby_assist_core::fighter_profiles::presets::MenuPresets::EMPTY,
    );
    rows.set_training_category(3);
    let delay_index = rows.display_rows().iter().copied()
        .filter(|row| rows.row_visible(*row))
        .position(|row| row == kirby_assist_core::settings_menu::MenuRow::TestLatency)
        .unwrap();
    for _ in 0..delay_index {
        for buttons in [0, MAPPER_L | DPAD_DOWN] {
            input.buttons = buttons;
            input.physical = buttons;
            menu.input(input);
        }
    }
    for buttons in [0, MAPPER_L | DPAD_RIGHT] {
        input.buttons = buttons;
        input.physical = buttons;
        menu.input(input);
    }
    assert_eq!(performance::test_latency(), Some(0), "manual diagnostic label works outside Training");
    for buttons in [0, MAPPER_L | DPAD_RIGHT] {
        input.buttons = buttons;
        input.physical = buttons;
        menu.input_retained_presentation(input);
    }
    assert_eq!(performance::test_latency(), Some(1), "retained menu publishes the label too");
    input.fighter_kind = Some(5);
    input.buttons = 0;
    input.physical = 0;
    menu.begin_match();
    menu.input(input);
    menu.end_match();
    input.fighter_kind = None;
    menu.input(input);
    assert!(menu.test_view_revision().is_some());
    input.buttons = kirby_assist_core::native_input::MAPPER_MINUS;
    input.physical = input.buttons;
    menu.input(input);
    assert_ne!(menu.consumed & input.buttons, 0);
    assert!(!menu.ledge_held);
}

#[test]
fn live_adapter_keeps_fighter_assists_available_across_all_menu_categories() {
    use kirby_assist_core::native_input::{MAPPER_L, MAPPER_MINUS, MAPPER_ZR, MAPPER_A, MAPPER_B};
    let _save_guard = live_menu::save_test_guard();
    PROFILES.get_or_init(|| {
        let catalog = kirby_assist_core::sequence_config::Catalog::parse(
            "[kirby.jump.first]\nstart_delay=0\nactions=short_hop\n[kirby.jump.second]\nstart_delay=0\nactions=nair\n",
        ).unwrap();
        let mut profiles = FighterProfiles::default();
        profiles.add_sequence_choices(&catalog).unwrap();
        profiles
    });
    let mut menu = live_menu::SettingsMenu::default();
    let sample = |menu: &mut live_menu::SettingsMenu, buttons| {
        menu.input(live_menu::MenuInput {
            available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
            fighter_kind: Some(6), buttons, physical: buttons,
            layout: kirby_assist_core::native_input::ControlLayout::Default,
            base: AssistSettings::default(), mash_default: true, grab_default: true,
            tech_default: true, damage_defaults: [true, true], training: true,
        })
    };
    sample(&mut menu, 0);
    sample(&mut menu, MAPPER_MINUS);
    sample(&mut menu, 0);
    let posture = menu.posture_modes();
    let reflect = menu.reflect_config(6).is_some();
    let damage = menu.damage_sticks(6, [false, false]);
    for _ in 0..8 {
        sample(&mut menu, MAPPER_L);
        assert!(!sample(&mut menu, MAPPER_L | MAPPER_ZR), "navigation must not cancel manual tools");
        assert!(menu.ledge_held);
        assert!(menu.auto_tech(false));
        assert!(menu.grab_dodge_enabled());
        assert_eq!(menu.posture_modes(), posture);
        assert_eq!(menu.reflect_config(6).is_some(), reflect);
        assert_eq!(menu.damage_sticks(6, [false, false]), damage);
        sample(&mut menu, 0);
        sample(&mut menu, MAPPER_A | MAPPER_B);
        assert_eq!(menu.consumed & (MAPPER_A | MAPPER_B), 0);
    }
}

#[test]
fn configuration_logs_once_on_entry_and_on_choice_edits_but_not_navigation_or_polls() {
    let _save_guard = live_menu::save_test_guard();
    CONFIGS.lock().unwrap().clear();
    if logging::active() {
        logging::toggle();
    }
    logging::observe(false);
    PROFILES.get_or_init(|| {
        let c=kirby_assist_core::sequence_config::Catalog::parse("[kirby.jump.first]\nstart_delay=0\nactions=short_hop\n[kirby.jump.second]\nstart_delay=0\nactions=nair\n").unwrap();
        let mut profiles=FighterProfiles::default();profiles.add_sequence_choices(&c).unwrap();profiles
    });
    let mut menu = live_menu::SettingsMenu::default();
    let mut sample = |kind, buttons| {
        menu.input(live_menu::MenuInput {
            available: true,
            gameplay: true,
            bindings_blocked: false,
            safety_jump: false,
            fighter_kind: Some(kind),
            buttons,
            physical: buttons,
            layout: kirby_assist_core::native_input::ControlLayout::Default,
            base: AssistSettings::default(),
            mash_default: true,
            grab_default: true,
            tech_default: true,
            damage_defaults: [false; 2],
            training: true,
        });
    };
    sample(6, 0);
    assert!(!logging::active(), "menu must preserve the user's paused recording setting");
    assert!(CONFIGS.lock().unwrap().is_empty());
    logging::toggle();
    logging::observe(true);
    sample(6, 0);
    assert_eq!(CONFIGS.lock().unwrap().len(), 1);
    sample(6, kirby_assist_core::native_input::MAPPER_MINUS);
    sample(6, 0);
    for _ in 0..600 {
        sample(6, 0);
    }
    // Down selects the Jump row; navigation alone does not change options.
    sample(6, kirby_assist_core::native_input::MAPPER_L | kirby_assist_core::ledge_trap::DPAD_DOWN);
    sample(6, kirby_assist_core::native_input::MAPPER_L);
    assert_eq!(CONFIGS.lock().unwrap().len(), 1);
    let before = CONFIGS.lock().unwrap()[0].rows[1];
    sample(6, kirby_assist_core::native_input::MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT);
    sample(6, 0);
    assert_eq!(CONFIGS.lock().unwrap().len(), 2);
    assert_ne!(CONFIGS.lock().unwrap()[1].rows[1], before);
    drop(sample);
    let before = menu.test_view_revision();
    menu.input(live_menu::MenuInput {
        available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
        fighter_kind: Some(6), buttons: 0, physical: 0,
        layout: kirby_assist_core::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [true, false], training: true,
    });
    assert_ne!(menu.test_view_revision(), before, "changed inherited DI must invalidate displayed content");
    let changed = menu.test_view_revision();
    menu.input(live_menu::MenuInput {
        available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
        fighter_kind: Some(6), buttons: 0, physical: 0,
        layout: kirby_assist_core::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [true, false], training: true,
    });
    assert_eq!(menu.test_view_revision(), changed, "unchanged defaults must not rebuild every poll");
    menu.input(live_menu::MenuInput {
        available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
        fighter_kind: Some(5), buttons: 0, physical: 0,
        layout: kirby_assist_core::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [false; 2], training: true,
    });
    let reports = CONFIGS.lock().unwrap();
    assert_eq!(reports.len(), 3);
    assert_eq!(reports[2].fighter, "yoshi");
    assert!(!reports[2].rows[1].is_empty());
    drop(reports);

    let mut input = live_menu::MenuInput {
        available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
        fighter_kind: Some(5), buttons: 0, physical: 0,
        layout: kirby_assist_core::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [false; 2], training: false,
    };
    menu.input(input);
    assert!(logging::active(), "leaving Training must not pause local recording");
    assert!(menu.diagnostic_selection(5).is_some(), "read-only labels remain available during gameplay");
    input.buttons = kirby_assist_core::ledge_trap::DPAD_DOWN;
    input.physical = input.buttons;
    menu.input(input);
    assert_eq!(CONFIGS.lock().unwrap().len(), 3, "unchanged configuration is deduplicated outside Training");
    input.training = true;
    logging::observe(true);
    input.buttons = 0;
    input.physical = 0;
    menu.input(input);
    assert!(logging::active());
    assert!(menu.diagnostic_selection(5).is_some());
    assert!(menu.diagnostic_selection(6).is_none());
    assert_eq!(CONFIGS.lock().unwrap().len(), 3, "Training transition must not duplicate unchanged configuration");
    input.available = false;
    menu.input(input);
    assert!(logging::active(), "unavailable menu must not pause local recording");
    assert!(menu.diagnostic_selection(5).is_none());
    assert_eq!(CONFIGS.lock().unwrap().len(), 3);
    input.available = true;
    input.fighter_kind = None;
    menu.input(input);
    assert!(logging::active(), "missing fighter must not pause local recording");
    assert!(menu.diagnostic_selection(5).is_none());
    input.training = false;
    input.buttons = 0;
    input.physical = 0;
    menu.input(input);
    let count = CONFIGS.lock().unwrap().len();
    input.gameplay = false;
    input.fighter_kind = Some(6);
    menu.input(input);
    assert_eq!(CONFIGS.lock().unwrap().len(), count + 1, "configuration changes are recorded outside battles");
    menu.input(input);
    assert_eq!(CONFIGS.lock().unwrap().len(), count + 1, "unchanged scene configuration stays deduplicated");
}
