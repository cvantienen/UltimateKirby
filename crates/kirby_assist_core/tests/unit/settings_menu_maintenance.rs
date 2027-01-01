use super::*;
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::Catalog;

fn roll_and_reaction_presets() -> MenuPresets {
    fixture_presets("[fixture.roll.manual]\ndefault=true\nstart_delay=0\nactions=grab\n[fixture.auto_react.auto]\nstart_delay=0\nreaction=auto_roll:40:12\nactions=up_special:4\n")
}

fn configured_menu() -> (MenuPresets, MenuSelection) {
    let presets = roll_and_reaction_presets();
    let menu = MenuSelection::new(&presets);
    (presets, menu)
}

fn fixture_presets(source: &str) -> MenuPresets {
    let mut profiles = FighterProfiles::default();
    let name = profiles.all_profiles().next().unwrap().name;
    let catalog = Catalog::parse(&source.replace("[fixture.", &format!("[{name}."))).unwrap();
    profiles.add_sequence_choices(&catalog).unwrap();
    let presets = profiles.all_profiles().next().unwrap().menu_options;
    presets
}

fn command_open(menu: &MenuSelection) -> bool {
    menu.editor.as_ref().is_some_and(|editor| editor.command_active())
}

fn tap(menu: &mut MenuSelection, presets: &MenuPresets, button: u32) {
    let command_active = command_open(menu);
    let can_go_back = menu.recipe_editing || command_active || menu.managing() || menu.mode_rule_list;
    let action = match button {
        MENU_STICK_CLICK if menu.mode_rule_list => "Confirm focused item",
        MENU_STICK_CLICK if menu.recipe_editing => "Back",
        MENU_STICK_CLICK if menu.row.slot().is_some() => "Edit sequence",
        MENU_STICK_CLICK if matches!(
            menu.row, MenuRow::AutoReact | MenuRow::GrabDodge | MenuRow::OutOfShield
        ) => "Open rule list",
        MAPPER_B if can_go_back => "Back",
        MAPPER_B => "Manage recipe",
        MAPPER_A if menu.managing() => "Confirm selected item / erase character",
        MAPPER_A if command_active || menu.mode_rule_list => "Confirm focused item",
        MAPPER_Y if menu.managing() => "Save name",
        MAPPER_Y => "Save sequence",
        MAPPER_X if menu.managing() => "Insert character",
        MAPPER_X => "Test / stop sequence",
        _ => {
            menu.input(0, presets);
            menu.input(MAPPER_L | MENU_STICK_CLICK | button, presets);
            return;
        }
    };
    super::select_menu_action(menu, presets, action, true);
}

#[test]
fn first_saved_edit_survives_editor_release_reopen_and_next_session_in_every_manual_slot() {
    let profiles = FighterProfiles::default();
    for (slot, profile) in PresetSlot::MANUAL.into_iter().zip(profiles.all_profiles()) {
        let kind = profile.fighter_kind;
        let slot_name = slot.token();
        let source =
            format!("[{}.{slot_name}.first]\nstart_delay=2\nactions='shield:4,wait:2,grab'\n", profile.name);
        let presets = profile.menu_options;
        let mut menu = MenuSelection::new(&presets);
        menu.load_saved_recipes(&presets, &Catalog::parse_toml(&source).unwrap(), kind);
        let index = slot.templates();
        let key = (slot as usize, index);
        menu.choices[slot as usize] = index;
        let original = menu.choice(&presets, slot, index).unwrap().sequence;
        let mut editor = editor::RecipeEditor::default();
        editor.ensure(key, original);
        // Find and change Start delay through the actual editor field handler.
        let mut changed = None;
        for cursor in 0..100 {
            editor.cursor = cursor;
            editor.adjust(key, true);
            changed = editor.compiled(key).filter(|sequence| sequence.start_delay == 3);
            if changed.is_some() {
                break;
            }
            editor.discard(key);
            editor.ensure(key, original);
        }
        let saved = changed.expect("start-delay field");
        menu.editor = Some(Box::new(editor));
        assert!(menu.complete_recipe_save(&presets, slot, index, saved, None));
        menu.release_training_tools(&presets);
        assert!(menu.editor.is_none(), "saved editor retained for {slot:?}");
        assert_eq!(menu.choice(&presets, slot, index).unwrap().sequence, saved);
        let mut reopened = editor::RecipeEditor::default();
        reopened.ensure(key, menu.choice(&presets, slot, index).unwrap().sequence);
        assert_eq!(reopened.compiled(key), Some(saved));
        let text =
            crate::sequence_config::toml_format::persist::update(&source, kind, slot, "first", saved, false)
                .unwrap();
        let mut next = MenuSelection::new(&presets);
        next.load_saved_recipes(&presets, &Catalog::parse_toml(&text).unwrap(), kind);
        assert_eq!(next.recipe_snapshot(&presets, slot, index), Some(saved));
    }
}

