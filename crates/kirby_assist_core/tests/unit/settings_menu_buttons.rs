use super::*;
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::Catalog;
use crate::shared::native_input::*;
fn presets(source: &str) -> MenuPresets {
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(&Catalog::parse(source).unwrap())
        .unwrap();
    profiles.profile(6).unwrap().menu_options
}

fn configured() -> MenuPresets {
    presets("[kirby.neutral.n]\nstart_delay=0\nactions=grab\n")
}

fn action(m: &mut MenuSelection, p: &MenuPresets, label: &str, training: bool) -> u32 {
    super::select_menu_action(m, p, label, training)
}

fn category(m: &mut MenuSelection, p: &MenuPresets, forward: bool, training: bool) -> u32 {
    if !m.training_categories_active {
        m.set_training_category(0);
    }
    let next = MenuSelection::adjacent_page(m.current_page(), forward);
    let _ = training;
    super::tests::choose_page(m, p, next)
}

#[test]
fn navigation_requires_l_and_page_selection_requires_confirmation() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(0);
    m.menu_hidden = false;
    m.input(0, &p);
    let row = m.row;
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_ne!(m.row, row);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_ne!(m.row, row);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MAPPER_ZR, &p);
    assert_eq!(m.training_category, 1);
    assert!(m.dropdown_title().is_none());
    m.input(MAPPER_L | MAPPER_ZR, &p);
    assert_eq!(m.training_category, 1, "held page button must not repeat");
    m.input(0, &p);
    m.input(MAPPER_ZR, &p);
    assert_eq!(m.training_category, 1);
}

#[test]
fn face_shortcuts_are_inert_and_actions_save_without_face_buttons() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    m.menu_hidden = false;
    m.input(0, &p);
    let appearance = m.appearance;
    let face = MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y;
    let consumed = m.input(MAPPER_L | MENU_STICK_CLICK | face | DPAD_UP, &p);
    assert_eq!(m.appearance, appearance);
    assert_eq!(consumed & face, 0);
    assert!(!m.appearance_save_requested);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    assert!(m.appearance_save_requested);
    m.input(MAPPER_L | DPAD_LEFT, &p);
    assert!(!m.appearance_save_requested);
    assert_eq!(m.appearance_row, MenuSelection::APPEARANCE_ROWS - 1);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    assert!(m.appearance_save_requested);
    assert!(m.menu_action_cursor.is_none());
}

#[test]
fn unified_menu_is_toggleable_and_gates_training_tools_without_changing_live_choices() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.begin_match();
    m.input_with_editing(0, &p, false);
    assert!(m.menu_hidden);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(!m.menu_hidden && m.training_categories_active);
    m.input_with_editing(0, &p, false);
    let consumed = category(&mut m, &p, true, false);
    assert_ne!(consumed & MENU_STICK_CLICK, 0);
    assert_eq!(m.training_category, 1);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MENU_STICK_CLICK, &p, false);
    assert!(!m.recipe_editing);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_B, &p, false);
    assert!(!m.managing());
    m.set_training_category(2);
    m.row = MenuRow::AutoTech;
    let enabled = m.auto_tech;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
    assert_eq!(m.auto_tech, !enabled);
    m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
    assert_eq!(m.auto_tech, !enabled);
    m.input_with_editing(0, &p, false);
    category(&mut m, &p, true, false);
    assert_eq!(
        m.training_category, 3,
        "fighter settings remain viewable outside Training"
    );
    assert!(!m.tuning_save_requested);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_Y, &p, false);
    assert!(!m.appearance_save_requested && !m.save_requested);
    m.set_training_category(0);
    m.input_with_editing(0, &p, true);
    action(&mut m, &p, "Edit sequence", true);
    assert!(m.recipe_editing);
    m.input_with_editing(MAPPER_L, &p, true);
    assert!(
        m.recipe_editing,
        "Training editor must survive the next frame"
    );
    let choices = m.choices;
    m.input_with_editing(0, &p, false);
    assert!(!m.recipe_editing);
    assert_eq!(m.choices, choices);
    m.input_with_editing(MENU_STICK_CLICK, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
}

#[test]
fn unified_recipe_editor_keeps_test_and_save_reachable_with_navigation_modifier() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(0);
    m.menu_hidden = false;
    m.input_with_editing(0, &p, true);
    action(&mut m, &p, "Edit sequence", true);
    assert!(m.recipe_editing);
    m.input_with_editing(0, &p, true);
    action(&mut m, &p, "Test / stop sequence", true);
    assert_eq!(
        m.preview_slot,
        Some(PresetSlot::Neutral),
        "test: {:?}",
        m.save_status
    );
    m.input_with_editing(0, &p, true);
    action(&mut m, &p, "Save sequence", true);
    assert!(m.save_requested, "save: {:?}", m.save_status);
}

#[test]
fn page_bar_works_away_from_top_and_preserves_shoulders() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    let choices = m.choices;
    m.input(0, &p);
    assert_ne!(category(&mut m, &p, true, true) & MENU_STICK_CLICK, 0);
    assert_eq!(m.training_category, 1);
    assert_eq!(m.row, MenuRow::XSequence);
    for _ in 0..100 {
        m.input(MAPPER_ZR, &p);
    }
    assert_eq!(m.training_category, 1);
    assert_eq!(m.choices, choices);
    assert_eq!(
        m.input(0, &p) & MAPPER_ZR,
        0,
        "the menu never owns the trigger"
    );
    category(&mut m, &p, false, true);
    assert_eq!(m.training_category, 0);
    m.input(0, &p);
    action(&mut m, &p, "Edit sequence", true);
    assert!(m.recipe_editing);
    m.input(0, &p);
    m.input(MAPPER_ZR, &p);
    assert!(m.recipe_editing);
    assert_eq!(
        m.training_category, 0,
        "shoulders never navigate the editor"
    );
    m.input(0, &p);
    action(&mut m, &p, "Back", true);
    assert!(!m.recipe_editing && m.quick_menu);
    assert!(m.training_categories_active);
    assert_eq!(m.display_rows(), &MenuSelection::TRAINING_LEDGE_ROWS);
    m.input(0, &p);
    let row = m.row;
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_ne!(m.row, row);
}

