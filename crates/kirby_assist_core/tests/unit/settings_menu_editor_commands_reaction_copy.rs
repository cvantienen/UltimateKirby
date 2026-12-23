use super::*;
use crate::fighters::fighter_profiles::presets::PresetSlot;
const KEY: (usize, usize) = (5, 0);
fn editor() -> RecipeEditor {
    let source =
        crate::sequence_config::Catalog::parse("[kirby.x.test]\nstart_delay=2\nactions=press:a:7\n")
            .unwrap()
            .entries()[0]
            .sequence;
    let mut e = RecipeEditor::default();
    e.ensure(KEY, source);
    e
}
fn tap(e: &mut RecipeEditor, b: u32) -> Option<(bool, bool)> {
    e.command_input(KEY, 0, 0);
    e.command_input(KEY, b, b)
}
#[test]
fn copying_inputs_keeps_destination_reaction_conditions() {
    let mut source = RecipeEditor::custom();
    source.len = 1;
    source.actions[0] = PRESETS[3].1;
    source.reaction =
        crate::policies::reaction_rules::Rule::parse("auto_roll:20:12").unwrap();
    let mut target = source;
    target.actions[0] = PRESETS[16].1;
    target.reaction = crate::policies::reaction_rules::Rule::default();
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
    let e = editor();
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
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/EDITOR_ACTION_CHEATSHEET.md");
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
    let mut source = Sequence::default();
    source.len = 1;
    source.start_delay = 7;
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
    let mut e = editor();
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
    let mut e = editor();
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

use crate::sequence_config::Catalog;
fn sequence(source: &str) -> Sequence {
    Catalog::parse(source).unwrap().entries()[0].sequence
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