#[test]
fn deleting_saved_recipe_discards_its_editor_without_disturbing_other_drafts() {
    let (presets, mut menu) = configured_menu();
    let slot = PresetSlot::Roll;
    let mut editor = editor::RecipeEditor::default();
    for index in [0, 1] {
        editor.ensure(
            (slot as usize, index),
            menu.choice(&presets, slot, index).unwrap().sequence,
        );
    }
    menu.editor = Some(Box::new(editor));
    let other = menu.recipe_snapshot(&presets, slot, 1);
    menu.complete_recipe_deletion(&presets, slot, 0);
    assert!(menu.choice(&presets, slot, 0).is_none());
    assert!(menu.recipe_snapshot(&presets, slot, 0).is_none());
    assert!(!menu.editor.as_ref().unwrap().has((slot as usize, 0)));
    assert_eq!(menu.recipe_snapshot(&presets, slot, 1), other);
}

#[test]
fn choice_cycling_keeps_selection_when_all_recipes_are_reaction_only() {
    let (presets, mut menu) = configured_menu();
    let slot = PresetSlot::AutoReact;
    let index = 0;
    menu.choices[slot as usize] = index;
    let source = menu.recipe_snapshot(&presets, slot, index).unwrap();
    assert!(source.reaction.active());
    assert!(menu.visible_choices(&presets, slot).is_empty());
    for forward in [true, false] {
        assert_eq!(menu.cycle_visible(&presets, slot, forward, false), index);
        assert_eq!(menu.cycle_visible(&presets, slot, forward, true), index);
    }
    assert_eq!(
        menu.recipe_snapshot(&presets, slot, index).unwrap().reaction,
        source.reaction
    );
}

#[test]
fn late_save_promotes_only_its_snapshot_and_preserves_newer_and_invalid_drafts() {
    let (presets, mut menu) = configured_menu();
    let slot = PresetSlot::Roll;
    let key = (slot as usize, 0);
    let mut saved = menu.choice(&presets, slot, 0).unwrap().sequence;
    saved.start_delay = 10;
    let mut newer = saved;
    newer.start_delay = 11;
    let mut editor = editor::RecipeEditor::default();
    editor.ensure(key, newer);
    menu.editor = Some(Box::new(editor));
    assert!(!menu.complete_recipe_save(&presets, slot, 0, saved, None));
    menu.release_training_tools(&presets);
    assert_eq!(menu.choice(&presets, slot, 0).unwrap().sequence, saved);
    assert_eq!(menu.recipe_snapshot(&presets, slot, 0), Some(newer));
    let invalid = crate::sequence_config::Sequence { len: 0, ..newer };
    let editor = menu.editor.as_mut().unwrap();
    editor.discard(key);
    editor.ensure(key, invalid);
    // Empty editor state is retained when it differs from the committed base.
    menu.release_training_tools(&presets);
    assert!(menu.editor.is_some());
    assert_eq!(menu.choice(&presets, slot, 0).unwrap().sequence, saved);
}

