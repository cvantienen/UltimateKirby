//! Distinct shielded/unshielded grab policies and exclusive shield fallback.
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
use kirby_assist_core::shared::native_input::MAPPER_B;
use kirby_assist_core::shared::native_input::MAPPER_R;
use kirby_assist_core::shared::native_input::MAPPER_ZR;
use kirby_assist_core::policies::out_of_shield::AutomaticConfig;
use kirby_assist_core::policies::out_of_shield::Context;
use kirby_assist_core::policies::out_of_shield::OutOfShield;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::sequence_config::Sequence;
use kirby_assist_core::config::settings::AssistSettings;
fn own(status: i32, frame: f32) -> Context {
    Context {
        object: 1,
        kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        status,
        motion: 1,
        frame,
        rate: 1.,
        stopped: false,
        grounded: true,
        position: [0.; 2],
        facing: 1.,
        shield_ready: true,
        can_grab: true,
        can_jump: false,
        can_up_special: true,
        threatened: false,
    }
}
fn lc(c: Context) -> GameplayContext {
    GameplayContext {
        gameplay: true,
        held: true,
        can_act: true,
        status: c.status,
        situation: if c.grounded {
            kirby_assist_core::fighters::native_states::situation::GROUND
        } else {
            kirby_assist_core::fighters::native_states::situation::AIR
        },
        stopped: c.stopped,
        motion_kind: c.motion,
        motion_frame: c.frame,
        motion_rate: c.rate,
        position: c.position,
        facing: c.facing,
        safe_ground: [true; 2],
        ..Default::default()
    }
}
fn target(status: i32, x: f32, y: f32) -> [Option<Target>; 8] {
    let mut ts = [None; 8];
    ts[0] = Some(Target {
        id: 2,
        status,
        motion: 2,
        frame: 0.,
        rate: 1.,
        position: [x, y],
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: Some(0.),
        actionable_in: Some(60.),
    });
    ts
}
fn follow(frame: f32, x: f32) -> Opponent {
    Opponent {
        id: 2,
        status: 0x36,
        position: [x, 0.],
        vulnerable: true,
        vulnerable_in: Some(0.),
        actionable_in: Some(60.),
        motion: Some(MotionTiming {
            kind: 2,
            frame,
            rate: 1.,
            remaining: Some(60.),
        }),
        ..Default::default()
    }
}
fn recipe(event: &str, x: f32, y: f32, actions: &str) -> Sequence {
    Catalog::parse(&format!("[bowser.auto_react.test]\nstart_delay=0\ntimeout=240\nreaction={event}:{x}:{y}\nactions={actions}\n")).unwrap().entries()[0].sequence
}
fn sample(
    tool: &mut OutOfShield,
    c: Context,
    ts: [Option<Target>; 8],
    shielded: bool,
    custom: bool,
) -> ControllerOutput {
    let shield = recipe(
        "auto_shield_grab",
        10.,
        4.,
        if custom {
            "wait:3,input:r:0:0:2"
        } else {
            "input:r:0:0:4"
        },
    );
    let backup = recipe("auto_shield_backup", 20., 12., "up_special:4,drift:opponent:1:69");
    let out = tool.sample_automatic_configured(
        true,
        c,
        lc(c),
        ts,
        None,
        shielded,
        10.,
        Some(12.),
        AssistSettings {
            fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
            ..Default::default()
        },
        AutomaticConfig {
            shield_grab: Some(&shield),
            backup: Some(&backup),
        },
    );
    assert_ne!(
        out.requested & (MAPPER_R | MAPPER_B),
        MAPPER_R | MAPPER_B,
        "Grab and Special must never be emitted together"
    );
    out
}
#[test]
fn shielded_front_grabs_do_not_require_enemy_shield_and_use_their_own_recipe() {
    for enemy in [
        0, 1, 3, 4, 0x1b, 0x1c, 0x1e, 0x27, 0x2c, 0x36, 0x47, 0x57, 0x59,
    ] {
        for status in [
            kirby_assist_core::fighters::native_states::GUARD_ON,
            kirby_assist_core::fighters::native_states::GUARD,
        ] {
            for custom in [false, true] {
                let mut tool = OutOfShield::new();
                let out = sample(
                    &mut tool,
                    own(status, 0.),
                    target(enemy, 10., 4.),
                    true,
                    custom,
                );
                let expected = if custom { 0 } else { MAPPER_R | MAPPER_ZR };
                assert_eq!(
                    out.requested, expected,
                    "own {status:#x}, enemy {enemy:#x}, custom {custom}"
                );
                if custom {
                    assert!(tool.configured_committed());
                    for frame in 1..=3 {
                        let next = sample(&mut tool, own(status, frame as f32), target(enemy, 10., 4.), true, true);
                        assert_eq!(next.requested, if frame < 3 { 0 } else { MAPPER_R | MAPPER_ZR });
                    }
                }
                assert!(!tool.shield_up_b_pending());
                assert_eq!(tool.target(), Some(2));
                assert_eq!(out.stick, Some([0.; 2]));
            }
        }
    }
}
#[test]
fn actionable_idle_and_moving_targets_do_not_start_automatic_punishes() {
    use kirby_assist_core::fighters::native_states::status;
    for enemy_status in [status::WAIT, status::WALK, status::DASH, status::RUN] {
        for velocity in [-0.2, 0., 0.2] {
            let mut tool = OutOfShield::new();
            let mut ts = target(enemy_status, 5., 0.);
            let enemy = ts[0].as_mut().unwrap();
            enemy.actionable_in = Some(0.);
            enemy.velocity[0] = velocity;
            let c = own(status::GUARD, 0.);
            assert_eq!(sample(&mut tool, c, ts, true, false).owned, 0);
            assert!(!tool.grab_delivery_pending());
            assert_eq!(sample(&mut tool, own(status::CATCH, 1.), ts, true, false).owned, 0);
            assert!(!tool.grab_delivery_pending());
            assert!(!tool.shield_up_b_pending());
        }
    }
}

