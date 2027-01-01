use super::*;
use crate::settings_menu::tests::{FIXTURE_KIND, FIXTURE_NAME};
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::Catalog;
use crate::shared::native_input::*;

fn fixture_presets(source: &str) -> MenuPresets {
    let profiles = FighterProfiles::with_catalog(&Catalog::parse(source).unwrap());
    profiles.profile(FIXTURE_KIND).unwrap().menu_options
}

fn neutral_presets() -> MenuPresets {
    fixture_presets(&format!("[{FIXTURE_NAME}.neutral.n]\nstart_delay=0\nactions=grab\n"))
}

fn neutral_menu() -> (MenuPresets, MenuSelection) {
    let presets = neutral_presets();
    let menu = MenuSelection::new(&presets);
    (presets, menu)
}

fn click_with_l(menu: &mut MenuSelection, presets: &MenuPresets) {
    menu.input(MAPPER_L, presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, presets);
    menu.input(MAPPER_L, presets);
}

fn toggle_with_minus(menu: &mut MenuSelection, presets: &MenuPresets) {
    menu.input(0, presets);
    menu.input(MAPPER_MINUS, presets);
    menu.input(0, presets);
}

fn press_in_battle(menu: &mut MenuSelection, presets: &MenuPresets, button: u32) {
    menu.input_with_editing(0, presets, false);
    menu.input_with_editing(button, presets, false);
}

fn battle_page(menu: &mut MenuSelection, presets: &MenuPresets, page: u8) {
    for _ in MenuSelection::PAGE_ORDER {
        if menu.current_page() == page { break; }
        super::tests::page_input(menu, presets, MAPPER_ZR, false);
    }
    assert_eq!(menu.current_page(), page);
}

#[test]
fn page_navigation_requires_l_and_a_fresh_trigger_press() {
    let (presets, mut menu) = neutral_menu();
    menu.set_training_category(0);
    menu.menu_hidden = false;
    menu.input(0, &presets);
    let row = menu.row;
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_ne!(menu.row, row);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_ne!(menu.row, row);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_eq!(menu.training_category, 1);
    assert!(menu.dropdown_title().is_none());
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_eq!(menu.training_category, 1, "held page button must not repeat");
    menu.input(0, &presets);
    menu.input(MAPPER_ZR, &presets);
    assert_eq!(menu.training_category, 1);
}

#[test]
fn face_shortcuts_are_inert_and_actions_undo_without_face_buttons() {
    let (presets, mut menu) = neutral_menu();
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.menu_hidden = false;
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    let appearance = menu.appearance;
    let face = MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y;
    let consumed = menu.input(MAPPER_L | MENU_STICK_CLICK | face | DPAD_UP, &presets);
    assert_eq!(menu.appearance, appearance);
    assert_eq!(consumed & face, 0);
    assert!(!menu.telemetry_toggle_requested);
    click_with_l(&mut menu, &presets);
    assert_eq!(menu.appearance, Default::default());
    menu.input(MAPPER_L | DPAD_LEFT, &presets);
    assert!(!menu.telemetry_toggle_requested);
    assert_eq!(menu.appearance_row, MenuSelection::APPEARANCE_ROWS - 1);
    click_with_l(&mut menu, &presets);
    assert_eq!(menu.appearance, Default::default());
    assert!(menu.menu_action_cursor.is_none());
}

#[test]
fn unified_menu_is_toggleable_and_gates_training_tools_without_changing_live_choices() {
    let (presets, mut menu) = neutral_menu();
    menu.begin_match();
    menu.input_with_editing(0, &presets, false);
    assert!(menu.menu_hidden);
    menu.input_with_editing(MAPPER_MINUS, &presets, false);
    assert!(!menu.menu_hidden && menu.training_categories_active);
    menu.input_with_editing(0, &presets, false);
    battle_page(&mut menu, &presets, 1);
    assert_eq!(menu.training_category, 1);
    press_in_battle(&mut menu, &presets, MENU_STICK_CLICK);
    assert!(!menu.recipe_editing);
    press_in_battle(&mut menu, &presets, MAPPER_B);
    assert!(!menu.managing());
    menu.set_training_category(2);
    menu.row = MenuRow::AutoTech;
    let enabled = menu.auto_tech;
    press_in_battle(&mut menu, &presets, MAPPER_L | DPAD_RIGHT);
    assert_eq!(menu.auto_tech, !enabled);
    menu.input_with_editing(MAPPER_L | DPAD_RIGHT, &presets, false);
    assert_eq!(menu.auto_tech, !enabled);
    menu.input_with_editing(0, &presets, false);
    battle_page(&mut menu, &presets, 3);
    assert_eq!(
        menu.training_category, 3,
        "fighter settings remain viewable outside Training"
    );
    assert!(!menu.tuning_save_requested);
    press_in_battle(&mut menu, &presets, MAPPER_Y);
    assert!(!menu.telemetry_toggle_requested && !menu.save_requested);
    menu.set_training_category(0);
    menu.input_with_editing(0, &presets, true);
    select_menu_action(&mut menu, &presets, "Edit sequence", true);
    assert!(menu.recipe_editing);
    menu.input_with_editing(MAPPER_L, &presets, true);
    assert!(
        menu.recipe_editing,
        "Training editor must survive the next frame"
    );
    let choices = menu.choices;
    menu.input_with_editing(0, &presets, false);
    assert!(!menu.recipe_editing);
    assert_eq!(menu.choices, choices);
    menu.input_with_editing(MENU_STICK_CLICK, &presets, false);
    menu.input_with_editing(MAPPER_MINUS, &presets, false);
    assert!(menu.menu_hidden);
}

#[test]
fn unified_recipe_editor_keeps_test_and_save_reachable_with_navigation_modifier() {
    let (presets, mut menu) = neutral_menu();
    menu.set_training_category(0);
    menu.menu_hidden = false;
    menu.input_with_editing(0, &presets, true);
    select_menu_action(&mut menu, &presets, "Edit sequence", true);
    assert!(menu.recipe_editing);
    menu.input_with_editing(0, &presets, true);
    select_menu_action(&mut menu, &presets, "Test / stop sequence", true);
    assert_eq!(
        menu.preview_slot,
        Some(PresetSlot::Neutral),
        "test: {:?}",
        menu.save_status
    );
    menu.input_with_editing(0, &presets, true);
    select_menu_action(&mut menu, &presets, "Save sequence", true);
    assert!(menu.save_requested, "save: {:?}", menu.save_status);
}

