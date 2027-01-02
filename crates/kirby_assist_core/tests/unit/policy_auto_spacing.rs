use super::*;
use crate::fighters::{fighter_kinds, native_states::{status, situation}};
use crate::shared::native_input::{MAPPER_A, MAPPED_ATTACK, MAPPER_LEFT_STICK_DIRECTIONS};

fn sample_bounds(_: i32, _: &str, axis: [f32; 2], facing: f32) -> Option<[[f32; 2]; 2]> {
    Some(if axis[0] > 0. { [[0., 20.], [-12., 12.]] }
        else if axis[0] < 0. { [[-20., 0.], [-12., 12.]] }
        else if axis[1] > 0. { [[-12., 12.], [0., 20.]] }
        else if facing > 0. { [[0., 20.], [-4., 4.]] }
        else { [[-20., 0.], [-4., 4.]] })
}

fn measured_body(target: Opponent, shift: f32, depth: f32) -> (u32, game_reader_api::geometry::BodyBounds, f32) {
    let origin = [target.position[0] + shift, target.position[1], depth];
    (target.id, game_reader_api::geometry::BodyBounds { origin, dimensions: [1., 5., 1.] }, 0.)
}

fn with_coverage() -> Spacing {
    Spacing::with_coverage(sample_bounds)
}

#[test]
fn measured_kirby_tilt_is_bound_to_pose_target_and_depth() {
    let cfg = Config { fighter_kind: fighter_kinds::KIRBY, poke: 2, ..Default::default() };
    for facing in [-1., 1.] {
        let target = Opponent { position: [18. * facing, 0.], velocity: [0.; 2], ..enemy() };
        let own = GameplayContext { facing, grab_scale: Some(1.),
            spacing_body: Some(measured_body(target, 0., 0.)), ..context() };
        let hits = |c| Spacing::new().sample(1, true, cfg, c, Some(target)).attack;
        assert!(hits(own));
        assert!(!hits(GameplayContext { spacing_body: None, ..own }));
        assert!(!hits(GameplayContext { grab_scale: Some(1.2), ..own }));
        assert!(!hits(GameplayContext { spacing_body: Some(measured_body(Opponent { id: 3, ..target }, 0., 0.)), ..own }));
        assert!(!hits(GameplayContext { spacing_body: Some(measured_body(target, 0., 20.)), ..own }));
    }
}

fn config() -> Config { Config { fighter_kind: fighter_kinds::LUCINA, ..Default::default() } }
fn context() -> GameplayContext {
    GameplayContext { gameplay: true, status: status::WAIT, situation: situation::GROUND,
        facing: 1., can_forward_tilt: true, can_up_tilt: true, can_down_tilt: true, can_control: true,
        motion_kind: 1, motion_frame: 1., motion_rate: 1., ..Default::default() }
}
fn enemy() -> Opponent {
    Opponent { id: 2, status: status::WAIT, situation: situation::GROUND,
        position: [18., 0.], velocity: [-1., 0.], vulnerable: true,
        vulnerable_in: Some(0.), actionable_in: Some(0.), attack_active: Some(false),
        ..Default::default() }
}

#[test]
fn wall_out_attacks_approaches_without_owning_movement_or_guard() {
    for side in [-1., 1.] {
        let target = Opponent { position: [side * 18., 0.], velocity: [-side, 0.], ..enemy() };
        let output = with_coverage().sample(1, true, config(), context(), Some(target));
        assert!(output.attack);
        assert_eq!(output.controller.requested, MAPPER_A);
        assert_eq!(output.controller.stick, None);
        assert_eq!(output.controller.owned & MAPPER_LEFT_STICK_DIRECTIONS, 0);
        assert_eq!(output.right_stick, [side, 0.]);
    }
}

#[test]
fn stationary_vulnerable_targets_are_attackable_at_tip_and_close() {
    let tip = Opponent { velocity: [0.; 2], ..enemy() };
    assert!(with_coverage().sample(1, true, config(), context(), Some(tip)).attack);
    let close = Opponent { position: [8., 0.], ..tip };
    assert!(with_coverage().sample(1, true, config(), context(), Some(close)).attack);
}

#[test]
fn distant_shielded_and_unknown_targets_do_not_move_or_attack() {
    for target in [None,
        Some(Opponent { position: [100., 0.], ..enemy() }),
        Some(Opponent { status: status::GUARD, ..enemy() }),
        Some(Opponent { vulnerable: false, vulnerable_in: None, ..enemy() }),
        Some(Opponent { position: [f32::NAN, 0.], ..enemy() })] {
        assert_eq!(with_coverage().sample(1, true, config(), context(), target), Output::default());
    }
}

#[test]
fn spacing_rejects_noncombat_and_unknown_target_observations() {
    let c = GameplayContext { walk_stick: Some(0.7), safe_ground: [true; 2], ..context() };
    for target in [
        Opponent { status: status::DEAD, ..enemy() },
        Opponent { status: status::REBIRTH, ..enemy() },
        Opponent { status: status::CAPTURE_WAIT, ..enemy() },
        Opponent { status: -1, ..enemy() },
        Opponent { situation: -1, ..enemy() },
        Opponent { motion: Some(crate::shared::observations::gameplay::MotionTiming {
            kind: 1, frame: 1., rate: f32::NAN, remaining: None,
        }), ..enemy() },
        Opponent { motion: Some(crate::shared::observations::gameplay::MotionTiming {
            kind: 1, frame: 1., rate: -1., remaining: None,
        }), ..enemy() },
    ] {
        assert_eq!(with_coverage().sample(1, true, config(), c, Some(target)), Output::default());
        assert!(!valid_target(&target));
        let mut spacing = with_coverage();
        assert!(spacing.sample(1, true, config(), c, Some(enemy())).attack);
        spacing.mapped(1);
        assert_eq!(spacing.sample(2, true, config(), c, Some(target)), release_output());
    }
    let stationary = Opponent { motion: Some(crate::shared::observations::gameplay::MotionTiming {
        kind: 1, frame: 1., rate: 0., remaining: None,
    }), ..enemy() };
    assert!(with_coverage().sample(1, true, config(), c, Some(stationary)).attack);
}

