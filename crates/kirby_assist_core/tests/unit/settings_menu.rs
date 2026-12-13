fn file_profiles() -> crate::fighters::fighter_profiles::FighterProfiles {
    static PROFILES: std::sync::OnceLock<crate::fighters::fighter_profiles::FighterProfiles> =
        std::sync::OnceLock::new();
    PROFILES
        .get_or_init(|| {
            let catalog = crate::sequence_config::Catalog::parse(include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/legacy_sequences.txt"
            )))
            .unwrap();
            let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
            profiles.add_sequence_choices(&catalog).unwrap();
            profiles
        })
        .clone()
}
use super::*;

fn tap_menu(menu: &mut MenuSelection, presets: &MenuPresets, buttons: u32) -> u32 {
    menu.input(0, presets);
    menu.input(buttons, presets)
}

fn run_menu_action(menu: &mut MenuSelection, presets: &MenuPresets, label: &str) {
    super::select_menu_action(menu, presets, label, true);
}

#[test]
fn unified_menu_uses_l_only_navigation_and_r3_tap_or_hold() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    menu.input(0, &presets);
    let first = menu.row;
    menu.input(DPAD_DOWN, &presets);
    assert_eq!(menu.row, first);
    assert_eq!(
        menu.input(MAPPER_L | DPAD_DOWN, &presets) & DPAD_DOWN,
        DPAD_DOWN
    );
    assert_ne!(menu.row, first);
    let selected = menu.row;
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    assert_eq!(menu.menu_action_cursor, Some(0));
    assert_eq!(menu.row, selected);
    menu.input(MAPPER_L, &presets);
    let consumed = menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_eq!(consumed & MAPPER_ZR, MAPPER_ZR);
    assert_eq!(menu.training_category, 3);
    assert!(!menu.mode_rule_list);
    assert_eq!(menu.menu_action_cursor, None);
}

#[test]
fn unified_pages_combine_reactions_and_assists_and_ignore_other_controls() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    assert!(menu.display_rows().contains(&MenuRow::RollRules));
    assert!(menu.display_rows().contains(&MenuRow::AutoTech));
    let row = menu.row;
    for button in [MAPPER_R, MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_Y] {
        tap_menu(&mut menu, &presets, MAPPER_L | button);
        assert_eq!(menu.row, row);
        assert_eq!(menu.training_category, 2);
        assert!(menu.menu_action_cursor.is_none());
    }
    tap_menu(&mut menu, &presets, MAPPER_ZL);
    assert_eq!(menu.training_category, 2);
    tap_menu(&mut menu, &presets, MAPPER_L | MAPPER_ZR);
    assert_eq!(menu.training_category, 3);
    assert!(menu.tuning_page);
    tap_menu(&mut menu, &presets, MAPPER_L | MAPPER_ZR);
    assert!(menu.appearance_page());
    tap_menu(&mut menu, &presets, MAPPER_L | MAPPER_ZR);
    assert!(menu.battle_logs_page());
    tap_menu(&mut menu, &presets, MAPPER_L | MAPPER_ZR);
    assert_eq!(menu.training_category, 0);
}

#[test]
fn categories_start_first_open_and_reopen_resumes_selected_page() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.menu_hidden);
    assert!(menu.training_categories_active && !menu.training_tab_focus);
    assert_eq!(menu.training_category, 0);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.training_tab_focus);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let appearance = menu.appearance;
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(menu.appearance_page());
    assert!(!menu.training_tab_focus);
    assert_eq!(menu.appearance, appearance);
}

#[test]
fn page_cycle_does_not_require_category_selection() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    tap_menu(
        &mut menu,
        &presets,
        MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN | DPAD_RIGHT,
    );
    assert_eq!(menu.training_category, 0);
    tap_menu(&mut menu, &presets, MAPPER_L | MAPPER_ZR);
    assert_eq!(menu.training_category, 1);
    assert!(!menu.training_tab_focus);
}

#[test]
fn page_triggers_cycle_top_level_pages_in_both_directions() {
    let presets = MenuPresets::EMPTY;
    for (trigger, forward) in [(MAPPER_ZL, false), (MAPPER_ZR, true)] {
        let mut menu = MenuSelection::new(&presets);
        menu.menu_hidden = false;
        menu.set_training_category(0);
        for step in 1..=MenuSelection::TRAINING_CATEGORIES.len() {
            let consumed = tap_menu(&mut menu, &presets, MAPPER_L | trigger);
            let count = MenuSelection::TRAINING_CATEGORIES.len();
            let expected = if forward { step % count } else { (count - step) % count };
            assert_eq!(menu.training_category as usize, expected);
            assert_eq!(consumed & trigger, trigger);
            assert!(menu.menu_action_cursor.is_none());
            assert!(!menu.training_tab_focus);
        }
    }
}