#[test]
fn leaving_training_restores_manual_choices_and_closes_assist_editor_tools() {
    let presets = roll_and_reaction_presets();
    for tools in [false, true] {
        let mut menu = MenuSelection::new(&presets);
        menu.y_fighter_kind = FighterProfiles::default().all_profiles().next().unwrap().fighter_kind;
        let original = menu.choices;
        menu.show_modes();
        tap(&mut menu, &presets, MENU_STICK_CLICK);
        assert!(menu.assist_rule_page());
        tap(&mut menu, &presets, MAPPER_A);
        assert!(menu.recipe_editing);
        assert_eq!(menu.row, MenuRow::AutoReactRecipe);
        for slot in PresetSlot::MANUAL {
            assert_eq!(menu.choices[slot as usize], original[slot as usize]);
        }
        if tools {
            let key = (
                PresetSlot::AutoReact as usize,
                menu.choices[PresetSlot::AutoReact as usize],
            );
            let editor = menu.editor.as_mut().unwrap();
            for cursor in 0..100 {
                editor.cursor = cursor;
                let _ = editor.open_step_tools(key);
                if editor.command_active() {
                    break;
                }
            }
            assert!(editor.command_active());
        }
        menu.preview_slot = Some(PresetSlot::AutoReact);
        menu.input_with_editing(0, &presets, false);
        assert_eq!(
            menu.choices, original,
            "temporary assist editing must not become a manual choice"
        );
        assert!(!menu.assist_rule_page());
        assert!(!menu.mode_rule_list);
        assert!(!menu.recipe_editing && !menu.tuning_page && !menu.managing());
        assert!(
            menu.editor.is_none(),
            "unchanged editor/tools should be released for gameplay"
        );
        assert!(menu.preview_slot.is_none());
        assert!(menu.cancel_pending);
        assert!(menu.quick_menu && !menu.menu_hidden);
        assert_eq!(menu.row, MenuRow::Neutral);
        let stamp = (menu.revision, menu.content_revision, menu.recipe_revision);
        menu.input_with_editing(0, &presets, false);
        assert!(!menu.cancel_pending);
        assert_eq!((menu.revision, menu.content_revision, menu.recipe_revision), stamp);
    }
}

#[test]
fn training_assist_sequence_lists_back_returns_to_the_same_modes_row() {
    let presets = roll_and_reaction_presets();
    for row in [MenuRow::OutOfShield, MenuRow::GrabDodge] {
        let mut menu = MenuSelection::new(&presets);
        menu.y_fighter_kind = FighterProfiles::default().all_profiles().next().unwrap().fighter_kind;
        menu.show_modes();
        menu.row = row;
        tap(&mut menu, &presets, MENU_STICK_CLICK);
        assert!(menu.mode_rule_list && !menu.tuning_page);
        tap(&mut menu, &presets, MAPPER_B);
        assert!(!menu.tuning_page && !menu.recipe_editing && !menu.mode_rule_list);
        assert!(menu.modes_menu);
        assert_eq!(menu.row, row);
    }
}

fn open_battle_menu(menu: &mut MenuSelection, presets: &MenuPresets) {
    for buttons in [0, MAPPER_MINUS, 0] {
        menu.input_with_editing(buttons, presets, false);
    }
}

fn viewport_rows(menu: &MenuSelection) -> impl Iterator<Item = MenuRow> + '_ {
    menu.display_rows().iter().copied().filter(move |row| menu.row_visible(*row))
}

fn registered_fighters(profiles: &FighterProfiles) -> impl Iterator<Item = (i32, &MenuPresets)> {
    (0..crate::fighters::fighter_kinds::PLAYABLE_KIND_COUNT).filter_map(move |kind| {
        profiles.profile(kind).map(|profile| (kind, &profile.menu_options))
    })
}

#[test]
fn battle_pages_cycle_all_visible_rows_without_opening_the_editor_or_requesting_saves() {
    let profiles = FighterProfiles::default();
    let mut checked = 0;
    for (kind, presets) in registered_fighters(&profiles) {
        checked += 1;
        let mut menu = MenuSelection::new(presets);
        menu.y_fighter_kind = kind;
        open_battle_menu(&mut menu, presets);
        for buttons_page in [false, true] {
            if buttons_page {
                menu.input_with_editing(0, presets, false);
                menu.set_training_category(1);
            }
            let visible: Vec<_> = viewport_rows(&menu).collect();
            assert!(!visible.is_empty());
            let mut visited = std::collections::BTreeSet::new();
            for _ in 0..visible.len() {
                assert!(visible.contains(&menu.row));
                visited.insert(menu.row as usize);
                menu.input_with_editing(0, presets, false);
                menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, presets, false);
            }
            assert_eq!(
                visited.len(),
                visible.len(),
                "kind {kind}, buttons={buttons_page}"
            );
            assert!(menu.editor.is_none() && menu.catalog.is_none());
            assert!(!menu.save_requested && !menu.delete_requested && !menu.tuning_save_requested);
        }
    }
    assert_eq!(checked, 90);
}

