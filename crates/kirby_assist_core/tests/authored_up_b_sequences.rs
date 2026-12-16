//! Authored Up-B sequences control follow-through without fighter-specific tracking.
use kirby_assist_core as core_api;
#[path = "unit/mapper_model.rs"]
mod mapper_model;
use mapper_model::{mapped_sequence_cstick};
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::manual_controls::ManualTakeover;
use kirby_assist_core::policies::defense_response::Response;
use kirby_assist_core::policies::ledge_trap::InputTimeline;
use kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS;
use kirby_assist_core::policies::out_of_shield::AutomaticConfig;
use kirby_assist_core::policies::out_of_shield::Context as ShieldContext;
use kirby_assist_core::policies::out_of_shield::OutOfShield;
use kirby_assist_core::policies::reaction_rules::Candidate;
use kirby_assist_core::policies::reaction_rules::Engine;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::sequence_config::Sequence;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
fn recipe(event: &str) -> Sequence {
    Catalog::parse(&format!("[bowser.roll.test]\nstart_delay=0\ntimeout=240\nground_only=true\nreaction={event}:30:12\nactions=up_b:4,drift:opponent:1:69\n")).unwrap().entries()[0].sequence
}
mod support;
use support::bowser_settings as settings;
fn history() -> ManualTakeover {
    let mut h = ManualTakeover::default();
    h.sample(0, [0.; 4]);
    h.sample(MAPPER_ZR, [0.; 4]);
    h
}
fn context(frame: u32, h: &ManualTakeover) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        can_act: frame == 0,
        status: if frame == 0 {
            kirby_assist_core::fighters::native_states::status::GUARD
        } else if frame < 20 {
            kirby_assist_core::fighters::native_states::fighter_status::KOOPA_SPECIAL_HI_G
        } else {
            kirby_assist_core::fighters::native_states::fighter_status::KOOPA_SPECIAL_HI_A
        },
        situation: if frame < 20 {
            kirby_assist_core::fighters::native_states::situation::GROUND
        } else {
            kirby_assist_core::fighters::native_states::situation::AIR
        },
        motion_kind: 1,
        motion_frame: frame as f32,
        motion_rate: 1.,
        facing: 1.,
        manual_input_epoch: h.epoch(),
        ..Default::default()
    }
}
fn enemy(frame: u32) -> Opponent {
    Opponent {
        id: 2,
        status: if frame == 0 {
            0x20
        } else if frame < 4 {
            kirby_assist_core::fighters::native_states::status::DAMAGE_FLY
        } else {
            kirby_assist_core::fighters::native_states::status::CLIFF_WAIT
        },
        vulnerable: true,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
        position: [
            if frame < 12 { -10. } else { 80. },
            100. * f32::from(frame > 12),
        ],
        motion: Some(MotionTiming {
            kind: 2,
            frame: frame as f32,
            rate: 1.,
            remaining: None,
        }),
        ..Default::default()
    }
}
fn move_stick(h: &mut ManualTakeover, frame: u32) {
    h.sample(
        0,
        match frame % 3 {
            0 => [0.; 4],
            1 => [1., 0.8, 0., 0.],
            _ => [-1., -0.8, 0., 0.],
        },
    );
}
fn fight_controls(h: &mut ManualTakeover, frame: u32) {
    let buttons = [
        MAPPER_A,
        MAPPER_B,
        MAPPER_X,
        MAPPER_Y,
        MAPPER_R,
        MAPPER_ZR,
        MAPPER_ZL,
        1,
        2,
        4,
        8,
        MAPPER_MINUS,
        1 << 16,
        1 << 17,
    ];
    let button = buttons[(frame as usize - 1) % buttons.len()];
    h.sample(
        button,
        [
            if frame % 2 == 0 { -1. } else { 1. },
            0.8,
            if frame % 2 == 0 { 1. } else { -1. },
            -0.8,
        ],
    );
}
fn rules(event: &str) -> Resolved {
    let mut r = Resolved::default();
    r.add(Candidate {
        slot: 2,
        index: 0,
        sequence: recipe(event),
    })
    .unwrap();
    r
}
fn target(e: Opponent) -> [Option<kirby_assist_core::shared::observations::gameplay::ObservedOpponent>; 8] {
    let mut ts = [None; 8];
    ts[0] = Some(kirby_assist_core::shared::observations::gameplay::ObservedOpponent {
        id: e.id,
        status: e.status,
        motion: 2,
        frame: 0.,
        rate: 1.,
        position: e.position,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: e.vulnerable_in,
        actionable_in: e.actionable_in,
    });
    ts
}
#[test]
fn authored_option_sequences_drive_their_own_full_drift_through_enemy_ledge_grab() {
    for (event, status) in [
        ("auto_roll", 0x20),
        ("auto_spot_dodge", 0x1f),
        ("auto_air_dodge", 0x22),
    ] {
        let r = rules(event);
        let mut engine = Engine::default();
        let h = history();
        let mut start = enemy(0);
        start.status = status;
        assert_ne!(
            engine
                .sample_simple(
                    true,
                    &r,
                    settings(),
                    context(0, &h),
                    target(start),
                    Some(start)
                )
                .requested
                & MAPPER_B,
            0
        );
        for frame in 1..73 {
            let e = enemy(frame);
            let out =
                engine.sample_simple(true, &r, settings(), context(frame, &h), [None; 8], Some(e));
            assert_eq!(out.owned, SEQUENCE_BUTTONS, "{event} frame {frame}");
            if frame >= 4 {
                assert_eq!(out.requested, 0);
                assert_eq!(
                    out.stick,
                    Some([e.position[0].signum(), 0.]),
                    "{event} frame {frame}"
                );
            }
        }
        let release = engine.sample_simple(
            true,
            &r,
            settings(),
            context(73, &h),
            [None; 8],
            Some(enemy(73)),
        );
        assert_eq!(release.requested, 0);
        assert_eq!(release.stick, Some([0.; 2]));
        assert_eq!(
            engine
                .sample_simple(
                    true,
                    &r,
                    settings(),
                    context(74, &h),
                    [None; 8],
                    Some(enemy(74))
                )
                .owned,
            0
        );
        assert!(!engine.committed());
    }
}
#[test]
fn authored_dodge_followup_runs_its_configured_drift() {
    let mut r = Response::default();
    let h = history();
    let start = GameplayContext {
        status: kirby_assist_core::fighters::native_states::ESCAPE,
        ..context(0, &h)
    };
    assert!(r.start_sequence(recipe("auto_grab_dodged"), start, enemy(0)));
    for frame in 0..60 {
        let c = if frame == 0 {
            start
        } else {
            context(frame, &h)
        };
        let e = enemy(frame);
        let out = r.sample(true, settings(), c, Some(e));
        assert_eq!(out.owned, SEQUENCE_BUTTONS);
        if frame >= 4 {
            assert_eq!(out.requested, 0);
            assert_eq!(out.stick, Some([e.position[0].signum(), 0.]));
        }
    }
    let mut owned = SEQUENCE_BUTTONS;
    for frame in 60..=81 {
        owned = r
            .sample(true, settings(), context(frame, &h), Some(enemy(frame)))
            .owned;
    }
    assert_eq!(owned, 0);
    assert!(r.target().is_none());
}
fn shield(c: GameplayContext) -> ShieldContext {
    ShieldContext {
        object: 1,
        kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        status: c.status,
        motion: 1,
        frame: c.motion_frame,
        rate: 1.,
        grounded: c.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
        position: c.position,
        facing: 1.,
        shield_ready: c.can_act,
        can_up_special: c.can_act,
        can_grab: false,
        can_jump: false,
        threatened: false,
        stopped: c.stopped,
    }
}
#[test]
fn authored_shield_backup_runs_its_configured_drift() {
    let b = recipe("auto_shield_backup");
    let config = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let h = history();
    let c = context(0, &h);
    let mut e = enemy(0);
    e.status = kirby_assist_core::fighters::native_states::status::WAIT;
    e.vulnerable = true;
    assert_ne!(
        o.sample_automatic_configured(
            true,
            shield(c),
            c,
            target(e),
            Some(e),
            true,
            22.,
            Some(8.),
            settings(),
            config
        )
        .requested
            & MAPPER_B,
        0
    );
    for frame in 1..60 {
        let c = context(frame, &h);
        let e = enemy(frame);
        let out = o.sample_automatic_configured(
            true,
            shield(c),
            c,
            [None; 8],
            Some(e),
            false,
            22.,
            Some(8.),
            settings(),
            config,
        );
        assert_eq!(out.owned, SEQUENCE_BUTTONS, "frame {frame}");
        assert_eq!(out.requested & MAPPER_B, 0);
        assert_eq!(out.stick, Some([e.position[0].signum(), 0.]));
    }
    for frame in 60..=81 {
        let c = context(frame, &h);
        o.sample_automatic_configured(
            true,
            shield(c),
            c,
            [None; 8],
            Some(enemy(frame)),
            false,
            22.,
            Some(8.),
            settings(),
            config,
        );
    }
    let c = context(81, &h);
    assert_eq!(
        o.sample_automatic_configured(
            true,
            shield(c),
            c,
            [None; 8],
            Some(enemy(81)),
            false,
            22.,
            Some(8.),
            settings(),
            config
        )
        .owned,
        0
    );
}
#[test]
fn other_fighters_keep_authored_drift_despite_manual_stick_changes() {
    let mut h = history();
    let start = h.action_epoch();
    h.sample(0, [1., 0., 0., 0.]);
    assert_eq!(h.action_epoch(), start);
    h.sample(0, [0., 0., 1., 0.]);
    assert_ne!(h.action_epoch(), start);
    let mut r = Response::default();
    let mut h = history();
    let c = GameplayContext { ..context(0, &h) };
    assert!(r.start_up_b(recipe("auto_grab_dodged"), c, enemy(0)));
    for frame in 0..=4 {
        r.sample(
            true,
            AssistSettings {
                fighter_kind: kirby_assist_core::fighters::fighter_kinds::KIRBY,
                ..settings()
            },
            GameplayContext {
                status: if frame == 0 {
                    kirby_assist_core::fighters::native_states::GUARD
                } else {
                    kirby_assist_core::fighters::native_states::status::SPECIAL_HI
                },
                ..context(frame, &h)
            },
            Some(Opponent {
                status: kirby_assist_core::fighters::native_states::status::WAIT,
                ..enemy(frame)
            }),
        );
    }
    move_stick(&mut h, 5);
    assert_eq!(
        r.sample(
            true,
            AssistSettings {
                fighter_kind: kirby_assist_core::fighters::fighter_kinds::KIRBY,
                ..settings()
            },
            GameplayContext {
                status: kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
                ..context(5, &h)
            },
            Some(enemy(1))
        )
        .owned,
        kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS
    );
}
#[test]
fn chasing_never_survives_target_loss_capture_death_damage_ledge_mode_or_native_spin_end() {
    for case in 0..6 {
        let mut h = history();
        let mut r = Response::default();
        assert!(r.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0)));
        for frame in 0..=4 {
            r.sample(true, settings(), context(frame, &h), Some(enemy(frame)));
        }
        move_stick(&mut h, 5);
        let mut c = context(5, &h);
        let mut e = Some(enemy(5));
        match case {
            0 => e = None,
            1 => {
                e.as_mut().unwrap().status =
                    kirby_assist_core::fighters::native_states::CAPTURE_PULLED
            }
            2 => {
                e.as_mut().unwrap().status =
                    kirby_assist_core::fighters::native_states::status::DEAD
            }
            3 => c.status = kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
            5 => c.status = kirby_assist_core::fighters::native_states::status::WAIT,
            _ => {}
        }
        assert_eq!(
            r.sample(case != 4, settings(), c, e).owned,
            0,
            "case {case}"
        );
        assert!(r.target().is_none());
    }
    // The extra action clock never changes literal shield-until-manual behavior.
    let seq =
        Catalog::parse("[bowser.attack.literal]\nstart_delay=0\nactions=shield_until_manual\n")
            .unwrap()
            .entries()[0]
            .sequence;
    let mut h = history();
    let mut t = InputTimeline::new(seq, enemy(0));
    assert_ne!(
        t.sample(settings(), context(0, &h), Some(enemy(0)), None, 0.)
            .requested
            & MAPPER_ZR,
        0
    );
    move_stick(&mut h, 1);
    let c = GameplayContext {
        status: kirby_assist_core::fighters::native_states::GUARD,
        ..context(1, &h)
    };
    assert_eq!(t.sample(settings(), c, Some(enemy(1)), None, 0.).owned, 0);
}

