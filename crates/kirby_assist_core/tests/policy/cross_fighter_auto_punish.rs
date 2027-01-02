//! Cross-fighter admission and revision-built observation requirements.
use crate::support;
use support::{FIXTURE_NAME, FIXTURE_KIND};

use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, ObservedOpponent as Target};
use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_ZR};
use kirby_assist_core::assistance::reaction_rules::{
    Candidate, Engine, Resolved, sample_optional_simple, simple_readiness,
};
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;

fn rules(events: &[(&str, &str)]) -> Resolved {
    let mut result = Resolved::default();
    for (index, (event, actions)) in events.iter().enumerate() {
        result
            .add(Candidate {
                slot: PresetSlot::AutoReact as usize,
                index,
                sequence: support::reaction_sequence(&format!("{event}:20:8"), actions),
            })
            .unwrap();
    }
    result
}

#[test]
fn dodge_range_is_inclusive_and_does_not_require_a_recovery_forecast() {
    use kirby_assist_core::fighters::native_states::status;
    for (event, status, index) in [
        ("auto_roll", status::ESCAPE_F, 0), ("auto_roll", status::ESCAPE_B, 0),
        ("auto_spot_dodge", status::ESCAPE, 1),
        ("auto_air_dodge", status::ESCAPE_AIR, 2),
        ("auto_air_dodge", status::ESCAPE_AIR_SLIDE, 2),
    ] {
        let rules = rules(&[(event, "down_smash:1")]);
        for (x, y, inside) in [(20.1, 0., false), (1., 8.1, false), (20., -8., true), (-20., 8., true)] {
            let mut targets = targets(status, x, y);
            let enemy = targets[0].as_mut().unwrap();
            enemy.velocity = [-2., 0.];
            enemy.vulnerable_in = Some(40.);
            let c = context();
            let readiness = simple_readiness(rules.simple_starts(), c, &targets, || false);
            assert_eq!(readiness[index], inside);
            let output = sample_optional_simple(&mut None, true, Some(&rules),
                support::fixture_settings(), c, targets, None, readiness);
            assert_eq!(output.requested & MAPPER_A != 0, inside, "{event} {x} {y}");
        }
    }
}
fn context() -> GameplayContext {
    GameplayContext {
        gameplay: true,
        held: true,
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion_kind: 1,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        can_act: false,
        ..Default::default()
    }
}
fn targets(status: i32, x: f32, y: f32) -> [Option<Target>; 8] {
    support::single_target(Target {
        vulnerable_in: None,
        actionable_in: None,
        ..support::stationary_target(status, [x, y], 0.)
    })
}

#[test]
fn custom_cstick_starts_immediately_without_a_move_lookup() {
    use kirby_assist_core::sequence_config::{Action, InputReference};
    let mut sequence = support::reaction_sequence("auto_roll:20:8", "up_smash:1");
    sequence.actions[0] = Action::Controller { buttons: 0, stick: [0.; 2],
        cstick: [0., 1.], frames: 1, reference: InputReference::Screen,
        cstick_reference: InputReference::Screen };
    let rules = support::auto_react_rules(sequence);
    let target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
    let out = Engine::default().sample_simple_ready(true, &rules,
        support::fixture_settings(), context(), target, None, [true; 3]);
    assert_ne!(out.owned, 0);
    assert_ne!(out.requested & kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_UP, 0);
}

