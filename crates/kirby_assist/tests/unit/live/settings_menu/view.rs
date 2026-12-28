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
    assert!(snapshot.commands.is_empty());
    assert_eq!(snapshot.shortcut, Some(c"L+L3  Save settings"));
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
    selection.save_status = Some("Save failed: disk unavailable".into());
    selection.set_training_category(0);
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert_eq!(snapshot.status.unwrap().to_bytes(), b"Save failed: disk unavailable");
    selection.set_training_category(selection.current_page());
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
        "[kirby.neutral.preview]\nstart_delay=3\nactions=wait:2,neutral_air\n",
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
    selection.set_training_category(selection.current_page());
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
    let revision = selection.revision;
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(
        matches!(&snapshot.body_widgets[1], PanelWidget::Meter { value, fraction: 1.0, .. }
        if value.to_bytes() == b"200%")
    );
    assert!(matches!(
        snapshot.body_widgets[12],
        PanelWidget::Action { .. }
    ));
    assert_eq!(snapshot.body_widgets.len(), snapshot.body.len());
    assert_eq!(selection.revision, revision);
    selection.set_training_category(selection.current_page());
    let snapshot = build(profile, &selection, false, 0).unwrap();
    assert!(
        !snapshot.body.is_empty(),
        "category navigation remains visible with help off"
    );
    assert_eq!(snapshot.body.len(), MenuSelection::APPEARANCE_ROWS);
    assert!(matches!(snapshot.body_widgets[12], PanelWidget::Action { .. }));
}

#[test]
fn numeric_widgets_keep_text_without_native_slider_state() {
    let panel = RecipePanel {
        body: vec!["Timing: Inherited".into()],
        rows: vec![kirby_assist_core::settings_menu::PanelRow {
            field: None,
            widget: kirby_assist_core::settings_menu::PanelWidget::Meter {
                label: "Timing".into(), value: "Inherited".into(), fraction: f32::NAN,
            },
        }],
        ..Default::default()
    };
    let widgets = panel_widgets(&panel, &[c"Timing: Inherited".to_owned()]).unwrap();
    assert!(matches!(&widgets[0], PanelWidget::Choice { value, .. } if value.to_bytes() == b"Inherited"));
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
fn focused_pages_keep_location_and_selected_widgets_without_duplicate_navigation() {
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(6).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(3);
    let snapshot = build(profile, &selection, false, 0).unwrap();
    let count = snapshot.body.len();
    let focus = snapshot.focus.unwrap();
    assert!(count > 0);
    assert!(focus < count);
    assert!(snapshot.location.to_str().unwrap().contains("Fighter settings"));
    assert_eq!(snapshot.body_widgets.len(), count);
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let appearance = build(profile, &selection, false, 0).unwrap();
    assert_eq!(appearance.body.len(), MenuSelection::APPEARANCE_ROWS);
    assert!(appearance.focus.is_some_and(|focus| focus < appearance.body.len()));
    assert!(appearance.location.to_str().unwrap().contains("Appearance"));
}

#[test]
fn assistance_separates_fighter_overrides_and_explains_disabled_followups() {
    use kirby_assist_core::fighters::{fighter_kinds, fighter_tuning::TRIP_FOLLOWUP};
    let profiles = kirby_assist_core::fighters::fighter_profiles::FighterProfiles::default();
    let profile = profiles.profile(fighter_kinds::KIRBY).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.y_fighter_kind = fighter_kinds::KIRBY;
    selection.set_training_category(2);
    selection.row = MenuRow::TripFollowup;
    selection.combo_assist = false;
    assert!(selection.row_visible(MenuRow::FairFollowup));
    let snap = build(profile, &selection, false, 0).unwrap();
    assert!(snap.summary.unwrap().to_str().unwrap().contains("Blocked: enable Combo follow-ups"));
    selection.tuning.0[TRIP_FOLLOWUP] = Some(0.);
    let snap = build(profile, &selection, false, 0).unwrap();
    assert_eq!(snap.summary.unwrap().to_str().unwrap(), "Unsaved / Disabled");
    selection.y_fighter_kind = fighter_kinds::LUCINA;
    assert!(!selection.row_visible(MenuRow::TripFollowup));
    assert!(selection.row_visible(MenuRow::TiltTurn));
}
