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
fn assistance_and_tuning_pages_keep_fighter_adapters_local() {
    use crate::fighters::fighter_kinds::{KIRBY, LUCINA, MR_GAME_AND_WATCH, PLAYABLE_KIND_COUNT};
    use crate::fighters::fighter_tuning::{CROUCH_RANGE, COUNTER_STARTUP, REFLECT_STARTUP};
    let presets = MenuPresets::EMPTY;
    for kind in -1..=PLAYABLE_KIND_COUNT {
        let mut menu = MenuSelection::new(&presets);
        menu.y_fighter_kind = kind;
        menu.tuning.set("reflect_default", "true").unwrap();
        menu.tuning.set("counter_aim_after_activation", "true").unwrap();
        menu.tuning.set("crouch_range", "100").unwrap();
        menu.show_modes();
        for row in [MenuRow::IdleCrouch, MenuRow::ComboAssist] {
            assert_eq!(menu.row_visible(row), kind == KIRBY, "{kind}: {row:?}");
        }
        for row in [MenuRow::AutoCounter, MenuRow::CounterAim] {
            assert_eq!(menu.row_visible(row), kind == LUCINA, "{kind}: {row:?}");
        }
        assert_eq!(menu.row_visible(MenuRow::AutoReflect), kind == MR_GAME_AND_WATCH);
        for row in [MenuRow::AutoSpacing, MenuRow::TiltTurn, MenuRow::AutoShield,
            MenuRow::AutoTech, MenuRow::GrabDodge, MenuRow::OutOfShield] {
            assert!(menu.row_visible(row), "{kind}: {row:?}");
        }
        menu.set_training_category(3);
        assert_eq!(menu.tuning_visible(CROUCH_RANGE), kind == KIRBY);
        assert_eq!(menu.tuning_visible(COUNTER_STARTUP), kind == LUCINA);
        assert_eq!(menu.tuning_visible(REFLECT_STARTUP), kind == MR_GAME_AND_WATCH);
    }
}

#[test]
fn holding_r3_never_opens_a_page_picker_or_repeats_an_inline_action() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(3);
    menu.input(MAPPER_L, &presets);
    for _ in 0..100 {
        menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
        assert!(menu.dropdown_title().is_none());
        assert_eq!(menu.training_category, 3);
        assert!(menu.menu_action_cursor.is_none());
        assert!(!menu.tuning_save_requested);
    }
    menu.input(MAPPER_L, &presets);
    assert!(menu.menu_action_cursor.is_none());
    assert!(menu.tuning_section_expanded(menu.selected_tuning_section().unwrap()));
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_eq!(menu.training_category, 4);
    assert!(menu.menu_action_cursor.is_none());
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
    assert_eq!(menu.row, first, "adding L must not reuse a held direction");
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_ne!(menu.row, first);
    let selected = menu.row;
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    assert_eq!(menu.menu_action_cursor, Some(0));
    assert_eq!(menu.row, selected);
    menu.input(MAPPER_L, &presets);
    let consumed = super::tests::choose_page(&mut menu, &presets, 3);
    assert_ne!(consumed & MAPPER_ZR, 0);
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
    assert!(menu.display_rows().contains(&MenuRow::AutoReact));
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
    super::tests::choose_page(&mut menu, &presets, 3);
    assert_eq!(menu.training_category, 3);
    assert!(menu.tuning_page);
    super::tests::choose_page(&mut menu, &presets, 4);
    assert!(menu.appearance_page());
    super::tests::choose_page(&mut menu, &presets, 5);
    assert!(menu.battle_logs_page());
    super::tests::choose_page(&mut menu, &presets, 0);
    assert_eq!(menu.training_category, 0);
}

#[test]
fn categories_start_first_open_and_reopen_resumes_selected_page() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.menu_hidden);
    assert!(menu.training_categories_active && menu.dropdown_title().is_none());
    assert_eq!(menu.training_category, 0);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(menu.dropdown_title().is_none());
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let appearance = menu.appearance;
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(menu.appearance_page());
    assert!(menu.dropdown_title().is_none());
    assert_eq!(menu.appearance, appearance);
}

#[test]
fn r3_confirms_only_on_release_and_gameplay_buttons_pass_through() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(3);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    menu.input(MAPPER_L, &presets);
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    menu.input(MAPPER_L, &presets);
    for key in [MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_Y, MAPPER_R] {
        assert_eq!(menu.input(MAPPER_L | key, &presets) & key, 0);
        menu.input(MAPPER_L, &presets);
        assert_eq!(menu.menu_action_cursor, Some(0));
        assert_eq!(menu.training_category, 3);
        assert!(!menu.tuning_save_requested);
    }
    assert!(!menu.tuning_save_requested);
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    assert!(!menu.tuning_save_requested);
    menu.input(MAPPER_L, &presets);
    assert!(menu.tuning_save_requested);
    assert!(menu.menu_action_cursor.is_none());
    menu.input(MAPPER_L, &presets);
    assert!(!menu.tuning_save_requested);
    assert!(!menu.menu_actions().contains(&"Next setting group"));
    assert!(!menu.menu_actions().contains(&"Previous setting group"));
}

