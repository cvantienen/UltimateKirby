use super::*;

#[test]
fn self_state_gates_keep_ground_requirements_and_unknown_situations() {
    use crate::fighters::native_states::{situation, status};
    let cases = [
        (SelfState::Grounded, status::FALL),
        (SelfState::Standing, status::WAIT),
        (SelfState::Walking, status::WALK),
        (SelfState::Running, status::DASH),
        (SelfState::Running, status::RUN),
        (SelfState::Running, status::TURN_DASH),
        (SelfState::Running, status::TURN_RUN),
        (SelfState::Shielding, status::GUARD_ON),
        (SelfState::Shielding, status::GUARD_DAMAGE),
    ];
    for situation in [situation::GROUND, situation::AIR, situation::CLIFF, -1] {
        let c = GameplayContext {
            situation,
            ..context(0.)
        };
        assert!(SelfState::Any.matches(c));
        assert_eq!(SelfState::Airborne.matches(c), situation == situation::AIR);
        for (state, status) in cases {
            let c = GameplayContext { status, ..c };
            assert_eq!(state.matches(c), situation == situation::GROUND);
        }
        for state in [
            SelfState::Standing,
            SelfState::Walking,
            SelfState::Running,
            SelfState::Shielding,
        ] {
            assert!(!state.matches(GameplayContext {
                status: status::FALL,
                ..c
            }));
        }
    }
}
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::persist;
use crate::sequence_config::Catalog;
use crate::shared::native_input::*;
#[test]
fn excessive_reaction_arguments_are_rejected() {
    assert!(Rule::parse(&":".repeat(crate::sequence_config::MAX_FILE_BYTES as usize)).is_err());
    assert!(Rule::parse("auto_roll:30:10").is_ok());
    assert!(Rule::parse("roll:grounded:0:25:12:any:1:menu:extra").is_err());
}

