use super::*;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::sequence_config::Catalog;

const KEY: (usize, usize) = (PresetSlot::X as usize, 0);

fn sequence(source: &str) -> Sequence {
    Catalog::parse(source).unwrap().entries()[0].sequence
}

fn editor_with(source: &str) -> RecipeEditor {
    let mut editor = RecipeEditor::default();
    editor.ensure(KEY, sequence(source));
    editor
}

fn editor() -> RecipeEditor {
    editor_with("[kirby.x.test]\nstart_delay=2\nwhile_held=true\nactions=press:a:7,wait:3,press:b:9,wait:2,press:r:4")
}

fn single_step_editor() -> RecipeEditor {
    editor_with("[kirby.x.test]\nstart_delay=2\nactions=press:a:7\n")
}

fn tap(e: &mut RecipeEditor, button: u32) -> Option<(bool, bool)> {
    e.command_input(KEY, 0, 0);
    e.command_input(KEY, button, button)
}
#[test]
fn delete_middle_preserves_following_parameters_and_undo_restores_exact_sequence() {
    let mut e = editor();
    let before = e.compiled(KEY).unwrap();
    assert!(e.structural(KEY, 1, Tool::Delete));
    let after = e.compiled(KEY).unwrap();
    assert_eq!(
        after.actions(),
        &[
            before.actions()[0],
            before.actions()[3],
            before.actions()[4]
        ]
    );
    assert!(after.while_held);
    assert_eq!(after.start_delay, 2);
    assert!(e.undo_edit(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), before);
}
#[test]
fn moves_duplicate_and_inserts_carry_delays_kinds_and_values() {
    let mut e = editor();
    let before = e.recipes[&KEY].clone();
    assert!(e.structural(KEY, 1, Tool::MoveUp));
    let moved = &e.recipes[&KEY];
    assert_eq!(moved.sequence.actions[0], before.sequence.actions[1]);
    assert_eq!(moved.before[0], 3);
    assert_eq!(moved.kinds[0], before.kinds[1]);
    assert!(e.structural(KEY, 0, Tool::Duplicate));
    let r = &e.recipes[&KEY];
    assert_eq!(r.sequence.actions[0], r.sequence.actions[1]);
    assert_eq!(r.before[1], 3);
    assert!(e.structural(KEY, 1, Tool::InsertBefore));
    let r = &e.recipes[&KEY];
    assert_eq!(r.sequence.actions[1], Action::Empty);
    assert_eq!(r.before[1], 0);
    assert_eq!(r.before[2], 3);
}
#[test]
fn full_capacity_or_expanded_limit_refuses_without_losing_original() {
    let mut e = editor();
    let r = e.recipes.get_mut(&KEY).unwrap();
    r.sequence.len = 32;
    r.sequence.actions.fill(key(MAPPER_A, 0., 0., 4));
    r.before.fill(0);
    let before = e.compiled(KEY).unwrap();
    assert!(!e.structural(KEY, 1, Tool::Duplicate));
    assert_eq!(e.compiled(KEY).unwrap(), before);
    let r = e.recipes.get_mut(&KEY).unwrap();
    r.sequence.len = 16;
    r.before.fill(0);
    for i in 0..16 {
        r.before[i] = 1;
    }
    let before = e.compiled(KEY).unwrap();
    assert!(!e.structural(KEY, 1, Tool::Duplicate));
    assert_eq!(e.compiled(KEY).unwrap(), before);
}
#[test]
fn insert_before_last_empty_slot_reuses_capacity_without_losing_inputs() {
    let mut e = editor();
    let r = e.recipes.get_mut(&KEY).unwrap();
    r.sequence.len = MAX_ACTIONS as u8;
    r.sequence.actions.fill(key(MAPPER_A, 0., 0., 4));
    r.before.fill(0);
    r.sequence.actions[MAX_ACTIONS - 1] = Action::Empty;
    r.kinds[MAX_ACTIONS - 1] = 0;
    let before = e.compiled(KEY).unwrap();
    assert!(e.structural(KEY, MAX_ACTIONS - 1, Tool::InsertBefore));
    assert_eq!(e.compiled(KEY).unwrap(), before);
    assert_eq!(e.recipes[&KEY].sequence.len as usize, MAX_ACTIONS);
}