#[test]
fn legacy_controls_and_ambiguous_triggers_do_not_change_pages() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    for buttons in [
        MAPPER_ZL,
        MAPPER_ZR,
        MAPPER_R,
        MAPPER_L | MAPPER_R,
        MAPPER_L | MAPPER_ZL | MAPPER_ZR,
        MAPPER_L | DPAD_RIGHT,
    ] {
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
    let presets = &profiles.profile(5).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(menu.quick_menu && !menu.menu_hidden);
    assert_eq!(menu.row, MenuRow::Neutral);
    tap_menu(
        &mut menu,
        presets,
        MAPPER_L | MENU_STICK_CLICK | crate::manual_controls::DPAD_LEFT,
    );
    assert_eq!(menu.choices[0], 1);
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT);
    assert_eq!(menu.choices[0], 0);
    for button in [MAPPER_Y, crate::shared::native_input::MAPPER_B] {
        tap_menu(&mut menu, presets, button);
        assert!(!menu.recipe_editing && !menu.managing());
    }
    for row in [
        MenuRow::Jump,
        MenuRow::Roll,
        MenuRow::Attack,
        MenuRow::Drop,
        MenuRow::Neutral,
    ] {
        tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
        assert_eq!(menu.row, row);
    }
    let choices = menu.choices;
    for (shoulder, page) in [(MAPPER_ZR, 1), (MAPPER_ZR, 2), (MAPPER_ZL, 1), (MAPPER_ZL, 0)] {
        tap_menu(&mut menu, presets, MAPPER_L | shoulder);
        assert_eq!(menu.current_page(), page);
        assert_eq!(menu.choices, choices);
    }
    assert_eq!(menu.row, MenuRow::Neutral);
    run_menu_action(&mut menu, presets, "Edit sequence");
    assert!(menu.recipe_editing);
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(menu.menu_hidden && menu.recipe_editing);
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(menu.recipe_editing && !menu.menu_hidden, "Minus preserves the same editor on every page");
    run_menu_action(&mut menu, presets, "Back");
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
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert_eq!(menu.row, MenuRow::AutoDi);
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert_eq!(menu.row, MenuRow::AutoSdi);
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert_eq!(menu.row, MenuRow::AutoMash);
    assert!(menu.row_visible(MenuRow::GrabDodge));
    assert!(menu.tuning_toggle(MenuRow::GrabDodge).unwrap() && menu.tuning_toggle(MenuRow::OutOfShield).unwrap());
    assert!(!menu.auto_tech);
    menu.input_with_editing(0, presets, false);
}

#[test]
fn out_of_shield_starts_on_and_is_reachable_and_toggleable() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_modes();
    menu.row = MenuRow::AutoReact;
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert_eq!(menu.row, MenuRow::OutOfShield);
    assert!(menu.tuning_toggle(MenuRow::OutOfShield).unwrap());
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT);
    assert!(!menu.tuning_toggle(MenuRow::OutOfShield).unwrap());
    menu.input(0, presets);
    run_menu_action(&mut menu, presets, "Open rule list");
    assert!(menu.mode_rule_list);
    menu.cancel_actions();
    assert!(!menu.tuning_toggle(MenuRow::OutOfShield).unwrap());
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
    tap_menu(&mut menu, presets, MAPPER_L | DPAD_RIGHT);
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
    tap_menu(&mut menu, presets, MENU_TOGGLE_CHORD);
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
        tap_menu(&mut menu, presets, MAPPER_MINUS);
        assert!(menu.menu_hidden);
    }
}

#[test]
fn master_plus_minus_chord_does_not_also_open_the_settings_menu() {
    let profiles = file_profiles();
    let presets = &profiles.profile(5).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    tap_menu(&mut menu, presets, MAPPER_PLUS);
    menu.input(MAPPER_PLUS | MAPPER_MINUS, presets);
    assert!(menu.menu_hidden);
    menu.input(MAPPER_MINUS, presets);
    assert!(
        menu.menu_hidden,
        "releasing Plus must not create a fresh Minus edge"
    );
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(!menu.menu_hidden);
}

