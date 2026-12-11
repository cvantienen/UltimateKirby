use super::*;

#[test]
fn auto_shield_row_displays_its_independent_toggle() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(6).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(2);
    assert_eq!(row_value(profile, &selection, MenuRow::AutoShield, false),
        Some(toggle_value(false)));
    selection.auto_shield = true;
    assert_eq!(row_value(profile, &selection, MenuRow::AutoShield, false),
        Some(toggle_value(true)));
}


#[test]
fn direct_menu_keeps_contextual_controls_and_appearance_actions() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(6).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.menu_hidden = false;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.direct_controls.as_ref().unwrap().to_str().unwrap().contains("R3"));
    assert_eq!(snapshot.body.len(), MenuSelection::APPEARANCE_ROWS);
    assert!(matches!(snapshot.body_widgets[12], PanelWidget::Action { .. }));
    assert!(matches!(snapshot.body_widgets[13], PanelWidget::Action { .. }));
    assert!(!snapshot.body.iter().any(|line| line.to_bytes().starts_with(b"Show help")));
}

#[test]
fn compact_status_is_cached_without_help() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.appearance.show_help = false;
    selection.save_status = Some("Save failed: disk unavailable".into());
    selection.set_training_category(0);
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert_eq!(snapshot.status.unwrap().to_bytes(), b"Save failed: disk unavailable");
    selection.training_tab_focus = true;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.timing.is_empty());
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance_status = Some("Appearance saved".into());
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert_eq!(snapshot.status.unwrap().to_bytes(), b"Appearance saved");
}

#[test]
fn selected_recipe_timing_uses_current_choice_and_stays_out_of_categories() {
    let catalog = kirby_assist_core::sequence_config::Catalog::parse(
        "[kirby.neutral.preview]\nstart_delay=3\nactions=wait:2,nair\n",
    ).unwrap();
    let mut profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let profile = profiles.profile(6).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(0);
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.body.is_empty() && snapshot.timing.is_empty());
    selection.recipe_editing = true;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert_eq!(snapshot.timing.first(), Some(&(3, false)));
    assert!(snapshot.timing_label.is_some());
    selection.training_tab_focus = true;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.timing.is_empty() && snapshot.timing_label.is_none());
}

#[test]
fn settings_snapshot_keeps_appearance_focus_and_rejects_stale_requests() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance_row = 4;
    selection.appearance.show_help = false;
    let snapshot = build(profile, &selection, false, 7).unwrap();
    assert_eq!(snapshot.focus, Some(4));
    assert_eq!(snapshot.body.len(), MenuSelection::APPEARANCE_ROWS);
    assert!(snapshot.matches_request(0, selection.revision, 7));
    assert!(!snapshot.matches_request(1, selection.revision, 7));
    assert!(!snapshot.matches_request(0, selection.revision, 8));
}

#[test]
fn labels_and_values_remain_separate_and_help_can_be_hidden() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.set_training_category(2);
    selection.appearance.show_help = true;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(snapshot
        .values
        .iter()
        .all(|v| !v.label.to_bytes().contains(&b':')));
    assert!(snapshot
        .values
        .iter()
        .any(|v| v.enabled.is_some() && !v.value.to_bytes().is_empty()));
    assert!(snapshot.body.is_empty());
    assert!(snapshot.contextual_help.is_none());
    selection.appearance.show_help = false;
    assert!(build(profile, &selection, false, 0)
        .unwrap()
        .body
        .is_empty());
}

#[test]
fn panel_widgets_use_typed_state_and_numeric_ranges_without_changing_selection() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance.scale = 200;
    selection.appearance.show_help = true;
    let revision = selection.revision;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(
        matches!(&snapshot.body_widgets[1], PanelWidget::Meter { fraction, value, .. }
        if *fraction == 1.0 && value.to_bytes() == b"200%")
    );
    assert!(matches!(
        snapshot.body_widgets[12],
        PanelWidget::Action { .. }
    ));
    assert_eq!(snapshot.body_widgets.len(), snapshot.body.len());
    assert_eq!(selection.revision, revision);
    selection.training_tab_focus = true;
    selection.appearance.show_help = false;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(
        !snapshot.body.is_empty(),
        "category navigation remains visible with help off"
    );
    assert!(snapshot
        .body_widgets
        .iter()
        .all(|widget| matches!(widget, PanelWidget::Text)));
}

#[test]
fn tuning_widgets_bound_invalid_and_out_of_range_meter_values() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.tuning_page = true;
    selection.tuning_group = usize::MAX;
    let index = 0;
    let panel = RecipePanel::default();
    let line = CString::new(format!("{}: invalid", kirby_assist_core::fighters::fighter_tuning::LABELS[index])).unwrap();
    for (value, expected) in [(f32::NAN, 0.0), (f32::INFINITY, 0.0), (f32::MAX, 1.0), (-f32::MAX, 0.0)] {
        selection.tuning.0[index] = Some(value);
        let widgets = panel_widgets(profile, &selection, &panel, std::slice::from_ref(&line));
        assert!(matches!(widgets[0], PanelWidget::Meter { fraction, .. } if fraction == expected));
    }
    assert!(build(profile, &selection, false, 0).is_ok());
}

#[test]
/// Ensures toggle labels correspond to their selected indices.
fn toggle_rows_keep_matching_labels_and_positions() {
    assert_eq!(toggle_value(false), ("OFF".to_owned(), 0, 2));
    assert_eq!(toggle_value(true), ("ON".to_owned(), 1, 2));
}

#[test]
fn structured_chrome_keeps_source_owned_names_paths_and_controller_chords() {
    let name = "My / recipe | Left/Right: literal name";
    let fragments = presentation_cache::details(name, false);
    assert_eq!(fragments.len(), 1);
    assert_eq!(fragments[0].value.to_str().unwrap(), name);
    let path = "sd:/ultimate/kirby_assist/sequences.txt";
    assert_eq!(
        presentation_cache::details(path, true)[0]
            .value
            .to_str()
            .unwrap(),
        path
    );
    let controls = presentation_cache::details(
        "R3: editor | X: test | Y: save | B: back | ZL/ZR: category",
        true,
    );
    assert_eq!(controls.len(), 5);
    for (control, key) in
        controls
            .iter()
            .zip(["[L + R3]", "[L + X]", "[L + Y]", "[L + B]", "[L + ZL - ZR]"])
    {
        assert!(control.control);
        assert_eq!(control.label.as_ref().unwrap().to_str().unwrap(), key);
        assert!(!control.value.to_bytes().contains(&b'|'));
    }
}

#[test]
fn focused_pages_disclose_row_count_without_hiding_settings() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(6).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(3);
    let snapshot = build(profile, &selection, false, 0).unwrap();
    let count = snapshot.body.len();
    let focus = snapshot.focus.unwrap();
    assert!(count > 0);
    assert!(snapshot.direct_controls.as_ref().unwrap().to_str().unwrap()
        .ends_with(&format!("| {} / {}", focus + 1, count)));
    assert_eq!(snapshot.body_widgets.len(), count);
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let appearance = build(profile, &selection, false, 0).unwrap();
    assert_eq!(appearance.body.len(), MenuSelection::APPEARANCE_ROWS);
    assert!(appearance.direct_controls.unwrap().to_str().unwrap().ends_with("/ 14"));
}