#[test]
fn page_bar_works_away_from_top_and_preserves_shoulders() {
    let (presets, mut menu) = neutral_menu();
    toggle_with_minus(&mut menu, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    let choices = menu.choices;
    menu.input(0, &presets);
    super::tests::page_input(&mut menu, &presets, MAPPER_ZR, true);
    assert_eq!(menu.training_category, 1);
    assert_eq!(menu.row, MenuRow::XSequence);
    for _ in 0..100 {
        menu.input(MAPPER_ZR, &presets);
    }
    assert_eq!(menu.training_category, 1);
    assert_eq!(menu.choices, choices);
    assert_eq!(
        menu.input(0, &presets) & MAPPER_ZR,
        0,
        "the menu releases the trigger when navigation ends"
    );
    super::tests::page_input(&mut menu, &presets, MAPPER_ZL, true);
    assert_eq!(menu.training_category, 0);
    menu.input(0, &presets);
    select_menu_action(&mut menu, &presets, "Edit sequence", true);
    assert!(menu.recipe_editing);
    menu.input(0, &presets);
    menu.input(MAPPER_ZR, &presets);
    assert!(menu.recipe_editing);
    assert_eq!(
        menu.training_category, 0,
        "shoulders never navigate the editor"
    );
    menu.input(0, &presets);
    select_menu_action(&mut menu, &presets, "Back", true);
    assert!(!menu.recipe_editing && menu.quick_menu);
    assert!(menu.training_categories_active);
    assert_eq!(menu.display_rows(), &MenuSelection::TRAINING_LEDGE_ROWS);
    menu.input(0, &presets);
    let row = menu.row;
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_ne!(menu.row, row);
}

#[test]
fn long_list_choice_repeat_and_page_jump_preserve_single_press_toggles() {
    let source = (0..20)
        .map(|delay| format!("[{FIXTURE_NAME}.neutral.n{delay}]\nstart_delay={delay}\nactions=a\n"))
        .collect::<String>();
    let presets = fixture_presets(&source);
    let mut menu = MenuSelection::new(&presets);
    toggle_with_minus(&mut menu, &presets);
    let initial_choice = menu.choices[0];
    assert_eq!(menu.input(MAPPER_L | MAPPER_R | DPAD_RIGHT, &presets) & MAPPER_R, 0);
    assert_ne!(
        menu.choices[0], initial_choice,
        "R accelerates D-pad choice navigation"
    );
    menu.set_training_category(2);
    menu.row = MenuRow::AutoTech;
    menu.input(0, &presets);
    let initial = menu.auto_tech;
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    for _ in 0..120 {
        menu.input(MAPPER_L, &presets);
    }
    assert_eq!(menu.auto_tech, !initial);
}

#[test]
fn fighter_setting_navigation_repeats_and_jumps_only_visible_rows() {
    let (presets, mut menu) = neutral_menu();
    menu.show();
    menu.input(0, &presets);
    menu.set_training_category(3);
    let visible = menu.tuning_rows().collect::<Vec<_>>();
    menu.tuning_row = visible[0];
    assert_eq!(menu.input(MAPPER_L | MAPPER_R | DPAD_DOWN, &presets) & MAPPER_R, 0);
    let with_r = menu.tuning_row;
    menu.input(0, &presets);
    menu.tuning_row = visible[0];
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_ne!(with_r, visible[0], "R accelerates visible-row navigation");
    assert_ne!(
        menu.tuning_row, visible[0],
        "fresh D-pad navigates visible settings"
    );
    let once = menu.tuning_row;
    menu.input(0, &presets);
    for _ in 0..24 {
        menu.input(MAPPER_L | DPAD_DOWN, &presets);
    }
    assert_ne!(menu.tuning_row, once);
    assert!(menu.tuning_rows().any(|row| row == menu.tuning_row));
}

#[test]
fn fighter_sections_toggle_on_release_and_preserve_focus_across_pages() {
    use crate::fighters::fighter_tuning::COUNT;
    let (presets, mut menu) = neutral_menu();
    menu.open_category(3);
    menu.input(MAPPER_L, &presets);
    let header = menu.tuning_row;
    let section = header - COUNT;
    let collapsed = menu.tuning_rows().count();
    let revision = menu.recipe_revision;
    for direction in [DPAD_RIGHT, DPAD_RIGHT, DPAD_LEFT, DPAD_LEFT] {
        for _ in 0..32 {
            menu.input(MAPPER_L | direction, &presets);
            assert_eq!(menu.tuning_section_expanded(section), direction == DPAD_RIGHT);
            assert_eq!(menu.tuning_row, header);
        }
        menu.input(0, &presets);
    }
    assert_eq!(menu.recipe_revision, revision, "headers never edit fighter tuning");
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    assert!(!menu.tuning_section_expanded(section));
    menu.input(MAPPER_L, &presets);
    assert!(menu.tuning_section_expanded(section));
    assert!(menu.menu_action_cursor.is_none());
    assert!(menu.tuning_rows().count() > collapsed);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    let field = menu.tuning_row;
    assert!(field < COUNT);
    menu.set_training_category(2);
    menu.set_training_category(3);
    assert_eq!(menu.tuning_row, field);
    menu.tuning_row = header;
    click_with_l(&mut menu, &presets);
    assert!(!menu.tuning_section_expanded(section));
    assert_eq!(menu.tuning_rows().count(), collapsed);
    assert_eq!(menu.recipe_revision, revision);
}

#[test]
fn reverting_saved_grab_lookahead_clears_the_warning_only_after_the_last_edit() {
    use crate::config::fighter::{GRAB_DODGE_LOOKAHEAD, SHIELD_HOLD};
    let (presets, mut menu) = neutral_menu();
    menu.input(0, &presets);
    menu.open_category(3);
    menu.tuning_expanded = u8::MAX;
    menu.tuning.0[GRAB_DODGE_LOOKAHEAD] = Some(3.5);
    menu.tuning.0[SHIELD_HOLD] = Some(4.0);
    menu.saved_tuning = menu.tuning;
    for (row, button, dirty) in [
        (GRAB_DODGE_LOOKAHEAD, DPAD_RIGHT, true),
        (SHIELD_HOLD, DPAD_RIGHT, true),
        (GRAB_DODGE_LOOKAHEAD, DPAD_LEFT, true),
        (SHIELD_HOLD, DPAD_LEFT, false),
    ] {
        menu.tuning_row = row;
        menu.input(MAPPER_L | button, &presets);
        menu.input(0, &presets);
        assert_eq!(menu.has_edits(), dirty);
        assert_eq!(menu.save_status.as_deref(), dirty.then_some("Unsaved fighter settings"));
    }
}

#[test]
fn controller_reaches_every_visible_setting_and_assist_across_the_roster() {
    use crate::config::fighter::{Tuning, COUNT, LABELS};
    let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    for profile in profiles.all_profiles() {
        let presets = profile.menu_options;
        let press = |menu: &mut MenuSelection, direction| {
            let consumed = menu.input(MAPPER_L | direction, &presets);
            assert_eq!(consumed & direction, direction);
            menu.input(0, &presets);
        };
        for native in [false, true] {
            let mut menu = MenuSelection::new(&presets);
            menu.apply_fighter_bindings(&presets, profile.fighter_kind);
            menu.native_body_available = native;
            menu.tuning_values = Default::default();
            menu.input(0, &presets);
            menu.open_category(3);
            let start = menu.tuning_row;
            let mut seen = [false; COUNT];
            for _ in 0..COUNT + MenuSelection::TUNING_SECTIONS.len() {
                let index = menu.tuning_row;
                if index >= COUNT {
                    press(&mut menu, DPAD_RIGHT);
                    assert!(menu.tuning_section_expanded(index - COUNT));
                } else {
                    assert!(!seen[index], "duplicate {}", LABELS[index]);
                    seen[index] = true;
                    let panel = menu.recipe_panel(&presets);
                    assert!(panel.body[panel.focus.unwrap()].contains(LABELS[index]));
                    let before = menu.tuning.0;
                    let initial = menu.resolved_tuning_value(index);
                    let (_, max, _) = Tuning::bounds(index);
                    press(&mut menu, if initial < max { DPAD_RIGHT } else { DPAD_LEFT });
                    assert_ne!(menu.resolved_tuning_value(index), initial, "{}", LABELS[index]);
                    menu.tuning.0[index] = before[index];
                    assert_eq!(menu.tuning.0, before, "unrelated edit from {}", LABELS[index]);
                }
                press(&mut menu, DPAD_DOWN);
                if menu.tuning_row == start {
                    break;
                }
            }
            assert_eq!(menu.tuning_row, start);
            for index in 0..COUNT {
                assert_eq!(seen[index], menu.tuning_visible(index), "{}", LABELS[index]);
            }
            menu.open_category(2);
            let rows: Vec<_> = menu.visible_rows().collect();
            assert!(!rows.is_empty());
            for row in rows {
                assert_eq!(menu.row, row);
                let initial = menu.mode_enabled(row);
                menu.input(MAPPER_L | DPAD_RIGHT, &presets);
                if row == MenuRow::AutoMash {
                    assert!(menu.toggle_mash);
                } else {
                    assert_eq!(menu.mode_enabled(row), Some(!initial.unwrap()), "{row:?}");
                    menu.input(0, &presets);
                    press(&mut menu, DPAD_LEFT);
                    assert_eq!(menu.mode_enabled(row), initial);
                }
                menu.input(0, &presets);
                press(&mut menu, DPAD_DOWN);
            }
        }
    }
}

#[test]
fn modified_setting_jump_opens_section_and_reset_is_section_scoped() {
    use crate::fighters::fighter_tuning::*;
    let (presets, mut menu) = neutral_menu();
    menu.set_training_category(3);
    menu.tuning.0[AUTO_SPACING_POKE] = Some(2.);
    menu.tuning.0[SHIELD_FORECAST] = Some(8.);
    assert!(menu.open_dropdown("Modified settings", &presets));
    let labels = menu.command_labels();
    let cursor = labels.iter().position(|label| label.starts_with(LABELS[SHIELD_FORECAST])).unwrap();
    assert!(labels[cursor].ends_with(" -> 8"));
    menu.choose_dropdown(cursor);
    assert_eq!(menu.tuning_row, SHIELD_FORECAST);
    assert!(menu.tuning_section_expanded(MenuSelection::tuning_section_index(SHIELD_FORECAST)));
    assert!(menu.tuning_rows().any(|index| index == SHIELD_FORECAST));
    assert!(menu.open_dropdown("Restore section", &presets));
    menu.choose_dropdown(0);
    assert_eq!(menu.tuning.0[SHIELD_FORECAST], Some(8.), "cancel leaves settings unchanged");
    assert!(menu.open_dropdown("Restore section", &presets));
    menu.choose_dropdown(1);
    assert_eq!(menu.tuning.0[SHIELD_FORECAST], None);
    assert_eq!(menu.tuning.0[AUTO_SPACING_POKE], Some(2.));
    assert!(!menu.menu_actions().contains(&"Category"));
    assert!(!menu.open_dropdown("Category", &presets));
}

#[test]
fn unconfigured_x_passes_through_and_short_hop_recipes_remain_available() {
    let (presets, mut menu) = neutral_menu();
    menu.input(0, &presets);
    assert_eq!(menu.input(MAPPER_X, &presets) & MAPPER_X, 0);
    assert!(menu.preview_slot.is_none());
    menu.input(0, &presets);
    assert_eq!(menu.input(MAPPER_Y, &presets) & MAPPER_Y, 0);
    assert!(menu.preview_slot.is_none());

    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.x.hop]\nstart_delay=0\nactions=short_hop:1\ndefault=true\n"));
    let mut menu = MenuSelection::new(&presets);
    menu.input(0, &presets);
    assert_ne!(menu.input(MAPPER_X, &presets) & MAPPER_X, 0);
    assert_eq!(menu.preview_slot, Some(PresetSlot::X));
    assert_eq!(MenuSelection::QUICK_ROWS.len(), PresetSlot::MANUAL.len());
}