/// Returns the `sequence` result.
fn sequence(trigger: &str, actions: &str) -> Sequence {
    Catalog::parse(&format!(
        "[yoshi.roll.rule]\nstart_delay=0\nreaction={trigger}\nactions={actions}\n"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
/// Returns the `context` result.
fn context(frame: f32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        status: crate::fighters::native_states::status::WAIT,
        situation: crate::fighters::native_states::situation::GROUND,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        position: [0., 0.],
        safe_ground: [true; 2],
        ..GameplayContext::default()
    }
}
/// Returns the selected target observation.
fn target(frame: f32, x: f32) -> Target {
    Target {
        id: 7,
        status: ESCAPE_F,
        motion: 456,
        frame,
        rate: 1.,
        position: [x, 0.],
        situation: crate::fighters::native_states::situation::GROUND,
        velocity_x: 0.,
        vulnerable_in: Some(0.),
        actionable_in: Some(60.),
    }
}
/// Regression test for `event_identity_requires_matching_motion_status_and_nonrewound_frame`.
#[test]
fn event_identity_requires_matching_motion_status_and_nonrewound_frame() {
    let target = target(5., 1.);
    let track = Track {
        id: target.id,
        status: target.status,
        motion: target.motion,
        frame: target.frame,
        dx: 1.,
        crossed: false,
        used: true,
    };
    assert!(track.continues(&target));
    assert!(track.continues(&Target {
        frame: 6.,
        ..target
    }));
    assert!(!track.continues(&Target {
        frame: 4.,
        ..target
    }));
    assert!(!track.continues(&Target {
        frame: f32::NAN,
        ..target
    }));
    assert!(!track.continues(&Target { id: 8, ..target }));
    assert!(!track.continues(&Target {
        status: ESCAPE_B,
        ..target
    }));
    assert!(!track.continues(&Target {
        motion: 457,
        ..target
    }));
}

/// Regression test for `simple_tracking_retains_consumed_missing_actor_until_status_changes`.
#[test]
fn simple_tracking_retains_consumed_missing_actor_until_status_changes() {
    let mut engine = Engine::default();
    let first = target(5., 1.);
    let mut targets = [None; 8];
    targets[0] = Some(first);
    engine.observe_simple_events(&targets);
    engine.tracks[0].as_mut().unwrap().used = true;

    targets[0] = Some(Target { id: 8, ..first });
    engine.observe_simple_events(&targets);
    assert!(engine
        .tracks
        .iter()
        .flatten()
        .any(|t| t.id == first.id && t.used));

    targets[1] = Some(Target { frame: 6., ..first });
    engine.observe_simple_events(&targets);
    assert!(engine.tracks[1].unwrap().used);

    targets[1] = Some(Target { frame: 1., ..first });
    engine.observe_simple_events(&targets);
    assert!(!engine.tracks[1].unwrap().used);

    engine.tracks[1].as_mut().unwrap().used = true;
    targets[1] = Some(Target { status: 0, ..first });
    engine.observe_simple_events(&targets);
    assert!(!engine.tracks.iter().flatten().any(|t| t.id == first.id));
}
/// Returns the `resolved` result.
fn resolved(s: Sequence) -> Resolved {
    let mut r = Resolved::default();
    r.add(Candidate {
        slot: 0,
        index: 0,
        sequence: s,
    })
    .unwrap();
    r
}
fn settings() -> AssistSettings {
    AssistSettings {
        fighter_kind: 0, // Mario has known Jab 1 and Up-B contact timing.
        ..AssistSettings::default()
    }
}
/// Updates the toggle state from the current button sample and match state.
fn sample(e: &mut Engine, r: &Resolved, c: GameplayContext, t: Target) -> ControllerOutput {
    e.sample(
        true,
        r,
        settings(),
        c,
        [Some(t), None, None, None, None, None, None, None],
        None,
    )
}
/// Regression test for `roll_sequence_in_static_shield_uses_the_real_opponent_clock_from_its_first_sample`.
#[test]
fn roll_sequence_in_static_shield_uses_the_real_opponent_clock_from_its_first_sample() {
    for repeats in [0, 20] {
        let rules = resolved(sequence("roll:shielding:0:20:12:any:1", "wait:2,up_b:1"));
        let mut engine = Engine::default();
        let c = GameplayContext {
            status: crate::fighters::native_states::GUARD,
            motion_frame: 0.0,
            motion_rate: 1.0,
            ..context(0.0)
        };
        // Direct Up-B retains guard through its native shield cancel.
        for (frame, expected) in [0, 0, MAPPER_B | MAPPER_ZR, 0].into_iter().enumerate() {
            let t = target(frame as f32, 5.0);
            let following = Opponent {
                id: t.id,
                status: t.status,
                position: t.position,
                motion: Some(crate::shared::observations::gameplay::MotionTiming {
                    kind: t.motion,
                    frame: t.frame,
                    rate: t.rate,
                    remaining: t.actionable_in,
                }),
                ..Opponent::default()
            };
            let targets = [Some(t), None, None, None, None, None, None, None];
            // Discovery does not yet have a locked follow ID. The target
            // snapshot itself must seed this first frame's native clock.
            let follow = (frame > 0).then_some(following);
            let out = engine.sample(true, &rules, settings(), c, targets, follow);
            assert_eq!(out.requested, expected, "native frame {frame}");
            for _ in 0..repeats {
                let duplicate = engine.sample(
                    true,
                    &rules,
                    settings(),
                    c,
                    targets,
                    Some(following),
                );
                assert_eq!(duplicate.requested, out.requested);
            }
        }
    }
}
#[test]
fn new_spatial_roll_response_replaces_unrelated_follow_but_keeps_matching_live_facts() {
    let rules = resolved(sequence("roll:any:0:20:12:any:1", "face:opponent,wait:2"));
    let selected = target(0., 5.);
    for id in [selected.id, 99] {
        let mut engine = Engine::default();
        let live = Opponent {
            id,
            position: [-5., 0.],
            ..Opponent::default()
        };
        let out = engine.sample(
            true,
            &rules,
            settings(),
            context(0.),
            [Some(selected), None, None, None, None, None, None, None],
            Some(live),
        );
        assert!(engine.committed());
        assert_eq!(engine.target(), Some(selected.id));
        assert_ne!(engine.feedback, Feedback::MissingTarget);
        assert_eq!(
            out.stick,
            Some(if id == selected.id {
                [-0.3, 0.]
            } else {
                [0.; 2]
            })
        );
    }
}

/// Regression test for `different_native_roll_motion_does_not_inherit_the_previous_rolls_used_flag`.
#[test]
fn different_native_roll_motion_does_not_inherit_the_previous_rolls_used_flag() {
    let rules = resolved(sequence("roll:any:0:20:12:any:1", "up_b:1"));
    let mut engine = Engine::default();
    assert_eq!(
        sample(&mut engine, &rules, context(0.0), target(0.0, 5.0)).requested,
        MAPPER_B
    );
    sample(&mut engine, &rules, context(1.0), target(1.0, 5.0));
    let t = Target {
        motion: 789,
        ..target(2.0, 5.0)
    };
    assert_eq!(
        sample(&mut engine, &rules, context(2.0), t).requested,
        MAPPER_B
    );
}
#[test]
fn recovery_rolls_preserve_crossing_and_vulnerability_checks() {
    use crate::fighters::native_states::status;
    for status in [
        ESCAPE_F,
        ESCAPE_B,
        status::PASSIVE_FB,
        status::DOWN_STAND_FB,
    ] {
        let rules = resolved(sequence("roll_cross_vulnerable:any:0:20:12:any:1", "jab:1"));
        let mut engine = Engine::default();
        let first = Target {
            status,
            vulnerable_in: Some(2.),
            ..target(0., 5.)
        };
        assert_eq!(sample(&mut engine, &rules, context(0.), first).requested, 0);
        assert_eq!(engine.feedback, Feedback::Crossing);
        let crossed = Target {
            frame: 1.,
            position: [-5., 0.],
            ..first
        };
        assert_eq!(
            sample(&mut engine, &rules, context(1.), crossed).requested,
            0
        );
        assert_eq!(engine.feedback, Feedback::Invulnerable);
        let vulnerable = Target {
            frame: 2.,
            vulnerable_in: Some(0.),
            ..crossed
        };
        assert_eq!(
            sample(&mut engine, &rules, context(2.), vulnerable).requested,
            MAPPER_A
        );
        assert_eq!(
            sample(
                &mut engine,
                &rules,
                context(3.),
                Target {
                    frame: 3.,
                    ..vulnerable
                }
            )
            .requested,
            0
        );
    }
    let rules = resolved(sequence("roll:any:0:20:12:any:1", "jab:1"));
    for status in [
        status::PASSIVE,
        status::DOWN_STAND,
        status::DOWN_STAND_ATTACK,
    ] {
        assert_eq!(
            sample(
                &mut Engine::default(),
                &rules,
                context(0.),
                Target {
                    status,
                    ..target(0., 5.)
                }
            )
            .requested,
            0
        );
    }
}

#[test]
fn reaction_shield_retention_requires_a_grounded_observation() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:1,up_air:3"));
    for situation in [crate::fighters::native_states::situation::GROUND,
        crate::fighters::native_states::situation::AIR] {
        let mut engine = Engine::default();
        let targets = [Some(target(0., 5.)), None, None, None, None, None, None, None];
        let first = engine.sample_simple_ready(true, &rules, settings(),
            GameplayContext { can_act: true, ..context(0.) }, targets, None, [true; 3]);
        assert_ne!(first.requested & MAPPER_A, 0);
        let c = GameplayContext {
            situation,
            status: crate::fighters::native_states::status::GUARD,
            ..context(1.)
        };
        let out = engine.sample_simple_ready(true, &rules, settings(),
            c, targets, None, [false; 3]);
        assert_ne!(out.requested & MAPPER_A, 0);
        assert_eq!(out.requested & MAPPER_ZR != 0,
            situation == crate::fighters::native_states::situation::GROUND);
    }
}

#[test]
fn airborne_reactions_buffer_only_compatible_fresh_tapes_and_cancel_on_new_hit() {
    use crate::fighters::native_states::situation;
    use crate::fighters::native_states::status;
    for (actions, ground_only, accepted) in [
        ("nair:3", false, true),
        ("up_b:3", false, false),
        ("grab:1", false, false),
        ("nair:3", true, false),
    ] {
        let mut seq = sequence("auto_roll:20:12", actions);
        seq.ground_only = ground_only;
        let rules = resolved(seq);
        let mut engine = Engine::default();
        let c = GameplayContext {
            status: status::DAMAGE_FALL,
            situation: situation::AIR,
            can_air_attack: true,
            ..context(0.)
        };
        let targets = [
            Some(target(0., 5.)),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let readiness = simple_readiness(rules.simple_starts(), c, &targets, || false);
        let out = engine.sample_simple_ready(
            true,
            &rules,
            settings(),
            c,
            targets,
            None,
            readiness,
        );
        assert_eq!(
            out.requested & (MAPPER_A | MAPPER_B) != 0,
            accepted,
            "{actions}, ground_only {ground_only}"
        );
        let stunned = GameplayContext {
            can_air_attack: false,
            motion_frame: 1.,
            ..c
        };
        assert_eq!(
            engine
                .sample_simple_ready(
                    true,
                    &rules,
                    settings(),
                    stunned,
                    targets,
                    Some(target(1., 5.).opponent(situation::GROUND, None)),
                    [false; 3]
                )
                .requested,
            0
        );
    }
}

#[test]
fn reliability_unrelated_noncombat_follow_does_not_consume_available_reaction() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4"));
    let mut engine = Engine::default();
    let t = target(0.0, 5.0);
    let targets = [Some(t), None, None, None, None, None, None, None];
    let unrelated = Opponent { id: 8, status: crate::fighters::native_states::status::DEAD, ..Default::default() };
    let output = engine.sample_simple_ready(true, &rules, settings(), context(0.0), targets, Some(unrelated), [true; 3]);
    assert_ne!(output.requested & MAPPER_A, 0);
    assert_eq!(engine.target, Some(t.id));
    let locked_dead = Opponent { id: t.id, ..unrelated };
    assert_ne!(engine.sample_simple_ready(true, &rules, settings(), context(1.0), targets, Some(locked_dead), [true; 3]).requested & MAPPER_A, 0);
    assert!(engine.plan.is_some());
}

#[test]
fn reliability_suppressed_unattempted_event_can_start_but_cancelled_tape_cannot_restart() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4"));
    let mut engine = Engine::default();
    let t = target(0., 5.);
    let targets = [Some(t), None, None, None, None, None, None, None];
    let settings = settings();
    assert_eq!(engine.sample_simple_ready(false, &rules, settings, context(0.), targets, None, [true; 3]).owned, 0);
    assert!(!engine.tracks[0].unwrap().used);
    engine.suspend();
    assert_ne!(engine.sample_simple_ready(true, &rules, settings, context(1.), targets, None, [true; 3]).requested & MAPPER_A, 0);
    engine.suspend();
    assert_eq!(engine.sample_simple_ready(true, &rules, settings, context(2.), targets, None, [true; 3]).owned, 0);
    assert!(engine.tracks[0].unwrap().used);
}