#[test]
fn moving_identical_steps_preserves_clean_state_and_existing_undo() {
    let mut e = editor();
    assert!(e.structural(KEY, 0, Tool::Duplicate));
    e.mark_saved(KEY);
    let before = e.compiled(KEY).unwrap();
    assert!(!e.structural(KEY, 0, Tool::MoveDown));
    assert!(!e.edited(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), before);
    assert!(e.undo_edit(KEY));
    assert_ne!(e.compiled(KEY).unwrap(), before);
}

#[test]
fn picker_is_complete_and_cancel_or_apply_same_action_preserves_hold_and_delay() {
    let mut e = editor();
    e.focus_slot(KEY, 1);
    let before = e.compiled(KEY).unwrap();
    assert_eq!(tap(&mut e, MAPPER_A), Some((true, false)));
    assert!(matches!(e.modal, Some(Modal::Picker { slot: 1, .. })));
    assert_eq!(
        e.command_input(KEY, 0, 0),
        Some((false, false)),
        "idle modal does not request a rebuild"
    );
    tap(&mut e, MAPPER_A);
    assert_eq!(
        e.compiled(KEY).unwrap(),
        before,
        "choosing current action must not restore preset timing"
    );
    let all: Vec<_> = (0..8)
        .flat_map(|g| candidates(&e.recipes[&KEY], g))
        .collect();
    for kind in 0..PRESETS.len() {
        assert!(all.contains(&kind));
    }
    tap(&mut e, MAPPER_A);
    tap(&mut e, DPAD_RIGHT);
    tap(&mut e, MAPPER_B);
    assert_eq!(e.compiled(KEY).unwrap(), before);
}
#[test]
fn replacing_manual_hold_with_non_shield_input_uses_finite_duration() {
    let mut e = RecipeEditor::default();
    let mut source = Sequence { len: 1, ..Default::default() };
    source.actions[0] = Action::ShieldUntilManual;
    e.ensure(KEY, source);
    let kind = PRESETS
        .iter()
        .position(|(name, _)| *name == "Neutral A / Nair")
        .unwrap();
    assert_eq!(e.apply_kind(KEY, 0, kind), Some((true, true)));
    assert_eq!(
        e.compiled(KEY).unwrap().actions(),
        &[key(MAPPER_A, 0., 0., 4)]
    );
    let kind = PRESETS
        .iter()
        .position(|(name, _)| *name == "Shield / air dodge")
        .unwrap();
    e.recipes.get_mut(&KEY).unwrap().sequence.actions[0] = Action::ShieldUntilManual;
    assert_eq!(e.apply_kind(KEY, 0, kind), Some((true, true)));
    assert_eq!(
        e.compiled(KEY).unwrap().actions(),
        &[key(MAPPER_ZR, 0., 0., 0)]
    );
}

