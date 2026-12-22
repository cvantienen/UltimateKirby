//! Existing regression cases for `ledge_trump`. Kept outside the runtime code.
use super::*;

#[test]
fn retired_global_setting_is_rejected() {
    use crate::live_input::LiveConfig;
    assert!(LiveConfig::parse("auto_ledge_trump = false").is_err());
    assert!(LiveConfig::parse("auto_ledge_trump = true").is_err());
}

fn context() -> GameplayContext {
    GameplayContext {
        held: false,
        gameplay: true,
        manual_input_epoch: 0,
        can_act: true,
        can_control: true,
        stopped: false,
        status: crate::fighters::native_states::status::WAIT,
        situation: crate::fighters::native_states::situation::GROUND,
        motion_frame: 0.0,
        motion_kind: 1,
        motion_rate: 1.0,
        position: [8.0, 0.0],
        velocity: [0.0, 0.0],
        ground_brake: Some(0.1),
        walk_stick: None,
        grab_scale: None,
        spacing_reach: None,
        facing: -1.0,
        previous_status: crate::fighters::native_states::status::WAIT,
        can_grab: true,
        can_tilt: true,
        can_forward_tilt: None,
        can_up_tilt: None,
        can_down_tilt: true,
        can_down_special: true,
        can_dash_attack: true,
        input_delay: 0.0,
        sequence_input_delay: 0.0,
        can_down_smash: true,
        can_jump: true,
        can_air_attack: true,
        air_physics: None,
        short_hop_speed: None,
        full_hop_speed: None,
        shield_stun_frames: None,
        shield_threat: false,
        shield_hit: false,
        shield_proximity: false,
        retreat_stick: None,
        shield_attacker: None,
        reaction_remaining: None,
        hit_confirmed: false,
        safe_ground: [true, true],
    }
}

fn edge() -> [f32; 2] {
    [0.0, 0.0]
}

#[test]
fn trump_releases_down_on_fall_wrap_and_aborts_without_a_live_clock() {
    for (motion, frame) in [(2, 0.), (3, 8.)] {
        let mut trump = LedgeTrump::default();
        trump.sample(true, 0, true, context(), Some(edge()));
        let fall = GameplayContext {
            situation: situation::AIR, status: FALL, motion_kind: 2, motion_frame: 8.,
            position: [-1., -0.1], can_act: false, ..context()
        };
        assert_eq!(trump.sample(true, 1, false, fall, None).stick, Some([1., -1.]));
        let next = GameplayContext { motion_kind: motion, motion_frame: frame, ..fall };
        assert_eq!(trump.sample(true, 2, false, next, None).stick, Some([1., 0.]));
        let invalid = GameplayContext { motion_rate: 0., ..next };
        assert_eq!(trump.sample(true, 3, false, invalid, None), ControllerOutput::NONE);
        assert!(!trump.active());
    }
}

#[test]
fn changed_geometry_on_duplicate_native_frames_cannot_spend_trump_timeout() {
    let mut tool = LedgeTrump::default();
    tool.sample(true, 0, true, context(), Some(edge()));
    for tick in 1..150 {
        let out = tool.sample(
            true,
            tick,
            false,
            GameplayContext {
                velocity: [tick as f32 * 0.001, 0.0],
                ..context()
            },
            None,
        );
        assert_ne!(out.owned, 0);
    }
    let down = tool.sample(
        true,
        150,
        false,
        GameplayContext {
            situation: crate::fighters::native_states::situation::AIR,
            status: FALL,
            can_act: false,
            position: [-1.0, -0.1],
            ..context()
        },
        None,
    );
    assert_eq!(down.stick, Some([1.0, -1.0]));
}