#[test]
fn noncanonical_configured_shield_backup_runs_its_authored_drift() {
    let catalog=Catalog::parse("[bowser.roll.backup]\nstart_delay=0\ntimeout=240\nreaction=auto_shield_backup:30:12\nactions=facing_input:b:0:1:4,drift:opponent:1:30,drift:opponent:1:39\n").unwrap();
    let b = catalog.entries()[0].sequence;
    let config = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let h = history();
    let c = context(0, &h);
    let mut e = enemy(0);
    e.status = kirby_assist_core::fighters::native_states::status::WAIT;
    e.vulnerable = true;
    assert_ne!(
        o.sample_automatic_configured(
            true,
            shield(c),
            c,
            target(e),
            Some(e),
            true,
            22.,
            Some(8.),
            settings(),
            config
        )
        .requested
            & MAPPER_B,
        0
    );
    for frame in 1..60 {
        let c = context(frame, &h);
        let e = enemy(frame);
        let out = o.sample_automatic_configured(
            true,
            shield(c),
            c,
            [None; 8],
            Some(e),
            false,
            22.,
            Some(8.),
            settings(),
            config,
        );
        assert_eq!(out.owned, SEQUENCE_BUTTONS, "frame {frame}");
        if frame >= 4 {
            assert_eq!(out.requested & MAPPER_B, 0);
            assert_eq!(out.stick, Some([e.position[0].signum(), 0.]));
        }
    }
}

