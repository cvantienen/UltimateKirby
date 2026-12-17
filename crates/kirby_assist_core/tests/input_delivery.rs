//! Final controller delivery regressions shared by ledge/button/Auto react tapes.
use kirby_assist_core as core_api;
#[path = "unit/mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_sequence_cstick, mapped_automatic_actions, mapped_spacing_attack, mapped_spacing_input, mapped_guard_release, mapped_literal_buttons};
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::manual_controls::ManualOverlay;
use kirby_assist_core::manual_controls::TurboOutput;
use kirby_assist_core::manual_controls::LEFT_STICK_DIRECTIONS;
use kirby_assist_core::policies::ledge_trap::InputTimeline;
use kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::observations::gameplay::Opponent;
#[test]
fn reliability_replay_preserves_reports_and_delivery_identity_in_both_layouts() {
    use kirby_assist_core::shared::reliability::{ActionLifecycle, ActionPhase, ClockDomain, DecisionRecord, DecisionTrace};
    use kirby_assist_core::shared::observations::observation::SnapshotId;
    use kirby_assist_core::shared::controller::action_owner::Owner;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let replay = || {
            let mut overlay = ManualOverlay::default();
            let mut trace = DecisionTrace::<16>::new();
            trace.set_enabled(true);
            let mut lifecycle = ActionLifecycle::default();
            let snapshot = SnapshotId { generation: 1, update: 1, local: 2 };
            let mut reports = Vec::new();
            for (tick, requested) in [MAPPER_A, MAPPER_A, 0, 0].into_iter().enumerate() {
                lifecycle.select(snapshot);
                assert!(lifecycle.submit(snapshot));
                let raw = ButtonTrace { held: MAPPER_L, previous: MAPPER_L, ..Default::default() };
                let consumed = fallback_menu_buttons(layout, true, 0, layout.binding_ownership(MAPPER_L));
                let report = overlay.apply_controls(raw, [0.; 2], TurboOutput::default(),
                    consumed, layout.physical_buttons(requested), layout.physical_owned_buttons(MAPPER_A));
                assert_eq!(report.buttons.held & MAPPER_L, 0);
                assert!(lifecycle.mapped(snapshot));
                assert!(!lifecycle.confirm(snapshot, false));
                trace.push(DecisionRecord { snapshot, input_tick: tick as i64,
                    owner: Some(Owner::Ledge), target: None, phase: ActionPhase::Mapped,
                    clock: ClockDomain::DeliveryPoll, requested, observed: report.buttons.held,
                    rejection: None, proposed: 0, blocked: 0, tech_reason: Default::default(), tech_cooldown: 0 });
                reports.push(report.buttons);
            }
            (reports, trace.records().copied().collect::<Vec<_>>())
        };
        let first = replay();
        assert_eq!(first, replay());
        assert_ne!(first.0[0].pressed, 0);
        assert_eq!(first.0[1].pressed, 0);
        assert_ne!(first.0[2].released, 0);
        assert_eq!(first.0[3].held, 0);
    }
}

#[test]
fn battle_fallback_reserves_l_in_both_layouts_without_eating_normal_actions() {
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let builtin = layout.binding_ownership(MAPPER_L);
        let reserved = fallback_menu_buttons(layout, true, MAPPER_MINUS, builtin);
        let mut overlay = ManualOverlay::default();
        let raw = ButtonTrace {
            held: MAPPER_L | MAPPER_A,
            previous: MAPPER_L,
            pressed: MAPPER_A,
            released: 0,
        };
        let result = overlay.apply_controls(raw, [0.; 2], TurboOutput::default(), reserved, 0, 0);
        assert_eq!(result.buttons.held, MAPPER_A);
        assert_eq!(result.buttons.previous & MAPPER_L, 0);
        assert_eq!(
            fallback_menu_buttons(layout, false, builtin | MAPPER_MINUS, builtin),
            MAPPER_MINUS
        );
    }
}

#[test]
fn reserved_counter_and_spacing_keys_do_not_count_as_manual_attacks_or_jumps() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::manual_controls::ManualTakeover;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let held = MAPPER_L | MAPPER_X;
        let reserved = menu_button_reservation(true, 0, layout.binding_ownership(held));
        let mut manual = ManualTakeover::default();
        manual.sample(layout.takeover_buttons(layout.unreserved_buttons(held, reserved)), [0.; 4]);
        assert!(manual.stationary_assist(status::WAIT));
        let (attack, _, aim) = spacing_air_controls(
            layout, layout.unreserved_buttons(held, reserved), MAPPER_A, [-1., 0.], [1., 0.],
        );
        assert_eq!((attack, aim), (MAPPER_A, [1., 0.]));

        let held_with_jump = held | layout.physical_buttons(MAPPER_Y);
        let (attack, _, aim) = spacing_air_controls(
            layout, layout.unreserved_buttons(held_with_jump, reserved), MAPPER_A, [-1., 0.], [1., 0.],
        );
        assert_eq!((attack, aim), (0, [0.; 2]));
        let held_with_special = held | MAPPER_B;
        manual.sample(
            layout.takeover_buttons(layout.unreserved_buttons(held_with_special, reserved)),
            [0.; 4],
        );
        assert!(!manual.stationary_assist(status::WAIT));
    }
}