#[test]
fn minus_toggles_menu_once_without_toggling_mash() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.input(0, presets);
    let choices = menu.choices;
    menu.input(MAPPER_MINUS, presets);
    let revision = menu.revision;
    for _ in 0..10 {
        menu.input(MAPPER_MINUS, presets);
        assert_eq!(menu.revision, revision);
    }
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(menu.menu_hidden && !menu.toggle_mash);
    tap_menu(&mut menu, presets, MAPPER_L | MAPPER_MINUS);
    assert!(!menu.menu_hidden && !menu.toggle_mash);
    assert_eq!(menu.choices, choices);
}

#[test]
fn minus_closes_after_editing_and_reopens_with_saved_choices() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show_quick();
    run_menu_action(&mut menu, presets, "Edit sequence");
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT);
    assert!(menu.recipe_modified(PresetSlot::Neutral));
    let choices = menu.choices;
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(menu.menu_hidden && menu.recipe_editing);
    for _ in 0..4 {
        menu.input(MAPPER_MINUS, presets);
        assert!(menu.menu_hidden);
    }
    tap_menu(&mut menu, presets, MAPPER_MINUS);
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
            .sequence_overrides,
        initial.sequence_overrides
    );
    menu.input(DPAD_RIGHT, presets);
    assert!(!menu.toggle_mash);
    tap_menu(&mut menu, presets, MAPPER_L | DPAD_RIGHT);
    assert!(menu.toggle_mash);
    tap_menu(&mut menu, presets, MENU_TOGGLE_CHORD);
    assert!(menu.menu_hidden);
    tap_menu(&mut menu, presets, DPAD_RIGHT);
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
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show();
    menu.input(0, presets);
    let before = menu.choices;
    assert_ne!(
        menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, presets) & DPAD_RIGHT,
        0
    );
    assert_ne!(menu.choices, before);
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert_eq!(menu.row, MenuRow::Jump);
    tap_menu(&mut menu, presets, MAPPER_MINUS | MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert!(menu.menu_hidden);
    let resumed = menu.input(DPAD_DOWN, presets);
    assert_ne!(menu.pad_quarantine & DPAD_DOWN, 0);
    assert_ne!(resumed & DPAD_DOWN, 0);
    tap_menu(&mut menu, presets, DPAD_DOWN);
    assert_eq!(
        menu.native_buttons(DPAD_DOWN) & crate::manual_controls::TURBO_TRIGGER,
        0
    );
}

#[test]
fn stock_reset_preserves_choices_and_force_show_resumes_visible_menu() {
    let profiles = file_profiles();
    let presets = &profiles.profile(6).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.show();
    tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    assert_eq!(menu.row, MenuRow::Jump);
    menu.cancel_actions();
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets);
    assert_eq!(menu.row, MenuRow::Jump);
    menu.input(MAPPER_MINUS, presets);
    assert!(menu.menu_hidden);
    let choices = menu.choices;
    menu.show();
    assert!(!menu.menu_hidden && !menu.cancel_pending);
    menu.begin_match();
    assert!(menu.menu_hidden);
    assert_eq!(menu.choices, choices);
    menu.observe_passthrough(0);
    tap_menu(&mut menu, presets, MAPPER_L);
    menu.input(MAPPER_L, presets);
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
    tap_menu(&mut menu, presets, MAPPER_Y);
    assert!(!menu.ledge_held(MAPPER_Y));
    assert!(MenuSelection::ASSIST_ROWS.contains(&MenuRow::CounterAim));
}

#[test]
fn minus_menu_keeps_hold_l_ledge_activation_available() {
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
    assert!(!menu.ledge_held(0));
    menu.input(MENU_TOGGLE_CHORD, presets); // Modes.
    tap_menu(&mut menu, presets, MENU_TOGGLE_CHORD); // Closed.
    tap_menu(&mut menu, presets, MAPPER_L);
    menu.input(MAPPER_L, presets);
    assert!(menu.ledge_held(MAPPER_L));
}

#[test]
fn editor_and_modes_pages_keep_navigation_and_settings_separate() {
    let profiles = file_profiles();
    let presets = &profiles.profile(5).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.y_fighter_kind = 5;
    menu.show();
    for _ in 0..14 {
        assert!(menu.row.slot().is_some());
        tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK);
    }
    menu.open_category(2);
    let choices = menu.choices;
    menu.row = MenuRow::AutoTech;
    let before = menu.auto_tech;
    menu.menu_action_cursor = None;
    tap_menu(&mut menu, presets, MAPPER_L | DPAD_RIGHT);
    menu.input(MAPPER_L, presets);
    assert_eq!(menu.auto_tech, !before);
    for _ in 0..24 {
        assert!(menu.row.slot().is_none() && menu.row_visible(menu.row));
        tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN);
    }
    menu.row = MenuRow::AutoTech;
    tap_menu(&mut menu, presets, MENU_STICK_CLICK);
    assert!(!menu.recipe_editing && menu.preview_slot.is_none());
    assert_eq!(menu.choices, choices);
    tap_menu(&mut menu, presets, MAPPER_MINUS);
    assert!(menu.menu_hidden);
}