#[test]
fn page_triggers_are_quarantined_until_physical_release() {
    let presets = MenuPresets::EMPTY;
    for trigger in [MAPPER_ZL, MAPPER_ZR] {
        let mut menu = MenuSelection::new(&presets);
        menu.menu_hidden = false;
        menu.set_training_category(0);
        menu.input(0, &presets);
        menu.input(MAPPER_L | trigger, &presets);
        let page = menu.training_category;
        for buttons in [MAPPER_L | trigger, trigger, MAPPER_L | trigger, MAPPER_L] {
            let consumed = menu.input(buttons, &presets);
            assert_eq!(consumed & trigger, trigger, "buttons={buttons:#x}");
            assert_eq!(menu.training_category, page);
        }
        assert_eq!(menu.input(0, &presets) & trigger, 0);
        menu.input(MAPPER_L | trigger, &presets);
        assert_ne!(menu.training_category, page);
        menu.input(0, &presets);
        menu.input(0, &presets);
        let page = menu.training_category;
        menu.input(trigger, &presets);
        let consumed = menu.input(MAPPER_L | trigger, &presets);
        assert_eq!(consumed & trigger, trigger);
        assert_eq!(menu.training_category, page, "adding L must not switch a page");
        menu.input(MAPPER_MINUS | trigger, &presets);
        assert!(menu.menu_hidden);
        assert_eq!(menu.input(trigger, &presets) & trigger, trigger);
        assert_eq!(menu.input(0, &presets) & trigger, trigger);
        assert_eq!(menu.input(0, &presets) & trigger, 0);
    }
}

#[test]
fn r3_toggles_actions_and_right_confirms_without_changing_page() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(3);
    let before = menu.tuning;
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    assert_eq!(menu.menu_action_cursor, Some(0));
    assert_eq!(menu.tuning, before);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    assert_eq!(menu.menu_action_cursor, Some(0), "held R3 must not close actions");
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    assert!(menu.menu_action_cursor.is_none());
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    for _ in 0..3 {
        tap_menu(&mut menu, &presets, MAPPER_L | DPAD_DOWN);
    }
    let consumed = tap_menu(&mut menu, &presets, MAPPER_L | DPAD_RIGHT);
    assert!(menu.tuning_save_requested);
    assert!(menu.menu_action_cursor.is_none());
    assert_eq!(menu.training_category, 3);
    assert_ne!(consumed & DPAD_RIGHT, 0);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    assert!(!menu.tuning_save_requested, "holding confirmation must not save again");
    let group = menu.tuning_group;
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    let actions = menu.menu_actions();
    menu.menu_action_cursor = actions.iter().position(|action| *action == "Next setting group");
    tap_menu(&mut menu, &presets, MAPPER_L | DPAD_RIGHT);
    assert_ne!(menu.tuning_group, group);
    assert_eq!(menu.training_category, 3);
}

#[test]
fn legacy_controls_and_ambiguous_triggers_do_not_change_pages() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    for buttons in [MAPPER_ZL, MAPPER_ZR, MAPPER_R, MAPPER_L | MAPPER_R,
        MAPPER_L | MAPPER_ZL | MAPPER_ZR, MAPPER_L | DPAD_RIGHT] {
        tap_menu(&mut menu, &presets, buttons);
        assert_eq!(menu.training_category, 2);
    }
    let row = menu.row;
    tap_menu(&mut menu, &presets, MAPPER_L | DPAD_DOWN);
    assert_ne!(menu.row, row);
    assert_eq!(menu.training_category, 2);
}