#[test]
fn raw_attack_tap_preserves_manual_jump_and_releases_without_rewriting_history() {
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let jump = layout.physical_buttons(MAPPER_X);
        let attack = layout.physical_buttons(MAPPER_A);
        let human = ButtonTrace { held: jump, previous: jump, ..Default::default() };
        let mut overlay = ManualOverlay::default();
        let mut poll = |requested| overlay.apply_controls(
            human, [0.; 2], TurboOutput::default(), 0, requested, attack,
        ).buttons;
        let first = poll(attack);
        assert_eq!((first.held, first.pressed), (jump | attack, attack));
        assert_eq!(poll(attack).pressed, 0);
        let last = poll(0);
        assert_eq!((last.held, last.released), (jump, attack));
    }
}

#[test]
fn selected_receipts_require_raw_delivery_without_spending_retry_observations() {
    use kirby_assist_core::shared::controller::action_owner::Owner;
    let requirements = ReceiptRequirements {
        reflect: true,
        counter: true,
        spacing: true,
        grab_target: Some(2),
        dodge_punish_target: Some(3),
        dodge_target: Some(4),
        up_special: Some((5, Owner::OutOfShield)),
    };
    for grab in [false, true] {
        for special in [false, true] {
            let delivered = requirements.with_raw_delivery(grab, special);
            assert_eq!(delivered.reflect, special);
            assert_eq!(delivered.grab_target, grab.then_some(2));
            assert_eq!(delivered.dodge_punish_target, grab.then_some(3));
            assert_eq!(
                delivered.up_special,
                special.then_some((5, Owner::OutOfShield))
            );
            assert!(delivered.counter);
            assert!(delivered.spacing);
            assert_eq!(delivered.dodge_target, Some(4));
        }
    }
    assert_eq!(
        ReceiptRequirements::default().with_raw_delivery(true, true),
        Default::default()
    );
}

#[test]
fn selected_proposal_metadata_preserves_freshness_and_grounded_grab_precedence() {
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::shared::controller::action_owner::Owner;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
    let metadata = ProposalMetadata {
        right_stick: Some([1., 0.]),
        right_stick_active: true,
        walking: true,
    };
    let owned = ControllerOutput {
        owned: MAPPER_A,
        ..Default::default()
    };
    for owner in [
        Owner::Ledge,
        Owner::RollRead,
        Owner::OptionRead,
        Owner::OutOfShield,
        Owner::Spacing,
        Owner::Defense,
    ] {
        assert_eq!(
            metadata.cancel_right_stick(Some(owner), owned, situation::AIR, true),
            Some([1., 0.])
        );
        assert_eq!(
            metadata.cancel_right_stick(Some(owner), owned, situation::AIR, false),
            None
        );
    }
    let grab = ControllerOutput {
        requested: MAPPER_R,
        ..owned
    };
    assert_eq!(
        metadata.cancel_right_stick(Some(Owner::OutOfShield), grab, situation::GROUND, false),
        Some([0.; 2])
    );
    assert_eq!(
        metadata.cancel_right_stick(Some(Owner::Counter), owned, situation::AIR, true),
        Some([0.; 2])
    );
    assert_eq!(
        metadata.cancel_right_stick(
            Some(Owner::Spacing),
            Default::default(),
            situation::GROUND,
            true
        ),
        None
    );
    for owner in [Owner::RollRead, Owner::OptionRead] {
        assert_eq!(
            metadata.cancel_right_stick(Some(owner), Default::default(), situation::AIR, true),
            None
        );
    }
    let inactive = ProposalMetadata {
        right_stick_active: false,
        ..metadata
    };
    assert_eq!(
        inactive.cancel_right_stick(Some(Owner::OutOfShield), owned, situation::AIR, true),
        None
    );
    assert_eq!(
        metadata.cancel_right_stick(
            Some(Owner::OutOfShield),
            Default::default(),
            situation::AIR,
            true
        ),
        Some([1., 0.])
    );
    assert_eq!(
        ProposalMetadata::default().cancel_right_stick(None, owned, situation::AIR, true),
        None
    );
}

