use super::*;
use crate::settings_menu::tests::FIXTURE_NAME;
const AUTO: (usize, usize) = (crate::fighters::fighter_profiles::presets::PresetSlot::AutoReact as usize, 0);
const SRC: (usize, usize) = (5, 0);
const DST: (usize, usize) = (0, 0);
fn recipe(a: &str) -> Sequence {
    crate::sequence_config::Catalog::parse(&format!(
        "[{FIXTURE_NAME}.attack.test]\nstart_delay=0\nactions={a}\n"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
fn tap(e: &mut RecipeEditor, key: (usize, usize), b: u32) -> Option<(bool, bool)> {
    e.command_input(key, 0, 0);
    e.command_input(key, b, b)
}
#[test]
fn confirm_on_a_held_arrow_toggles_the_selected_button_without_moving_the_cursor() {
    let mut e = RecipeEditor::default();
    e.ensure(DST, recipe("input:a:0:0:4"));
    e.focus_field(DST, Field::Buttons(0));
    tap(&mut e, DST, MAPPER_A);
    tap(&mut e, DST, DPAD_DOWN);
    let Some(Modal::Buttons { item, .. }) = e.modal else {
        panic!()
    };
    let expected =
        input_buttons(e.recipes[&DST].sequence.actions[0]).unwrap() ^ INPUT_BUTTONS[item].0;
    assert_eq!(
        e.command_input(DST, DPAD_DOWN | MAPPER_A, MAPPER_A),
        Some((true, true))
    );
    assert!(matches!(e.modal,Some(Modal::Buttons{item:i,..})if i==item));
    assert_eq!(
        input_buttons(e.recipes[&DST].sequence.actions[0]),
        Some(expected)
    );
}
#[test]
fn step_clipboard_preserves_imported_axes_references_duration_and_delay_across_recipes() {
    let source = recipe("wait:7,controller_input:a+b:0.4:-0.2:-0.6:0.8:17:opponent:facing");
    let dest = recipe("controller_input:r:0:0:0:0:4:screen:screen");
    let mut e = RecipeEditor::default();
    e.ensure(SRC, source);
    assert!(e.copy_step(SRC, 0));
    e.ensure(DST, dest);
    assert!(e.step_clipboard.is_some());
    assert!(e.paste_step(DST, 0, true));
    let compiled = e.compiled(DST).unwrap();
    assert_eq!(&compiled.actions()[1..], source.actions());
    assert_eq!(compiled.actions()[0], dest.actions()[0]);
    assert_eq!(e.compiled(SRC), Some(source));
    assert!(e.undo_edit(DST));
    assert_eq!(e.compiled(DST), Some(dest));
}
#[test]
fn paste_limits_and_empty_clipboard_cannot_overwrite_or_lose_the_existing_recipe() {
    let mut e = RecipeEditor::default();
    let mut full = recipe("input:a:0:0:1");
    full.len = MAX_ACTIONS as u8;
    let action = full.actions[0];
    full.actions.fill(action);
    e.ensure(DST, full);
    assert!(!e.paste_step(DST, 0, true));
    assert_eq!(e.compiled(DST), Some(full));
    assert!(e.copy_step(DST, 0));
    assert!(!e.paste_step(DST, 0, false));
    assert_eq!(e.compiled(DST), Some(full));
    let mut expanded = recipe("input:a:0:0:1");
    expanded.len = (MAX_ACTIONS - 1) as u8;
    let action = expanded.actions[0];
    expanded.actions[..MAX_ACTIONS - 1].fill(action);
    e.ensure((1, 0), expanded);
    e.step_clipboard = Some(vec![(
        Action::Input {
            buttons: MAPPER_B,
            stick: [0.; 2],
            frames: 1,
            relative: false,
        },
        1,
    )]);
    assert!(
        !e.paste_step((1, 0), 0, false),
        "pasted delay counts toward expanded step limit"
    );
    assert_eq!(e.compiled((1, 0)), Some(expanded));
}
#[test]
fn back_from_copy_returns_to_step_tools_and_then_the_editor() {
    let mut e = RecipeEditor::default();
    e.ensure(DST, recipe("input:a:0:0:4"));
    e.open_step_tools(DST).unwrap();
    for _ in 0..Tool::CopyRecipe as usize {
        tap(&mut e, DST, DPAD_DOWN);
    }
    tap(&mut e, DST, MAPPER_A);
    assert!(matches!(e.modal, Some(Modal::Copy { .. })));
    tap(&mut e, DST, MAPPER_B);
    assert!(matches!(e.modal, Some(Modal::Tools { item, .. }) if Tool::ALL[item] == Tool::CopyRecipe));
    tap(&mut e, DST, MAPPER_B);
    assert!(!e.command_active());
}
/// Copies the category navigation skips empty groups in both directions.
#[test]
fn copy_category_navigation_skips_empty_groups_in_both_directions() {
    let mut e = RecipeEditor::default();
    e.ensure(DST, recipe("input:a:0:0:4"));
    e.modal = Some(Modal::Copy { group: 0, item: 0 });
    e.set_copy_sources(vec![
        CopySource {
            slot: super::super::super::PresetSlot::Roll,
            index: 0,
            name: "Roll".into(),
        },
        CopySource {
            slot: super::super::super::PresetSlot::Y,
            index: 0,
            name: "Y".into(),
        },
    ]);
    assert!(matches!(e.modal, Some(Modal::Copy { group: 2, .. })));
    tap(&mut e, DST, DPAD_RIGHT);
    assert!(matches!(e.modal, Some(Modal::Copy { group: 6, .. })));
    tap(&mut e, DST, DPAD_RIGHT);
    assert!(matches!(e.modal, Some(Modal::Copy { group: 2, .. })));
    tap(&mut e, DST, DPAD_LEFT);
    assert!(matches!(e.modal, Some(Modal::Copy { group: 6, .. })));
}
#[test]
fn identical_template_is_a_clean_noop_and_incompatible_copy_keeps_the_destination() {
    let original = recipe("input:a:0:0:4");
    let mut e = RecipeEditor::default();
    e.ensure(DST, original);
    e.ensure(SRC, original);
    e.modal = Some(Modal::Copy { group: 5, item: 0 });
    assert!(!e.apply_template(DST, SRC, original));
    assert!(!e.edited(DST));
    assert!(e.undo.is_empty());
    assert!(e.modal.is_none());
    let mut response = original;
    response.reaction = crate::assistance::reaction_rules::Rule::parse("auto_roll:30:12").unwrap();
    e.ensure(AUTO, response);
    let ledge = recipe("run_to_ledge:12:1");
    e.ensure((3, 0), ledge);
    assert!(!e.apply_template(AUTO, (3, 0), ledge));
    assert_eq!(e.compiled(AUTO), Some(response));
    assert!(e.copy_step((3, 0), 0));
    assert!(!e.paste_step(AUTO, 0, true));
}
#[test]
fn onstage_direct_kind_cycle_skips_ledge_presets() {
    let mut source = recipe("face:opponent,walk:inward:4:50%");
    source.reaction = crate::assistance::reaction_rules::Rule::parse("auto_roll:30:12").unwrap();
    let mut e = RecipeEditor::default();
    e.ensure(AUTO, source);
    e.focus_field(AUTO, Field::Kind(0));
    let count = PRESETS.len() + e.recipes[&AUTO].imported.len();
    for forward in [true, false] {
        for _ in 0..count {
            assert!(e.adjust(AUTO, forward));
            assert!(!e.recipes[&AUTO].sequence.actions[0].needs_ledge());
        }
    }
    assert_eq!(e.recipes[&AUTO].sequence.actions[1], source.actions()[1]);
}

#[test]
fn onstage_picker_and_direction_adjustment_only_offer_actions_that_can_execute_there() {
    let mut source = recipe("face:opponent");
    source.reaction = crate::assistance::reaction_rules::Rule::parse("auto_roll:30:12").unwrap();
    let mut e = RecipeEditor::default();
    e.ensure(AUTO, source);
    for group in 0..8 {
        for kind in candidates(&e.recipes[&AUTO], group) {
            assert!(!PRESETS[kind].1.needs_ledge());
        }
    }
    e.focus_field(AUTO, Field::Direction(0));
    for _ in 0..16 {
        assert!(e.adjust(AUTO, true));
        assert!(!e.compiled(AUTO).unwrap().actions()[0].needs_ledge());
    }
}

#[test]
fn deleting_a_step_requires_confirmation_and_can_be_cancelled() {
    let mut e = RecipeEditor::default();
    e.ensure(DST, recipe("a:4,b:4"));
    e.focus_field(DST, Field::Kind(0));
    let original = e.compiled(DST).unwrap();
    assert_eq!(e.apply_tool(DST, "Delete step"), Some(false));
    assert_eq!(e.compiled(DST), Some(original));
    e.command_input(DST, MAPPER_B, MAPPER_B);
    assert_eq!(e.compiled(DST), Some(original));
    e.apply_tool(DST, "Delete step");
    e.command_input(DST, MAPPER_A, MAPPER_A);
    assert_eq!(e.compiled(DST).unwrap().len, 1);
    assert!(e.undo_edit(DST));
    assert_eq!(e.compiled(DST), Some(original));
}

#[test]
fn bounded_undo_restores_multiple_edits_and_compact_steps_skip_fields() {
    let mut e = RecipeEditor::default();
    e.ensure(DST, recipe("a:4,b:4"));
    let original = e.compiled(DST).unwrap();
    e.cursor = 0;
    for _ in 0..20 { assert!(e.adjust(DST, true)); }
    assert_eq!(e.undo.len(), 16);
    for _ in 0..16 { assert!(e.undo_edit(DST)); }
    assert_eq!(e.compiled(DST).unwrap().start_delay, original.start_delay + 4);
    assert!(!e.undo_edit(DST));
    e.focus_steps(DST);
    assert!(e.fields_panel(DST, true).rows.iter().all(|r| matches!(r.field, Some(crate::settings_menu::PanelField::Recipe(Field::Kind(_))))));
    e.navigate(DST, true);
    assert_eq!(e.focused_field(DST), Some(Field::Kind(1)));
    e.focus_settings(DST);
    assert!(field_slot(e.focused_field(DST).unwrap()).is_none());
    let settings = e.fields_panel(DST, true);
    assert!(settings.rows.iter().all(|row| matches!(
        row.field,
        Some(crate::settings_menu::PanelField::Recipe(field)) if field_slot(field).is_none()
    )));
    assert!(settings.body.iter().any(|line| line.contains("Start delay")));
    assert!(settings.body.iter().any(|line| line.contains("Sequence timeout")));
    assert!(settings.focus.is_some());
}

#[test]
fn range_paste_is_one_undoable_edit_and_new_edits_invalidate_redo() {
    let mut e = RecipeEditor::default();
    let source = recipe("wait:7,input:a:0:0:2,input:b:0:1:3");
    let dest = recipe("input:r:0:0:1");
    e.ensure(SRC, source);
    assert!(!e.edit_actions(SRC, false, false).contains(&"Duplicate step"));
    assert_eq!(e.apply_tool(SRC, "Duplicate step"), None);
    assert_eq!(e.compiled(SRC), Some(source));
    e.copy_range(SRC, 1);
    e.copy_range(SRC, 0);
    e.ensure(DST, dest);
    assert!(e.paste_step(DST, 0, true));
    let pasted = e.compiled(DST).unwrap();
    assert_eq!(&pasted.actions()[1..], source.actions());
    assert!(e.undo_edit(DST));
    assert_eq!(e.compiled(DST), Some(dest));
    assert_eq!(e.apply_tool(DST, "Redo"), Some(true));
    assert_eq!(e.compiled(DST), Some(pasted));
    assert!(e.undo_edit(DST));
    assert!(e.paste_step(DST, 0, false));
    assert!(!e.edit_actions(DST, false, false).contains(&"Redo"));
}

#[test]
fn step_navigation_availability_matches_bounded_commands() {
    let mut e = RecipeEditor::default();
    e.ensure(DST, recipe("a:4,b:4"));
    let navigation = |editor: &RecipeEditor| {
        let actions = editor.edit_actions(DST, false, false);
        ["Sequence settings", "Previous step", "Next step"].map(|action| actions.contains(&action))
    };
    assert_eq!(navigation(&e), [false, true, true]);
    e.jump_step(DST, true).unwrap();
    assert_eq!(navigation(&e), [true, false, true]);
    e.jump_step(DST, false).unwrap();
    assert_eq!(e.focused_field(DST), Some(Field::Kind(0)));
    let last = usize::from(e.recipes[&DST].sequence.len) - 1;
    e.focus_slot(DST, last);
    assert_eq!(navigation(&e), [true, true, false]);
    e.focus_settings(DST);
    assert_eq!(navigation(&e), [false, true, true]);
}

#[test]
fn append_preserves_trailing_waits_and_only_commits_on_confirmation() {
    let mut editor = RecipeEditor::default();
    let original = recipe("a:2,b:3,a:4,b:5,a:6,wait:7");
    editor.ensure(DST, original);
    assert_eq!(editor.apply_tool(DST, "Add step"), Some(false));
    assert!(matches!(editor.modal, Some(Modal::Picker { slot: 6, .. })));
    tap(&mut editor, DST, MAPPER_B);
    assert!(!editor.edited(DST));
    assert_eq!(editor.compiled(DST), Some(original));
    editor.apply_tool(DST, "Add step");
    assert_eq!(tap(&mut editor, DST, MAPPER_A), Some((true, true)));
    let updated = editor.compiled(DST).unwrap();
    assert_eq!(&updated.actions()[..6], original.actions());
    assert_eq!(updated.len, 7);
    assert_eq!(editor.selected_slot(DST), Some(6));
    assert!(editor.undo_edit(DST));
    assert_eq!(editor.compiled(DST), Some(original));
    assert_eq!(editor.apply_tool(DST, "Redo"), Some(true));
    assert_eq!(editor.compiled(DST), Some(updated));
}

#[test]
fn append_respects_expanded_capacity_even_when_editor_slots_remain() {
    let mut editor = RecipeEditor::default();
    let full = recipe(&["wait:1,a:1"; MAX_ACTIONS / 2].join(","));
    editor.ensure(DST, full);
    assert!(!editor.edit_actions(DST, false, false).contains(&"Add step"));
    assert_eq!(editor.apply_tool(DST, "Add step"), None);
    assert!(!editor.command_active());
    assert_eq!(editor.compiled(DST), Some(full));
}

#[test]
fn favorites_and_recents_are_picker_filters_not_draft_edits() {
    let mut e = RecipeEditor::default();
    let s = recipe("input:a:0:0:1");
    e.ensure(DST, s);
    e.open_picker(DST, 0);
    // Imported inputs use recipe-local indices, so they cannot be favorites.
    assert_eq!(e.favorite_command(DST), None);
    e.open(Modal::Picker { slot: 0, group: 0, item: 0 });
    e.toggle_favorite(DST);
    assert_eq!(e.picker_items(&e.recipes[&DST], FAVORITES).len(), 1);
    assert_eq!(e.favorite_command(DST), Some("Remove favorite"));
    assert!(!e.edited(DST));
    e.toggle_favorite(DST);
    assert!(e.favorites.is_empty());
    e.apply_kind(DST, 0, 1);
    assert_eq!(e.picker_items(&e.recipes[&DST], RECENT), vec![1]);
}
