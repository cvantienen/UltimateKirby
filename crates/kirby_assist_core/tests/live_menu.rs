#![allow(unexpected_cfgs, dead_code)]
// Compile the production menu adapter without the Switch/ImGui runtime.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
include!("support/menu_host.rs");

// Compile each embedded host suite once against the same real adapter.
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => { $($items)* };
}

#[path = "../../kirby_assist/src/live/settings_menu.rs"]
mod live_menu;
#[path = "../../kirby_assist/src/live/settings_menu/view.rs"]
mod view;
use view::PanelWidget;
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::settings_menu::{MenuRow, MenuSelection, RecipePanel};

#[test]
fn flat_pages_include_fighter_groups_and_telemetry_without_hold_to_enter() {
    use kirby_assist_core::settings_menu::{MenuSelection, MENU_STICK_CLICK};
    use kirby_assist_core::shared::native_input::*;
    let profiles = FighterProfiles::default();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let presets = &profile.menu_options;
    let mut selection = MenuSelection::new(presets);
    selection.set_training_category(0);
    selection.menu_hidden = false;
    selection.input(0, presets);
    selection.input(MAPPER_ZL, presets);
    assert_eq!(selection.training_category, 0, "pages require held L");
    for page in MenuSelection::PAGE_ORDER {
        selection.input(MAPPER_L, presets);
        for _ in 0..MenuSelection::PAGE_ORDER.len() {
            if selection.training_category == page { break; }
            let mask = selection.input(MAPPER_L | MAPPER_ZR, presets);
            assert_ne!(mask & MAPPER_ZR, 0);
            selection.input(MAPPER_L, presets);
        }
        assert_eq!(selection.training_category, page);
        assert!(selection.dropdown_title().is_none());
    }
    selection.set_training_category(MenuSelection::TELEMETRY_CATEGORY);
    let snapshot = view::build(profile, &selection, false, 0).unwrap();
    assert!(snapshot.telemetry);
    assert!(snapshot.values.is_empty());
    assert!(!selection.command_labels().iter().any(|s| s == "Assist decisions"));
    selection.input(MAPPER_L, presets);
    selection.input(MAPPER_L | MAPPER_DPAD_RIGHT, presets);
    assert!(selection.tcp_page());
    selection.input(MAPPER_L, presets);
    selection.input(MAPPER_L | MAPPER_ZR, presets);
    assert!(selection.diagnostics_page());
    assert!(selection.command_labels().is_empty());
    selection.input(MAPPER_L, presets);
    selection.input(MAPPER_L | MAPPER_DPAD_DOWN, presets);
    let scroll = selection.telemetry_scroll;
    assert!(scroll > 0);
    for key in [MAPPER_DPAD_RIGHT, MAPPER_DPAD_LEFT, MENU_STICK_CLICK] {
        selection.input(MAPPER_L, presets);
        selection.input(MAPPER_L | key, presets);
        selection.input(MAPPER_L, presets);
        assert!(selection.diagnostics_page());
        assert_eq!(selection.telemetry_scroll, scroll);
        assert!(selection.menu_action_cursor.is_none());
    }
    selection.input(MAPPER_L | MAPPER_DPAD_UP, presets);
    assert_eq!(selection.telemetry_scroll, 0);
}

#[test]
fn telemetry_requires_visible_action_confirmation_and_toggles_once_per_click() {
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    use kirby_assist_core::shared::native_input::*;
    let _guard = live_menu::save_test_guard();
    let profiles = FighterProfiles::default();
    let presets = &profiles.profile(FIXTURE_KIND).unwrap().menu_options;
    let mut selection = MenuSelection::new(presets);
    selection.set_training_category(MenuSelection::TELEMETRY_CATEGORY);
    let toggle = selection.command_labels().iter().position(|s| s == "Toggle TCP telemetry").unwrap();
    let sample = |selection: &mut MenuSelection, buttons| {
        live_menu::route_input(selection, presets, live_menu::MenuInput {
            buttons, physical: buttons, available: true, bindings_blocked: true, ..Default::default()
        });
    };
    let choose = |selection: &mut MenuSelection| {
        sample(selection, MAPPER_L);
        sample(selection, MAPPER_L | MENU_STICK_CLICK);
        sample(selection, MAPPER_L);
        for _ in 0..toggle {
            sample(selection, MAPPER_L | MAPPER_DPAD_RIGHT);
            sample(selection, MAPPER_L);
        }
        sample(selection, MAPPER_L | MENU_STICK_CLICK);
        sample(selection, MAPPER_L | MENU_STICK_CLICK);
    };
    assert!(!live_menu::transport::status().enabled);
    selection.menu_hidden = true;
    choose(&mut selection);
    sample(&mut selection, MAPPER_L);
    assert!(!live_menu::transport::status().enabled);
    sample(&mut selection, MAPPER_MINUS);
    sample(&mut selection, 0);
    assert!(!selection.menu_hidden);
    for enabled in [true, false] {
        choose(&mut selection);
        assert_eq!(selection.menu_action_cursor, Some(toggle));
        assert_ne!(live_menu::transport::status().enabled, enabled);
        sample(&mut selection, MAPPER_L);
        sample(&mut selection, MAPPER_L);
        assert_eq!(live_menu::transport::status().enabled, enabled);
        assert!(selection.menu_action_cursor.is_none());
        assert!(!selection.save_requested && !selection.tuning_save_requested);
    }
}