#[test]
fn authored_drift_owns_physical_buttons_and_sticks_in_both_layouts() {
    use kirby_assist_core::manual_controls::ManualOverlay;
    use kirby_assist_core::manual_controls::TurboOutput;
    use kirby_assist_core::shared::native_input::ButtonTrace;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let mut overlay = ManualOverlay::default();
        let mut r = Response::default();
        let h = history();
        assert!(r.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0)));
        for frame in 0..60 {
            let out = r.sample(true, settings(), context(frame, &h), Some(enemy(frame)));
            let raw = overlay.apply_controls(
                ButtonTrace {
                    held: GAMEPLAY_BUTTONS & !MAPPER_L,
                    pressed: GAMEPLAY_BUTTONS & !MAPPER_L,
                    ..Default::default()
                },
                [-1., 1.],
                TurboOutput {
                    stick: out.stick,
                    ..Default::default()
                },
                0,
                layout.physical_buttons(out.requested),
                layout.physical_owned_buttons(out.owned),
            );
            assert_eq!(
                raw.buttons.held & GAMEPLAY_BUTTONS,
                layout.physical_buttons(out.requested)
            );
            assert_eq!(raw.stick, out.stick.unwrap());
            if frame >= 4 {
                assert_eq!(raw.buttons.held & GAMEPLAY_BUTTONS, 0);
                assert_eq!(raw.stick, [enemy(frame).position[0].signum(), 0.]);
            }
            assert_eq!(mapped_sequence_cstick(0x80, [0.; 2]) & 0x80, 0);
        }
    }
}

