//! Shield release is shared by every file-authored sequence consumer.
use crate::support::grounded_context;
use crate::support::FIXTURE_NAME;
use crate::support;

use kirby_assist_core::assistance::defense_response::Response;
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
use kirby_assist_core::assistance::ledge_trap::InputTimeline;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::sequence_config::Catalog;

#[test]
fn ledge_attack_rear_crossup_cancels_guard_on_recovery() {
    use kirby_assist_core::fighters::native_states::status;
    let response = sequence("shield_until_block:50,if_facing_opponent,grab,else_facing,opponent_input:a+x:0:0:1,end_facing");
    let mut enemy = Opponent { id: 2, status: status::CLIFF_ATTACK, position: [81.7, 0.], ..Default::default() };
    let mut tape = InputTimeline::new(response, enemy);
    for tick in 342..=382 {
        let (status, frame) = match tick {
            342 => (status::WAIT, 0),
            343..=357 => (status::GUARD_ON, tick - 343),
            358..=364 => (status::GUARD, 15),
            365..=381 => (status::GUARD_DAMAGE, (tick - 372).max(0) * 2),
            _ => (status::GUARD, 20),
        };
        let mut own = grounded_context(status, frame as f32);
        own.stopped = (365..=372).contains(&tick);
        own.position[0] = if tick < 373 { 77.16 } else { 73.73 };
        own.motion_rate = if status == status::GUARD_DAMAGE { 2. } else { 1. };
        if tick >= 381 { enemy.position[0] = 72.59; }
        let out = tape.sample(support::fixture_settings(), own, Some(enemy), None, 0.);
        if tick < 382 {
            assert_ne!(out.requested & MAPPER_ZR, 0, "{tick} {:?}", tape.completion_reason());
        } else {
            assert_ne!(out.requested & MAPPER_A, 0, "{:?}", tape.completion_reason());
            assert_ne!(out.requested & SEQUENCE_JUMP_BUTTONS, 0);
        }
    }
}