#[test]
fn fighter_settings_edit_reset_save_and_training_gate() {
    let profile = crate::fighters::fighter_profiles::yoshi::profile();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.tuning_values =
        crate::fighters::fighter_tuning::Tuning::values(profile.apply(AssistSettings::default()));
    menu.input(0, &profile.menu_options);
    menu.open_category(3);
    assert!(menu.tuning_page && !menu.recipe_editing);
    assert!(!menu.ledge_held(MAPPER_L));
    menu.input(MAPPER_L | MENU_STICK_CLICK, &profile.menu_options);
    menu.input(MAPPER_L, &profile.menu_options);
    menu.input(MAPPER_L | DPAD_DOWN, &profile.menu_options);
    menu.input(MAPPER_L, &profile.menu_options);
    menu.input(
        MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT,
        &profile.menu_options,
    );
    assert!(menu.tuning.0[crate::fighters::fighter_tuning::GRAB_RANGE].is_some());
    assert_eq!(
        menu.settings(
            &profile.menu_options,
            profile.apply(AssistSettings::default())
        )
        .fighter
        .grab
        .standing_range,
        menu.tuning.0[crate::fighters::fighter_tuning::GRAB_RANGE].unwrap()
    );
    menu.input(0, &profile.menu_options);
    run_menu_action(&mut menu, &profile.menu_options, "Save fighter settings");
    assert!(menu.tuning_save_requested && !menu.save_requested);
    run_menu_action(&mut menu, &profile.menu_options, "Restore selected setting");
    assert_eq!(
        menu.tuning.0[crate::fighters::fighter_tuning::GRAB_RANGE],
        None
    );
    menu.input_with_editing(0, &profile.menu_options, false);
    assert!(menu.tuning_page);
    menu.input_with_editing(MAPPER_Y, &profile.menu_options, false);
    assert!(!menu.tuning_save_requested);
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
    super::tests::choose_page(&mut menu, presets, 1);
    assert_eq!(menu.training_category, 1);
    menu.set_training_category(0);
    run_menu_action(&mut menu, presets, "Back");
    assert!(menu.dropdown_title().is_none());
    assert!(menu.dropdown_title().is_none());
    run_menu_action(&mut menu, presets, "Manage recipe");
    assert!(menu.managing());
    tap(&mut menu, DPAD_DOWN);
    let lines = menu.recipe_panel(presets).body;
    assert!(lines.iter().any(|line| line.contains("> Add blank option")));
    run_menu_action(&mut menu, presets, "Back");
    assert!(!menu.managing());
    run_menu_action(&mut menu, presets, "Edit sequence");
    tap(&mut menu, DPAD_DOWN);
    run_menu_action(&mut menu, presets, "Confirm focused item");
    assert!(menu.editor.as_ref().unwrap().command_active());
    assert!(menu.menu_actions().contains(&"Confirm focused item"));
    assert!(!menu.menu_actions().contains(&"Step tools"));
    assert!(!menu.menu_actions().contains(&"Manage recipe"));
    tap(&mut menu, DPAD_DOWN);
    run_menu_action(&mut menu, presets, "Back");
    assert!(!menu.editor.as_ref().unwrap().command_active());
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
            "page navigation must not start a fighter save"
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
        Appearance::parse(&appearance.to_toml().unwrap()).unwrap(),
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
fn appearance_insets_round_trip_and_text_does_not_resize_frame() {
    let appearance =
        Appearance::parse("anchor=2\noffset_x=2\noffset_y=2\ntext_size=24\nposition_x=0\nposition_y=0").unwrap();
    let (position, pivot) = appearance.placement(1280.0, 720.0);
    assert!((position[0] - 25.6).abs() < 0.001);
    assert!((position[1] - 705.6).abs() < 0.001);
    assert_eq!(pivot, [0.0, 1.0]);
    let mut scaled = appearance;
    scaled.scale = 200;
    assert_ne!(appearance.panel_size(1280.0, 720.0), scaled.panel_size(1280.0, 720.0));
    assert_eq!(appearance.font_size(720.0), scaled.font_size(720.0));
    assert_eq!(
        Appearance::parse(&appearance.to_toml().unwrap()).unwrap(),
        appearance
    );
    let clamped =
        Appearance::parse("width=0\nheight=9999\nrounding=999\nopacity=0").unwrap();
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
fn assistance_toggle_page_and_numeric_page_are_separate_and_saveable() {
    use crate::fighters::fighter_tuning::{self, Tuning};
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.tuning_values = Tuning::values(AssistSettings::default());
    menu.input(0, &presets);
    menu.set_training_category(2);
    menu.menu_hidden = false;
    assert!(menu.display_rows().contains(&MenuRow::AutoDi));
    assert!(!menu.tuning_page);
    menu.row = MenuRow::AutoDi;
    let before = menu.tuning_toggle(MenuRow::AutoDi).unwrap();
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    assert_eq!(menu.tuning_toggle(MenuRow::AutoDi), Some(!before));
    assert_eq!(
        menu.tuning.0[fighter_tuning::AUTO_DI_DEFAULT],
        Some(f32::from(!before))
    );
    menu.input(0, &presets);
    menu.set_training_category(3);
    for i in 0..fighter_tuning::COUNT {
        if Tuning::is_bool(i) {
            assert!(!menu.tuning_visible(i));
        } else if Tuning::visible(menu.y_fighter_kind, i) {
            assert!(menu.tuning_visible(i));
        }
    }
    menu.tuning_expanded = u8::MAX;
    let panel = menu.recipe_panel(&presets);
    assert!(!panel
        .rows
        .iter()
        .any(|r| matches!(r.widget, PanelWidget::Toggle { .. })));
    assert!(!panel.body.iter().any(|s| s.contains("Ledge stick cap")));
    run_menu_action(&mut menu, &presets, "Save fighter settings");
    assert!(menu.tuning_save_requested);
}

#[test]
fn fighter_settings_display_precision_matches_fine_adjustment_steps() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
    menu.input(0, &presets);
    menu.open_category(3);
    menu.tuning_expanded = 1 << MenuSelection::tuning_section_index(crate::fighters::fighter_tuning::AUTO_SPACING_ENGAGEMENT_RANGE);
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
    assert!(line.contains("estimated attack reach"), "{line}");
}

#[test]
fn fighter_settings_direct_save_preserves_fresh_gameplay_face_buttons() {
    let profile = crate::fighters::fighter_profiles::yoshi::profile();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.input(0, &profile.menu_options);
    menu.open_category(3);
    let tuning = menu.tuning;
    super::select_menu_action(&mut menu, &profile.menu_options, "Save fighter settings", true);
    let consumed = 0;
    assert_eq!(consumed & MAPPER_Y, 0);
    assert!(menu.tuning_save_requested);
    assert_eq!(menu.tuning, tuning);
    assert_eq!(
        menu.input(MAPPER_Y, &profile.menu_options) & MAPPER_Y,
        0,
        "held save remains quarantined after releasing L"
    );
    menu.input(0, &profile.menu_options);
    for button in [MAPPER_Y, MAPPER_X] {
        let consumed = tap_menu(&mut menu, &profile.menu_options, button);
        assert_eq!(consumed & button, 0);
        assert_eq!(menu.tuning, tuning);
    }
}

#[test]
fn fighter_settings_navigation_wraps_visible_rows() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
    menu.input(0, &presets);
    menu.open_category(3);
    let visible = menu.tuning_rows().collect::<Vec<_>>();
    let first = visible[0];
    let last = *visible.last().unwrap();
    menu.tuning_row = last;
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &presets);
    assert_eq!(menu.tuning_row, first);
    assert!(menu.tuning_page && menu.dropdown_title().is_none());

    menu.tuning_row = first;
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK | DPAD_UP);
    assert_eq!(menu.tuning_row, last);
    assert!(menu.tuning_page && menu.dropdown_title().is_none());
}