#[test]
fn fresh_startup_input_prevents_unrequested_follow_through() {
    let mut h = history();
    let rules = rules("auto_roll");
    let mut engine = Engine::default();
    let mut response = Response::default();
    assert!(response.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0)));
    let b = recipe("auto_shield_backup");
    let config = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let mut e = enemy(0);
    e.status = kirby_assist_core::fighters::native_states::status::WAIT;
    e.vulnerable = true;
    for frame in 0..4 {
        if frame > 0 {
            fight_controls(&mut h, frame);
        }
        let c = GameplayContext {
            status: kirby_assist_core::fighters::native_states::GUARD,
            can_act: true,
            ..context(frame, &h)
        };
        let roll = engine.sample_simple(
            true,
            &rules,
            settings(),
            c,
            if frame == 0 {
                target(enemy(0))
            } else {
                [None; 8]
            },
            Some(enemy(0)),
        );
        let dodge = response.sample(true, settings(), c, Some(enemy(0)));
        let backup = o.sample_automatic_configured(
            true,
            shield(c),
            c,
            target(e),
            Some(e),
            true,
            22.,
            Some(8.),
            settings(),
            config,
        );
        for out in [roll, dodge, backup] {
            assert_ne!(out.requested & MAPPER_B, 0, "startup frame {frame}");
        }
    }
    let c = context(4, &h);
    let e = enemy(4);
    for out in [
        engine.sample_simple(true, &rules, settings(), c, [None; 8], Some(e)),
        response.sample(true, settings(), c, Some(e)),
        o.sample_automatic_configured(
            true,
            shield(c),
            c,
            [None; 8],
            Some(e),
            false,
            22.,
            Some(8.),
            settings(),
            config,
        ),
    ] {
        assert_ne!(out.owned, 0);
        assert!(out.stick.is_some());
    }
}