#[test]
fn long_list_choice_repeat_and_page_jump_preserve_single_press_toggles() {
    let source = (0..20)
        .map(|i| format!("[kirby.neutral.n{i}]\nstart_delay={i}\nactions=a\n"))
        .collect::<String>();
    let p = presets(&source);
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    let initial_choice = m.choices[0];
    assert_eq!(m.input(MAPPER_L | MAPPER_R | DPAD_RIGHT, &p) & MAPPER_R, 0);
    assert_ne!(
        m.choices[0], initial_choice,
        "R accelerates D-pad choice navigation"
    );
    m.set_training_category(2);
    m.row = MenuRow::AutoTech;
    m.input(0, &p);
    let initial = m.auto_tech;
    m.input(MAPPER_L | DPAD_RIGHT, &p);
    m.input(MAPPER_L, &p);
    for _ in 0..120 {
        m.input(MAPPER_L, &p);
    }
    assert_eq!(m.auto_tech, !initial);
}

#[test]
fn fighter_setting_navigation_repeats_and_jumps_only_visible_rows() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.input(0, &p);
    m.set_training_category(3);
    let visible = m.tuning_rows().collect::<Vec<_>>();
    m.tuning_row = visible[0];
    assert_eq!(m.input(MAPPER_L | MAPPER_R | DPAD_DOWN, &p) & MAPPER_R, 0);
    let with_r = m.tuning_row;
    m.input(0, &p);
    m.tuning_row = visible[0];
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_ne!(with_r, visible[0], "R accelerates visible-row navigation");
    assert_ne!(
        m.tuning_row, visible[0],
        "fresh D-pad navigates visible settings"
    );
    let once = m.tuning_row;
    m.input(0, &p);
    for _ in 0..24 {
        m.input(MAPPER_L | DPAD_DOWN, &p);
    }
    assert_ne!(m.tuning_row, once);
    assert!(m.tuning_rows().any(|row| row == m.tuning_row));
}

#[test]
fn fighter_sections_toggle_on_release_and_preserve_focus_across_pages() {
    use crate::fighters::fighter_tuning::COUNT;
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.open_category(3);
    m.input(MAPPER_L, &p);
    let header = m.tuning_row;
    let section = header - COUNT;
    let collapsed = m.tuning_rows().count();
    let revision = m.recipe_revision;
    for direction in [DPAD_RIGHT, DPAD_RIGHT, DPAD_LEFT, DPAD_LEFT] {
        for _ in 0..32 {
            m.input(MAPPER_L | direction, &p);
            assert_eq!(m.tuning_section_expanded(section), direction == DPAD_RIGHT);
            assert_eq!(m.tuning_row, header);
        }
        m.input(0, &p);
    }
    assert_eq!(m.recipe_revision, revision, "headers never edit fighter tuning");
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    assert!(!m.tuning_section_expanded(section));
    m.input(MAPPER_L, &p);
    assert!(m.tuning_section_expanded(section));
    assert!(m.menu_action_cursor.is_none());
    assert!(m.tuning_rows().count() > collapsed);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    let field = m.tuning_row;
    assert!(field < COUNT);
    m.set_training_category(2);
    m.set_training_category(3);
    assert_eq!(m.tuning_row, field);
    m.tuning_row = header;
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    assert!(!m.tuning_section_expanded(section));
    assert_eq!(m.tuning_rows().count(), collapsed);
    assert_eq!(m.recipe_revision, revision);
}

#[test]
fn reverting_saved_kirby_grab_reach_clears_the_warning_only_after_the_last_edit() {
    use crate::config::fighter::{GRAB_RANGE, SHIELD_HOLD};
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.open_category(3);
    m.tuning_expanded = u8::MAX;
    m.tuning.0[GRAB_RANGE] = Some(15.0);
    m.tuning.0[SHIELD_HOLD] = Some(4.0);
    m.saved_tuning = m.tuning;
    for (row, button, dirty) in [
        (GRAB_RANGE, DPAD_RIGHT, true),
        (SHIELD_HOLD, DPAD_RIGHT, true),
        (GRAB_RANGE, DPAD_LEFT, true),
        (SHIELD_HOLD, DPAD_LEFT, false),
    ] {
        m.tuning_row = row;
        m.input(MAPPER_L | button, &p);
        m.input(0, &p);
        assert_eq!(m.has_edits(), dirty);
        assert_eq!(m.save_status.as_deref(), dirty.then_some("Unsaved fighter settings"));
    }
}

#[test]
fn kirby_controller_reaches_every_visible_fighter_setting_and_assist() {
    use crate::config::fighter::{Tuning, COUNT, LABELS};
    let p = configured();
    let press = |m: &mut MenuSelection, direction| {
        let consumed = m.input(MAPPER_L | direction, &p);
        assert_eq!(consumed & direction, direction);
        m.input(0, &p);
    };
    for native in [false, true] {
        let mut m = MenuSelection::new(&p);
        m.y_fighter_kind = crate::fighters::fighter_kinds::KIRBY;
        m.native_body_available = native;
        m.tuning_values = Tuning::values(AssistSettings {
            fighter_kind: m.y_fighter_kind, ..Default::default()
        });
        m.input(0, &p);
        m.open_category(3);
        let start = m.tuning_row;
        let mut seen = [false; COUNT];
        for _ in 0..COUNT + MenuSelection::TUNING_SECTIONS.len() {
            let i = m.tuning_row;
            if i >= COUNT {
                press(&mut m, DPAD_RIGHT);
                assert!(m.tuning_section_expanded(i - COUNT));
            } else {
                assert!(!seen[i], "duplicate {}", LABELS[i]);
                seen[i] = true;
                let panel = m.recipe_panel(&p);
                assert!(panel.body[panel.focus.unwrap()].contains(LABELS[i]));
                let before = m.tuning.0;
                let initial = m.resolved_tuning_value(i);
                let (_, max, _) = Tuning::bounds(i);
                press(&mut m, if initial < max { DPAD_RIGHT } else { DPAD_LEFT });
                assert_ne!(m.resolved_tuning_value(i), initial, "{}", LABELS[i]);
                m.tuning.0[i] = before[i];
                assert_eq!(m.tuning.0, before, "unrelated edit from {}", LABELS[i]);
            }
            press(&mut m, DPAD_DOWN);
            if m.tuning_row == start { break; }
        }
        assert_eq!(m.tuning_row, start);
        for i in 0..COUNT {
            assert_eq!(seen[i], m.tuning_visible(i), "{}", LABELS[i]);
            if native && Tuning::body_dimension(i) { assert!(!seen[i]); }
        }
        m.open_category(2);
        let rows: Vec<_> = m.visible_rows().collect();
        assert!(!rows.is_empty());
        for row in rows {
            assert_eq!(m.row, row);
            let initial = m.mode_enabled(row);
            m.input(MAPPER_L | DPAD_RIGHT, &p);
            if row == MenuRow::AutoMash {
                assert!(m.toggle_mash);
            } else {
                assert_eq!(m.mode_enabled(row), Some(!initial.unwrap()), "{row:?}");
                m.input(0, &p);
                press(&mut m, DPAD_LEFT);
                assert_eq!(m.mode_enabled(row), initial);
            }
            m.input(0, &p);
            press(&mut m, DPAD_DOWN);
        }
    }
}