#[test]
fn jab_then_grab_remains_physical_without_a_shortcut() {
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    for buttons in [0, MAPPER_A, 0, MAPPER_R, MAPPER_R, 0] {
        assert_eq!(menu.input(buttons, &presets) & (MAPPER_A | MAPPER_R), 0);
        assert!(menu.preview_slot.is_none());
    }
}

#[test]
fn compact_selector_preserves_unassigned_manual_buttons() {
    let (presets, mut menu) = neutral_menu();
    menu.show_quick();
    menu.input(0, &presets);
    let mut overlay = crate::manual_controls::ManualOverlay::default();
    for button in [MAPPER_A, MAPPER_B, MAPPER_Y, MAPPER_R] {
        menu.input(0, &presets);
        let consumed = menu.input(button, &presets);
        let frame = overlay.apply_controls(
            crate::shared::native_input::ButtonTrace {
                held: button,
                pressed: button,
                ..Default::default()
            },
            [0.0; 2],
            crate::manual_controls::TurboOutput::default(),
            consumed,
            0,
            0,
        );
        assert_eq!(frame.buttons.held & button, button);
        assert_eq!(frame.buttons.pressed & button, button);
        assert!(menu.preview_slot.is_none() && !menu.managing() && !menu.save_requested);
    }
}

#[test]
fn direct_preview_tests_highlighted_recipe_once_and_manual_attack_cancels_without_swallowing_a() {
    let (presets, mut menu) = neutral_menu();
    menu.show_quick();
    menu.input(0, &presets);
    select_menu_action(&mut menu, &presets, "Test / stop sequence", true);
    assert_eq!(menu.preview_slot, Some(PresetSlot::Neutral));
    menu.input(MAPPER_L, &presets);
    let revision = menu.revision;
    for _ in 0..20 {
        menu.input(MAPPER_L, &presets);
    }
    assert_eq!(menu.revision, revision);
    select_menu_action(&mut menu, &presets, "Test / stop sequence", true);
    assert!(menu.preview_slot.is_none()); // Second command stops the test.
    menu.input(0, &presets);
    select_menu_action(&mut menu, &presets, "Test / stop sequence", true);
    let consumed = menu.input(MAPPER_A, &presets);
    assert!(menu.preview_slot.is_none() && menu.cancel_pending);
    assert_eq!(consumed & MAPPER_A, 0);
    menu.input(0, &presets);
}