#[test]
fn delivered_shield_up_b_receipt_survives_shield_hitstop_until_native_confirmation() {
    let b = recipe("auto_shield_backup");
    let cfg = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let h = history();
    let start = context(0, &h);
    let mut e = enemy(0);
    e.status = kirby_assist_core::fighters::native_states::status::WAIT;
    e.vulnerable = true;
    assert_ne!(
        o.sample_automatic_configured(
            true,
            shield(start),
            start,
            target(e),
            Some(e),
            true,
            22.,
            Some(8.),
            settings(),
            cfg
        )
        .requested
            & MAPPER_B,
        0
    );
    o.mapped_up_special(0, e.id);
    let pause = GameplayContext {
        status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        stopped: true,
        can_act: false,
        ..context(1, &h)
    };
    let out = o.sample_automatic_configured(
        true,
        shield(pause),
        pause,
        [None; 8],
        Some(e),
        true,
        22.,
        Some(8.),
        settings(),
        cfg,
    );
    assert_eq!(
        out.owned, 0,
        "receipt observation must not hold inputs through shield recovery"
    );
    assert!(
        o.shield_up_b_pending(),
        "keep the already delivered packet's target until confirmation"
    );
    let c = context(2, &h);
    let out = o.sample_automatic_configured(
        true,
        shield(c),
        c,
        [None; 8],
        Some(enemy(2)),
        true,
        22.,
        Some(8.),
        settings(),
        cfg,
    );
    assert_eq!(out.requested, 0);
    assert_eq!(out.stick, Some([-1., 0.]));
    assert_eq!(out.owned, SEQUENCE_BUTTONS);
}
#[test]
fn delivered_roll_and_grab_dodge_receipts_survive_hitstop_without_resending_b() {
    let h = history();
    let r = rules("auto_roll");
    let mut engine = Engine::default();
    let mut response = Response::default();
    engine.sample_simple(
        true,
        &r,
        settings(),
        context(0, &h),
        target(enemy(0)),
        Some(enemy(0)),
    );
    assert!(response.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0)));
    response.sample(true, settings(), context(0, &h), Some(enemy(0)));
    engine.mapped_up_special(0, 2);
    response.mapped_up_special(0, 2);
    let pause = GameplayContext {
        status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        stopped: true,
        can_act: false,
        ..context(1, &h)
    };
    assert_eq!(
        engine
            .sample_simple(true, &r, settings(), pause, [None; 8], Some(enemy(1)))
            .owned,
        0
    );
    assert!(engine.committed());
    assert_eq!(
        response
            .sample(true, settings(), pause, Some(enemy(1)))
            .owned,
        0
    );
    assert!(response.target().is_some());
    for out in [
        engine.sample_simple(
            true,
            &r,
            settings(),
            context(2, &h),
            [None; 8],
            Some(enemy(2)),
        ),
        response.sample(true, settings(), context(2, &h), Some(enemy(2))),
    ] {
        assert_eq!(out.requested, 0, "do not replay B after native startup");
        assert_eq!(out.stick, Some([-1., 0.]));
    }
}