fn sequence(actions: &str) -> kirby_assist_core::sequence_config::Sequence {
    Catalog::parse_toml(&format!(
        "[{FIXTURE_NAME}.attack.test]\nstart_delay=0\ntimeout=60\nactions='{actions}'\n"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
#[test]
fn block_to_down_smash_releases_shield_then_buffers_during_guard_off_with_full_duration() {
    let mut t = InputTimeline::new(
        sequence("shield_until_block:30,down_smash:4"),
        Opponent::default(),
    );
    let sample = |t: &mut InputTimeline, status, frame| {
        t.sample(
            support::fixture_settings(),
            grounded_context(status, frame),
            None,
            None,
            0.,
        )
    };
    assert_eq!(
        sample(&mut t, kirby_assist_core::fighters::native_states::GUARD, 0.).requested,
        MAPPER_ZR
    );
    assert_eq!(
        sample(&mut t, kirby_assist_core::fighters::native_states::GUARD_DAMAGE, 1.).requested,
        MAPPER_ZR
    );
    for (status, frame) in [
        (kirby_assist_core::fighters::native_states::GUARD, 2.),
        (kirby_assist_core::fighters::native_states::GUARD_OFF, 3.),
        (kirby_assist_core::fighters::native_states::GUARD_OFF, 4.),
    ] {
        let o = sample(&mut t, status, frame);
        assert_eq!(
            o.requested,
            if status == kirby_assist_core::fighters::native_states::GUARD_OFF {
                MAPPER_A
            } else {
                0
            }
        );
        assert_eq!(
            o.stick,
            Some(if status == kirby_assist_core::fighters::native_states::GUARD_OFF {
                [0., -1.]
            } else {
                [0.; 2]
            })
        );
        assert_eq!(t.right_stick(), [0.; 2]);
        assert!(!t.finished());
    }
    for frame in 5..9 {
        let o = sample(&mut t, 0, frame as f32);
        assert_eq!(o.requested, MAPPER_A);
        assert_eq!(o.stick, Some([0., -1.]));
    }
    assert_eq!(sample(&mut t, 0, 9.).requested, 0);
    assert!(t.finished());
}
#[test]
fn spacing_yields_through_neutral_drop_and_the_first_buffered_attack() {
    use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_OFF};
    let mut owner = ActionOwnership::new();
    let mut tape = InputTimeline::new(sequence("down_smash:2"), Opponent::default());
    let spacing = Intent { owner: Owner::Spacing, present: true, committed: false };
    for (frame, status) in [GUARD, GUARD, GUARD_OFF, GUARD_OFF].into_iter().enumerate() {
        assert_eq!(owner.set_l_mode_hold(Some(Owner::Spacing)), None);
        owner.set_shielding(status == GUARD);
        assert!(owner.allows(Owner::OutOfShield), "frame {frame}");
        let out = tape.sample(support::fixture_settings(), grounded_context(status, frame as f32), None, None, 0.);
        assert_eq!(out.requested, if status == GUARD { 0 } else { MAPPER_A });
        let punish = Intent { owner: Owner::OutOfShield, present: out.owned != 0, committed: true };
        assert_eq!(owner.select(true, &[spacing, punish]), Some(Owner::OutOfShield));
        assert!(!owner.protected(Owner::OutOfShield));
    }
    owner.release(Owner::OutOfShield);
    assert!(!owner.allows(Owner::OutOfShield));
    assert_eq!(owner.select(true, &[spacing]), Some(Owner::Spacing));
}

#[test]
fn direct_oos_inputs_do_not_gain_an_extra_release_frame() {
    for (action, button) in [
        ("input:r:0:0:4", MAPPER_R),
        ("up_special:4", MAPPER_B),
        ("up_smash:4", MAPPER_A),
        ("short_hop:1", MAPPER_X),
        ("input:zl:0:0:1", MAPPER_ZL),
    ] {
        let mut t = InputTimeline::new(
            sequence(&format!("shield_until_block:30,{action}")),
            Opponent::default(),
        );
        assert_eq!(
            t.sample(
                support::fixture_settings(),
                grounded_context(kirby_assist_core::fighters::native_states::GUARD, 0.),
                None,
                None,
                0.,
            )
            .requested,
            MAPPER_ZR,
            "{action}: initial shield"
        );
        assert_eq!(
            t.sample(
                support::fixture_settings(),
                grounded_context(kirby_assist_core::fighters::native_states::GUARD_DAMAGE, 1.),
                None,
                None,
                0.,
            )
            .requested,
            MAPPER_ZR,
            "{action}: shield hit"
        );
        let o = t.sample(
            support::fixture_settings(),
            GameplayContext {
                can_grab: true,
                ..grounded_context(kirby_assist_core::fighters::native_states::GUARD, 2.)
            },
            None,
            None,
            0.,
        );
        assert_eq!(o.requested & button, button, "{action}");
        assert_eq!(o.requested & MAPPER_ZR,MAPPER_ZR,"{action}: direct grab, special, up-smash and jump keep guard through native OOS cancellation");
    }
}
#[test]
fn automatic_attacks_buffer_after_shield_release_without_spending_their_hold() {
    for action in ["down_smash:4", "side_special:4", "cstick:0:-1:4"] {
        let mut t = InputTimeline::new(sequence(action), Opponent::default());
        t.allow_continuous_progress();
        let sample = |t: &mut InputTimeline, status, frame| {
            t.sample(
                support::fixture_settings(),
                grounded_context(status, frame),
                None,
                None,
                0.,
            )
        };
        let released = sample(&mut t, kirby_assist_core::fighters::native_states::GUARD, 0.);
        assert_eq!(released.requested, 0, "{action}");
        assert_eq!(released.stick, Some([0.; 2]));
        let buffered = sample(&mut t, kirby_assist_core::fighters::native_states::GUARD_OFF, 1.);
        assert_ne!(buffered.requested, 0, "{action}");
        assert_eq!(buffered.requested & SEQUENCE_GUARD_INPUTS, 0, "{action}");
        for frame in [1., 2., 5., 10.] {
            assert_eq!(
                sample(&mut t, kirby_assist_core::fighters::native_states::GUARD_OFF, frame),
                buffered,
                "{action}: recovery and duplicate polls preserve the buffered input"
            );
            assert!(!t.finished());
        }
        for frame in 11..15 {
            assert_eq!(sample(&mut t, 0, frame as f32), buffered, "{action}");
        }
        assert_eq!(sample(&mut t, 0, 15.).requested, 0, "{action}");
        assert!(t.finished());
    }
}

#[test]
fn automatic_smash_reset_keeps_guard_only_for_a_direct_cancel() {
    use kirby_assist_core::assistance::reaction_rules::{simple_readiness, Engine};
    use kirby_assist_core::fighters::native_states::status::{ESCAPE_AIR, ESCAPE_F, GUARD, GUARD_OFF};
    for (event, status, axis, guard) in [
        ("auto_air_dodge", ESCAPE_AIR, 1., MAPPER_ZR),
        ("auto_roll", ESCAPE_F, -1., 0),
    ] {
        let recipe = support::reaction_sequence(
            &format!("{event}:20:12"), &format!("input:none:0:0:1,input:a:0:{axis}:1"),
        );
        let rules = support::auto_react_rules(recipe);
        let mut engine = Engine::default();
        let mut sample = |own, frame| {
            let mut target = support::stationary_target(status, [10., 0.], frame);
            if status == ESCAPE_AIR {
                target.situation = kirby_assist_core::fighters::native_states::situation::AIR;
            }
            let targets = support::single_target(target);
            let context = grounded_context(own, frame);
            // Only the down smash needs a shield drop. Up smash has its own transition.
            let ready = simple_readiness(rules.simple_starts(), context, &targets, || guard == 0);
            engine.sample_simple_ready(
                true, &rules, support::fixture_settings(), context, targets,
                Some(target.opponent(target.situation, None)), ready,
            )
        };
        let reset = sample(GUARD, 0.);
        assert_eq!(reset.requested, guard, "{event}");
        assert_eq!(reset.stick, Some([0.; 2]));
        assert_eq!(sample(GUARD, 0.), reset);
        let strike = sample(if guard == 0 { GUARD_OFF } else { GUARD }, 1.);
        assert_eq!(strike.requested, guard | MAPPER_A);
        assert_eq!(strike.stick, Some([0., axis]));
    }
}

#[test]
fn every_auto_react_event_buffers_down_smash_but_keeps_up_smash_immediate() {
    use kirby_assist_core::assistance::reaction_rules::Engine;
    for (event, status) in [
        ("auto_roll", kirby_assist_core::fighters::native_states::ESCAPE_F),
        ("auto_spot_dodge", kirby_assist_core::fighters::native_states::ESCAPE),
        (
            "auto_air_dodge",
            kirby_assist_core::fighters::native_states::ESCAPE_AIR,
        ),
    ] {
        for (action, first) in [("down_smash:1", 0), ("up_smash:1", MAPPER_A | MAPPER_ZR)] {
            let mut s = sequence(action);
            s.reaction =
                kirby_assist_core::assistance::reaction_rules::Rule::parse(&format!("{event}:30:12")).unwrap();
            let rules = support::auto_react_rules(s);
            let target = support::stationary_target(status, [10., 0.], 0.);
            let mut engine = Engine::default();
            let out = engine.sample_simple_ready(
                true,
                &rules,
                support::fixture_settings(),
                grounded_context(kirby_assist_core::fighters::native_states::GUARD, 0.),
                [Some(target), None, None, None, None, None, None, None],
                None,
                [true; 3],
            );
            assert_eq!(out.requested, first, "{event}, {action}");
            if first == 0 {
                let out = engine.sample_simple_ready(
                    true,
                    &rules,
                    support::fixture_settings(),
                    grounded_context(kirby_assist_core::fighters::native_states::GUARD_OFF, 1.),
                    [None; 8],
                    Some(Opponent {
                        id: 2,
                        status,
                        position: [10., 0.],
                        ..Default::default()
                    }),
                    [false; 3],
                );
                assert_eq!(out.requested, MAPPER_A, "{event}");
                assert_eq!(out.stick, Some([0., -1.]));
                assert!(engine.committed());
            }
        }
    }
}

#[test]
fn automatic_buffer_does_not_feed_attacks_into_shieldstun_or_shield_hold() {
    let mut t = InputTimeline::new(sequence("down_smash:1"), Opponent::default());
    t.allow_continuous_progress();
    for (status, frame, requested) in [
        (kirby_assist_core::fighters::native_states::GUARD, 0., 0),
        (kirby_assist_core::fighters::native_states::GUARD_OFF, 1., MAPPER_A),
        (kirby_assist_core::fighters::native_states::GUARD_DAMAGE, 2., 0),
        (kirby_assist_core::fighters::native_states::GUARD, 3., 0),
        (kirby_assist_core::fighters::native_states::GUARD_OFF, 4., MAPPER_A),
        (0, 5., MAPPER_A),
        (0, 6., 0),
    ] {
        let out = t.sample(
            support::fixture_settings(),
            grounded_context(status, frame),
            None,
            None,
            0.,
        );
        assert_eq!(out.requested, requested, "status {status}, frame {frame}");
        assert_eq!(out.requested & SEQUENCE_GUARD_INPUTS, 0);
        if status == kirby_assist_core::fighters::native_states::GUARD_OFF {
            let stopped = t.sample(
                support::fixture_settings(),
                GameplayContext {
                    stopped: true,
                    status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
                    ..grounded_context(status, frame)
                },
                None,
                None,
                0.,
            );
            assert_eq!(stopped.requested, 0);
            assert_eq!(stopped.stick, Some([0.; 2]));
        }
    }
    assert!(t.finished());
}

#[test]
fn automatic_reaction_and_defense_keep_shield_handoff_across_observation_gaps() {
    use kirby_assist_core::assistance::reaction_rules::{Engine, Rule};
    use kirby_assist_core::shared::observations::gameplay::ObservedOpponent;
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_OFF, ESCAPE};
    let mut s = sequence("down_smash:4");
    s.reaction = Rule::parse("auto_spot_dodge:30:12").unwrap();
    let rules = support::auto_react_rules(s);
    let target = ObservedOpponent {
        id: 2, status: ESCAPE, motion: 2, frame: 0., rate: 1.,
        position: [10., 0.], situation: 0, velocity: [0.; 2], air_physics: None,
        vulnerable_in: Some(0.), actionable_in: Some(120.),
    };
    let enemy = target.opponent(0, Some(120.));
    let mut engine = Engine::default();
    let mut defense = Response::new();
    assert!(defense.start_sequence(s, GameplayContext {
        can_act: true, ..grounded_context(GUARD, 0.)
    }, enemy));
    for (status, frame, requested) in [
        (GUARD, 0., 0), (GUARD_OFF, 1., MAPPER_A),
        (GUARD_OFF, 5., MAPPER_A), (0, 6., MAPPER_A),
        (0, 7., MAPPER_A), (0, 8., MAPPER_A), (0, 9., MAPPER_A),
        (0, 10., 0),
    ] {
        let c = grounded_context(status, frame);
        let reaction = engine.sample_simple_ready(true, &rules, support::fixture_settings(), c,
            [Some(target), None, None, None, None, None, None, None], Some(enemy), [true; 3]);
        let response = defense.sample(true, support::fixture_settings(), c, Some(enemy));
        for out in [reaction, response] {
            assert_eq!(out.requested, requested, "status {status}, frame {frame}");
            if requested != 0 { assert_eq!(out.stick, Some([0., -1.])); }
        }
    }
    assert!(!engine.committed());
    assert_eq!(defense.target(), None);
}

#[test]
fn shared_response_and_movement_cannot_feed_directions_into_shield() {
    for action in [
        "down_smash:4",
        "side_special:4",
        "run:opponent:5",
        "drift:opponent:1:4",
        "cstick:0:-1:4",
    ] {
        let s = sequence(action);
        let enemy = Opponent {
            id: 2,
            position: [10., 0.],
            ..Default::default()
        };
        let mut r = Response::new();
        assert!(r.start_sequence(s,
            GameplayContext { can_act: true,
                ..grounded_context(kirby_assist_core::fighters::native_states::GUARD, 0.) }, enemy));
        for (status, frame) in [
            (kirby_assist_core::fighters::native_states::GUARD, 0.),
            (kirby_assist_core::fighters::native_states::GUARD_OFF, 1.),
        ] {
            let o = r.sample(
                true,
                support::fixture_settings(),
                grounded_context(status, frame),
                Some(enemy),
            );
            let buffers = status == kirby_assist_core::fighters::native_states::GUARD_OFF
                && matches!(action, "down_smash:4" | "side_special:4" | "cstick:0:-1:4");
            assert_eq!(o.requested != 0, buffers, "{action}");
            assert_eq!(o.requested & SEQUENCE_GUARD_INPUTS, 0, "{action}");
            if !buffers {
                assert_eq!(o.stick, Some([0.; 2]));
                assert_eq!(r.right_stick(), Some([0.; 2]));
            }
        }
    }
}
