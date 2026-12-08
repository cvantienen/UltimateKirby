use super::*;
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::shared::native_input::*;
use crate::sequence_config::Catalog;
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
    if !m.training_categories_active { m.set_training_category(0); }
    let count = if forward { 1 } else if training { 5 } else { 4 };
    let mut mask = 0;
    for _ in 0..count {
        m.input_with_editing(MAPPER_L, p, training);
        mask = m.input_with_editing(MAPPER_L | MAPPER_ZL, p, training);
    }
    mask
}

#[test]
fn navigation_requires_l_and_r3_but_page_cycle_only_requires_l_and_zl() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.set_training_category(0);
    m.menu_hidden = false;
    m.input(0, &p);
    let row = m.row;
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.row, row);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_ne!(m.row, row);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MAPPER_ZL, &p);
    assert_eq!(m.training_category, 1);
    assert!(!m.training_tab_focus);
    m.input(MAPPER_L | MAPPER_ZL, &p);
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
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | MAPPER_ZR, &p);
    assert_eq!(m.menu_action_cursor, Some(0));
    for _ in 0..3 {
        m.input(MAPPER_L | MENU_STICK_CLICK, &p);
        m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    }
    assert_eq!(m.recipe_panel(&p).focus, Some(3));
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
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
    m.set_training_category(3);
    m.row = MenuRow::AutoTech;
    let enabled = m.auto_tech;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert_eq!(m.auto_tech, !enabled);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert_eq!(m.auto_tech, !enabled);
    m.input_with_editing(0, &p, false);
    category(&mut m, &p, true, false);
    assert_eq!(m.training_category, MenuSelection::APPEARANCE_CATEGORY);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_Y, &p, false);
    assert!(!m.appearance_save_requested && !m.save_requested);
    m.set_training_category(0);
    m.input_with_editing(0, &p, true);
    action(&mut m, &p, "Edit sequence", true);
    assert!(m.recipe_editing);
    m.input_with_editing(MAPPER_L, &p, true);
    assert!(m.recipe_editing, "Training editor must survive the next frame");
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
    assert_eq!(m.preview_slot, Some(PresetSlot::Neutral), "test: {:?}", m.save_status);
    m.input_with_editing(0, &p, true);
    action(&mut m, &p, "Save sequence", true);
    assert!(m.save_requested, "save: {:?}", m.save_status);
}

#[test]
fn category_shortcuts_work_away_from_top_and_quarantine_shoulders() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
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
    assert_eq!(m.input(0, &p) & MAPPER_ZR, 0, "action confirmation did not capture a gameplay shoulder");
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
        "editor shoulders remain step controls"
    );
    m.input(0, &p);
    action(&mut m, &p, "Back", true);
    assert!(!m.recipe_editing && m.quick_menu);
    assert!(m.training_categories_active);
    assert_eq!(m.display_rows(), &MenuSelection::TRAINING_LEDGE_ROWS);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::Jump);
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
    assert_ne!(m.input(MAPPER_L | MENU_STICK_CLICK | MAPPER_R | DPAD_RIGHT, &p) & MAPPER_R, 0);
    assert_eq!(
        m.choices[0],
        initial_choice,
        "conflicting direct command plus D-pad must not change the choice"
    );
    m.set_training_category(3);
    m.row = MenuRow::AutoTech;
    m.input(0, &p);
    let initial = m.auto_tech;
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    for _ in 0..120 {
        m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    }
    assert_eq!(m.auto_tech, !initial);
}