#[test]
fn mapped_attack_requires_a_release_and_native_progress_before_rearming() {
    let mut runtime = with_coverage();
    runtime.evaluate(1, config(), context(), Some(enemy()));
    assert!(runtime.output().attack);
    runtime.acknowledge(1, MAPPED_ATTACK);
    runtime.evaluate(2, config(), context(), None);
    assert!(!runtime.output().attack);
    assert_ne!(runtime.output().controller.owned & MAPPER_A, 0);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
    runtime.acknowledge(2, 0);
    runtime.evaluate(3, config(), context(), Some(enemy()));
    assert!(!runtime.output().attack);
    runtime.evaluate(4, config(), GameplayContext { motion_frame: 2., ..context() }, Some(enemy()));
    assert!(runtime.output().attack);
}

#[test]
fn manual_suspension_retains_only_delivered_release_work() {
    let mut runtime = with_coverage();
    runtime.evaluate(1, config(), context(), Some(enemy()));
    runtime.acknowledge(1, MAPPED_ATTACK);
    runtime.suspend_for_manual();
    runtime.evaluate(2, config(), context(), None);
    assert_ne!(runtime.output().controller.owned & MAPPER_A, 0);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
}

#[test]
fn held_runtime_neutral_and_walk_packets_replace_manual_actions() {
    use crate::manual_controls::ManualOverlay;
    use crate::assistance::controller::action_owner::Owner;
    use crate::shared::native_input::{ButtonTrace, MAPPER_B, MAPPER_R, MAPPER_X,
        MAPPER_LEFT_STICK_RIGHT, MAPPER_RIGHT_STICK_UP};
    let mut runtime = with_coverage();
    let c = GameplayContext { walk_stick: Some(0.3), safe_ground: [true; 2], ..context() };
    for (tick, target, stick) in [(1, None, [0.; 2]),
        (2, Some(Opponent { position: [8., 0.], attack_active: Some(true), ..enemy() }), [-0.3, 0.])] {
        runtime.evaluate(tick, config(), GameplayContext { shield_threat: target.is_some(), ..c }, target);
        let mut selected = runtime.output().controller;
        assert_eq!(selected.stick, Some(stick));
        selected.owned |= crate::assistance::ledge_trap::SEQUENCE_BUTTONS;
        let physical = MAPPER_A | MAPPER_B | MAPPER_R | MAPPER_X
            | MAPPER_LEFT_STICK_RIGHT | MAPPER_RIGHT_STICK_UP;
        let report = ManualOverlay::default().apply_for_owner(
            Some(Owner::Spacing), ButtonTrace { held: physical, ..Default::default() },
            [1., 1.], crate::shared::native_input::sequence_flick_consumption(selected.owned, true), selected,
        );
        assert_eq!(report.stick, stick);
        assert_eq!(report.buttons.held & physical, 0);
    }
}

#[test]
fn held_runtime_reserves_neutral_only_while_native_inputs_are_available() {
    let mut runtime = with_coverage();
    runtime.evaluate(1, config(), context(), None);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
    for (tick, c) in [
        GameplayContext { stopped: true, ..context() },
        GameplayContext { status: status::ATTACK, can_control: false, ..context() },
        GameplayContext { status: status::JUMP_SQUAT, ..context() },
        GameplayContext { status: status::CAPTURE_WAIT, ..context() },
        GameplayContext { situation: situation::AIR, status: status::FALL, can_air_attack: false, ..context() },
        GameplayContext { gameplay: false, ..context() },
    ].into_iter().enumerate() {
        runtime.evaluate(tick as i64 + 2, config(), c, None);
        assert_eq!(runtime.output(), Output::default());
    }
    runtime.evaluate(10, config(), context(), None);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
    runtime.evaluate(11, Config { poke: 4, ..config() }, context(), None);
    assert_eq!(runtime.output(), Output::default());
}

#[test]
fn forced_or_unreadable_status_invalidates_same_tick_spacing_aim() {
    for status in [status::CAPTURE_WAIT, status::REBIRTH, -1] {
        let mut spacing = with_coverage();
        assert!(spacing.sample(1, true, config(), context(), Some(enemy())).attack);
        let interrupted = GameplayContext { status, ..context() };
        assert_eq!(spacing.sample(1, true, config(), interrupted, Some(enemy())), Output::default());
        assert!(!spacing.sample(1, true, config(), context(), Some(enemy())).attack);
    }
}

#[test]
fn unavailable_situation_does_not_erase_a_delivered_spacing_press() {
    let mut runtime = with_coverage();
    runtime.evaluate(1, config(), context(), Some(enemy()));
    assert!(runtime.output().attack);
    runtime.acknowledge(1, MAPPED_ATTACK);
    let gap = GameplayContext { situation: situation::UNAVAILABLE, ..context() };
    runtime.evaluate(2, config(), gap, Some(enemy()));
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate(3, config(), context(), Some(enemy()));
    assert!(!runtime.output().attack);
    assert_ne!(runtime.output().controller.owned & MAPPER_A, 0);
}

#[test]
fn native_attack_recovery_relinquishes_takeover_without_forgetting_mapped_release() {
    let mut runtime = with_coverage();
    runtime.evaluate(1, config(), context(), Some(enemy()));
    assert!(runtime.output().attack);
    runtime.acknowledge(1, MAPPED_ATTACK);
    runtime.evaluate(2, config(), GameplayContext {
        status: status::ATTACK, can_control: false, ..context()
    }, Some(enemy()));
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate(3, config(), context(), Some(enemy()));
    assert!(!runtime.output().attack);
    assert_ne!(runtime.output().controller.owned & MAPPER_A, 0);
    assert_eq!(runtime.output().controller.requested & MAPPER_A, 0);
    runtime.acknowledge(3, 0);
    runtime.evaluate(4, config(), GameplayContext { motion_frame: 2., ..context() }, Some(enemy()));
    assert!(runtime.output().attack);
}

