use super::*;
use crate::sequence_config::Catalog;
/// Returns the `sequence` result.
fn sequence(source: &str) -> Sequence {
    Catalog::parse(source).unwrap().entries()[0].sequence
}
/// Regression test for `generic_copy_keeps_destination_reaction_and_activation_and_frees_dialog_names`.
#[test]
fn generic_copy_keeps_destination_reaction_and_activation_and_frees_dialog_names() {
    let key = (5, 0);
    let original=sequence("[kirby.x.custom]\nwhile_held=true\nstart_delay=0\nreaction=auto_shield_grab:20:5\nactions=grab:4\n");
    let c = Catalog::parse("[template.fast_grab]\nname=Fast grab\nstart_delay=1\nactions=grab:2\n")
        .unwrap();
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    e.set_copy_templates(&c.templates);
    assert!(e.apply_generic_template(key, c.templates[0].sequence));
    let after = e.compiled(key).unwrap();
    assert_eq!(after.reaction, original.reaction);
    assert!(after.while_held);
    assert_eq!(after.start_delay, 1);
    assert_eq!(after.actions(), c.templates[0].sequence.actions());
    assert_eq!(e.copy_templates.capacity(), 0);
    assert_eq!(e.copy_sources.capacity(), 0);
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

/// Regression test for `a_ledge_template_cannot_replace_an_automatic_punish`.
#[test]
fn a_ledge_template_cannot_replace_an_automatic_punish() {
    let key = (2, 0);
    let original =
        sequence("[bowser.roll.custom]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_b:4\n");
    let c =
        Catalog::parse("[template.spacing]\nstart_delay=0\nactions=run_to_ledge:10:1:1:2:120\n")
            .unwrap();
    let mut e = RecipeEditor::default();
    e.ensure(key, original);
    assert!(!e.apply_generic_template(key, c.templates[0].sequence));
    assert_eq!(e.compiled(key), Some(original));
}