#[test]
fn fighter_setting_navigation_repeats_and_jumps_only_visible_rows() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.input(0, &p);
    m.set_training_category(4);
    let visible = (0..crate::fighters::fighter_tuning::COUNT)
        .filter(|i| m.tuning_group_visible(*i))
        .collect::<Vec<_>>();
    m.tuning_row = visible[0];
    assert_ne!(m.input(MAPPER_L | MENU_STICK_CLICK | MAPPER_R | DPAD_DOWN, &p) & MAPPER_R, 0);
    let with_r = m.tuning_row;
    m.input(0, &p);
    m.tuning_row = visible[0];
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_eq!(with_r, visible[0], "conflicting command leaves the cursor unchanged");
    assert_ne!(m.tuning_row, with_r, "fresh D-pad navigates visible settings");
    let once = m.tuning_row;
    m.input(0, &p);
    for _ in 0..24 {
        m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    }
    assert_ne!(m.tuning_row, once);
    assert!(m.tuning_visible(m.tuning_row));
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
    assert!(MenuRow::ALL
        .iter()
        .all(|row| row.label() != "Y native mode"));
    assert!(MenuRow::ALL
        .iter()
        .all(|row| row.label() != "Jab+Grab followup"));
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
    let revision = m.revision;
    for _ in 0..20 {
        m.input(MAPPER_L | MAPPER_X, &p);
    }
    assert_eq!(m.revision, revision);
    m.input(0, &p);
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
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(!m.cancel_pending);
    assert!(m.ledge_held(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN));
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert!(m.ledge_held(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN));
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
    assert!(m.ledge_held(MAPPER_L) && m.quick_menu && !m.menu_hidden,
        "held={} quick={} hidden={} cancel={} ready={}", m.ledge_held(MAPPER_L), m.quick_menu,
        m.menu_hidden, m.cancel_pending, m.trigger_ready);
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
    assert!(m.recipe_editing, "Training retains the editor: {:?}", m.recipe_panel(&p).into_lines());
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
    assert_eq!(m.display_rows(), &MenuRow::ALL);

    for (category, expected) in [
        (0, MenuRow::Neutral),
        (1, MenuRow::XSequence),
        (2, MenuRow::RollRules),
        (3, MenuRow::AutoShield),
        (4, MenuRow::FighterSettings),
    ] {
        m.set_training_category(category);
        assert_eq!(m.display_rows()[0], expected);
        if category != 4 {
            assert!(m.row_visible(m.row));
        }
    }
    assert!(MenuSelection::ASSIST_ROWS
        .iter()
        .all(|row| MenuRow::ALL.contains(row)));
}

#[test]
fn pages_cycle_directly_without_a_category_screen() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(0);
    m.input(0, &p);
    for page in [1, 2, 3, 4, 5, 0] {
        m.input(MAPPER_L, &p);
        m.input(MAPPER_L | MAPPER_ZL, &p);
        assert_eq!(m.training_category, page);
        assert!(!m.training_tab_focus);
        m.input(MAPPER_L | MAPPER_ZL, &p);
        assert_eq!(m.training_category, page);
    }
}

#[test]
fn training_category_navigation_uses_visible_rows_and_horizontal_value_edits() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.input(0, &p);
    m.set_training_category(0);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::Jump);
    m.set_training_category(3);
    assert_eq!(m.row, MenuRow::AutoShield);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::AutoLedge, "Kirby has no reflect option");
    assert!(!m.row_visible(MenuRow::AutoReflect));
    assert!(!m.row_visible(MenuRow::XSequence));
    let enabled = m.auto_ledge;
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    assert_eq!(m.auto_ledge, !enabled);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    assert_eq!(m.row, MenuRow::AutoTech);
    m.set_training_category(2);
    assert!(!m.row_visible(MenuRow::AutoTech));
    m.input(0, &p);
    action(&mut m, &p, "Open rule list", true);
    assert!(m.assist_rule_page(), "reaction editing remains accessible");
}

#[test]
fn standalone_auto_shield_toggle_does_not_disable_ledge_defense() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.set_training_category(3);
    m.row = MenuRow::AutoShield;
    assert!(m.row_visible(MenuRow::AutoShield));
    assert!(!m.auto_shield_active(false, true));
    assert!(m.auto_shield_active(true, true));
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p);
    assert!(m.auto_shield);
    assert!(m.auto_shield_active(false, true));
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, &p);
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
    assert_eq!(m.display_rows().iter().filter(|r| m.row_visible(**r)).count(), 5);
    assert!(!m.row_visible(MenuRow::ButtonsPage));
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
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(m.modes_menu, "a held R3 press cannot cycle repeatedly");
    m.row = MenuRow::AutoTech;
    let enabled = m.auto_tech;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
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