#[test]
fn duplicate_polls_and_hitstop_do_not_spend_the_attack_release() {
    let mut spacing = with_coverage();
    let first = spacing.sample(1, true, config(), context(), Some(enemy()));
    assert_eq!(spacing.sample(1, true, config(), context(), Some(enemy())), first);
    spacing.mapped(1);
    assert_eq!(spacing.sample(2, true, config(), GameplayContext { stopped: true, ..context() }, Some(enemy())), Output::default());
    let release = spacing.sample(3, true, config(), context(), None);
    assert_ne!(release.controller.owned & MAPPER_A, 0);
}

#[test]
fn mapped_spacing_release_cannot_reopen_attack_on_the_same_poll() {
    let mut spacing = with_coverage();
    let mut c = context();
    assert!(spacing.sample(1, true, config(), c, Some(enemy())).attack);
    spacing.mapped(1);
    c.motion_frame += 1.;
    let release = spacing.sample(2, true, config(), c, Some(enemy()));
    assert!(!release.attack);
    spacing.mapped(2);
    assert_eq!(spacing.sample(2, true, config(), c, Some(enemy())), release);
    c.motion_frame += 1.;
    assert!(spacing.sample(3, true, config(), c, Some(enemy())).attack);
}

#[test]
fn missing_aerial_physics_blocks_attack_prediction_for_either_actor() {
    let physics = crate::shared::observations::gameplay::AirPhysics::new(0.08, 2.).unwrap();
    let air = GameplayContext { status: status::FALL, situation: situation::AIR,
        can_air_attack: true, air_physics: Some(physics), ..context() };
    let target = Opponent { situation: situation::AIR, air_physics: Some(physics), ..enemy() };
    assert!(with_coverage().sample(1, true, config(), air, Some(target)).attack);
    assert!(!with_coverage().sample(1, true, config(), GameplayContext { air_physics: None, ..air }, Some(target)).attack);
    assert!(!with_coverage().sample(1, true, config(), air, Some(Opponent { air_physics: None, ..target })).attack);
}

#[test]
fn selected_attack_never_falls_back_when_its_transition_is_unavailable() {
    for (poke, unavailable) in [
        (1, GameplayContext { can_forward_tilt: false, ..context() }),
        (2, GameplayContext { can_down_tilt: false, ..context() }),
        (3, GameplayContext { can_up_tilt: false, ..context() }),
    ] {
        let cfg = Config { poke, ..config() };
        let target = Some(Opponent { position: [6., 0.], velocity: [0.; 2], ..enemy() });
        assert!(with_coverage().sample(1, true, cfg, context(), target).attack, "poke {poke}");
        assert!(!with_coverage().sample(1, true, cfg, unavailable, target).attack, "poke {poke}");
    }
    let disabled = Config { poke: 4, ..config() };
    assert_eq!(with_coverage().sample(1, true, disabled, context(), Some(enemy())), Output::default());
}

#[test]
fn held_runtime_attack_and_release_reports_neutralize_the_players_left_stick() {
    use crate::manual_controls::{ManualOverlay, TurboOutput};
    use crate::shared::native_input::ButtonTrace;
    let mut runtime = with_coverage();
    let mut overlay = ManualOverlay::default();
    runtime.evaluate(1, config(), context(), Some(enemy()));
    assert!(runtime.output().attack);
    for (tick, physical) in [(1, [0.25, -0.4]), (2, [-0.75, 0.2])] {
        if tick == 2 {
            runtime.acknowledge(1, MAPPED_ATTACK);
            runtime.evaluate(tick, config(), context(), None);
        }
        let output = runtime.output().controller;
        let report = overlay.apply_controls(ButtonTrace::default(), physical,
            TurboOutput { stick: output.stick }, 0, output.requested, output.owned);
        assert_eq!(report.stick, [0.; 2]);
        assert_eq!(report.owned_buttons & MAPPER_LEFT_STICK_DIRECTIONS, MAPPER_LEFT_STICK_DIRECTIONS);
    }
}

#[test]
fn known_recovery_window_can_be_punished_without_approaching() {
    let target = Opponent { status: status::ATTACK_LW3, velocity: [0.; 2],
        actionable_in: Some(40.), ..enemy() };
    let output = with_coverage().sample(1, true, config(), context(), Some(target));
    assert!(output.attack);
    assert_eq!(output.controller.stick, None);
}

#[test]
fn retreat_uses_the_native_walk_axis_without_a_dash_flick() {
    use crate::manual_controls::ManualOverlay;
    use crate::assistance::controller::action_owner::Owner;
    use crate::shared::native_input::{sequence_flick_consumption, MAPPER_LEFT_STICK_HORIZONTAL};
    for side in [-1., 1.] {
        let c = GameplayContext { shield_threat: true, walk_stick: Some(0.7), safe_ground: [true; 2], ..context() };
        let target = Opponent { position: [side * 8., 0.], attack_active: Some(true), ..enemy() };
        let out = with_coverage().sample(1, true, config(), c, Some(target)).controller;
        let raw = ManualOverlay::default().apply_for_owner(
            Some(Owner::Spacing), Default::default(), [0.; 2],
            sequence_flick_consumption(out.owned, true), out,
        );
        assert_eq!(raw.stick, [-side * 0.7, 0.]);
        assert_eq!((raw.buttons.held | raw.buttons.pressed) & MAPPER_LEFT_STICK_HORIZONTAL, 0);
        assert_eq!(out.owned, MAPPER_LEFT_STICK_HORIZONTAL);
    }
}

#[test]
fn missing_geometry_skips_attacks_and_projected_movement_even_at_point_blank() {
    let c = GameplayContext { walk_stick: Some(0.7), safe_ground: [true; 2], ..context() };
    for x in [0., 8., 21.] {
        let target = Opponent { position: [x, 0.], ..enemy() };
        assert_eq!(Spacing::new().sample(1, true, config(), c, Some(target)), Output::default());
    }
}