#[test]
fn immediate_aerials_preserve_screen_facing_and_opponent_references() {
    use kirby_assist_core::fighters::fighter_data;
    use kirby_assist_core::sequence_config::{Action, InputReference};
    let catalog = Catalog::parse_toml(&format!("[{FIXTURE_NAME}.auto_react.test]\nstart_delay=0\nground_only=false\nreaction='auto_roll:20:8'\nactions='forward_air:1'\n")).unwrap();
    let first = |name| fighter_data::named_move(FIXTURE_KIND, name).unwrap().active.iter()
        .map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
    for (reference, facing, x, name) in [
        (InputReference::Screen, -1., 10., "Back Air"),
        (InputReference::Facing, -1., 10., "Forward Air"),
        (InputReference::Opponent, -1., 10., "Back Air"),
        (InputReference::Opponent, -1., -10., "Forward Air"),
    ] {
        let mut sequence = catalog.entries()[0].sequence;
        sequence.actions[0] = Action::Controller { buttons: MAPPER_A, stick: [1., 0.],
            cstick: [0.; 2], frames: 1, reference, cstick_reference: InputReference::Screen };
        let rules = support::auto_react_rules(sequence);
        for deadline in [first(name), first(name) + 1.] {
            let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, x, 0.);
            target[0].as_mut().unwrap().vulnerable_in = Some(0.);
            target[0].as_mut().unwrap().actionable_in = Some(deadline);
            let c = GameplayContext { can_air_attack: true, facing,
                air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.04, 1.5),
                situation: kirby_assist_core::fighters::native_states::situation::AIR,
                status: kirby_assist_core::fighters::native_states::status::FALL, ..context() };
            let out = Engine::default().sample_simple_ready(true, &rules,
                support::fixture_settings(),
                c, target, None, [true; 3]);
            assert_ne!(out.requested & MAPPER_A, 0, "{reference:?}, {name}");
            assert_eq!(out.stick, Some([if name == "Back Air" { -facing } else { facing }, 0.]));
        }
    }
}

#[test]
fn authored_delay_is_preserved_even_when_recovery_ends_before_contact() {
    use kirby_assist_core::fighters::fighter_data;
    let catalog = Catalog::parse_toml(&format!("[{FIXTURE_NAME}.auto_react.test]\nstart_delay=4\nreaction='auto_roll:20:8'\nactions='wait:2,down_tilt:1'\n")).unwrap();
    let rules = support::auto_react_rules(catalog.entries()[0].sequence);
    let startup = fighter_data::named_move(FIXTURE_KIND, "Down Tilt").unwrap().active.iter()
        .map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
    let c = GameplayContext { input_delay: 2., sequence_input_delay: 1., ..context() };
    let contact = 4. - 1. + 2. + startup + 2.;
    for deadline in [contact, contact + 1.] {
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(deadline);
        let mut engine = Engine::default();
        let out = engine.sample_simple_ready(true, &rules,
            support::fixture_settings(),
            c, target, None, [true; 3]);
        assert!(engine.committed());
        assert_eq!(out.requested, 0);
    }
}

#[test]
fn online_reaction_compensates_only_the_initial_wait_across_repeated_polls() {
    let mut sequence = support::reaction_sequence("auto_roll:20:8", "jab:2,wait:1,jab:2");
    sequence.start_delay = 8;
    let rules = support::auto_react_rules(sequence);
    let settings = support::fixture_settings();
    let target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
    for delay in [0_u8, 2, 6, 8, 12] {
        let mut engine = Engine::default();
        let start = 8_u8.saturating_sub(delay);
        for frame in 0..=start + 5 {
            let input = GameplayContext {
                motion_frame: f32::from(frame),
                input_delay: f32::from(delay),
                // Later observations cannot reschedule an already admitted response.
                sequence_input_delay: if frame == 0 { f32::from(delay) } else { 0. },
                ..context()
            };
            let press = (start..start + 2).contains(&frame) || (start + 3..start + 5).contains(&frame);
            for _ in 0..8 {
                let out = engine.sample_simple_ready(true, &rules, settings, input, target, None, [true; 3]);
                assert_eq!(out.requested, if press { MAPPER_A } else { 0 }, "delay {delay}, frame {frame}");
            }
        }
    }
}

#[test]
fn online_up_special_arms_confirmation_only_when_the_saved_wait_is_consumed() {
    use kirby_assist_core::assistance::defense_response::Response;
    let mut sequence = support::reaction_sequence("auto_roll:20:8", "up_special:4");
    sequence.start_delay = 3;
    let rules = support::auto_react_rules(sequence);
    let target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
    for delay in [2., 3., 6., 0.] {
        let ctx = GameplayContext { can_act: true, sequence_input_delay: delay, input_delay: delay, ..context() };
        let starts = rules.simple_starts_at(delay as u8);
        assert_eq!(rules.needs_up_special_at(1, delay as u8), delay >= 3.);
        assert!(!rules.needs_up_special_at(2, delay as u8));
        assert_eq!(simple_readiness(starts, context(), &target, || false)[0], delay < 3.);
        let mut engine = Engine::default();
        let ready = simple_readiness(starts, ctx, &target, || false);
        let out = engine.sample_simple_ready(true, &rules, support::fixture_settings(), ctx, target, None, ready);
        assert_eq!(out.requested, if delay >= 3. { MAPPER_B } else { 0 });
        assert_eq!(engine.direct_up_b(), delay >= 3.);
        let mut response = Response::default();
        assert!(response.start_sequence(sequence, ctx, support::timed_opponent(0., [10., 0.])));
        assert_eq!(response.automatic_up_b(), delay >= 3.);
    }
}