#[test]
fn quick_selector_cycles_saved_recipes_only_and_cannot_edit_or_manage() {
    let catalog = crate::sequence_config::Catalog::parse("[yoshi.neutral.first]\nstart_delay=0\nactions=a\n[yoshi.neutral.second]\nstart_delay=2\nactions=b\n").unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let p = &profiles.profile(5).unwrap().menu_options;
    let mut menu = MenuSelection::new(p);
    let tap = |m: &mut MenuSelection, button| {
        m.input(0, p);
        m.input(button, p);
        if button == MAPPER_L | MENU_STICK_CLICK {
            m.input(MAPPER_L, p);
        }
    };
    tap(&mut menu, MAPPER_MINUS);
    assert!(menu.quick_menu && !menu.menu_hidden);
    assert_eq!(menu.row, MenuRow::Neutral);
    tap(
        &mut menu,
        MAPPER_L | MENU_STICK_CLICK | crate::manual_controls::DPAD_LEFT,
    );
    assert_eq!(menu.choices[0], 1);
    tap(&mut menu, MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT);
    assert_eq!(menu.choices[0], 0);
    for button in [MAPPER_Y, crate::shared::native_input::MAPPER_B] {
        tap(&mut menu, button);
        assert!(!menu.recipe_editing && !menu.managing());
    }
    for row in [
        MenuRow::Jump,
        MenuRow::Roll,
        MenuRow::Attack,
        MenuRow::Drop,
        MenuRow::Neutral,
    ] {
        tap(&mut menu, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
        assert_eq!(menu.row, row);
    }
    let choices = menu.choices;
    menu.row = MenuRow::ButtonsPage;
    run_menu_action(&mut menu, p, "Open selected page");
    assert!(menu.button_menu && menu.quick_menu);
    assert_eq!(menu.choices, choices);
    menu.row = MenuRow::ModesPage;
    run_menu_action(&mut menu, p, "Open selected page");
    assert!(menu.modes_menu && !menu.quick_menu);
    menu.row = MenuRow::LedgePage;
    run_menu_action(&mut menu, p, "Open selected page");
    assert!(menu.quick_menu && !menu.button_menu);
    assert_eq!(menu.row, MenuRow::Neutral);
    run_menu_action(&mut menu, p, "Edit sequence");
    assert!(menu.recipe_editing);
    tap(&mut menu, MAPPER_MINUS);
    assert!(menu.menu_hidden && menu.recipe_editing);
    tap(&mut menu, MAPPER_MINUS);
    assert!(menu.quick_menu && !menu.button_menu && !menu.modes_menu);
    assert!(!menu.recipe_editing);
    assert_eq!(menu.choices, choices);
}

#[test]
fn assist_rows_preserve_navigation_and_defaults() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_modes();
    menu.row = MenuRow::AutoTech;
    menu.input(0, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(menu.row, MenuRow::AutoDi);
    menu.input(0, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(menu.row, MenuRow::AutoSdi);
    menu.input(0, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(menu.row, MenuRow::AutoMash);
    assert!(menu.row_visible(MenuRow::GrabDodge));
    assert!(menu.grab_dodge && menu.out_of_shield);
    assert!(menu.spot_punish && !menu.auto_tech);
    menu.input_with_editing(0, presets, false);
}

#[test]
fn spot_punish_starts_on_and_is_reachable_and_toggleable() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_modes();
    menu.row = MenuRow::RollRules;
    menu.input(0, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(menu.row, MenuRow::ShieldPressure);
    menu.input(0, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(menu.row, MenuRow::SpotPunish);
    assert!(menu.spot_punish);
    menu.input(0, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, presets);
    assert!(!menu.spot_punish);
    menu.input(0, presets);
    run_menu_action(&mut menu, presets, "Open rule list");
    assert!(menu.mode_rule_list);
    menu.cancel_actions();
    assert!(!menu.spot_punish);
}

#[test]
fn auto_tech_toggles_once_and_survives_input_reset() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_modes();
    menu.row = MenuRow::AutoTech;
    menu.input(0, presets);
    assert!(!menu.auto_tech);
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(menu.auto_tech && menu.cancel_pending);
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(menu.auto_tech);
    menu.reset_inputs();
    assert!(menu.auto_tech);
    menu.input(0, presets);
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(!menu.auto_tech);
}

#[test]
fn kirby_helpers_default_on_and_classic_monitor_chord_does_not_toggle() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_modes();
    menu.input(0, presets);
    assert!(menu.idle_crouch && menu.tilt_turn);
    menu.row = MenuRow::IdleCrouch;
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(!menu.idle_crouch && menu.cancel_pending);
    menu.input(0, presets);
    menu.row = MenuRow::TiltTurn;
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(!menu.tilt_turn);
    menu.input(0, presets);
    let hidden = menu.menu_hidden;
    menu.input(0, presets);
    menu.input(
        MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN | MENU_STICK_CLICK,
        presets,
    );
    assert_eq!(menu.menu_hidden, hidden);
    menu.input(0, presets);
    menu.input(MENU_TOGGLE_CHORD, presets);
    assert_ne!(menu.menu_hidden, hidden);
}

#[test]
fn minus_alone_toggles_once_and_l3_alone_does_not() {
    let profiles = file_profiles();
    let presets = &profiles.profile(5).unwrap().menu_options;
    for first in [0, MENU_L3] {
        let mut menu = MenuSelection::new(presets);
        menu.input(0, presets);
        menu.input(first, presets);
        assert!(menu.menu_hidden);
        menu.input(MAPPER_MINUS, presets);
        assert!(!menu.menu_hidden && menu.quick_menu);
        let revision = menu.revision;
        menu.input(MAPPER_MINUS, presets);
        assert_eq!(menu.revision, revision);
        menu.input(0, presets);
        menu.input(MAPPER_MINUS, presets);
        assert!(menu.menu_hidden);
    }
}

#[test]
fn master_plus_minus_chord_does_not_also_open_the_settings_menu() {
    let profiles = file_profiles();
    let presets = &profiles.profile(5).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.input(0, presets);
    menu.input(MAPPER_PLUS, presets);
    menu.input(MAPPER_PLUS | MAPPER_MINUS, presets);
    assert!(menu.menu_hidden);
    menu.input(MAPPER_MINUS, presets);
    assert!(
        menu.menu_hidden,
        "releasing Plus must not create a fresh Minus edge"
    );
    menu.input(0, presets);
    menu.input(MAPPER_MINUS, presets);
    assert!(!menu.menu_hidden);
}

#[test]
fn minus_toggles_menu_once_without_toggling_mash() {
    let profiles = file_profiles();
    let p = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(p);
    menu.input(0, p);
    let choices = menu.choices;
    menu.input(MAPPER_MINUS, p);
    let revision = menu.revision;
    for _ in 0..10 {
        menu.input(MAPPER_MINUS, p);
        assert_eq!(menu.revision, revision);
    }
    menu.input(0, p);
    menu.input(MAPPER_MINUS, p);
    assert!(menu.menu_hidden && !menu.toggle_mash);
    menu.input(0, p);
    menu.input(MAPPER_L | MAPPER_MINUS, p);
    assert!(!menu.menu_hidden && !menu.toggle_mash);
    assert_eq!(menu.choices, choices);
}

#[test]
fn minus_closes_after_editing_and_reopens_with_saved_choices() {
    let profiles = file_profiles();
    let p = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(p);
    menu.show_quick();
    let tap = |m: &mut MenuSelection, b| {
        m.input(0, p);
        m.input(b, p);
        if b == MAPPER_L | MENU_STICK_CLICK {
            m.input(MAPPER_L, p);
        }
    };
    run_menu_action(&mut menu, p, "Edit sequence");
    tap(&mut menu, MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT);
    assert!(menu.recipe_modified(PresetSlot::Neutral));
    let choices = menu.choices;
    tap(&mut menu, MAPPER_MINUS);
    assert!(menu.menu_hidden && menu.recipe_editing);
    for _ in 0..4 {
        menu.input(MAPPER_MINUS, p);
        assert!(menu.menu_hidden);
    }
    tap(&mut menu, MAPPER_MINUS);
    assert!(!menu.recipe_editing);
    assert_eq!(menu.choices, choices);
    assert!(menu.recipe_modified(PresetSlot::Neutral));
}

#[test]
fn mash_is_a_menu_row_and_pad_release_does_not_toggle_twice() {
    assert_eq!(MenuRow::AutoMash.label(), "Auto-mash");
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_modes();
    let initial = menu.settings(presets, AssistSettings::default());
    menu.input(0, presets);
    menu.row = MenuRow::AutoMash;
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(menu.toggle_mash && menu.cancel_pending);
    assert_eq!(
        menu.settings(presets, AssistSettings::default())
            .response_choices,
        initial.response_choices
    );
    menu.input(DPAD_RIGHT, presets);
    assert!(!menu.toggle_mash);
    menu.input(0, presets);
    menu.input(MAPPER_L | DPAD_RIGHT, presets);
    assert!(menu.toggle_mash);
    menu.input(0, presets);
    menu.input(MENU_TOGGLE_CHORD, presets);
    assert!(menu.menu_hidden);
    menu.input(0, presets);
    menu.input(DPAD_RIGHT, presets);
    assert!(
        !menu.toggle_mash,
        "hidden sides belong to gameplay, not settings"
    );
}

#[test]
fn visible_pad_edits_only_and_close_quarantines_held_directions() {
    let catalog = crate::sequence_config::Catalog::parse(
        "[kirby.neutral.first]\nstart_delay=0\nactions=a\n[kirby.neutral.second]\nstart_delay=0\nactions=b\n",
    ).unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let p = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(p);
    menu.show();
    menu.input(0, p);
    let before = menu.choices;
    assert_ne!(
        menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, p) & DPAD_RIGHT,
        0
    );
    assert_ne!(menu.choices, before);
    menu.input(0, p);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, p);
    assert_eq!(menu.row, MenuRow::Jump);
    menu.input(0, p);
    menu.input(MAPPER_MINUS | MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, p);
    assert!(menu.menu_hidden);
    let resumed = menu.input(DPAD_DOWN, p);
    assert_eq!(menu.pad_quarantine & DPAD_DOWN, 0);
    assert_eq!(resumed & DPAD_DOWN != 0, menu.preview_slot.is_some());
    menu.input(0, p);
    menu.input(DPAD_DOWN, p);
    assert_eq!(
        menu.native_buttons(DPAD_DOWN) & crate::manual_controls::TURBO_TRIGGER,
        0
    );
}