#[test]
fn reliability_unattempted_event_expires_when_observed_missing_or_ended() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4"));
    for next in [None, Some(Target { status: 0, ..target(1., 5.) })] {
        let mut engine = Engine::default();
        let targets = [Some(target(0., 5.)), None, None, None, None, None, None, None];
        engine.sample_simple_ready(false, &rules, settings(), context(0.), targets, None, [true; 3]);
        engine.sample_simple_ready(false, &rules, settings(), context(1.), [next, None, None, None, None, None, None, None], None, [true; 3]);
        assert!(engine.tracks.iter().all(Option::is_none));
    }
}

#[test]
fn reliability_literal_reaction_tail_survives_missing_follow_and_does_not_retime_gap() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4,b:1"));
    let mut engine = Engine::default();
    let targets = [Some(target(0., 5.)), None, None, None, None, None, None, None];
    let settings = settings();
    assert_ne!(engine.sample_simple_ready(true, &rules, settings, context(0.), targets, None, [true; 3]).requested & MAPPER_A, 0);
    assert_ne!(engine.sample_simple_ready(true, &rules, settings, context(2.), [None; 8], None, [false; 3]).requested & MAPPER_A, 0);
    let out = engine.sample_simple_ready(true, &rules, settings, context(5.), [None; 8], None, [false; 3]);
    assert_eq!(out.requested & MAPPER_B, 0);
    assert!(!engine.committed());
}

