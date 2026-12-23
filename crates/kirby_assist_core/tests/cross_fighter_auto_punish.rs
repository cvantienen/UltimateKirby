//! Cross-fighter admission and revision-built observation requirements.
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::native_input::MAPPER_A;
use kirby_assist_core::shared::native_input::MAPPER_B;
use kirby_assist_core::shared::native_input::MAPPER_ZR;
use kirby_assist_core::policies::reaction_rules::sample_optional_simple;
use kirby_assist_core::policies::reaction_rules::simple_readiness;
use kirby_assist_core::policies::reaction_rules::Candidate;
use kirby_assist_core::policies::reaction_rules::Engine;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;

fn rules(events: &[(&str, &str)]) -> Resolved {
    let mut result = Resolved::default();
    for (index, (event, actions)) in events.iter().enumerate() {
        let catalog = Catalog::parse(&format!(
            "[yoshi.auto_react.test]\nstart_delay=0\nreaction={event}:20:8\nactions={actions}\n",
        ))
        .unwrap();
        result
            .add(Candidate {
                slot: PresetSlot::AutoReact as usize,
                index,
                sequence: catalog.entries()[0].sequence,
            })
            .unwrap();
    }
    result
}

#[test]
fn incoming_dodges_can_be_punished_on_the_first_feasible_observation() {
    use kirby_assist_core::fighters::{fighter_kinds::YOSHI, native_states::status};
    for (event, enemy_status, index) in [
        ("auto_roll", status::ESCAPE_F, 0),
        ("auto_air_dodge", status::ESCAPE_AIR, 2),
    ] {
        let rules = rules(&[(event, "down_smash:1")]);
        let mut targets = targets(enemy_status, 22., 0.);
        let enemy = targets[0].as_mut().unwrap();
        enemy.velocity = [-0.5, 0.];
        enemy.vulnerable_in = Some(5.);
        enemy.actionable_in = Some(18.);
        let c = context();
        let readiness = simple_readiness(rules.simple_starts(), c, &targets, || false);
        assert!(readiness[index]);
        let output = sample_optional_simple(&mut None, true, Some(&rules),
            AssistSettings { fighter_kind: YOSHI, ..Default::default() }, c, targets, None, readiness);
        assert_ne!(output.requested & MAPPER_A, 0, "{event}");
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
    let mut result = [None; 8];
    result[0] = Some(Target {
        id: 2,
        status,
        motion: 2,
        frame: 0.,
        rate: 1.,
        position: [x, y],
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: None,
        actionable_in: None,
    });
    result
}

#[test]
fn timing_resolver_named_moves_require_contact_inside_the_opening() {
    use kirby_assist_core::fighters::{fighter_data, fighter_kinds::LUCINA};
    for (action, name) in [("jab", "Jab 1"), ("forward_tilt", "Forward Tilt"), ("up_tilt", "Up Tilt"),
        ("down_tilt", "Down Tilt"), ("forward_smash", "Forward Smash"),
        ("up_smash", "Up Smash"), ("down_smash", "Down Smash")] {
        let catalog = Catalog::parse(&format!(
            "[lucina.auto_react.test]\nstart_delay=0\nreaction=auto_roll:20:8\nactions={action}:1\n"
        )).unwrap();
        let mut rules = Resolved::default();
        rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence: catalog.entries()[0].sequence }).unwrap();
        let startup = fighter_data::named_move(LUCINA, name).unwrap().active.iter()
            .map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
        for (deadline, allowed) in [(startup, false), (startup + 1., true)] {
            let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
            target[0].as_mut().unwrap().vulnerable_in = Some(0.);
            target[0].as_mut().unwrap().actionable_in = Some(deadline);
            let output = Engine::default().sample_simple_ready(true, &rules,
                AssistSettings { fighter_kind: LUCINA, ..Default::default() },
                context(), target, None, [true; 3]);
            assert_eq!(output.requested & MAPPER_A != 0, allowed, "{action}: {deadline}");
        }
    }
}