#[test]
fn l_stays_reserved_and_armed_hidden_compact_navigation_and_page_switches() {
    use crate::manual_controls::{ManualOverlay, TurboOutput};
    for allow_editing in [false, true] {
        let p = configured();
        let mut m = MenuSelection::new(&p);
        let mut overlay = ManualOverlay::default();
        m.input_with_editing(0, &p, allow_editing);
        for (step, buttons) in [
            MAPPER_L,
            MAPPER_L | MAPPER_MINUS,
            MAPPER_L,
            MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN,
            MAPPER_L,
            MAPPER_L | MAPPER_MINUS,
            MAPPER_L,
        ]
        .into_iter()
        .enumerate()
        {
            let consumed = m.input_with_editing(buttons, &p, allow_editing);
            assert_ne!(
                consumed & MAPPER_L,
                0,
                "L leaked with editing={allow_editing}, buttons={buttons:x}"
            );
            let out = overlay.apply_controls(
                ButtonTrace {
                    held: buttons,
                    pressed: buttons,
                    released: 0,
                    previous: 0,
                },
                [0.; 2],
                TurboOutput::default(),
                consumed,
                0,
                0,
            );
            assert_eq!(out.buttons.held & MAPPER_L, 0);
            assert_eq!(out.buttons.pressed & MAPPER_L, 0);
            if buttons == MAPPER_L && step > 0 {
                assert!(m.ledge_held(buttons));
            }
        }
        if !allow_editing {
            m.menu_hidden = false;
            m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, false);
            m.input_with_editing(MAPPER_L, &p, false);
            m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, false);
            m.input_with_editing(MAPPER_L, &p, false);
            let consumed = m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
            assert_ne!(
                consumed & MAPPER_L,
                0,
                "L leaked on auxiliary-page transition"
            );
            let consumed = m.input_with_editing(MAPPER_L, &p, false);
            assert_ne!(consumed & MAPPER_L, 0);
            assert!(m.ledge_held(MAPPER_L), "cancel={}, ready={:x}, hidden={}, native={:x}, preview={:?}", m.cancel_pending, m.trigger_ready, m.menu_hidden, m.native_buttons(MAPPER_L), m.preview_slot);
        }
    }
}

#[test]
fn full_editor_reserves_native_l_but_preserves_ledge_helper() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    action(&mut m, &p, "Edit sequence", true);
    m.input(0, &p);
    let consumed = m.input(MAPPER_L, &p);
    assert!(m.recipe_editing);
    assert_ne!(consumed & MAPPER_L, 0);
    assert!(m.ledge_held(MAPPER_L));
}

#[test]
fn editor_back_keeps_owned_buttons_quarantined_until_their_release() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    action(&mut m, &p, "Edit sequence", true);
    m.input(0, &p);
    assert!(m.recipe_editing);
    action(&mut m, &p, "Test / stop sequence", true);
    action(&mut m, &p, "Back", true);
    assert!(m.quick_menu && !m.recipe_editing);
    assert_ne!(m.input(MAPPER_L | MENU_STICK_CLICK, &p) & MENU_STICK_CLICK, 0,
        "held confirmation stays menu-owned");
    assert_eq!(m.input(MAPPER_X, &p) & MAPPER_X, 0,
        "the action menu does not capture gameplay face buttons");
    m.input(0, &p);
    assert_eq!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
}

#[test]
fn l_press_does_not_cancel_or_reset_when_autopilot_is_already_on() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.auto_ledge = true;
    m.menu_hidden = false;
    let consumed = m.input(MAPPER_L, &p);
    assert!(!m.cancel_pending);
    assert!(m.ledge_mode());
    assert!(m.ledge_held(MAPPER_L));
    assert_ne!(consumed & MAPPER_L, 0);
    m.input(0, &p);
    assert!(!m.cancel_pending && m.ledge_mode());
    assert!(!m.ledge_held(0));
    m.auto_ledge = false;
    m.input(MAPPER_L, &p);
    assert!(!m.cancel_pending); // Visible-menu L navigation preserves the active tools.
    m.input(MAPPER_L, &p);
    assert!(m.ledge_held(MAPPER_L));
}