#[test]
fn known_recovery_punishes_keep_safety_and_contact_gates() {
    use kirby_assist_core::fighters::native_states::status;
    let shield = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    for case in 0..9 {
        let mut c = own(status::GUARD, 0.);
        let mut enemy = Opponent {
            id: 2, status: status::WAIT, vulnerable: true, position: [5., 0.],
            vulnerable_in: Some(0.), actionable_in: Some(60.), ..Default::default()
        };
        match case {
            0 => enemy.vulnerable = false,
            1 => enemy.position[0] = 11.,
            2 => enemy.position[1] = 5.,
            3 => enemy.position[0] = -5.,
            4 => enemy.velocity[0] = 1.,
            5 => { enemy.status = status::ESCAPE; enemy.vulnerable = false; },
            6 => enemy.status = status::CAPTURE_PULLED,
            7 => c.can_grab = false,
            _ => c.status = status::WAIT,
        }
        let output = OutOfShield::new().sample_automatic_configured(
            true, c, lc(c), [None; 8], Some(enemy), true, 10., Some(12.),
            AssistSettings { fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER, ..Default::default() }, AutomaticConfig { shield_grab: Some(&shield), backup: None },
        );
        assert_eq!(output.owned, 0, "unsafe catch case {case}");
    }
}

#[test]
fn actionable_idle_backup_releases_when_threat_clears() {
    use kirby_assist_core::fighters::native_states::status;
    for tail in [false, true] {
        for custom in [false, true] {
            let backup = recipe("auto_shield_backup", 20., 12.,
                if custom { "wait:3,up_special:4" } else { "up_special:4" });
            for ready in [false, true] {
                let mut tool = OutOfShield::new();
                let c = Context { can_grab: false, can_jump: ready, can_up_special: ready,
                    ..own(status::GUARD, 0.) };
                let config = AutomaticConfig { shield_grab: None, backup: Some(&backup) };
                if tail {
                    let threatened = Context { threatened: true, ..c };
                    assert_eq!(tool.sample_automatic_configured(true, threatened, lc(threatened),
                        [None; 8], None, true, 10., Some(12.), AssistSettings { fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER, ..Default::default() }, config)
                        .requested, MAPPER_ZR);
                }
                let mut ts = target(status::WAIT, -5., 0.);
                ts[0].as_mut().unwrap().actionable_in = Some(0.);
                let output = tool.sample_automatic_configured(true, c, lc(c), ts, None,
                    true, 10., Some(12.), AssistSettings { fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER, ..Default::default() }, config);
                assert_eq!(output.owned, 0);
                assert!(!tool.shield_up_b_pending());
                assert!(!tool.configured_committed());
            }
        }
    }
}

