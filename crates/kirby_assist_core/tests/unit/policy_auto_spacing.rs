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

fn with_coverage() -> Spacing {
    Spacing::with_coverage(sample_bounds)
}

#[test]
fn measured_kirby_tilt_is_bound_to_pose_target_and_depth() {
    let cfg = Config { fighter_kind: fighter_kinds::KIRBY, poke: 2, ..Default::default() };
    for facing in [-1., 1.] {
        let target = Opponent { position: [18. * facing, 0.], velocity: [0.; 2], ..enemy() };
        let own = GameplayContext { facing, grab_scale: Some(1.),
            spacing_body: Some((target.id, 0., 0., [1., 5., 1.])), ..context() };
        let hits = |c| Spacing::new().sample(1, true, cfg, c, Some(target)).attack;
        assert!(hits(own));
        assert!(!hits(GameplayContext { spacing_body: None, ..own }));
        assert!(!hits(GameplayContext { grab_scale: Some(1.2), ..own }));
        assert!(!hits(GameplayContext { spacing_body: Some((3, 0., 0., [1., 5., 1.])), ..own }));
        assert!(!hits(GameplayContext { spacing_body: Some((target.id, 0., 20., [1., 5., 1.])), ..own }));
    }
}

fn config() -> Config { Config { fighter_kind: fighter_kinds::LUCINA, ..Default::default() } }
fn context() -> GameplayContext {
    GameplayContext { gameplay: true, status: status::WAIT, situation: situation::GROUND,
        facing: 1., can_tilt: true, can_down_tilt: true, can_control: true,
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
        Some(Opponent { attack_active: None, ..enemy() }),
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
        assert!(!in_retreat_range(config(), c, target));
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
    let cfg = Config { poke: 3, ..config() };
    assert!(!with_coverage().sample(1, true, cfg, GameplayContext { can_up_tilt: Some(false), ..context() }, Some(enemy())).attack);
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
        assert_eq!(retreat_axis(c, target, -1., (0.3, 0.7)), None);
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
    let unknown = Opponent { vulnerable_in: None, ..enemy() };
    assert!(!policy.sample(2, true, forward, context(), Some(unknown)).attack);
    assert!(policy.sample(3, true, forward, context(), Some(enemy())).attack);
}

#[test]
fn reachable_crossups_and_point_blank_targets_beat_even_a_full_retreat() {
    for side in [-1., 1.] {
        let own = GameplayContext { walk_stick: Some(0.7),
            safe_ground: [true; 2], retreat_stick: Some(-side), ..context() };
        for gap in [0., 0.1, 8., 18.] {
            let target = Opponent { position: [side * gap, 0.], velocity: [-side * 2., 0.], ..enemy() };
            let mut runtime = with_coverage();
            runtime.evaluate(1, config(), own, Some(target));
            runtime.steer(-side);
            let out = runtime.output();
            assert!(out.attack && !out.dashing, "gap={gap}, side={side}");
            assert_eq!(out.controller.stick, Some([0.; 2]));
            runtime.acknowledge(1, MAPPED_ATTACK);
            runtime.evaluate(2, config(), own, Some(target));
            assert_eq!(runtime.output().controller.requested, 0);
            assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
        }
    }
}

#[test]
fn spacing_requires_complete_timing_for_first_tilt_variants() {
    for (fighter_kind, poke) in [(fighter_kinds::SNAKE, 1), (fighter_kinds::SIMON, 2),
        (fighter_kinds::RYU, 3), (fighter_kinds::KAZUYA, 3)] {
        let cfg = Config { fighter_kind, poke, ..config() };
        let target = Opponent { position: [4., 0.], velocity: [0.; 2], ..enemy() };
        // Twin Pistons has known active frames but no confirmed total duration.
        let out = with_coverage().sample(1, true, cfg, context(), Some(target));
        assert_eq!(out.attack, fighter_kind != fighter_kinds::KAZUYA, "{fighter_kind}");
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
    assert_eq!(walk_adjustment(config(), c, near), None);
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
    assert!(!in_retreat_range(config(), own, target));
    own.shield_threat = true;
    assert!(in_retreat_range(config(), own, target));
    assert_eq!(adjust_spacing(config(), own, target), None);
    own.safe_ground = [true; 2];
    assert_eq!(adjust_spacing(config(), own, target), Some([-0.4, 0.]));
}

#[test]
fn held_spacing_walks_until_pressure_or_a_vulnerable_target_takes_over() {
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
        assert_eq!(poll(2, c, Some(far), x).controller.stick, Some([x * 0.7, 0.]));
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
    let own = GameplayContext { grab_scale: Some(1.), spacing_body: Some((target.id, 0., 0., [1., 5., 1.])), ..context() };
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
    assert!(!hits(&spacing, GameplayContext { spacing_body: Some((target.id, 0., 10., [1., 5., 1.])), ..own }, cfg));
    assert!(!hits(&spacing, own, Config { poke: 1, ..cfg }));
    spacing.observe(6, 0, kind, &[None; 8]);
    assert!(!hits(&spacing, own, cfg));
}