#[test]
fn tap_runs_both_ledges_and_releases_at_catch_without_a_followup() {
    for side in [-1.0, 1.0] {
        let mut state = LedgeTrump::default();
        let ground = GameplayContext {
            position: [side * 8.0, 0.0],
            ..context()
        };
        let start = state.sample(true, 0, true, ground, Some(edge()));
        assert_eq!(start.stick, Some([-side * 0.55, 0.0]));
        assert_eq!(start.requested, 0);
        let falling = GameplayContext {
            situation: crate::fighters::native_states::situation::AIR,
            status: crate::fighters::native_states::status::FALL,
            can_act: false,
            position: [-side, -0.1],
            ..ground
        };
        let down = state.sample(true, 1, false, falling, None);
        assert_eq!(down.stick, Some([side, -1.0]));
        // Extra mapper polls must not skip the Down input before a native frame.
        assert_eq!(state.sample(true, 2, false, falling, None), down);
        let inward = state.sample(
            true,
            3,
            false,
            GameplayContext {
                motion_frame: 1.0,
                ..falling
            },
            None,
        );
        assert_eq!(inward.stick, Some([side, 0.0]));
        let catch = GameplayContext {
            status: CLIFF_CATCH_MOVE,
            ..falling
        };
        assert_eq!(
            state.sample(true, 4, false, catch, None),
            ControllerOutput::default()
        );
        assert_eq!(
            state.sample(true, 5, false, catch, None),
            ControllerOutput::default()
        );
    }
}

#[test]
fn priority_takeover_consumes_held_trigger_until_a_new_press() {
    for started in [false, true] {
        let mut state = LedgeTrump::default();
        if started {
            assert!(state.sample(true, 0, true, context(), Some(edge())).owned != 0);
        }
        assert_eq!(state.sample(false, 1, true, context(), None), ControllerOutput::default());
        assert!(!state.active());
        assert!(!state.needs_edge(true));
        assert_eq!(state.sample(true, 1, true, context(), Some(edge())), ControllerOutput::default());
        assert_eq!(state.sample(true, 2, true, context(), Some(edge())), ControllerOutput::default());
        state.sample(true, 3, false, context(), None);
        assert!(state.needs_edge(true));
        assert!(state.sample(true, 4, true, context(), Some(edge())).owned != 0);
    }
}

#[test]
fn holding_down_cannot_relaunch_after_catch() {
    let mut state = LedgeTrump::default();
    state.sample(true, 0, true, context(), Some(edge()));
    state.sample(
        true,
        1,
        true,
        GameplayContext {
            status: CLIFF_WAIT,
            ..context()
        },
        None,
    );
    assert_eq!(
        state.sample(true, 2, true, context(), Some(edge())),
        ControllerOutput::default()
    );
    state.sample(true, 3, false, context(), Some(edge()));
    assert!(state
        .sample(true, 4, true, context(), Some(edge()))
        .stick
        .is_some());
}

#[test]
fn requires_detected_edge_and_grounded_actionability_but_no_opponent() {
    for target in [
        None,
        Some([f32::NAN, 0.0]),
        Some([120.0, 0.0]),
        Some([0.0, 10.0]),
    ] {
        assert_eq!(
            LedgeTrump::default().sample(true, 0, true, context(), target),
            ControllerOutput::default()
        );
    }
    assert_eq!(
        LedgeTrump::default().sample(false, 0, true, context(), Some(edge())),
        ControllerOutput::default()
    );
    assert_eq!(
        LedgeTrump::default().sample(
            true,
            0,
            true,
            GameplayContext {
                can_act: false,
                ..context()
            },
            Some(edge())
        ),
        ControllerOutput::default()
    );
}

#[test]
fn damage_and_excessive_drop_cancel_control() {
    for interrupted in [
        GameplayContext {
            can_act: false,
            status: crate::fighters::native_states::status::DAMAGE_FLY_METEOR,
            situation: crate::fighters::native_states::situation::AIR,
            ..context()
        },
        GameplayContext {
            can_act: false,
            status: crate::fighters::native_states::status::FALL,
            situation: crate::fighters::native_states::situation::AIR,
            position: [0.0, -17.0],
            ..context()
        },
    ] {
        let mut state = LedgeTrump::default();
        state.sample(true, 0, true, context(), Some(edge()));
        assert_eq!(
            state.sample(true, 1, false, interrupted, None),
            ControllerOutput::default()
        );
    }
}

#[test]
fn grounded_attempt_times_out_instead_of_running_forever() {
    let mut state = LedgeTrump::default();
    for tick in 0..=120 {
        state.sample(
            true,
            tick,
            tick == 0,
            GameplayContext {
                motion_frame: tick as f32,
                ..context()
            },
            Some(edge()),
        );
    }
    assert_eq!(state.output, ControllerOutput::default());
}