#[test]
fn resolved_shield_threat_does_not_turn_actionable_idle_into_a_catch() {
    use kirby_assist_core::fighters::native_states::status;
    for custom in [false, true] {
        let mut tool = OutOfShield::new();
        let c = Context { threatened: true, ..own(status::GUARD, 0.) };
        assert_eq!(sample(&mut tool, c, [None; 8], true, custom).requested, MAPPER_ZR);
        let mut ts = target(status::WAIT, 5., 0.);
        ts[0].as_mut().unwrap().actionable_in = Some(0.);
        assert_eq!(sample(&mut tool, c, ts, true, custom).requested, MAPPER_ZR);
        assert_eq!(sample(&mut tool, own(status::GUARD, 1.), ts, true, custom).owned,
            0);
    }
}

#[test]
fn unshielded_movement_never_starts_an_automatic_shield_grab() {
    for status in [
        kirby_assist_core::fighters::native_states::status::WALK,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::RUN,
        kirby_assist_core::fighters::native_states::status::RUN_BRAKE,
        kirby_assist_core::fighters::native_states::status::TURN,
        kirby_assist_core::fighters::native_states::status::TURN_DASH,
        kirby_assist_core::fighters::native_states::status::TURN_RUN,
        kirby_assist_core::fighters::native_states::status::TURN_RUN_BRAKE,
        kirby_assist_core::fighters::native_states::status::SQUAT,
        kirby_assist_core::fighters::native_states::status::SQUAT_WAIT,
        kirby_assist_core::fighters::native_states::status::SQUAT_F,
    ] {
        let mut tool = OutOfShield::new();
        for enemy in [0, 3, 0x27, 0x36, 0x47] {
            assert_eq!(
                sample(
                    &mut tool,
                    own(status, 0.),
                    target(enemy, 10., 0.),
                    false,
                    false
                )
                .owned,
                0
            );
            assert!(tool.target().is_none());
        }
        let out = sample(
            &mut tool,
            own(status, 1.),
            target(kirby_assist_core::fighters::native_states::GUARD_ON, 10., 0.),
            false,
            false,
        );
        assert_eq!(
            out.requested, 0,
            "movement status {status:#x} cannot admit OOS grab"
        );
        assert!(!tool.shield_up_b_pending());
    }
}
#[test]
fn proximity_rechecks_grab_readiness_and_reach_before_delivery() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::out_of_shield::Runtime;
    let grab = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let backup = recipe("auto_shield_backup", 20., 12., "up_special:4");
    for (x, ready, expected) in [(-4., true, MAPPER_B), (14., true, MAPPER_B),
        (4., false, MAPPER_B), (25., true, 0)] {
        let mut runtime = Runtime::new();
        for (frame, distance, can_grab, button) in [(0., 5., true, MAPPER_R), (1., x, ready, expected)] {
            let c = Context { can_grab, ..own(status::GUARD, frame) };
            let mut pose = lc(c);
            let allowed = runtime.admit_response(true, c.status, c, &mut pose);
            let mut targets = target(status::WALK, distance, 0.);
            targets[0].as_mut().unwrap().actionable_in = Some(0.);
            runtime.evaluate(|policy| policy.sample_automatic_configured(
                allowed, c, pose, targets, None, true, 10., Some(12.),
                AssistSettings { fighter_kind: c.kind, ..Default::default() },
                AutomaticConfig { shield_grab: Some(&grab), backup: Some(&backup) },
            ));
            assert_eq!(runtime.output().requested & (MAPPER_R | MAPPER_B), button, "{x}, {ready}");
        }
    }
}