#[test]
fn match_cursor_pages_and_close_keep_held_l_running_without_rebuilding_values() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(!m.menu_hidden);
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(!m.cancel_pending);
    let choices = m.choices;
    let content = m.content_revision;
    let revision = m.revision;
    m.input_with_editing(MAPPER_L, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p, false);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(!m.cancel_pending);
    assert_eq!(m.content_revision, content);
    assert!(m.revision > revision);
    assert_eq!(m.choices, choices);
    assert!(m.ledge_held(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN));
    m.input_with_editing(MAPPER_L, &p, false);
    action(&mut m, &p, "Button bindings", false);
    assert!(m.button_menu);
    assert!(!m.cancel_pending);
    assert!(m.content_revision > content);
    m.input_with_editing(MAPPER_L, &p, false);
    m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    assert!(!m.cancel_pending);
    assert!(m.ledge_held(MAPPER_L | MAPPER_MINUS));
    assert!(m.editor.is_none() && m.catalog.is_none());
}
#[test]
fn match_single_choice_swap_is_noop_and_unavailable_choice_does_not_claim_first_position() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    let rev = m.revision;
    let content = m.content_revision;
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p, false);
    assert!(!m.cancel_pending);
    assert_eq!(m.revision, rev);
    assert_eq!(m.content_revision, content);
    m.choices[0] = p.lists[0].options.len(); // Unsaved template is not a saved choice.
    let (index, count) = m.choice_position(&p, PresetSlot::Neutral);
    assert_eq!(count, 1);
    assert_eq!(index, count);
}
#[test]
fn match_choice_switches_match_actual_timeline_and_require_fresh_dpad_edges() {
    let p=presets("[kirby.neutral.a]\nname=First\nstart_delay=0\ndefault=true\nactions=hold:a:3\n[kirby.neutral.b]\nname=Second\nstart_delay=2\nactions=hold:b:7\n[kirby.x.one]\nname=Button One\nstart_delay=0\ndefault=true\nactions=up_b:3\n[kirby.x.two]\nname=Button Two\nstart_delay=0\nactions=hold:r:4\n");
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    for (row, slot) in [
        (MenuRow::Neutral, PresetSlot::Neutral),
        (MenuRow::XSequence, PresetSlot::X),
    ] {
        if slot.is_button() {
            m.input_with_editing(0, &p, false);
            action(&mut m, &p, "Button bindings", false);
        }
        m.row = row;
        for _ in 0..5 {
            m.input_with_editing(0, &p, false);
            let before = m.choices[slot as usize];
            let content = m.content_revision;
            m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p, false);
            assert_ne!(m.choices[slot as usize], before);
            if m.source(&p, slot, m.choices[slot as usize]).is_some_and(|source| source.builtin().is_some()) {
                m.input_with_editing(0, &p, false);
                m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
            }
            assert!(m.cancel_pending);
            assert!(m.content_revision > content);
            let chosen = m.choice(&p, slot, m.choices[slot as usize]).unwrap();
            let actual =
                m.settings(&p, AssistSettings::default()).sequence_overrides[slot as usize];
            if chosen.sequence.len == 0 || m.source(&p, slot, m.choices[slot as usize]).is_some_and(|source| source.builtin().is_some() || source.allow_new()) {
                assert!(actual.is_none());
            } else {
                assert_eq!(actual, Some(chosen.sequence));
            }
            let snapshot = (m.revision, m.content_revision, m.choices);
            // Holding shorter than the repeat delay remains one-shot.
            for _ in 0..3 {
                m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p, false);
                assert_eq!((m.revision, m.content_revision, m.choices), snapshot);
                assert!(!m.cancel_pending);
            }
        }
    }
    assert!(m.editor.is_none() && m.catalog.is_none());
    assert!(!m.save_requested && !m.delete_requested);
}
#[test]
fn match_assist_switches_toggle_exactly_one_mode_once_per_press() {
    fn flags(m: &MenuSelection) -> [bool; 7] {
        [
            m.roll_rules,
            m.shield_pressure,
            m.spot_punish,
            m.out_of_shield,
            m.grab_dodge,
            m.auto_ledge,
            m.auto_tech,
        ]
    }
    let rows = [
        MenuRow::RollRules,
        MenuRow::ShieldPressure,
        MenuRow::SpotPunish,
        MenuRow::OutOfShield,
        MenuRow::GrabDodge,
        MenuRow::AutoLedge,
        MenuRow::AutoTech,
    ];
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(0, &p, false);
    action(&mut m, &p, "Assist settings", false);
    assert!(m.modes_menu);
    for (index, row) in rows.into_iter().enumerate() {
        assert!(m.row_visible(row));
        m.row = row;
        m.input_with_editing(0, &p, false);
        let before = flags(&m);
        let content = m.content_revision;
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, &p, false);
        let mut expected = before;
        expected[index] = !expected[index];
        assert_eq!(flags(&m), expected);
        assert!(m.content_revision > content);
        for _ in 0..12 {
            m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, &p, false);
            assert_eq!(flags(&m), expected);
            assert!(!m.cancel_pending);
        }
        m.input_with_editing(0, &p, false);
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, &p, false);
        assert_eq!(flags(&m), before);
    }
    m.row = MenuRow::AutoMash;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(m.toggle_mash);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(!m.toggle_mash);
    assert!(m.editor.is_none() && m.catalog.is_none());
}
#[test]
fn idle_match_polls_and_live_feedback_never_invalidate_selector_contents() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(0, &p, false);
    let stamp = (m.revision, m.content_revision, m.recipe_revision);
    for n in 0..240 {
        m.record_rule_feedback(
            if n % 2 == 0 {
                crate::policies::reaction_rules::Feedback::Range
            } else {
                crate::policies::reaction_rules::Feedback::Watching
            },
            Some(1),
        );
        m.input_with_editing(0, &p, false);
        assert_eq!((m.revision, m.content_revision, m.recipe_revision), stamp);
    }
}