#[test]
fn measured_body_hides_only_the_fallback_dimensions_and_preserves_overrides() {
    use crate::fighters::fighter_tuning::*;
    let mut menu = MenuSelection::new(&MenuPresets::EMPTY);
    menu.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
    menu.tuning.0[SHIELD_BODY_HALF_WIDTH] = Some(7.);
    for available in [false, true, false] {
        menu.native_body_available = available;
        for index in [SHIELD_BODY_HALF_WIDTH, SHIELD_BODY_HEIGHT, SHIELD_BODY_HALF_DEPTH] {
            assert_eq!(menu.tuning_visible(index), !available);
        }
        assert!(menu.tuning_visible(SHIELD_FORECAST));
        assert!(menu.tuning_visible(TECH_HALF_WIDTH));
        assert_eq!(menu.tuning.0[SHIELD_BODY_HALF_WIDTH], Some(7.));
    }
}

#[test]
fn reflector_settings_are_available_before_opt_in_and_preserved_on_unsupported_layouts() {
    use crate::fighters::fighter_tuning::*;
    let mut menu = MenuSelection::new(&MenuPresets::EMPTY);
    menu.y_fighter_kind = crate::fighters::fighter_kinds::MR_GAME_AND_WATCH;
    assert!(menu.tuning_visible(REFLECT_STARTUP));
    menu.tuning.0[REFLECT_DEFAULT] = Some(0.);
    menu.tuning.0[REFLECT_MARGIN] = Some(4.);
    assert!(menu.tuning_visible(REFLECT_STARTUP));
    menu.reflect_unavailable = true;
    assert!((REFLECT_STARTUP..=REFLECT_MARGIN).all(|i| !menu.tuning_visible(i)));
    assert_eq!(menu.tuning.0[REFLECT_MARGIN], Some(4.));
    assert!(menu.tuning_visible(SHIELD_FORECAST));
}