#[test]
fn shield_backup_is_immediate_for_behind_ungrabbable_and_outside_grab_limits() {
    for (status, x, y, grab_ready, expected) in [
        (0, 10., 4., true, MAPPER_R | MAPPER_ZR),
        (0, -10., 0., true, MAPPER_B | MAPPER_ZR),
        (0, 0., 0., true, MAPPER_B | MAPPER_ZR),
        (0, 10.01, 0., true, MAPPER_B | MAPPER_ZR),
        (0, 10., 4.01, true, MAPPER_B | MAPPER_ZR),
        (0x36, 20., 12., true, MAPPER_B | MAPPER_ZR),
        (0, 20.01, 0., true, 0),
        (0, 15., 12.01, true, 0),
        (0, 5., 0., false, MAPPER_B | MAPPER_ZR),
        (0x53, 5., 0., true, MAPPER_B | MAPPER_ZR),
        (0x88, 5., 0., true, MAPPER_B | MAPPER_ZR),
    ] {
        let mut tool = OutOfShield::new();
        let out = sample(
            &mut tool,
            Context {
                can_grab: grab_ready,
                ..own(kirby_assist_core::fighters::native_states::GUARD, 0.)
            },
            target(status, x, y),
            true,
            false,
        );
        assert_eq!(out.requested, expected, "enemy {status:#x}, x {x}, y {y}");
        assert_eq!(out.owned != 0, expected != 0);
        assert_eq!(tool.shield_up_b_pending(), expected & MAPPER_B != 0);
    }
}
#[test]
fn illegal_native_states_and_captured_or_invulnerable_targets_never_take_controls() {
    for status in [
        kirby_assist_core::fighters::native_states::status::GUARD_OFF,
        kirby_assist_core::fighters::native_states::status::ESCAPE,
        kirby_assist_core::fighters::native_states::status::ESCAPE_F,
        kirby_assist_core::fighters::native_states::status::ESCAPE_AIR,
        kirby_assist_core::fighters::native_states::status::ATTACK,
        kirby_assist_core::fighters::native_states::status::CATCH,
        kirby_assist_core::fighters::native_states::status::CATCH_CUT,
        kirby_assist_core::fighters::native_states::status::THROW,
        kirby_assist_core::fighters::native_states::status::CAPTURE_PULLED,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::PASSIVE,
        kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
    ] {
        let mut tool = OutOfShield::new();
        assert_eq!(
            sample(&mut tool, own(status, 0.), target(0, 5., 0.), true, false).owned,
            0,
            "own status {status:#x}"
        );
    }
    for status in [
        kirby_assist_core::fighters::native_states::CATCH_PULL,
        kirby_assist_core::fighters::native_states::status::CATCH_CUT,
        kirby_assist_core::fighters::native_states::THROW,
        kirby_assist_core::fighters::native_states::CAPTURE_PULLED,
        kirby_assist_core::fighters::native_states::THROWN,
        kirby_assist_core::fighters::native_states::status::CLIFF_WAIT,
        kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH,
    ] {
        assert_eq!(
            sample(
                &mut OutOfShield::new(),
                own(kirby_assist_core::fighters::native_states::GUARD, 0.),
                target(status, 5., 0.),
                true,
                false
            )
            .owned,
            0
        );
    }
    let mut ts = target(0x36, 5., 0.);
    ts[0].as_mut().unwrap().vulnerable_in = None;
    assert_eq!(
        sample(
            &mut OutOfShield::new(),
            own(kirby_assist_core::fighters::native_states::GUARD, 0.),
            ts,
            true,
            false
        )
        .owned,
        0
    );
    for case in 0..4 {
        let mut c = own(kirby_assist_core::fighters::native_states::GUARD, 0.);
        match case {
            0 => c.stopped = true,
            1 => c.grounded = false,
            2 => c.shield_ready = false,
            _ => {
                c.status = kirby_assist_core::fighters::native_states::GUARD_ON;
                c.can_grab = false;
                c.can_up_special = false;
            }
        }
        assert_eq!(
            sample(&mut OutOfShield::new(), c, target(0, 5., 0.), true, false).owned,
            0
        );
    }
}
#[test]
fn delivered_nonshield_target_grab_cannot_turn_into_up_b_or_a_second_punish() {
    let mut tool = OutOfShield::new();
    assert_eq!(
        sample(
            &mut tool,
            own(kirby_assist_core::fighters::native_states::GUARD, 0.),
            target(0x36, 5., 0.),
            true,
            false
        )
        .requested,
        MAPPER_R | MAPPER_ZR
    );
    tool.mapped_grab(0, 2);
    let out = sample(
        &mut tool,
        own(kirby_assist_core::fighters::native_states::GUARD, 1.),
        target(0x36, -5., 0.),
        true,
        false,
    );
    assert_eq!(out.requested, 0);
    assert!(tool.grab_delivery_pending());
    assert!(!tool.shield_up_b_pending());
    assert!(tool.reserves_input(out), "a delivered grab blocks a new roll response");
    assert_eq!(
        sample(
            &mut tool,
            own(kirby_assist_core::fighters::native_states::CATCH, 2.),
            target(0x36, 5., 0.),
            true,
            false
        )
        .owned,
        0
    );
    assert!(!tool.grab_delivery_pending());
    assert!(!tool.shield_up_b_pending());
}
#[test]
fn committed_shield_backup_receipt_cannot_switch_to_a_front_grab() {
    let mut tool = OutOfShield::new();
    let shield = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let backup = recipe("auto_shield_backup", 20., 12., "up_special:4,drift:opponent:1:69");
    let config = AutomaticConfig {
        shield_grab: Some(&shield),
        backup: Some(&backup),
    };
    let settings = AssistSettings {
        fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        ..Default::default()
    };
    let c = own(kirby_assist_core::fighters::native_states::GUARD, 0.);
    assert_eq!(
        tool.sample_automatic_configured(
            true,
            c,
            lc(c),
            target(0x36, -5., 0.),
            Some(follow(0., -5.)),
            true,
            10.,
            Some(12.),
            settings,
            config,
        )
        .requested,
        MAPPER_B | MAPPER_ZR
    );
    tool.mapped_up_special(0, 2);
    let c = own(kirby_assist_core::fighters::native_states::GUARD, 1.);
    let out = tool.sample_automatic_configured(
        true,
        c,
        lc(c),
        target(0x36, 5., 0.),
        Some(follow(1., 5.)),
        true,
        10.,
        Some(12.),
        settings,
        config,
    );
    assert_eq!(out.requested, MAPPER_B | MAPPER_ZR);
    assert!(tool.up_b_receipt_pending());
    assert!(!tool.automatic_grab_pending());
}