#[test]
fn reliability_pending_up_b_receipt_still_requires_locked_follow() {
    let rules = resolved(sequence("auto_roll:20:12", "up_b:1,jab:4"));
    let mut engine = Engine::default();
    let targets = [Some(target(0., 5.)), None, None, None, None, None, None, None];
    let c = GameplayContext { can_act: true, ..context(0.) };
    assert_ne!(engine.sample_simple_ready(true, &rules, settings(), c, targets, None, [true; 3]).requested & MAPPER_B, 0);
    engine.attempted_up_special(0, 7);
    engine.mapped_up_special(0, 7);
    assert!(engine.up_b_receipt_pending());
    let out = engine.sample_simple_ready(true, &rules, settings(), GameplayContext { motion_frame: 1., ..c }, [None; 8], None, [false; 3]);
    assert_eq!(out.owned, 0);
    assert!(!engine.committed());
}

#[test]
fn reliability_spatial_reaction_still_requires_locked_follow() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:1,opponent_input:a:1:0:4"));
    let mut engine = Engine::default();
    let targets = [Some(target(0., 5.)), None, None, None, None, None, None, None];
    engine.sample_simple_ready(true, &rules, settings(), context(0.), targets, None, [true; 3]);
    let out = engine.sample_simple_ready(true, &rules, settings(), context(1.), [None; 8], None, [false; 3]);
    assert_eq!(out.owned, 0);
    assert_eq!(engine.feedback, Feedback::MissingTarget);
    assert!(!engine.committed());
}

