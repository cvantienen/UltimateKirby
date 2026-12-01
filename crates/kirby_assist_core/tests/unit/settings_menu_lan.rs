use super::*;
fn action(m: &mut MenuSelection, p: &MenuPresets, label: &str) -> u32 {
    m.input(0, p);
    m.input(MAPPER_L | DPAD_LEFT | MENU_STICK_CLICK, p);
    let index = m.menu_action_labels().iter().position(|value| *value == label).unwrap();
    for _ in 0..index { m.input(0, p); m.input(MAPPER_L | DPAD_DOWN, p); }
    m.input(0, p);
    m.input(MAPPER_L | MENU_STICK_CLICK, p)
}

#[test]
fn network_category_has_explicit_independent_session_controls() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    m.set_training_category(5);
    assert!(m.network_page() && !m.tuning_page);
    assert!(m.display_rows().is_empty());
    assert!(!m.lan_enabled && !m.lan_receiving && !m.telemetry_enabled && !m.log_stream_enabled);
    let rows = 4;
    assert_eq!(m.recipe_panel(&p).body.len(), rows);
    let tuning = m.tuning;
    for row in 0..rows {
        m.network_row = row;
        m.input(0, &p);
        assert_ne!(action(&mut m, &p, "Toggle selected connection setting") & MENU_STICK_CLICK, 0);
        assert_eq!(m.lan_toggle_requested, row == 0);
        assert_eq!(m.lan_receive_requested, row == 1);
        assert_eq!(m.telemetry_toggle_requested, row == 2);
        assert_eq!(m.log_stream_toggle_requested, row == 3);
        m.input(MAPPER_L | MENU_STICK_CLICK, &p);
        assert!(!m.lan_toggle_requested && !m.lan_receive_requested && !m.telemetry_toggle_requested && !m.log_stream_toggle_requested);
        m.input(0, &p);
        action(&mut m, &p, "Toggle selected connection setting");
        assert!(m.lan_toggle_requested || m.lan_receive_requested || m.telemetry_toggle_requested || m.log_stream_toggle_requested);
        for _ in 0..120 {
            m.input(MAPPER_L | DPAD_RIGHT, &p);
            assert!(!m.lan_toggle_requested && !m.lan_receive_requested && !m.telemetry_toggle_requested && !m.log_stream_toggle_requested);
        }
        for button in [MAPPER_X, MAPPER_Y] {
            m.input(0, &p);
            m.input(button, &p);
            assert_eq!(m.tuning, tuning);
            assert!(!m.tuning_save_requested && !m.save_requested);
        }
    }
    m.row = MenuRow::FighterSettings;
    m.input(0, &p);
    action(&mut m, &p, "Categories");
    assert!(!m.tuning_page, "Network back must not reopen fighter tuning");
    m.set_training_category(5);
    m.network_row = rows - 1;
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.network_row, 0);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_UP, &p);
    assert_eq!(m.navigation_focus, Some(0));
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_RIGHT, &p);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    assert!(m.training_tab_focus);
    m.input(0, &p);
    m.input(MAPPER_L | DPAD_LEFT, &p);
    assert_eq!(m.training_category, 4);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK, &p);
    assert!(m.tuning_page);
    for group in 0..MenuSelection::TUNING_GROUPS.len() {
        m.tuning_group = group;
        assert!(!m.recipe_panel(&p).body.iter().any(|s| s.contains("UDP") || s.contains("Receive config")));
    }
}

#[test]
fn network_controls_are_not_accessible_outside_training() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    m.set_training_category(5);
    m.lan_enabled = true;
    m.lan_receiving = true;
    m.telemetry_enabled = true;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_A, &p, false);
    assert!(!m.network_page());
    assert!(!m.lan_toggle_requested && !m.lan_receive_requested && !m.telemetry_toggle_requested);
    assert!(!m.lan_enabled && !m.lan_receiving && !m.telemetry_enabled);
    m.input_with_editing(0, &p, true);
    assert!(!m.lan_enabled && !m.lan_receiving && !m.telemetry_enabled);
}

#[test]
fn remote_editing_requires_open_clean_training_menu() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    assert!(!m.lan_editing_allowed());
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    assert!(m.lan_editing_allowed());
    m.set_training_category(4);
    m.tuning.0[0] = Some(1.0);
    assert!(!m.lan_editing_allowed());
    m.saved_tuning = m.tuning;
    assert!(m.lan_editing_allowed());
    let key = (PresetSlot::Roll as usize, 0);
    let e = m.editor.get_or_insert_with(Default::default);
    e.ensure(key, editor::RecipeEditor::custom());
    for cursor in 0..100 {
        e.cursor = cursor;
        e.adjust(key, true);
        if e.edited(key) {
            break;
        }
    }
    assert!(
        !m.lan_editing_allowed(),
        "nonselected unsaved recipe blocks remote overwrite"
    );
    m.editor.as_mut().unwrap().mark_saved(key);
    assert!(m.lan_editing_allowed());
    m.menu_hidden = true;
    assert!(!m.lan_editing_allowed());
}