#[test]
fn shielded_up_b_does_not_add_drift_when_the_recipe_has_no_drift_action() {
    let b = Catalog::parse(
        "[bowser.roll.backup]\nstart_delay=0\ntimeout=120\nreaction=auto_shield_backup:22:35\nactions=up_b:4\n",
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let cfg = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let h = history();
    let mut e = enemy(0);
    e.status = kirby_assist_core::fighters::native_states::status::WAIT;
    e.vulnerable = true;
    for frame in 0..4 {
        let c = GameplayContext {
            status: kirby_assist_core::fighters::native_states::GUARD,
            can_act: true,
            ..context(frame, &h)
        };
        assert_ne!(
            o.sample_automatic_configured(
                true,
                shield(c),
                c,
                target(e),
                Some(e),
                true,
                22.,
                Some(8.),
                settings(),
                cfg
            )
            .requested
                & MAPPER_B,
            0
        );
        o.mapped_up_special(frame as i64, 2);
    }
    let c = GameplayContext {
        status: kirby_assist_core::fighters::native_states::fighter_status::KOOPA_SPECIAL_HI_G,
        can_act: false,
        ..context(4, &h)
    };
    let out = o.sample_automatic_configured(
        true,
        shield(c),
        c,
        target(e),
        Some(e),
        false,
        22.,
        Some(8.),
        settings(),
        cfg,
    );
    assert_eq!(out.owned, 0);
    assert_eq!(out.requested, 0);
    assert_eq!(out.stick, None);
    assert!(!o.shield_up_b_pending());
}
#[test]
fn all_late_confirmed_sequence_tails_keep_their_full_budget_after_hitstop() {
    let h = history();
    let r = rules("auto_roll");
    let mut engine = Engine::default();
    let mut response = Response::default();
    engine.sample_simple(
        true,
        &r,
        settings(),
        context(0, &h),
        target(enemy(0)),
        Some(enemy(0)),
    );
    response.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0));
    response.sample(true, settings(), context(0, &h), Some(enemy(0)));
    engine.mapped_up_special(0, 2);
    response.mapped_up_special(0, 2);
    for frame in 1..9 {
        engine.delivery_tick(frame as i64);
        response.delivery_tick(frame as i64);
        let c = GameplayContext {
            status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
            stopped: true,
            can_act: false,
            ..context(frame, &h)
        };
        for out in [
            engine.sample_simple(true, &r, settings(), c, [None; 8], Some(enemy(frame))),
            response.sample(true, settings(), c, Some(enemy(frame))),
        ] {
            assert_eq!(out.owned, 0);
        }
    }
    for frame in 9..78 {
        for out in [
            engine.sample_simple(
                true,
                &r,
                settings(),
                context(frame, &h),
                [None; 8],
                Some(enemy(frame)),
            ),
            response.sample(true, settings(), context(frame, &h), Some(enemy(frame))),
        ] {
            assert_eq!(out.owned, SEQUENCE_BUTTONS, "frame {frame}");
            assert_eq!(out.requested, 0);
            assert_eq!(out.stick, Some([enemy(frame).position[0].signum(), 0.]));
        }
    }
    engine.sample_simple(
        true,
        &r,
        settings(),
        context(78, &h),
        [None; 8],
        Some(enemy(78)),
    );
    response.sample(true, settings(), context(78, &h), Some(enemy(78)));
    assert!(!engine.committed());
    assert!(!response.automatic_up_b());
}
#[test]
fn pending_receipt_never_survives_ledge_stop_damage_capture_target_loss_or_airborne_start() {
    for case in 0..6 {
        let b = recipe("auto_shield_backup");
        let cfg = AutomaticConfig {
            backup: Some(&b),
            ..Default::default()
        };
        let mut o = OutOfShield::new();
        let h = history();
        let c = context(0, &h);
        let mut e = enemy(0);
        e.status = kirby_assist_core::fighters::native_states::status::WAIT;
        e.vulnerable = true;
        o.sample_automatic_configured(
            true,
            shield(c),
            c,
            target(e),
            Some(e),
            true,
            22.,
            Some(8.),
            settings(),
            cfg,
        );
        o.mapped_up_special(0, 2);
        let mut c = GameplayContext {
            status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
            stopped: true,
            can_act: false,
            ..context(1, &h)
        };
        let mut e = Some(e);
        match case {
            0 => {}
            1 => c.status = kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
            2 => c.status = kirby_assist_core::fighters::native_states::CAPTURE_PULLED,
            3 => e = None,
            4 => c.situation = kirby_assist_core::fighters::native_states::situation::AIR,
            _ => {
                e.as_mut().unwrap().status =
                    kirby_assist_core::fighters::native_states::CAPTURE_PULLED
            }
        }
        let out = o.sample_automatic_configured(
            case != 0,
            shield(c),
            c,
            [None; 8],
            e,
            true,
            22.,
            Some(8.),
            settings(),
            cfg,
        );
        assert_eq!(out.owned, 0);
        assert!(!o.shield_up_b_pending(), "case {case}");
        let c = context(2, &h);
        assert_eq!(
            o.sample_automatic_configured(
                true,
                shield(c),
                c,
                [None; 8],
                Some(enemy(2)),
                false,
                22.,
                Some(8.),
                settings(),
                cfg
            )
            .owned,
            0,
            "no stale tracking can restart"
        );
    }
}
#[test]
fn passive_receipt_scope_does_not_acquire_and_reserves_priority_without_owning_inputs() {
    use kirby_assist_core::policies::reaction_rules::AutomaticObservationScope;
    use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
    use kirby_assist_core::shared::controller::action_owner::Intent;
    use kirby_assist_core::shared::controller::action_owner::Owner;
    for status in [
        kirby_assist_core::fighters::native_states::GUARD_ON,
        kirby_assist_core::fighters::native_states::GUARD,
        kirby_assist_core::fighters::native_states::GUARD_OFF,
        kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
    ] {
        let scope = AutomaticObservationScope::new(
            false,
            status,
            kirby_assist_core::fighters::native_states::status::WAIT,
            true,
            false,
            false,
            false,
        )
        .with_up_b_receipt(
            false,
            false,
            true,
            status,
            kirby_assist_core::fighters::native_states::status::WAIT,
            false,
        );
        assert!(!scope.acquire);
        assert!(scope.follow);
    }
    for (suspended, linked, status, situation, receipt) in [
        (true, false, 0x1e, 0, true),
        (false, true, 0x1e, 0, true),
        (false, false, 0x49, 0, true),
        (false, false, 0x41, 0, true),
        (false, false, 0x1e, 2, true),
        (false, false, 0x1e, 0, false),
    ] {
        let scope = AutomaticObservationScope::new(
            suspended, status, situation, true, linked, false, false,
        )
        .with_up_b_receipt(suspended, linked, receipt, status, situation, false);
        assert!(!scope.acquire && !scope.follow);
    }
    for owner in [Owner::RollRead, Owner::OptionRead, Owner::OutOfShield] {
        let mut arbiter = ActionOwnership::new();
        let receipt = Intent::sequence_receipt(owner, 0, true);
        assert_eq!(arbiter.select(true, &[receipt]), Some(owner));
        assert!(!arbiter.allows(Owner::GrabDodge));
        arbiter.set_automatic_suspended(true);
        assert!(
            arbiter.allows(owner),
            "committed automatic receipt retains its packet until safety preempts"
        );
        assert_eq!(
            arbiter.select(
                true,
                &[
                    receipt,
                    Intent::input_sequence(Owner::Safety, SEQUENCE_BUTTONS)
                ]
            ),
            Some(Owner::Safety)
        );
        assert!(!arbiter.allows(owner));
    }
    assert!(!mapped_up_special_delivered(MAPPED_GUARD, 127));
    assert!(!mapped_up_special_delivered(MAPPED_SPECIAL, 0));
    assert!(!mapped_up_special_delivered(MAPPED_SPECIAL, -127));
    assert!(mapped_up_special_delivered(MAPPED_SPECIAL, 127));
}