#[test]
fn spacing_delivery_drifts_in_air_and_preserves_manual_ground_input() {
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::auto_spacing::Config;
    use kirby_assist_core::policies::auto_spacing::Spacing;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        for airborne in [false, true] {
            for side in [-1., 1.] {
                for direction in [[side, 0.], [side, 0.5], [0., 1.], [0., -1.], [0.; 2]] {
                    let cfg = Config {
                        engagement_range: 0.,
                        ..Config::default()
                    };
                    let c = GameplayContext {
                        gameplay: true,
                        can_control: true,
                        can_act: true,
                        can_air_attack: true,
                        can_tilt: true,
                        can_down_tilt: true,
                        safe_ground: [true; 2],
                        facing: if direction[0] != 0. { side } else { 1. },
                        situation: if airborne {
                            situation::AIR
                        } else {
                            situation::GROUND
                        },
                        status: if airborne { status::FALL } else { status::WAIT },
                        ..Default::default()
                    };
                    let mut spacing = Spacing::default();
                    let mut overlay = ManualOverlay::default();
                    for tick in 1..=5 {
                        let out = spacing.sample(
                            tick,
                            true,
                            cfg,
                            c,
                            Some(Opponent {
                                position: [direction[0] * 10., direction[1] * 10.],
                                ..Default::default()
                            }),
                        );
                        let raw = overlay.apply_controls(
                            ButtonTrace {
                                held: layout.physical_buttons(MAPPER_X | MAPPER_B),
                                ..Default::default()
                            },
                            [side, -1.],
                            TurboOutput {
                                stick: out.controller.stick,
                            },
                            MAPPER_LEFT_STICK_HORIZONTAL,
                            layout.physical_buttons(out.controller.requested),
                            layout.physical_owned_buttons(out.controller.owned),
                        );
                        assert!(!out.attack);
                        let selected = if airborne {
                            [-if direction[0] < 0. { -1. } else { 1. }, 0.]
                        } else {
                            [side, -1.]
                        };
                        assert_eq!(raw.stick, selected);
                        assert_eq!(raw.buttons.held & MAPPER_LEFT_STICK_HORIZONTAL, 0);
                        assert_eq!(
                            raw.buttons.held & layout.physical_buttons(MAPPER_B),
                            layout.physical_buttons(MAPPER_B)
                        );
                        assert_eq!(
                            raw.buttons.held & layout.physical_buttons(MAPPER_X),
                            layout.physical_buttons(MAPPER_X)
                        );
                        let (buttons, left, right) = mapped_spacing_input(
                            MAPPED_JUMP | MAPPED_SPECIAL | MAPPED_GUARD | MAPPED_CATCH,
                            out.attack,
                            raw.stick,
                            out.right_stick,
                        );
                        assert_eq!(left, selected);
                        assert_eq!(right, [0.; 2]);
                        assert_eq!(buttons, MAPPED_JUMP);
                        let (attack_buttons, _, _) =
                            mapped_spacing_input(0, false, selected, out.right_stick);
                        assert_eq!(attack_buttons, mapped_spacing_attack(0, false, false));
                        spacing.mapped(tick);
                    }
                }
            }
        }
    }
}

#[test]
fn aerial_spacing_drift_delivers_exact_percentage() {
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::auto_spacing::Config;
    use kirby_assist_core::policies::auto_spacing::Spacing;
    for airborne in [true] {
        for side in [-1., 1.] {
            for strength in [0., 0.25, 0.5, 1.] {
                let c = GameplayContext {
                    gameplay: true,
                    can_control: true,
                    safe_ground: [true; 2],
                    situation: if airborne {
                        situation::AIR
                    } else {
                        situation::GROUND
                    },
                    status: if airborne { status::FALL } else { status::RUN },
                    ..Default::default()
                };
                let cfg = Config {
                    minimum_distance: 30.,
                    air_retreat_stick: strength,
                    ..Default::default()
                };
                let out = Spacing::default().sample(
                    1,
                    true,
                    cfg,
                    c,
                    Some(Opponent {
                        position: [side * 25., 0.],
                        ..Default::default()
                    }),
                );
                let raw = ManualOverlay::default().apply_controls(
                    ButtonTrace::default(),
                    [side, 0.],
                    TurboOutput {
                        stick: out.controller.stick,
                    },
                    sequence_flick_consumption(out.controller.owned, false),
                    out.controller.requested,
                    out.controller.owned,
                );
                assert!(!out.attack);
                assert_eq!(raw.stick, [-side * strength, 0.]);
                assert_eq!(
                    mapped_stick_axis(raw.stick[0]),
                    mapped_stick_axis(-side * strength)
                );
                if strength == 1. {
                    let direction = if side > 0. {
                        MAPPER_LEFT_STICK_LEFT
                    } else {
                        MAPPER_LEFT_STICK_RIGHT
                    };
                    assert_ne!(raw.buttons.pressed & direction, 0);
                }
            }
        }
    }
}

#[test]
fn counter_literal_delivery_survives_raw_mapping_loss_in_both_layouts() {
    use kirby_assist_core::fighters::auto_counter::Config;
    use kirby_assist_core::fighters::auto_counter::Context;
    use kirby_assist_core::fighters::auto_counter::Counter;
    use kirby_assist_core::fighters::auto_counter::Threat;
    use kirby_assist_core::fighters::fighter_kinds;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::timing::AnimationSample;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let mut counter = Counter::new();
        let c = Context {
            kind: fighter_kinds::LUCINA,
            situation: situation::AIR,
            recovery_input: false,
            can_special: true,
            stopped: false,
            animation: AnimationSample {
                object: 1,
                status: status::FALL,
                kind: 1,
                frame: 1.,
                auxiliary: 0.,
            },
        };
        let config = Config::for_fighter(fighter_kinds::LUCINA, Default::default()).unwrap();
        let out = counter.sample(
            true,
            Some(config),
            c,
            Some(Threat {
                id: 7,
                motion: 9,
                status: status::ATTACK,
                frame: 3.,
                in_frames: 1.,
            }),
        );
        assert_eq!(out.requested, MAPPER_B);
        let raw = ManualOverlay::default().apply_controls(
            ButtonTrace::default(),
            [1., 0.],
            TurboOutput { stick: out.stick },
            0,
            layout.physical_buttons(out.requested),
            layout.physical_owned_buttons(out.owned),
        );
        assert_eq!(raw.stick, [0., -1.]);
        let mapped = mapped_literal_buttons(MAPPED_ATTACK | MAPPED_GUARD, out.requested);
        assert_eq!(mapped & MAPPED_SPECIAL, MAPPED_SPECIAL);
        assert_eq!(mapped & (MAPPED_ATTACK | MAPPED_GUARD), 0);
        counter.mapped();
        assert!(counter.awaiting_receipt());
    }
}

