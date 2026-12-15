#![allow(dead_code)]

use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;

use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;

use kirby_assist_core::sequence_config::Catalog;

use kirby_assist_core::settings_menu::MenuRow;

use kirby_assist_core::settings_menu::MenuSelection;

use kirby_assist_core::settings_menu::RecipePanel;

// Keep the production view without rerunning live_menu's embedded suites.
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => {};
}

mod game_reader {
    pub const PROJECTILE_CAPABILITIES_AVAILABLE: bool = false;
}
#[path = "../../../src/live/settings_menu/view.rs"]
mod view;
use view::PanelWidget;
#[path = "../../../src/live/settings_menu/presentation_cache.rs"]
mod presentation;

fn profiles() -> FighterProfiles {
    let source = Catalog::parse("[bowser.neutral.first]\nname=First / recipe\nstart_delay=0\nactions=grab:4\n[bowser.neutral.second]\nname=Second recipe\nstart_delay=0\nactions=up_b:4\n").unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&source).unwrap();
    profiles
}

#[test]
fn appearance_widgets_follow_ordered_fields_and_narrow_width_range() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.appearance.width = 240;
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    for (row, label) in [(1, "UI scale"), (2, "Text size"), (3, "Width"),
        (4, "Height"), (6, "Position X"), (7, "Position Y"),
        (8, "Horizontal inset"), (9, "Vertical inset"),
        (10, "Corner rounding"), (11, "Background opacity")] {
        match &snapshot.body_widgets[row] {
            PanelWidget::Meter { label: actual, fraction, .. } => {
                assert_eq!(actual.to_str().unwrap(), label);
                assert!((0.0..=1.0).contains(fraction));
                if row == 3 { assert_eq!(*fraction, 0.0); }
            }
            _ => panic!("appearance row {row} must be a meter"),
        }
    }
    assert!(matches!(&snapshot.body_widgets[5], PanelWidget::Choice { .. }));
    for (row, expected) in [(12, "Restore defaults"), (13, "Save appearance")] {
        match &snapshot.body_widgets[row] {
            PanelWidget::Action { label } => assert_eq!(label.to_str().unwrap(), expected),
            _ => panic!("appearance row {row} must be an action"),
        }
    }
}

#[test]
fn cached_options_match_controller_order_and_hide_the_blank_quick_template() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.input_with_editing(0, &profile.menu_options, false);
    menu.input_with_editing(kirby_assist_core::shared::native_input::MAPPER_MINUS, &profile.menu_options, false);
    menu.input_with_editing(0, &profile.menu_options, false);
    let slot = MenuRow::Neutral.slot().unwrap();
    let before = (menu.choices, menu.revision, menu.content_revision);
    let options = menu.visible_choice_labels(&profile.menu_options, slot);
    assert_eq!(options.iter().map(|(_, name)| *name).collect::<Vec<_>>(), ["First / recipe", "Second recipe"]);
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    let row = snapshot.values.iter().find(|v| v.row == MenuRow::Neutral).unwrap();
    assert_eq!(row.options.iter().map(|s| s.to_str().unwrap()).collect::<Vec<_>>(), ["First / recipe", "Second recipe"]);
    assert_eq!(row.selected_option, menu.choice_position(&profile.menu_options, slot).0);
    assert_eq!((menu.choices, menu.revision, menu.content_revision), before);
    menu.quick_menu = false;
    assert!(menu.visible_choice_labels(&profile.menu_options, slot).iter().any(|(_, name)| *name == "Custom (6 slots)"));
}

#[test]
fn reused_snapshot_refreshes_selected_option_and_keeps_owned_options() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.input_with_editing(0, &profile.menu_options, false);
    let slot = MenuRow::Neutral.slot().unwrap();
    let mut snapshot = view::build(profile, &menu, false, 0).unwrap();
    let row = snapshot.values.iter().position(|v| v.row == MenuRow::Neutral).unwrap();
    let pointer = snapshot.values[row].options[0].as_ptr();
    menu.choices[slot as usize] = menu.visible_choice_labels(&profile.menu_options, slot)[1].0;
    assert!(snapshot.refresh_cursor(profile, &menu, false, 0));
    assert_eq!(snapshot.values[row].selected_option, 1);
    assert_eq!(snapshot.values[row].options[0].as_ptr(), pointer);
}