#[test]
fn modified_setting_jump_opens_section_and_reset_is_section_scoped() {
    use crate::fighters::fighter_tuning::*;
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(3);
    m.tuning.0[GRAB_RANGE] = Some(12.);
    m.tuning.0[SHIELD_FORECAST] = Some(8.);
    assert!(m.open_dropdown("Modified settings", &p));
    let cursor = m.command_labels().iter().position(|label| label == LABELS[SHIELD_FORECAST]).unwrap();
    m.choose_dropdown(cursor);
    assert_eq!(m.tuning_row, SHIELD_FORECAST);
    assert!(m.tuning_section_expanded(MenuSelection::tuning_section_index(SHIELD_FORECAST)));
    assert!(m.tuning_rows().any(|i| i == SHIELD_FORECAST));
    assert!(m.open_dropdown("Restore section", &p));
    m.choose_dropdown(0);
    assert_eq!(m.tuning.0[SHIELD_FORECAST], Some(8.), "cancel leaves settings unchanged");
    assert!(m.open_dropdown("Restore section", &p));
    m.choose_dropdown(1);
    assert_eq!(m.tuning.0[SHIELD_FORECAST], None);
    assert_eq!(m.tuning.0[GRAB_RANGE], Some(12.));
    assert!(!m.menu_actions().contains(&"Category"));
    assert!(!m.open_dropdown("Category", &p));
}

#[test]
fn unconfigured_x_passes_through_and_short_hop_recipes_remain_available() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    assert_eq!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
    assert!(m.preview_slot.is_none());
    m.input(0, &p);
    assert_eq!(m.input(MAPPER_Y, &p) & MAPPER_Y, 0);
    assert!(m.preview_slot.is_none());

    let p = presets("[kirby.x.hop]\nstart_delay=0\nactions=short_hop:1\ndefault=true\n");
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    assert_ne!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
    assert_eq!(m.preview_slot, Some(PresetSlot::X));
    assert_eq!(MenuSelection::QUICK_ROWS.len(), PresetSlot::COUNT);
}
#[test]
fn legacy_combo_binding_is_hidden_and_y_passes_through_without_a_recipe() {
    let p = presets("");
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    assert_eq!(m.input(MAPPER_Y, &p) & MAPPER_Y, 0);
    m.modes_menu = true;
    assert!(m.display_rows()
        .iter()
        .all(|row| !matches!(row.label(), "Y native mode" | "Jab+Grab followup")));
}

#[test]
fn jab_then_grab_remains_physical_without_a_shortcut() {
    let p = presets("");
    let mut menu = MenuSelection::new(&p);
    for buttons in [0, MAPPER_A, 0, MAPPER_R, MAPPER_R, 0] {
        assert_eq!(menu.input(buttons, &p) & (MAPPER_A | MAPPER_R), 0);
        assert!(menu.preview_slot.is_none());
    }
}

#[test]
fn compact_selector_preserves_unassigned_manual_buttons() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show_quick();
    m.input(0, &p);
    let mut overlay = crate::manual_controls::ManualOverlay::default();
    for button in [MAPPER_A, MAPPER_B, MAPPER_Y, MAPPER_R] {
        m.input(0, &p);
        let consumed = m.input(button, &p);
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
        assert!(m.preview_slot.is_none() && !m.managing() && !m.save_requested);
    }
}

#[test]
fn direct_preview_tests_highlighted_recipe_once_and_manual_attack_cancels_without_swallowing_a() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show_quick();
    m.input(0, &p);
    action(&mut m, &p, "Test / stop sequence", true);
    assert_eq!(m.preview_slot, Some(PresetSlot::Neutral));
    m.input(MAPPER_L, &p);
    let revision = m.revision;
    for _ in 0..20 {
        m.input(MAPPER_L, &p);
    }
    assert_eq!(m.revision, revision);
    action(&mut m, &p, "Test / stop sequence", true);
    assert!(m.preview_slot.is_none()); // Second command stops the test.
    m.input(0, &p);
    action(&mut m, &p, "Test / stop sequence", true);
    let consumed = m.input(MAPPER_A, &p);
    assert!(m.preview_slot.is_none() && m.cancel_pending);
    assert_eq!(consumed & MAPPER_A, 0);
    m.input(0, &p);
}

#[test]
fn compact_assigned_l_autopilot_resumes_after_navigation_and_cancels_l3_preview() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.show_quick();
    m.input(0, &p);
    m.input(MAPPER_L, &p);
    let consumed = m.input(MAPPER_L, &p);
    assert!(!m.cancel_pending);
    assert_ne!(consumed & MAPPER_L, 0); // L stays an assist trigger, not native Shield.
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(!m.cancel_pending);
    assert!(m.ledge_held(MAPPER_L | DPAD_DOWN));
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert!(m.ledge_held(MAPPER_L | DPAD_DOWN));
    m.input(MAPPER_L, &p);
    assert!(m.ledge_held(MAPPER_L)); // No L release required after navigation.
    m.input(MAPPER_L | MENU_L3, &p);
    assert!(m.preview_slot.is_none(), "gameplay L3 cannot start a test");
    m.input(MAPPER_L, &p);
    assert!(m.ledge_held(MAPPER_L));
    m.input(0, &p);
    m.row = MenuRow::Neutral;
    action(&mut m, &p, "Test / stop sequence", true);
    assert_eq!(m.preview_slot, Some(PresetSlot::Neutral));
    action(&mut m, &p, "Test / stop sequence", true);
    m.input(0, &p); // Explicit stop revokes L until its real release.
    m.input(MAPPER_L, &p);
    assert!(m.preview_slot.is_none());
    m.input(MAPPER_L, &p);
    assert!(
        m.ledge_held(MAPPER_L) && m.quick_menu && !m.menu_hidden,
        "held={} quick={} hidden={} cancel={} ready={}",
        m.ledge_held(MAPPER_L),
        m.quick_menu,
        m.menu_hidden,
        m.cancel_pending,
        m.trigger_ready
    );
}

