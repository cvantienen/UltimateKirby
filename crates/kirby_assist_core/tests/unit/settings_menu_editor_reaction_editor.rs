use super::*;
use crate::settings_menu::tests::{FIXTURE_KIND, FIXTURE_NAME};
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::settings_menu::MenuSelection;
#[test]
fn assist_editor_tunes_distance_without_changing_event_or_actions() {
    let source = crate::sequence_config::Catalog::parse(
        "[yoshi.auto_react.test]\nstart_delay=2\nreaction=auto_roll:20:18\nactions=face:opponent,grab\n",
    ).unwrap().entries()[0].sequence;
    let key = (PresetSlot::AutoReact as usize, 0);
    let mut e = RecipeEditor::default();
    e.ensure(key, source);
    let fs = fields(e.recipes.get(&key).unwrap());
    assert!(!fs.contains(&Field::Reaction(0)));
    assert!(!fs.contains(&Field::Reaction(3)));
    e.cursor = fs.iter().position(|f| *f == Field::Reaction(1)).unwrap();
    assert!(e.adjust(key, true));
    let compiled = e.compiled(key).unwrap();
    assert_eq!(compiled.reaction.trigger, source.reaction.trigger);
    assert_eq!(compiled.reaction.max, 21.);
    assert_eq!(compiled.actions(), source.actions());
    assert_eq!(compiled.start_delay, 2);
}
#[test]
fn facing_block_editor_preserves_marker_names_and_roundtrip() {
    let c=crate::sequence_config::Catalog::parse("[yoshi.neutral.test]\nstart_delay=0\nactions=if_facing_ledge, a:4, end_facing, if_back_to_ledge, b:4, end_facing").unwrap();
    let sequence = c.entries()[0].sequence;
    let r = Recipe::new(sequence);
    assert_eq!(action_name(&r, 0), "If facing ledge");
    assert_eq!(action_name(&r, 3), "If back to ledge");
    assert_eq!(action_name(&r, 5), "End facing block");
    assert_eq!(r.compile().unwrap(), sequence);
    assert!(recipe_panel(&r, &fields(&r), None, false)
        .header
        .join(" ")
        .contains("Conditional timing"));
    let mut d = D::Backward;
    direction(&mut d, true, false);
    assert_eq!(d, D::SavedLedge);
    direction(&mut d, true, false);
    assert_eq!(d, D::AwayFromLedge);
    direction(&mut d, true, false);
    assert_eq!(d, D::Opponent);
}

