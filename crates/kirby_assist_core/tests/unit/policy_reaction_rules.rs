use super::*;
use crate::fighters::native_states::{ESCAPE_F, ESCAPE_B};

use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::sequence_config::persist;
use crate::sequence_config::Catalog;
use crate::shared::native_input::*;
#[test]
fn excessive_reaction_arguments_are_rejected() {
    assert!(Rule::parse(&":".repeat(crate::sequence_config::MAX_FILE_BYTES as usize)).is_err());
    assert!(Rule::parse("auto_roll:30:10").is_ok());
    assert!(Rule::parse("roll:grounded:0:25:12:any:1:menu:extra").is_err());
}

fn sequence(trigger: &str, actions: &str) -> Sequence {
    Catalog::parse(&format!(
        "[yoshi.auto_react.rule]\nstart_delay=0\nreaction={trigger}\nactions={actions}\n"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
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
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: Some(0.),
        actionable_in: Some(60.),
    }
}
#[test]
fn event_identity_requires_matching_motion_status_and_nonrewound_frame() {
    let target = target(5., 1.);
    let track = Track {
        id: target.id,
        status: target.status,
        motion: target.motion,
        frame: target.frame,
        rate: target.rate,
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

#[test]
fn missing_track_retention_preserves_selected_and_consumed_order() {
    let consumed = Track { id: 1, status: 10, motion: 1, frame: 2., rate: 1., used: true };
    let selected = Track { id: 2, used: false, ..consumed };
    let untouched = Track { id: 3, ..selected };
    let old = [consumed, selected, untouched];
    let mut tracks = [None; 3];
    retain_missing(&mut tracks, old, std::iter::empty(), |t| t.used || t.id == 2);
    assert_eq!(tracks.map(|t| t.map(|t| t.id)), [Some(1), Some(2), None]);

    let mut changed = [None; 3];
    retain_missing(&mut changed, old, [(1, 11)].into_iter(), |t| t.used || t.id == 2);
    assert_eq!(changed.map(|t| t.map(|t| t.id)), [Some(2), None, None]);

    let mut replacement = [Some(Track { status: 12, ..consumed }), None];
    retain_missing(&mut replacement, old, std::iter::empty(), |t| t.used || t.id == 2);
    assert_eq!(replacement[0].unwrap().status, 12);
    assert_eq!(replacement[1].unwrap().id, 2);

    let mut full = [Some(untouched)];
    retain_missing(&mut full, old, std::iter::empty(), |t| t.used || t.id == 2);
    assert_eq!(full[0].unwrap().id, 3);
}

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
    engine.observe_statuses(&[Some((first.id, -1))]);
    targets[1] = Some(Target { status: -1, ..first });
    engine.observe_simple_events(&targets);
    targets[1] = Some(first);
    engine.observe_simple_events(&targets);
    assert!(engine.tracks[1].unwrap().used);
    targets[1] = Some(Target { status: 0, ..first });
    engine.observe_simple_events(&targets);
    assert!(!engine.tracks.iter().flatten().any(|t| t.id == first.id));
}
fn resolved(s: Sequence) -> Resolved {
    let mut r = Resolved::default();
    r.add(Candidate {
        slot: PresetSlot::AutoReact as usize,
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
    e.sample_simple_ready(
        true,
        r,
        settings(),
        c,
        [Some(t), None, None, None, None, None, None, None],
        None,
        [true; 3],
    )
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
    for (actions, ground_only, reaction_remaining, accepted) in [
        ("neutral_air:3", false, Some(9.), true),
        ("neutral_air:3", false, Some(10.), false),
        ("neutral_air:3", false, None, false),
        ("up_special:3", false, Some(0.), false),
        ("grab:1", false, Some(0.), false),
        ("neutral_air:3", true, Some(0.), false),
    ] {
        let mut seq = sequence("auto_roll:20:12", actions);
        seq.ground_only = ground_only;
        let rules = resolved(seq);
        let mut engine = Engine::default();
        let c = GameplayContext {
            status: status::DAMAGE_FALL,
            situation: situation::AIR,
            can_air_attack: true,
            reaction_remaining,
            air_physics: crate::shared::observations::gameplay::AirPhysics::new(0.08, 2.),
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
            "{actions}, ground_only {ground_only}, recovery {reaction_remaining:?}"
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
    let generation = engine.prepare_delivery(1).unwrap();
    engine.acknowledge_delivery(generation, 1, true);
    engine.suspend();
    assert_eq!(engine.sample_simple_ready(true, &rules, settings, context(2.), targets, None, [true; 3]).owned, 0);
    assert!(engine.tracks[0].unwrap().used);
}

#[test]
fn preempted_undelivered_reaction_rechecks_fresh_readiness_and_range() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4"));
    let mut engine = Engine::default();
    let t = target(0., 5.);
    let targets = [Some(t), None, None, None, None, None, None, None];
    assert_ne!(sample(&mut engine, &rules, context(0.), t).requested & MAPPER_A, 0);
    let generation = engine.prepare_delivery(10).unwrap();
    engine.suspend();
    assert_eq!(sample(&mut engine, &rules, context(1.), t).owned, 0);
    engine.acknowledge_delivery(generation, 9, false);
    assert_eq!(sample(&mut engine, &rules, context(2.), t).owned, 0);
    engine.acknowledge_delivery(generation, 10, false);
    assert_eq!(engine.sample_simple_ready(true, &rules, settings(), context(3.),
        targets, None, [false; 3]).owned, 0);
    assert_eq!(sample(&mut engine, &rules, context(4.), Target { position: [80., 0.], ..t }).owned, 0);
    assert_eq!(sample(&mut engine, &rules, context(5.), Target { actionable_in: Some(0.), ..t }).owned, 0);
    assert_ne!(sample(&mut engine, &rules, context(6.), t).requested & MAPPER_A, 0);
}

#[test]
fn rolled_back_reaction_submission_abandons_only_matching_pending_report() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4"));
    let mut engine = Engine::default();
    let t = target(0., 5.);
    sample(&mut engine, &rules, context(0.), t);
    let generation = engine.prepare_delivery(10).unwrap();
    engine.abandon_delivery(generation, 9);
    assert!(engine.committed());
    assert_eq!(engine.acquisition.unwrap().pending, Some(10));
    engine.abandon_delivery(generation, 10);
    assert!(!engine.committed());
    assert_eq!(engine.acquisition.unwrap().pending, None);
    assert_ne!(sample(&mut engine, &rules, context(1.), t).requested & MAPPER_A, 0);
    engine.abandon_delivery(generation, 10);
    assert!(engine.committed());
}

#[test]
fn preempted_neutral_wait_restarts_from_fresh_acquisition_not_old_tape() {
    let rules = resolved(sequence("auto_roll:20:12", "wait:3,jab:4"));
    let mut engine = Engine::default();
    let t = target(0., 5.);
    assert_eq!(sample(&mut engine, &rules, context(0.), t).requested, 0);
    let generation = engine.prepare_delivery(10).unwrap();
    engine.acknowledge_delivery(generation, 10, false);
    engine.suspend();
    let targets = [Some(t), None, None, None, None, None, None, None];
    engine.sample_simple_ready(false, &rules, settings(), context(1.), targets, None, [true; 3]);
    engine.sample_simple_ready(false, &rules, settings(), context(2.), targets, None, [true; 3]);
    assert_eq!(sample(&mut engine, &rules, context(3.), t).requested, 0);
    assert_ne!(engine.acquisition.unwrap().generation, generation);
}

#[test]
fn preempted_delivered_reaction_never_replays_even_without_native_confirmation() {
    for actions in ["jab:4", "up_special:4"] {
        let rules = resolved(sequence("auto_roll:20:12", actions));
        let mut engine = Engine::default();
        let t = target(0., 5.);
        sample(&mut engine, &rules, GameplayContext { can_act: true, ..context(0.) }, t);
        let generation = engine.prepare_delivery(10).unwrap();
        engine.suspend();
        engine.acknowledge_delivery(generation, 10, true);
        assert_eq!(sample(&mut engine, &rules, GameplayContext { can_act: true, ..context(1.) }, t).owned, 0);
        assert!(engine.tracks.iter().flatten().any(|t| t.used));
    }
}

#[test]
fn preempted_reaction_roster_gap_or_event_replacement_cannot_reopen_old_event() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:4"));
    for missing in [None, Some(Target { motion: 999, ..target(1., 5.) })] {
        let mut engine = Engine::default();
        let t = target(0., 5.);
        sample(&mut engine, &rules, context(0.), t);
        engine.suspend();
        engine.sample_simple_ready(false, &rules, settings(), context(1.),
            [missing, None, None, None, None, None, None, None], None, [true; 3]);
        if missing.is_none() {
            assert_eq!(sample(&mut engine, &rules, context(2.), t).owned, 0);
        }
        assert!(engine.acquisition.is_none());
    }
}

#[test]
fn completed_neutral_reaction_stays_consumed_and_native_cancel_is_not_preemption() {
    for actions in ["wait:1", "jab:4"] {
        let rules = resolved(sequence("auto_roll:20:12", actions));
        let mut engine = Engine::default();
        let t = target(0., 5.);
        sample(&mut engine, &rules, context(0.), t);
        if actions == "wait:1" {
            sample(&mut engine, &rules, context(1.), t);
            assert!(engine.plan.is_none());
        } else {
            engine.cancel();
        }
        engine.suspend();
        assert_eq!(sample(&mut engine, &rules, context(2.), t).owned, 0);
    }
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
    let rules = resolved(sequence("auto_roll:20:12", "up_special:1,jab:4"));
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

#[test]
fn reaction_save_cannot_cross_into_a_manual_roll_with_the_same_id() {
    let src = "[yoshi.roll.rule]\nstart_delay=0\nactions=jab:4\n";
    let manual = Catalog::parse(src).unwrap().entries()[0].sequence;
    let seq = sequence("auto_roll:20:12", "face:opponent,grab");
    assert!(persist::update(src, 5, PresetSlot::Roll, "rule", seq, false).is_err());
    let slot = PresetSlot::AutoReact;
    let saved = persist::update(src, 5, slot, "rule", seq, true).unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    assert_eq!(catalog.find(5, slot, "rule"), Some(seq));
    assert_eq!(catalog.find(5, PresetSlot::Roll, "rule"), Some(manual));
    let mut disabled = seq;
    disabled.reaction = Rule::default();
    assert!(persist::update(&saved, 5, slot, "rule", disabled, false).is_err());
    let removed = persist::delete(&saved, 5, slot, "rule", false).unwrap();
    let catalog = Catalog::parse(&removed).unwrap();
    assert_eq!(catalog.find(5, slot, "rule"), None);
    assert_eq!(catalog.find(5, PresetSlot::Roll, "rule"), Some(manual));
}

#[test]
fn unverified_or_late_contact_does_not_spend_reaction_event() {
    for trigger in ["auto_roll:20:12"] {
        for rejected in [
            Target { actionable_in: None, ..target(0., 5.) },
            Target { vulnerable_in: None, ..target(0., 5.) },
            Target { actionable_in: Some(1.), ..target(0., 5.) },
        ] {
            let rules = resolved(sequence(trigger, "a:3"));
            let mut engine = Engine::default();
            let observe = |engine: &mut Engine, c, t| sample(engine, &rules, c, t);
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
        for trigger in ["auto_roll:20:12"] {
            let mut seq = sequence(trigger, if actions == "cstick" { "a:1" } else { actions });
            if actions == "cstick" {
                seq.actions[0] = Action::CStick { stick: [1., 1.], frames: 1 };
            }
            let rules = resolved(seq);
            let mut engine = Engine::default();
            let out = sample(&mut engine, &rules, context(0.), target(0., 5.));
            assert_eq!(out.owned, 0, "{trigger}: {actions}");
            assert!(!engine.committed());
            assert!(!engine.tracks[0].unwrap().used);
        }
    }
}

#[test]
fn completed_attack_does_not_delay_a_different_ready_button_on_a_new_target() {
    let mut rules = resolved(sequence("auto_roll:20:12", "jab:1"));
    rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence: sequence("auto_spot_dodge:20:12", "up_special:4") }).unwrap();
    let mut engine = Engine::default();
    let first = target(1., 4.);
    assert_ne!(sample(&mut engine, &rules, context(1.), first).requested & MAPPER_A, 0);
    let second = Target { id: 8, status: crate::fighters::native_states::ESCAPE, ..first };
    let c = GameplayContext { can_act: true, ..context(2.) };
    let out = engine.sample_simple_ready(true, &rules, settings(), c,
        [Some(second), None, None, None, None, None, None, None], Some(first.opponent(0, None)), [true; 3]);
    assert_eq!(out.requested, MAPPER_B);
    assert_eq!(engine.target(), Some(second.id));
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

#[test]
fn resolved_keeps_one_recipe_per_automatic_event_and_candidate_metadata() {
    let mut rules = Resolved::default();
    for (index, trigger) in Trigger::AUTO_EVENTS.into_iter().enumerate() {
        let sequence = sequence(&format!("{}:20:12", trigger.token()), "wait:3");
        let slot = PresetSlot::AutoReact as usize;
        rules.add(Candidate { slot, index: index + 1, sequence }).unwrap();
        let event = AutomaticEvent::from_trigger(trigger).unwrap();
        assert_eq!(rules.automatic_sequence(event), Some(&sequence));
        assert!(rules.add(Candidate { slot, index: 99, sequence }).is_err());
        assert_eq!(rules.rules[index].unwrap().slot, slot);
        assert_eq!(rules.rules[index].unwrap().index, index + 1);
    }
    assert_eq!(rules.len, 6);
    assert_eq!(rules.rules.len(), 6);
    assert!(validate_response(sequence("auto_roll:20:12", "walk:ledge:8:50%")).is_err());
}

#[test]
fn replay_frozen_roll_cannot_extrapolate_stale_travel() {
    let rules = resolved(sequence("auto_roll:20:12", "jab:1"));
    let mut engine = Engine::default();
    let mut t = target(3., 5.);
    t.rate = 0.;
    t.velocity[0] = 0.5;
    for _ in 0..3 {
        assert_eq!(sample(&mut engine, &rules, context(1.), t).owned, 0);
    }
    t.rate = 1.;
    t.velocity[0] = 50.;
    assert_eq!(sample(&mut engine, &rules, context(2.), t).owned, 0);
}

#[test]
fn timed_reaction_range_requires_air_kinetics_for_either_actor() {
    use crate::fighters::native_states::situation;
    let contact = crate::policies::opening::Contact {
        startup: Some(7.), ..Default::default()
    };
    let c = context(1.);
    let enemy = Opponent { situation: situation::AIR, position: [5., 0.],
        ..Default::default() };
    assert!(!contact.projected_range(&c, enemy, 20., 20., 0.));
    let physics = crate::shared::observations::gameplay::AirPhysics::new(0.08, 2.).unwrap();
    let enemy = Opponent { air_physics: Some(physics), ..enemy };
    assert!(contact.projected_range(&c, enemy, 20., 20., 0.));
    let air = GameplayContext { situation: situation::AIR, ..c };
    assert!(!contact.projected_range(&air, enemy, 20., 20., 0.));
    assert!(contact.projected_range(&GameplayContext { air_physics: Some(physics), ..air },
        enemy, 20., 20., 0.));
}

#[test]
fn held_attack_releases_before_an_undelivered_one_frame_auto_react() {
    for (action, button) in [("jab:1", MAPPER_A), ("up_special:1,jab:4", MAPPER_B)] {
        let rules = resolved(sequence("auto_roll:20:12", action));
        let mut runtime = super::Runtime::new();
        let observe = |runtime: &mut super::Runtime, frame| {
            let c = GameplayContext { can_act: true, ..context(frame) };
            runtime.evaluate(|engine| sample(engine.get_or_insert_with(Box::default),
                &rules, c, target(frame, 5.)));
        };
        observe(&mut runtime, 0.);
        assert_ne!(runtime.output().requested & button, 0);
        assert!(runtime.defer_initial_press());
        assert_eq!(runtime.output().requested, 0);
        assert!(runtime.policy_mut().unwrap().prepare_delivery(0).is_none());
        observe(&mut runtime, 1.);
        assert_ne!(runtime.output().requested & button, 0);
        let engine = runtime.policy_mut().unwrap();
        let generation = engine.prepare_delivery(1).unwrap();
        engine.acknowledge_delivery(generation, 1, true);
        assert!(!runtime.defer_initial_press());
    }
}

#[test]
fn grounded_kirby_up_smash_checks_zelda_air_dodge_height_at_contact() {
    use crate::fighters::{fighter_kinds::KIRBY, native_states::{status, situation}};
    // Replay the recorded 12-unit height, independent of the editable fighter file.
    let catalog = Catalog::parse_toml(
        "[kirby.auto_react.auto_air_dodge]\nreaction='auto_air_dodge:20:12'\nstart_delay=0\n\
         timeout=240\nground_only=true\nactions='input:none:0:0:1, input:a:0:1:1'\n",
    ).unwrap();
    let sequence = catalog.find(KIRBY, PresetSlot::AutoReact, "auto_air_dodge").unwrap();
    let rules = resolved(sequence);
    // Recorded at the neutral input preceding each up smash. The two
    // misses landed too early or stayed intangible above the hit.
    for (tick, dx, dy, vx, vy, own_vx, hit) in [
        (2348, 20.076, 21.288, -1.086, -1.1716, 0., true),
        (2428, 4.141, 5.488, -1.086, -2.16, -0.617, false),
        (3478, -26.268, 20.642, 1.08, -2.154, 0., true),
        (3633, -16.692, 27.253, 1.086, -0.7456, 0., false),
    ] {
        let enemy = Target { status: status::ESCAPE_AIR, situation: situation::AIR,
            position: [dx, dy], velocity: [vx, vy],
            air_physics: crate::shared::observations::gameplay::AirPhysics::new(0.071, 1.35),
            ..target(0., dx) };
        let mut targets = [None; 8];
        targets[0] = Some(enemy);
        let kirby = GameplayContext { velocity: [own_vx, 0.], ..context(1.) };
        let out = Engine::default().sample_simple_ready(true, &rules,
            AssistSettings { fighter_kind: KIRBY, ..settings() }, kirby, targets, None, [true; 3]);
        let estimate = crate::policies::opening::Contact::reaction_recipe(
            &sequence, KIRBY, None, kirby, enemy.opponent(enemy.situation, enemy.actionable_in));
        assert_eq!(out.owned != 0, hit, "update {tick}, timing {:?}", estimate.contact_times(0., 0., false));
    }
}

#[test]
fn kirby_does_not_assume_full_run_speed_through_up_smash_startup() {
    use crate::fighters::{fighter_kinds::KIRBY, native_states::{status, situation}};
    let catalog = Catalog::parse_toml(include_str!(
        "../../../../deployment/ultimate/kirby_assist/fighters/kirby.toml"
    )).unwrap();
    let recipe = catalog.find(KIRBY, PresetSlot::AutoReact, "auto_air_dodge").unwrap();
    let rules = resolved(recipe);
    // Final Destination, match 18, update 131. Kirby stopped at x=25.66.
    let kirby = GameplayContext { status: status::RUN, position: [18.46, 0.01],
        velocity: [1.727, 0.], ..context(20.3) };
    let enemy = Target { status: status::ESCAPE_AIR, situation: situation::AIR,
        position: [66.5, 28.61], velocity: [-1.219, -0.306],
        air_physics: crate::shared::observations::gameplay::AirPhysics::new(0.087, 1.5),
        ..target(16., 66.5) };
    let mut engine = Engine::default();
    let mut targets = [None; 8];
    targets[0] = Some(enemy);
    let out = engine.sample_simple_ready(true, &rules, AssistSettings { fighter_kind: KIRBY, ..settings() },
        kirby, targets, None, [true; 3]);
    assert_eq!(engine.feedback, Feedback::Range);
    assert_eq!(out.owned, 0);
}

#[test]
fn kirby_auto_react_resets_the_stick_then_flicks_one_grounded_smash() {
    use crate::fighters::{fighter_kinds::KIRBY, native_states::{status, situation}};
    let catalog = Catalog::parse_toml(include_str!(
        "../../../../deployment/ultimate/kirby_assist/fighters/kirby.toml"
    )).unwrap();
    let settings = AssistSettings { fighter_kind: KIRBY, ..settings() };
    for (key, status, direction) in [
        ("auto_roll", ESCAPE_B, -1.),
        ("auto_spot_dodge", status::ESCAPE, -1.),
        ("auto_air_dodge", status::ESCAPE_AIR, 1.),
    ] {
        let sequence = catalog.find(KIRBY, PresetSlot::AutoReact, key).unwrap();
        assert!(sequence.ground_only);
        let rules = resolved(sequence);
        let mut engine = Engine::default();
        let mut opponent = Target { status, ..target(0., 6.) };
        if status == status::ESCAPE_AIR {
            opponent.situation = situation::AIR;
            opponent.position[1] = 12.;
            opponent.air_physics = crate::shared::observations::gameplay::AirPhysics::new(0.08, 1.5);
        }
        for tick in 0..5 {
            opponent.frame = tick as f32;
            opponent.vulnerable_in = Some(if tick == 0 { 20. } else { 0. });
            let mut targets = [None; 8];
            targets[0] = Some(opponent);
            let out = engine.sample_simple_ready(true, &rules, settings, context(tick as f32),
                targets, Some(opponent.opponent(opponent.situation, opponent.actionable_in)), [true; 3]);
            assert_eq!(out.requested, if tick == 2 { MAPPER_A } else { 0 }, "{key} {tick}");
            if tick == 1 { assert_eq!(out.stick, Some([0.; 2]), "{key}"); }
            if tick == 2 { assert_eq!(out.stick, Some([0., direction]), "{key}"); }
            if tick == 0 || tick == 4 { assert_eq!(out.owned, 0, "{key}"); }
        }
    }
}

#[test]
fn reaction_openers_use_their_own_native_permissions() {
    use crate::fighters::native_states::transition_terms::*;
    for (input, expected) in [
        ("opponent_input:a:0:-0.6:1", Some(CONT_ATTACK_LW3)),
        ("input:a:0.6:0:1", Some(CONT_ATTACK_S3)),
        ("input:a:0:0.6:1", Some(CONT_ATTACK_HI3)),
        ("input:a+x:0:1:1", Some(CONT_JUMP_SQUAT_BUTTON)),
        ("input:r:0:0:1", Some(CONT_CATCH)),
        ("wait:2,input:a:0:0:1", None),
        ("input:a:1:0:1", Some(CONT_ATTACK_S4_START)),
        ("input:a:0:1:1", Some(CONT_ATTACK_HI4_START)),
        ("input:a:0:-1:1", Some(CONT_ATTACK_LW4_START)),
        ("input:none:0:0:1,input:a:0:-1:1", Some(CONT_ATTACK_LW4_START)),
        ("input:a:0.9:0:1", None),
    ] {
        let recipe = sequence("auto_roll:12:10", input);
        assert_eq!(automatic_watch::first_ground_transition(&recipe), expected, "{input}");
    }
}