#[test]
fn shield_grab_policy_tracks_facing_and_enemy_shield_release_without_switching_to_special() {
    for facing in [-1., 1.] {
        let mut tool = OutOfShield::new();
        let c = Context {
            facing,
            ..own(kirby_assist_core::fighters::native_states::GUARD, 0.)
        };
        assert_eq!(
            sample(
                &mut tool,
                c,
                target(kirby_assist_core::fighters::native_states::GUARD, 5. * facing, 0.),
                true,
                false
            )
            .requested,
            MAPPER_R | MAPPER_ZR
        );
        tool.mapped_grab(0, 2);
        let next = Context { frame: 1., ..c };
        assert_eq!(
            sample(&mut tool, next, target(0x36, 5. * facing, 0.), true, false).requested,
            0
        );
        assert!(tool.grab_delivery_pending());
        assert!(!tool.shield_up_b_pending());
        tool.mapped_grab(1, 2);
        let behind = Context { frame: 2., ..c };
        assert_eq!(
            sample(
                &mut tool,
                behind,
                target(0x36, -5. * facing, 0.),
                true,
                false
            )
            .requested,
            0
        );
        assert!(tool.grab_delivery_pending());
        assert!(!tool.shield_up_b_pending());
    }
}

#[test]
fn an_edited_shield_backup_uses_its_own_recipe_without_preliminary_grab_or_special() {
    let grab = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let backup = recipe("auto_shield_backup", 20., 12., "wait:3,up_special:4");
    for (status, x, y) in [(0, -5., 0.), (0x36, 15., 0.), (0x53, 5., 0.), (0, 5., 8.)] {
        let mut tool = OutOfShield::new();
        let c = own(kirby_assist_core::fighters::native_states::GUARD, 0.);
        let out = tool.sample_automatic_configured(
            true,
            c,
            lc(c),
            target(status, x, y),
            None,
            true,
            10.,
            Some(12.),
            AssistSettings {
                fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
                ..Default::default()
            },
            AutomaticConfig {
                shield_grab: Some(&grab),
                backup: Some(&backup),
                ..Default::default()
            },
        );
        assert_eq!(out.requested, 0);
        assert_ne!(out.owned, 0);
        assert!(tool.configured_committed());
        assert!(!tool.grab_delivery_pending());
        for frame in 1..=3 {
            let c = Context { frame: frame as f32, ..c };
            let next = tool.sample_automatic_configured(
                true, c, lc(c), target(status, x, y), None, true, 10., Some(12.),
                AssistSettings {
                    fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
                    ..Default::default()
                },
                AutomaticConfig { shield_grab: Some(&grab), backup: Some(&backup) },
            );
            assert_eq!(next.requested, if frame < 3 { 0 } else { MAPPER_B | MAPPER_ZR });
            assert!(!tool.grab_delivery_pending());
        }
    }
}

