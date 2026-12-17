#![allow(unexpected_cfgs, dead_code)]
// Compile the production menu adapter without the Switch/ImGui runtime.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::config::settings::AssistSettings;
use std::sync::{Mutex, OnceLock};
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<kirby_assist_core::sequence_config::SequenceLibrary>> =
    OnceLock::new();
static SEQUENCES_UPDATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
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
// Own adapter/preferences and view suites while leaving save I/O to menu_save_io.
macro_rules! owned_menu_tests {
    (adapter; $($items:item)*) => { $($items)* };
    (view; $($items:item)*) => { $($items)* };
    (save; $($items:item)*) => {};
}

#[path = "../../../src/live/settings_menu.rs"]
mod live_menu;
mod game_reader {
    pub const PROJECTILE_CAPABILITIES_AVAILABLE: bool = false;
}
#[path = "../../../src/live/settings_menu/view.rs"]
mod menu_view;

#[test]
fn flat_pages_include_fighter_groups_and_logs_without_hold_to_enter() {
    use kirby_assist_core::settings_menu::{MenuSelection, MENU_STICK_CLICK};
    use kirby_assist_core::shared::native_input::*;
    let profiles = FighterProfiles::default();
    let profile = profiles.profile(6).unwrap();
    let presets = &profile.menu_options;
    let mut selection = MenuSelection::new(presets);
    selection.set_training_category(0);
    selection.menu_hidden = false;
    selection.input(0, presets);
    selection.input(MAPPER_ZL, presets);
    assert_eq!(selection.training_category, 0, "pages require held L");
    for page in MenuSelection::PAGE_ORDER {
        selection.input(MAPPER_L, presets);
        while selection.training_category != page {
            let mask = selection.input(MAPPER_L | MAPPER_ZR, presets);
            assert_ne!(mask & MAPPER_ZR, 0);
            selection.input(MAPPER_L, presets);
        }
        assert_eq!(selection.training_category, page);
        assert!(!selection.training_tab_focus);
    }
    selection.set_training_category(MenuSelection::BATTLE_LOG_CATEGORY);
    let snapshot = menu_view::build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.battle_logs);
    assert!(snapshot.values.is_empty());
    for step in 1..=MenuSelection::BATTLE_LOG_SECTIONS.len() {
        selection.input(MAPPER_L, presets);
        selection.input(MAPPER_L | MAPPER_DPAD_DOWN, presets);
        assert!(selection.battle_log_scroll > 0);
        selection.input(MAPPER_L, presets);
        selection.input(MAPPER_L | MAPPER_DPAD_RIGHT, presets);
        assert_eq!(selection.battle_log_section, step - 1);
        selection.input(MAPPER_L, presets);
        selection.input(MAPPER_L | MENU_STICK_CLICK, presets);
        selection.input(MAPPER_L, presets);
        let report = step % MenuSelection::BATTLE_LOG_SECTIONS.len();
        for _ in 0..report {
            selection.input(MAPPER_L | MAPPER_DPAD_DOWN, presets);
            selection.input(MAPPER_L, presets);
        }
        selection.input(MAPPER_L | MENU_STICK_CLICK, presets);
        selection.input(MAPPER_L, presets);
        assert_eq!(selection.battle_log_section, report);
        assert_eq!(selection.battle_log_scroll, 0);
        assert!(selection.battle_logs_page());
    }
    selection.input(MAPPER_L, presets);
    selection.input(MAPPER_L | MENU_STICK_CLICK, presets);
    selection.input(MAPPER_L, presets);
    assert_eq!(selection.menu_action_cursor, Some(0));
    selection.input(MAPPER_L | MAPPER_DPAD_UP, presets);
    selection.input(MAPPER_L, presets);
    selection.input(MAPPER_L | MENU_STICK_CLICK, presets);
    selection.input(MAPPER_L, presets);
    assert!(selection.menu_action_cursor.is_none(), "Back dismisses actions");
}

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
        layout: kirby_assist_core::shared::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [false; 2], training: false,
    };
    menu.input(input);
    assert!(menu.test_view_revision().is_some());
    input.buttons = kirby_assist_core::shared::native_input::MAPPER_MINUS;
    input.physical = input.buttons;
    menu.input(input);
    assert_ne!(menu.consumed & input.buttons, 0);
    assert!(!menu.ledge_held);
    input.fighter_kind = Some(5);
    input.buttons = 0;
    input.physical = 0;
    menu.begin_match();
    menu.input(input);
    menu.end_match();
    input.fighter_kind = None;
    menu.input(input);
    assert!(menu.test_view_revision().is_some());
    input.buttons = kirby_assist_core::shared::native_input::MAPPER_MINUS;
    input.physical = input.buttons;
    menu.input(input);
    assert_ne!(menu.consumed & input.buttons, 0);
    assert!(!menu.ledge_held);
}

#[test]
fn live_adapter_keeps_fighter_assists_available_across_all_menu_categories() {
    use kirby_assist_core::shared::native_input::MAPPER_L;
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    use kirby_assist_core::shared::native_input::MAPPER_A;
    use kirby_assist_core::shared::native_input::MAPPER_B;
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
            layout: kirby_assist_core::shared::native_input::ControlLayout::Default,
            base: AssistSettings::default(), mash_default: true, grab_default: true,
            tech_default: true, damage_defaults: [true, true], training: true,
        })
    };
    sample(&mut menu, 0);
    sample(&mut menu, MAPPER_MINUS);
    sample(&mut menu, 0);
    let config = kirby_assist_core::live_input::LiveConfig::default();
    let posture = menu.posture_modes(&config);
    let reflect = menu.reflect_config(6).is_some();
    let damage = menu.damage_sticks(6, [false, false]);
    for _ in 0..8 {
        sample(&mut menu, MAPPER_L);
        assert!(!sample(&mut menu, MAPPER_L | MAPPER_ZR), "navigation must not cancel manual tools");
        assert_eq!(menu.gameplay_buttons() & MAPPER_ZR, 0, "page switch cannot signal shield");
        assert!(menu.ledge_held);
        assert!(menu.auto_tech(false));
        assert!(menu.grab_dodge_enabled());
        assert_eq!(menu.posture_modes(&config), posture);
        assert_eq!(menu.reflect_config(6).is_some(), reflect);
        assert_eq!(menu.damage_sticks(6, [false, false]), damage);
        sample(&mut menu, 0);
        sample(&mut menu, MAPPER_ZR);
        assert_ne!(menu.gameplay_buttons() & MAPPER_ZR, 0, "manual shield still works");
        sample(&mut menu, 0);
        sample(&mut menu, MAPPER_A | MAPPER_B);
        assert_eq!(menu.consumed & (MAPPER_A | MAPPER_B), 0);
    }
}


#[test]
fn inherited_damage_defaults_invalidate_content_only_when_changed() {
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
        available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
        fighter_kind: Some(6), buttons: 0, physical: 0,
        layout: kirby_assist_core::shared::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: true, grab_default: true,
        tech_default: true, damage_defaults: [false; 2], training: true,
    };
    menu.input(input);
    let initial = menu.test_view_revision();
    input.damage_defaults = [true, false];
    menu.input(input);
    let changed = menu.test_view_revision();
    assert_ne!(changed, initial, "changed inherited DI must refresh displayed content");
    menu.input(input);
    assert_eq!(menu.test_view_revision(), changed, "unchanged defaults must not rebuild every poll");
}