#[test]
fn fighter_button_recipe_is_one_shot_and_suppresses_held_jump_until_release() {
    let p = presets("[kirby.x.route]\nname=My X\ndefault=true\nstart_delay=2\nactions=hold:a:4\n[kirby.y.route]\ndefault=true\nstart_delay=0\nactions=grab\n");
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    assert_ne!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
    assert_eq!(m.preview_slot, Some(PresetSlot::X));
    m.preview_slot = None; // Native timeline completion.
    for _ in 0..10 {
        assert_ne!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
        assert!(
            m.preview_slot.is_none(),
            "holding never repeats a completed recipe"
        );
    }
    m.input(0, &p);
    m.input(MAPPER_Y, &p);
    assert_eq!(m.preview_slot, Some(PresetSlot::Y));
    assert_ne!(m.input(MAPPER_Y, &p) & MAPPER_Y, 0);
    m.reset_inputs();
    m.input(MAPPER_Y, &p);
    assert!(
        m.preview_slot.is_none(),
        "a reset must not synthesize a held press"
    );
}

#[test]
fn normal_button_is_permanent_and_has_a_saveable_builtin_page() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show_quick();
    m.row = MenuRow::XSequence;
    m.choices[5] = p.list(PresetSlot::X).options.len();
    m.input(0, &p);
    assert_eq!(
        m.choice(&p, PresetSlot::X, m.choices[5]).unwrap().id,
        "__normal_button"
    );
    action(&mut m, &p, "Edit sequence", true);
    assert!(m.recipe_editing);
    assert_eq!(
        m.choice(&p, PresetSlot::X, m.choices[5]).unwrap().id,
        "__normal_button"
    );
    assert_eq!(
        m.choice(&p, PresetSlot::X, p.list(PresetSlot::X).options.len())
            .unwrap()
            .id,
        "__normal_button"
    );
}

#[test]
fn fighter_button_choices_and_edits_are_not_shared() {
    let c = Catalog::parse("[kirby.x.a]\ndefault=true\nstart_delay=1\nactions=jab\n[yoshi.x.a]\ndefault=true\nstart_delay=4\nactions=grab\n").unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&c).unwrap();
    let kirby = profiles.profile(6).unwrap().menu_options;
    let yoshi = profiles.profile(5).unwrap().menu_options;
    let k = MenuSelection::new(&kirby).settings(&kirby, AssistSettings::default());
    let y = MenuSelection::new(&yoshi).settings(&yoshi, AssistSettings::default());
    assert_eq!(k.sequence_overrides[5].unwrap().start_delay, 1);
    assert_eq!(y.sequence_overrides[5].unwrap().start_delay, 4);
    assert_ne!(k.sequence_overrides[5], y.sequence_overrides[5]);
}

#[test]
fn toolbar_cannot_keep_a_released_hold_recipe_running() {
    let p = presets("[kirby.y.repeat]\ndefault=true\nwhile_held=true\nstart_delay=0\nactions=jab\n");
    let mut m = MenuSelection::new(&p);
    m.set_training_category(1);
    m.menu_hidden = false;
    m.input(0, &p);
    m.input(MAPPER_Y, &p);
    assert_eq!(m.held_binding, Some(PresetSlot::Y));
    m.input(MAPPER_Y | MAPPER_L | MENU_STICK_CLICK, &p);
    assert_eq!(m.preview_slot, Some(PresetSlot::Y));
    m.input(MAPPER_L, &p);
    assert_eq!(m.menu_action_cursor, Some(0));
    assert!(m.cancel_pending);
    assert_eq!(m.preview_slot, None);
    assert_eq!(m.held_binding, None);
    assert!(!m.reserves_automatic_modes());
}

#[test]
fn while_held_button_releases_cancel_but_once_per_press_recipes_keep_running() {
    for hold in [false, true] {
        let p=presets(&format!("[kirby.y.repeat]\ndefault=true\nwhile_held={hold}\nstart_delay=0\nactions=tap:a:0:-0.6:1:11:120\n"));
        let mut m = MenuSelection::new(&p);
        m.input(0, &p);
        m.input(MAPPER_Y, &p);
        assert_eq!(m.preview_slot, Some(PresetSlot::Y));
        assert_eq!(
            m.held_binding,
            if hold { Some(PresetSlot::Y) } else { None }
        );
        let revision = m.revision;
        for _ in 0..5 {
            m.input(MAPPER_Y, &p);
        }
        assert_eq!(m.revision, revision);
        m.input(0, &p);
        assert_eq!(
            m.preview_slot,
            if hold { None } else { Some(PresetSlot::Y) }
        );
        assert_eq!(m.cancel_pending, hold);
    }
}

#[test]
fn training_only_editor_gate_keeps_compact_choices_and_closes_existing_editor() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show_quick();
    m.row = MenuRow::XSequence;
    m.input_with_editing(0, &p, false);
    let choices = m.choices;
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(m.quick_menu && !m.recipe_editing && !m.menu_hidden);
    assert_eq!(
        m.choices, choices,
        "blocked editor must not create a recipe"
    );
    m.input_with_editing(0, &p, true);
    m.show();
    m.row = MenuRow::XSequence;
    m.choices[PresetSlot::X as usize] = p.list(PresetSlot::X).options.len();
    action(&mut m, &p, "Edit sequence", true);
    assert!(
        m.recipe_editing,
        "Training retains the editor: {:?}",
        m.recipe_panel(&p).into_lines()
    );
    let edited_choices = m.choices;
    m.input_with_editing(0, &p, false);
    assert!(m.quick_menu && !m.recipe_editing && !m.menu_hidden);
    assert_eq!(
        m.choices, edited_choices,
        "leaving Training preserves recipes"
    );
}