#[test]
fn compensated_shield_backup_still_requires_the_specific_cancel() {
    use kirby_assist_core::assistance::out_of_shield::{AutomaticConfig, OutOfShield};
    use kirby_assist_core::assistance::reaction_rules::AutomaticEvent::ShieldBackup;
    use kirby_assist_core::fighters::native_states::{GUARD, transition_terms::CONT_ATTACK_HI4_START};
    let mut sequence = support::auto_recipe("auto_shield_backup", 20., 12., "up_smash:4");
    sequence.start_delay = 3;
    let rules = support::auto_react_rules(sequence);
    assert_eq!(rules.automatic_start_at(ShieldBackup, 2).unwrap().ground_transition, None);
    assert_eq!(rules.automatic_start_at(ShieldBackup, 3).unwrap().ground_transition, Some(CONT_ATTACK_HI4_START));
    let ctx = GameplayContext { status: GUARD, input_delay: 3., sequence_input_delay: 3., ..context() };
    let mut target = targets(0, -5., 0.);
    target[0].as_mut().unwrap().vulnerable_in = Some(0.);
    target[0].as_mut().unwrap().actionable_in = Some(120.);
    for allowed in [false, true] {
        let mut shield = support::shield_context(FIXTURE_KIND, GUARD, 0.);
        shield.can_up_smash = allowed;
        shield.can_jump = !allowed;
        shield.can_grab = false;
        let out = OutOfShield::new().sample_automatic_configured(
            true, shield, ctx, target, None, true, 10., None, support::fixture_settings(),
            AutomaticConfig { backup: Some(&sequence), ..Default::default() },
        );
        assert_eq!(out.requested, if allowed { MAPPER_A | MAPPER_ZR } else { 0 });
    }
}

#[test]
fn reaction_feedback_explains_rejected_contact_without_consuming_the_event() {
    use kirby_assist_core::assistance::reaction_rules::Feedback;
    let rules = support::auto_react_rules(support::reaction_sequence("auto_roll:20:8", "down_tilt:1"));
    for (readiness, threat, deadline, reason) in [
        ([false; 3], false, Some(120.), Feedback::Readiness),
        ([true; 3], true, Some(120.), Feedback::IncomingThreat),
    ] {
        let mut engine = Engine::default();
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = deadline;
        let settings = support::fixture_settings();
        assert_eq!(engine.sample_simple_ready(true, &rules, settings,
            GameplayContext { shield_threat: threat, ..context() }, target, None, readiness).owned, 0);
        assert_eq!(engine.feedback, reason);
        target[0].as_mut().unwrap().actionable_in = Some(120.);
        assert_ne!(engine.sample_simple_ready(true, &rules, settings,
            GameplayContext { motion_frame: 1., ..context() }, target, None, [true; 3]).requested & MAPPER_A, 0);
    }
}

#[test]
fn auto_react_plays_custom_inputs_without_catalog_startup() {
    use kirby_assist_core::sequence_config::Action;
    let tilt = support::reaction_sequence("auto_roll:20:8", "forward_tilt:1");
    for actions in [
        vec![Action::Input { buttons: MAPPER_A, stick: [0.4, 0.], frames: 1, relative: true }],
        vec![Action::Input { buttons: MAPPER_A, stick: [1., 1.], frames: 1, relative: true }],
        vec![Action::Input { buttons: MAPPER_A | MAPPER_B, stick: [0.; 2], frames: 1, relative: true }],
        vec![Action::Input { buttons: kirby_assist_core::shared::native_input::MAPPER_X,
            stick: [0.; 2], frames: 1, relative: true }, tilt.actions[0]],
    ] {
        let mut sequence = tilt;
        sequence.len = actions.len() as u8;
        sequence.actions[..actions.len()].copy_from_slice(&actions);
        let rules = support::auto_react_rules(sequence);
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(120.);
        let mut engine = Engine::default();
        let out = engine.sample_simple_ready(true, &rules,
            support::fixture_settings(), context(), target, None, [true; 3]);
        let Action::Input { buttons, .. } = actions[0] else { unreachable!() };
        assert_eq!(out.requested, buttons);
    }
}

