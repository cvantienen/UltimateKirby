use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core as core_api;
#[path = "unit/mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_sequence_cstick, mapped_automatic_actions};
use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
use kirby_assist_core::shared::controller::action_owner::Intent;
use kirby_assist_core::shared::controller::action_owner::Owner;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
use kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS;
use kirby_assist_core::manual_controls::ManualOverlay;
use kirby_assist_core::manual_controls::TurboOutput;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::policies::out_of_shield::AutomaticConfig;
use kirby_assist_core::policies::out_of_shield::Context;
use kirby_assist_core::policies::out_of_shield::OutOfShield;
use kirby_assist_core::policies::reaction_rules::Candidate;
use kirby_assist_core::policies::reaction_rules::Engine;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;
fn c(frame: f32) -> Context {
    Context {
        object: 1,
        kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion: 1,
        frame,
        rate: 1.,
        stopped: false,
        grounded: true,
        position: [0.; 2],
        facing: 1.,
        shield_ready: true,
        can_grab: true,
        can_up_special: true,
        can_jump: false,
        threatened: false,
    }
}
fn lc(frame: f32) -> GameplayContext {
    GameplayContext {
        gameplay: true,
        held: true,
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        can_act: true,
        ..Default::default()
    }
}
fn targets(x: f32) -> [Option<Target>; 8] {
    [
        Some(Target {
            id: 2,
            status: kirby_assist_core::fighters::native_states::GUARD,
            motion: 2,
            frame: 0.,
            rate: 1.,
            position: [x, 0.],
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            velocity: [0.; 2],
            air_physics: None,
            vulnerable_in: Some(0.),
            actionable_in: Some(60.),
        }),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    ]
}
fn follow(target: Target) -> Opponent {
    Opponent {
        id: target.id,
        status: target.status,
        position: target.position,
        velocity: target.velocity,
        vulnerable: target.vulnerable_in == Some(0.),
        vulnerable_in: target.vulnerable_in,
        actionable_in: target.actionable_in,
        motion: Some(MotionTiming {
            kind: target.motion,
            frame: target.frame,
            rate: target.rate,
            remaining: target.actionable_in,
        }),
        ..Default::default()
    }
}
fn sample(
    o: &mut OutOfShield,
    allowed: bool,
    c: Context,
    lc: GameplayContext,
    t: [Option<Target>; 8],
) -> kirby_assist_core::shared::observations::gameplay::ControllerOutput {
    let locked_follow = o.target().and_then(|id| {
        t.iter()
            .flatten()
            .find(|target| target.id == id)
            .copied()
            .map(follow)
    });
    o.sample_automatic_configured(
        allowed,
        c,
        lc,
        t,
        locked_follow,
        true,
        22.,
        Some(12.),
        AssistSettings {
            fighter_kind: c.kind,
            ..Default::default()
        },
        explicit_backup(),
    )
}
fn explicit_backup() -> AutomaticConfig<'static> {
    static BACKUP: std::sync::OnceLock<kirby_assist_core::sequence_config::Sequence> =
        std::sync::OnceLock::new();
    static GRAB: std::sync::OnceLock<kirby_assist_core::sequence_config::Sequence> =
        std::sync::OnceLock::new();
    AutomaticConfig{shield_grab:Some(GRAB.get_or_init(||{
        Catalog::parse("[bowser.auto_react.grab]\nstart_delay=0\nreaction=auto_shield_grab:22:24\nactions=input:r:0:0:4\n").unwrap().entries()[0].sequence
    })),backup:Some(BACKUP.get_or_init(||{
        Catalog::parse("[bowser.auto_react.backup]\nstart_delay=0\nreaction=auto_shield_backup:22:24\nactions=up_special:4\n").unwrap().entries()[0].sequence
    })),..Default::default()}
}
#[test]
fn front_grab_wins_and_close_ungrabbable_targets_receive_up_b_in_the_same_observation() {
    for (x, grab_ready, velocity, expected) in [
        (10., true, 0., MAPPER_R | MAPPER_ZR),
        (-10., true, 0., MAPPER_B | MAPPER_ZR),
        (0., true, 0., MAPPER_B | MAPPER_ZR),
        (10., false, 0., MAPPER_B | MAPPER_ZR),
        (20., true, 2., 0),
    ] {
        let mut o = OutOfShield::new();
        let mut t = targets(x);
        t[0].as_mut().unwrap().velocity[0] = velocity;
        let out = sample(
            &mut o,
            true,
            Context {
                can_grab: grab_ready,
                ..c(0.)
            },
            lc(0.),
            t,
        );
        assert_eq!(
            out.requested, expected,
            "x={x},grab={grab_ready},velocity={velocity}"
        );
        if expected == 0 {
            assert_eq!(out, Default::default(), "projected contact outside range must not start a fallback");
            continue;
        }
        assert_eq!(out.owned, SEQUENCE_BUTTONS);
        assert_eq!(
            out.stick,
            Some(if expected & MAPPER_B != 0 {
                [0., 1.]
            } else {
                [0.; 2]
            })
        );
        assert_eq!(o.shield_up_b_pending(), expected & MAPPER_B != 0);
        assert_eq!(o.configured_committed(), expected & MAPPER_R != 0);
    }
}
#[test]
fn shieldstun_hitstop_and_unready_states_do_not_queue_or_neutralize_manual_control() {
    for case in 0..9 {
        let mut o = OutOfShield::new();
        let mut context = c(0.);
        let mut own = lc(0.);
        match case {
            0 => context.status = kirby_assist_core::fighters::native_states::GUARD_OFF,
            1 => context.stopped = true,
            2 => own.stopped = true,
            3 => context.can_up_special = false,
            4 => context.shield_ready = false,
            5 => context.grounded = false,
            6 => context.status = kirby_assist_core::fighters::native_states::status::WAIT,
            7 => own.gameplay = false,
            _ => {}
        }
        assert_eq!(
            sample(&mut o, case != 8, context, own, targets(-10.)).owned,
            0,
            "case {case}"
        );
        assert!(o.target().is_none());
        let ready = sample(&mut o, true, c(1.), lc(1.), targets(-10.));
        assert_eq!(
            ready.requested,
            MAPPER_B | MAPPER_ZR,
            "first ready observation, case {case}"
        );
    }
}
#[test]
fn fallback_range_vulnerability_and_status_are_current_and_bound_on_both_sides() {
    for (x, y, vulnerable, status, expected) in [
        (-22., 24., true, 0, true),
        (-22.01, 0., true, 0, false),
        (-10., 24.01, true, 0, false),
        (-10., 0., false, 0x20, false),
        (-10., 0., true, 0x41, false),
        (-10., 0., true, 0x77, false),
        (10., 0., true, 0x2c, true),
        (10., 0., true, 0x53, true),
        (-10., 0., false, 0x53, false),
        (f32::NAN, 0., true, 0, false),
    ] {
        let mut o = OutOfShield::new();
        let mut ts = targets(x);
        let t = ts[0].as_mut().unwrap();
        t.position[1] = y;
        t.status = status;
        t.vulnerable_in = if vulnerable { Some(0.) } else { None };
        let out = sample(
            &mut o,
            true,
            Context {
                can_grab: false,
                status: kirby_assist_core::fighters::native_states::GUARD_ON,
                ..c(0.)
            },
            lc(0.),
            ts,
        );
        assert_eq!(out.requested & MAPPER_B != 0, expected);
        assert_eq!(out.owned != 0, expected);
    }
}
#[test]
fn failed_or_crossed_grab_hands_to_up_b_without_mixing_inputs_or_adding_a_release_frame() {
    let mut o = OutOfShield::new();
    assert_eq!(
        sample(&mut o, true, c(0.), lc(0.), targets(10.)).requested,
        MAPPER_R | MAPPER_ZR
    );
    let out = sample(&mut o, true, c(1.), lc(1.), targets(-10.));
    assert_eq!(out.requested, MAPPER_B | MAPPER_ZR);
    assert!(!o.automatic_grab_pending());
    assert!(o.shield_up_b_pending());
    let mut o = OutOfShield::new();
    assert_ne!(sample(&mut o, true, c(0.), lc(0.), targets(10.)).requested & MAPPER_R, 0);
    o.mapped_grab(0, 2);
    for n in 1..4 {
        assert_eq!(sample(&mut o, true, c(0.), lc(0.), targets(10.)).requested, 0);
        o.delivery_tick(n);
        assert!(o.grab_delivery_pending());
    }
    assert_eq!(
        sample(&mut o, true, c(0.), lc(0.), targets(10.)).requested,
        0,
        "delivered grab must settle without queuing a throw-producing Up-B"
    );
}
#[test]
fn fallback_is_bounded_by_delivered_packets_and_releases_on_native_start_or_manual_escape() {
    let mut o = OutOfShield::new();
    let ctx = Context { rate: 0., ..c(0.) };
    let own = GameplayContext {
        motion_rate: 0.,
        ..lc(0.)
    };
    for tick in 0..4 {
        for _ in 0..8 {
            assert_eq!(
                sample(&mut o, true, ctx, own, targets(-10.)).requested,
                MAPPER_B | MAPPER_ZR
            );
        }
        o.mapped_up_special(tick, 999);
        o.mapped_up_special(tick, 2);
        o.mapped_up_special(tick, 2);
    }
    assert_eq!(sample(&mut o, true, ctx, own, targets(-10.)).owned, 0);
    assert!(
        o.up_b_receipt_pending(),
        "a delivered packet may still receive native confirmation; no more B is sent"
    );
    for tick in 4..24 {
        o.delivery_tick(tick);
        assert_eq!(sample(&mut o, true, ctx, own, targets(-10.)).owned, 0);
    }
    assert!(
        o.target().is_none(),
        "passive confirmation is bounded even with frozen motion clocks"
    );
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::GUARD_OFF,
        kirby_assist_core::fighters::native_states::CATCH,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
    ] {
        let mut o = OutOfShield::new();
        sample(&mut o, true, c(0.), lc(0.), targets(-10.));
        assert_eq!(
            sample(
                &mut o,
                true,
                Context { status, ..c(1.) },
                lc(1.),
                targets(-10.)
            )
            .owned,
            0,
            "{status:#x}"
        );
        assert!(o.target().is_none());
    }
    let mut o = OutOfShield::new();
    sample(&mut o, true, c(0.), lc(0.), targets(-10.));
    assert_eq!(sample(&mut o, false, c(1.), lc(1.), targets(-10.)).owned, 0);
}
#[test]
fn native_grab_acceptance_safety_and_dodge_are_never_replaced_by_the_fallback() {
    let mut o = OutOfShield::new();
    sample(&mut o, true, c(0.), lc(0.), targets(10.));
    assert_eq!(
        sample(
            &mut o,
            true,
            Context {
                status: kirby_assist_core::fighters::native_states::CATCH,
                ..c(1.)
            },
            lc(1.),
            targets(-10.)
        )
        .owned,
        0
    );
    for owner in [
        Owner::Safety,
        Owner::Ledge,
        Owner::AutoReact,
        Owner::GrabDodge,
    ] {
        let mut arbiter = ActionOwnership::new();
        arbiter.select(true, &[Intent::input_sequence(owner, SEQUENCE_BUTTONS)]);
        let mut o = OutOfShield::new();
        assert_eq!(
            sample(
                &mut o,
                arbiter.allows(Owner::OutOfShield),
                c(0.),
                lc(0.),
                targets(-10.)
            )
            .owned != 0,
            matches!(owner, Owner::Ledge | Owner::AutoReact),
            "{owner:?}"
        );
    }
}
#[test]
fn roll_up_b_wins_before_new_shield_fallback_and_only_delivery_locks_the_fallback() {
    let cat = Catalog::parse(
        "[bowser.auto_react.up_b]\nstart_delay=0\nreaction=auto_roll:40:12\nactions=up_special:4\n",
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
    let mut ts = targets(-10.);
    ts[0].as_mut().unwrap().status = kirby_assist_core::fighters::native_states::ESCAPE_F;
    let mut e = Engine::default();
    let mut o = OutOfShield::new();
    let reaction = e.sample_simple(true, &rules, AssistSettings { fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER, ..Default::default() }, lc(0.), ts, None);
    assert_ne!(reaction.requested & MAPPER_B, 0);
    assert_eq!(
        sample(&mut o, reaction.owned == 0, c(0.), lc(0.), ts).owned,
        0
    );
    for delivered in [false, true] {
        let mut o = OutOfShield::new();
        let proposal = sample(&mut o, true, c(0.), lc(0.), targets(-10.));
        assert_eq!(proposal.requested, MAPPER_B | MAPPER_ZR);
        if delivered {
            o.mapped_up_special(0, 2);
        }
        let out = sample(&mut o, true, c(1.), lc(1.), targets(10.));
        let button = if delivered { MAPPER_B } else { MAPPER_R };
        assert_eq!(out.requested, button | MAPPER_ZR);
        assert_eq!(o.automatic_grab_pending(), !delivered);
        assert_eq!(o.up_b_receipt_pending(), delivered);
    }
}
#[test]
fn fallback_reaches_without_stale_grab_cstick_or_tap_jump_input() {
    let mut o = OutOfShield::new();
    let out = sample(&mut o, true, c(0.), lc(0.), targets(-10.));
    let mut overlay = ManualOverlay::default();
    overlay.apply_controls(
        ButtonTrace::default(),
        [0.; 2],
        TurboOutput::default(),
        0,
        MAPPER_R,
        SEQUENCE_BUTTONS,
    );
    let raw = overlay.apply_controls(
        ButtonTrace {
            held: GAMEPLAY_BUTTONS,
            previous: GAMEPLAY_BUTTONS,
            ..Default::default()
        },
        [-1., -1.],
        TurboOutput {
            stick: out.stick,
            ..Default::default()
        },
        0,
        out.requested,
        out.owned,
    );
    assert_eq!(
        raw.buttons.held & GAMEPLAY_BUTTONS,
        (MAPPER_B | MAPPER_ZR)
    );
    assert_ne!(raw.buttons.pressed & MAPPER_B, 0);
    assert_eq!(
        exclusive_sequence_stick(out.owned, out.stick),
        Some([0., 1.])
    );
    assert_eq!(
        mapped_automatic_actions(mapped_sequence_cstick(0xffff, [0.; 2]), out.requested)
            & (0x4 | 0x40 | 0x80),
        0
    );
    assert_ne!(
        mapped_automatic_actions(0xffff, out.requested) & 0x8,
        0,
        "explicit guard is retained for direct OOS"
    );
    assert_eq!(mapped_sequence_cstick(0x882, [0.; 2]), 0x802);
}

#[test]
fn any_legal_front_grab_wins_over_a_nearer_rear_fallback_and_lost_targets_release() {
    let mut ts = targets(-1.);
    ts[1] = ts[0].map(|t| Target {
        id: 3,
        position: [20., 0.],
        ..t
    });
    let mut o = OutOfShield::new();
    assert_eq!(
        sample(&mut o, true, c(0.), lc(0.), ts).requested,
        MAPPER_R | MAPPER_ZR
    );
    assert_eq!(o.target(), Some(3));
    for invalid in 0..4 {
        let mut o = OutOfShield::new();
        sample(&mut o, true, c(0.), lc(0.), targets(-10.));
        let mut next = targets(-10.);
        match invalid {
            0 => next[0] = None,
            1 => next[0].as_mut().unwrap().vulnerable_in = None,
            2 => next[0].as_mut().unwrap().position[0] = -23.,
            _ => next[0].as_mut().unwrap().id = 3,
        }
        assert_eq!(sample(&mut o, true, c(1.), lc(1.), next).owned, 0);
        assert!(o.target().is_none());
    }
}

#[test]
fn cancelled_fallback_can_choose_a_new_legal_grab_without_an_empty_decision_frame() {
    let mut o = OutOfShield::new();
    sample(&mut o, true, c(0.), lc(0.), targets(-10.));
    let mut next = targets(10.);
    next[0].as_mut().unwrap().id = 3;
    let out = sample(&mut o, true, c(1.), lc(1.), next);
    assert_eq!(out.requested, MAPPER_R | MAPPER_ZR);
    assert_eq!(o.target(), Some(3));
    assert!(!o.shield_up_b_pending());
}

#[test]
fn fresh_grab_after_cancelled_fallback_blocks_competing_roll() {
    let cat = Catalog::parse(
        "[bowser.auto_react.up_b]\nstart_delay=0\nreaction=auto_roll:40:12\nactions=up_special:4\n",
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
    let mut o = OutOfShield::new();
    let mut owner = ActionOwnership::new();
    let mut engine = Engine::default();
    let first = sample(&mut o, true, c(0.), lc(0.), targets(-10.));
    owner.select(
        true,
        &[Intent::input_sequence(Owner::OutOfShield, first.owned)],
    );
    let mut next = targets(10.);
    next[0].as_mut().unwrap().id = 3;
    next[1] = next[0].map(|t| Target {
        id: 4,
        status: kirby_assist_core::fighters::native_states::ESCAPE_F,
        position: [-15., 0.],
        ..t
    });
    assert!(o.reserves_input(first));
    assert!(!owner.allows(Owner::AutoReact));
    let proposed = sample(&mut o, true, c(1.), lc(1.), next);
    assert_ne!(proposed.requested & MAPPER_R, 0);
    assert!(
        !o.shield_up_b_pending(),
        "the old fallback was canceled before new admission"
    );
    owner.release(Owner::OutOfShield);
    assert!(o.reserves_input(proposed), "the replacement grab owns this observation");
    let out = engine.sample_simple(
        owner.allows(Owner::AutoReact) && !o.reserves_input(proposed),
        &rules,
        AssistSettings { fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER, ..Default::default() },
        lc(1.),
        next,
        None,
    );
    assert_eq!(out.owned, 0);
    assert_eq!(o.target(), Some(3));
}

#[test]
fn shielded_up_b_fallback_does_not_create_implicit_follow_through() {
    let mut o = OutOfShield::new();
    assert_eq!(
        sample(&mut o, true, c(0.), lc(0.), targets(-10.)).requested,
        MAPPER_B | MAPPER_ZR
    );
    o.mapped_up_special(0, 2);
    let c = Context {
        status: kirby_assist_core::fighters::native_states::fighter_status::KOOPA_SPECIAL_HI_G,
        frame: 1.,
        ..c(1.)
    };
    let ended = o.sample_automatic_configured(
        true,
        c,
        GameplayContext {
            status: kirby_assist_core::fighters::native_states::fighter_status::KOOPA_SPECIAL_HI_G,
            motion_frame: 1.,
            ..lc(1.)
        },
        targets(-10.),
        None,
        true,
        22.,
        Some(8.),
        AssistSettings {
            fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
            ..Default::default()
        },
        explicit_backup(),
    );
    assert_eq!(ended.owned, 0);
    assert_eq!(ended.stick, None);
    assert!(o.target().is_none());
}

#[test]
fn supplied_bowser_dodge_sequences_keep_independent_authored_drift_durations() {
    use kirby_assist_core::sequence_config::{Action, Direction};
    let catalog = Catalog::parse(include_str!(
        "fixtures/legacy_sequences.txt"
    ))
    .unwrap();
    for (id, frames) in [
        ("auto_roll", 50),
        ("auto_spot_dodge", 10),
        ("auto_air_dodge", 69),
    ] {
        let e = catalog
            .entries()
            .iter()
            .find(|e| e.fighter_kind == kirby_assist_core::fighters::fighter_kinds::BOWSER && e.choice == id)
            .unwrap();
        assert_eq!(e.sequence.start_delay, 0);
        assert_eq!(e.sequence.actions().len(), 2);
        assert_eq!(
            e.sequence.actions()[1],
            Action::Drift {
                direction: Direction::Opponent,
                strength: 1.,
                frames
            }
        );
    }
}

#[test]
fn runtime_suspension_clears_output_but_preserves_delivered_grab_receipt() {
    use kirby_assist_core::policies::out_of_shield::Runtime;
    let mut runtime = Runtime::new();
    runtime.evaluate(|policy| sample(policy, true, c(1.), lc(1.), targets(8.)));
    assert_ne!(runtime.output().requested & MAPPER_R, 0);
    let target = runtime.policy().target().unwrap();
    runtime.acknowledge_grab(1, target);
    assert!(runtime.policy().grab_delivery_pending());
    runtime.suspend_automatic();
    assert_eq!(runtime.output(), Default::default());
    assert!(runtime.policy().grab_delivery_pending());
    runtime.reset();
    assert!(!runtime.policy().grab_delivery_pending());
}

#[test]
fn releasing_a_held_button_keeps_one_frame_shield_responses_and_rechecks_range() {
    use kirby_assist_core::fighters::native_states::GUARD_DAMAGE;
    use kirby_assist_core::policies::out_of_shield::Runtime;
    for (actions, x, button) in [
        ("up_special:1", -8., MAPPER_B),
        ("up_special:1,wait:2", -8., MAPPER_B),
        ("input:r:0:0:1", 8., MAPPER_R),
    ] {
        let backup = button == MAPPER_B;
        let name = if backup { "backup" } else { "grab" };
        let config = Catalog::parse(&format!(
            "[bowser.auto_react.{name}]\nstart_delay=0\nreaction=auto_shield_{name}:22:24\nactions={actions}\n"
        )).unwrap();
        let recipe = &config.entries()[0].sequence;
        for next_x in [x, 100.] {
            let mut runtime = Runtime::new();
            for (frame, distance) in [(1., x), (2., next_x)] {
                let own = c(frame);
                let status = if frame == 1. { GUARD_DAMAGE } else { own.status };
                assert!(runtime.admit_hit(true, status, own));
                runtime.evaluate(|policy| policy.sample_automatic_configured(
                    true, own, lc(frame), targets(distance), None, true, 22., Some(12.),
                    AssistSettings { fighter_kind: own.kind, ..Default::default() },
                    AutomaticConfig { shield_grab: (!backup).then_some(recipe), backup: backup.then_some(recipe) },
                ));
                assert_eq!(runtime.output().requested & button != 0, distance == x, "{actions} {frame}");
                if frame == 1. {
                    assert!(runtime.defer_initial_press());
                    assert_eq!(runtime.output().requested, MAPPER_ZR);
                    assert_eq!(runtime.output().stick, None);
                }
            }
        }
    }
}

#[path = "support/delay.rs"]
mod delay;

#[test]
fn delayed_shield_replies_do_not_switch_moves_while_waiting_for_native_startup() {
    use kirby_assist_core::fighters::native_states::{fighter_status, status};
    for link in delay::links() {
        for (x, button, startup) in [
            (8., MAPPER_R, status::CATCH),
            (-10., MAPPER_B, fighter_status::KOOPA_SPECIAL_HI_G),
        ] {
            let mut policy = OutOfShield::new();
            for (tick, frame) in link.polls() {
                let started = frame >= link.arrival();
                let mut ctx = c(frame.into());
                if started {
                    ctx.status = startup;
                }
                let own = GameplayContext {
                    status: ctx.status,
                    input_delay: link.delay.into(),
                    sequence_input_delay: link.delay.into(),
                    ..lc(frame.into())
                };
                let out = sample(&mut policy, true, ctx, own, targets(x));
                let action = out.requested & (MAPPER_R | MAPPER_B);
                if tick == 0 {
                    assert_eq!(action, button, "{link:?}");
                }
                if started {
                    assert_eq!(action, 0, "{link:?} frame {frame}");
                    break;
                }
                assert!(action == button || action == 0, "{link:?} frame {frame}");
                if action == MAPPER_R {
                    policy.mapped_grab(tick, 2);
                }
                if action == MAPPER_B {
                    policy.mapped_up_special(tick, 2);
                }
                policy.delivery_tick(tick);
            }
        }
    }
}