#[test]
fn custom_saved_inputs_remain_available_after_reorder_and_replace() {
    let mut e = editor();
    let mut source = e.compiled(KEY).unwrap();
    source.actions[0] = key(MAPPER_A | MAPPER_R, 0.37, -0.21, 13);
    e = RecipeEditor::default();
    e.ensure(KEY, source);
    assert!(!candidates(&e.recipes[&KEY], 8).is_empty());
    assert!(e.structural(KEY, 0, Tool::MoveDown));
    let r = &e.recipes[&KEY];
    let saved = candidates(r, 8)[0];
    assert_eq!(r.imported[saved - PRESETS.len()], source.actions[0]);
}
#[test]
fn step_shortcuts_skip_settings_and_numeric_edits_are_undoable() {
    let mut e = editor();
    e.focus_slot(KEY, 0);
    e.jump_step(KEY, true).unwrap();
    assert_eq!(e.selected_slot(KEY), Some(1));
    e.jump_step(KEY, false).unwrap();
    assert_eq!(e.selected_slot(KEY), Some(0));
    e.cursor = 0;
    let old = e.compiled(KEY).unwrap();
    assert!(e.adjust(KEY, true));
    assert!(e.undo_edit(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), old);
}
#[test]
fn step_reorder_is_available_in_tools_and_can_be_undone() {
    let mut e = editor();
    e.focus_slot(KEY, 1);
    let before = e.compiled(KEY).unwrap();
    assert_eq!(e.command_input(KEY, MAPPER_R | DPAD_UP, DPAD_UP), None);
    assert_eq!(e.compiled(KEY).unwrap(), before);

    e.open_step_tools(KEY).unwrap();
    for _ in 0..Tool::MoveUp as usize {
        tap(&mut e, DPAD_DOWN);
    }
    assert_eq!(tap(&mut e, MAPPER_A), Some((true, true)));
    assert_eq!(e.selected_slot(KEY), Some(0));
    assert!(e.undo_edit(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), before);
}
#[test]
fn insertion_and_deleting_final_step_preserve_other_steps_and_duration() {
    let mut e = editor();
    let before = e.compiled(KEY).unwrap();
    assert!(e.structural(KEY, 1, Tool::InsertAfter));
    assert_eq!(
        e.compiled(KEY).unwrap(),
        before,
        "an empty inserted slot adds no time"
    );
    assert_eq!(e.recipes[&KEY].before[3], 2);
    let len = usize::from(e.recipes[&KEY].sequence.len);
    assert!(e.structural(KEY, len - 1, Tool::Delete));
    assert!(e.undo_edit(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), before);
}
#[test]
fn action_edits_and_undo_only_mark_affected_steps() {
    let mut e = editor();
    let mut next = e.recipes[&KEY].clone();
    next.sequence.actions[0] = key(MAPPER_A, 0., 0., 14);
    assert!(e.commit_command(KEY, next, 0, "Changed hold"));
    assert_eq!(e.recipes[&KEY].edited, 1);
    assert!(e.undo_edit(KEY));
    assert_eq!(e.recipes[&KEY].edited, 1);
}
/// Copies the template uses unsaved source timings and preserves destination activation.
#[test]
fn copy_template_uses_unsaved_source_timings_and_preserves_destination_activation() {
    let mut e = editor();
    let target_before = e.compiled(KEY).unwrap();
    let source_key = (0, 0);
    let mut source = target_before;
    source.start_delay = 9;
    source.timeout = 900;
    source.spatial_timeout = 70;
    source.while_held = false;
    source.actions[0] = key(MAPPER_A, 0., -1., 17);
    e.ensure(source_key, source);
    // An in-memory edit must take precedence over file fallback.
    e.recipes.get_mut(&source_key).unwrap().before[1] = 13;
    let source_before = e.compiled(source_key).unwrap();
    assert!(e.apply_template(KEY, source_key, target_before));
    let mut expected = source_before;
    expected.while_held = true;
    assert_eq!(e.compiled(KEY).unwrap(), expected);
    assert_eq!(e.compiled(source_key).unwrap(), source_before);
    assert!(e.undo_edit(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), target_before);
    assert!(!e.apply_template(KEY, KEY, source));
}
#[test]
fn button_to_ledge_copy_cannot_enable_looping_and_releases_source_list() {
    let mut e = editor();
    let source = e.compiled(KEY).unwrap();
    let destination = (1, 0);
    e.ensure(destination, RecipeEditor::custom());
    e.copy_sources.push(CopySource {
        slot: crate::fighters::fighter_profiles::presets::PresetSlot::X,
        index: 0,
        name: "Source".into(),
    });
    assert!(e.apply_template(destination, KEY, source));
    let target = e.compiled(destination).unwrap();
    assert_eq!(target.actions(), source.actions());
    assert!(!target.while_held);
    assert!(!e.recipes[&destination].button_recipe);
    assert_eq!(e.copy_sources.capacity(), 0);
    assert!(e.modal.is_none());
}
#[test]
fn cancelling_copy_drops_temporary_names_without_changing_recipes() {
    let mut e = editor();
    let before = e.compiled(KEY).unwrap();
    e.modal = Some(Modal::Copy { group: 5, item: 0 });
    e.copy_sources.push(CopySource {
        slot: crate::fighters::fighter_profiles::presets::PresetSlot::X,
        index: 1,
        name: "Saved source".into(),
    });
    assert_eq!(e.command_input(KEY, 0, 0), Some((false, false)));
    assert_eq!(tap(&mut e, MAPPER_B), Some((true, false)));
    assert_eq!(e.copy_sources.capacity(), 0);
    assert_eq!(e.compiled(KEY).unwrap(), before);
}