#[test]
fn custom_attacks_do_not_require_up_b_and_up_b_keeps_its_own_gate_for_every_fighter() {
    let attacks = rules(&[
        ("auto_roll", "down_smash:1"),
        ("auto_spot_dodge", "down_smash:1"),
        ("auto_air_dodge", "down_smash:1"),
    ]);
    let up_b = rules(&[("auto_roll", "up_special:4")]);
    let profiles = FighterProfiles::default();
    let mut checked = 0;
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        if profiles.profile(kind).is_none() {
            continue;
        }
        checked += 1;
        let settings = AssistSettings {
            fighter_kind: kind,
            ..Default::default()
        };
        for status in [
            kirby_assist_core::fighters::native_states::ESCAPE_F,
            kirby_assist_core::fighters::native_states::ESCAPE,
            kirby_assist_core::fighters::native_states::status::ESCAPE_AIR,
        ] {
            let mut t = targets(status, 20., 8.);
            t[0].as_mut().unwrap().vulnerable_in = Some(0.);
            t[0].as_mut().unwrap().actionable_in = Some(120.);
            let readiness = simple_readiness(attacks.simple_starts(), context(), &t, || {
                panic!("standing attack needs no extra shield query")
            });
            let output = sample_optional_simple(
                &mut None,
                true,
                Some(&attacks),
                settings,
                context(),
                t,
                None,
                readiness,
            );
            assert_ne!(output.requested & MAPPER_A, 0, "fighter {kind}, event {status:#x}");
            assert_eq!(output.requested & MAPPER_B, 0);
        }
        let t = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        let readiness = simple_readiness(up_b.simple_starts(), context(), &t, || {
            panic!("Up-B must never use ordinary action readiness")
        });
        assert_eq!(readiness, [false; 3]);
        assert_eq!(
            sample_optional_simple(
                &mut None,
                true,
                Some(&up_b),
                settings,
                context(),
                t,
                None,
                readiness
            )
            .owned,
            0
        );
    }
    assert_eq!(checked, 90);
}

#[test]
fn shield_readiness_is_lazy_shared_and_never_queried_for_invalid_or_unconfigured_events() {
    let rules = rules(&[("auto_roll", "down_smash:1"), ("auto_spot_dodge", "a:1")]);
    let c = GameplayContext {
        status: kirby_assist_core::fighters::native_states::GUARD,
        ..context()
    };
    let mut t = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
    t[1] = targets(kirby_assist_core::fighters::native_states::ESCAPE, 5., 0.)[0];
    let mut calls = 0;
    assert_eq!(
        simple_readiness(rules.simple_starts(), c, &t, || {
            calls += 1;
            true
        }),
        [true, true, false]
    );
    assert_eq!(calls, 1);
    assert_eq!(
        simple_readiness(rules.simple_starts(), c, &t, || false),
        [false; 3]
    );
    for t in [
        targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 20.1, 0.),
        targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 0., 8.1),
        targets(kirby_assist_core::fighters::native_states::ESCAPE_AIR, 5., 0.),
    ] {
        assert_eq!(
            simple_readiness(rules.simple_starts(), c, &t, || panic!(
                "out-of-range/unconfigured events perform no native readiness queries"
            )),
            [false; 3]
        );
    }
    for c in [
        GameplayContext { stopped: true, ..c },
        GameplayContext {
            situation: kirby_assist_core::fighters::native_states::situation::AIR,
            ..c
        },
        GameplayContext {
            gameplay: false,
            ..c
        },
        GameplayContext {
            status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY_REFLECT_LR,
            ..c
        },
        GameplayContext {
            status: kirby_assist_core::fighters::native_states::status::CATCH_WAIT,
            ..c
        },
    ] {
        assert_eq!(
            simple_readiness(rules.simple_starts(), c, &t, || panic!(
                "invalid or uncontrollable state must not start a new ordinary punish"
            )),
            [false; 3]
        );
    }
}