#[test]
fn spacing_manual_walk_keeps_buttons_and_direction_but_removes_dash_flicks() {
    let cap = 0.49;
    for side in [-1., 1.] {
        let physical = MAPPER_A | MAPPER_X | MAPPER_LEFT_STICK_HORIZONTAL;
        let raw = ManualOverlay::default().apply_controls(
            ButtonTrace {
                held: physical,
                previous: physical,
                ..Default::default()
            },
            [side, 0.],
            TurboOutput {
                stick: Some(kirby_assist_core::manual_controls::auto_walk_stick(
                    [side, 0.],
                    cap * 100.,
                )),
                ..Default::default()
            },
            MAPPER_LEFT_STICK_HORIZONTAL,
            0,
            0,
        );
        assert_eq!(raw.stick, [side * cap, 0.]);
        assert_eq!(raw.buttons.held & MAPPER_LEFT_STICK_HORIZONTAL, 0);
        assert_eq!(
            raw.buttons.held & (MAPPER_A | MAPPER_X),
            MAPPER_A | MAPPER_X
        );
        assert!((mapped_stick_axis(raw.stick[0]) as f32 / 120.).abs() < 0.8);
    }
}

#[test]
fn partial_spacing_walk_suppresses_generated_direction_flicks() {
    let owned = MAPPER_LEFT_STICK_DIRECTIONS;
    for side in [-1.0, 1.0] {
        let mut overlay = ManualOverlay::default();
        let raw = overlay.apply_controls(
            ButtonTrace {
                held: MAPPER_A | MAPPER_LEFT_STICK_HORIZONTAL,
                ..Default::default()
            },
            [side, 0.0],
            TurboOutput {
                stick: Some([side * 0.6, 0.0]),
            },
            sequence_flick_consumption(owned, true),
            0,
            owned,
        );
        assert_eq!(raw.stick, [side * 0.6, 0.0]);
        assert_eq!(raw.buttons.held & MAPPER_LEFT_STICK_HORIZONTAL, 0);
        assert_eq!(raw.buttons.pressed & MAPPER_LEFT_STICK_HORIZONTAL, 0);
        assert_ne!(raw.buttons.held & MAPPER_A, 0);
    }
}

#[test]
fn move_input_axis_packet_replaces_competing_physical_direction_bits() {
    for stick in [[0., 0.6], [0., -0.6], [0.6, 0.], [0.; 2]] {
        let out = kirby_assist_core::policies::move_input::output(stick, MAPPER_A);
        let raw = MapperButtonOverlay::default().apply_raw(
            ButtonTrace {
                held: MAPPER_A | MAPPER_LEFT_STICK_DIRECTIONS | MAPPER_RIGHT_STICK_DIRECTIONS,
                ..Default::default()
            },
            out.requested,
            out.owned,
        );
        assert_eq!(raw.held, MAPPER_A);
        assert_eq!(out.stick, Some(stick));
    }
}

#[test]
fn ended_guard_releases_only_its_request_and_never_overwrites_the_next_owner() {
    use kirby_assist_core::policies::autopilot_guard::GuardClock;
    use kirby_assist_core::policies::autopilot_guard::GuardHold;
    let clock = GuardClock {
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion: 1,
        frame: 0.,
        rate: 0.,
        stopped: false,
    };
    for manual in [0, MAPPER_ZR] {
        let mut guard = GuardHold::default();
        let mut overlay = ManualOverlay::default();
        let human = ButtonTrace {
            held: manual,
            previous: manual,
            ..Default::default()
        };
        assert!(guard.sample_with_progress(true, true, clock, 4., None));
        overlay.apply_controls(
            human,
            [0.; 2],
            TurboOutput::default(),
            0,
            MAPPER_ZR,
            SEQUENCE_BUTTONS,
        );
        assert!(!guard.sample_with_progress(true, false, clock, 4., None));
        let released = overlay.apply_controls(human, [0.; 2], TurboOutput::default(), 0, 0, 0);
        assert_eq!(released.buttons.held & MAPPER_ZR, manual);
        for next in [MAPPER_A, MAPPER_B, MAPPER_ZR] {
            assert!(!guard.sample_with_progress(false, true, clock, 4., None));
            let out = overlay.apply_controls(
                human,
                [0.; 2],
                TurboOutput::default(),
                0,
                next,
                SEQUENCE_BUTTONS,
            );
            assert_eq!(out.buttons.held & (MAPPER_A | MAPPER_B | MAPPER_ZR), next);
        }
    }
}