#[test]
fn button_options_use_source_overrides_and_deduplicate_builtin_choices() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let menu = MenuSelection::new(&profile.menu_options);
    let slot = PresetSlot::X;
    let options = menu.visible_choice_labels(&profile.menu_options, slot);
    let mut builtins = Vec::new();
    for &(index, name) in &options {
        assert_eq!(name, menu.choice_labels(&profile.menu_options, slot, index).unwrap().1);
        if let Some(builtin) = menu.choice_builtin(&profile.menu_options, slot, index) {
            assert!(!builtins.contains(&builtin));
            builtins.push(builtin);
        }
    }
    assert!(!builtins.is_empty());
    assert_eq!(options.len(), menu.choice_position(&profile.menu_options, slot).1);
}

#[test]
fn widget_semantics_do_not_depend_on_display_text_or_headers() {
    use kirby_assist_core::settings_menu::{PanelRow, PanelWidget as Widget};
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let menu = MenuSelection::new(&profile.menu_options);
    let panel = RecipePanel {
        header: vec!["Changed wording".into()],
        body: vec!["Unknown: option/other".into(), "[x] Misleading checkbox".into()],
        rows: vec![
            PanelRow { field: None, widget: Widget::Choice { label: "Direction".into(), value: "Toward opponent".into() } },
            PanelRow { field: None, widget: Widget::Text },
        ],
        ..Default::default()
    };
    let widgets = view::panel_widgets(&panel, &[c"Unknown: option/other".to_owned(), c"[x] Misleading checkbox".to_owned()]).unwrap();
    assert!(matches!(&widgets[0], PanelWidget::Choice { label, value }
        if label.to_str().unwrap() == "Direction" && value.to_str().unwrap() == "Toward opponent"));
    assert!(matches!(widgets[1], PanelWidget::Text));
    assert!(view::build(profile, &menu, false, 0).is_ok());
}

#[test]
fn rename_and_delete_fields_use_core_state_without_parsing_name_punctuation() {
    use kirby_assist_core::shared::native_input::MAPPER_L;
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.input_with_editing(0, &profile.menu_options, true);
    menu.menu_hidden = false;
    menu.training_categories_active = false;
    menu.training_tab_focus = false;
    menu.quick_menu = false;
    menu.row = MenuRow::Neutral;
    let command = |menu: &mut MenuSelection, label: &str| {
        let presets = &profile.menu_options;
        menu.input_with_editing(MAPPER_L, presets, true);
        menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, true);
        menu.input_with_editing(MAPPER_L, presets, true);
        let index = menu.menu_actions().iter().position(|action| *action == label).unwrap();
        for _ in 0..index {
            menu.input_with_editing(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_DOWN, presets, true);
            menu.input_with_editing(MAPPER_L, presets, true);
        }
        menu.input_with_editing(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT, presets, true);
        menu.input_with_editing(MAPPER_L, presets, true);
    };
    command(&mut menu, "Manage recipe");
    command(&mut menu, "Confirm selected item / erase character");
    let (name, _, picker) = menu.rename_presentation().unwrap();
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    match &snapshot.body_widgets[0] {
        PanelWidget::Field { label, value } => {
            assert_eq!(label.to_str().unwrap(), "Name");
            assert_eq!(value.to_str().unwrap(), name);
        }
        _ => panic!("rename must expose an unmarked name"),
    }
    assert!(matches!(&snapshot.body_widgets[2], PanelWidget::Choice { value, .. } if value.to_str().unwrap() == picker));
    assert!(menu.delete_presentation(&profile.menu_options).is_none());
    command(&mut menu, "Back");
    use kirby_assist_core::policies::ledge_trap::DPAD_DOWN;
    for _ in 0..3 {
        menu.input_with_editing(MAPPER_L, &profile.menu_options, true);
        menu.input_with_editing(MAPPER_L | DPAD_DOWN, &profile.menu_options, true);
    }
    command(&mut menu, "Confirm selected item / erase character");
    assert!(menu.rename_presentation().is_none());
    let name = menu.delete_presentation(&profile.menu_options).unwrap();
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    assert!(matches!(&snapshot.body_widgets[0], PanelWidget::Field { label, value }
        if label.to_str().unwrap() == "Delete option" && value.to_str().unwrap().starts_with(name)));
}

#[test]
fn recipe_producer_preserves_units_and_stable_field_identity() {
    use kirby_assist_core::settings_menu::{PanelField, PanelWidget as Widget};
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.training_categories_active = false;
    menu.quick_menu = false;
    menu.row = MenuRow::Neutral;
    menu.choices[PresetSlot::Neutral as usize] = 0;
    menu.recipe_editing = true;
    let panel = menu.recipe_panel(&profile.menu_options);
    assert!(panel.rows.iter().any(|row| matches!(&row.widget, Widget::Field { label, value }
        if label == "Start delay" && value.ends_with(" frames"))));
    assert!(panel.rows.iter().any(|row| matches!(row.field, Some(PanelField::Recipe(kirby_assist_core::settings_menu::RecipeField::Kind(0))))));
    assert!(panel.rows.iter().any(|row| matches!(&row.widget, Widget::Field { label, value }
        if label == "Step fields" && value.contains("Hold input: 1f"))));
}