#[test]
fn timing_resolver_aerials_use_current_situation_and_facing() {
    use kirby_assist_core::fighters::{fighter_data, fighter_kinds::LUCINA};
    for (action, name, facing) in [("forward_air", "Forward Air", 1.),
        ("back_air", "Back Air", -1.), ("up_air", "Up Air", 1.),
        ("down_air", "Down Air", 1.), ("neutral_air", "Neutral Air", 1.)] {
        let catalog = Catalog::parse(&format!(
            "[lucina.auto_react.test]\nstart_delay=0\nground_only=false\nreaction=auto_roll:20:8\nactions={action}:1\n"
        )).unwrap();
        let mut rules = Resolved::default();
        rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence: catalog.entries()[0].sequence }).unwrap();
        let startup = fighter_data::named_move(LUCINA, name).unwrap().active.iter()
            .map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(startup + 1.);
        let c = GameplayContext { can_air_attack: true, facing,
            air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.04, 1.5),
            situation: kirby_assist_core::fighters::native_states::situation::AIR,
            status: kirby_assist_core::fighters::native_states::status::FALL, ..context() };
        let output = Engine::default().sample_simple_ready(true, &rules,
            AssistSettings { fighter_kind: LUCINA, ..Default::default() },
            c, target, None, [true; 3]);
        assert_ne!(output.requested & MAPPER_A, 0, "{action}");
    }
}

#[test]
fn timing_resolver_cstick_checks_both_mappings_before_consuming_the_event() {
    use kirby_assist_core::fighters::{fighter_data, fighter_kinds::LUCINA};
    use kirby_assist_core::sequence_config::{Action, InputReference};
    let catalog = Catalog::parse("[lucina.auto_react.test]\nstart_delay=0\nreaction=auto_roll:20:8\nactions=up_smash:1\n").unwrap();
    let mut sequence = catalog.entries()[0].sequence;
    sequence.actions[0] = Action::Controller { buttons: 0, stick: [0.; 2],
        cstick: [0., 1.], frames: 1, reference: InputReference::Screen,
        cstick_reference: InputReference::Screen };
    let mut rules = Resolved::default();
    rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence }).unwrap();
    let first = |name| fighter_data::named_move(LUCINA, name).unwrap().active.iter()
        .map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
    let earliest = first("Up Tilt").min(first("Up Smash"));
    let latest = first("Up Tilt").max(first("Up Smash"));
    let mut engine = Engine::default();
    let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
    target[0].as_mut().unwrap().vulnerable_in = Some(earliest + 1.);
    target[0].as_mut().unwrap().actionable_in = Some(latest + 1.);
    let settings = AssistSettings { fighter_kind: LUCINA, ..Default::default() };
    assert_eq!(engine.sample_simple_ready(true, &rules, settings,
        context(), target, None, [true; 3]).owned, 0);
    target[0].as_mut().unwrap().vulnerable_in = Some(0.);
    let out = engine.sample_simple_ready(true, &rules, settings,
        GameplayContext { motion_frame: 1., ..context() }, target, None, [true; 3]);
    assert_ne!(out.owned, 0);
    assert_ne!(out.requested & kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_UP, 0);
}

#[test]
fn timing_resolver_respects_screen_facing_and_opponent_aerial_references() {
    use kirby_assist_core::fighters::{fighter_data, fighter_kinds::LUCINA};
    use kirby_assist_core::sequence_config::{Action, InputReference};
    let catalog = Catalog::parse("[lucina.auto_react.test]\nstart_delay=0\nground_only=false\nreaction=auto_roll:20:8\nactions=forward_air:1\n").unwrap();
    let first = |name| fighter_data::named_move(LUCINA, name).unwrap().active.iter()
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
        let mut rules = Resolved::default();
        rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence }).unwrap();
        for (deadline, expected) in [(first(name), false), (first(name) + 1., true)] {
            let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, x, 0.);
            target[0].as_mut().unwrap().vulnerable_in = Some(0.);
            target[0].as_mut().unwrap().actionable_in = Some(deadline);
            let c = GameplayContext { can_air_attack: true, facing,
                air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.04, 1.5),
                situation: kirby_assist_core::fighters::native_states::situation::AIR,
                status: kirby_assist_core::fighters::native_states::status::FALL, ..context() };
            let out = Engine::default().sample_simple_ready(true, &rules,
                AssistSettings { fighter_kind: LUCINA, ..Default::default() },
                c, target, None, [true; 3]);
            assert_eq!(out.requested & MAPPER_A != 0, expected, "{reference:?}, {name}");
        }
    }
}