#[test]
fn jump_label_and_picker_follow_edited_duration() {
    let mut e = RecipeEditor::default();
    let mut source = Sequence { len: 1, ..Default::default() };
    source.actions[0] = key(MAPPER_X, 0., 0., 1);
    e.ensure(KEY, source);
    e.cursor = e.field_index(KEY, Field::Duration(0)).unwrap();
    assert!(e.adjust(KEY, true));
    assert!(!action_name(&e.recipes[&KEY], 0).contains("Short hop"));
    assert!(e.adjust(KEY, true));
    assert!(e.adjust(KEY, true));
    assert_eq!(action_name(&e.recipes[&KEY], 0), "Full hop hold");
    e.open_picker(KEY, 0);
    let Some(Modal::Picker { group, item, .. }) = e.modal else { panic!() };
    let kind = candidates(&e.recipes[&KEY], group)[item];
    assert_eq!(PRESETS[kind].0, "Full hop hold");
    let short = preset_kind(source.actions[0]).unwrap();
    assert_eq!(e.apply_kind(KEY, 0, short), Some((true, true)));
    assert_eq!(e.compiled(KEY).unwrap().actions(), source.actions());
}

#[test]
fn step_tools_require_confirmation_before_deleting() {
    let mut e = editor();
    e.focus_slot(KEY, 1);
    let before = e.compiled(KEY).unwrap();
    e.open_step_tools(KEY).unwrap();
    for _ in 0..Tool::Delete as usize {
        tap(&mut e, DPAD_DOWN);
    }
    assert_eq!(tap(&mut e, MAPPER_A), Some((true, false)));
    assert_eq!(e.compiled(KEY).unwrap(), before);
    assert_eq!(tap(&mut e, MAPPER_A), Some((true, true)));
    assert!(e.undo_edit(KEY));
    assert_eq!(e.compiled(KEY).unwrap(), before);
}

#[test]
fn copying_inputs_keeps_destination_reaction_conditions() {
    let mut source = RecipeEditor::custom();
    source.len = 1;
    source.actions[0] = PRESETS[3].1;
    source.reaction =
        crate::assistance::reaction_rules::Rule::parse("auto_roll:20:12").unwrap();
    let mut target = source;
    target.actions[0] = PRESETS[16].1;
    target.reaction = crate::assistance::reaction_rules::Rule::default();
    let auto = (PresetSlot::AutoReact as usize, 0);
    for (dst, src, destination, from) in [(KEY, auto, target, source), (auto, KEY, source, target)] {
        let mut e = RecipeEditor::default();
        e.ensure(dst, destination);
        e.ensure(src, from);
        assert!(e.apply_template(dst, src, from));
        let result = e.compiled(dst).unwrap();
        assert_eq!(result.reaction, destination.reaction);
        assert_eq!(result.actions(), from.actions());
    }
}

#[test]
fn fixed_picker_has_unique_actions_names_and_one_category_each() {
    let e = single_step_editor();
    let all: Vec<_> = (0..8)
        .flat_map(|g| candidates(&e.recipes[&KEY], g))
        .collect();
    for (i, (name, action)) in PRESETS.iter().enumerate() {
        assert_eq!(all.iter().filter(|k| **k == i).count(), 1, "{name}");
        for (other, other_action) in &PRESETS[i + 1..] {
            assert_ne!(name, other);
            assert_ne!(action, other_action, "duplicate {name} / {other}");
        }
    }
    assert!(!DIRECTIONS.contains(&D::Ledge));
    assert!(
        std::mem::size_of::<Action>() <= 24,
        "keep controller input within existing action storage"
    );
}

#[test]
fn editor_cheatsheet_matches_presets_when_present() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/src/EDITOR_ACTION_CHEATSHEET.md");
    let docs = match std::fs::read_to_string(path) {
        Ok(docs) => docs,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        Err(error) => panic!("Cannot read editor cheat sheet: {error}"),
    };
    for (name, action) in PRESETS {
        if !matches!(action, Action::Chase { .. } | Action::IfFacingOpponent { .. }
            | Action::ElseFacing | Action::LedgePosition { .. })
        {
            assert!(docs.contains(&format!("| {name} |")), "missing cheat-sheet entry {name}");
        }
    }
}