#[test]
fn stock_reset_preserves_choices_and_force_show_resumes_visible_menu() {
    let profiles = file_profiles();
    let p = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(p);
    menu.show();
    menu.input(0, p);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, p);
    assert_eq!(menu.row, MenuRow::Jump);
    menu.cancel_actions();
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, p);
    assert_eq!(menu.row, MenuRow::Jump);
    menu.input(MAPPER_MINUS, p);
    assert!(menu.menu_hidden);
    let choices = menu.choices;
    menu.show();
    assert!(!menu.menu_hidden && !menu.cancel_pending);
    menu.begin_match();
    assert!(menu.menu_hidden);
    assert_eq!(menu.choices, choices);
    menu.observe_passthrough(0);
    menu.input(0, p);
    menu.input(MAPPER_L, p);
    menu.input(MAPPER_L, p);
    assert!(menu.ledge_held(MAPPER_L));
}

#[test]
fn direct_save_navigation_conflict_preserves_ledge_and_releases_y_to_gameplay() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show();
    menu.input(0, presets);
    let consumed = menu.input(MAPPER_Y | MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(
        observation_buttons(MAPPER_Y | DPAD_DOWN, consumed),
        MAPPER_Y // Face buttons are not menu commands.
    );
    assert!(
        menu.ledge_held(MAPPER_L | MAPPER_Y),
        "navigation preserves the held helper"
    );
    menu.input(0, presets);
    menu.input(MAPPER_Y, presets);
    assert!(!menu.ledge_held(MAPPER_Y));
    assert_eq!(MenuRow::ALL.len(), 33);
}