#[test]
fn match_all_supported_saved_slots_select_the_matching_payload() {
    let mut source = String::new();
    for slot in [
        "neutral",
        "jump",
        "roll",
        "attack",
        "drop",
        "x",
        "y",
        "dpad_up",
        "dpad_down",
        "dpad_left",
        "dpad_right",
        "l3",
        "r3",
    ] {
        source.push_str(&format!("[kirby.{slot}.one]\nname={slot} One\nstart_delay=0\ndefault=true\nactions=hold:a:3\n[kirby.{slot}.two]\nname={slot} Two\nstart_delay=2\nactions=hold:b:7\n"));
    }
    let p = presets(&source);
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    for slot in PresetSlot::ALL {
        m.open_page(if slot.is_button() {
            MenuRow::ButtonsPage
        } else {
            MenuRow::LedgePage
        });
        m.row = MenuRow::ALL
            .into_iter()
            .find(|r| r.slot() == Some(slot))
            .unwrap();
        m.input_with_editing(0, &p, false);
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p, false);
        let chosen = m.choice(&p, slot, m.choices[slot as usize]).unwrap();
        assert_eq!(chosen.id, "two");
        assert_eq!(
            m.settings(&p, AssistSettings::default()).sequence_overrides[slot as usize],
            Some(chosen.sequence)
        );
        let (position, count) = m.choice_position(&p, slot);
        assert_eq!(position, 1);
        assert_eq!(count, if slot.is_button() { 7 } else { 2 });
    }
    assert!(m.editor.is_none() && m.catalog.is_none());
}
#[test]
fn match_optional_fighter_modes_update_without_exposing_diagnostic_controls() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.open_page(MenuRow::ModesPage);
    for (kind, row) in [
        (6, MenuRow::IdleCrouch),
        (6, MenuRow::TiltTurn),
        (5, MenuRow::TiltTurn),
    ] {
        m.y_fighter_kind = kind;
        m.row = row;
        assert!(m.row_visible(row));
        m.input_with_editing(0, &p, false);
        let before = (m.idle_crouch, m.tilt_turn);
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
        let expected = match row {
            MenuRow::IdleCrouch => (!before.0, before.1),
            _ => (before.0, !before.1),
        };
        m.input_with_editing(MAPPER_L, &p, false);
        assert_eq!((m.idle_crouch, m.tilt_turn), expected);
    }
}

#[test]
fn unified_ledge_autopilot_keeps_menu_navigation_separate_from_gameplay_dpad() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.auto_ledge = true;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p, false);
    assert!(!m.cancel_pending);
    assert!(m.autopilot_held(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN));
    let row = m.row;
    m.input_with_editing(0, &p, false);
    let consumed = m.input_with_editing(DPAD_DOWN, &p, false);
    assert_eq!(m.row, row);
    assert_eq!(consumed & DPAD_DOWN, 0);
    assert!(!m.autopilot_held(DPAD_DOWN));
    m.input_with_editing(0, &p, false);
    assert!(m.autopilot_held(0));
    m.auto_ledge = false;
    assert!(!m.autopilot_held(0));
}