#[test]
fn fighter_page_covers_all_available_settings_once() {
    let presets = MenuPresets::EMPTY;
    for kind in [
        crate::fighters::fighter_kinds::KIRBY,
        crate::fighters::fighter_kinds::YOSHI,
        crate::fighters::fighter_kinds::FOX,
    ] {
        let mut menu = MenuSelection::new(&presets);
        menu.y_fighter_kind = kind;
        menu.set_training_category(3);
        menu.tuning_expanded = u8::MAX;
        let expected = (0..crate::fighters::fighter_tuning::COUNT)
            .filter(|i| menu.tuning_visible(*i))
            .collect::<Vec<_>>();
        let panel = menu.recipe_panel(&presets);
        let fields = panel.rows.iter().filter_map(|row| match row.field {
            Some(PanelField::Tuning(i)) => Some(i), _ => None,
        }).collect::<Vec<_>>();
        let mut sorted_fields = fields.clone();
        sorted_fields.sort_unstable();
        assert_eq!(sorted_fields, expected);
        assert!(panel.rows.iter().all(|row| !matches!(row.widget, PanelWidget::Meter { .. })));
        let mut seen = Vec::new();
        for _ in 0..menu.tuning_rows().count() {
            if menu.tuning_row < crate::fighters::fighter_tuning::COUNT { seen.push(menu.tuning_row); }
            menu.tuning_row = menu.next_tuning_row(true);
        }
        seen.sort_unstable();
        assert_eq!(
            seen, expected,
            "every available setting must remain reachable exactly once"
        );
    }
}

#[test]
fn fighter_settings_are_continuous_and_editable_outside_training() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.open_category(3);
    menu.menu_hidden = false;
    menu.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
    menu.input_with_editing(MAPPER_L, &presets, false);
    menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &presets, false);
    menu.input_with_editing(MAPPER_L, &presets, false);
    let original = menu.tuning_row;
    menu.input_with_editing(MAPPER_L | DPAD_DOWN, &presets, false);
    assert_ne!(menu.tuning_row, original);
    menu.input_with_editing(MAPPER_L, &presets, false);
    menu.input_with_editing(MAPPER_L | DPAD_RIGHT, &presets, false);
    assert!(menu.tuning.0[menu.tuning_row].is_some());
    assert!(!menu.menu_actions().contains(&"Next setting group"));
    assert!(!menu.tuning_save_requested);
}

#[test]
fn auto_react_toggle_can_be_disabled_for_each_fighter() {
    for kind in [
        crate::fighters::fighter_kinds::YOSHI,
        crate::fighters::fighter_kinds::KIRBY,
        crate::fighters::fighter_kinds::BOWSER,
    ] {
        let profiles = file_profiles();
        let presets = &profiles.profile(kind).unwrap().menu_options;
        let mut menu = MenuSelection::new(presets);
        menu.y_fighter_kind = kind;
        menu.show_modes();
        menu.row = MenuRow::AutoReact;
        tap_menu(&mut menu, presets, MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT);
        assert!(!menu.auto_react);
        menu.begin_match();
    }
}

#[test]
fn fighter_settings_navigation_refreshes_focus_and_edits_selected_value() {
    use crate::shared::native_input::*;
    let presets = MenuPresets::default();
    let mut menu = MenuSelection::new(&presets);
    menu.set_training_category(3);
    menu.menu_hidden = false;
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    let first = menu.tuning_row;
    let content = menu.content_revision;
    menu.input(MAPPER_L | MAPPER_DPAD_DOWN, &presets);
    assert_ne!(menu.tuning_row, first);
    assert!(menu.content_revision > content);
    let panel = menu.recipe_panel(&presets);
    assert_eq!(panel.rows[panel.focus.unwrap()].field, Some(PanelField::Tuning(menu.tuning_row)));
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    assert!(menu.tuning.0[menu.tuning_row].is_some());
}

