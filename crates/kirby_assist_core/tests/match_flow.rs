//! In-match handoff regressions: final release delivery and incapacitation.
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
use kirby_assist_core::shared::controller::action_owner::Intent;
use kirby_assist_core::shared::controller::action_owner::Owner;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
use kirby_assist_core::policies::ledge_trap::InputTimeline;
use kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS;
use kirby_assist_core::shared::native_input::MAPPER_B;
use kirby_assist_core::shared::native_input::MAPPER_R;
use kirby_assist_core::shared::native_input::MAPPER_ZR;
use kirby_assist_core::policies::reaction_rules::Candidate;
use kirby_assist_core::policies::reaction_rules::Engine;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;
fn context(frame: f32, status: i32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        can_act: true,
        status,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}
fn enemy(frame: f32) -> Opponent {
    Opponent {
        id: 2,
        status: kirby_assist_core::fighters::native_states::ESCAPE_F,
        position: [20., 0.],
        motion: Some(MotionTiming {
            kind: 2,
            frame,
            rate: 1.,
            remaining: None,
        }),
        ..Default::default()
    }
}
fn sequence(actions: &str) -> kirby_assist_core::sequence_config::Sequence {
    Catalog::parse(&format!(
        "[bowser.roll.test]\nstart_delay=0\nactions={actions}\n"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
#[test]
fn finished_auto_react_keeps_its_neutral_release_owned_through_duplicate_mapper_polls() {
    let cat = Catalog::parse(
        "[bowser.auto_react.auto]\nstart_delay=0\nreaction=auto_roll:30:10\nactions=up_special:1\n",
    )
    .unwrap();
    let mut rules = Resolved::default();
    rules
        .add(Candidate {
            slot: PresetSlot::AutoReact as usize,
            index: 0,
            sequence: cat.entries()[0].sequence,
        })
        .unwrap();
    let mut engine = Engine::default();
    let mut owner = ActionOwnership::new();
    for frame in 0..=1 {
        let frame = frame as f32;
        let e = enemy(frame);
        let mut targets = [None; 8];
        targets[0] = Some(Target {
            id: 2,
            status: e.status,
            motion: 2,
            frame,
            rate: 1.,
            position: e.position,
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            velocity: [0.; 2],
            air_physics: None,
            vulnerable_in: Some(0.),
            actionable_in: Some(120.),
        });
        let out = engine.sample_simple(
            true,
            &rules,
            AssistSettings {
                fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
                ..Default::default()
            },
            context(
                frame,
                if frame == 0. {
                    0
                } else {
                    kirby_assist_core::fighters::native_states::status::SPECIAL_HI
                },
            ),
            targets,
            Some(e),
        );
        assert_eq!(out.requested, if frame == 0. { MAPPER_B } else { 0 });
        assert_eq!(out.owned, SEQUENCE_BUTTONS);
        if frame == 1. {
            assert!(!engine.committed());
        }
        for _ in 0..4 {
            let current = Intent::input_sequence(Owner::AutoReact, out.owned);
            let competitors = if frame == 0. {
                vec![current]
            } else {
                vec![
                    current,
                    Intent {
                        owner: Owner::Trip,
                        present: true,
                        committed: true,
                    },
                    Intent {
                        owner: Owner::Trump,
                        present: true,
                        committed: true,
                    },
                ]
            };
            assert_eq!(owner.select(true, &competitors), Some(Owner::AutoReact));
        }
    }
    let idle = engine.sample_simple(
        true,
        &rules,
        AssistSettings::default(),
        context(2., 0),
        [None; 8],
        Some(enemy(2.)),
    );
    assert_eq!(idle.owned, 0);
    // The next accepted observation releases completed owners BEFORE asking
    // other policies whether they may start, avoiding an extra rejected frame.
    assert!(!engine.committed());
    owner.release(Owner::AutoReact);
    assert!(owner.allows(Owner::OutOfShield));
    assert_eq!(
        owner.select(
            true,
            &[
                Intent::input_sequence(Owner::AutoReact, idle.owned),
                Intent {
                    owner: Owner::Trump,
                    present: true,
                    committed: true
                }
            ]
        ),
        Some(Owner::Trump)
    );
}
#[test]
fn only_native_safety_can_preempt_a_committed_final_release() {
    for next in [Owner::Safety, Owner::Ledge] {
        let mut owner = ActionOwnership::new();
        let release = Intent::input_sequence(Owner::AutoReact, SEQUENCE_BUTTONS);
        owner.select(true, &[release]);
        owner.acknowledge_action(Owner::AutoReact);
        if next == Owner::Ledge {
            owner.set_ledge_priority(true);
        }
        assert_eq!(
            owner.select(
                true,
                &[
                    release,
                    Intent {
                        owner: next,
                        present: true,
                        committed: true
                    }
                ]
            ),
            Some(if next == Owner::Safety {
                next
            } else {
                Owner::AutoReact
            })
        );
    }
}
#[test]
fn knockdown_and_rebound_cancel_existing_inputs_but_getups_and_specials_do_not() {
    for status in [
        kirby_assist_core::fighters::native_states::status::CAPTURE_PULLED,
        kirby_assist_core::fighters::native_states::status::THROWN,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
        kirby_assist_core::fighters::native_states::status::DAMAGE_FALL,
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::DOWN_SPOT,
        kirby_assist_core::fighters::native_states::status::DOWN_CONTINUE,
        kirby_assist_core::fighters::native_states::status::DOWN_WAIT,
        kirby_assist_core::fighters::native_states::status::DOWN_WAIT_CONTINUE,
        kirby_assist_core::fighters::native_states::status::DOWN_DAMAGE,
        kirby_assist_core::fighters::native_states::status::DOWN_REFLECT_LR,
        kirby_assist_core::fighters::native_states::status::DAMAGE_FLY_REFLECT_JUMP_BOARD,
        kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH,
    ] {
        for actions in ["up_special:4,drift:opponent:1:65", "hold_until_manual:b:0:0"] {
            let mut tape = InputTimeline::new(sequence(actions), enemy(0.));
            assert_ne!(
                tape.sample(
                    AssistSettings::default(),
                    context(0., 0),
                    Some(enemy(0.)),
                    None,
                    0.
                )
                .requested,
                0
            );
            let out = tape.sample(
                AssistSettings::default(),
                context(1., status),
                Some(enemy(1.)),
                None,
                0.,
            );
            assert!(tape.finished(), "status {status:#x}");
            assert_eq!(out.requested, 0);
            assert_eq!(
                out.owned, 0,
                "damage must return manual jump/dodge immediately"
            );
            assert_eq!(out.stick, None);
        }
    }
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::GUARD,
        kirby_assist_core::fighters::native_states::ESCAPE_F,
        kirby_assist_core::fighters::native_states::status::DOWN_STAND,
        kirby_assist_core::fighters::native_states::status::DOWN_STAND_FB,
        kirby_assist_core::fighters::native_states::status::DOWN_STAND_ATTACK,
        kirby_assist_core::fighters::native_states::status::OTTOTTO,
        kirby_assist_core::fighters::native_states::status::OTTOTTO_WAIT,
        kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
    ] {
        let mut tape = InputTimeline::new(sequence("up_special:4"), enemy(0.));
        tape.sample(
            AssistSettings::default(),
            context(0., 0),
            Some(enemy(0.)),
            None,
            0.,
        );
        let out = tape.sample(
            AssistSettings::default(),
            context(1., status),
            Some(enemy(1.)),
            None,
            0.,
        );
        assert!(!tape.finished(), "ordinary state {status:#x}");
        assert_eq!(
            out.requested,
            MAPPER_B
                | if status == kirby_assist_core::fighters::native_states::GUARD {
                    MAPPER_ZR
                } else {
                    0
                }
        );
    }
}
#[test]
fn grounded_damage_interrupts_a_fixed_automatic_grab() {
    use kirby_assist_core::policies::out_of_shield::Context;
    use kirby_assist_core::policies::out_of_shield::OutOfShield;
    for status in [
        kirby_assist_core::fighters::native_states::status::DAMAGE,
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::DOWN_DAMAGE,
        kirby_assist_core::fighters::native_states::status::DAMAGE_FLY_REFLECT_JUMP_BOARD,
    ] {
        let mut assist = OutOfShield::new();
        let mut native = Context {
            object: 1,
            kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
            status: kirby_assist_core::fighters::native_states::status::GUARD,
            motion: 1,
            frame: 0.,
            rate: 1.,
            stopped: false,
            grounded: true,
            position: [0.; 2],
            facing: 1.,
            shield_ready: true,
            can_grab: true,
            can_jump: false,
            can_up_special: false,
            threatened: false,
        };
        let mut targets = [None; 8];
        targets[0] = Some(Target {
            id: 2,
            status: kirby_assist_core::fighters::native_states::GUARD,
            motion: 2,
            frame: 0.,
            rate: 1.,
            position: [20., 0.],
            vulnerable_in: Some(0.),
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            velocity: [0.; 2],
            air_physics: None,
            actionable_in: Some(120.),
        });
        assert_eq!(
            assist
                .sample_standing_grab(true, native, context(0., native.status), targets, None, 22.)
                .requested,
            MAPPER_R | MAPPER_ZR
        );
        native.status = status;
        native.frame = 1.;
        let out = assist.sample_standing_grab(true, native, context(1., status), targets, None, 22.);
        assert_eq!(out.requested, 0);
        assert_eq!(out.owned, 0);
        assert_eq!(out.stick, None);
        assert!(assist.target().is_none());
    }
}