#[test]
fn up_special_availability_cannot_unlock_a_different_shield_response() {
    use kirby_assist_core::fighters::native_states::{ESCAPE, ESCAPE_F, GUARD};
    let rules = rules(&[("auto_roll", "up_special:1"), ("auto_spot_dodge", "jab:1")]);
    let mut events = targets(ESCAPE_F, 5., 0.);
    events[1] = targets(ESCAPE, 5., 0.)[0];
    let shield = GameplayContext { status: GUARD, can_act: true, ..context() };
    assert_eq!(simple_readiness(rules.simple_starts(), shield, &events, || false),
        [true, false, false]);
    let ordinary = GameplayContext { can_act: false, ..shield };
    assert_eq!(simple_readiness(rules.simple_starts(), ordinary, &events, || true),
        [false, true, false]);
}

#[test]
fn moving_grounded_roll_reaction_starts_without_waiting_for_idle() {
    let rules = rules(&[("auto_roll", "down_smash:1")]);
    for status in [
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::RUN,
    ] {
        let c = GameplayContext {
            status,
            ..context()
        };
        let mut t = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        t[0].as_mut().unwrap().vulnerable_in = Some(0.);
        t[0].as_mut().unwrap().actionable_in = Some(120.);
        let readiness = simple_readiness(rules.simple_starts(), c, &t, || {
            panic!("moving attack should not query shield readiness")
        });
        assert!(readiness[0]);
        let output = sample_optional_simple(
            &mut None,
            true,
            Some(&rules),
            AssistSettings { fighter_kind: support::FIXTURE_KIND,
                ..Default::default() },
            c,
            t,
            None,
            readiness,
        );
        assert_ne!(output.requested & MAPPER_A, 0, "status {status}");
    }
}

#[test]
fn grab_backup_and_grab_dodge_floor_requirements_are_independent_of_auto_react() {
    for (index, event) in [
        (0, "auto_roll"),
        (1, "auto_spot_dodge"),
        (2, "auto_air_dodge"),
        (3, "auto_shield_grab"),
        (4, "auto_grab_dodged"),
        (5, "auto_shield_backup"),
    ] {
        for actions in [
            "walk:opponent:4:50%,a:1",
            "run:opponent:4,a:1",
            "chase_if_far:4:1:3,a:1",
        ] {
            let rules = rules(&[(event, actions)]);
            assert_eq!(rules.automatic_ground_watch(0), None);
            assert!(!rules.automatic_needs_up_special(0x7f));
            assert_eq!(
                rules.automatic_ground_watch(1 << index),
                Some((20., 8.)),
                "{event}: {actions}"
            );
            assert_eq!(rules.automatic_ground_watch(0x3f ^ (1 << index)), None);
        }
    }
    let rules = rules(&[
        ("auto_roll", crate::support::UP_B_WITH_DRIFT),
        ("auto_shield_grab", "input:r:0:0:4"),
    ]);
    assert_eq!(
        rules.automatic_ground_watch(0x3f),
        None,
        "literal grab and authored drift need no floor probes"
    );
    assert!(rules.automatic_needs_up_special(1));
    assert!(!rules.automatic_needs_up_special(0x7e));
}

#[test]
fn enabled_families_request_only_their_own_backup_and_dodge_observations() {
    use kirby_assist_core::assistance::reaction_rules::AutomaticEvent;
    for (event, shield, dodge) in [
        ("auto_shield_backup", true, false),
        ("auto_grab_dodged", false, true),
    ] {
        let movement = rules(&[(event, "walk:opponent:4:50%,a:1")]);
        let special = rules(&[(event, "up_special:4")]);
        for reactions in [false, true] {
            for shield_enabled in [false, true] {
                for dodge_enabled in [false, true] {
                    let mask = AutomaticEvent::enabled_mask(reactions, shield_enabled, dodge_enabled);
                    let enabled = shield && shield_enabled || dodge && dodge_enabled;
                    assert_eq!(special.automatic_needs_up_special(mask), enabled, "{event}");
                    assert_eq!(movement.automatic_ground_watch(mask), enabled.then_some((20., 8.)), "{event}");
                }
            }
        }
    }
}