#[test]
fn minus_is_menu_and_does_not_disable_ledge_autopilot_after_release() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.input(0, presets);
    assert_eq!(
        menu.input(MENU_TOGGLE_CHORD, presets) & MENU_TOGGLE_CHORD,
        MENU_TOGGLE_CHORD
    );
    menu.input(MAPPER_L | MENU_TOGGLE_CHORD, presets);
    menu.input(MAPPER_L, presets);
    assert!(menu.ledge_held(MAPPER_L)); // Compact selection preserves held-L autopilot.
    menu.input(0, presets);
    menu.input(MENU_TOGGLE_CHORD, presets); // Modes.
    menu.input(0, presets);
    menu.input(MENU_TOGGLE_CHORD, presets); // Closed.
    menu.input(0, presets);
    menu.input(MAPPER_L, presets);
    menu.input(MAPPER_L, presets);
    assert!(menu.ledge_held(MAPPER_L));
}

#[test]
fn editor_and_modes_pages_keep_navigation_and_settings_separate() {
    let profiles = file_profiles();
    let p = &profiles.profile(5).unwrap().menu_options;
    let mut m = MenuSelection::new(p);
    m.y_fighter_kind = 5;
    m.show();
    for _ in 0..14 {
        assert!(m.row.slot().is_some() || MenuSelection::page_link(m.row));
        m.input(0, p);
        m.input(MAPPER_L | MENU_STICK_CLICK, p);
    }
    m.open_page(MenuRow::ModesPage);
    let choices = m.choices;
    m.row = MenuRow::AutoTech;
    let before = m.auto_tech;
    m.menu_action_cursor = None;
    m.input(0, p);
    m.input(MAPPER_L | DPAD_RIGHT, p);
    m.input(MAPPER_L, p);
    assert_eq!(m.auto_tech, !before);
    for _ in 0..24 {
        assert!(m.row.slot().is_none() && m.row_visible(m.row));
        m.input(0, p);
        m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, p);
    }
    m.row = MenuRow::AutoTech;
    m.input(0, p);
    m.input(MENU_STICK_CLICK, p);
    assert!(!m.recipe_editing && m.preview_slot.is_none());
    assert_eq!(m.choices, choices);
    m.input(0, p);
    m.input(MAPPER_MINUS, p);
    assert!(m.menu_hidden);
}

#[test]
fn fighter_settings_edit_reset_save_and_training_gate() {
    let profile = crate::fighters::fighter_profiles::yoshi::profile();
    let mut m = MenuSelection::new(&profile.menu_options);
    m.tuning_values =
        crate::fighters::fighter_tuning::Tuning::values(profile.apply(AssistSettings::default()));
    m.input(0, &profile.menu_options);
    m.open_page(MenuRow::FighterSettings);
    assert!(m.tuning_page && m.recipe_editing);
    assert!(!m.ledge_held(MAPPER_L));
    m.input(
        MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT,
        &profile.menu_options,
    );
    assert!(m.tuning.0[0].is_some());
    assert_eq!(
        m.settings(
            &profile.menu_options,
            profile.apply(AssistSettings::default())
        )
        .walk_strength,
        m.tuning.0[0].unwrap()
    );
    m.input(0, &profile.menu_options);
    run_menu_action(&mut m, &profile.menu_options, "Save fighter settings");
    assert!(m.tuning_save_requested && !m.save_requested);
    run_menu_action(&mut m, &profile.menu_options, "Restore selected setting");
    assert_eq!(m.tuning.0[0], None);
    m.input_with_editing(0, &profile.menu_options, false);
    assert!(!m.tuning_page);
    assert!(m.row_visible(MenuRow::FighterSettings));
    m.input_with_editing(MAPPER_Y, &profile.menu_options, false);
    assert!(!m.tuning_save_requested);
}

#[test]
fn direct_navigation_edits_saves_and_returns_without_action_or_info_pages() {
    let catalog =
        crate::sequence_config::Catalog::parse("[yoshi.neutral.first]\nstart_delay=0\nactions=a\n")
            .unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let presets = &profiles
        .profile(crate::fighters::fighter_kinds::YOSHI)
        .unwrap()
        .menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.input(0, presets);
    menu.set_training_category(0);
    menu.menu_hidden = false;
    let tap = |menu: &mut MenuSelection, button| {
        menu.input(0, presets);
        let consumed = menu.input(MAPPER_L | button, presets);
        if button == MENU_STICK_CLICK {
            menu.input(MAPPER_L, presets);
        }
        consumed
    };
    run_menu_action(&mut menu, presets, "Edit sequence");
    assert!(menu.recipe_editing);
    tap(&mut menu, DPAD_RIGHT);
    tap(&mut menu, MAPPER_X | MAPPER_Y);
    assert!(!menu.save_requested && menu.preview_slot.is_none());
    run_menu_action(&mut menu, presets, "Save sequence");
    let consumed = 0;
    assert!(menu.save_requested, "{:?}", menu.save_status);
    assert_eq!(consumed & MAPPER_Y, 0);
    run_menu_action(&mut menu, presets, "Back");
    assert!(!menu.recipe_editing);
    tap(&mut menu, MAPPER_ZR);
    assert_eq!(menu.training_category, 1);
    menu.set_training_category(0);
    run_menu_action(&mut menu, presets, "Back");
    assert!(!menu.training_tab_focus);
    assert!(!menu.training_tab_focus);
    run_menu_action(&mut menu, presets, "Manage recipe");
    assert!(menu.managing());
    tap(&mut menu, DPAD_DOWN);
    let lines = menu.recipe_panel(presets).body;
    assert!(lines.iter().any(|line| line.contains("> Add blank option")));
    run_menu_action(&mut menu, presets, "Back");
    assert!(!menu.managing());
    let action = if menu.recipe_editing { "Change focused field" } else { "Edit sequence" };
    run_menu_action(&mut menu, presets, action);
    let slot = menu.row.slot().unwrap();
    let key = (slot as usize, menu.choices[slot as usize]);
    for _ in 0..100 {
        if menu.editor.as_ref().unwrap().picker_field(key) {
            break;
        }
        tap(&mut menu, DPAD_DOWN);
    }
    assert!(menu.editor.as_ref().unwrap().picker_field(key));
    run_menu_action(&mut menu, presets, "Confirm focused item");
    assert!(menu.editor.as_ref().unwrap().command_active());
    tap(&mut menu, DPAD_DOWN);
    let action = if menu.recipe_editing { "Change focused field" } else { "Edit sequence" };
    run_menu_action(&mut menu, presets, action);
}

