use super::*;

#[test]
fn settings_snapshot_keeps_appearance_focus_and_rejects_stale_requests() {
    let profiles = kirby_assist_core::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance_row = 4;
    selection.appearance.show_help = false;
    let snapshot = build(profile, &selection, false, 7).unwrap();
    assert_eq!(snapshot.focus, Some(4));
    assert_eq!(snapshot.body.len(), MenuSelection::APPEARANCE_ROWS);
    assert!(snapshot.matches_request(false, 0, selection.revision, 7));
    assert!(!snapshot.matches_request(false, 1, selection.revision, 7));
    assert!(!snapshot.matches_request(false, 0, selection.revision, 8));
}

#[test]
fn labels_and_values_remain_separate_and_help_can_be_hidden() {
    let profiles = kirby_assist_core::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.set_training_category(3);
    selection.appearance.show_help = true;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.values.iter().all(|v| !v.label.to_bytes().contains(&b':')));
    assert!(snapshot.values.iter().any(|v| v.enabled.is_some() && !v.value.to_bytes().is_empty()));
    assert!(!snapshot.body.is_empty());
    selection.appearance.show_help = false;
    assert!(build(profile, &selection, false, 0).unwrap().body.is_empty());
}

#[test]
fn panel_widgets_use_typed_state_and_numeric_ranges_without_changing_selection() {
    let profiles = kirby_assist_core::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(0).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.menu_hidden = false;
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance.scale = 200;
    selection.appearance.show_help = true;
    let revision = selection.revision;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(matches!(&snapshot.body_widgets[1], PanelWidget::Meter { fraction, value, .. }
        if *fraction == 1.0 && value.to_bytes() == b"200%"));
    assert!(matches!(snapshot.body_widgets[7], PanelWidget::Toggle { enabled: true, .. }));
    assert_eq!(snapshot.body_widgets.len(), snapshot.body.len());
    assert_eq!(selection.revision, revision);
    selection.set_training_category(5);
    selection.telemetry_enabled = false;
    selection.log_stream_enabled = true;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(matches!(snapshot.body_widgets[2], PanelWidget::Toggle { enabled: false, .. }));
    assert!(matches!(snapshot.body_widgets[3], PanelWidget::Toggle { enabled: true, .. }));
    selection.training_tab_focus = true;
    selection.appearance.show_help = false;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(!snapshot.body.is_empty(), "category navigation remains visible with help off");
    assert!(snapshot.body_widgets.iter().all(|widget| matches!(widget, PanelWidget::Text)));
}

#[test]
/// Ensures toggle labels correspond to their selected indices.
fn toggle_rows_keep_matching_labels_and_positions() {
    assert_eq!(toggle_value(false), ("OFF".to_owned(), 0, 2));
    assert_eq!(toggle_value(true), ("ON".to_owned(), 1, 2));
}