#[test]
fn timing_resolver_includes_recipe_setup_and_controller_latency() {
    use kirby_assist_core::fighters::{fighter_data, fighter_kinds::LUCINA};
    let catalog = Catalog::parse("[lucina.auto_react.test]\nstart_delay=4\nreaction=auto_roll:20:8\nactions=wait:2,down_tilt:1\n").unwrap();
    let mut rules = Resolved::default();
    rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence: catalog.entries()[0].sequence }).unwrap();
    let startup = fighter_data::named_move(LUCINA, "Down Tilt").unwrap().active.iter()
        .map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
    let c = GameplayContext { input_delay: 2., sequence_input_delay: 1., ..context() };
    let contact = 4. - 1. + 2. + startup + 2.;
    for (deadline, expected) in [(contact, false), (contact + 1., true)] {
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(deadline);
        let mut engine = Engine::default();
        let out = engine.sample_simple_ready(true, &rules,
            AssistSettings { fighter_kind: LUCINA, ..Default::default() },
            c, target, None, [true; 3]);
        assert_eq!(engine.committed(), expected);
        assert_eq!(out.requested, 0);
    }
}

#[test]
fn reaction_feedback_explains_rejected_contact_without_consuming_the_event() {
    use kirby_assist_core::fighters::fighter_kinds::LUCINA;
    use kirby_assist_core::policies::reaction_rules::Feedback;
    let catalog = Catalog::parse("[lucina.auto_react.test]\nstart_delay=0\nreaction=auto_roll:20:8\nactions=down_tilt:1\n").unwrap();
    let mut rules = Resolved::default();
    rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence: catalog.entries()[0].sequence }).unwrap();
    for (readiness, threat, deadline, reason) in [
        ([false; 3], false, Some(120.), Feedback::Readiness),
        ([true; 3], true, Some(120.), Feedback::IncomingThreat),
        ([true; 3], false, None, Feedback::Opening),
    ] {
        let mut engine = Engine::default();
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = deadline;
        let settings = AssistSettings { fighter_kind: LUCINA, ..Default::default() };
        assert_eq!(engine.sample_simple_ready(true, &rules, settings,
            GameplayContext { shield_threat: threat, ..context() }, target, None, readiness).owned, 0);
        assert_eq!(engine.feedback, reason);
        target[0].as_mut().unwrap().actionable_in = Some(120.);
        assert_ne!(engine.sample_simple_ready(true, &rules, settings,
            GameplayContext { motion_frame: 1., ..context() }, target, None, [true; 3]).requested & MAPPER_A, 0);
    }
}