#[test]
fn automatic_recovery_rolls_rearm_without_confusing_getup_attacks() {
    use crate::fighters::native_states::status;
    let rules = resolved(sequence("auto_roll:20:12", "jab:1"));
    let mut engine = Engine::default();
    for (frame, status, expected) in [
        (0., status::PASSIVE_FB, MAPPER_A),
        (1., status::PASSIVE_FB, 0),
        (2., status::DOWN_STAND_ATTACK, 0),
        (3., status::DOWN_STAND_FB, MAPPER_A),
        (4., status::DOWN_STAND_FB, 0),
        (5., status::PASSIVE, 0),
        (6., status::DOWN_STAND, 0),
    ] {
        let target = Target {
            status,
            ..target(frame, 5.)
        };
        let targets = [Some(target), None, None, None, None, None, None, None];
        let readiness = simple_readiness(rules.simple_starts(), context(frame), &targets, || false);
        assert_eq!(
            readiness[0],
            matches!(status, status::PASSIVE_FB | status::DOWN_STAND_FB)
        );
        assert_eq!(
            engine
                .sample_simple_ready(
                    true,
                    &rules,
                    settings(),
                    context(frame),
                    targets,
                    None,
                    readiness
                )
                .requested,
            expected
        );
    }
}

/// Regression test for `reaction_persists_roundtrip_and_disabling_replaces_old_metadata`.
#[test]
fn reaction_persists_roundtrip_and_disabling_replaces_old_metadata() {
    let src="[yoshi.roll.rule]\nstart_delay=0\nactions=jab:4\n[kirby.roll.keep]\nstart_delay=0\nactions=grab\n";
    let seq = sequence("roll:grounded:2:20:12:front:2", "face:opponent,grab");
    let saved = persist::update(src, 5, PresetSlot::Roll, "rule", seq, false).unwrap();
    assert_eq!(Catalog::parse(&saved).unwrap().entries()[0].sequence, seq);
    let mut disabled = seq;
    disabled.reaction = Rule::default();
    let off = persist::update(&saved, 5, PresetSlot::Roll, "rule", disabled, false).unwrap();
    assert!(!off.contains("reaction ="));
    assert!(off.ends_with("[kirby.roll.keep]\nstart_delay=0\nactions=grab\n"));
}
/// Regression test for `invalid_rules_and_more_than_eight_are_rejected`.
#[test]
fn invalid_rules_and_more_than_eight_are_rejected() {
    for s in [
        "roll:any:20:10:12:any:1",
        "roll:any:0:NaN:12:any:1",
        "roll:any:0:20:12:any:0",
        "roll:wat:0:20:12:any:1",
    ] {
        assert!(Rule::parse(s).is_err());
    }
    let mut src = String::new();
    for i in 0..9 {
        src.push_str(&format!(
            "[yoshi.roll.r{i}]\nstart_delay=0\nreaction=roll:any:0:20:12:any:1\nactions=jab:4\n"
        ));
    }
    assert!(Catalog::parse(&src)
        .unwrap()
        .validate(&FighterProfiles::default())
        .is_err());
    assert!(validate_response(sequence("roll:any:0:20:12:any:1", "walk:ledge:8:50%")).is_err());
}
/// Regression test for `one_attempt_per_roll_and_new_roll_rearms`.
#[test]
fn scoped_regression_roll_dispatch_ignores_automatic_event_recipes() {
    for trigger in Trigger::AUTO_EVENTS {
        let mut r = resolved(sequence(&format!("{}:20:12", trigger.token()), "a:1"));
        let mut e = Engine::default();
        assert_eq!(sample(&mut e, &r, context(0.), target(0., 5.)).requested, 0);
        assert!(!e.committed());
        r.add(Candidate {
            slot: 0,
            index: 1,
            sequence: sequence("roll:any:0:20:12:any:2", "up_b:1"),
        })
        .unwrap();
        assert_eq!(
            sample(&mut e, &r, context(1.), target(1., 5.)).requested,
            MAPPER_B
        );
    }
}