#[test]
fn unconfigured_fighters_do_not_allocate_but_reuse_prepared_roll_storage() {
    let grabs = rules(&[
        ("auto_shield_grab", "input:r:0:0:4"),
        ("auto_shield_backup", "input:r:0:0:4"),
    ]);
    let mut engine = None;
    for _ in 0..600 {
        assert_eq!(
            sample_optional_simple(
                &mut engine,
                true,
                Some(&grabs),
                Default::default(),
                context(),
                targets(kirby_assist_core::fighters::native_states::GUARD, 5., 0.),
                None,
                [false; 3]
            )
            .owned,
            0
        );
        assert!(engine.is_none());
    }
    engine = Some(Box::<Engine>::default());
    let prepared = engine.as_deref().unwrap() as *const Engine;
    sample_optional_simple(
        &mut engine,
        false,
        None,
        Default::default(),
        context(),
        [None; 8],
        None,
        [false; 3],
    );
    let engine = engine.as_deref().unwrap();
    assert_eq!(engine as *const Engine, prepared);
    assert!(!engine.committed());
    assert_eq!(engine.target(), None);
}

#[test]
fn only_immediate_up_special_inputs_arm_native_confirmation() {
    use kirby_assist_core::assistance::reaction_rules::{AutomaticEvent, starts_direct_up_b};
    for (actions, delay, direct) in [
        ("up_special:4", 0, true),
        ("facing_input:b:0:1:1,drift:opponent:1:9", 0, true),
        ("up_special:4", 3, false),
        ("wait:1,up_special:4", 0, false),
        ("input:b:1:1:4", 0, false),
        ("input:b:0:0.6:1", 0, false),
        ("up_smash:1", 0, false),
    ] {
        let mut sequence = support::auto_recipe("auto_grab_dodged", 20., 12., actions);
        sequence.start_delay = delay;
        let resolved = support::auto_react_rules(sequence);
        let start = resolved.automatic_start(AutomaticEvent::GrabDodged).unwrap();
        assert_eq!(starts_direct_up_b(&sequence), direct, "{actions}, delay {delay}");
        assert_eq!(
            start.ground_transition == Some(kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_HI),
            direct,
        );
        assert_eq!(resolved.automatic_needs_up_special(0x3f), direct);
        assert!(resolved.automatic_start(AutomaticEvent::ShieldBackup).is_none());
    }
}

#[test]
fn ordinary_shield_backup_does_not_emit_up_b_or_require_its_native_transition() {
    use kirby_assist_core::assistance::out_of_shield::{AutomaticConfig, Context, OutOfShield};
    let ordinary = rules(&[("auto_shield_backup", "up_smash:4")]);
    let ordinary_backup = ordinary
        .automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::ShieldBackup)
        .expect("configured ordinary shield backup");
    let up_b = rules(&[("auto_shield_backup", "up_special:4")]);
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        if profiles.profile(kind).is_none() {
            continue;
        }
        let c = Context {
            can_grab: false,
            can_jump: false,
            can_up_smash: true,
            can_up_special: false,
            ..support::shield_context(kind, kirby_assist_core::fighters::native_states::GUARD, 0.)
        };
        let lc = GameplayContext {
            status: kirby_assist_core::fighters::native_states::GUARD,
            ..context()
        };
        let mut t = targets(0, -5., 0.);
        t[0].as_mut().unwrap().vulnerable_in = Some(0.);
        t[0].as_mut().unwrap().actionable_in = Some(120.);
        let known = kirby_assist_core::fighters::fighter_data::named_move(kind, "Up Smash")
            .is_some_and(|data| !data.active.is_empty());
        for (rules, expected) in [(&ordinary, if known { MAPPER_A | MAPPER_ZR } else { 0 }), (&up_b, 0)] {
            let mut engine = OutOfShield::new();
            let output = engine.sample_automatic_configured(
                true,
                c,
                lc,
                t,
                None,
                true,
                10.,
                None,
                AssistSettings {
                    fighter_kind: kind,
                    ..Default::default()
                },
                AutomaticConfig {
                    backup: rules.automatic_sequence(
                        kirby_assist_core::assistance::reaction_rules::AutomaticEvent::ShieldBackup,
                    ),
                    ..Default::default()
                },
            );
            assert_eq!(output.requested, expected, "fighter {kind}");
            assert_eq!(
                output.requested & MAPPER_B,
                0,
                "no placeholder Up-B leaks to the mapper"
            );
            assert!(
                !engine.shield_up_b_pending(),
                "ordinary responses have no implicit Up-B drift"
            );
        }
        for blocked in [
            Context { can_up_smash: false, can_jump: true, can_grab: true, can_up_special: true, ..c },
            Context { stopped: true, ..c },
            Context {
                grounded: false,
                ..c
            },
            Context {
                status: kirby_assist_core::fighters::native_states::status::CATCH_WAIT,
                ..c
            },
        ] {
            let output = OutOfShield::new().sample_automatic_configured(
                true,
                blocked,
                lc,
                t,
                None,
                true,
                10.,
                None,
                AssistSettings {
                    fighter_kind: kind,
                    ..Default::default()
                },
                AutomaticConfig {
                    backup: Some(ordinary_backup),
                    ..Default::default()
                },
            );
            assert_eq!(
                output.requested, if blocked.stopped { MAPPER_ZR } else { 0 },
                "hitstop must keep guard without starting a punish"
            );
        }
    }
}