#[test]
fn compact_navigation_blocks_l_autopilot_and_l3_preview() {
    let (presets, mut menu) = neutral_menu();
    menu.menu_hidden = false;
    menu.show_quick();
    menu.input(0, &presets);
    menu.input(MAPPER_L, &presets);
    let consumed = menu.input(MAPPER_L, &presets);
    assert!(!menu.cancel_pending);
    assert_ne!(consumed & MAPPER_L, 0); // Navigation owns L.
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::Jump);
    assert!(!menu.cancel_pending);
    assert!(!menu.ledge_held(MAPPER_L | DPAD_DOWN));
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert!(!menu.ledge_held(MAPPER_L | DPAD_DOWN));
    menu.input(MAPPER_L, &presets);
    assert!(!menu.ledge_held(MAPPER_L));
    menu.input(MAPPER_L | MENU_L3, &presets);
    assert!(menu.preview_slot.is_none(), "gameplay L3 cannot start a test");
    menu.input(MAPPER_L, &presets);
    assert!(!menu.ledge_held(MAPPER_L));
    menu.input(0, &presets);
    menu.row = MenuRow::Neutral;
    select_menu_action(&mut menu, &presets, "Test / stop sequence", true);
    assert_eq!(menu.preview_slot, Some(PresetSlot::Neutral));
    select_menu_action(&mut menu, &presets, "Test / stop sequence", true);
    menu.input(0, &presets); // Explicit stop revokes L until its real release.
    menu.input(MAPPER_L, &presets);
    assert!(menu.preview_slot.is_none());
    menu.input(MAPPER_L, &presets);
    assert!(
        !menu.ledge_held(MAPPER_L) && menu.quick_menu && !menu.menu_hidden,
        "held={} quick={} hidden={} cancel={} ready={}",
        menu.ledge_held(MAPPER_L),
        menu.quick_menu,
        menu.menu_hidden,
        menu.cancel_pending,
        menu.ledge_ready
    );
}

#[test]
fn fighter_button_recipe_is_one_shot_and_suppresses_held_jump_until_release() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.x.route]\nname=My X\ndefault=true\nstart_delay=2\nactions=press:a:4\n\
         [{FIXTURE_NAME}.y.route]\ndefault=true\nstart_delay=0\nactions=grab\n"));
    let mut menu = MenuSelection::new(&presets);
    menu.input(0, &presets);
    assert_ne!(menu.input(MAPPER_X, &presets) & MAPPER_X, 0);
    assert_eq!(menu.preview_slot, Some(PresetSlot::X));
    menu.preview_slot = None; // Native timeline completion.
    for _ in 0..10 {
        assert_ne!(menu.input(MAPPER_X, &presets) & MAPPER_X, 0);
        assert!(
            menu.preview_slot.is_none(),
            "holding never repeats a completed recipe"
        );
    }
    menu.input(0, &presets);
    menu.input(MAPPER_Y, &presets);
    assert_eq!(menu.preview_slot, Some(PresetSlot::Y));
    assert_ne!(menu.input(MAPPER_Y, &presets) & MAPPER_Y, 0);
    menu.reset_inputs();
    menu.input(MAPPER_Y, &presets);
    assert!(
        menu.preview_slot.is_none(),
        "a reset must not synthesize a held press"
    );
}

#[test]
fn normal_button_is_permanent_and_has_a_saveable_builtin_page() {
    let (presets, mut menu) = neutral_menu();
    menu.show_quick();
    menu.row = MenuRow::XSequence;
    menu.choices[5] = presets.list(PresetSlot::X).options.len();
    menu.input(0, &presets);
    assert_eq!(
        menu.choice(&presets, PresetSlot::X, menu.choices[5]).unwrap().id,
        "__normal_button"
    );
    select_menu_action(&mut menu, &presets, "Edit sequence", true);
    assert!(menu.recipe_editing);
    assert_eq!(
        menu.choice(&presets, PresetSlot::X, menu.choices[5]).unwrap().id,
        "__normal_button"
    );
    assert_eq!(
        menu.choice(&presets, PresetSlot::X, presets.list(PresetSlot::X).options.len())
            .unwrap()
            .id,
        "__normal_button"
    );
}

#[test]
fn same_named_button_defaults_resolve_independently_for_every_fighter() {
    let roster = FighterProfiles::default();
    let source: String = roster.all_profiles().map(|profile| {
        format!(
            "[{}.x.shared]\ndefault=true\nstart_delay={}\nactions=jab\n",
            profile.name, profile.fighter_kind,
        )
    }).collect();
    let catalog = Catalog::parse(&source).unwrap();
    let profiles = FighterProfiles::with_catalog(&catalog);
    for profile in profiles.all_profiles() {
        let presets = &profile.menu_options;
        let mut menu = MenuSelection::new(presets);
        menu.apply_fighter_bindings(presets, profile.fighter_kind);
        let settings = menu.settings(presets, profile.apply(AssistSettings::default()));
        let sequence = settings.sequence_overrides[PresetSlot::X as usize].unwrap();
        assert_eq!(i32::from(sequence.start_delay), profile.fighter_kind, "{}", profile.name);
    }
}

#[test]
fn focusing_controls_cannot_keep_a_released_hold_recipe_running() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.y.repeat]\ndefault=true\nwhile_held=true\nstart_delay=0\nactions=jab\n"));
    let mut menu = MenuSelection::new(&presets);
    menu.set_training_category(1);
    menu.menu_hidden = false;
    menu.input(0, &presets);
    menu.input(MAPPER_Y, &presets);
    assert_eq!(menu.held_binding, Some(PresetSlot::Y));
    menu.input(MAPPER_Y | MAPPER_L | MENU_STICK_CLICK, &presets);
    assert_eq!(menu.preview_slot, Some(PresetSlot::Y));
    menu.input(MAPPER_L, &presets);
    assert_eq!(menu.menu_action_cursor, Some(0));
    assert!(menu.cancel_pending);
    assert_eq!(menu.preview_slot, None);
    assert_eq!(menu.held_binding, None);
    assert!(!menu.reserves_automatic_modes());
}

#[test]
fn button_release_finishes_current_pass_without_cancelling_playback() {
    for hold in [false, true] {
        let presets = fixture_presets(&format!("[{FIXTURE_NAME}.y.repeat]\ndefault=true\nwhile_held={hold}\nstart_delay=0\nactions=tap:a:0:-0.6:1:11:120\n"));
        let mut menu = MenuSelection::new(&presets);
        menu.input(0, &presets);
        menu.input(MAPPER_Y, &presets);
        assert_eq!(menu.preview_slot, Some(PresetSlot::Y));
        assert_eq!(
            menu.held_binding,
            if hold { Some(PresetSlot::Y) } else { None }
        );
        let revision = menu.revision;
        for _ in 0..5 {
            menu.input(MAPPER_Y, &presets);
        }
        assert_eq!(menu.revision, revision);
        menu.input(0, &presets);
        assert_eq!(menu.preview_slot, Some(PresetSlot::Y));
        assert!(menu.button_repeat_released());
        assert!(!menu.cancel_pending);
    }
}

#[test]
fn training_only_editor_gate_keeps_compact_choices_and_closes_existing_editor() {
    let (presets, mut menu) = neutral_menu();
    menu.show_quick();
    menu.row = MenuRow::XSequence;
    menu.input_with_editing(0, &presets, false);
    let choices = menu.choices;
    menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &presets, false);
    assert!(menu.quick_menu && !menu.recipe_editing && !menu.menu_hidden);
    assert_eq!(
        menu.choices, choices,
        "blocked editor must not create a recipe"
    );
    menu.input_with_editing(0, &presets, true);
    menu.show();
    menu.row = MenuRow::XSequence;
    menu.choices[PresetSlot::X as usize] = presets.list(PresetSlot::X).options.len();
    select_menu_action(&mut menu, &presets, "Edit sequence", true);
    assert!(
        menu.recipe_editing,
        "Training retains the editor: {:?}",
        menu.recipe_panel(&presets).into_lines()
    );
    let edited_choices = menu.choices;
    menu.input_with_editing(0, &presets, false);
    assert!(menu.quick_menu && !menu.recipe_editing && !menu.menu_hidden);
    assert_eq!(
        menu.choices, edited_choices,
        "leaving Training preserves recipes"
    );
}