#[test]
fn detects_nearest_empty_edge_and_uses_facing_only_for_equal_distances() {
    let floor = |p: [f32; 2]| (-60.0..=60.0).contains(&p[0]);
    for (x, facing, expected) in [
        (50.0, -1.0, 60.0),
        (-50.0, 1.0, -60.0),
        (0.0, 1.0, 60.0),
        (0.0, -1.0, -60.0),
    ] {
        let edge = nearest_floor_edge([x, 0.0], facing, floor).unwrap();
        assert!((edge[0] - expected).abs() < 0.02);
        assert_eq!(edge[1], 0.0);
    }
    assert_eq!(nearest_floor_edge([0.0, 0.0], 1.0, |_| true), None);
    assert_eq!(nearest_floor_edge([0.0, 0.0], 1.0, |_| false), None);
    assert_eq!(nearest_floor_edge([f32::NAN, 0.0], 1.0, floor), None);
}

#[test]
fn near_edge_search_does_not_probe_farther_than_a_better_edge_can_exist() {
    let mut probes = 0;
    let edge = floor_edge_with_limit([0.0; 2], -1.0, 400, |p| {
        probes += 1;
        (-4.75..=300.0).contains(&p[0])
    })
    .unwrap();
    assert!((edge[0] + 4.75).abs() < 0.02);
    assert!(probes <= 20, "near-edge scan used {probes} probes");
    // A closer edge in the final fractional unit must still beat the first
    // candidate; merely rounding the candidate distance would miss this.
    let edge =
        floor_edge_with_limit([0.0; 2], -1.0, 400, |p| (-4.75..=4.25).contains(&p[0])).unwrap();
    assert!((edge[0] - 4.25).abs() < 0.02);
    // Unit-width gaps remain detectable; the optimization does not increase
    // sample spacing or assume the whole stage floor is contiguous.
    let edge = floor_edge_with_limit([0.0; 2], -1.0, 400, |p| {
        (-30.0..=30.0).contains(&p[0]) && !(3.0..=4.0).contains(&p[0])
    })
    .unwrap();
    assert!((edge[0] - 3.0).abs() < 0.02);
}

#[test]
fn empty_edge_approach_continues_without_a_target_or_repeated_edge_query() {
    let mut state = LedgeTrump::default();
    let ctx = context();
    let edge = nearest_floor_edge(ctx.position, ctx.facing, |p| (-60.0..=60.0).contains(&p[0]));
    assert!(state.needs_edge(true));
    assert_eq!(
        state.sample(true, 0, true, ctx, edge).stick,
        Some([1.0, 0.0])
    );
    assert!(!state.needs_edge(true));
    assert_eq!(
        state.sample(true, 1, false, ctx, None).stick,
        Some([1.0, 0.0])
    );
    assert_eq!(state.action_name(), "run_to_edge");
}

#[test]
fn hitstop_preserves_a_run_but_same_tick_damage_cancels_cached_movement() {
    let mut state = LedgeTrump::default();
    let ctx = context();
    assert_ne!(state.sample(true, 0, true, ctx, Some(edge())).owned, 0);
    let stopped = GameplayContext {
        stopped: true,
        can_act: false,
        ..ctx
    };
    assert_eq!(state.sample(true, 1, false, stopped, None).owned, 0);
    assert_ne!(state.sample(true, 2, false, ctx, None).owned, 0);
    let damage = GameplayContext {
        status: crate::fighters::native_states::status::DAMAGE_FLY,
        can_act: false,
        ..ctx
    };
    assert_eq!(state.sample(true, 2, false, damage, None).owned, 0);
    assert_eq!(state.sample(true, 3, false, ctx, None).owned, 0);
}

#[test]
fn nearby_edge_behind_fighter_is_found_before_scanning_a_long_floor() {
    let mut probes = 0;
    let edge = nearest_floor_edge([0.; 2], 1., |p| {
        probes += 1;
        p[0] >= -3.25
    }).unwrap();
    assert!((edge[0] + 3.25).abs() < 0.02);
    assert!(probes <= 16);
}

#[test]
fn new_grounded_trump_hold_during_hitstop_uses_first_live_edge_probe() {
    let mut trump = LedgeTrump::default();
    let stopped = GameplayContext { stopped: true, can_act: false, ..context() };
    for tick in 0..3 {
        assert_eq!(trump.sample(true, tick, true, stopped, None).owned, 0);
    }
    assert!(trump.needs_edge(true));
    assert_ne!(trump.sample(true, 3, true, context(), Some(edge())).owned, 0);
    assert!(!trump.needs_edge(true));
}