#[test]
fn training_category_rows_keep_all_existing_training_options() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    assert_eq!(m.display_rows(), &MenuSelection::TRAINING_LEDGE_ROWS);

    for (category, expected) in [
        (0, MenuRow::Neutral),
        (1, MenuRow::XSequence),
        (2, MenuRow::RollRules),
        (3, MenuRow::FighterSettings),
        (4, MenuRow::FighterSettings),
    ] {
        m.set_training_category(category);
        if category == MenuSelection::APPEARANCE_CATEGORY {
            assert!(m.appearance_page());
            assert!(m.display_rows().is_empty());
        } else {
            assert_eq!(m.display_rows()[0], expected);
        }
        if category < 3 {
            assert!(m.row_visible(m.row));
        }
    }
}

#[test]
fn held_triggers_never_switch_pages() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(0);
    m.input(0, &p);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MAPPER_ZL, &p);
    assert_eq!(m.training_category, 5);
    for _ in 0..100 {
        m.input(MAPPER_L | MAPPER_ZL, &p);
        assert_eq!(m.training_category, 5);
        assert!(m.dropdown_title().is_none());
    }
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MAPPER_ZR, &p);
    assert_eq!(m.training_category, 0);
}

#[test]
fn training_category_navigation_uses_visible_rows_and_horizontal_value_edits() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.input(0, &p);
    m.set_training_category(0);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::Jump);
    m.set_training_category(2);
    assert_eq!(m.row, MenuRow::RollRules);
    m.row = MenuRow::OutOfShield;
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::GrabDodge);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::AutoShield);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::HeldLedge, "Kirby has no reflect option");
    assert!(!m.row_visible(MenuRow::AutoReflect));
    assert!(!m.row_visible(MenuRow::XSequence));
    let was_disabled = m.held_ledge_disabled;
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_RIGHT, &p);
    m.input(MAPPER_L, &p);
    assert_eq!(m.held_ledge_disabled, !was_disabled);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::AutoSpacing);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::AutoTech);
    m.set_training_category(2);
    assert!(m.row_visible(MenuRow::AutoTech));
    m.row = MenuRow::RollRules;
    m.input(0, &p);
    action(&mut m, &p, "Open rule list", true);
    assert!(m.assist_rule_page(), "reaction editing remains accessible");
}

#[test]
fn standalone_auto_shield_toggle_does_not_disable_ledge_defense() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.set_training_category(2);
    m.row = MenuRow::AutoShield;
    assert!(m.row_visible(MenuRow::AutoShield));
    assert!(!m.auto_shield_active(false, true));
    assert!(m.auto_shield_active(true, true));
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_RIGHT, &p);
    assert!(m.auto_shield);
    assert!(m.auto_shield_active(false, true));
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_LEFT, &p);
    assert!(!m.auto_shield);
    assert!(m.auto_shield_active(true, true));
    assert!(!m.auto_shield_active(true, false));
}

#[test]
fn menu_has_five_ledge_rows_and_separate_buttons_assists_without_editor_or_preview() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    assert!(!m.menu_hidden);
    assert_eq!(
        m.display_rows()
            .iter()
            .filter(|r| m.row_visible(**r))
            .count(),
        5
    );
    assert!(!m.row_visible(MenuRow::XSequence));
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_X, &p, false);
    assert!(m.preview_slot.is_none() && m.editor.is_none());
    m.input_with_editing(0, &p, false);
    action(&mut m, &p, "Button bindings", false);
    assert!(m.button_menu && !m.modes_menu && !m.recipe_editing && m.editor.is_none());
    assert!(m.row_visible(MenuRow::XSequence));
    assert!(!m.row_visible(MenuRow::AutoTech) && !m.row_visible(MenuRow::Neutral));
    m.input_with_editing(0, &p, false);
    action(&mut m, &p, "Assist settings", false);
    assert!(m.modes_menu && !m.button_menu);
    assert!(m.row_visible(MenuRow::AutoTech) && !m.row_visible(MenuRow::XSequence));
    m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
    assert!(m.modes_menu, "a held R3 press cannot cycle repeatedly");
    m.row = MenuRow::AutoTech;
    let enabled = m.auto_tech;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
    assert_eq!(m.auto_tech, !enabled);
    m.input_with_editing(0, &p, false);
    action(&mut m, &p, "Ledge page", false);
    assert!(!m.button_menu && !m.modes_menu && m.row == MenuRow::Neutral);
    m.input_with_editing(MAPPER_Y | MAPPER_A | MAPPER_B, &p, false);
    assert!(!m.save_requested && !m.default_requested && !m.managing());
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(!m.button_menu && m.row == MenuRow::Neutral);
}

#[test]
fn fresh_session_loads_saved_changes_additions_deletions_and_defaults() {
    let initial = "[kirby.neutral.old]\nstart_delay=0\nname=Old\nactions=grab\n[kirby.neutral.remove]\nstart_delay=0\nactions=jab\n[kirby.x.first]\nstart_delay=0\nactions=jab\n";
    let p = presets(initial);
    let latest = Catalog::parse("[kirby.neutral.old]\nstart_delay=0\nname=Renamed\nactions=wait:4,grab\n[kirby.neutral.new]\nstart_delay=0\nname=New\ndefault=true\nactions=nair\n[kirby.x.first]\nstart_delay=0\nactions=jab\n[kirby.x.new]\nstart_delay=0\ndefault=true\nactions=down_tilt\n").unwrap();
    let mut m = MenuSelection::new(&p);
    m.load_saved_recipes(&p, &latest, 6);
    let selected = m.choice(&p, PresetSlot::Neutral, m.choices[0]).unwrap();
    assert_eq!(selected.id, "new");
    assert_eq!(
        m.choice(&p, PresetSlot::Neutral, 0).unwrap().name,
        "Renamed"
    );
    assert!(
        m.choice(&p, PresetSlot::Neutral, 1).is_none(),
        "deleted startup choice stays deleted"
    );
    assert_eq!(m.choice(&p, PresetSlot::X, m.choices[5]).unwrap().id, "new");
    assert!(m.editor.is_none());
    let saved_actions = m.settings(&p, AssistSettings::default()).sequence_overrides[0];
    m.choices[0] = 0; // Temporary match selection must not replace startup default.
    drop(m);
    let mut next = MenuSelection::new(&p);
    next.load_saved_recipes(&p, &latest, 6);
    assert_eq!(
        next.settings(&p, AssistSettings::default())
            .sequence_overrides[0],
        saved_actions
    );
    assert_eq!(
        next.choice(&p, PresetSlot::Neutral, next.choices[0])
            .unwrap()
            .id,
        "new"
    );
    assert!(next.editor.is_none() && next.save_status.is_none());
}