#[test]
fn training_category_rows_keep_all_existing_training_options() {
    let (_, mut menu) = neutral_menu();
    menu.show();
    assert_eq!(menu.display_rows(), &MenuSelection::TRAINING_LEDGE_ROWS);

    for (category, expected) in [
        (0, MenuRow::Neutral),
        (1, MenuRow::XSequence),
        (2, MenuRow::AutoReact),
        (3, MenuRow::FighterSettings),
        (4, MenuRow::FighterSettings),
    ] {
        menu.set_training_category(category);
        if category == MenuSelection::APPEARANCE_CATEGORY {
            assert!(menu.appearance_page());
            assert!(menu.display_rows().is_empty());
        } else {
            assert_eq!(menu.display_rows()[0], expected);
        }
        if category < 3 {
            assert!(menu.row_visible(menu.row));
        }
    }
}

#[test]
fn held_triggers_never_switch_pages() {
    let (presets, mut menu) = neutral_menu();
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.input(0, &presets);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MAPPER_ZL, &presets);
    assert!(menu.diagnostics_page());
    for _ in 0..100 {
        menu.input(MAPPER_L | MAPPER_ZL, &presets);
        assert!(menu.diagnostics_page());
        assert!(menu.dropdown_title().is_none());
    }
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_eq!(menu.training_category, 0);
}

#[test]
fn training_category_navigation_uses_visible_rows_and_horizontal_value_edits() {
    let (presets, mut menu) = neutral_menu();
    menu.show();
    menu.input(0, &presets);
    menu.set_training_category(0);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::Jump);
    menu.set_training_category(2);
    assert_eq!(menu.row, MenuRow::AutoReact);
    menu.row = MenuRow::OutOfShield;
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::GrabDodge);
    menu.row = MenuRow::AutoReact;
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::AutoShield);
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::HeldLedge);
    assert!(!menu.row_visible(MenuRow::XSequence));
    let was_disabled = menu.held_ledge_disabled;
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    assert_eq!(menu.held_ledge_disabled, !was_disabled);
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::AutoSpacing);
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    assert_eq!(menu.row, MenuRow::AutoTech);
    menu.set_training_category(2);
    assert!(menu.row_visible(MenuRow::AutoTech));
    menu.row = MenuRow::AutoReact;
    menu.input(0, &presets);
    select_menu_action(&mut menu, &presets, "Open rule list", true);
    assert!(menu.assist_rule_page(), "reaction editing remains accessible");
}

#[test]
fn standalone_auto_shield_toggle_does_not_disable_ledge_defense() {
    let (presets, mut menu) = neutral_menu();
    menu.show();
    menu.set_training_category(2);
    menu.row = MenuRow::AutoShield;
    assert!(menu.row_visible(MenuRow::AutoShield));
    assert!(!menu.auto_shield);
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_RIGHT, &presets);
    assert!(menu.auto_shield);
    menu.input(0, &presets);
    menu.input(MAPPER_L | DPAD_LEFT, &presets);
    assert!(!menu.auto_shield);
}

#[test]
fn menu_has_five_ledge_rows_and_separate_buttons_assists_without_editor_or_preview() {
    let (presets, mut menu) = neutral_menu();
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    menu.input_with_editing(0, &presets, false);
    assert!(!menu.menu_hidden);
    assert_eq!(
        menu.display_rows()
            .iter()
            .filter(|row| menu.row_visible(**row))
            .count(),
        5
    );
    assert!(!menu.row_visible(MenuRow::XSequence));
    press_in_battle(&mut menu, &presets, MAPPER_X);
    assert!(menu.preview_slot.is_none() && menu.editor.is_none());
    menu.input_with_editing(0, &presets, false);
    battle_page(&mut menu, &presets, 1);
    assert!(menu.button_menu && !menu.modes_menu && !menu.recipe_editing && menu.editor.is_none());
    assert!(menu.row_visible(MenuRow::XSequence));
    assert!(!menu.row_visible(MenuRow::AutoTech) && !menu.row_visible(MenuRow::Neutral));
    menu.input_with_editing(0, &presets, false);
    battle_page(&mut menu, &presets, 2);
    assert!(menu.modes_menu && !menu.button_menu);
    assert!(menu.row_visible(MenuRow::AutoTech) && !menu.row_visible(MenuRow::XSequence));
    menu.input_with_editing(MAPPER_L | DPAD_RIGHT, &presets, false);
    assert!(menu.modes_menu);
    menu.row = MenuRow::AutoTech;
    let enabled = menu.auto_tech;
    press_in_battle(&mut menu, &presets, MAPPER_L | DPAD_RIGHT);
    assert_eq!(menu.auto_tech, !enabled);
    menu.input_with_editing(0, &presets, false);
    battle_page(&mut menu, &presets, 0);
    assert!(!menu.button_menu && !menu.modes_menu && menu.row == MenuRow::Neutral);
    menu.input_with_editing(MAPPER_Y | MAPPER_A | MAPPER_B, &presets, false);
    assert!(!menu.save_requested && !menu.default_requested && !menu.managing());
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.button_menu && menu.row == MenuRow::Neutral);
}

#[test]
fn fresh_session_loads_saved_changes_additions_deletions_and_defaults() {
    let initial = &format!("[{FIXTURE_NAME}.neutral.old]\nstart_delay=0\nname=Old\nactions=grab\n\
         [{FIXTURE_NAME}.neutral.remove]\nstart_delay=0\nactions=jab\n\
         [{FIXTURE_NAME}.x.first]\nstart_delay=0\nactions=jab\n");
    let presets = fixture_presets(initial);
    let latest = Catalog::parse(&format!("[{FIXTURE_NAME}.neutral.old]\nstart_delay=0\nname=Renamed\nactions=wait:4,grab\n\
         [{FIXTURE_NAME}.neutral.new]\nstart_delay=0\nname=New\ndefault=true\nactions=neutral_air\n\
         [{FIXTURE_NAME}.x.first]\nstart_delay=0\nactions=jab\n\
         [{FIXTURE_NAME}.x.new]\nstart_delay=0\ndefault=true\nactions=down_tilt\n")).unwrap();
    let mut menu = MenuSelection::new(&presets);
    menu.load_saved_recipes(&presets, &latest, FIXTURE_KIND);
    let selected = menu.choice(&presets, PresetSlot::Neutral, menu.choices[0]).unwrap();
    assert_eq!(selected.id, "new");
    assert_eq!(
        menu.choice(&presets, PresetSlot::Neutral, 0).unwrap().name,
        "Renamed"
    );
    assert!(
        menu.choice(&presets, PresetSlot::Neutral, 1).is_none(),
        "deleted startup choice stays deleted"
    );
    assert_eq!(menu.choice(&presets, PresetSlot::X, menu.choices[5]).unwrap().id, "new");
    assert!(menu.editor.is_none());
    let saved_actions = menu.settings(&presets, AssistSettings::default()).sequence_overrides[0];
    menu.choices[0] = 0; // Temporary match selection must not replace startup default.
    drop(menu);
    let mut next = MenuSelection::new(&presets);
    next.load_saved_recipes(&presets, &latest, FIXTURE_KIND);
    assert_eq!(
        next.settings(&presets, AssistSettings::default())
            .sequence_overrides[0],
        saved_actions
    );
    assert_eq!(
        next.choice(&presets, PresetSlot::Neutral, next.choices[0])
            .unwrap()
            .id,
        "new"
    );
    assert!(next.editor.is_none() && next.save_status.is_none());
}