#[test]
fn rejected_mapper_packets_never_arm_late_tracking_and_wrong_target_receipts_are_ignored() {
    let h = history();
    let r = rules("auto_roll");
    let mut engine = Engine::default();
    let mut response = Response::default();
    engine.sample_simple(
        true,
        &r,
        settings(),
        context(0, &h),
        target(enemy(0)),
        Some(enemy(0)),
    );
    response.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0));
    response.sample(true, settings(), context(0, &h), Some(enemy(0)));
    let b = recipe("auto_shield_backup");
    let cfg = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let mut e = enemy(0);
    e.status = kirby_assist_core::fighters::native_states::status::WAIT;
    e.vulnerable = true;
    o.sample_automatic_configured(
        true,
        shield(context(0, &h)),
        context(0, &h),
        target(e),
        Some(e),
        true,
        22.,
        Some(8.),
        settings(),
        cfg,
    );
    engine.attempted_up_special(0, 2);
    response.attempted_up_special(0, 2);
    o.attempted_up_special(0, 2);
    engine.mapped_up_special(0, 999);
    response.mapped_up_special(0, 999);
    o.mapped_up_special(0, 999);
    assert!(
        !engine.up_b_receipt_pending()
            && !response.up_b_receipt_pending()
            && !o.up_b_receipt_pending()
    );
    let c = GameplayContext {
        status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        stopped: true,
        can_act: false,
        ..context(1, &h)
    };
    engine.sample_simple(true, &r, settings(), c, [None; 8], Some(e));
    response.sample(true, settings(), c, Some(e));
    o.sample_automatic_configured(
        true,
        shield(c),
        c,
        [None; 8],
        Some(e),
        true,
        22.,
        Some(8.),
        settings(),
        cfg,
    );
    assert!(!engine.committed() && response.target().is_none() && o.target().is_none());
}
#[test]
fn receipt_expiry_is_mapper_bounded_but_native_confirmation_wins_at_the_deadline() {
    for confirms in [false, true] {
        let h = history();
        let r = rules("auto_roll");
        let mut engine = Engine::default();
        let mut response = Response::default();
        engine.sample_simple(
            true,
            &r,
            settings(),
            context(0, &h),
            target(enemy(0)),
            Some(enemy(0)),
        );
        response.start_up_b(recipe("auto_grab_dodged"), context(0, &h), enemy(0));
        response.sample(true, settings(), context(0, &h), Some(enemy(0)));
        engine.mapped_up_special(0, 2);
        response.mapped_up_special(0, 2);
        for tick in 1..=23 {
            for _ in 0..10 {
                engine.delivery_tick(tick);
                response.delivery_tick(tick);
            }
            let c = if tick == 23 && confirms {
                context(1, &h)
            } else {
                GameplayContext {
                    status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
                    stopped: true,
                    can_act: false,
                    ..context(1, &h)
                }
            };
            for out in [
                engine.sample_simple(true, &r, settings(), c, [None; 8], Some(enemy(1))),
                response.sample(true, settings(), c, Some(enemy(1))),
            ] {
                assert_eq!(out.requested, 0);
                assert_eq!(
                    out.owned,
                    if tick == 23 && confirms {
                        SEQUENCE_BUTTONS
                    } else {
                        0
                    }
                );
            }
            if tick < 23 {
                assert!(engine.committed() && response.automatic_up_b());
            }
        }
        assert_eq!(engine.committed(), confirms);
        assert_eq!(response.automatic_up_b(), confirms);
    }
}
#[test]
fn losing_the_locked_target_during_passive_receipt_releases_priority_immediately() {
    let h = history();
    let r = rules("auto_roll");
    let mut engine = Engine::default();
    engine.sample_simple(
        true,
        &r,
        settings(),
        context(0, &h),
        target(enemy(0)),
        Some(enemy(0)),
    );
    engine.mapped_up_special(0, 2);
    let c = GameplayContext {
        status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        stopped: true,
        can_act: false,
        ..context(1, &h)
    };
    assert_eq!(
        engine
            .sample_simple(true, &r, settings(), c, [None; 8], None)
            .owned,
        0
    );
    assert!(!engine.committed());
}

