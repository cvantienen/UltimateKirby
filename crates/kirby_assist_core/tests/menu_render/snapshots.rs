#[test]
fn match_and_training_entry_points_share_layout_and_readable_text() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    input(&mut menu, profile, 0, false);
    menu.menu_hidden = false;
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    let compact_text = draw(&snapshot, false);
    let compact_size = TRACE.with(|trace| trace.borrow().window_size);
    TRACE.with(|trace| *trace.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 1280.0, 720.0);
    }
    TRACE.with(|trace| {
        let trace = trace.borrow();
        assert_eq!(trace.window_size, compact_size);
        assert_eq!(trace.text, compact_text);
        assert!(trace.smallest_font >= snapshot.appearance.font_size(720.0));
    });
}

#[test]
fn bounded_option_window_tracks_cursor_without_rebuilding_context() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_MINUS, false);
    direct_command(&mut m, p, "Button bindings", false);
    let mut snapshot = view::build(p, &m, false, 0).unwrap();
    assert!(snapshot.values.len() > 7);
    assert!(snapshot.row_context.is_empty());
    snapshot.mode = 0;
    snapshot.actions_open = false;
    snapshot.focus = None;
    snapshot.body.clear();
    snapshot.row = snapshot.values.last().unwrap().row;
    let (start, end, focus) = snapshot.row_window();
    assert_eq!(start, 0);
    assert_eq!(end, snapshot.values.len());
    assert_eq!(focus, end - 1);
    let text = draw(&snapshot, false);
    assert!(text.contains(&snapshot.values[focus].label.to_str().unwrap().to_owned()));
    assert!(text
        .iter()
        .any(|line| line.ends_with(snapshot.values[focus].value.to_str().unwrap())));
    assert!(text.contains(&snapshot.values[0].label.to_str().unwrap().to_owned()));
    assert!(snapshot.row_context.is_empty());
    assert_eq!(text.iter().filter(|s| s.starts_with("Hold L")).count(), 1);
}

#[test]
fn independent_battle_hud_draws_only_fixed_mode_text_and_balances_collapsed_windows() {
    for collapse in [false, true] {
        TRACE.with(|t| {
            *t.borrow_mut() = Trace {
                collapse,
                ..Default::default()
            }
        });
        unsafe {
            style::draw_battle_hud(
                1,
                c"Spacing",
                (1.0, 0.73, 0.42),
                bindings::ImVec2_c { x: 1280., y: 720. },
                1.,
            );
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert_eq!(
                t.text,
                if collapse {
                    vec![]
                } else {
                    vec!["Spacing".to_owned()]
                }
            );
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
            assert_eq!((t.begins, t.ends), (1, 1));
            assert!((t.position[0] - 1280.0 * 0.38).abs() < 0.01);
            assert!((t.position[1] - 720.0 * 0.92).abs() < 0.01);
            assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
        });
    }
}

#[test]
fn unified_match_snapshots_use_full_layout_and_do_not_advertise_training_actions() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    m.begin_match();
    input(&mut m, p, 0, false);
    assert!(m.menu_hidden);
    input(&mut m, p, MAPPER_MINUS, false);
    for category in [0, 1, 2, 3, MenuSelection::APPEARANCE_CATEGORY] {
        m.set_training_category(category);
        let snapshot = view::build(p, &m, false, 0).unwrap();
        assert!(!snapshot.editing_allowed);
        assert!(snapshot.navigation.is_some());
        assert_eq!(
            snapshot.categories.len(),
            MenuSelection::TRAINING_CATEGORIES.len()
        );
        let controls = snapshot.control_legend().to_str().unwrap();
        assert!(controls.contains("Hold L") && controls.contains("R3"));
        assert!(!controls.contains("R3 edit") && !controls.contains("A manage"));
    }
    input(&mut m, p, 0, true);
    let snapshot = view::build(p, &m, false, 0).unwrap();
    assert!(snapshot.editing_allowed);
}

#[test]
fn unified_menu_preserves_categories_choices_and_hud_across_scene_permissions() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.begin_match();
    input(&mut menu, p, 0, false);
    assert!(menu.menu_hidden);
    input(&mut menu, p, MAPPER_MINUS, false);
    menu.set_training_category(1);
    let choices = menu.choices;
    let battle = view::build(p, &menu, false, 7).unwrap();
    assert!(!battle.editing_allowed);
    assert!(!draw(&battle, false).is_empty());
    let hud = view::BattleHud::new();
    hud.publish(&menu, 2);
    let mode = hud.current().unwrap().1;
    input(&mut menu, p, 0, true);
    let training = view::build(p, &menu, false, 7).unwrap();
    assert!(training.editing_allowed);
    assert_eq!(training.categories.len(), battle.categories.len());
    assert_eq!(training.values.len(), battle.values.len());
    assert_eq!(menu.training_category, 1);
    assert_eq!(menu.choices, choices);
    input(&mut menu, p, 0, false);
    assert!(!menu.editing_allowed());
    assert_eq!(menu.training_category, 1);
    assert_eq!(menu.choices, choices);
    assert!(battle.matches_session(p.fighter_kind, 7));
    assert!(!battle.matches_session(p.fighter_kind, 8));
    menu.begin_match();
    input(&mut menu, p, 0, false);
    assert!(menu.menu_hidden);
    hud.publish(&menu, 2);
    assert_eq!(hud.current().unwrap().1, mode);
}