include!("settings_menu_buttons_match.rs");

#[test]
fn saved_button_defaults_restore_by_identity_with_all_timings_and_loop_flags() {
    use crate::sequence_config::persist;
    for slot in PresetSlot::ALL.into_iter().filter(|s| s.is_button()) {
        let source = format!(
            "[kirby.{}.old]\nstart_delay=0\ndefault=true\nactions=jab:4\n",
            button_slot_token(slot)
        );
        let p = presets(&source);
        let mut seq=Catalog::parse("[kirby.x.new]\nstart_delay=3\nwhile_held=true\nground_only=true\nactions=facing_input:b:1:1:160,wait:7,drift:opponent:1:40\n").unwrap().entries()[0].sequence;
        seq.while_held = true;
        let updated = persist::update_named(
            &source,
            6,
            slot,
            "new",
            seq,
            true,
            Some("My edited default"),
        )
        .unwrap();
        let updated = persist::set_default(&updated, 6, slot, "new").unwrap();
        let saved = Catalog::parse(&updated).unwrap();
        for _ in 0..2 {
            let mut m = MenuSelection::new(&p);
            m.load_saved_recipes(&p, &saved, 6);
            let index = m.choices[slot as usize];
            let c = m.choice(&p, slot, index).unwrap();
            assert_eq!(c.id, "new");
            assert_eq!(c.name, "My edited default");
            assert_eq!(c.sequence, seq);
            assert_eq!(
                m.settings(&p, AssistSettings::default()).sequence_overrides[slot as usize],
                Some(seq)
            );
            m.input(0, &p);
            m.input(slot.button(), &p);
            assert_eq!(m.preview_slot, Some(slot));
            m.choices[slot as usize] = 0; // Temporary swaps must not overwrite the saved default.
        }
    }
}
#[test]
fn reload_and_cold_start_only_assign_explicit_button_defaults() {
    for slot in PresetSlot::BUTTONS {
        let token = button_slot_token(slot);
        let source = format!("[kirby.{token}.old]\nstart_delay=0\ndefault=true\nactions=b:4\n");
        let p = presets(&source);
        let reaction = format!("[kirby.{token}.rule]\nstart_delay=0\nreaction=auto_roll:20:12\nactions=jab:4\n");
        let fallback = crate::config::button_bindings::Builtin::default_for(slot).choice_id();
        for (text, expected) in [
            (String::new(), fallback),
            (reaction.clone(), fallback),
            (format!("{reaction}[kirby.{token}.first]\nstart_delay=0\nactions=b:4\n[kirby.{token}.second]\nstart_delay=0\nactions=a:4\n"), fallback),
            (format!("{reaction}[kirby.{token}.first]\nstart_delay=0\nactions=b:4\n[kirby.{token}.second]\ndefault=true\nstart_delay=0\nactions=a:4\n"), "second"),
            (source.replace("default=true", "default=false"), fallback),
        ] {
            let saved = Catalog::parse(&text).unwrap();
            let cold = presets(&text);
            let cold_menu = MenuSelection::new(&cold);
            let cold_choice = cold_menu.choice(&cold, slot, cold_menu.choices[slot as usize]).unwrap();
            assert_eq!(cold_choice.id, expected);
            let mut next = MenuSelection::new(&p);
            next.load_saved_recipes(&p, &saved, 6);
            let choice = next.choice(&p, slot, next.choices[slot as usize]).unwrap();
            assert_eq!(choice.id, cold_choice.id);
            assert_eq!(choice.sequence, cold_choice.sequence);
            assert_eq!(
                next.settings(&p, AssistSettings::default()).sequence_overrides[slot as usize],
                cold_menu.settings(&cold, AssistSettings::default()).sequence_overrides[slot as usize]
            );
        }
    }
}

fn button_slot_token(slot: PresetSlot) -> &'static str {
    match slot {
        PresetSlot::X => "x",
        PresetSlot::Y => "y",
        PresetSlot::DpadUp => "dpad_up",
        PresetSlot::DpadDown => "dpad_down",
        PresetSlot::DpadLeft => "dpad_left",
        PresetSlot::DpadRight => "dpad_right",
        PresetSlot::L3 => "l3",
        PresetSlot::R3 => "r3",
        _ => unreachable!(),
    }
}

#[test]
fn menu_starts_hidden_and_minus_preserves_choices_in_every_scene() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    assert!(!m.menu_hidden && m.quick_menu);
    let row_before_l = m.row;
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(!m.cancel_pending);
    assert_eq!(m.row, row_before_l);
    m.input_with_editing(0, &p, false);
    m.held_ledge_disabled = true;
    m.row = MenuRow::Jump;
    let revision = m.content_revision;
    let cancel_pending = m.cancel_pending;
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(m.held_ledge_disabled);
    assert_eq!(m.content_revision, revision);
    assert_eq!(m.cancel_pending, cancel_pending);
    for _ in 0..20 {
        m.input_with_editing(MAPPER_MINUS, &p, false);
        assert!(m.menu_hidden);
    }
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(!m.menu_hidden);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(m.held_ledge_disabled);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    m.input_with_editing(0, &p, true);
    m.input_with_editing(0, &p, false);
    assert!(
        m.menu_hidden,
        "scene changes preserve an explicitly hidden selector"
    );
    assert!(m.editor.is_none() && m.catalog.is_none());
    let mut training = MenuSelection::new(&p);
    training.input_with_editing(0, &p, true);
    assert!(training.menu_hidden);
}