#[test]
fn category_focus_navigates_and_opens_fighter_settings() {
    use crate::shared::native_input::*;
    let presets = MenuPresets::default();
    let mut menu = MenuSelection::new(&presets);
    menu.set_training_category(2);
    menu.menu_hidden = false;
    menu.input(MAPPER_L, &presets);
    let consumed = menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_ne!(consumed & MAPPER_ZR, 0);
    assert_eq!(menu.training_category, 3);
    for _ in 0..100 { menu.input(MAPPER_L | MAPPER_ZR, &presets); }
    assert_eq!(menu.training_category, 3);
    menu.input(MAPPER_L, &presets);
    assert!(menu.tuning_page && menu.dropdown_title().is_none());
}

#[test]
fn leaving_training_cannot_turn_a_test_click_into_open_rule_list() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.input(0, &presets);
    let test = menu.menu_actions().iter().position(|a| *a == "Test / stop sequence").unwrap();
    menu.menu_action_cursor = Some(test);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input_with_permissions(MAPPER_L, &presets, true, false);
    assert_eq!(menu.menu_action_cursor, None);
    assert!(!menu.assist_rule_page());
    assert_eq!(menu.preview_slot, None);
}

#[test]
fn navigating_during_a_click_cannot_confirm_a_different_command() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(3);
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    assert_eq!(menu.menu_action_cursor, Some(0));
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    assert_eq!(menu.menu_action_cursor, Some(1));
    assert_eq!(menu.recipe_revision, 0);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    menu.input(MAPPER_L, &presets);
    assert!(menu.appearance_page());
    assert_eq!(menu.menu_action_cursor, None);
}

#[test]
fn saving_keeps_navigation_owned_through_modifier_release() {
    let presets = MenuPresets::EMPTY;
    for key in [MAPPER_ZR, MAPPER_ZL, MENU_STICK_CLICK, DPAD_DOWN] {
        let mut menu = MenuSelection::new(&presets);
        menu.menu_hidden = false;
        menu.set_training_category(0);
        menu.input(0, &presets);
        assert_ne!(menu.wait_for_save(MAPPER_L | key) & key, 0);
        assert_ne!(menu.wait_for_save(key) & key, 0);
        assert_ne!(menu.input(key, &presets) & key, 0);
        assert_eq!(menu.training_category, 0);
        assert_eq!(menu.menu_action_cursor, None);
        assert!(!menu.l_spacing_selected());
        menu.input(0, &presets);
        let consumed = menu.input(key, &presets);
        if key == MENU_STICK_CLICK {
            assert!(menu.l_spacing_selected(), "fresh R3 restores the default mode swap");
        } else {
            assert_eq!(consumed & key, 0);
        }
    }
}

#[test]
fn save_wait_owns_fresh_navigation_and_requires_release_after_completion() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.input(0, &presets);
    let consumed = menu.wait_for_save(MAPPER_L | DPAD_DOWN);
    assert_eq!(consumed & (MAPPER_L | DPAD_DOWN), MAPPER_L | DPAD_DOWN);
    let row = menu.row;
    for _ in 0..120 { menu.input(MAPPER_L | DPAD_DOWN, &presets); }
    assert_eq!(menu.row, row, "save completion must not repeat an unseen navigation press");
    assert_ne!(menu.input(DPAD_DOWN, &presets) & DPAD_DOWN, 0);
    tap_menu(&mut menu, &presets, MAPPER_L | DPAD_DOWN);
    assert_ne!(menu.row, row);
}

#[test]
fn horizontal_navigation_returns_to_editor_without_confirmation() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.open_editor(&presets, PresetSlot::Neutral);
    tap_menu(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_LEFT, &presets);
    assert!(menu.menu_action_cursor.is_none());
    assert!(menu.recipe_editing);
}

#[test]
fn page_memory_save_close_and_command_groups_use_clean_controller_edges() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.row = MenuRow::Roll;
    menu.set_training_category(1);
    menu.row = MenuRow::DpadRight;
    menu.set_training_category(0);
    assert_eq!(menu.row, MenuRow::Roll);
    menu.set_training_category(1);
    assert_eq!(menu.row, MenuRow::DpadRight);
    menu.input(0, &presets);
    menu.wait_for_save(MAPPER_MINUS);
    assert!(menu.menu_hidden);
    assert!(!menu.save_requested);
    tap_menu(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.menu_hidden);
    menu.set_training_category(0);
    menu.open_editor(&presets, PresetSlot::Roll);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    let page = menu.training_category;
    for _ in 0..100 { menu.input(MAPPER_L | DPAD_RIGHT, &presets); }
    assert_eq!(menu.training_category, page);
    assert!(!menu.save_requested);
}