#[test]
fn counter_down_special_and_retry_release_survive_held_physical_inputs() {
    use kirby_assist_core::fighters::auto_counter::Config;
    use kirby_assist_core::fighters::auto_counter::Context;
    use kirby_assist_core::fighters::auto_counter::Counter;
    use kirby_assist_core::fighters::auto_counter::Threat;
    use kirby_assist_core::fighters::fighter_kinds::LUCINA;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::timing::AnimationSample;
    let mut policy = Counter::new();
    let mut overlay = ManualOverlay::default();
    let config = Config {
        startup: 5.,
        input_delay: 0.,
        margin: 2.,
        half_width: 5.,
        height: 16.,
        half_depth: 5.,
    };
    let mut ctx = Context {
        kind: LUCINA,
        situation: situation::GROUND,
        recovery_input: false,
        can_special: true,
        stopped: false,
        animation: AnimationSample {
            object: 1,
            status: status::RUN,
            kind: 1,
            frame: 1.,
            auxiliary: 0.,
        },
    };
    let threat = Threat {
        id: 7,
        motion: 9,
        status: status::ATTACK,
        frame: 3.,
        in_frames: 6.,
    };
    for step in 0..4 {
        ctx.animation.frame = step as f32 + 1.;
        let selected = policy.sample(true, Some(config), ctx, Some(threat));
        if step == 1 {
            policy.poll_receipt(2);
            continue;
        }
        let raw = overlay.apply_controls(
            ButtonTrace {
                held: GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS,
                previous: GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS,
                ..Default::default()
            },
            [1., 1.],
            TurboOutput {
                stick: selected.stick,
                ..Default::default()
            },
            sequence_flick_consumption(selected.owned, false),
            selected.requested,
            selected.owned,
        );
        assert_eq!(raw.buttons.held & (GAMEPLAY_BUTTONS & !MAPPER_B), 0);
        if step == 2 {
            assert_eq!(raw.buttons.held & MAPPER_B, 0);
            policy.mapped_release();
        } else {
            assert_ne!(raw.buttons.held & MAPPER_B, 0);
            let stick = exclusive_sequence_stick(selected.owned, selected.stick).unwrap();
            assert_eq!(mapped_stick_axis(stick[0]), 0);
            assert_eq!(mapped_stick_axis(stick[1]), -127);
            policy.mapped();
            policy.poll_receipt(1);
        }
    }
}