#[test]
fn menu_navigation_shoulders_stay_quarantined_until_physical_release() {
    let p = configured();
    let layout = ControlLayout::Default;
    for training in [false, true] {
        for page in MenuSelection::PAGE_ORDER {
            for shoulders in [MAPPER_ZL, MAPPER_ZR, MAPPER_ZL | MAPPER_ZR] {
                let mut m = MenuSelection::new(&p);
                m.set_training_category(page);
                m.menu_hidden = false;
                let sample = |m: &mut MenuSelection, physical| {
                    m.set_binding_input(physical, layout);
                    m.input_with_editing(layout.policy_buttons(physical), &p, training)
                };
                sample(&mut m, 0);
                assert_eq!(sample(&mut m, shoulders) & shoulders, 0, "manual shoulders pass through");
                sample(&mut m, 0);
                assert_eq!(sample(&mut m, MAPPER_L | shoulders) & shoulders, shoulders);
                let selected = m.current_page();
                for _ in 0..3 {
                    assert_eq!(sample(&mut m, shoulders) & shoulders, shoulders, "releasing L must not leak navigation shoulders");
                    assert_eq!(m.current_page(), selected);
                }
                assert_eq!(sample(&mut m, 0) & shoulders, shoulders, "release edge remains owned");
                assert_eq!(sample(&mut m, 0) & shoulders, 0);
                assert_eq!(sample(&mut m, shoulders) & shoulders, 0, "fresh manual shoulders pass through");
                assert!(m.preview_slot.is_none());
            }
        }
    }
}

#[test]
fn menu_navigation_quarantine_preserves_independent_manual_shoulder() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(0);
    m.menu_hidden = false;
    m.input(0, &p);
    m.input(MAPPER_L | MAPPER_ZL, &p);
    let consumed = m.input(MAPPER_ZL | MAPPER_ZR | MAPPER_R, &p);
    assert_ne!(consumed & MAPPER_ZL, 0);
    assert_eq!(consumed & (MAPPER_ZR | MAPPER_R), 0);
    m.input(MAPPER_ZR | MAPPER_R, &p);
    assert_eq!(m.input(MAPPER_ZL | MAPPER_ZR | MAPPER_R, &p) & (MAPPER_ZL | MAPPER_ZR | MAPPER_R), 0);
}

#[test]
fn menu_navigation_click_release_stays_owned_when_l_releases_together() {
    let p = presets("[kirby.r3.manual]\nbuiltin=normal\ndefault=true\n");
    for dropdown in [false, true] {
        let mut m = MenuSelection::new(&p);
        m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
        m.menu_hidden = false;
        m.input(0, &p);
        if dropdown {
            m.set_training_category(3);
            assert!(m.open_dropdown("Restore section", &p));
        }
        let cursor = m.menu_action_cursor;
        m.input(MAPPER_L | MENU_STICK_CLICK, &p);
        assert_ne!(m.input(0, &p) & MENU_STICK_CLICK, 0);
        assert!(!m.select_pending);
        assert_eq!(m.menu_action_cursor, cursor);
        assert_eq!(m.input(0, &p) & MENU_STICK_CLICK, 0);
        if !dropdown {
            m.input(MAPPER_L | MENU_STICK_CLICK, &p);
            assert_ne!(m.input(MAPPER_L, &p) & MENU_STICK_CLICK, 0);
            assert_eq!(m.input(0, &p) & MENU_STICK_CLICK, 0);
        }
    }
}

#[test]
fn menu_navigation_shoulders_stay_owned_when_menu_closes() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(0);
    m.menu_hidden = false;
    m.input(0, &p);
    m.input(MAPPER_L | MAPPER_ZR, &p);
    assert_ne!(m.input(MAPPER_L | MAPPER_ZR | MAPPER_MINUS, &p) & MAPPER_ZR, 0);
    assert!(m.menu_hidden);
    assert_ne!(m.input(MAPPER_ZR, &p) & MAPPER_ZR, 0);
    assert_ne!(m.input(0, &p) & MAPPER_ZR, 0);
    assert_eq!(m.input(MAPPER_ZR, &p) & MAPPER_ZR, 0);
    m.input(0, &p);
    m.menu_hidden = false;
    m.input(MAPPER_L | MAPPER_ZR | MAPPER_MINUS, &p);
    assert!(m.menu_hidden);
    assert_eq!(m.input(MAPPER_ZR, &p) & MAPPER_ZR, 0, "a fresh shoulder on close was not used to navigate");
}

#[test]
fn menu_l_navigation_requires_direction_release_before_gameplay() {
    let p = presets("[kirby.dpad_down.saved]\ndefault=true\nstart_delay=0\nactions=grab:4\n");
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    let down = DPAD_DOWN;
    let row = m.row;
    let content_revision = m.content_revision;
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(!m.cancel_pending);
    assert_eq!(m.content_revision, content_revision);
    assert!(m.preview_slot.is_none());
    let consumed = m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | down, &p, false);
    assert_ne!(consumed & down, 0);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(m.preview_slot.is_none());
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | down, &p, false);
    assert!(
        m.preview_slot.is_none(),
        "a held navigation direction stays suppressed"
    );
    let consumed = m.input_with_editing(down, &p, false);
    assert_eq!(m.preview_slot, None);
    assert_ne!(consumed & down, 0);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(down, &p, false);
    assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
    assert_ne!(m.row, row);
}

#[test]
fn visible_navigation_and_minus_preserve_running_dpad_sequence_in_both_scenes() {
    let p = presets("[kirby.dpad_down.saved]\ndefault=true\nstart_delay=0\nactions=grab:4\n");
    for training in [false, true] {
        let mut m = MenuSelection::new(&p);
        m.input_with_editing(0, &p, training);
        if m.menu_hidden {
            m.input_with_editing(MAPPER_MINUS, &p, training);
            m.input_with_editing(0, &p, training);
        }
        let row = m.row;
        m.input_with_editing(DPAD_DOWN, &p, training);
        assert_eq!(m.row, row, "D-pad without L is gameplay");
        assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
        m.block_binding_starts(true);
        m.input_with_editing(0, &p, training);
        m.input_with_editing(MAPPER_L, &p, training);
        m.input_with_editing(MAPPER_L | DPAD_DOWN, &p, training);
        assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!m.cancel_pending);
        assert!(m.ledge_held(MAPPER_L | DPAD_DOWN));
        m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, training);
        assert!(m.menu_hidden);
        assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!m.cancel_pending);
        m.input_with_editing(MAPPER_L, &p, training);
        m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, training);
        assert!(!m.menu_hidden);
        assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!m.cancel_pending);
    }
}

