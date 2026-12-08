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
    assert!(matches!(&snapshot.body_widgets[12], PanelWidget::Toggle { .. }));
    for (row, expected) in [(13, "Restore defaults"), (14, "Save appearance")] {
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
fn editor_choices_are_known_fields_not_slash_delimited_guesses() {
    let mut menu = MenuSelection::default();
    menu.recipe_editing = true;
    let panel = RecipePanel::default();
    match presentation::form_widget(&menu, &panel, ">   [Direction: Toward opponent]") {
        PanelWidget::Choice { label, value } => {
            assert_eq!(label.to_str().unwrap(), "Direction");
            assert_eq!(value.to_str().unwrap(), "Toward opponent");
        }
        _ => panic!("known direction field must be a choice"),
    }
    assert!(matches!(presentation::form_widget(&menu, &panel, "Distance / range: 12.0"), PanelWidget::Field { .. }));
    assert!(matches!(presentation::form_widget(&menu, &panel, "Mode control: Shield pressure ON/OFF"), PanelWidget::Field { .. }));
    assert!(matches!(presentation::form_widget(&menu, &panel, "Unknown: option/other"), PanelWidget::Text));
    assert!(matches!(presentation::form_widget(&menu, &panel, "> [Stop if airborne: OFF]"), PanelWidget::Toggle { enabled: false, .. }));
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
        for _ in 0..30 { menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, true); }
        menu.input_with_editing(MAPPER_L, presets, true);
        let index = menu.menu_actions().iter().position(|action| *action == label).unwrap();
        for _ in 0..index {
            menu.input_with_editing(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_DOWN, presets, true);
            menu.input_with_editing(MAPPER_L, presets, true);
        }
        menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, true);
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
fn numeric_and_collapsed_fields_keep_units_without_inventing_ranges() {
    let mut menu = MenuSelection::default();
    menu.recipe_editing = true;
    let panel = RecipePanel::default();
    for (source, expected_label, expected_value) in [
        ("> [Start delay: 12 frames]", "Start delay", "12 frames"),
        ("    Delay: 2f | Hold input: 4f | Left X: -100%", "Step fields", "Delay: 2f\nHold input: 4f\nLeft X: -100%"),
    ] {
        match presentation::form_widget(&menu, &panel, source) {
            PanelWidget::Field { label, value } => {
                assert_eq!(label.to_str().unwrap(), expected_label);
                assert_eq!(value.to_str().unwrap(), expected_value);
            }
            _ => panic!("verified editor row must be a field"),
        }
    }
    assert!(matches!(presentation::form_widget(&menu, &panel, "Delay: 2f | Unknown: path/a"), PanelWidget::Text));
}

#[test]
fn copy_actions_preserve_names_and_do_not_infer_commands() {
    let menu = MenuSelection::default();
    let panel = RecipePanel {
        header: vec!["COPY RECIPE / GENERIC TEMPLATE".into()],
        focus: Some(0),
        ..RecipePanel::default()
    };
    let name = "Restore defaults / Save: folder/a → b · [custom]  ";
    match presentation::form_widget(&menu, &panel, &format!("> 01  {name}")) {
        PanelWidget::Action { label } => assert_eq!(label.to_str().unwrap(), name),
        _ => panic!("copy source must be an action with an intact source name"),
    }
    let fragments = presentation::details(name, false);
    assert_eq!(fragments[0].value.to_str().unwrap(), name);
    assert!(fragments[0].label.is_none());
}

#[test]
fn button_picker_state_comes_from_its_checkbox_not_its_label() {
    let menu = MenuSelection::default();
    let panel = RecipePanel {
        header: vec!["STEP 01 | BUTTON COMBINATION".into()],
        ..RecipePanel::default()
    };
    assert!(matches!(presentation::form_widget(&menu, &panel, "> [x] Attack"), PanelWidget::Toggle { enabled: true, .. }));
    assert!(matches!(presentation::form_widget(&menu, &panel, "  [ ] Shield"), PanelWidget::Toggle { enabled: false, .. }));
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