pub(super) fn select_menu_action(
    menu: &mut MenuSelection,
    presets: &MenuPresets,
    label: &str,
    allow_editing: bool,
) -> u32 {
    menu.dispatch_test_command(presets, label, allow_editing)
}

#[test]
fn replay_assistance_switches_are_unique_reachable_and_reversible() {
    use crate::fighters::fighter_kinds::{KIRBY, LUCINA, MR_GAME_AND_WATCH};
    let presets = MenuPresets::EMPTY;
    let value = |menu: &mut MenuSelection, row| {
        menu.mode_flag(row).copied().or_else(|| menu.tuning_toggle(row))
    };
    for kind in [KIRBY, LUCINA, MR_GAME_AND_WATCH] {
        let mut legacy_order = Vec::new();
        for training in [false, true] {
            let mut menu = MenuSelection::new(&presets);
            menu.y_fighter_kind = kind;
            if training {
                menu.show();
                menu.set_training_category(2);
            } else {
                menu.open_category(2);
            }
            let visible: Vec<_> = menu.display_rows().iter().copied()
                .filter(|&row| menu.row_visible(row)).collect();
            assert_eq!(menu.visible_rows().collect::<Vec<_>>(), visible);
            if training {
                assert_eq!(visible, legacy_order, "fighter {kind}");
            } else {
                assert!(visible.iter().all(|&row| row.slot().is_none()));
                legacy_order.extend_from_slice(&visible);
            }
            for (i, row) in visible.iter().copied().enumerate() {
                assert!(!visible[..i].contains(&row));
                assert_eq!(menu.row, row);
                if let Some(before) = value(&mut menu, row) {
                    let displayed = if matches!(row, MenuRow::HeldLedge | MenuRow::AutoSpacing | MenuRow::AutoCounter) {
                        !before
                    } else { before };
                    assert_eq!(menu.mode_enabled(row), Some(displayed));
                    tap_menu(&mut menu, &presets, MAPPER_L | DPAD_RIGHT);
                    assert_eq!(value(&mut menu, row), Some(!before), "{row:?}");
                    assert_eq!(menu.mode_enabled(row), Some(!displayed));
                    tap_menu(&mut menu, &presets, MAPPER_L | DPAD_LEFT);
                    assert_eq!(value(&mut menu, row), Some(before), "{row:?}");
                } else if row != MenuRow::AutoMash {
                    panic!( "{row:?} has no toggle");
                }
                tap_menu(&mut menu, &presets, MAPPER_L | DPAD_DOWN);
            }
            assert_eq!(menu.row, visible[0]);
        }
    }
}

#[test]
fn session_toggle_commands_only_offer_pages_and_back() {
    let mut menu = MenuSelection::new(&MenuPresets::default());
    menu.set_training_category(2);
    menu.row = MenuRow::AutoTech;
    assert_eq!(menu.menu_actions(), ["Dismiss"]);
}

pub(super) fn choose_page(menu: &mut MenuSelection, presets: &MenuPresets, page: u8) -> u32 {
    if page >= MenuSelection::PAGE_ORDER.len() as u8 { return 0; }
    let mut consumed = 0;
    for _ in 0..MenuSelection::PAGE_ORDER.len() {
        if menu.training_category == page { break; }
        menu.input(MAPPER_L, presets);
        consumed |= menu.input(MAPPER_L | MAPPER_ZR, presets);
        menu.input(MAPPER_L, presets);
        assert!(menu.dropdown_title().is_none());
    }
    consumed
}

#[test]
fn page_bar_opens_every_destination_and_back_preserves_draft() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    for page in MenuSelection::PAGE_ORDER {
        super::tests::choose_page(&mut menu, &presets, page);
        assert_eq!(menu.training_category, page);
    }
    menu.set_training_category(0);
    run_menu_action(&mut menu, &presets, "Edit sequence");
    assert!(menu.recipe_editing);
    let row = menu.row;
    super::tests::choose_page(&mut menu, &presets, 6);
    assert!(menu.recipe_editing && menu.dropdown_title().is_none());
    assert_eq!(row, menu.row);
}

#[test]
fn every_recipe_row_matches_its_menu_and_saved_slot() {
    for (index, slot) in PresetSlot::MANUAL.into_iter().enumerate() {
        let row = MenuSelection::QUICK_ROWS[index];
        assert_eq!(row.slot(), Some(slot));
        assert_eq!(row.label(), slot.label());
        assert_eq!(PresetSlot::from_token(slot.token()), Some(slot));
    }
}