fn host_menu() -> live_menu::SettingsMenu {
    PROFILES.get_or_init(FighterProfiles::default);
    live_menu::SettingsMenu::default()
}

#[test]
fn scene_menu_opens_before_a_fighter_and_survives_match_exit_without_gameplay_scope() {
    let _save_guard = live_menu::save_test_guard();
    let mut menu = host_menu();
    let mut input = live_menu::MenuInput {
        available: true,
        bindings_blocked: true,
        mash_default: true,
        grab_default: true,
        tech_default: true,
        ..Default::default()
    };
    menu.input(input);
    assert!(menu.test_view_revision().is_some());
    input.buttons = kirby_assist_core::shared::native_input::MAPPER_MINUS;
    input.physical = input.buttons;
    menu.input(input);
    assert_ne!(menu.consumed & input.buttons, 0);
    assert!(!menu.ledge_held);
    input.fighter_kind = Some(FIXTURE_KIND);
    input.buttons = 0;
    input.physical = 0;
    menu.begin_match();
    menu.input(input);
    menu.end_match();
    assert!(!menu.manual_assist());
    assert!(!menu.combo_assist());
    input.fighter_kind = None;
    menu.input(input);
    assert!(menu.test_view_revision().is_some());
    input.buttons = kirby_assist_core::shared::native_input::MAPPER_MINUS;
    input.physical = input.buttons;
    menu.input(input);
    assert_ne!(menu.consumed & input.buttons, 0);
    assert!(!menu.ledge_held);
}

#[test]
fn stream_only_preserves_menu_navigation_and_does_not_consume_fighter_bindings() {
    use kirby_assist_core::shared::native_input::*;
    let _guard = live_menu::save_test_guard();
    let mut menu = host_menu();
    let sample = |menu: &mut live_menu::SettingsMenu, buttons| {
        menu.input(live_menu::MenuInput {
            available: true, gameplay: true, fighter_kind: Some(FIXTURE_KIND), buttons, physical: buttons,
            training: true, ..Default::default()
        });
    };
    for buttons in [0, MAPPER_MINUS, 0, MAPPER_L] { sample(&mut menu, buttons); }
    for _ in 0..5 {
        sample(&mut menu, MAPPER_L | MAPPER_ZR);
        sample(&mut menu, MAPPER_L);
    }
    sample(&mut menu, MAPPER_L | MAPPER_L3);
    assert!(menu.assistance_off() && menu.take_assistance_reset());
    sample(&mut menu, 0);
    sample(&mut menu, MAPPER_MINUS);
    sample(&mut menu, 0);
    for buttons in [MAPPER_X, MAPPER_Y, MAPPER_L, MAPPER_R3, MAPPER_DPAD_UP] {
        sample(&mut menu, buttons);
        assert_eq!(menu.consumed & buttons, 0);
        assert!(menu.preview_slot().is_none() && !menu.ledge_held);
        sample(&mut menu, 0);
    }
    for buttons in [MAPPER_MINUS, 0, MAPPER_L, MAPPER_L | MAPPER_L3] { sample(&mut menu, buttons); }
    assert!(!menu.assistance_off() && menu.take_assistance_reset());
}