#[test]
fn timing_resolver_rejects_ambiguous_inputs_and_unknown_jump_setup() {
    use kirby_assist_core::fighters::fighter_kinds::LUCINA;
    use kirby_assist_core::sequence_config::Action;
    let catalog = Catalog::parse("[lucina.auto_react.test]\nstart_delay=0\nreaction=auto_roll:20:8\nactions=forward_tilt:1\n").unwrap();
    for actions in [
        vec![Action::Input { buttons: MAPPER_A, stick: [0.4, 0.], frames: 1, relative: true }],
        vec![Action::Input { buttons: MAPPER_A, stick: [1., 1.], frames: 1, relative: true }],
        vec![Action::Input { buttons: MAPPER_A | MAPPER_B, stick: [0.; 2], frames: 1, relative: true }],
        vec![Action::Input { buttons: kirby_assist_core::shared::native_input::MAPPER_X,
            stick: [0.; 2], frames: 1, relative: true }, catalog.entries()[0].sequence.actions[0]],
    ] {
        let mut sequence = catalog.entries()[0].sequence;
        sequence.len = actions.len() as u8;
        sequence.actions[..actions.len()].copy_from_slice(&actions);
        let mut rules = Resolved::default();
        rules.add(Candidate { slot: PresetSlot::AutoReact as usize, index: 0, sequence }).unwrap();
        let mut target = targets(kirby_assist_core::fighters::native_states::ESCAPE_F, 10., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(120.);
        let mut engine = Engine::default();
        assert_eq!(engine.sample_simple_ready(true, &rules,
            AssistSettings { fighter_kind: LUCINA, ..Default::default() },
            context(), target, None, [true; 3]).owned, 0);
        assert_eq!(engine.feedback, kirby_assist_core::policies::reaction_rules::Feedback::UnknownTiming);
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
            let known = kirby_assist_core::fighters::fighter_data::named_move(kind, "Down Smash")
                .is_some_and(|data| !data.active.is_empty());
            assert_eq!(output.requested & MAPPER_A != 0, known,
                "fighter {kind}, event {status:#x}");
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
            AssistSettings { fighter_kind: kirby_assist_core::fighters::fighter_kinds::YOSHI,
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
        ("auto_roll", "up_special:4,drift:opponent:1:69"),
        ("auto_shield_grab", "input:r:0:0:4"),
    ]);
    assert_eq!(
        rules.automatic_ground_watch(0x3f),
        None,
        "literal grab and spin drift need no floor probes"
    );
    assert!(rules.automatic_needs_up_special(1));
    assert!(!rules.automatic_needs_up_special(0x7e));
}

#[test]
fn enabled_families_request_only_their_own_backup_and_dodge_observations() {
    use kirby_assist_core::policies::reaction_rules::AutomaticEvent;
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
fn ordinary_shield_backup_does_not_emit_up_b_or_require_its_native_transition() {
    use kirby_assist_core::policies::out_of_shield::AutomaticConfig;
    use kirby_assist_core::policies::out_of_shield::Context;
    use kirby_assist_core::policies::out_of_shield::OutOfShield;
    let ordinary = rules(&[("auto_shield_backup", "up_smash:4")]);
    let ordinary_backup = ordinary
        .automatic_sequence(kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldBackup)
        .expect("configured ordinary shield backup");
    let up_b = rules(&[("auto_shield_backup", "up_special:4")]);
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        if profiles.profile(kind).is_none() {
            continue;
        }
        let c = Context {
            object: 1,
            kind,
            status: kirby_assist_core::fighters::native_states::GUARD,
            motion: 1,
            frame: 0.,
            rate: 1.,
            grounded: true,
            stopped: false,
            position: [0.; 2],
            facing: 1.,
            shield_ready: true,
            can_grab: false,
            can_jump: true,
            can_up_special: false,
            threatened: false,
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
                        kirby_assist_core::policies::reaction_rules::AutomaticEvent::ShieldBackup,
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
            Context {
                can_jump: false,
                ..c
            },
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
                output.owned, 0,
                "unready/captured fighters must not release shield or receive a punish input"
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
    let recipe = Catalog::parse(
        "[bowser.roll.private]\nstart_delay=0\nactions=up_special:4,drift:opponent:1:69\n",
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let mut bowser = profiles.settings_for_fighter(Some(15), AssistSettings::default());
    bowser.enabled = true;
    bowser.sequence_overrides[2] = Some(recipe);
    assert_eq!(
        profiles
            .settings_for_fighter(Some(15), bowser)
            .sequence_overrides[2],
        Some(recipe)
    );
    for kind in [
        None,
        Some(-1),
        Some(22),
        Some(5),
        Some(28),
        Some(90),
        Some(91),
    ] {
        let incoming = profiles.settings_for_fighter(kind, bowser);
        assert!(incoming.sequence_overrides.iter().all(Option::is_none));
        if profiles.profile(kind.unwrap_or(-1)).is_none() {
            assert!(!incoming.enabled);
        }
    }
}

#[test]
fn grounded_jump_attack_uses_the_fighters_combined_startup_and_jump_permission() {
    use kirby_assist_core::fighters::{fighter_kinds::YOSHI, native_states::ESCAPE_F};
    let rules = rules(&[("auto_roll", "opponent_input:a+x:0:0:1")]);
    for (can_jump, deadline, expected) in [(false, 15., false), (true, 6., false), (true, 7., true)] {
        let mut target = targets(ESCAPE_F, 8., 0.);
        target[0].as_mut().unwrap().vulnerable_in = Some(0.);
        target[0].as_mut().unwrap().actionable_in = Some(deadline);
        let output = Engine::default().sample_simple_ready(true, &rules,
            AssistSettings { fighter_kind: YOSHI, ..Default::default() },
            GameplayContext { can_jump, ..context() }, target, None, [true; 3]);
        assert_eq!(output.requested & MAPPER_A != 0, expected);
    }
}