#[test]
fn all_fighter_pages_survive_match_reset_navigation_and_compact_presentation() {
    let profiles = FighterProfiles::default();
    for (kind, presets) in registered_fighters(&profiles) {
        let mut menu = MenuSelection::new(presets);
        menu.y_fighter_kind = kind;
        let navigate = |menu: &mut MenuSelection, button| {
            menu.input_with_permissions(MAPPER_L, presets, true, false);
            menu.input_with_permissions(MAPPER_L | button, presets, true, false);
        };
        for category in MenuSelection::PAGE_ORDER {
            menu.menu_hidden = false;
            menu.set_training_category(category);
            let original_choices = menu.choices;
            for _ in 0..32 {
                navigate(&mut menu, DPAD_DOWN);
                let panel = menu.recipe_panel(presets);
                assert_eq!(panel.body.len(), panel.rows.len(), "fighter {kind}, page {category}");
                assert!(panel.focus.is_none_or(|focus| focus < panel.body.len()));
            }
            navigate(&mut menu, MENU_STICK_CLICK);
            if menu.menu_actions().is_empty() {
                assert!(menu.menu_action_cursor.is_none());
            } else {
                navigate(&mut menu, DPAD_DOWN);
            }
            menu.input_with_permissions(MAPPER_L, presets, true, false);
            assert!(menu.menu_action_cursor.is_none());
            assert_eq!(menu.choices, original_choices);
            menu.begin_match();
            menu.input_with_permissions(0, presets, true, false);
            assert!(menu.menu_hidden && menu.preview_slot.is_none());
            assert!(!menu.save_requested && !menu.delete_requested && !menu.tuning_save_requested);
            menu.input_with_permissions(MAPPER_MINUS, presets, true, false);
            assert!(!menu.menu_hidden);
            assert!(menu.row_visible(menu.row));
        }
    }
}

#[test]
fn leaving_training_rule_list_does_not_allocate_an_editor_or_leave_hidden_rule_rows() {
    let (presets, mut menu) = configured_menu();
    menu.y_fighter_kind = FighterProfiles::default().all_profiles().next().unwrap().fighter_kind;
    menu.show_modes();
    tap(&mut menu, &presets, MENU_STICK_CLICK);
    assert!(menu.mode_rule_list);
    assert!(menu.editor.is_none());
    menu.input_with_editing(0, &presets, false);
    assert!(!menu.mode_rule_list && !menu.assist_rule_page());
    assert!(menu.editor.is_none());
    assert_eq!(menu.row, MenuRow::Neutral);
    let count = viewport_rows(&menu).count();
    assert_eq!(count, MenuSelection::TRAINING_LEDGE_ROWS.len());
}

// Exercise real controller routing rather than calling editor operations directly.
fn roll_editor() -> (MenuPresets, MenuSelection) {
    let (presets, mut menu) = configured_menu();
    menu.show();
    menu.row = MenuRow::Roll;
    tap(&mut menu, &presets, MENU_STICK_CLICK);
    assert!(menu.recipe_editing && !menu.quick_menu);
    (presets, menu)
}

fn open_step_tools(menu: &mut MenuSelection, presets: &MenuPresets) {
    if !command_open(menu) {
        super::select_menu_action(menu, presets, "Step tools", true);
    }
    assert!(menu.editor.as_ref().unwrap().command_active());
}

fn select_step_tool(menu: &mut MenuSelection, presets: &MenuPresets, label: &str) {
    open_step_tools(menu, presets);
    let item = menu
        .recipe_panel(presets)
        .body
        .iter()
        .position(|row| row.trim_start_matches(['>', ' ']) == label)
        .unwrap();
    confirm_item(menu, presets, item);
}