#[test]
fn unverified_or_late_contact_does_not_spend_reaction_event() {
    for trigger in ["auto_roll:20:12", "roll:any:0:20:12:any:1"] {
        for rejected in [
            Target { actionable_in: None, ..target(0., 5.) },
            Target { vulnerable_in: None, ..target(0., 5.) },
            Target { actionable_in: Some(1.), ..target(0., 5.) },
        ] {
            let rules = resolved(sequence(trigger, "a:3"));
            let mut engine = Engine::default();
            let automatic = trigger.starts_with("auto_");
            let observe = |engine: &mut Engine, c, t| {
                if automatic {
                    engine.sample_simple_ready(true, &rules, settings(), c,
                        [Some(t), None, None, None, None, None, None, None], None, [true; 3])
                } else {
                    sample(engine, &rules, c, t)
                }
            };
            let out = observe(&mut engine, context(0.), rejected);
            assert_eq!(out.owned, 0, "{trigger}");
            assert!(!engine.committed());
            assert!(!engine.tracks[0].unwrap().used);
            assert_ne!(observe(&mut engine, context(1.), target(1., 5.)).requested & MAPPER_A, 0);
            assert!(engine.committed());
            assert!(engine.tracks[0].unwrap().used);
            engine.cancel();
            assert_ne!(observe(&mut engine, context(2.), target(0., 5.)).requested & MAPPER_A, 0);
        }
    }
}

#[test]
fn nonoffensive_tape_does_not_require_known_contact() {
    let rules = resolved(sequence("auto_roll:20:12", "wait:3"));
    let mut engine = Engine::default();
    let t = Target { vulnerable_in: None, actionable_in: None, ..target(0., 5.) };
    engine.sample_simple_ready(true, &rules, settings(), context(0.),
        [Some(t), None, None, None, None, None, None, None], None, [true; 3]);
    assert!(engine.committed());
    assert!(engine.tracks[0].unwrap().used);
}

#[test]
fn ambiguous_attack_recipes_abstain_without_spending_reaction_event() {
    for actions in ["input:a:0.4:0:1", "input:a:1:1:3", "opponent_input:a+b:1:0:4", "cstick"] {
        for trigger in ["auto_roll:20:12", "roll:any:0:20:12:any:1"] {
            let mut seq = sequence(trigger, if actions == "cstick" { "a:1" } else { actions });
            if actions == "cstick" {
                seq.actions[0] = Action::CStick { stick: [1., 1.], frames: 1 };
            }
            let rules = resolved(seq);
            let mut engine = Engine::default();
            let out = if trigger.starts_with("auto_") {
                engine.sample_simple_ready(true, &rules, settings(), context(0.),
                    [Some(target(0., 5.)), None, None, None, None, None, None, None], None, [true; 3])
            } else {
                sample(&mut engine, &rules, context(0.), target(0., 5.))
            };
            assert_eq!(out.owned, 0, "{trigger}: {actions}");
            assert!(!engine.committed());
            assert!(!engine.tracks[0].unwrap().used);
        }
    }
}