fn tape(actions: &str) -> InputTimeline {
    let catalog = Catalog::parse(&format!(
        "[bowser.roll.test]\nstart_delay=0\nactions={actions}\n"
    ))
    .unwrap();
    InputTimeline::new(
        catalog.entries()[0].sequence,
        Opponent {
            id: 2,
            position: [10., 0.],
            ..Default::default()
        },
    )
}
fn observed_target() -> Option<Opponent> {
    Some(Opponent {
        id: 2,
        position: [10., 0.],
        ..Default::default()
    })
}
fn context(frame: f32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}
#[test]
fn full_drift_keeps_the_dash_edge_and_exact_strength_while_walk_suppresses_it() {
    for actions in [
        "drift:opponent:1:1, up_b:4",
        "run:opponent:10",
        "chase_if_far:5:1:14",
        "walk:opponent:10:50%",
    ] {
        let mut t = tape(actions);
        let out = t.sample(
            AssistSettings::default(),
            context(0.),
            observed_target(),
            None,
            0.,
        );
        let consumption = sequence_flick_consumption(out.owned, t.walking());
        let raw = ManualOverlay::default().apply_controls(
            ButtonTrace {
                held: GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS,
                previous: GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS,
                ..Default::default()
            },
            [-1., -1.],
            TurboOutput {
                stick: out.stick,
                ..Default::default()
            },
            consumption,
            out.requested,
            out.owned,
        );
        let walking = actions.starts_with("walk:");
        assert_eq!(raw.buttons.held & (1 << 21) != 0, !walking, "{actions}");
        let exact = exclusive_sequence_stick(out.owned, out.stick).unwrap();
        assert_eq!(
            mapped_stick_axis(exact[0]),
            if walking { 63 } else { 127 },
            "{actions}"
        );
        assert_eq!(
            raw.buttons.held & (GAMEPLAY_BUTTONS & !out.requested),
            0,
            "physical attacks/guard must be suppressed"
        );
        assert_eq!(raw.stick, exact);
    }
}
#[test]
fn a_one_frame_dash_advances_directly_to_up_b_without_manual_guard_or_jump() {
    let mut t = tape("drift:opponent:1:1, up_b:4, drift:opponent:1:65");
    let a = t.sample(
        AssistSettings::default(),
        context(0.),
        observed_target(),
        None,
        0.,
    );
    assert_eq!(a.stick, Some([1., 0.]));
    let b = t.sample(
        AssistSettings::default(),
        context(1.),
        observed_target(),
        None,
        0.,
    );
    assert_eq!(b.requested, MAPPER_B);
    assert_eq!(b.stick, Some([0., 1.]));
    let raw = ManualOverlay::default().apply_controls(
        ButtonTrace {
            held: GAMEPLAY_BUTTONS,
            pressed: GAMEPLAY_BUTTONS,
            ..Default::default()
        },
        [-1., -1.],
        TurboOutput {
            stick: b.stick,
            ..Default::default()
        },
        0,
        b.requested,
        b.owned,
    );
    assert_eq!(raw.buttons.held & GAMEPLAY_BUTTONS, MAPPER_B);
    assert_eq!(
        mapped_sequence_cstick(0x2 | 0x800 | 0x80, [0.; 2]),
        0x2 | 0x800
    );
    assert_eq!(exclusive_sequence_stick(b.owned, b.stick), Some([0., 1.]));
    let c = t.sample(
        AssistSettings::default(),
        context(2.),
        observed_target(),
        None,
        0.,
    );
    assert_eq!(c.requested, MAPPER_B);
}
#[test]
fn trigger_click_aliases_and_axes_cannot_leak_through_full_or_partial_takeovers() {
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let mut overlay = ManualOverlay::default();
        let raw = overlay.apply_controls(
            ButtonTrace {
                held: GAMEPLAY_BUTTONS,
                previous: GAMEPLAY_BUTTONS,
                pressed: GAMEPLAY_BUTTONS,
                ..Default::default()
            },
            [1., 1.],
            TurboOutput {
                stick: Some([1., 0.]),
                ..Default::default()
            },
            0,
            0,
            layout.physical_owned_buttons(SEQUENCE_BUTTONS),
        );
        assert_eq!(raw.buttons.held & GAMEPLAY_BUTTONS, 0);
        assert_eq!(raw.buttons.pressed & GAMEPLAY_BUTTONS, 0);
        assert_eq!(
            owned_trigger_axes([0.9, 0.8], raw.owned_buttons),
            [0., 0.]
        );
    }
    let raw = ManualOverlay::default().apply_controls(
        ButtonTrace {
            held: MAPPER_L | MAPPER_DIGITAL_L | MAPPER_R | MAPPER_DIGITAL_R,
            ..Default::default()
        },
        [0.; 2],
        TurboOutput::default(),
        MAPPER_L,
        0,
        0,
    );
    assert_eq!(raw.buttons.held, MAPPER_R | MAPPER_DIGITAL_R);
    assert_eq!(
        owned_trigger_axes([0.9, 0.8], raw.owned_buttons),
        [0., 0.8]
    );
    assert_eq!(owned_trigger_axes([0.9, 0.8], 0), [0.9, 0.8]);
    assert_eq!(exclusive_sequence_stick(MAPPER_X, Some([1., 0.])), None);
}
#[test]
fn explicit_shield_jump_and_cstick_commands_survive_the_final_exclusive_filter() {
    let all = 0x1ffff;
    assert_eq!(mapped_sequence_cstick(all, [1., 0.]), all);
    assert_eq!(mapped_sequence_cstick(0x10008, [0.; 2]), 0x10008);
    assert_eq!(mapped_sequence_cstick(0x8044, [0.; 2]), 0x8044);
    // A legitimate native grab result must retain its Guard/Attack components.
    assert_eq!(mapped_sequence_cstick(0x219, [0.; 2]), 0x219);
    // Recipe ZL is Jump; the native Jump result must survive without X/Y.
    assert_eq!(SEQUENCE_JUMP_BUTTONS & MAPPER_ZL, MAPPER_ZL);
    assert_eq!(SEQUENCE_GUARD_BUTTONS & MAPPER_ZL, 0);
}

#[test]
fn auto_react_rebases_a_crossed_one_frame_step_without_shortening_the_next_input() {
    let mut t = tape("drift:opponent:1:1, up_b:4, drift:opponent:1:65");
    t.allow_continuous_progress();
    assert_eq!(
        t.sample(
            AssistSettings::default(),
            context(0.),
            observed_target(),
            None,
            0.
        )
        .stick,
        Some([1., 0.])
    );
    for frame in [2., 3., 4., 5.] {
        let out = t.sample(
            AssistSettings::default(),
            context(frame),
            observed_target(),
            None,
            0.,
        );
        assert_eq!(
            out.requested, MAPPER_B,
            "Up-B must retain four complete input frames"
        );
        assert_eq!(out.stick, Some([0., 1.]));
    }
    let out = t.sample(
        AssistSettings::default(),
        context(6.),
        observed_target(),
        None,
        0.,
    );
    assert_eq!(out.requested, 0);
    assert_eq!(out.stick, Some([1., 0.]));
    assert!(!t.finished());
    // Ledge/button tapes keep strict gap handling unless explicitly opted in.
    let mut strict = tape("drift:opponent:1:1, up_b:4");
    strict.sample(
        AssistSettings::default(),
        context(0.),
        observed_target(),
        None,
        0.,
    );
    strict.sample(
        AssistSettings::default(),
        context(2.),
        observed_target(),
        None,
        0.,
    );
    assert!(strict.finished());
}