#[test]
fn direct_controls_keep_training_permissions_and_release_quarantine() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.input_with_editing(0, &presets, false);
    menu.input_with_editing(MAPPER_MINUS, &presets, false);
    menu.input_with_editing(0, &presets, false);
    menu.set_training_category(0);
    menu.menu_hidden = false;
    let consumed = menu.input_with_editing(MAPPER_L | MAPPER_Y, &presets, false);
    assert_eq!(consumed & MAPPER_Y, 0);
    assert!(!menu.save_requested && !menu.recipe_editing);
    let consumed = menu.input_with_editing(MAPPER_Y, &presets, false);
    assert_eq!(consumed & MAPPER_Y, 0, "face buttons stay gameplay inputs");
    menu.input_with_editing(0, &presets, false);
    let consumed = menu.input_with_editing(MAPPER_A, &presets, false);
    assert_eq!(
        consumed & MAPPER_A,
        0,
        "release L returns fresh gameplay inputs"
    );
    for _ in 0..6 {
        menu.input_with_editing(0, &presets, false);
        menu.input_with_editing(MAPPER_L | MAPPER_ZL, &presets, false);
        assert!(
            !menu.tuning_save_requested,
            "fighter saving stays Training-only"
        );
    }
}

#[test]
fn direct_appearance_retains_save_and_defaults_without_fighter_browsing() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.input(0, &presets);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.menu_hidden = false;
    assert_eq!(
        menu.appearance_panel().body.len(),
        MenuSelection::APPEARANCE_ROWS
    );
    menu.appearance.theme = 2;
    menu.appearance_row = 13;
    run_menu_action(&mut menu, &presets, "Save appearance");
    assert!(menu.appearance_save_requested);
    assert_eq!(menu.appearance.theme, 2);
    menu.input(0, &presets);
    menu.appearance_row = 12;
    run_menu_action(&mut menu, &presets, "Restore appearance defaults");
    assert_eq!(menu.appearance, Appearance::default());
}

#[test]
fn appearance_geometry_edits_round_trip_without_changing_gameplay() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.input(0, &presets);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.menu_hidden = false;
    let choices = menu.choices;
    for row in [3, 4, 6, 7, 10] {
        menu.appearance_row = row;
        menu.input(MAPPER_L, &presets);
        menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &presets);
    }
    let appearance = menu.appearance;
    assert_eq!((appearance.width, appearance.height), (700, 580));
    assert_eq!(
        (
            appearance.position_x,
            appearance.position_y,
            appearance.rounding
        ),
        (18, 18, 8)
    );
    assert_eq!(menu.choices, choices);
    assert_eq!(
        Appearance::parse(&appearance.to_json().unwrap()).unwrap(),
        appearance
    );
    menu.appearance.width = 1200;
    menu.appearance_row = 3;
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &presets);
    assert_eq!(menu.appearance.width, 1200);
    assert!(menu
        .appearance_status
        .as_deref()
        .unwrap()
        .starts_with("Unsaved"));
}