#[test]
fn configured_boxed_engine_is_reused_between_polls() {
    let configured = rules(&[("auto_roll", "down_smash:1")]);
    let mut engine: Option<Box<Engine>> = None;
    sample_optional_simple(
        &mut engine,
        false,
        Some(&configured),
        Default::default(),
        context(),
        [None; 8],
        None,
        [false; 3],
    );
    assert!(
        engine.is_none(),
        "disabled polling must not allocate an engine"
    );
    for _ in 0..1000 {
        sample_optional_simple(
            &mut engine,
            true,
            Some(&configured),
            Default::default(),
            context(),
            [None; 8],
            None,
            [false; 3],
        );
        assert!(
            engine.is_none(),
            "idle configured polling must not allocate an engine"
        );
    }
    engine = Some(Box::<Engine>::default());
    let original = engine.as_deref().unwrap() as *const Engine;
    for _ in 0..10 {
        sample_optional_simple(
            &mut engine,
            false,
            Some(&configured),
            Default::default(),
            context(),
            [None; 8],
            None,
            [false; 3],
        );
        assert_eq!(engine.as_deref().unwrap() as *const Engine, original);
    }
}

#[test]
fn profile_fallback_cannot_relabel_another_fighters_selected_tapes() {
    use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::config::settings::AssistSettings;
    let profiles = FighterProfiles::default();
    let catalog = Catalog::parse_toml(&format!(
        "[{}.roll.private]\nstart_delay=0\nactions='input:a:0:0:3'\n", crate::support::FIXTURE_NAME
    )).unwrap();
    let entry = &catalog.entries()[0];
    let mut selected = profiles.settings_for_fighter(Some(entry.fighter_kind), AssistSettings::default());
    selected.enabled = true;
    let slot = entry.slot as usize;
    selected.sequence_overrides[slot] = Some(entry.sequence);
    assert_eq!(
        profiles.settings_for_fighter(Some(entry.fighter_kind), selected).sequence_overrides[slot],
        Some(entry.sequence)
    );
    let roster = 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT;
    for kind in [None, Some(-1)].into_iter().chain(roster.map(Some)) {
        if kind == Some(entry.fighter_kind) { continue; }
        let incoming = profiles.settings_for_fighter(kind, selected);
        assert!(incoming.sequence_overrides.iter().all(Option::is_none));
        if profiles.profile(kind.unwrap_or(-1)).is_none() {
            assert!(!incoming.enabled);
        }
    }
}

#[test]
fn grounded_jump_attack_uses_native_permission_and_ignores_target_deadline() {
    use kirby_assist_core::fighters::native_states::ESCAPE_F;
    let rules = rules(&[("auto_roll", "opponent_input:a+x:0:0:1")]);
    for (can_jump, deadline, expected) in [(false, 15., false), (true, 6., true), (true, 7., true)] {
        let mut target = targets(ESCAPE_F, 8., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(deadline);
        let output = Engine::default().sample_simple_ready(true, &rules,
            support::fixture_settings(),
            GameplayContext { can_jump, ..context() }, target, None, [can_jump; 3]);
        assert_eq!(output.requested & MAPPER_A != 0, expected);
    }
}