include!("settings_menu_buttons_match.rs");

#[test]
fn saved_button_defaults_restore_by_identity_with_all_timings_and_loop_flags() {
    use crate::sequence_config::toml_format::persist;
    for slot in PresetSlot::ALL.into_iter().filter(|slot| slot.is_button()) {
        let source = format!(
            "[{FIXTURE_NAME}.{}.old]\nstart_delay=0\ndefault=true\nactions='jab:4'\n",
            slot.token()
        );
        let profiles = FighterProfiles::with_catalog(&Catalog::parse_toml(&source).unwrap());
        let presets = profiles.profile(FIXTURE_KIND).unwrap().menu_options;
        let sequence = Catalog::parse_toml(&format!("[{FIXTURE_NAME}.x.new]\nstart_delay=3\nwhile_held=true\nground_only=true\nactions='facing_input:b:1:1:160,wait:7,drift:opponent:1:40'\n")).unwrap().entries()[0].sequence;
        let updated = persist::update_named(
            &source,
            FIXTURE_KIND,
            slot,
            "new",
            sequence,
            true,
            Some("My edited default"),
        )
        .unwrap();
        let updated = persist::set_default(&updated, FIXTURE_KIND, slot, "new").unwrap();
        let saved = Catalog::parse_toml(&updated).unwrap();
        for _ in 0..2 {
            let mut menu = MenuSelection::new(&presets);
            menu.load_saved_recipes(&presets, &saved, FIXTURE_KIND);
            let index = menu.choices[slot as usize];
            let choice = menu.choice(&presets, slot, index).unwrap();
            assert_eq!(choice.id, "new");
            assert_eq!(choice.name, "My edited default");
            assert_eq!(choice.sequence, sequence);
            assert_eq!(
                menu.settings(&presets, AssistSettings::default()).sequence_overrides[slot as usize],
                Some(sequence)
            );
            menu.input(0, &presets);
            menu.input(slot.button(), &presets);
            assert_eq!(menu.preview_slot, Some(slot));
            menu.choices[slot as usize] = 0; // Temporary swaps must not overwrite the saved default.
        }
    }
}

#[test]
fn reload_and_cold_start_only_assign_explicit_button_defaults() {
    for slot in PresetSlot::BUTTONS {
        let token = slot.token();
        let source = format!("[{FIXTURE_NAME}.{token}.old]\nstart_delay=0\ndefault=true\nactions=b:4\n");
        let presets = fixture_presets(&source);
        let reaction = format!("[{FIXTURE_NAME}.auto_react.rule]\nstart_delay=0\nreaction=auto_roll:20:12\nactions=jab:4\n");
        let fallback = crate::config::button_bindings::Builtin::default_for(slot).choice_id();
        let two_choices = |default: &str| format!(
            "{reaction}[{FIXTURE_NAME}.{token}.first]\nstart_delay=0\nactions=b:4\n[{FIXTURE_NAME}.{token}.second]\n{default}start_delay=0\nactions=a:4\n"
        );
        for (text, expected) in [
            (String::new(), fallback),
            (reaction.to_owned(), fallback),
            (two_choices(""), fallback),
            (two_choices("default=true\n"), "second"),
            (source.replace("default=true", "default=false"), fallback),
        ] {
            let saved = Catalog::parse(&text).unwrap();
            let cold = fixture_presets(&text);
            let cold_menu = MenuSelection::new(&cold);
            let cold_choice = cold_menu.choice(&cold, slot, cold_menu.choices[slot as usize]).unwrap();
            assert_eq!(cold_choice.id, expected);
            let mut next = MenuSelection::new(&presets);
            next.load_saved_recipes(&presets, &saved, FIXTURE_KIND);
            let choice = next.choice(&presets, slot, next.choices[slot as usize]).unwrap();
            assert_eq!(choice.id, cold_choice.id);
            assert_eq!(choice.sequence, cold_choice.sequence);
            assert_eq!(
                next.settings(&presets, AssistSettings::default()).sequence_overrides[slot as usize],
                cold_menu.settings(&cold, AssistSettings::default()).sequence_overrides[slot as usize]
            );
        }
    }
}

#[test]
fn menu_starts_hidden_and_minus_preserves_choices_in_every_scene() {
    let (presets, mut menu) = neutral_menu();
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    menu.input_with_editing(0, &presets, false);
    assert!(!menu.menu_hidden && menu.quick_menu);
    let row_before_l = menu.row;
    menu.input_with_editing(MAPPER_L, &presets, false);
    assert!(!menu.cancel_pending);
    assert_eq!(menu.row, row_before_l);
    menu.input_with_editing(0, &presets, false);
    menu.held_ledge_disabled = true;
    menu.row = MenuRow::Jump;
    let revision = menu.content_revision;
    let cancel_pending = menu.cancel_pending;
    menu.input_with_editing(MAPPER_MINUS, &presets, false);
    assert!(menu.menu_hidden);
    assert_eq!(menu.row, MenuRow::Jump);
    assert!(menu.held_ledge_disabled);
    assert_eq!(menu.content_revision, revision);
    assert_eq!(menu.cancel_pending, cancel_pending);
    for _ in 0..20 {
        menu.input_with_editing(MAPPER_MINUS, &presets, false);
        assert!(menu.menu_hidden);
    }
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.menu_hidden);
    assert_eq!(menu.row, MenuRow::Jump);
    assert!(menu.held_ledge_disabled);
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    assert!(menu.menu_hidden);
    menu.input_with_editing(0, &presets, true);
    menu.input_with_editing(0, &presets, false);
    assert!(
        menu.menu_hidden,
        "scene changes preserve an explicitly hidden selector"
    );
    assert!(menu.editor.is_none() && menu.catalog.is_none());
    let mut training = MenuSelection::new(&presets);
    training.input_with_editing(0, &presets, true);
    assert!(training.menu_hidden);
}

#[test]
fn menu_navigation_shoulders_stay_quarantined_until_physical_release() {
    let presets = neutral_presets();
    let layout = ControlLayout::Default;
    for training in [false, true] {
        for page in MenuSelection::PAGE_ORDER {
            for shoulders in [MAPPER_ZL, MAPPER_ZR, MAPPER_ZL | MAPPER_ZR] {
                let mut menu = MenuSelection::new(&presets);
                menu.set_training_category(page);
                menu.menu_hidden = false;
                let sample = |menu: &mut MenuSelection, physical| {
                    menu.set_binding_input(physical, layout);
                    menu.input_with_editing(layout.policy_buttons(physical), &presets, training)
                };
                sample(&mut menu, 0);
                assert_eq!(sample(&mut menu, shoulders) & shoulders, 0, "manual shoulders pass through");
                sample(&mut menu, 0);
                assert_eq!(sample(&mut menu, MAPPER_L | shoulders) & shoulders, shoulders);
                let selected = menu.current_page();
                for _ in 0..3 {
                    assert_eq!(sample(&mut menu, shoulders) & shoulders, shoulders, "releasing L must not leak navigation shoulders");
                    assert_eq!(menu.current_page(), selected);
                }
                assert_eq!(sample(&mut menu, 0) & shoulders, shoulders, "release edge remains owned");
                assert_eq!(sample(&mut menu, 0) & shoulders, 0);
                assert_eq!(sample(&mut menu, shoulders) & shoulders, 0, "fresh manual shoulders pass through");
                assert!(menu.preview_slot.is_none());
            }
        }
    }
}