#[test]
fn a_saved_y_dash_grab_uses_native_r_without_running_a_custom_r3_binding() {
    use kirby_assist_core::config::button_bindings::Builtin;
    use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
    use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
    use kirby_assist_core::settings_menu::MenuSelection;
    assert_eq!(
        Catalog::parse("[bowser.r.rebound]\ndefault=true\nbuiltin=normal\n").unwrap_err(),
        "line 1: unknown situation r"
    );
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        for builtin in [
            Builtin::Normal,
            Builtin::LedgeAssist,
            Builtin::TurboTeabag,
            Builtin::LedgeTrump,
            Builtin::Counter,
            Builtin::CounterToggle,
            Builtin::LModeSwap,
        ] {
            let source=format!("[bowser.y.grab]\ndefault=true\nstart_delay=0\nactions=check:enemy_within:45:0,drift:opponent:1:1,opponent_input:r:0:0:1\n[bowser.r3.rebound]\ndefault=true\nbuiltin={}\n",builtin.token());
            let cat = Catalog::parse(&source).unwrap();
            let mut profiles = FighterProfiles::default();
            profiles.add_sequence_choices(&cat).unwrap();
            let p = &profiles.profile(15).unwrap().menu_options;
            let mut menu = MenuSelection::new(p);
            menu.set_binding_input(0, layout);
            menu.input_with_editing(0, p, false);
            menu.set_binding_input(MAPPER_Y, layout);
            let consumed = menu.input_with_editing(layout.policy_buttons(MAPPER_Y), p, false);
            assert_eq!(menu.preview_slot, Some(PresetSlot::Y));
            let selected = menu
                .choice(p, PresetSlot::Y, menu.choices[PresetSlot::Y as usize])
                .unwrap()
                .sequence;
            let e = Opponent {
                id: 2,
                position: [10., 0.],
                ..Default::default()
            };
            let mut t = InputTimeline::new(selected, e);
            let dash = t.sample(AssistSettings::default(), context(0.), Some(e), None, 0.);
            assert_eq!(dash.stick, Some([1., 0.]));
            assert_eq!(dash.requested, 0);
            let mut overlay = ManualOverlay::default();
            let human = ButtonTrace {
                held: MAPPER_Y,
                pressed: MAPPER_Y,
                ..Default::default()
            };
            overlay.apply_controls(
                human,
                [0.; 2],
                TurboOutput {
                    stick: dash.stick,
                    ..Default::default()
                },
                layout.physical_buttons(consumed),
                layout.physical_buttons(dash.requested),
                layout.physical_owned_buttons(dash.owned),
            );
            let grab = t.sample(AssistSettings::default(), context(1.), Some(e), None, 0.);
            assert_eq!(grab.requested, MAPPER_R);
            let out = overlay.apply_controls(
                human,
                [0.; 2],
                TurboOutput {
                    stick: grab.stick,
                    ..Default::default()
                },
                layout.physical_buttons(consumed),
                layout.physical_buttons(grab.requested),
                layout.physical_owned_buttons(grab.owned),
            );
            let native_grab = layout.physical_buttons(MAPPER_R);
            assert_eq!(
                out.buttons.held & GAMEPLAY_BUTTONS,
                native_grab,
                "{layout:?} {builtin:?}"
            );
            assert_eq!(out.buttons.pressed & native_grab, native_grab);
            assert_eq!(
                menu.preview_slot,
                Some(PresetSlot::Y),
                "generated native R never starts the custom R3 binding"
            );
            assert_eq!(
                mapped_sequence_cstick(0x219, [0.; 2]),
                0x219,
                "native grab does not turn into a jab"
            );
        }
    }
}
#[test]
fn shield_handback_never_quarantines_the_canonical_zl_jump_button() {
    use kirby_assist_core::manual_controls::AssistGuardHandoff;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let guard = layout.physical_buttons(SEQUENCE_GUARD_BUTTONS);
        let jump = layout.physical_buttons(MAPPER_ZL);
        let human = ButtonTrace {
            held: guard | jump,
            previous: guard | jump,
            ..Default::default()
        };
        let mut handback = AssistGuardHandoff::new();
        assert_eq!(
            handback.sample(true, human, guard, GAMEPLAY_BUTTONS, 0),
            guard
        );
        let blocked = handback.sample(false, human, guard, 0, 0);
        assert_eq!(blocked, guard);
        assert_eq!(blocked & jump, 0);
    }
}