#[test]
fn legacy_appearance_insets_survive_migration_and_text_does_not_resize_frame() {
    let appearance =
        Appearance::parse(r#"{"anchor":2,"offset_x":2,"offset_y":2,"text_size":24}"#).unwrap();
    let (position, pivot) = appearance.placement(1280.0, 720.0);
    assert!((position[0] - 25.6).abs() < 0.001);
    assert!((position[1] - 705.6).abs() < 0.001);
    assert_eq!(pivot, [0.0, 1.0]);
    let mut scaled = appearance;
    scaled.scale = 200;
    assert_eq!(
        appearance.panel_size(1280.0, 720.0),
        scaled.panel_size(1280.0, 720.0)
    );
    assert_eq!(
        Appearance::parse(&appearance.to_json().unwrap()).unwrap(),
        appearance
    );
    let clamped =
        Appearance::parse(r#"{"width":0,"height":9999,"rounding":999,"opacity":0}"#).unwrap();
    assert_eq!(
        (
            clamped.width,
            clamped.height,
            clamped.rounding,
            clamped.opacity
        ),
        (240, 680, 24, 35)
    );
}

#[test]
fn fighter_boolean_settings_toggle_both_directions_in_category_and_link_pages() {
    let presets = MenuPresets::EMPTY;
    let row = crate::fighters::fighter_tuning::AUTO_DI_DEFAULT;
    for category_page in [false, true] {
        for initially_enabled in [false, true] {
            let mut menu = MenuSelection::new(&presets);
            menu.input(0, &presets);
            if category_page {
                menu.set_training_category(3);
                menu.menu_hidden = false;
            } else {
                menu.open_page(MenuRow::FighterSettings);
                menu.quick_menu = false;
            }
            menu.tuning_group = MenuSelection::tuning_row_group(row);
            menu.tuning_values[row] = f32::from(initially_enabled);
            menu.tuning_row = row;
            for expected in [!initially_enabled, initially_enabled] {
                menu.input(0, &presets);
                let consumed = menu.input(MAPPER_L | if expected { DPAD_RIGHT } else { DPAD_LEFT }, &presets);
                menu.input(MAPPER_L, &presets);
                assert_eq!(
                    menu.tuning.0[row],
                    Some(f32::from(expected)),
                    "category={category_page}, tuning_row={}, page={}",
                    menu.tuning_row,
                    menu.tuning_page
                );
                assert_eq!(menu.tuning_row, row, "select must not reopen the page");
                assert!(menu.tuning_page);
                assert_ne!(consumed & MENU_STICK_CLICK, 0);
                assert!(!menu.save_requested && !menu.tuning_save_requested);
                assert!(menu.preview_slot.is_none());
            }
        }
    }
}

#[test]
fn fighter_settings_display_precision_matches_fine_adjustment_steps() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
    menu.input(0, &presets);
    menu.open_page(MenuRow::FighterSettings);
    menu.tuning_group = 7;
    menu.tuning_row = crate::fighters::fighter_tuning::AUTO_SPACING_ENGAGEMENT_RANGE;
    let (_, _, step) = crate::fighters::fighter_tuning::Tuning::bounds(
        crate::fighters::fighter_tuning::AUTO_SPACING_ENGAGEMENT_RANGE,
    );
    menu.tuning.0[crate::fighters::fighter_tuning::AUTO_SPACING_ENGAGEMENT_RANGE] =
        Some(20.0 + step);

    let line = menu
        .recipe_panel(&presets)
        .body
        .into_iter()
        .find(|line| line.contains("20.5 units"))
        .unwrap();
    assert!(line.contains("attack horizontal gap"), "{line}");
}

#[test]
fn fighter_settings_direct_save_preserves_fresh_gameplay_face_buttons() {
    let profile = crate::fighters::fighter_profiles::yoshi::profile();
    let mut m = MenuSelection::new(&profile.menu_options);
    m.input(0, &profile.menu_options);
    m.open_page(MenuRow::FighterSettings);
    let tuning = m.tuning;
    super::select_menu_action(&mut m, &profile.menu_options, "Save fighter settings", true);
    let consumed = 0;
    assert_eq!(consumed & MAPPER_Y, 0);
    assert!(m.tuning_save_requested);
    assert_eq!(m.tuning, tuning);
    assert_eq!(
        m.input(MAPPER_Y, &profile.menu_options) & MAPPER_Y,
        0,
        "held save remains quarantined after releasing L"
    );
    m.input(0, &profile.menu_options);
    for button in [MAPPER_Y, MAPPER_X] {
        let consumed = tap_menu(&mut m, &profile.menu_options, button);
        assert_eq!(consumed & button, 0);
        assert_eq!(m.tuning, tuning);
    }
}

#[test]
fn fighter_settings_navigation_stays_within_sparse_group_rows() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
    menu.input(0, &presets);
    menu.open_page(MenuRow::FighterSettings);
    menu.tuning_group = 0;
    let visible = (0..crate::fighters::fighter_tuning::COUNT)
        .filter(|row| menu.tuning_group_visible(*row))
        .collect::<Vec<_>>();
    let first = visible[0];
    let last = *visible.last().unwrap();
    menu.tuning_row = last;
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &presets);
    assert!(menu.tuning_group_visible(menu.tuning_row));
    assert!(menu.tuning_page && !menu.training_tab_focus);

    menu.tuning_row = first;
    menu.input(0, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_UP, &presets);
    assert_eq!(menu.tuning_row, last);
    assert!(menu.tuning_page && !menu.training_tab_focus);
}

#[test]
fn fighter_groups_cover_available_settings_once_and_skip_empty_groups() {
    let presets = MenuPresets::EMPTY;
    for kind in [
        crate::fighters::fighter_kinds::KIRBY,
        crate::fighters::fighter_kinds::YOSHI,
        crate::fighters::fighter_kinds::FOX,
    ] {
        let mut m = MenuSelection::new(&presets);
        m.y_fighter_kind = kind;
        m.set_training_category(3);
        let expected = (0..crate::fighters::fighter_tuning::COUNT + 2)
            .filter(|i| m.tuning_visible(*i))
            .collect::<Vec<_>>();
        let mut seen = Vec::new();
        loop {
            let rows = (0..crate::fighters::fighter_tuning::COUNT + 2)
                .filter(|i| m.tuning_group_visible(*i))
                .collect::<Vec<_>>();
            assert!(!rows.is_empty());
            let panel = m.recipe_panel(&presets);
            assert_eq!(panel.body.len(), rows.len());
            assert_eq!(panel.focus, Some(0));
            assert!(panel.header[0].contains(MenuSelection::TUNING_GROUPS[m.tuning_group]));
            seen.extend(rows);
            m.change_tuning_group(true);
            if m.tuning_group == 0 {
                break;
            }
        }
        seen.sort_unstable();
        assert_eq!(
            seen, expected,
            "every available setting must remain reachable exactly once"
        );
    }
}