#[test]
fn delayed_grab_that_loses_reach_hands_off_without_an_empty_poll() {
    use kirby_assist_core::fighters::native_states::status;
    let mut tool = OutOfShield::new();
    let mut poll = |frame, x| sample(&mut tool, own(status::GUARD, frame),
        target(status::WAIT, x, 0.), true, true);
    assert_eq!(poll(0., 4.).requested, 0);
    assert_eq!(poll(1., 14.).requested, MAPPER_B | MAPPER_ZR);
    assert_eq!(poll(2., 4.).requested, 0);
    assert!(tool.automatic_grab_pending());
}

#[test]
fn configured_backup_yields_to_a_front_grab_before_its_first_press() {
    use kirby_assist_core::fighters::native_states::status;
    let grab = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let backup = recipe("auto_shield_backup", 20., 12., "wait:3,up_special:4");
    let mut tool = OutOfShield::new();
    let mut poll = |frame, x| {
        let c = own(status::GUARD, frame);
        tool.sample_automatic_configured(true, c, lc(c), target(status::WAIT, x, 0.),
            None, true, 10., Some(12.), AssistSettings { fighter_kind: c.kind, ..Default::default() },
            AutomaticConfig { shield_grab: Some(&grab), backup: Some(&backup) })
    };
    assert_eq!(poll(0., -4.).requested, 0);
    assert_eq!(poll(1., 4.).requested, MAPPER_R | MAPPER_ZR);
}

#[test]
fn replay_shield_grab_takes_priority_over_a_ready_backup() {
    use kirby_assist_core::fighters::native_states::GUARD;
    let backup = recipe("auto_shield_backup", 20., 12., "up_special:4,drift:opponent:1:69");
    for (distance, expected) in [(6., MAPPER_R), (15., MAPPER_B)] {
        let mut tool = OutOfShield::new();
        let c = own(GUARD, 0.);
        let out = tool.sample_automatic_configured(
            true, c, lc(c), target(0, distance, 0.), None, true, 10., Some(12.),
            AssistSettings { fighter_kind: c.kind, ..Default::default() },
            AutomaticConfig { shield_grab: None, backup: Some(&backup) },
        );
        assert_eq!(out.requested & (MAPPER_B | MAPPER_R), expected);
    }
}

#[test]
fn replay_grab_rejects_even_slow_crossovers_at_point_blank_range() {
    let mut tool = OutOfShield::new();
    let mut c = own(kirby_assist_core::fighters::native_states::GUARD, 0.);
    c.can_up_special = false;
    let mut ts = target(0, 0.005, 0.);
    ts[0].as_mut().unwrap().velocity[0] = -0.001;
    assert_eq!(sample(&mut tool, c, ts, true, false).requested, 0);
}

#[test]
fn grab_ranks_front_targets_at_contact_and_rejects_crossovers() {
    let c = own(kirby_assist_core::fighters::native_states::GUARD, 0.);
    let mut ts = target(0x36, 3., 0.);
    let mut approaching = ts[0].unwrap();
    approaching.id = 3;
    approaching.position[0] = 12.;
    approaching.velocity[0] = -0.75;
    ts[1] = Some(approaching);
    ts[0].as_mut().unwrap().velocity[0] = 0.5;
    let mut tool = OutOfShield::new();
    assert_ne!(sample(&mut tool, c, ts, true, false).requested & MAPPER_R, 0);
    assert_eq!(tool.target(), Some(3));

    ts[1].as_mut().unwrap().velocity[0] = -2.;
    let mut tool = OutOfShield::new();
    assert_ne!(sample(&mut tool, c, ts, true, false).requested & MAPPER_R, 0);
    assert_eq!(tool.target(), Some(2));
}

#[test]
fn kirby_air_grab_uses_projected_capsule_height_instead_of_the_backup_window() {
    use kirby_assist_core::fighters::{fighter_kinds::KIRBY, native_states::{status, situation}};
    use kirby_assist_core::shared::observations::gameplay::AirPhysics;
    let grab = recipe("auto_shield_grab", 12.5, 24., "input:r:0:0:4");
    let c = Context { kind: KIRBY, ..own(status::GUARD, 0.) };
    for (y, scale, expected) in [
        // The model predicts a 12.79-unit fall in ten frames.
        (31.44, Some(1.), false), (18., Some(1.), true), (18., Some(0.5), false),
        (18., None, false), (18., Some(f32::NAN), false),
    ] {
        let mut targets = target(status::ATTACK_AIR, 8.79, y);
        let enemy = targets[0].as_mut().unwrap();
        enemy.situation = situation::AIR;
        enemy.air_physics = AirPhysics::new(0.087, 1.5);
        enemy.velocity = [0., -0.88];
        let out = OutOfShield::new().sample_automatic_configured(
            true, c, GameplayContext { grab_scale: scale, ..lc(c) },
            targets, None, true, 12.5, Some(10.),
            AssistSettings { fighter_kind: KIRBY, ..Default::default() },
            AutomaticConfig { shield_grab: Some(&grab), backup: None },
        );
        assert_eq!(out.requested & MAPPER_R != 0, expected, "{y} {scale:?}");
    }
}