#[test]
fn training_custom_button_sequence_can_be_selected_edited_and_saved() {
    let p = presets("");
    for slot in PresetSlot::BUTTONS {
        let mut m = MenuSelection::new(&p);
        m.show_quick();
        m.row = MenuSelection::QUICK_ROWS[slot as usize];
        m.input(0, &p);
        let custom = p.list(slot).options.len() + PresetSlot::BUTTON_CUSTOM_OFFSET;
        for _ in 0..slot.templates() {
            if m.choices[slot as usize] == custom {
                break;
            }
            m.input(MAPPER_L | DPAD_RIGHT, &p);
            m.input(0, &p);
        }
        assert_eq!(m.choices[slot as usize], custom, "{slot:?}");
        action(&mut m, &p, "Edit sequence", true);
        m.input(0, &p);
        assert!(m.recipe_editing && m.editor.is_some());
        m.input(MAPPER_L | DPAD_DOWN, &p);
        m.input(0, &p);
        action(&mut m, &p, "Confirm focused item", true);
        m.input(MAPPER_L, &p);
        m.input(MAPPER_L | DPAD_RIGHT, &p); // Jumps group.
        action(&mut m, &p, "Confirm focused item", true);
        m.input(0, &p);
        let sequence = m.recipe_snapshot(&p, slot, custom).unwrap();
        assert!(sequence.len > 0 && sequence.builtin.is_none());
        action(&mut m, &p, "Save sequence", true);
        assert!(m.save_requested);
        let saved = crate::sequence_config::persist::update_named(
            "",
            6,
            slot,
            "menu_custom",
            sequence,
            true,
            Some("My sequence"),
        )
        .unwrap();
        let saved_catalog = Catalog::parse(&saved).unwrap();
        assert_eq!(saved_catalog.entries()[0].sequence, sequence);
        let reloaded = presets(&saved);
        let restored = MenuSelection::new(&reloaded);
        assert_eq!(restored.choices[slot as usize], slot.default_index(1));
        assert_eq!(restored.recipe_snapshot(&reloaded, slot, 0), Some(sequence));
        m.complete_recipe_save(&p, slot, custom, sequence, Some("My sequence"));
        m.show_quick();
        let choice = m.choice(&p, slot, custom).unwrap();
        assert_eq!(choice.name, "My sequence");
        assert!(!choice.allow_new);
        m.input_with_editing(0, &p, false);
        let mut found = false;
        for _ in 0..slot.templates() {
            found |= m.choices[slot as usize] == custom;
            m.choices[slot as usize] = m.cycle_quick_choice(&p, slot, true);
        }
        assert!(found);
    }
}

#[test]
fn builtin_manage_add_opens_a_blank_button_editor() {
    let p = presets("");
    let mut m = MenuSelection::new(&p);
    m.show_quick();
    m.row = MenuRow::XSequence;
    m.input(0, &p);
    action(&mut m, &p, "Edit sequence", true);
    action(&mut m, &p, "Manage recipe", true);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    action(&mut m, &p, "Confirm selected item / erase character", true);
    assert!(m.recipe_editing && !m.managing());
    let index = m.choices[PresetSlot::X as usize];
    let choice = m.choice(&p, PresetSlot::X, index).unwrap();
    assert!(choice.allow_new && choice.sequence.builtin.is_none());
    assert!(choice
        .sequence
        .actions()
        .iter()
        .all(|action| matches!(action, crate::sequence_config::Action::Empty)));
    assert!(m
        .editor
        .as_ref()
        .unwrap()
        .has((PresetSlot::X as usize, index)));
}

#[test]
fn saved_builtin_choices_are_not_duplicated_and_legacy_default_names_are_normalized() {
    use crate::config::button_bindings::Builtin;
    let text = "[kirby.y.first]\nbuiltin=ledge_trump\ndefault=true\n[kirby.y.second]\nbuiltin=ledge_trump\n[kirby.x.normal]\nbuiltin=normal\nname=Short hop\ndefault=true\n";
    let p = presets(text);
    let mut m = MenuSelection::new(&p);
    m.load_saved_recipes(&p, &Catalog::parse(text).unwrap(), 6);
    for slot in [PresetSlot::X, PresetSlot::Y] {
        let builtin = if slot == PresetSlot::X {
            Builtin::Normal
        } else {
            Builtin::LedgeTrump
        };
        let choices = m.visible_choices(&p, slot);
        assert_eq!(
            choices
                .iter()
                .filter(|index| { m.source(&p, slot, **index).unwrap().builtin() == Some(builtin) })
                .count(),
            1
        );
        assert!(choices.contains(&m.choices[slot as usize]));
    }
    assert_eq!(
        m.choice(&p, PresetSlot::X, m.choices[PresetSlot::X as usize])
            .unwrap()
            .name,
        "Default"
    );
    let changed = "[kirby.x.new_normal]\nbuiltin=normal\nname=Short hop\ndefault=true\n";
    m.load_saved_recipes(&p, &Catalog::parse(changed).unwrap(), 6);
    let choice = m
        .choice(&p, PresetSlot::X, m.choices[PresetSlot::X as usize])
        .unwrap();
    assert_eq!(choice.id, "new_normal");
    assert_eq!(choice.name, "Default");
}

#[test]
fn physical_edit_opens_custom_steps_and_blank_steps_leave_x_available() {
    let p = presets("");
    let mut m = MenuSelection::new(&p);
    m.show_quick();
    m.row = MenuRow::XSequence;
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    let edit = m.menu_actions().iter().position(|a| *a == "Edit sequence").unwrap();
    for _ in 0..edit {
        m.input(MAPPER_L, &p);
        m.input(MAPPER_L | DPAD_DOWN, &p);
    }
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    assert!(m.recipe_editing && !m.quick_menu);
    assert!(m.recipe_panel(&p).body.iter().any(|line| line.contains("custom sequence")));
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L, &p);
    let panel = m.recipe_panel(&p);
    let focused_field = panel.rows[panel.focus.unwrap()].field;
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    let panel = m.recipe_panel(&p);
    assert_ne!(panel.rows[panel.focus.unwrap()].field, focused_field);
    m.input(0, &p);
    assert_eq!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
    assert_eq!(m.preview_slot, None);
}