#[test]
fn verified_coverage_is_not_shared_between_moves_or_missing_clocks() {
    let mut policy = Spacing::with_coverage(|kind, name, axis, facing| {
        if kind != fighter_kinds::LUCINA || name != "Forward Tilt" { return None; }
        sample_bounds(kind, name, axis, facing)
    });
    let forward = Config { poke: 1, ..config() };
    let down = Config { poke: 2, ..config() };
    assert!(!policy.sample(1, true, down, context(), Some(enemy())).attack);
    let unknown = Opponent { vulnerable: false, vulnerable_in: None, ..enemy() };
    assert!(!policy.sample(2, true, forward, context(), Some(unknown)).attack);
    assert!(policy.sample(3, true, forward, context(), Some(enemy())).attack);
}

#[test]
fn reachable_crossups_and_point_blank_targets_use_measured_contact() {
    for side in [-1., 1.] {
        let own = GameplayContext { walk_stick: Some(0.7),
            safe_ground: [true; 2], ..context() };
        for gap in [0., 0.1, 8., 18.] {
            let target = Opponent { position: [side * gap, 0.], velocity: [-side * 2., 0.], ..enemy() };
            let mut runtime = with_coverage();
            runtime.evaluate(1, config(), own, Some(target));
            runtime.steer(-side);
            let out = runtime.output();
            assert!(out.attack, "gap={gap}, side={side}");
            assert_eq!(out.controller.stick, Some([0.; 2]));
            runtime.acknowledge(1, MAPPED_ATTACK);
            runtime.evaluate(2, config(), own, Some(target));
            assert_eq!(runtime.output().controller.requested, 0);
            assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
        }
    }
}

#[test]
fn spacing_needs_active_frames_but_total_duration_is_only_a_tiebreaker() {
    for (fighter_kind, poke, expected) in [
        (fighter_kinds::SNAKE, 1, true), (fighter_kinds::SIMON, 2, true),
        (fighter_kinds::META_KNIGHT, 1, true), (fighter_kinds::BAYONETTA, 1, true),
        (fighter_kinds::HERO, 1, true), (fighter_kinds::KAZUYA, 1, true),
        (fighter_kinds::KAZUYA, 2, true), (fighter_kinds::KAZUYA, 3, true),
        (fighter_kinds::RYU, 3, true), (fighter_kinds::RYU, 1, false),
        (fighter_kinds::SORA, 1, false),
    ] {
        let cfg = Config { fighter_kind, poke, ..config() };
        let target = Opponent { position: [4., 0.], velocity: [0.; 2], ..enemy() };
        // Twin Pistons has known active frames but no confirmed total duration.
        let out = with_coverage().sample(1, true, cfg, context(), Some(target));
        assert_eq!(out.attack, expected, "{fighter_kind} {poke}");
    }
}

#[test]
fn spacing_has_no_idle_gap_between_retreat_and_poke_range() {
    let c = GameplayContext { walk_stick: Some(0.7),
        safe_ground: [true; 2], ..context() };
    let stationary = Opponent { position: [14., 0.], velocity: [0.; 2], ..enemy() };
    let out = with_coverage().sample(1, true, config(), c, Some(stationary));
    assert!(out.attack);
    let corner = GameplayContext { safe_ground: [false, true], ..c };
    assert!(with_coverage().sample(1, true, config(), corner, Some(stationary)).attack);
    let blocked = Opponent { attack_active: Some(true), ..stationary };
    assert_eq!(with_coverage().sample(1, true, config(), corner, Some(blocked)), Output::default());
}

#[test]
fn pressure_during_ground_movement_can_steer_away_and_release_attack() {
    let target = Opponent { attack_active: Some(true), ..enemy() };
    let mut policy = with_coverage();
    assert!(policy.sample(1, true, config(), context(), Some(enemy())).attack);
    policy.mapped(1);
    for (tick, status) in [status::WALK, status::DASH, status::RUN, status::RUN_BRAKE,
        status::TURN_RUN, status::SQUAT].into_iter().enumerate() {
        let c = GameplayContext { status, shield_threat: true, walk_stick: Some(0.7), safe_ground: [true; 2],
            motion_frame: tick as f32 + 2., ..context() };
        let out = policy.sample(tick as i64 + 2, true, config(), c, Some(target));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, Some([-0.7, 0.]), "status {status}");
        if tick == 0 {
            assert_ne!(out.controller.owned & MAPPER_A, 0);
            policy.mapped(2);
        }
    }
}

#[test]
fn spacing_repeats_verified_attacks_on_fresh_native_frames() {
    let c = GameplayContext { walk_stick: Some(0.3), safe_ground: [true; 2], ..context() };
    let near = Opponent { position: [17., 0.], velocity: [0.; 2], ..enemy() };
    assert_eq!(adjust_spacing(c, near), None);
    let mut spacing = with_coverage();
    let tip = Opponent { position: [18., 0.], ..near };
    for tick in 2..10 {
        let frame = GameplayContext { motion_frame: tick as f32, ..c };
        let out = spacing.sample(tick, true, config(), frame, Some(tip));
        assert_eq!(out.attack, tick % 2 == 0);
        assert_ne!(out.controller.owned & MAPPER_A, 0);
        assert_ne!(out.controller.stick, Some([-0.3, 0.]));
        spacing.mapped(tick);
    }
}

#[test]
fn automatic_down_tilt_rejects_rear_and_high_recovery_targets() {
    for position in [[-5., 0.], [5., 6.]] {
        let target = Opponent { position, status: status::ATTACK_LW3, velocity: [0.; 2],
            actionable_in: Some(40.), ..enemy() };
        assert!(attack_contact(&with_coverage(), config(), context(), target, [0., -1.]).is_none());
    }
}