fn choose_manager_item(menu: &mut MenuSelection, presets: &MenuPresets, index: usize) {
    open_recipe_manager(menu, presets);
    confirm_item(menu, presets, index);
}

fn confirm_item(menu: &mut MenuSelection, presets: &MenuPresets, index: usize) {
    for _ in 0..index {
        tap(menu, presets, DPAD_DOWN);
    }
    tap(menu, presets, MAPPER_A);
}

fn open_recipe_manager(menu: &mut MenuSelection, presets: &MenuPresets) {
    if command_open(menu) {
        tap(menu, presets, MAPPER_B);
    }
    super::select_menu_action(menu, presets, "Manage recipe", true);
    assert!(menu.managing());
}

#[test]
fn editor_controller_back_done_save_preview_and_manager_are_consistent() {
    let (presets, mut menu) = roll_editor();
    tap(&mut menu, &presets, DPAD_DOWN);
    super::select_menu_action(&mut menu, &presets, "Confirm focused item", true);
    assert!(menu.editor.as_ref().unwrap().command_active());
    tap(&mut menu, &presets, MAPPER_B);
    assert!(!menu.editor.as_ref().unwrap().command_active());
    tap(&mut menu, &presets, MENU_STICK_CLICK); // Return to the page.
    assert!(menu.quick_menu && !menu.recipe_editing);
    assert!(!menu.editor.as_ref().unwrap().command_active());
    tap(&mut menu, &presets, MENU_STICK_CLICK);
    open_step_tools(&mut menu, &presets);
    tap(&mut menu, &presets, MAPPER_Y);
    assert!(menu.save_requested && menu.recipe_editing);
    assert!(menu.editor.as_ref().unwrap().command_active(), "saving preserves the current tools screen");
    menu.save_requested = false;
    open_step_tools(&mut menu, &presets);
    tap(&mut menu, &presets, MAPPER_X);
    assert!(menu.preview_slot.is_some());
    assert!(menu.editor.as_ref().unwrap().command_active(), "testing preserves tools focus");
    open_recipe_manager(&mut menu, &presets);
    tap(&mut menu, &presets, MAPPER_B);
    assert!(!menu.managing() && menu.recipe_editing);
    tap(&mut menu, &presets, MAPPER_B);
    assert!(menu.quick_menu && !menu.recipe_editing);
}

#[test]
fn undo_after_save_previews_the_restored_draft_and_keeps_the_saved_version() {
    let (presets, mut menu) = roll_editor();
    let slot = PresetSlot::Roll;
    let index = menu.choices[slot as usize];
    let original = menu.recipe_snapshot(&presets, slot, index).unwrap();
    tap(&mut menu, &presets, DPAD_RIGHT);
    let saved = menu.recipe_snapshot(&presets, slot, index).unwrap();
    assert_eq!(saved.start_delay, original.start_delay + 1);
    tap(&mut menu, &presets, MAPPER_Y);
    assert!(std::mem::take(&mut menu.save_requested));
    assert!(menu.complete_recipe_save(&presets, slot, index, saved, None));
    assert!(!menu.recipe_modified(slot));

    select_step_tool(&mut menu, &presets, "Undo last edit");
    assert!(menu.recipe_modified(slot));
    assert_eq!(menu.choice(&presets, slot, index).unwrap().sequence, saved);

    tap(&mut menu, &presets, MAPPER_X);
    assert_eq!(menu.preview_slot, Some(slot));
    assert_eq!(
        menu.settings(&presets, AssistSettings::default()).sequence_overrides[slot as usize],
        Some(original)
    );
    menu.end_playback(Some((2, "complete")));
    assert_eq!(menu.test_result, Some((slot, index, 2, "complete")));
    menu.preview_slot = Some(PresetSlot::X);
    menu.end_playback(Some((1, "stopped")));
    assert_eq!(menu.test_result, Some((slot, index, 2, "complete")));
}