#[test]
fn shield_hold_selector_round_trips_without_losing_neighbor_actions() {
    let source = crate::sequence_config::Catalog::parse(
        &format!("[{FIXTURE_NAME}.drop.test]\nstart_delay=0\nactions=shield:20,jab:4"),
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let key = (4, 0);
    let mut e = RecipeEditor::default();
    e.ensure(key, source);
    e.focus_field(key, Field::ShieldHold(0));
    assert!(e.adjust(key, true));
    let compiled = e.compiled(key).unwrap();
    assert!(matches!(
        compiled.actions[0],
        Action::Input {
            buttons: MAPPER_ZR,
            frames: 0,
            ..
        }
    ));
    assert_eq!(compiled.actions[1], source.actions[1]);
    assert!(e.adjust(key, false));
    assert!(matches!(
        e.compiled(key).unwrap().actions[0],
        Action::Input {
            buttons: MAPPER_ZR,
            frames: 4,
            ..
        }
    ));
}

#[test]
fn imported_opponent_input_keeps_target_axes_and_duration_editable() {
    let source = crate::sequence_config::Catalog::parse(
        &format!("[{FIXTURE_NAME}.dpad_right.test]\nstart_delay=0\nactions=opponent_input:b:-1:0:1\n"),
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let key = (0, 0);
    let mut editor = RecipeEditor::default();
    editor.ensure(key, source);
    editor.focus_field(key, Field::Kind(0));
    assert!(editor.lines(key).join(" ").contains("(opponent)"));
    editor.focus_field(key, Field::Duration(0));
    assert!(editor.adjust(key, true));
    assert!(matches!(
        editor.compiled(key).unwrap().actions[0],
        Action::OpponentInput { frames: 2, .. }
    ));
    editor.focus_field(key, Field::X(0));
    assert!(editor.adjust(key, true));
    assert!(
        matches!(editor.compiled(key).unwrap().actions[0],Action::OpponentInput{stick:[x,0.],..} if x > -1.)
    );
}

#[test]
fn assist_ground_only_switch_preserves_other_recipe_fields() {
    let source=crate::sequence_config::Catalog::parse(&format!("[{FIXTURE_NAME}.roll.test]\nstart_delay=0\nground_only=true\nactions=up_special:3\n")).unwrap().entries()[0].sequence;
    let key = (0, 0);
    let mut editor = RecipeEditor::default();
    editor.ensure(key, source);
    editor.focus_field(key, Field::GroundOnly);

    assert!(editor.adjust(key, true));
    let compiled = editor.compiled(key).unwrap();
    assert!(!compiled.ground_only);
    assert_eq!(compiled.actions(), source.actions());
    assert_eq!(compiled.reaction, source.reaction);
    assert!(editor.lines(key).join(" ").contains("Stop if airborne: OFF"));
}

#[test]
fn both_controller_sticks_and_references_are_editable_and_keep_saved_payload() {
    let source = crate::sequence_config::Catalog::parse(
        "[kirby.x.t]\nstart_delay=0\nactions=controller_input:a:0:0:0:0:19\n",
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let key = (5, 0);
    let mut e = RecipeEditor::default();
    e.ensure(key, source);
    for target in [
        Field::Reference(0),
        Field::CReference(0),
        Field::X(0),
        Field::Y(0),
        Field::CX(0),
        Field::CY(0),
    ] {
        e.cursor = fields(&e.recipes[&key])
            .iter()
            .position(|f| *f == target)
            .unwrap();
        assert!(e.adjust(key, true));
    }
    assert!(matches!(
        e.compiled(key).unwrap().actions[0],
        Action::Controller {
            stick: [0.01, 0.01],
            cstick: [0.01, 0.01],
            frames: 19,
            reference: IR::Facing,
            cstick_reference: IR::Facing,
            ..
        }
    ));
}

#[test]
fn invalid_draft_never_falls_back_to_the_old_recipe_snapshot() {
    let catalog = crate::sequence_config::Catalog::parse(
        "[kirby.neutral.first]\nstart_delay=0\nactions=b:4\n",
    )
    .unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let p = profiles.profile(6).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    let key = (0, 0);
    let mut editor = RecipeEditor::default();
    let mut sequence = RecipeEditor::custom();
    sequence.len = 32;
    sequence.actions.fill(Action::Input {
        buttons: MAPPER_B,
        stick: [0., 1.],
        frames: 4,
        relative: false,
    });
    editor.ensure(key, sequence);
    editor.recipes.get_mut(&key).unwrap().before[0] = 1;
    assert!(editor.compiled(key).is_none());
    m.editor = Some(Box::new(editor));
    assert!(m.recipe_snapshot(&p, PresetSlot::Neutral, 0).is_none());
    assert!(!m
        .template_sources(&p, (PresetSlot::X as usize, 0))
        .iter()
        .any(|source| source.slot == PresetSlot::Neutral && source.index == 0));
    m.show();
    m.open_editor(&p, PresetSlot::Neutral);
    for button in [
        MAPPER_B,
        crate::assistance::ledge_trap::DPAD_DOWN,
        crate::assistance::ledge_trap::DPAD_DOWN,
        MAPPER_A,
    ] {
        m.manage_input(&p, button, button);
    }
    assert_eq!(m.choices[PresetSlot::Neutral as usize], 0);
    assert!(m
        .save_status
        .as_ref()
        .unwrap()
        .starts_with("Cannot duplicate:"));
    assert!(m.recipe_snapshot(&p, PresetSlot::Neutral, 0).is_none());
    assert!(
        m.choice(&p, PresetSlot::Neutral, 0).is_some(),
        "an older saved recipe exists but must not be saved instead"
    );
}
#[test]
fn rapid_axis_edits_across_drafts_compile_and_serialize_the_exact_snapshot() {
    let mut e = RecipeEditor::default();
    let mut source = RecipeEditor::custom();
    source.len = 1;
    source.actions[0] = Action::Controller {
        buttons: MAPPER_B,
        stick: [0.; 2],
        cstick: [0.; 2],
        frames: 255,
        reference: IR::Screen,
        cstick_reference: IR::Screen,
    };
    for round in 0..12 {
        let key = (5, round % 3);
        e.ensure(key, source);
        for target in [Field::X(0), Field::Y(0), Field::CX(0), Field::CY(0)] {
            e.cursor = fields(&e.recipes[&key])
                .iter()
                .position(|f| *f == target)
                .unwrap();
            for _ in 0..120 {
                e.adjust(key, round % 2 == 0);
            }
        }
        let snapshot = e.compiled(key).unwrap();
        let text = crate::sequence_config::toml_format::persist::update(
            "[kirby.x.test]\nstart_delay=0\nactions='b:4'\n",
            6,
            PresetSlot::X,
            "test",
            snapshot,
            false,
        )
        .unwrap();
        assert_eq!(
            crate::sequence_config::Catalog::parse_toml(&text)
                .unwrap()
                .entries()[0]
                .sequence,
            snapshot
        );
        assert!(e.recipes.len() <= 3);
    }
}

#[test]
fn positioning_fields_edit_and_save_without_converting_to_an_imported_action() {
    let c = crate::sequence_config::Catalog::parse_toml(
        &format!("[{FIXTURE_NAME}.attack.test]\nstart_delay=0\nactions='run_to_ledge:12:1:1:6:180'\n"),
    )
    .unwrap();
    let source = c.entries()[0].sequence;
    let key = (0, 0);
    let mut e = RecipeEditor::default();
    e.ensure(key, source);
    assert!(e.recipes[&key].kinds[0] < PRESETS.len());
    for (field, up) in [
        (Field::Distance(0), true),
        (Field::Strength(0), false),
        (Field::Tolerance(0), true),
        (Field::Brake(0), true),
        (Field::PositionTimeout(0), true),
    ] {
        e.cursor = fields(&e.recipes[&key])
            .iter()
            .position(|f| *f == field)
            .unwrap();
        assert!(e.adjust(key, up));
    }
    let edited = e.compiled(key).unwrap();
    assert_eq!(
        edited.actions()[0],
        Action::LedgePosition {
            offset: 13.,
            strength: 0.99,
            tolerance: 1.1,
            brake: 6.5,
            frames: 181
        }
    );
    let saved = crate::sequence_config::toml_format::persist::update(
        "",
        FIXTURE_KIND,
        crate::fighters::fighter_profiles::presets::PresetSlot::Attack,
        "test",
        edited,
        true,
    )
    .unwrap();
    assert_eq!(
        crate::sequence_config::Catalog::parse_toml(&saved)
            .unwrap()
            .entries()[0]
            .sequence,
        edited
    );
    e.focus_field(key, Field::Kind(0));
    let panel = e.panel(key, true).body.join(" ");
    for label in [
        "Inward distance from ledge",
        "Arrival tolerance",
        "Braking distance",
        "Movement timeout",
    ] {
        assert!(panel.contains(label), "{label}");
    }
}
#[test]
fn opponent_branch_controls_are_zero_time_and_keep_single_branch_timing_label() {
    let cat=crate::sequence_config::Catalog::parse(&format!("[{FIXTURE_NAME}.attack.test]\nstart_delay=0\nactions=if_facing_opponent,input:a:0:0:1,else_facing,input:b:0:0:1,end_facing\n")).unwrap();
    let key = (0, 0);
    let mut e = RecipeEditor::default();
    e.ensure(key, cat.entries()[0].sequence);
    assert!([0, 2, 4]
        .into_iter()
        .all(|i| e.recipes[&key].kinds[i] < PRESETS.len()));
    for a in [
        Action::IfFacingOpponent { away: false },
        Action::ElseFacing,
        Action::EndFacing,
    ] {
        assert_eq!(scheduled_frames(a), Some(0));
    }
    assert!(e
        .panel(key, true)
        .header
        .join(" ")
        .contains("only the matching facing block runs"));
    assert_eq!(
        e.compiled(key).unwrap().actions(),
        cat.entries()[0].sequence.actions()
    );
}