#[test]
fn non_tilt_c_stick_uses_analog_attack_then_releases() {
    for (poke, axis) in [(1, [0.6, 0.]), (2, [0., -0.6]), (3, [0., 0.6])] {
        let mut spacing = with_coverage();
        let cfg = Config { tilt_stick: false, poke, ..config() };
        let target = Opponent { status: status::ATTACK_LW3, position: [6., 0.],
            velocity: [0.; 2], actionable_in: Some(40.), ..enemy() };
        let out = spacing.sample(1, true, cfg, context(), Some(target));
        assert_eq!(out.controller.requested, MAPPER_A);
        assert_eq!(out.controller.stick, Some(axis));
        assert_eq!(out.right_stick, [0.; 2]);
        spacing.mapped(1);
        let release = spacing.sample(2, true, cfg, context(), None);
        assert_eq!(release.controller.requested, 0);
        assert_eq!(release.controller.stick, None);
    }
}

#[test]
fn recovery_spacing_requires_both_countdown_and_native_air_attack() {
    let physics = crate::shared::observations::gameplay::AirPhysics::new(0.08, 2.).unwrap();
    let target = Opponent { situation: situation::AIR, air_physics: Some(physics), ..enemy() };
    for (remaining, ready, expected) in [
        (None, true, false),
        (Some(f32::NAN), true, false),
        (Some(10.), true, false),
        (Some(9.), false, false),
        (Some(9.), true, true),
    ] {
        let mut runtime = with_coverage();
        let own = GameplayContext {
            status: status::DAMAGE_FLY,
            situation: situation::AIR,
            air_physics: Some(physics),
            can_air_attack: ready,
            reaction_remaining: remaining,
            ..context()
        };
        runtime.evaluate(1, config(), own, Some(target));
        assert_eq!(runtime.output().attack, expected);
        if !expected {
            assert_eq!(runtime.output(), Output::default());
        }
    }
}

#[test]
fn stationary_spacing_counts_only_progress_from_the_same_opponent() {
    use crate::shared::observations::gameplay::MotionTiming;
    let target = |id, frame| Opponent {
        id,
        motion: Some(MotionTiming { kind: 2, frame, rate: 1., remaining: None }),
        ..enemy()
    };
    let mut runtime = with_coverage();
    runtime.evaluate(1, config(), context(), Some(target(2, 1.)));
    assert!(runtime.output().attack);
    runtime.acknowledge(1, MAPPED_ATTACK);
    runtime.evaluate(2, config(), context(), Some(target(2, 1.)));
    runtime.acknowledge(2, 0);
    runtime.evaluate(3, config(), context(), Some(target(3, 20.)));
    assert!(!runtime.output().attack);
    runtime.evaluate(4, config(), context(), Some(target(3, 21.)));
    assert!(runtime.output().attack);
}

#[test]
fn measured_disjoint_retreat_requires_floor_support() {
    let target = Opponent { position: [60., 0.], attack_active: Some(true), ..enemy() };
    let mut own = GameplayContext { walk_stick: Some(0.4), safe_ground: [false; 2], ..context() };
    assert_eq!(adjust_spacing(own, target), None);
    own.shield_threat = true;
    assert_eq!(adjust_spacing(own, target), None);
    own.safe_ground = [true; 2];
    assert_eq!(adjust_spacing(own, target), Some([-0.4, 0.]));
}

#[test]
fn held_spacing_allows_steering_away_but_never_chases_a_target() {
    let mut runtime = with_coverage();
    let c = GameplayContext { walk_stick: Some(0.7), safe_ground: [true; 2], ..context() };
    let mut poll = |tick, context, target, x| {
        runtime.evaluate(tick, config(), context, target);
        runtime.steer(x);
        runtime.output()
    };
    let far = Opponent { position: [80., 0.], ..enemy() };
    for x in [-1_f32, 1.] {
        assert_eq!(poll(1, c, None, x).controller.stick, Some([x * 0.7, 0.]));
        assert_eq!(poll(2, c, Some(far), x).controller.stick, Some([x.min(0.) * 0.7, 0.]));
    }
    let corner = GameplayContext { safe_ground: [false, true], ..c };
    assert_eq!(poll(3, corner, None, -1.).controller.stick, Some([0.; 2]));
    let guard = Opponent { status: status::GUARD, position: [8., 0.], ..enemy() };
    assert_eq!(poll(4, GameplayContext { shield_threat: true, ..corner }, Some(guard), 1.).controller.stick, Some([0.; 2]));
    assert_eq!(poll(5, GameplayContext { shield_threat: true, ..c }, Some(guard), 1.).controller.stick, Some([-0.7, 0.]));
    let close = Opponent { position: [8., 0.], velocity: [0.; 2], ..enemy() };
    let attack = poll(6, c, Some(close), -1.);
    assert!(attack.attack);
    assert_eq!(attack.controller.stick, Some([0.; 2]));
}