#[test]
fn one_attempt_per_roll_and_new_roll_rearms() {
    let r = resolved(sequence("roll:any:0:20:12:any:1", "jab:1"));
    let mut e = Engine::default();
    assert_eq!(
        sample(&mut e, &r, context(1.), target(1., 5.)).requested,
        MAPPER_A
    );
    sample(&mut e, &r, context(2.), target(2., 5.));
    assert_eq!(sample(&mut e, &r, context(3.), target(3., 5.)).requested, 0);
    assert_eq!(
        sample(&mut e, &r, context(4.), target(0., 5.)).requested,
        MAPPER_A
    );
}
/// Regression test for `crossing_survives_exact_zero_and_priority_chooses_the_first_match`.
#[test]
fn crossing_survives_exact_zero_and_priority_chooses_the_first_match() {
    let r = resolved(sequence("roll_cross:any:0:20:12:any:1", "jab:4"));
    let mut e = Engine::default();
    assert_eq!(sample(&mut e, &r, context(1.), target(1., 4.)).requested, 0);
    sample(&mut e, &r, context(2.), target(2., 0.));
    assert_eq!(
        sample(&mut e, &r, context(3.), target(3., -3.)).requested,
        MAPPER_A
    );
    let mut r = resolved(sequence("roll:any:0:20:12:any:5", "jab:4"));
    r.add(Candidate {
        slot: 0,
        index: 1,
        sequence: sequence("roll:any:0:20:12:any:1", "up_b:4"),
    })
    .unwrap();
    assert_eq!(
        sample(&mut Engine::default(), &r, context(1.), target(1., 5.)).requested,
        MAPPER_B
    );
}
/// Regression test for `filters_wait_for_native_vulnerability_and_cancel_never_replays`.
#[test]
fn filters_wait_for_native_vulnerability_and_cancel_never_replays() {
    let r = resolved(sequence("roll_vulnerable:walking:3:10:5:front:1", "jab:4"));
    let mut e = Engine::default();
    let mut c = context(1.);
    assert_eq!(sample(&mut e, &r, c, target(1., 5.)).requested, 0);
    assert_eq!(e.feedback, Feedback::State);
    c.status = crate::fighters::native_states::status::WALK;
    c.motion_frame = 2.;
    let mut t = target(2., 5.);
    t.vulnerable_in = Some(2.);
    assert_eq!(sample(&mut e, &r, c, t).requested, 0);
    assert_eq!(e.feedback, Feedback::Invulnerable);
    c.motion_frame = 3.;
    assert_eq!(sample(&mut e, &r, c, target(3., 5.)).requested, MAPPER_A);
    e.cancel();
    c.motion_frame = 4.;
    assert_eq!(sample(&mut e, &r, c, target(4., 5.)).requested, 0);
}
/// Regression test for `spatial_response_requires_fresh_target_and_no_new_plan_starts_in_stop`.
#[test]
fn spatial_response_requires_fresh_target_and_no_new_plan_starts_in_stop() {
    let r = resolved(sequence(
        "roll:any:0:20:12:any:1",
        "face:opponent,wait:5,face:opponent",
    ));
    let mut e = Engine::default();
    let mut c = context(1.);
    c.stopped = true;
    assert_eq!(sample(&mut e, &r, c, target(1., 5.)).requested, 0);
    assert!(!e.committed());
    c.stopped = false;
    sample(&mut e, &r, c, target(1., 5.));
    assert!(e.committed());
    c.motion_frame = 2.;
    sample(&mut e, &r, c, target(2., 5.));
    assert!(!e.committed());
    assert_eq!(e.feedback, Feedback::MissingTarget);
}

#[test]
fn unverified_first_actor_does_not_hide_a_later_known_opening() {
    let rules = resolved(sequence("auto_roll:20:12", "a:3"));
    let unknown = Target { actionable_in: None, ..target(0., 5.) };
    let known = Target { id: 8, ..target(0., 6.) };
    let mut engine = Engine::default();
    let out = engine.sample_simple_ready(true, &rules, settings(), context(0.),
        [Some(unknown), Some(known), None, None, None, None, None, None], None, [true; 3]);
    assert_ne!(out.requested & MAPPER_A, 0);
    assert_eq!(engine.target(), Some(known.id));
    assert!(!engine.tracks[0].unwrap().used);
}