#[test]
fn step_tools_copy_paste_and_undo_through_the_action_menu() {
    let (presets, mut menu) = roll_editor();
    let slot = PresetSlot::Roll;
    let index = menu.choices[slot as usize];
    let original = menu.recipe_snapshot(&presets, slot, index).unwrap();
    select_step_tool(&mut menu, &presets, "Copy step");
    select_step_tool(&mut menu, &presets, "Paste step after");
    let pasted = menu.recipe_snapshot(&presets, slot, index).unwrap();
    assert_eq!(pasted.actions(), &[original.actions()[0]; 2]);
    select_step_tool(&mut menu, &presets, "Undo last edit");
    assert_eq!(menu.recipe_snapshot(&presets, slot, index), Some(original));
}

#[test]
fn tools_recipe_options_support_rename_duplicate_add_and_delete_through_controller_input() {
    let (presets, mut menu) = roll_editor();
    let slot = menu.row.slot().unwrap();
    let original_index = menu.choices[slot as usize];
    let original = menu.choice(&presets, slot, original_index).unwrap().sequence;
    choose_manager_item(&mut menu, &presets, 0); // rename
    tap(&mut menu, &presets, DPAD_DOWN);
    tap(&mut menu, &presets, MAPPER_Y);
    assert!(menu.name_override(slot, original_index).is_some());
    assert!(!menu.save_requested);
    choose_manager_item(&mut menu, &presets, 2);
    let duplicate = menu.choices[slot as usize];
    assert_ne!(original_index, duplicate);
    assert_eq!(menu.recipe_snapshot(&presets, slot, duplicate), Some(original));
    choose_manager_item(&mut menu, &presets, 3);
    tap(&mut menu, &presets, MAPPER_A);
    assert!(!menu.delete_requested, "an unsaved copy has no file entry to delete");
    assert!(menu.choice(&presets, slot, duplicate).is_none());
    assert_eq!(menu.recipe_snapshot(&presets, slot, original_index), Some(original));
    tap(&mut menu, &presets, MENU_STICK_CLICK); // edit currently selected recipe again
    assert!(menu.recipe_editing);
    choose_manager_item(&mut menu, &presets, 1);
    let blank = menu.choices[slot as usize];
    assert_ne!(blank, original_index);
    assert!(menu.choice(&presets, slot, blank).unwrap().allow_new);
    assert!(menu
        .recipe_snapshot(&presets, slot, blank)
        .unwrap()
        .actions()
        .iter()
        .all(|action| *action == crate::sequence_config::Action::Empty));
}

#[test]
fn add_blank_from_b_reverse_does_not_duplicate_the_template() {
    let (presets, mut menu) = configured_menu();
    menu.show();
    menu.row = MenuRow::XSequence;
    menu.button_menu = true;
    let slot = PresetSlot::X;
    let original = presets.list(slot).options.len() + PresetSlot::B_REVERSE_OFFSET;
    menu.choices[slot as usize] = original;
    tap(&mut menu, &presets, MENU_STICK_CLICK);
    choose_manager_item(&mut menu, &presets, 1);
    let added = menu.choices[slot as usize];
    assert_ne!(added, original);
    assert!(menu.choice(&presets, slot, added).unwrap().allow_new);
    assert!(menu.recipe_snapshot(&presets, slot, added).unwrap().actions().is_empty());
    assert!(menu.recipe_input_error(&presets).is_some());
    assert!(!menu.recipe_snapshot(&presets, slot, original).unwrap().actions().is_empty());
}