#[test]
fn copy_actions_preserve_names_and_do_not_infer_commands() {
    use kirby_assist_core::settings_menu::{PanelRow, PanelWidget as Widget};
    let name = "Restore defaults / Save: folder/a → b · [custom]  ";
    let panel = RecipePanel {
        body: vec![format!("> 01  {name}")], source_owned: true,
        rows: vec![PanelRow { field: None, widget: Widget::Action { label: name.into() } }],
        ..Default::default()
    };
    let widgets = view::panel_widgets(&panel, &[std::ffi::CString::new(&panel.body[0][..]).unwrap()]).unwrap();
    assert!(matches!(&widgets[0], PanelWidget::Action { label } if label.to_str().unwrap() == name));
    let fragments = presentation::details(name, false);
    assert_eq!(fragments[0].value.to_str().unwrap(), name);
    assert!(fragments[0].label.is_none());
}

#[test]
fn button_picker_state_is_explicit_not_inferred_from_its_label() {
    use kirby_assist_core::settings_menu::{PanelRow, PanelWidget as Widget};
    let panel = RecipePanel {
        body: vec!["[ ] Attack".into(), "[x] Shield".into()],
        rows: vec![
            PanelRow { field: None, widget: Widget::Toggle { label: "Attack".into(), enabled: true } },
            PanelRow { field: None, widget: Widget::Toggle { label: "Shield".into(), enabled: false } },
        ],
        ..Default::default()
    };
    let body = panel.body.iter().map(|text| std::ffi::CString::new(text.as_str()).unwrap()).collect::<Vec<_>>();
    let widgets = view::panel_widgets(&panel, &body).unwrap();
    assert!(matches!(widgets[0], PanelWidget::Toggle { enabled: true, .. }));
    assert!(matches!(widgets[1], PanelWidget::Toggle { enabled: false, .. }));
}

#[test]
fn contextual_help_uses_selected_description_and_respects_visibility() {
    let mut menu = MenuSelection::default();
    menu.recipe_editing = true;
    menu.appearance.show_help = true;
    let panel = RecipePanel {
        header: vec!["STEP 1 / 1 | Wait".into(), "Input schedule: 12f | done F13".into(), "Wait longer without changing animation speed.".into()],
        ..RecipePanel::default()
    };
    assert_eq!(presentation::contextual_help(&menu, &panel).unwrap().to_str().unwrap(), "Wait longer without changing animation speed.");
    menu.appearance.show_help = false;
    assert!(presentation::contextual_help(&menu, &panel).is_none());
}

#[test]
fn every_page_has_aligned_rows_without_changing_selection() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        let before = (menu.choices, menu.revision, menu.content_revision);
        let panel = menu.recipe_panel(&profile.menu_options);
        assert_eq!(panel.rows.len(), panel.body.len(), "category {category}");
        let snapshot = view::build(profile, &menu, false, 0).unwrap();
        assert_eq!(snapshot.body_widgets.len(), snapshot.body.len());
        assert_eq!((menu.choices, menu.revision, menu.content_revision), before);
    }
}

#[test]
fn invalid_authored_widget_text_keeps_its_row_and_focus() {
    use kirby_assist_core::settings_menu::{PanelRow, PanelWidget as Widget};
    let panel = RecipePanel { source_owned: true, focus: Some(1),
        body: vec!["invalid\0name".into(), "Valid option".into()],
        rows: vec![
            PanelRow { field: None, widget: Widget::Action { label: "invalid\0name".into() } },
            PanelRow { field: None, widget: Widget::Action { label: "Valid option".into() } },
        ], ..Default::default() };
    let body = vec![c"Invalid menu text".to_owned(), c"Valid option".to_owned()];
    let widgets = view::panel_widgets(&panel, &body).unwrap();
    assert_eq!(widgets.len(), 2);
    assert_eq!(panel.focus, Some(1));
    assert!(matches!(&widgets[0], PanelWidget::Action { label } if label.to_str().unwrap() == "Invalid menu text (embedded NUL)"));
    assert!(matches!(&widgets[1], PanelWidget::Action { label } if label.to_str().unwrap() == "Valid option"));
}