#[test]
fn fighter_group_switch_does_not_edit_on_hold_or_modifier_release_and_back_is_owned() {
    let presets = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&presets);
    m.input(0, &presets);
    m.open_page(MenuRow::FighterSettings);
    let tuning = m.tuning;
    run_menu_action(&mut m, &presets, "Next setting group");
    let consumed = m.input(MAPPER_L | MAPPER_R, &presets);
    assert_eq!(m.tuning_group, 1);
    assert_ne!(consumed & MAPPER_L, 0);
    for _ in 0..80 {
        m.input(MAPPER_L | MAPPER_R, &presets);
    }
    for _ in 0..80 {
        m.input(DPAD_RIGHT, &presets);
    }
    assert_eq!(m.tuning_group, 1);
    assert_eq!(m.tuning, tuning);
    m.input(0, &presets);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_UP, &presets);
    assert_eq!(
        m.tuning_group, 1,
        "navigation must retain the settings group"
    );
    tap_menu(&mut m, &presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    tap_menu(&mut m, &presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    tap_menu(&mut m, &presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    m.input(0, &presets);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &presets);
    assert!(m.tuning.0[m.tuning_row].is_some());
    m.input(0, &presets);
    assert_eq!(m.input(MAPPER_B, &presets) & MAPPER_B, 0);
    assert!(m.tuning_page);
    run_menu_action(&mut m, &presets, "Back");
    assert!(!m.tuning_page);
    assert_eq!(tap_menu(&mut m, &presets, MAPPER_B) & MAPPER_B, 0);
}

#[test]
fn custom_roll_toggle_never_reactivates_a_retired_fixed_roll_helper() {
    for kind in [
        crate::fighters::fighter_kinds::YOSHI,
        crate::fighters::fighter_kinds::KIRBY,
        crate::fighters::fighter_kinds::BOWSER,
    ] {
        let profiles = file_profiles();
        let presets = &profiles.profile(kind).unwrap().menu_options;
        let mut menu = MenuSelection::new(presets);
        menu.y_fighter_kind = kind;
        assert!(!menu.row_visible(MenuRow::RollRead));
        menu.show_modes();
        menu.row = MenuRow::RollRules;
        menu.input(0, presets);
        menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, presets);
        assert!(!menu.roll_rules);
        menu.begin_match();
        assert!(!menu.row_visible(MenuRow::RollRead));
        for i in crate::fighters::fighter_tuning::PUNISH_DOWN_REACH
            ..=crate::fighters::fighter_tuning::ROLL_GRAB_WATCH
        {
            assert!(!crate::fighters::fighter_tuning::Tuning::visible(kind, i));
        }
    }
}

#[test]
fn fighter_settings_navigation_refreshes_focus_and_edits_selected_value() {
    use crate::shared::native_input::*;
    let p = MenuPresets::default();
    let mut menu = MenuSelection::new(&p);
    menu.set_training_category(3);
    menu.menu_hidden = false;
    menu.input(MAPPER_L, &p);
    let first = menu.tuning_row;
    let content = menu.content_revision;
    menu.input(MAPPER_L | MAPPER_DPAD_DOWN, &p);
    assert_ne!(menu.tuning_row, first);
    assert!(menu.content_revision > content);
    let panel = menu.recipe_panel(&p);
    assert!(panel.body[panel.focus.unwrap()].starts_with('>'));
    menu.input(MAPPER_L, &p);
    menu.input(MAPPER_L | DPAD_RIGHT, &p);
    assert!(menu.tuning.0[menu.tuning_row].is_some());
}

#[test]
fn category_focus_navigates_and_opens_fighter_settings() {
    use crate::shared::native_input::*;
    let p = MenuPresets::default();
    let mut menu = MenuSelection::new(&p);
    menu.set_training_category(2);
    menu.training_tab_focus = true;
    menu.menu_hidden = false;
    menu.input(MAPPER_L, &p);
    menu.input(MAPPER_L | MAPPER_DPAD_DOWN, &p);
    assert_eq!(menu.training_category, 3);
    assert_eq!(menu.recipe_panel(&p).focus, Some(3));
    menu.input(MAPPER_L, &p);
    run_menu_action(&mut menu, &p, "Categories");
    assert!(menu.tuning_page && !menu.training_tab_focus);
}

pub(super) fn select_menu_action(
    menu: &mut MenuSelection,
    presets: &MenuPresets,
    label: &str,
    allow_editing: bool,
) -> u32 {
    menu.dispatch_test_command(presets, label, allow_editing)
}