#[test]
fn measured_tilt_requires_same_fighter_session_move_facing_scale_and_target_depth() {
    let mut spacing = Spacing::new();
    let kind = fighter_kinds::LUCINA;
    let data = crate::fighters::fighter_data::named_move(kind, "Down Tilt").unwrap();
    let strike = Strike { slot: 0, motion: data.motions[0], frame: data.active[0].first, facing: 1., scale: 1.,
        situation: situation::GROUND, mask: situation::ATTACK_GROUND_MASK, start: [18., 3., 0.],
        end: [18., 3., 0.], radius: 2. };
    let target = Opponent { velocity: [0.; 2], ..enemy() };
    let own = GameplayContext { grab_scale: Some(1.), spacing_body: Some(measured_body(target, 0., 0.)), ..context() };
    let cfg = Config { poke: 2, ..config() };
    let hits = |s: &Spacing, c, cfg| attack_contact(s, cfg, c, target, [0., -1.]).is_some();
    assert!(!hits(&spacing, own, cfg));
    let mut volumes = [None; 8];
    volumes[0] = Some(Strike { start: [50.; 3], end: [50.; 3], ..strike });
    volumes[1] = Some(Strike { slot: 1, ..strike });
    spacing.observe(5, 0, kind, &volumes);
    spacing.reset();
    assert!(hits(&spacing, own, cfg));
    assert!(!hits(&spacing, GameplayContext { facing: -1., ..own }, cfg));
    assert!(!hits(&spacing, GameplayContext { grab_scale: Some(2.), ..own }, cfg));
    assert!(!hits(&spacing, GameplayContext { spacing_body: Some(measured_body(target, 0., 10.)), ..own }, cfg));
    assert!(!hits(&spacing, own, Config { poke: 1, ..cfg }));
    for shift in [-4., 4., f32::NAN] {
        let shifted = GameplayContext { spacing_body: Some(measured_body(target, shift, 0.)), ..own };
        assert!(!hits(&spacing, shifted, cfg));
    }
    // A leaning defender can also be in reach while its root is too far away.
    let far = Opponent { position: [22., 0.], ..target };
    let lean = GameplayContext { spacing_body: Some(measured_body(far, -4., 0.)), ..own };
    assert!(attack_contact(&spacing, cfg, lean, far, [0., -1.]).is_some());
    // Relearning the same pose with only the far slot invalidates the old close slot.
    volumes[1] = None;
    spacing.observe(5, 0, kind, &volumes);
    assert!(!hits(&spacing, own, cfg));
    volumes[0] = Some(strike);
    spacing.observe(5, 0, kind, &volumes);
    assert!(hits(&spacing, own, cfg));
    spacing.observe(6, 0, kind, &[None; 8]);
    assert!(!hits(&spacing, own, cfg));
}

#[test]
fn measured_air_contact_uses_the_same_landing_cost_as_coverage() {
    let cfg = Config { aerial: 2, ..config() };
    let data = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap();
    let physics = crate::shared::observations::gameplay::AirPhysics::new(0.08, 2.).unwrap();
    let target = Opponent { situation: situation::AIR, air_physics: Some(physics), velocity: [0.; 2], ..enemy() };
    let own = GameplayContext { status: status::FALL, situation: situation::AIR,
        can_air_attack: true, air_physics: Some(physics), grab_scale: Some(1.), input_delay: 1.25,
        spacing_body: Some(measured_body(target, 0., 0.)), ..context() };
    let mut spacing = Spacing::new();
    let mut shapes = [None; 8];
    shapes[0] = Some(Strike { slot: 0, motion: data.motions[0], frame: data.active[0].first, facing: 1., scale: 1.,
        situation: situation::AIR, mask: situation::ATTACK_AIR_MASK, start: [18., 3., 0.],
        end: [18., 3., 0.], radius: 2. });
    spacing.observe(1, 0, cfg.fighter_kind, &shapes);
    for resolver in [&spacing, &with_coverage()] {
        let contact = attack_contact(resolver, cfg, own, target, [1., 0.]).unwrap();
        assert_eq!(Some(contact.commitment), data.landing_lag);
        assert_eq!(contact.in_frames, f32::from(data.active[0].first) + own.input_delay);
    }
}

#[test]
fn observed_misses_supersede_only_the_matching_reference_frames() {
    let cfg = Config { fighter_kind: fighter_kinds::KIRBY, poke: 2, ..Default::default() };
    let target = Opponent { velocity: [0.; 2], ..enemy() };
    let own = GameplayContext { grab_scale: Some(1.), spacing_body: Some(measured_body(target, 0., 0.)), ..context() };
    let mut spacing = Spacing::new();
    let time = |s: &Spacing| attack_contact(s, cfg, own, target, [0., -1.]).map(|c| c.in_frames);
    assert_eq!(time(&spacing), Some(4.));
    for frame in 4..=6 {
        let mut shapes = [None; 8];
        shapes[0] = Some(Strike { slot: 0, motion: crate::shared::timing::motion_hash("attack_lw3"),
            frame, facing: 1., scale: 1., situation: situation::GROUND, mask: situation::ATTACK_GROUND_MASK,
            start: [50.; 3], end: [50.; 3], radius: 2. });
        spacing.observe(1, 0, cfg.fighter_kind, &shapes);
        assert!(time(&spacing).is_none_or(|t| t > f32::from(frame)));
    }
    assert!(time(&spacing).is_none());
}

fn measured_pair(target: Opponent) -> GameplayContext {
    let (_, mut own, _) = measured_body(Opponent { position: [0.; 2], ..target }, 0., 0.);
    own.dimensions = [4., 10., 2.];
    GameplayContext { spacing_self: Some(own), spacing_body: Some(measured_body(target, 0., 0.)),
        grab_scale: Some(1.), walk_stick: Some(0.65), safe_ground: [true; 2], ..context() }
}

#[test]
fn first_use_spacing_checks_both_bodies_and_native_windows_across_the_roster() {
    let close = Opponent { position: [6., 0.], velocity: [0.; 2], ..enemy() };
    let far = Opponent { position: [25., 0.], ..close };
    let mut timed = 0;
    for fighter in crate::fighters::fighter_data::all() {
        let config = Config { fighter_kind: fighter.kind, ..config() };
        let mut spacing = Spacing::new();
        spacing.evaluate(1, config, measured_pair(far), Some(far));
        assert_eq!(spacing.output().controller.stick, Some([0.; 2]));
        spacing.evaluate(2, config, GameplayContext { safe_ground: [true, false], ..measured_pair(far) }, Some(far));
        assert_eq!(spacing.output().controller.stick, Some([0.; 2]));
        spacing.evaluate(3, config, measured_pair(close), Some(close));
        let known = ["Forward Tilt", "Down Tilt"].iter().any(|name| {
            crate::fighters::fighter_data::first_tilt(fighter.kind, name)
                .is_some_and(|m| !m.active.is_empty())
        });
        assert_eq!(spacing.output().attack, known, "kind {}", fighter.kind);
        timed += usize::from(known);
        for target in [
            Opponent { attack_active: Some(true), ..close },
            Opponent { position: [6., -24.1], ..close },
            Opponent { vulnerable: false, vulnerable_in: None, ..close },
        ] {
            assert!(!Spacing::new().sample(1, true, config, measured_pair(target), Some(target)).attack);
        }
    }
    assert!(timed >= 89);
}