#[test]
fn incomplete_editor_rule_cannot_save_or_test_and_only_suspends_its_own_reaction() {
    use crate::assistance::reaction_rules::Trigger;
    use crate::sequence_config::{Action, Sequence};
    let presets = fixture_presets("[fixture.auto_react.first]\nreaction=auto_roll:40:12\nstart_delay=0\nactions=up_special:4\n[fixture.auto_react.second]\nreaction=auto_spot_dodge:35:12\nstart_delay=0\nactions=up_special:4\n");
    let mut menu = MenuSelection::new(&presets);
    menu.show_modes();
    menu.open_mode_list(MenuRow::AutoReact);
    tap(&mut menu, &presets, MAPPER_A);
    assert_eq!(menu.row, MenuRow::AutoReactRecipe);
    let key = (PresetSlot::AutoReact as usize, 0);
    let source = menu.recipe_snapshot(&presets, PresetSlot::AutoReact, 0).unwrap();
    assert_eq!(source.reaction.trigger, Trigger::AutoRoll);
    let mut invalid = Sequence { len: 1, ..source };
    invalid.actions[0] = Action::IfFacingOpponent { away: false };
    let editor = menu.editor.as_mut().unwrap();
    editor.discard(key);
    editor.ensure(key, invalid);
    let rules = menu.resolve_reactions(&presets).unwrap();
    assert!(rules.simple_sequence(0).is_none());
    assert!(rules.simple_sequence(1).is_some());
    open_step_tools(&mut menu, &presets);
    tap(&mut menu, &presets, MAPPER_Y);
    assert!(!menu.save_requested);
    assert!(menu.save_status.as_ref().unwrap().starts_with("Cannot save:"));
    open_step_tools(&mut menu, &presets);
    tap(&mut menu, &presets, MAPPER_X);
    assert!(menu.preview_slot.is_none());
    assert!(menu.save_status.as_ref().unwrap().starts_with("Cannot test:"));
    assert_eq!(menu.editor.as_ref().unwrap().compiled(key), Some(invalid));

    // Invalid rules cannot leak into a preview override.
    menu.preview_slot = Some(PresetSlot::AutoReact);
    let settings = menu.settings(&presets, AssistSettings::default());
    assert!(settings.sequence_overrides[PresetSlot::AutoReact as usize].is_none());
    menu.preview_slot = None;
    menu.show_quick();
    assert!(!menu.display_rows().contains(&MenuRow::AutoReactRecipe));
}

#[test]
fn editor_test_rejects_builtins_and_missing_recipes_without_reserving_input() {
    let presets = roll_and_reaction_presets();
    for (row, index) in [(MenuRow::XSequence, 0), (MenuRow::Roll, usize::MAX)] {
        let mut menu = MenuSelection::new(&presets);
        menu.show();
        menu.row = row;
        menu.choices[row.slot().unwrap() as usize] = index;
        tap(&mut menu, &presets, MAPPER_X);
        assert!(menu.preview_slot.is_none());
        assert!(!menu.cancel_pending);
        assert!(menu.save_status.as_deref().unwrap().starts_with("Cannot test:"));
    }
}

#[test]
fn revision_notifications_wrap_without_cancelling_playback_or_invalidating_recipes() {
    let mut menu = MenuSelection::new(&MenuPresets::EMPTY);
    menu.revision = u64::MAX;
    menu.content_revision = u64::MAX;
    menu.recipe_revision = u64::MAX;
    menu.preview_slot = Some(PresetSlot::Neutral);
    menu.held_binding = Some(PresetSlot::Neutral);
    menu.menu_preview_active = true;
    menu.test_result = Some((PresetSlot::Neutral, 0, 1, "Finished"));
    let result = menu.test_result;

    menu.view_changed();
    assert_eq!((menu.revision, menu.content_revision, menu.recipe_revision), (0, u64::MAX, u64::MAX));
    menu.revision = u64::MAX;
    menu.content_changed();
    assert_eq!((menu.revision, menu.content_revision, menu.recipe_revision), (0, 0, u64::MAX));
    assert_eq!(menu.preview_slot, Some(PresetSlot::Neutral));
    assert_eq!(menu.held_binding, Some(PresetSlot::Neutral));
    assert!(menu.menu_preview_active);
    assert!(!menu.cancel_pending);
    assert_eq!(menu.test_result, result);

    menu.changed();
    assert_eq!((menu.revision, menu.content_revision, menu.recipe_revision), (1, 1, u64::MAX));
    assert!(menu.preview_slot.is_none() && menu.held_binding.is_none());
    assert!(!menu.menu_preview_active);
    assert!(menu.cancel_pending);
    assert_eq!(menu.test_result, result);

    menu.bump_recipes();
    assert_eq!((menu.revision, menu.content_revision, menu.recipe_revision), (1, 1, 0));
    assert!(menu.test_result.is_none());
}