#[test]
fn button_panel_composes_all_gameplay_buttons_and_preserves_sticks_hold_and_delay() {
    let mut source = Sequence { len: 1, start_delay: 7, ..Default::default() };
    source.actions[0] = Action::Controller {
        buttons: 0,
        stick: [0.4, -0.3],
        cstick: [-0.8, 0.6],
        frames: 17,
        reference: IR::Opponent,
        cstick_reference: IR::Facing,
    };
    let mut e = RecipeEditor::default();
    e.ensure(KEY, source);
    e.focus_field(KEY, Field::Buttons(0));
    assert_eq!(tap(&mut e, MAPPER_A), Some((true, false)));
    for i in 0..INPUT_BUTTONS.len() {
        e.modal = Some(Modal::Buttons { slot: 0, item: i });
        assert_eq!(tap(&mut e, MAPPER_A), Some((true, true)));
    }
    let panel = e.panel(KEY, true);
    assert_eq!(panel.rows.len(), panel.body.len());
    for (row, (_, name)) in panel.rows.iter().zip(INPUT_BUTTONS) {
        assert!(
            matches!(&row.widget, crate::settings_menu::PanelWidget::Toggle { label, enabled: true } if label == name)
        );
    }
    assert_eq!(panel.focus, Some(INPUT_BUTTONS.len() - 1));
    let result = e.compiled(KEY).unwrap();
    assert_eq!(result.start_delay, 7);
    assert!(
        matches!(result.actions[0],Action::Controller{buttons,stick:[0.4,-0.3],cstick:[-0.8,0.6],frames:17,reference:IR::Opponent,cstick_reference:IR::Facing} if buttons==INPUT_BUTTONS.iter().fold(0,|m,(b,_)|m|b))
    );
    tap(&mut e, MAPPER_B);
    assert!(e.modal.is_none());
    assert!(e.undo_edit(KEY));
}
#[test]
fn jump_choices_use_distinct_pulses_instead_of_inheriting_attack_hold() {
    let mut e = single_step_editor();
    for (label, frames) in [("Short hop", 1), ("Full hop hold", 4)] {
        let kind = PRESETS.iter().position(|(name, _)| *name == label).unwrap();
        let group = group(PRESETS[kind].1);
        let item = candidates(&e.recipes[&KEY], group)
            .iter()
            .position(|k| *k == kind)
            .unwrap();
        e.modal = Some(Modal::Picker {
            slot: 0,
            group,
            item,
        });
        tap(&mut e, MAPPER_A);
        assert!(
            matches!(e.compiled(KEY).unwrap().actions[0],Action::Input{buttons:MAPPER_X,frames:f,..} if f==frames)
        );
    }
}
#[test]
fn legacy_saved_actions_are_retained_without_reintroducing_fixed_duplicates() {
    let source = crate::sequence_config::Catalog::parse(
        "[kirby.x.t]\nstart_delay=0\nactions=range:ignore,shield_until_manual,range:ignore\n",
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let mut e = RecipeEditor::default();
    e.ensure(KEY, source);
    assert_eq!(e.compiled(KEY).unwrap(), source);
    assert_eq!(candidates(&e.recipes[&KEY], 8).len(), 2);
    for (_, a) in PRESETS {
        assert!(!matches!(
            a,
            Action::Range(RangeCheck::Ignore) | Action::ShieldUntilManual
        ));
    }
}

#[test]
fn copy_picker_keeps_authored_name_and_explicit_action_metadata() {
    let mut e = single_step_editor();
    let name = "Save: folder/a | [x] custom → source  ";
    e.copy_sources.push(CopySource {
        slot: crate::fighters::fighter_profiles::presets::PresetSlot::Neutral,
        index: 0,
        name: name.into(),
    });
    let mut panel = RecipePanel::default();
    e.copy_panel(&mut panel, 0, 0);
    assert!(panel.source_owned);
    assert_eq!(panel.focus, Some(0));
    assert!(
        matches!(&panel.rows[0].widget, crate::settings_menu::PanelWidget::Action { label } if label == name)
    );
}

#[test]
fn generic_copy_keeps_destination_reaction_and_activation_and_frees_dialog_names() {
    let auto = sequence("[kirby.auto_react.custom]\nstart_delay=0\nreaction=auto_shield_grab:20:5\nactions=grab:4\n");
    let button = sequence("[kirby.x.custom]\nwhile_held=true\nstart_delay=0\nactions=grab:4\n");
    let c = Catalog::parse("[template.fast_grab]\nname=Fast grab\nstart_delay=1\nactions=grab:2\n")
        .unwrap();
    for (key, original) in [((PresetSlot::AutoReact as usize, 0), auto), (KEY, button)] {
        let mut e = RecipeEditor::default();
        e.ensure(key, original);
        e.set_copy_templates(&c.templates);
        assert!(e.apply_generic_template(key, c.templates[0].sequence));
        let after = e.compiled(key).unwrap();
        assert_eq!(after.reaction, original.reaction);
        assert_eq!(after.while_held, original.while_held);
        assert_eq!(after.start_delay, 1);
        assert_eq!(after.actions(), c.templates[0].sequence.actions());
        assert_eq!(e.copy_templates.capacity(), 0);
        assert_eq!(e.copy_sources.capacity(), 0);
    }
}
#[test]
fn generic_template_insertion_ignores_padding_near_capacity() {
    let key = (5, 0);
    let mut original = sequence("[kirby.x.custom]\nstart_delay=3\nactions=a:4\n");
    original.len = (MAX_ACTIONS - 1) as u8;
    let action = original.actions[0];
    original.actions[..MAX_ACTIONS - 1].fill(action);
    let template = Catalog::parse("[template.one]\nstart_delay=0\nactions=b:2\n").unwrap().templates[0].sequence;
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    e.jump_step(key, true).unwrap();
    e.insert_source = true;
    assert!(e.apply_generic_template(key, template));
    let after = e.compiled(key).unwrap();
    assert_eq!(after.len as usize, MAX_ACTIONS);
    assert_eq!(after.start_delay, original.start_delay);
    assert_eq!(after.actions()[1], template.actions()[0]);
    assert_eq!(&after.actions()[2..], &original.actions()[1..]);
    assert!(e.undo_edit(key));
    assert_eq!(e.compiled(key), Some(original));
}

#[test]
fn generic_template_insertion_keeps_start_delay_and_authored_waits() {
    let key = (5, 0);
    let original = sequence("[kirby.x.custom]\nstart_delay=3\nactions=a:4\n");
    let template = Catalog::parse("[template.delayed]\nstart_delay=300\nactions=wait:0,wait:7,b:2\n").unwrap().templates[0].sequence;
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    e.jump_step(key, true).unwrap();
    e.insert_source = true;
    assert!(e.apply_generic_template(key, template));
    let after = e.compiled(key).unwrap();
    assert_eq!(after.start_delay, original.start_delay);
    assert_eq!(after.actions(), &[
        original.actions()[0], Action::Wait(255), Action::Wait(45),
        Action::Wait(0), Action::Wait(7), template.actions()[2],
    ]);
}

#[test]
fn generic_template_insertion_keeps_folded_and_trailing_waits() {
    let key = (5, 0);
    let original = sequence("[kirby.x.custom]\nstart_delay=3\nactions=a:4\n");
    let template = Catalog::parse("[template.delayed]\nstart_delay=2\nactions=wait:7,b:2,wait:9\n")
        .unwrap().templates[0].sequence;
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    e.jump_step(key, true).unwrap();
    e.insert_source = true;
    assert!(e.apply_generic_template(key, template));
    let after = e.compiled(key).unwrap();
    assert_eq!(after.start_delay, original.start_delay);
    assert_eq!(after.actions(), &[
        original.actions()[0], Action::Wait(2), Action::Wait(7),
        template.actions()[1], Action::Wait(9),
    ]);
}

#[test]
fn generic_template_insertion_counts_start_delay_before_committing() {
    let key = (5, 0);
    let mut original = sequence("[kirby.x.custom]\nstart_delay=0\nactions=a:4\n");
    original.len = (MAX_ACTIONS - 1) as u8;
    let action = original.actions[0];
    original.actions[..MAX_ACTIONS - 1].fill(action);
    let template = Catalog::parse("[template.delayed]\nstart_delay=1\nactions=b:2\n").unwrap().templates[0].sequence;
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    e.jump_step(key, true).unwrap();
    e.insert_source = true;
    assert!(!e.apply_generic_template(key, template));
    assert_eq!(e.compiled(key), Some(original));
    assert!(!e.edited(key));
    assert!(e.undo.is_empty());
}

#[test]
fn a_ledge_template_cannot_replace_an_automatic_punish() {
    let key = (PresetSlot::AutoReact as usize, 0);
    let original =
        sequence("[bowser.auto_react.custom]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_special:4\n");
    let c =
        Catalog::parse("[template.spacing]\nstart_delay=0\nactions=run_to_ledge:10:1:1:2:120\n")
            .unwrap();
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    assert!(!e.apply_generic_template(key, c.templates[0].sequence));
    assert_eq!(e.compiled(key), Some(original));
}