#[test]
fn live_adapter_keeps_fighter_assists_available_across_all_menu_categories() {
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_L, MAPPER_MINUS, MAPPER_ZR};
    let _save_guard = live_menu::save_test_guard();
    let mut menu = host_menu();
    let sample = |menu: &mut live_menu::SettingsMenu, buttons| {
        menu.input(live_menu::MenuInput {
            available: true, gameplay: true, bindings_blocked: false, safety_jump: false,
            fighter_kind: Some(FIXTURE_KIND), buttons, physical: buttons,
            layout: kirby_assist_core::shared::native_input::ControlLayout::Default,
            base: AssistSettings::default(), mash_default: true, grab_default: true,
            tech_default: true, damage_defaults: [true, true], training: true,
        })
    };
    sample(&mut menu, 0);
    sample(&mut menu, MAPPER_MINUS);
    sample(&mut menu, 0);
    assert!(menu.manual_assist());
    assert!(menu.combo_assist());
    let posture = menu.posture_modes();
    let damage = menu.damage_sticks(FIXTURE_KIND, [false, false]);
    for _ in 0..8 {
        sample(&mut menu, MAPPER_L);
        assert!(!sample(&mut menu, MAPPER_L | MAPPER_ZR), "navigation must not cancel manual tools");
        assert_eq!(menu.gameplay_buttons() & MAPPER_ZR, 0, "page switch cannot signal shield");
        assert!(!menu.ledge_held);
        assert!(menu.auto_tech(false));
        assert!(menu.grab_dodge_enabled());
        assert_eq!(menu.posture_modes(), posture);
        assert_eq!(menu.damage_sticks(FIXTURE_KIND, [false, false]), damage);
        sample(&mut menu, 0);
        sample(&mut menu, MAPPER_ZR);
        assert_ne!(menu.gameplay_buttons() & MAPPER_ZR, 0, "manual shield still works");
        sample(&mut menu, 0);
        sample(&mut menu, MAPPER_A | MAPPER_B);
        assert_eq!(menu.consumed & (MAPPER_A | MAPPER_B), 0);
    }
}


#[test]
fn inherited_damage_defaults_invalidate_content_only_when_changed() {
    let _save_guard = live_menu::save_test_guard();
    let mut menu = host_menu();
    let mut input = live_menu::MenuInput {
        available: true,
        gameplay: true,
        fighter_kind: Some(FIXTURE_KIND),
        mash_default: true,
        grab_default: true,
        tech_default: true,
        training: true,
        ..Default::default()
    };
    menu.input(input);
    let initial = menu.test_view_revision();
    input.damage_defaults = [true, false];
    menu.input(input);
    let changed = menu.test_view_revision();
    assert_ne!(changed, initial, "changed inherited DI must refresh displayed content");
    menu.input(input);
    assert_eq!(menu.test_view_revision(), changed, "unchanged defaults must not rebuild every poll");
}

mod support;
use support::FIXTURE_KIND;

fn profiles() -> FighterProfiles {
    support::menu_profiles("First / recipe")
}

#[test]
fn appearance_widgets_follow_ordered_fields_and_narrow_width_range() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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
            PanelWidget::Meter { label: actual, value, fraction } => {
                assert!((0.0..=1.0).contains(fraction));
                assert_eq!(actual.to_str().unwrap(), label);
                assert!(!value.to_bytes().is_empty());
                if row == 3 { assert_eq!(value.to_bytes(), b"240 px"); }
            }
            _ => panic!("appearance row {row} must be a meter"),
        }
    }
    assert!(matches!(&snapshot.body_widgets[5], PanelWidget::Choice { .. }));
    for (row, expected) in [(12, "Restore defaults"), (13, "Undo appearance")] {
        match &snapshot.body_widgets[row] {
            PanelWidget::Action { label } => assert_eq!(label.to_str().unwrap(), expected),
            _ => panic!("appearance row {row} must be an action"),
        }
    }
}

#[test]
fn cached_options_match_controller_order_and_hide_the_blank_quick_template() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.input_with_editing(0, &profile.menu_options, true);
    menu.menu_hidden = false;
    menu.training_categories_active = false;
    menu.menu_action_cursor = None;
    menu.quick_menu = false;
    menu.row = MenuRow::Neutral;
    let command = |menu: &mut MenuSelection, label: &str| {
        let presets = &profile.menu_options;
        menu.input_with_editing(MAPPER_L, presets, true);
        menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, true);
        menu.input_with_editing(MAPPER_L, presets, true);
        let choose = |menu: &mut MenuSelection, index: usize| {
            for _ in 0..index {
                menu.input_with_editing(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT, presets, true);
                menu.input_with_editing(MAPPER_L, presets, true);
            }
            menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, true);
            menu.input_with_editing(MAPPER_L, presets, true);
        };
        let actions = menu.menu_actions();
        if let Some(index) = actions.iter().position(|action| *action == label) {
            choose(menu, index);
        } else {
            choose(menu, actions.iter().position(|action| *action == "Sequence").unwrap());
            let index = menu.command_labels().iter().position(|action| action == label).unwrap();
            choose(menu, index);
        }
    };
    command(&mut menu, "Edit sequence");
    command(&mut menu, "Rename sequence");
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
    assert!(!menu.managing());
    command(&mut menu, "Delete sequence");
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
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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
    let fragments = view::details(name, false);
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
fn every_page_has_aligned_rows_without_changing_selection() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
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