#[test]
fn editor_idle_and_ignored_diagonals_do_not_rebuild_text_or_change_recipes() {
    let (presets, mut menu) = roll_editor();
    open_step_tools(&mut menu, &presets);
    menu.input(0, &presets);
    let revision = (menu.revision, menu.content_revision, menu.recipe_revision);
    for _ in 0..120 {
        menu.input(0, &presets);
    }
    menu.input(DPAD_UP | DPAD_RIGHT, &presets);
    assert_eq!(
        (menu.revision, menu.content_revision, menu.recipe_revision),
        revision
    );
}

#[test]
fn menu_held_row_scroll_reuses_content_and_never_allocates_an_editor() {
    let (presets, mut menu) = configured_menu();
    open_battle_menu(&mut menu, &presets);
    menu.input_with_editing(0, &presets, false);
    menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &presets, false);
    let first = menu.row;
    let content = menu.content_revision;
    for _ in 0..24 {
        menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &presets, false);
    }
    assert_ne!(menu.row, first);
    assert_eq!(menu.content_revision, content);
    assert!(menu.editor.is_none());
    menu.input_with_editing(0, &presets, false);
    menu.row = MenuRow::Neutral;
    menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &presets, false);
    let choices = menu.choices;
    for _ in 0..120 {
        menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &presets, false);
    }
    assert_eq!(menu.choices, choices);
    menu.input_with_editing(0, &presets, false);
    assert_eq!(
        menu.input_with_editing(MAPPER_A | MAPPER_B, &presets, false) & (MAPPER_A | MAPPER_B),
        0
    );
    assert!(menu.editor.is_none() && !menu.managing() && !menu.save_requested);
}

#[test]
fn training_shoulders_change_pages_without_changing_recipes() {
    let (presets, mut menu) = configured_menu();
    menu.show();
    let choices = menu.choices;
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MAPPER_ZR, &presets);
    assert!(menu.button_menu);
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | MAPPER_ZL, &presets);
    assert_eq!(menu.current_page(), 0);
    assert_eq!(menu.choices, choices);
    assert!(menu.editor.is_none());
}

#[test]
fn generic_template_is_named_selectable_undoable_and_never_changes_its_source() {
    let catalog = Catalog::parse("[template.short_shield]\nname=Quick shield\nstart_delay=2\nactions=input:zr:0:0:4\n[kirby.neutral.current]\nname=Keep my name\nstart_delay=7\nactions=jab:3\n").unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let presets = profiles.profile(6).unwrap().menu_options;
    assert_eq!(
        presets.templates.as_ptr(),
        profiles.profile(5).unwrap().menu_options.templates.as_ptr()
    );
    assert_eq!(
        presets.list(PresetSlot::Neutral).options.len(),
        1,
        "templates are never executable options"
    );
    let mut menu = MenuSelection::new(&presets);
    menu.show();
    menu.row = MenuRow::Neutral;
    tap(&mut menu, &presets, MENU_STICK_CLICK);
    let original = menu.recipe_snapshot(&presets, PresetSlot::Neutral, 0).unwrap();
    select_step_tool(&mut menu, &presets, "Use sequence or template");
    tap(&mut menu, &presets, DPAD_LEFT);
    let panel = menu.recipe_panel(&presets);
    assert!(panel.header.iter().any(|line| line.contains("Generic templates")));
    assert!(panel.body.iter().any(|line| line.contains("Quick shield")));
    tap(&mut menu, &presets, MAPPER_A);
    let copied = menu.recipe_snapshot(&presets, PresetSlot::Neutral, 0).unwrap();
    assert_eq!(copied, catalog.templates[0].sequence);
    assert_eq!(
        menu.choice(&presets, PresetSlot::Neutral, 0).unwrap().name,
        "Keep my name"
    );
    assert_eq!(presets.templates[0].sequence, catalog.templates[0].sequence);
    select_step_tool(&mut menu, &presets, "Undo last edit");
    assert_eq!(
        menu.recipe_snapshot(&presets, PresetSlot::Neutral, 0),
        Some(original)
    );
}