#[test]
fn training_help_is_present_once_without_losing_controls() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    input(&mut m, p, MAPPER_MINUS, true);
    m.set_training_category(2);
    m.quick_menu = false;
    m.modes_menu = false;
    m.row = MenuRow::AutoMash;
    m.appearance.show_help = true;
    let snapshot = view::build(p, &m, false, 0).unwrap();
    assert!(snapshot.body.is_empty());
    assert!(snapshot.contextual_help.is_none());
    assert!(!snapshot
        .header
        .iter()
        .any(|line| line.to_str().unwrap().starts_with("Help:")));
    assert!(snapshot.control_legend()
        .to_str()
        .unwrap()
        .contains("Minus close"));
    assert_eq!(
        snapshot.categories.len(),
        MenuSelection::TRAINING_CATEGORIES.len()
    );
}

#[test]
fn training_categories_publish_only_their_options_and_rebuild_without_mutation() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    input(&mut m, p, MAPPER_MINUS, true);
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() as u8 {
        m.set_training_category(category);
        let snapshot = view::build(p, &m, false, 0).unwrap();
        assert!(snapshot.training_categories_active && !snapshot.training_tab_focus);
        assert_eq!(snapshot.training_category, category);
        assert!(snapshot
            .navigation
            .as_ref()
            .unwrap()
            .to_str()
            .unwrap()
            .contains(if category == 3 {
                "FIGHTER SETTINGS"
            } else {
                MenuSelection::TRAINING_CATEGORIES[category as usize]
            }));
        if category >= 3 {
            assert!(snapshot.values.is_empty());
            if category == MenuSelection::BATTLE_LOG_CATEGORY {
                assert!(snapshot.battle_logs && snapshot.body.is_empty());
            } else {
                assert!(!snapshot.body.is_empty());
            }
        } else {
            assert!(!snapshot.values.is_empty());
            assert!(snapshot.values.iter().any(|value| value.row == m.row));
            assert!(snapshot.values.iter().all(|value| {
                m.display_rows().contains(&value.row) && !MenuSelection::page_link(value.row)
            }));
        }
        let before = (m.choices, m.row, m.revision);
        let restored = view::build(p, &m, false, 0).unwrap();
        assert_eq!(before, (m.choices, m.row, m.revision));
        assert!(!restored.training_tab_focus);
        assert_eq!(restored.values.len(), snapshot.values.len());
        assert_eq!(restored.mode, snapshot.mode);
    }
}

#[test]
fn row_navigation_reuses_text_but_page_mode_and_content_changes_invalidate_it() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_MINUS, false);
    input(&mut m, p, 0, false);
    let mut snapshot = view::build(p, &m, false, 2).unwrap();
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::policies::ledge_trap::DPAD_DOWN,
        false,
    );
    let pointer = snapshot.values[0].line.as_ptr();
    assert_eq!(m.row, MenuRow::Jump);
    assert!(snapshot.refresh_cursor(p, &m, false, 2));
    assert_eq!(snapshot.values[0].line.as_ptr(), pointer);
    assert_eq!(snapshot.row, MenuRow::Jump);
    assert!(snapshot.matches_request(p.fighter_kind, m.revision, 2));
    assert!(!snapshot.matches_request(22, m.revision, 2));
    assert!(!snapshot.matches_request(p.fighter_kind, m.revision + 1, 2));
    assert!(!snapshot.matches_request(p.fighter_kind, m.revision, 3));
    assert!(!snapshot.reusable(p, &m, true, 2));
    assert!(!snapshot.reusable(p, &m, false, 3));
    m.button_menu = true;
    assert!(
        !snapshot.reusable(p, &m, false, 2),
        "page identity is checked even if a caller missed a content revision"
    );
    m.button_menu = false;
    input(&mut m, p, 0, false);
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::manual_controls::DPAD_UP,
        false,
    );
    assert_eq!(m.row, MenuRow::Neutral);
    input(&mut m, p, 0, false);
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT,
        false,
    );
    assert!(
        !snapshot.reusable(p, &m, false, 2),
        "changed saved values rebuild cached text"
    );
    let changed = view::build(p, &m, false, 2).unwrap();
    assert!(draw(&changed, false)
        .iter()
        .any(|s| s.contains("Second recipe")));
}