#[test]
fn disconnect_during_confirmation_cannot_save_settings() {
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    use kirby_assist_core::shared::native_input::*;
    let profiles = FighterProfiles::default();
    let presets = profiles.profile(FIXTURE_KIND).unwrap().menu_options;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.sync_menu_controllers(0, 0b11);
    for key in [0, MAPPER_L, MAPPER_L | MENU_STICK_CLICK, MAPPER_L, MAPPER_L | MENU_STICK_CLICK] {
        menu.input(key, &presets);
    }
    assert_eq!(menu.menu_action_cursor, Some(0));
    menu.sync_menu_controllers(0, 0);
    menu.input(MAPPER_L, &presets);
    assert!(menu.menu_action_cursor.is_none() && menu.dropdown_title().is_none());
    assert!(!menu.save_settings_requested && menu.player_request.is_none());
    assert!(!menu.menu_actions().contains(&"Controller"));
}

#[test]
fn losing_reader_during_a_click_does_not_confirm_save_instead() {
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    use kirby_assist_core::shared::native_input::*;
    let profiles = FighterProfiles::default();
    let presets = &profiles.profile(FIXTURE_KIND).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::TELEMETRY_CATEGORY);
    menu.input(MAPPER_L, presets);
    menu.menu_action_cursor = menu.menu_actions().iter().position(|s| *s == "Toggle TCP telemetry");
    assert!(menu.menu_action_cursor.is_some());
    menu.input(MAPPER_L | MENU_STICK_CLICK, presets);
    menu.sync_reader_controls(true, true);
    menu.input(MAPPER_L, presets);
    assert!(menu.menu_action_cursor.is_none());
    assert!(!menu.save_settings_requested && !menu.telemetry_toggle_requested);
    menu.sync_reader_controls(false, true);
    assert!(menu.menu_actions().contains(&"Toggle Live Editor"));
    assert!(!menu.menu_actions().contains(&"Toggle Assist sampling"));
}

#[test]
fn controller_picker_shows_only_connected_players_and_confirms_one_request() {
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    use kirby_assist_core::shared::native_input::*;
    let profiles = FighterProfiles::default();
    let presets = &profiles.profile(FIXTURE_KIND).unwrap().menu_options;
    let mut menu = MenuSelection::new(presets);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.menu_hidden = false;
    menu.connected_players = 0b1001;
    let click = |menu: &mut MenuSelection, key| {
        menu.input(MAPPER_L | key, presets);
        menu.input(MAPPER_L, presets);
    };
    menu.input(0, presets);
    menu.input(MAPPER_L, presets);
    click(&mut menu, MENU_STICK_CLICK);
    let index = menu.command_labels().iter().position(|s| s == "Switch pad").unwrap();
    for _ in 0..index { click(&mut menu, MAPPER_DPAD_RIGHT); }
    click(&mut menu, MENU_STICK_CLICK);
    assert_eq!(menu.command_labels(), ["P1 - active", "P4"]);
    click(&mut menu, MAPPER_DPAD_RIGHT);
    assert_eq!(menu.player_request, None);
    click(&mut menu, MENU_STICK_CLICK);
    assert_eq!(menu.player_request, Some(3));
    menu.input(0, presets);
    assert_eq!(menu.player_request, None);
}


#[test]
fn settings_and_connections_have_distinct_commands_and_stable_page_ids() {
    let mut menu = MenuSelection::default();
    menu.menu_hidden = false;
    menu.set_training_category(4);
    menu.sync_menu_controllers(0, 1);
    assert_eq!(menu.menu_actions(), ["Save settings"]);
    menu.sync_menu_controllers(0, 3);
    assert_eq!(menu.menu_actions(), ["Controller", "Save settings"]);
    menu.set_training_category(5);
    assert_eq!(menu.menu_actions(), ["Toggle Live Editor", "Toggle Assist sampling", "Toggle TCP telemetry"]);
    menu.sync_reader_controls(false, true);
    assert_eq!(menu.menu_actions(), ["Toggle Live Editor"]);
    menu.set_training_category(6);
    assert!(menu.menu_actions().is_empty());
    let rows = MenuSelection::ASSIST_ROWS;
    let split = rows.partition_point(|row| MenuSelection::tuning_toggle_index(*row).is_none());
    assert!(split > 0 && split < rows.len());
    assert!(rows[split..].iter().all(|row| MenuSelection::tuning_toggle_index(*row).is_some()));
}