#[test]
fn menu_navigation_quarantine_preserves_independent_manual_shoulder() {
    let (presets, mut menu) = neutral_menu();
    menu.set_training_category(0);
    menu.menu_hidden = false;
    menu.input(0, &presets);
    menu.input(MAPPER_L | MAPPER_ZL, &presets);
    let consumed = menu.input(MAPPER_ZL | MAPPER_ZR | MAPPER_R, &presets);
    assert_ne!(consumed & MAPPER_ZL, 0);
    assert_eq!(consumed & (MAPPER_ZR | MAPPER_R), 0);
    menu.input(MAPPER_ZR | MAPPER_R, &presets);
    assert_eq!(menu.input(MAPPER_ZL | MAPPER_ZR | MAPPER_R, &presets) & (MAPPER_ZL | MAPPER_ZR | MAPPER_R), 0);
}

#[test]
fn menu_navigation_click_release_stays_owned_when_l_releases_together() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.r3.manual]\nbuiltin=normal\ndefault=true\n"));
    for dropdown in [false, true] {
        let mut menu = MenuSelection::new(&presets);
        menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
        menu.menu_hidden = false;
        menu.input(0, &presets);
        if dropdown {
            menu.set_training_category(3);
            assert!(menu.open_dropdown("Restore section", &presets));
        }
        let cursor = menu.menu_action_cursor;
        menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
        assert_ne!(menu.input(0, &presets) & MENU_STICK_CLICK, 0);
        assert!(!menu.select_pending);
        assert_eq!(menu.menu_action_cursor, cursor);
        assert_eq!(menu.input(0, &presets) & MENU_STICK_CLICK, 0);
        if !dropdown {
            menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
            assert_ne!(menu.input(MAPPER_L, &presets) & MENU_STICK_CLICK, 0);
            assert_eq!(menu.input(0, &presets) & MENU_STICK_CLICK, 0);
        }
    }
}

#[test]
fn menu_navigation_shoulders_stay_owned_when_menu_closes() {
    let (presets, mut menu) = neutral_menu();
    menu.set_training_category(0);
    menu.menu_hidden = false;
    menu.input(0, &presets);
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert_ne!(menu.input(MAPPER_L | MAPPER_ZR | MAPPER_MINUS, &presets) & MAPPER_ZR, 0);
    assert!(menu.menu_hidden);
    assert_ne!(menu.input(MAPPER_ZR, &presets) & MAPPER_ZR, 0);
    assert_ne!(menu.input(0, &presets) & MAPPER_ZR, 0);
    assert_eq!(menu.input(MAPPER_ZR, &presets) & MAPPER_ZR, 0);
    menu.input(0, &presets);
    menu.menu_hidden = false;
    assert_eq!(menu.input(MAPPER_L | MAPPER_ZR | MAPPER_MINUS, &presets) & MAPPER_ZR, 0);
    assert!(menu.menu_hidden);
    assert_eq!(menu.input(MAPPER_ZR, &presets) & MAPPER_ZR, 0, "a fresh shoulder on close was not used to navigate");
}

#[test]
fn save_close_only_owns_previously_used_shoulders() {
    for (held, fresh) in [(MAPPER_ZL, MAPPER_ZR), (MAPPER_ZR, MAPPER_ZL)] {
        let (presets, mut menu) = neutral_menu();
        menu.menu_hidden = false;
        menu.input(0, &presets);
        assert_eq!(menu.wait_for_save(MAPPER_L | held), MAPPER_L | held);
        let close = menu.wait_for_save(MAPPER_L | held | fresh | MAPPER_MINUS);
        assert_eq!(close, MAPPER_L | held | MAPPER_MINUS);
        assert!(menu.menu_hidden);
        assert_eq!(menu.input(held | fresh, &presets) & (held | fresh), held);
        assert_eq!(menu.input(0, &presets) & (held | fresh), held);
        assert_eq!(menu.input(held | fresh, &presets) & (held | fresh), 0);
    }
}

fn dpad_grab_presets() -> MenuPresets {
    fixture_presets(&format!("[{FIXTURE_NAME}.dpad_down.saved]\ndefault=true\nstart_delay=0\nactions=grab:4\n"))
}

#[test]
fn menu_l_navigation_requires_direction_release_before_gameplay() {
    let presets = dpad_grab_presets();
    let mut menu = MenuSelection::new(&presets);
    press_in_battle(&mut menu, &presets, MAPPER_MINUS);
    menu.input_with_editing(0, &presets, false);
    let down = DPAD_DOWN;
    let row = menu.row;
    let content_revision = menu.content_revision;
    menu.input_with_editing(MAPPER_L, &presets, false);
    assert!(!menu.cancel_pending);
    assert_eq!(menu.content_revision, content_revision);
    assert!(menu.preview_slot.is_none());
    let consumed = menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | down, &presets, false);
    assert_ne!(consumed & down, 0);
    assert_eq!(menu.row, MenuRow::Jump);
    assert!(menu.preview_slot.is_none());
    menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | down, &presets, false);
    assert!(
        menu.preview_slot.is_none(),
        "a held navigation direction stays suppressed"
    );
    let consumed = menu.input_with_editing(down, &presets, false);
    assert_eq!(menu.preview_slot, None);
    assert_ne!(consumed & down, 0);
    menu.input_with_editing(0, &presets, false);
    menu.input_with_editing(0, &presets, false);
    menu.input_with_editing(down, &presets, false);
    assert_eq!(menu.preview_slot, Some(PresetSlot::DpadDown));
    assert_ne!(menu.row, row);
}

#[test]
fn visible_navigation_and_minus_preserve_running_dpad_sequence_in_both_scenes() {
    let presets = dpad_grab_presets();
    for training in [false, true] {
        let mut menu = MenuSelection::new(&presets);
        menu.input_with_editing(0, &presets, training);
        if menu.menu_hidden {
            menu.input_with_editing(MAPPER_MINUS, &presets, training);
            menu.input_with_editing(0, &presets, training);
        }
        let row = menu.row;
        menu.input_with_editing(DPAD_DOWN, &presets, training);
        assert_eq!(menu.row, row, "D-pad without L is gameplay");
        assert_eq!(menu.preview_slot, Some(PresetSlot::DpadDown));
        menu.block_binding_starts(true);
        menu.input_with_editing(0, &presets, training);
        menu.input_with_editing(MAPPER_L, &presets, training);
        menu.input_with_editing(MAPPER_L | DPAD_DOWN, &presets, training);
        assert_eq!(menu.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!menu.cancel_pending);
        assert!(!menu.ledge_held(MAPPER_L | DPAD_DOWN));
        menu.input_with_editing(MAPPER_L | MAPPER_MINUS, &presets, training);
        assert!(menu.menu_hidden);
        assert_eq!(menu.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!menu.cancel_pending);
        menu.input_with_editing(MAPPER_L, &presets, training);
        menu.input_with_editing(MAPPER_L | MAPPER_MINUS, &presets, training);
        assert!(!menu.menu_hidden);
        assert_eq!(menu.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!menu.cancel_pending);
    }
}