#[test]
fn neutral_air_backup_needs_jump_permission_and_an_opening_through_contact() {
    use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_X};
    let backup = recipe("auto_shield_backup", 12., 12., "opponent_input:a+x:0:0:1");
    for (jump, opening, expected) in [(false, 30., false), (true, 5., false), (true, 12., true)] {
        let mut c = own(kirby_assist_core::fighters::native_states::GUARD, 0.);
        c.kind = kirby_assist_core::fighters::fighter_kinds::LUIGI;
        c.can_jump = jump;
        c.can_grab = false;
        c.can_up_special = false;
        let mut ts = target(0x36, 6., 0.);
        ts[0].as_mut().unwrap().actionable_in = Some(opening);
        let out = OutOfShield::new().sample_automatic_configured(
            true, c, lc(c), ts, None, true, 10., None,
            AssistSettings { fighter_kind: c.kind, ..Default::default() },
            AutomaticConfig { shield_grab: None, backup: Some(&backup) },
        );
        assert_eq!(out.requested & (MAPPER_A | MAPPER_X), if expected { MAPPER_A | MAPPER_X } else { 0 });
    }
}

#[test]
fn blocked_shieldstun_observation_still_delivers_grab_or_up_b_on_release() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::out_of_shield::Runtime;
    let grab = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let backup = recipe("auto_shield_backup", 20., 12., "up_special:4");
    for (x, expected) in [(5., MAPPER_R), (-5., MAPPER_B)] {
        let mut runtime = Runtime::new();
        let c = own(status::GUARD, 1.);
        let stun = kirby_assist_core::policies::out_of_shield::Context {
            status: status::GUARD_DAMAGE, shield_ready: false, stopped: true, ..c
        };
        assert!(!runtime.admit_hit(false, status::GUARD_DAMAGE, stun));
        let hit = runtime.admit_hit(true, status::GUARD, c);
        let mut targets = target(status::WAIT, x, 0.);
        targets[0].as_mut().unwrap().actionable_in = Some(0.);
        runtime.evaluate(|policy| policy.sample_automatic_configured(
            hit, c, GameplayContext { shield_hit: hit, ..lc(c) }, targets, None,
            true, 10., Some(12.), AssistSettings { fighter_kind: c.kind, ..Default::default() },
            AutomaticConfig { shield_grab: Some(&grab), backup: Some(&backup) },
        ));
        assert_eq!(runtime.output().requested & (MAPPER_R | MAPPER_B), expected);
    }
}

#[test]
fn confirmed_hit_chooses_front_grab_or_configured_backup_once() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::out_of_shield::Runtime;
    let grab = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let backup = recipe("auto_shield_backup", 20., 12., "up_special:4");
    for (x, expected) in [(5., MAPPER_R), (-5., MAPPER_B), (15., MAPPER_B), (30., 0)] {
        let mut runtime = Runtime::new();
        let c = own(status::GUARD, 0.);
        let mut targets = target(status::WAIT, x, 0.);
        targets[0].as_mut().unwrap().actionable_in = Some(0.);
        assert!(!runtime.admit_hit(true, status::GUARD, c));
        let hit = runtime.admit_hit(true, status::GUARD_DAMAGE, c);
        assert!(hit);
        runtime.evaluate(|policy| policy.sample_automatic_configured(
            hit, c, GameplayContext { shield_hit: hit, ..lc(c) }, targets, None,
            true, 10., Some(12.), AssistSettings { fighter_kind: c.kind, ..Default::default() },
            AutomaticConfig { shield_grab: Some(&grab), backup: Some(&backup) },
        ));
        assert_eq!(runtime.output().requested & (MAPPER_R | MAPPER_B), expected, "x={x}");
    }
}