#[test]
fn admission_escape_does_not_cancel_a_committed_owner_and_explicit_cancellation_releases() {
    use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::controller::action_owner::Owner;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let jumps = if layout == ControlLayout::Default {
            MAPPER_ZL
        } else {
            MAPPER_R | MAPPER_ZR
        };
        let shield = layout.physical_buttons(MAPPER_ZR);
        assert!(automatic_escape(layout, jumps, 0, true, true, MAPPER_B));
        assert!(automatic_escape(
            layout, shield, shield, true, false, MAPPER_B
        ));
        assert!(
            !automatic_escape(layout, shield, 0, true, true, MAPPER_B),
            "held shield still permits OOS reactions"
        );
        assert!(
            !automatic_escape(layout, shield, shield, false, true, 0),
            "ordinary shield does not disable automatic grabs"
        );
        assert!(
            !automatic_escape(layout, shield, shield, true, true, MAPPER_B),
            "fresh shield cannot cancel the grounded Up-B input"
        );
        assert!(
            automatic_escape(layout, shield, shield, true, true, 0),
            "fresh shield can leave follow-through"
        );
        let mut owner = ActionOwnership::default();
        owner.select(
            true,
            &[Intent::input_sequence(
                Owner::RollRead,
                kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS,
            )],
        );
        owner.set_automatic_suspended(automatic_escape(layout, jumps, jumps, true, true, MAPPER_B));
        assert!(owner.allows(Owner::RollRead));
        assert!(!owner.allows(Owner::OutOfShield));
        owner.release(Owner::RollRead);
        assert!(
            !owner.allows(Owner::RollRead),
            "suspension still blocks new admission after explicit cancellation"
        );
        let mut overlay = ManualOverlay::default();
        overlay.apply_controls(
            ButtonTrace::default(),
            [0.; 2],
            TurboOutput::default(),
            0,
            layout.physical_buttons(MAPPER_B),
            GAMEPLAY_BUTTONS,
        );
        let out = overlay.apply_controls(
            ButtonTrace {
                held: jumps,
                pressed: jumps,
                ..Default::default()
            },
            [0.; 2],
            TurboOutput::default(),
            0,
            0,
            0,
        );
        assert_eq!(out.buttons.held & jumps, jumps);
        assert_eq!(out.buttons.held & layout.physical_buttons(MAPPER_B), 0);
        let mut ledge = ActionOwnership::default();
        ledge.select(
            true,
            &[Intent::input_sequence(
                Owner::Ledge,
                kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS,
            )],
        );
        ledge.set_automatic_suspended(true);
        assert_eq!(ledge.current_owner(), Some(Owner::Ledge));
        assert!(
            ledge.allows(Owner::Safety),
            "native safety may preempt a committed ledge tape"
        );
        ledge.release(Owner::Ledge);
        assert!(
            ledge.allows(Owner::Safety),
            "suspension does not block safety after release"
        );
    }
}

#[test]
fn up_b_mapper_filter_removes_unrequested_jump_guard_but_preserves_native_grab_and_jump() {
    let native = 0x1 | 0x2 | 0x4 | 0x8 | 0x40 | 0x2000;
    assert_eq!(
        mapped_automatic_actions(native, MAPPER_B),
        0x1 | 0x2 | 0x2000,
        "Up-B must not tap-jump or add shield"
    );
    assert_eq!(
        mapped_automatic_actions(native, 0),
        0x1 | 0x2 | 0x2000,
        "drift must not roll from stale Guard"
    );
    for jump in [MAPPER_X, MAPPER_Y, MAPPER_ZL] {
        assert_eq!(mapped_automatic_actions(native, jump) & (0x4 | 0x40), 0x4);
    }
    for guard in [MAPPER_R, MAPPER_ZR] {
        assert_eq!(
            mapped_automatic_actions(native, guard) & (0x8 | 0x1),
            0x8 | 0x1,
            "grab retains Guard plus Attack"
        );
    }
    assert_eq!(
        mapped_automatic_actions(native, MAPPER_B | MAPPER_ZR) & 0x8,
        0x8,
        "direct OOS guard is explicit"
    );
}

#[test]
fn a_recent_but_previous_update_packet_cannot_replay_a_dash_grab_or_special() {
    use kirby_assist_core::shared::observations::observation::input_update_current;
    for actions in ["up_b:4", "side_b:4", "grab:4", "drift:opponent:1:4"] {
        let mut timeline = tape(actions);
        let proposed = timeline.sample(
            AssistSettings::default(),
            context(0.),
            observed_target(),
            None,
            0.,
        );
        let mut overlay = ManualOverlay::default();
        let physical = ButtonTrace::default();
        let first = overlay.apply_controls(
            physical,
            [-0.75, 0.],
            TurboOutput {
                stick: proposed.stick,
                ..Default::default()
            },
            0,
            proposed.requested,
            proposed.owned,
        );
        assert_ne!(first.stick, [-0.75, 0.]);
        // A blocked/missing refresh must release the old packet even inside its
        // former 35ms lifetime. Human movement is returned on this same update.
        let selected = if input_update_current(Some(8), 9) {
            proposed
        } else {
            Default::default()
        };
        let handback = overlay.apply_controls(
            physical,
            [-0.75, 0.],
            TurboOutput {
                stick: selected.stick,
                ..Default::default()
            },
            0,
            selected.requested,
            selected.owned,
        );
        assert_eq!(handback.buttons.held & GAMEPLAY_BUTTONS, 0, "{actions}");
        assert_eq!(handback.buttons.pressed & GAMEPLAY_BUTTONS, 0, "{actions}");
        assert_eq!(handback.stick, [-0.75, 0.], "{actions}");
        assert_eq!(
            handback.buttons.released & proposed.requested,
            proposed.requested
        );
        // Same-update duplicate reads may reuse the packet; older, future,
        // absent and wrapped counter values cannot be relabelled as current.
        assert!(input_update_current(Some(9), 9));
        assert!(!input_update_current(None, 9));
        assert!(!input_update_current(Some(10), 9));
        assert!(!input_update_current(Some(i64::MAX), i64::MIN));
    }
}

#[test]
fn guard_release_clears_hold_history_without_losing_attack_or_jump() {
    let buttons = MAPPED_GUARD | MAPPED_GUARD_HOLD | MAPPED_ATTACK_HOLD_BITS | MAPPED_JUMP;
    assert_eq!(
        mapped_guard_release(buttons),
        MAPPED_ATTACK_HOLD_BITS | MAPPED_JUMP
    );
}