#[test]
fn training_custom_button_sequence_can_be_selected_edited_and_saved() {
    let presets = fixture_presets("");
    for slot in PresetSlot::BUTTONS {
        let mut menu = MenuSelection::new(&presets);
        menu.show_quick();
        menu.row = MenuSelection::QUICK_ROWS[slot as usize];
        menu.input(0, &presets);
        let custom = presets.list(slot).options.len() + PresetSlot::BUTTON_CUSTOM_OFFSET;
        for _ in 0..slot.templates() {
            if menu.choices[slot as usize] == custom {
                break;
            }
            menu.input(MAPPER_L | DPAD_RIGHT, &presets);
            menu.input(0, &presets);
        }
        assert_eq!(menu.choices[slot as usize], custom, "{slot:?}");
        select_menu_action(&mut menu, &presets, "Edit sequence", true);
        menu.input(0, &presets);
        assert!(menu.recipe_editing && menu.editor.is_some());
        menu.input(MAPPER_L | DPAD_DOWN, &presets);
        menu.input(0, &presets);
        select_menu_action(&mut menu, &presets, "Confirm focused item", true);
        menu.input(MAPPER_L, &presets);
        menu.input(MAPPER_L | DPAD_RIGHT, &presets); // Jumps group.
        select_menu_action(&mut menu, &presets, "Confirm focused item", true);
        menu.input(0, &presets);
        let sequence = menu.recipe_snapshot(&presets, slot, custom).unwrap();
        assert!(sequence.len > 0 && sequence.builtin.is_none());
        select_menu_action(&mut menu, &presets, "Save sequence", true);
        assert!(menu.save_requested);
        let saved = crate::sequence_config::toml_format::persist::update_named(
            "",
            FIXTURE_KIND,
            slot,
            "menu_custom",
            sequence,
            true,
            Some("My sequence"),
        )
        .unwrap();
        let saved_catalog = Catalog::parse_toml(&saved).unwrap();
        assert_eq!(saved_catalog.entries()[0].sequence, sequence);
        let reloaded = FighterProfiles::with_catalog(&saved_catalog).profile(FIXTURE_KIND).unwrap().menu_options;
        let restored = MenuSelection::new(&reloaded);
        assert_eq!(restored.choices[slot as usize], slot.default_index(1));
        assert_eq!(restored.recipe_snapshot(&reloaded, slot, 0), Some(sequence));
        menu.complete_recipe_save(&presets, slot, custom, sequence, Some("My sequence"));
        menu.show_quick();
        let choice = menu.choice(&presets, slot, custom).unwrap();
        assert_eq!(choice.name, "My sequence");
        assert!(!choice.allow_new);
        menu.input_with_editing(0, &presets, false);
        let mut found = false;
        for _ in 0..slot.templates() {
            found |= menu.choices[slot as usize] == custom;
            menu.choices[slot as usize] = menu.cycle_visible(&presets, slot, true, true);
        }
        assert!(found);
    }
}

fn unassigned_x_menu() -> (MenuPresets, MenuSelection) {
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    menu.show_quick();
    menu.row = MenuRow::XSequence;
    menu.input(0, &presets);
    (presets, menu)
}

#[test]
fn builtin_manage_add_opens_a_blank_button_editor() {
    let (presets, mut menu) = unassigned_x_menu();
    select_menu_action(&mut menu, &presets, "Edit sequence", true);
    select_menu_action(&mut menu, &presets, "Manage recipe", true);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    select_menu_action(&mut menu, &presets, "Confirm selected item / erase character", true);
    assert!(menu.recipe_editing && !menu.managing());
    let index = menu.choices[PresetSlot::X as usize];
    let choice = menu.choice(&presets, PresetSlot::X, index).unwrap();
    assert!(choice.allow_new && choice.sequence.builtin.is_none());
    assert!(choice
        .sequence
        .actions()
        .iter()
        .all(|action| matches!(action, crate::sequence_config::Action::Empty)));
    assert!(menu
        .editor
        .as_ref()
        .unwrap()
        .has((PresetSlot::X as usize, index)));
}

#[test]
fn saved_builtin_choices_are_not_duplicated_and_legacy_default_names_are_normalized() {
    use crate::config::button_bindings::Builtin;
    let text = &format!("[{FIXTURE_NAME}.y.first]\nbuiltin=ledge_trump\ndefault=true\n\
         [{FIXTURE_NAME}.y.second]\nbuiltin=ledge_trump\n\
         [{FIXTURE_NAME}.x.normal]\nbuiltin=normal\nname=Short hop\ndefault=true\n");
    let presets = fixture_presets(text);
    let mut menu = MenuSelection::new(&presets);
    menu.load_saved_recipes(&presets, &Catalog::parse(text).unwrap(), FIXTURE_KIND);
    for slot in [PresetSlot::X, PresetSlot::Y] {
        let builtin = if slot == PresetSlot::X {
            Builtin::Normal
        } else {
            Builtin::LedgeTrump
        };
        let choices = menu.visible_choices(&presets, slot);
        assert_eq!(
            choices
                .iter()
                .filter(|index| { menu.source(&presets, slot, **index).unwrap().builtin() == Some(builtin) })
                .count(),
            1
        );
        assert!(choices.contains(&menu.choices[slot as usize]));
    }
    assert_eq!(
        menu.choice(&presets, PresetSlot::X, menu.choices[PresetSlot::X as usize])
            .unwrap()
            .name,
        "Default"
    );
    let changed = &format!("[{FIXTURE_NAME}.x.new_normal]\nbuiltin=normal\nname=Short hop\ndefault=true\n");
    menu.load_saved_recipes(&presets, &Catalog::parse(changed).unwrap(), FIXTURE_KIND);
    let choice = menu
        .choice(&presets, PresetSlot::X, menu.choices[PresetSlot::X as usize])
        .unwrap();
    assert_eq!(choice.id, "new_normal");
    assert_eq!(choice.name, "Default");
}

#[test]
fn physical_edit_opens_custom_steps_and_blank_steps_leave_x_available() {
    let (presets, mut menu) = unassigned_x_menu();
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    let edit = menu.menu_actions().iter().position(|action| *action == "Edit sequence").unwrap();
    for _ in 0..edit {
        menu.input(MAPPER_L, &presets);
        menu.input(MAPPER_L | DPAD_DOWN, &presets);
    }
    click_with_l(&mut menu, &presets);
    assert!(menu.recipe_editing && !menu.quick_menu);
    assert!(menu.recipe_panel(&presets).body.iter().any(|line| line.contains("custom sequence")));
    click_with_l(&mut menu, &presets);
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    let panel = menu.recipe_panel(&presets);
    let focused_field = panel.rows[panel.focus.unwrap()].field;
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | DPAD_DOWN, &presets);
    let panel = menu.recipe_panel(&presets);
    assert_ne!(panel.rows[panel.focus.unwrap()].field, focused_field);
    menu.input(0, &presets);
    assert_eq!(menu.input(MAPPER_X, &presets) & MAPPER_X, 0);
    assert_eq!(menu.preview_slot, None);
}