#[test]
fn first_use_spacing_catches_a_pass_between_active_frames() {
    let cfg = Config { poke: 1, ..config() };
    let data = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Tilt").unwrap();
    let first = f32::from(data.active[0].first);
    let x = 10. + first * 2.;
    let target = Opponent { position: [x, 0.], velocity: [-1., 0.], ..enemy() };
    let own = GameplayContext { velocity: [1., 0.], ..measured_pair(target) };
    let hit = attack_contact(&Spacing::new(), cfg, own, target, [1., 0.]).unwrap();
    assert_eq!(hit.in_frames, first + 0.5);
    let away = Opponent { velocity: [2., 0.], ..target };
    assert!(attack_contact(&Spacing::new(), cfg, own, away, [1., 0.]).is_none());
}

#[test]
fn measured_miss_vetoes_a_close_range_estimate() {
    let target = Opponent { position: [6., 0.], velocity: [0.; 2], ..enemy() };
    let cfg = Config { poke: 1, ..config() };
    let mut spacing = Spacing::new();
    let data = crate::fighters::fighter_data::first_tilt(cfg.fighter_kind, "Forward Tilt").unwrap();
    let mut strikes = [None; 8];
    strikes[0] = Some(Strike { slot: 0, motion: data.motions[0], frame: data.active[0].first, facing: 1.,
        scale: 1., situation: situation::GROUND, mask: situation::ATTACK_GROUND_MASK,
        start: [50.; 3], end: [50.; 3], radius: 1. });
    spacing.observe(1, 1, cfg.fighter_kind, &strikes);
    assert!(!spacing.sample(1, true, cfg, measured_pair(target), Some(target)).attack);
}

#[test]
fn delayed_spacing_does_not_attack_a_target_that_has_already_left_reach() {
    let cfg = Config { poke: 1, ..config() };
    for (speed, expected) in [(0., true), (4., false)] {
        let target = Opponent { position: [6., 0.], velocity: [speed, 0.],
            actionable_in: None, attack_active: None, vulnerable_in: None, ..enemy() };
        let own = GameplayContext { input_delay: 5., ..measured_pair(target) };
        for spacing in [Spacing::new(), with_coverage()] {
            assert_eq!(attack_contact(&spacing, cfg, own, target, [1., 0.]).is_some(), expected);
        }
    }
    let kirby = Config { fighter_kind: fighter_kinds::KIRBY, poke: 2, ..Default::default() };
    let foe = Opponent { velocity: [0.; 2], ..enemy() };
    let own = GameplayContext { input_delay: 2., velocity: [-2., 0.], ..measured_pair(foe) };
    assert!(attack_contact(&Spacing::new(), kirby, own, foe, [0., -1.]).is_none());
}

#[test]
fn walking_spacing_pokes_on_current_or_projected_entry_even_without_enemy_recovery() {
    let config = Config { poke: 1, ..config() };
    for (x, dx, expected) in [(6., 4., true), (16., -1., true), (32., 1., false)] {
        let target = Opponent { position: [x, 0.], velocity: [dx, 0.], actionable_in: None,
            attack_active: None, vulnerable_in: None, ..enemy() };
        let c = GameplayContext { status: status::WALK, velocity: [0.5, 0.], ..measured_pair(target) };
        let mut spacing = Spacing::new();
        spacing.evaluate(1, config, c, Some(target));
        assert_eq!(spacing.output().attack, expected, "{x} {dx}");
        assert_eq!(spacing.output().controller.requested, if expected { MAPPER_A } else { 0 });
    }
}

#[test]
fn spacing_retreats_then_attacks_without_a_forward_walk_even_when_facing_away() {
    for side in [-1., 1.] {
        let mut spacing = Spacing::new();
        let mut sample = |tick, state, x, recovery, facing| {
            let foe = Opponent { status: state, position: [side * x, 0.], velocity: [0.; 2],
                actionable_in: recovery, ..enemy() };
            let c = GameplayContext { facing, ..measured_pair(foe) };
            spacing.evaluate(tick, config(), c, Some(foe));
            spacing.output()
        };
        assert_eq!(sample(1, status::WAIT, 25., Some(0.), -side).controller.stick, Some([0.; 2]));
        assert_eq!(sample(2, status::ATTACK_S3, 8., None, side).controller.stick, Some([-side * 0.65, 0.]));
        assert_eq!(sample(3, status::ATTACK_S3, 15., None, -side).controller.stick, Some([0.; 2]));
        assert_eq!(sample(4, status::ATTACK_S3, 13., Some(24.), -side).controller.stick, Some([0.; 2]));
        let poke = sample(5, status::ATTACK_S3, 8., Some(16.), -side);
        assert!(poke.attack);
        assert_eq!(poke.right_stick, [side, 0.]);
        spacing.acknowledge(5, MAPPED_ATTACK);
        let foe = Opponent { status: status::ATTACK_S3, position: [side * 8., 0.],
            velocity: [0.; 2], actionable_in: Some(15.), ..enemy() };
        spacing.evaluate(6, config(), measured_pair(foe), Some(foe));
        assert!(!spacing.output().attack);
        assert_eq!(spacing.output().controller.stick, Some([0.; 2]));
    }
}

#[test]
fn spacing_protects_the_gap_against_rushes_and_respects_the_edge() {
    for side in [-1., 1.] {
        let foe = Opponent { position: [side * 14., 0.], velocity: [-side * 2., 0.], ..enemy() };
        let mut c = GameplayContext { input_delay: 2., can_forward_tilt: false,
            can_up_tilt: false, can_down_tilt: false, ..measured_pair(foe) };
        let mut spacing = Spacing::new();
        spacing.evaluate(1, config(), c, Some(foe));
        spacing.steer(side);
        assert_eq!(spacing.output().controller.stick, Some([-side * 0.65, 0.]));
        c.safe_ground[usize::from(side < 0.)] = false;
        spacing.evaluate(2, config(), c, Some(foe));
        assert_eq!(spacing.output().controller.stick, Some([0.; 2]));
    }
}