#[test]
fn match_autopilot_stays_active_for_consumed_menu_dpad_but_not_hidden_gameplay_dpad() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.auto_ledge = true;
    assert!(m.autopilot_held(0));
    assert!(!m.autopilot_held(DPAD_DOWN));
    assert!(!m.menu_hidden);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p, false);
    assert!(!m.cancel_pending);
    assert!(m.autopilot_held(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN));
    m.input_with_editing(0, &p, false);
    m.input_with_editing(DPAD_DOWN, &p, false);
    assert!(!m.autopilot_held(DPAD_DOWN));
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(m.autopilot_held(MAPPER_L | MENU_STICK_CLICK),
        "row={:?}, cancel={}, auto_ledge={}", m.row, m.cancel_pending, m.auto_ledge);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    assert!(m.autopilot_held(MAPPER_MINUS));
    m.auto_ledge = false;
    assert!(!m.autopilot_held(0));
}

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
fn reload_button_selection_matches_cold_start_first_regular_policy() {
    for slot in PresetSlot::BUTTONS {
        let token = button_slot_token(slot);
        let source = format!("[kirby.{token}.old]\nstart_delay=0\ndefault=true\nactions=b:4\n");
        let p = presets(&source);
        let reaction = format!("[kirby.{token}.rule]\nstart_delay=0\nreaction=roll:any:0:20:12:any:1:menu\nactions=jab:4\n");
        let fallback = crate::config::button_bindings::Builtin::default_for(slot).choice_id();
        for (text, expected) in [
            (String::new(), fallback),
            (reaction.clone(), fallback),
            (format!("{reaction}[kirby.{token}.first]\nstart_delay=0\nactions=b:4\n[kirby.{token}.second]\nstart_delay=0\nactions=a:4\n"), "first"),
            (format!("{reaction}[kirby.{token}.first]\nstart_delay=0\nactions=b:4\n[kirby.{token}.second]\ndefault=true\nstart_delay=0\nactions=a:4\n"), "second"),
            (source.replace("default=true", "default=false"), "old"),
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
    m.auto_ledge = true;
    m.row = MenuRow::Jump;
    let revision = m.content_revision;
    let cancel_pending = m.cancel_pending;
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(m.auto_ledge);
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
    assert!(m.auto_ledge);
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
fn menu_l_navigation_suppresses_new_dpad_binding_and_resumes_held_dpad_on_release() {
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
    assert!(m.preview_slot.is_none(), "a held navigation direction stays suppressed");
    let consumed = m.input_with_editing(down, &p, false);
    assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
    assert_ne!(consumed & down, 0);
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
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p, training);
        assert_eq!(m.preview_slot, Some(PresetSlot::DpadDown));
        assert!(!m.cancel_pending);
        assert!(m.ledge_held(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN));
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
        m.row = MenuRow::ALL
            .into_iter()
            .find(|row| row.slot() == Some(slot))
            .unwrap();
        m.input(0, &p);
        let custom = p.list(slot).options.len() + PresetSlot::BUTTON_CUSTOM_OFFSET;
        for _ in 0..slot.templates() {
            if m.choices[slot as usize] == custom {
                break;
            }
            m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p);
            m.input(0, &p);
        }
        assert_eq!(m.choices[slot as usize], custom, "{slot:?}");
        action(&mut m, &p, "Edit sequence", true);
        m.input(0, &p);
        assert!(m.recipe_editing && m.editor.is_some());
        m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
        m.input(0, &p);
        action(&mut m, &p, "Change focused field", true);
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
        assert_eq!(
            restored.recipe_snapshot(&reloaded, slot, restored.choices[slot as usize]),
            Some(sequence)
        );
        m.complete_saved_snapshot(&p, slot, custom, false, Some(sequence), Some("My sequence"));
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
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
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
    let text = "[kirby.y.first]\nbuiltin=counter_hold\ndefault=true\n[kirby.y.second]\nbuiltin=counter_hold\n[kirby.x.normal]\nbuiltin=normal\nname=Short hop\ndefault=true\n";
    let p = presets(text);
    let mut m = MenuSelection::new(&p);
    m.load_saved_recipes(&p, &Catalog::parse(text).unwrap(), 6);
    for slot in [PresetSlot::X, PresetSlot::Y] {
        let builtin = if slot == PresetSlot::X {
            Builtin::Normal
        } else {
            Builtin::Counter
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