#[test]
fn confirmed_spin_cannot_follow_into_an_unrelated_custom_move_or_final() {
    for status in [
        kirby_assist_core::fighters::native_states::status::FINAL,
        0x1e3,
        0x1e6,
    ] {
        let h = history();
        let rules = rules("auto_roll");
        let mut engine = Engine::default();
        let mut response = Response::default();
        let start = context(0, &h);
        assert!(response.start_up_b(recipe("auto_grab_dodged"), start, enemy(0)));
        let b = recipe("auto_shield_backup");
        let config = AutomaticConfig {
            backup: Some(&b),
            ..Default::default()
        };
        let mut oos = OutOfShield::new();
        let shield_enemy = Opponent {
            status: kirby_assist_core::fighters::native_states::status::WAIT,
            vulnerable: true,
            ..enemy(0)
        };
        engine.sample_simple(
            true,
            &rules,
            settings(),
            start,
            target(enemy(0)),
            Some(enemy(0)),
        );
        oos.sample_automatic_configured(
            true,
            shield(start),
            start,
            target(shield_enemy),
            Some(shield_enemy),
            true,
            22.,
            Some(8.),
            settings(),
            config,
        );
        let confirmed = context(1, &h);
        engine.sample_simple(
            true,
            &rules,
            settings(),
            confirmed,
            [None; 8],
            Some(enemy(1)),
        );
        response.sample(true, settings(), confirmed, Some(enemy(1)));
        oos.sample_automatic_configured(
            true,
            shield(confirmed),
            confirmed,
            [None; 8],
            Some(enemy(1)),
            false,
            22.,
            Some(8.),
            settings(),
            config,
        );
        let changed = GameplayContext {
            status,
            previous_status: kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
            ..context(5, &h)
        };
        for output in [
            engine.sample_simple(true, &rules, settings(), changed, [None; 8], Some(enemy(5))),
            response.sample(true, settings(), changed, Some(enemy(5))),
            oos.sample_automatic_configured(
                true,
                shield(changed),
                changed,
                [None; 8],
                Some(enemy(5)),
                false,
                22.,
                Some(8.),
                settings(),
                config,
            ),
        ] {
            assert_eq!(output.owned, 0, "status {status:#x}");
            assert_eq!(output.requested, 0);
            assert_eq!(output.stick, None);
        }
    }
}
