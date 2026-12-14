//! Existing regression cases for `ledge_position`. Kept outside the runtime code.
use super::*;
fn context() -> GameplayContext {
    GameplayContext {
        held: true,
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
        position: [50.0, 0.0],
        velocity: [0.0, 0.0],
        ground_brake: Some(0.1),
        walk_stick: None,
        facing: 1.0,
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
        shield_attacker: None,
        hit_confirmed: false,
        safe_ground: [true, true],
    }
}
fn settings() -> AssistSettings {
    AssistSettings {
        enabled: true,
        stand_distance: 10.0,
        ..AssistSettings::default()
    }
}
#[test]
fn invalid_direct_settings_release_navigation_before_duplicate_tick_reuse() {
    for value in [f32::NAN, f32::INFINITY, -1.0, 0.0, 16.0] {
        let mut probes = 0;
        assert!(nearest_ground_ledge([20.0, 0.0], 1.0, |_| {
            probes += 1;
            true
        }, value).is_none());
        assert_eq!(probes, 0);
    }
    for invalid in [
        AssistSettings { stand_distance: f32::NAN, ..settings() },
        AssistSettings { stand_distance: 16.0, ..settings() },
        AssistSettings { move_strength: f32::NAN, ..settings() },
        AssistSettings { move_strength: f32::INFINITY, ..settings() },
        AssistSettings { move_strength: -0.1, ..settings() },
        AssistSettings { move_strength: 1.1, ..settings() },
    ] {
        let mut nav = LedgePosition::default();
        nav.lock(Some(LedgeSpot { edge: [60.0, 0.0], inward: -1.0 }));
        let ctx = GameplayContext { position: [20.0, 0.0], ..context() };
        assert!(nav.sample(1, ctx, settings()).stick.unwrap()[0] > 0.0);
        assert_eq!(nav.sample(1, ctx, invalid), ControllerOutput::default());
        assert_eq!(nav.sample(2, ctx, invalid), ControllerOutput::default());
    }
}

#[test]
fn reliability_same_tick_positioning_refreshes_support_and_destination() {
    let mut nav = LedgePosition::default();
    nav.lock(Some(LedgeSpot { edge: [60.0, 0.0], inward: -1.0 }));
    let ctx = GameplayContext { position: [20.0, 0.0], ..context() };
    assert!(nav.sample(1, ctx, settings()).stick.unwrap()[0] > 0.0);
    assert_eq!(nav.sample(1, GameplayContext { safe_ground: [false; 2], ..ctx }, settings()).stick, Some([0.0; 2]));
    assert_eq!(nav.sample(1, context(), settings()).stick, Some([0.0; 2]));
    assert!(nav.sample(1, context(), AssistSettings { stand_distance: 15.0, ..settings() }).stick.unwrap()[0] < 0.0);
}

#[test]
fn leaving_gameplay_forgets_the_previous_matches_floor() {
    let mut nav = LedgePosition::default();
    nav.lock(Some(LedgeSpot { edge: [60.0, 0.0], inward: -1.0 }));
    nav.sample(1, context(), settings());
    assert_eq!(nav.action_name(), "ready_at_ledge");

    assert_eq!(
        nav.sample(2, GameplayContext { gameplay: false, ..context() }, settings()),
        ControllerOutput::default()
    );
    assert_eq!(nav.spot(), None);
    assert_eq!(nav.action_name(), "seek_ground_ledge");

    nav.lock(Some(LedgeSpot { edge: [-60.0, 0.0], inward: 1.0 }));
    let next_match = GameplayContext { position: [-20.0, 0.0], ..context() };
    assert!(nav.sample(3, next_match, settings()).stick.unwrap()[0] < 0.0);
}

#[test]
fn selects_current_floor_edge_on_both_sides_and_checks_stance_support() {
    for (x, edge) in [(20.0, 60.0), (-20.0, -60.0)] {
        let spot = nearest_ground_ledge(
            [x, 0.0],
            1.0,
            |p| p[1] == 0.0 && (-60.0..=60.0).contains(&p[0]),
            10.0,
        )
        .unwrap();
        assert!((spot.edge[0] - edge).abs() < 0.02);
        assert_eq!(spot.inward, -edge.signum());
    }
    assert!(nearest_ground_ledge([0.0, 0.0], 1.0, |_| true, 10.0).is_none());
    assert!(
        nearest_ground_ledge([0.0, 0.0], 1.0, |p| (-2.0..=2.0).contains(&p[0]), 10.0).is_none()
    );
}
#[test]
fn air_has_no_inputs_and_ground_approach_starts_on_landing() {
    let mut nav = LedgePosition::default();
    let air = GameplayContext {
        status: crate::fighters::native_states::status::FALL,
        situation: crate::fighters::native_states::situation::AIR,
        ..context()
    };
    assert_eq!(nav.sample(0, air, settings()), ControllerOutput::default());
    nav.lock(Some(LedgeSpot {
        edge: [60.0, 0.0],
        inward: -1.0,
    }));
    let ground = GameplayContext {
        position: [20.0, 0.0],
        ..context()
    };
    let out = nav.sample(1, ground, settings());
    assert!(out.stick.unwrap()[0] > 0.0);
    assert_eq!(out.requested, 0);
    assert_eq!(nav.sample(1, air, settings()), ControllerOutput::default());
    assert_eq!(nav.spot(), None);
}
#[test]
fn waits_facing_the_edge_and_never_jumps_over_unsupported_ground() {
    let mut nav = LedgePosition::default();
    nav.lock(Some(LedgeSpot {
        edge: [60.0, 0.0],
        inward: -1.0,
    }));
    assert_eq!(nav.sample(0, context(), settings()).stick, Some([0.0, 0.0]));
    assert_eq!(nav.action_name(), "ready_at_ledge");
    let displaced = GameplayContext {
        position: [30.0, 0.0],
        safe_ground: [false, false],
        ..context()
    };
    let out = nav.sample(1, displaced, settings());
    assert_eq!(out.requested, 0);
    assert_eq!(out.stick, Some([0.0, 0.0]));
}
#[test]
fn same_tick_damage_and_toggle_off_release_navigation_and_invalid_spots_are_rejected() {
    let mut nav = LedgePosition::default();
    nav.lock(Some(LedgeSpot {
        edge: [f32::NAN, 0.0],
        inward: 1.0,
    }));
    assert_eq!(nav.spot(), None);
    nav.lock(Some(LedgeSpot {
        edge: [60.0, 0.0],
        inward: -1.0,
    }));
    let ctx = GameplayContext {
        position: [20.0, 0.0],
        ..context()
    };
    assert!(nav.sample(0, ctx, settings()).stick.unwrap()[0] > 0.0);
    assert_eq!(
        nav.sample(
            0,
            GameplayContext {
                can_act: false,
                ..ctx
            },
            settings()
        ),
        ControllerOutput::default()
    );
    assert_eq!(
        nav.sample(0, GameplayContext { held: false, ..ctx }, settings()),
        ControllerOutput::default()
    );
}