#[test]
fn whiff_punish_must_reach_before_recovery_including_delivery_and_drift() {
    let cfg = Config { poke: 1, ..config() };
    let first = crate::fighters::fighter_data::first_tilt(cfg.fighter_kind, "Forward Tilt").unwrap().active[0].first;
    let deadline = f32::from(first) + 2.;
    for (remaining, speed, expected) in [(deadline, 0., false), (deadline + 0.5, 0., true), (30., 3., false)] {
        let foe = Opponent { status: status::CATCH, position: [8., 0.], velocity: [speed, 0.],
            actionable_in: Some(remaining), ..enemy() };
        let c = GameplayContext { input_delay: 2., ..measured_pair(foe) };
        for mut spacing in [Spacing::new(), with_coverage()] {
            let out = spacing.sample(1, true, cfg, c, Some(foe));
            assert_eq!(out.attack, expected, "remaining={remaining} velocity={speed}");
            if remaining <= deadline { assert_eq!(out.controller.stick, None); }
        }
    }
}

#[test]
fn kirby_intercepts_an_approach_and_does_not_swing_at_an_expired_opening() {
    let cfg = Config { fighter_kind: fighter_kinds::KIRBY, ..config() };
    let approaching = Opponent { position: [12., 0.], velocity: [-1., 0.], ..enemy() };
    let c = measured_pair(approaching);
    let out = Spacing::new().sample(1, true, cfg, c, Some(approaching));
    assert!(out.attack);
    assert_eq!(out.right_stick, [0., -1.]);
    for (remaining, expected) in [(4., false), (4.5, true)] {
        let foe = Opponent { status: status::ATTACK_S4, velocity: [0.; 2],
            actionable_in: Some(remaining), ..approaching };
        let out = Spacing::new().sample(1, true, cfg, c, Some(foe));
        assert_eq!(out.attack, expected);
        assert_ne!(out.controller.stick, Some([0.65, 0.]));
    }
}

#[test]
fn spacing_waits_outside_reach_and_does_not_count_full_walk_speed_through_a_tilt() {
    let cfg = Config { poke: 1, ..config() };
    for x in [25., 11., 9.2] {
        let foe = Opponent { position: [x, 0.], velocity: [0.; 2], ..enemy() };
        let c = GameplayContext { walk_stick_min: Some(0.4), ..measured_pair(foe) };
        let out = Spacing::new().sample(1, true, cfg, c, Some(foe));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, None);
    }
    let foe = Opponent { position: [15., 0.], velocity: [0.; 2], ..enemy() };
    let c = GameplayContext { status: status::WALK, velocity: [1., 0.], ground_brake: Some(0.25),
        ..measured_pair(foe) };
    let out = Spacing::new().sample(1, true, cfg, c, Some(foe));
    assert!(!out.attack);
    assert_eq!(out.controller.stick, None);
}

#[test]
fn spacing_takes_the_fastest_hit_and_punishes_the_end_of_a_dodge_or_shield_drop() {
    let cfg = Config { fighter_kind: fighter_kinds::KIRBY, ..config() };
    let foe = Opponent { position: [8., 0.], velocity: [0.; 2], ..enemy() };
    let own = GameplayContext { input_delay: 2., ..measured_pair(foe) };
    let sample = |target| Spacing::new().sample(1, true, cfg, own, Some(target));
    assert_eq!(sample(foe).right_stick, [0., -1.]);
    for status in [status::ESCAPE, status::ESCAPE_F, status::ESCAPE_B, status::GUARD_OFF] {
        let target = Opponent { status, vulnerable_in: Some(6.), actionable_in: Some(6.5), ..foe };
        assert_eq!(sample(target).right_stick, [0., -1.], "status {status}");
        assert!(!sample(Opponent { actionable_in: Some(6.), ..target }).attack);
        assert!(!sample(Opponent { actionable_in: None, ..target }).attack);
        assert!(!sample(Opponent { vulnerable_in: Some(7.), ..target }).attack);
    }
}

#[test]
fn spacing_skips_unreachable_punishes_and_tracks_a_crossing_at_activation() {
    let cfg = Config { poke: 1, ..config() };
    for (x, speed) in [(60., 0.), (12., 3.)] {
        let foe = Opponent { position: [x, 0.], velocity: [speed, 0.], status: status::ATTACK_LW3,
            actionable_in: Some(20.), ..enemy() };
        assert_eq!(Spacing::new().sample(1, true, cfg, measured_pair(foe), Some(foe)), Output::default());
    }
    let foe = Opponent { position: [6., 0.], velocity: [-1., 0.], ..enemy() };
    let out = Spacing::new().sample(1, true, config(), measured_pair(foe), Some(foe));
    assert!(out.attack);
    assert_ne!(out.right_stick, [1., 0.]);
}

#[test]
fn spacing_takes_a_short_step_out_then_waits_out_the_swing() {
    let foe = Opponent { position: [8.5, 0.], velocity: [0.; 2], status: status::ATTACK_S4_HOLD,
        actionable_in: None, ..enemy() };
    let sample = |target| {
        let c = GameplayContext { walk_stick_min: Some(0.3), ..measured_pair(target) };
        Spacing::new().sample(1, true, config(), c, Some(target))
    };
    assert_eq!(sample(foe).controller.stick, Some([-0.3, 0.]));
    assert_eq!(sample(Opponent { position: [9.5, 0.], ..foe }), Output::default());
    let retreating = Opponent { status: status::WAIT, velocity: [2., 0.], actionable_in: Some(0.), ..foe };
    assert!(!sample(retreating).attack);
    let c = GameplayContext { can_forward_tilt: false, ..measured_pair(foe) };
    let waiting = Opponent { status: status::WAIT, ..foe };
    assert_eq!(Spacing::new().sample(1, true, Config { poke: 1, ..config() }, c, Some(waiting)), Output::default());
}
