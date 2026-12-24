use super::*;

fn active_remaining(kind: i32, motion: u64, frame: f32, rate: f32) -> Option<f32> {
    observed_active_window(kind, motion, frame, rate)
        .filter(|window| !window.earlier_than_catalog)
        .map(|window| window.remaining)
}

fn predict_startup(
    body: Config,
    position: [f32; 3],
    velocity: [f32; 2],
    motion: u64,
    status: i32,
    frame: f32,
) -> Option<Threat> {
    predicted_attack_with_air(
        body, [0.; 3], [0.; 2], position, velocity, 5, 7, motion, status, frame, 1., [None; 2],
    )
}

fn config() -> Config {
    Config {
        startup: 5.0,
        input_delay: 0.0,
        margin: 2.0,
        half_width: 5.0,
        height: 16.0,
        half_depth: 5.0,
    }
}

#[test]
fn live_contact_requires_geometry_and_known_lifetime_for_prediction() {
    let hit = crate::assistance::autopilot_guard::Hitbox {
        start: [0., 8., 0.],
        end: [0., 8., 0.],
        radius: 1.,
        velocity: [0.; 2],
    };
    let contact = |hitbox, remaining| {
        incoming_contact_with_air(config(), [0.; 3], [0.; 2], hitbox, remaining, [None; 2])
    };
    for status in [
        crate::fighters::native_states::status::ATTACK_S3,
        crate::fighters::native_states::status::ATTACK_AIR,
    ] {
        assert!(melee_status(status));
        assert_eq!(contact(hit, contact_horizon(None, false)), Some(0.));
    }
    let passing = crate::assistance::autopilot_guard::Hitbox {
        start: [0., 25., 0.],
        end: [0., 25., 0.],
        velocity: [3., 0.],
        ..hit
    };
    assert_eq!(contact(passing, contact_horizon(Some(7.), false)), None);
    let approaching = crate::assistance::autopilot_guard::Hitbox {
        start: [10., 8., 0.],
        end: [10., 8., 0.],
        velocity: [-1., 0.],
        ..hit
    };
    assert_eq!(contact(approaching, contact_horizon(None, false)), None);
    assert_eq!(contact(approaching, contact_horizon(Some(7.), false)), Some(4.));
    assert_eq!(contact(approaching, contact_horizon(Some(7.), true)), None);
    assert_eq!(contact(approaching, forecast_horizon(config(), None)), Some(4.));
    assert_eq!(contact(approaching, forecast_horizon(config(), Some(3.))), None);
}

#[test]
fn falling_forecast_finds_contact_that_constant_velocity_misses() {
    let hit = crate::assistance::autopilot_guard::Hitbox {
        start: [0.0, 8.0, 0.0],
        end: [0.0, 8.0, 0.0],
        radius: 1.0,
        velocity: [0.0; 2],
    };
    let air = crate::shared::observations::gameplay::AirPhysics::new(1.0, 5.0);
    assert_eq!(incoming_contact_with_air(config(), [0.0, 20.0, 0.0], [0.0; 2], hit, 7.0, [None; 2]), None);
    let contact =
        incoming_contact_with_air(config(), [0.0, 20.0, 0.0], [0.0; 2], hit, 7.0, [air, None]).unwrap();
    assert!((4.6..4.8).contains(&contact));
    assert_eq!(incoming_contact_with_air(config(), [0.0, 20.0, 0.0], [0.0; 2], hit, 4.0, [air, None]), None);
    assert_eq!(incoming_contact_with_air(config(), [0.0, 20.0, 20.0], [0.0; 2], hit, 7.0, [air, None]), None);
    assert_eq!(
        incoming_contact_with_air(config(), [0.0, 20.0, 0.0], [3.0, 0.0], hit, 7.0, [air, None]),
        None
    );
}

#[test]
fn fast_fall_sweeps_between_samples_without_reducing_observed_speed() {
    let hit = crate::assistance::autopilot_guard::Hitbox {
        start: [0.0; 3],
        end: [0.0; 3],
        radius: 0.1,
        velocity: [0.0; 2],
    };
    let body = Config { height: 0.1, ..config() };
    let air = crate::shared::observations::gameplay::AirPhysics::new(0.1, 2.0);
    let contact =
        incoming_contact_with_air(body, [0.0, 3.0, 0.0], [0.0, -8.0], hit, 1.0, [air, None]).unwrap();
    assert!((contact - 2.9 / 8.0).abs() < 0.001);
    // The body crosses this tiny hitbox entirely inside one half-frame.
    assert!(contact < 0.5);
}

#[test]
fn relative_running_and_drift_forecasts_reject_retreat_and_invalid_physics() {
    let hit = crate::assistance::autopilot_guard::Hitbox {
        start: [20.0, 8.0, 0.0],
        end: [20.0, 8.0, 0.0],
        radius: 1.0,
        velocity: [0.0; 2],
    };
    assert_eq!(incoming_contact_with_air(config(), [0.0; 3], [0.0; 2], hit, 7.0, [None; 2]), None);
    assert_eq!(incoming_contact_with_air(config(), [0.0; 3], [2.0, 0.0], hit, 7.0, [None; 2]), Some(7.0));
    assert_eq!(incoming_contact_with_air(config(), [0.0; 3], [-2.0, 0.0], hit, 7.0, [None; 2]), None);
    let invalid =
        crate::shared::observations::gameplay::AirPhysics { gravity: f32::NAN, terminal_speed: 2.0 };
    assert_eq!(incoming_contact_with_air(config(), [0.; 3], [2., 0.], hit, 7., [Some(invalid), None],), None);
}

#[test]
fn overlapping_roots_without_live_geometry_do_not_predict_a_counter() {
    let motion = crate::shared::timing::motion_hash("attack_air_f");
    assert!(predict_startup(config(), [0.; 3], [0.; 2], motion,
        crate::fighters::native_states::status::ATTACK_AIR, 12.).is_none());
    assert!(!attacker_relevant(config(), [0.; 3], [0.; 2], [0.; 3], [0.; 2], false));
}

#[test]
fn recovery_attacks_are_melee_but_passive_recovery_is_not() {
    use crate::fighters::native_states::status;
    for state in [status::DOWN_STAND_ATTACK, status::CLIFF_ATTACK] {
        assert!(melee_status(state), "attack status {state}");
    }
    for state in [
        status::GUARD,
        status::GUARD_OFF,
        status::DOWN_WAIT,
        status::DOWN_STAND,
        status::DOWN_STAND_FB,
        status::PASSIVE,
        status::PASSIVE_FB,
        status::PASSIVE_WALL,
        status::PASSIVE_WALL_JUMP,
    ] {
        assert!(!melee_status(state), "nonattack status {state}");
        assert!(predict_startup(
            config(),
            [0.0; 3],
            [0.0; 2],
            crate::shared::timing::motion_hash("attack_air_f"),
            state,
            12.0,
        )
        .is_none());
    }
}

#[test]
fn prediction_rejects_unknown_and_missed_attacks() {
    let motion = crate::shared::timing::motion_hash("attack_air_f");
    let predict = |position, velocity, motion| {
        predict_startup(
            config(),
            position,
            velocity,
            motion,
            crate::fighters::native_states::status::ATTACK_AIR,
            12.0,
        )
    };
    assert!(predict([40.0, 0.0, 0.0], [0.0; 2], motion).is_none());
    assert!(predict([12.0, 0.0, 0.0], [12.0, 0.0], motion).is_none());
    assert!(predict([12.0, 0.0, 0.0], [0.0; 2], 0).is_none());
    assert!(predict([40.0, 0.0, 0.0], [-5.0, 0.0], motion).is_none());
    assert!(predict_startup(
        config(),
        [8.0, 0.0, 0.0],
        [0.0; 2],
        motion,
        crate::fighters::native_states::status::ATTACK_AIR,
        19.0,
    )
    .is_none());
}

#[test]
fn startup_root_estimate_rejects_missed_ground_attack() {
    let motion = crate::shared::timing::motion_hash("attack_air_f");
    let predict = |x, vx| {
        predict_startup(
            config(),
            [x, 0.0, 0.0],
            [vx, 0.0],
            motion,
            crate::fighters::native_states::status::ATTACK_AIR,
            12.0,
        )
    };
    assert!(predict(12.0, 0.0).is_none());
    assert!(predict(40.0, -5.0).is_none());
    assert!(predict(22.0, 0.0).is_none());
}

#[test]
fn active_disjoint_is_not_discarded_by_attacker_root_screen() {
    let origin = [0.0; 3];
    let far_root = [45.0, 0.0, 0.0];
    assert!(!attacker_relevant(config(), origin, [0.0; 2], far_root, [0.0; 2], false));
    assert!(attacker_relevant(config(), origin, [0.0; 2], far_root, [0.0; 2], true));
    assert!(active_melee_threat(
        config(),
        origin,
        [0.0; 2],
        crate::assistance::autopilot_guard::Hitbox {
            start: [19.0, 8.0, 0.0],
            end: [19.0, 8.0, 0.0],
            radius: 2.0,
            velocity: [-2.0, 0.0],
        }
    ));
}

#[test]
fn active_melee_requires_hitbox_to_reach_grounded_counter() {
    let reaches = |start, velocity, own_velocity| {
        let hitbox = crate::assistance::autopilot_guard::Hitbox {
            start,
            end: start,
            radius: 2.0,
            velocity,
        };
        active_melee_threat(config(), [0.; 3], own_velocity, hitbox)
    };
    for (position, vx) in [
        ([6., 8., 0.], 0.),
        ([6., 25., 0.], 0.),
        ([6., 25., 0.], -1.),
        ([20., 8., 0.], -1.),
        ([10., 8., 0.], -1.),
        // Crosses the fighter before startup, then leaves.
        ([6., 8., 0.], 3.),
        ([40., 8., 0.], -3.),
    ] {
        assert!(!reaches(position, [vx, 0.], [0.; 2]), "{position:?} at {vx}");
    }
    assert!(reaches([25., 8., 0.], [-3., 0.], [0.; 2]));
    assert!(!reaches([25., 8., 0.], [-3., 0.], [-3., 0.]));
}

fn threat(id: u32) -> Threat {
    Threat {
        id,
        motion: 9,
        status: crate::fighters::native_states::status::ATTACK,
        frame: 3.,
        in_frames: 6.,
    }
}

#[test]
fn counter_limits_projection_when_native_attack_starts_before_catalog() {
    use crate::fighters::fighter_kinds::GANONDORF;
    use crate::shared::timing::motion_hash;

    let config = Config {
        startup: 6.,
        ..config()
    };
    let motion = motion_hash("attack_lw3");
    assert_eq!(active_remaining(GANONDORF, motion, 9., 1.), None);
    assert_eq!(active_remaining(GANONDORF, motion, 10., 1.), Some(3.));
    assert_eq!(
        observed_melee_horizon(config, GANONDORF, motion, 9., 1., false),
        0.0
    );
    assert_eq!(
        observed_melee_horizon(config, GANONDORF, motion, 12., 1., false),
        1.0
    );
    assert_eq!(
        observed_melee_horizon(config, GANONDORF, motion, 9., 1., true),
        config.horizon()
    );
}

#[test]
fn active_window_lifetime_is_rate_scaled_and_never_extends_past_deactivation() {
    let kind = crate::fighters::fighter_kinds::MARIO;
    let motion = crate::shared::timing::motion_hash("attack_air_n");
    let data = crate::fighters::fighter_data::fighter(kind)
        .unwrap()
        .move_for_motion(motion)
        .unwrap();
    let window = data.active.last().unwrap();
    let end = f32::from(window.last);
    assert_eq!(active_remaining(kind, motion, end - 1., 2.), Some(1.0));
    assert_eq!(active_remaining(kind, motion, end, 1.), Some(1.0));
    assert_eq!(active_remaining(kind, motion, end + 0.5, 1.), Some(0.5));
    assert_eq!(active_remaining(kind, motion, end + 1., 1.), None);
    assert_eq!(active_remaining(kind, motion, end, 0.), None);
    assert_eq!(active_remaining(kind, motion, f32::NAN, 1.), None);
}

#[test]
fn contact_lifetime_delay_and_relative_motion_are_not_double_counted() {
    let hit = crate::assistance::autopilot_guard::Hitbox {
        start: [19., 8., 0.],
        end: [19., 8., 0.],
        radius: 2.,
        velocity: [-2., 0.],
    };
    let contact = incoming_contact_with_air(config(), [0.; 3], [0.; 2], hit, 7., [None; 2]).unwrap();
    assert!((contact - 6.).abs() < 0.0001);
    assert!(incoming_contact_with_air(config(), [0.; 3], [0.; 2], hit, 5., [None; 2]).is_none());
    assert!(incoming_contact_with_air(config(), [0.; 3], [-2., 0.], hit, 7., [None; 2]).is_none());
    let mut delayed = config();
    delayed.input_delay = 2.;
    assert!(!active_melee_threat(delayed, [0.; 3], [0.; 2], hit));
    delayed.input_delay = f32::NAN;
    assert!(incoming_contact_with_air(delayed, [0.; 3], [0.; 2], hit, 7., [None; 2]).is_none());
}

#[test]
fn invalid_earlier_contact_does_not_erase_incoming_attack() {
    let best = Some(threat(7));
    for candidate in [
        Threat { motion: 0, in_frames: 0.0, ..threat(8) },
        Threat { frame: f32::NAN, in_frames: 0.0, ..threat(8) },
        Threat { in_frames: f32::NAN, ..threat(8) },
        Threat { in_frames: 8.0, ..threat(8) },
    ] {
        assert_eq!(prefer_incoming(config(), best, candidate), best);
    }
    let immediate = Threat { in_frames: 0.0, ..threat(8) };
    assert_eq!(prefer_incoming(config(), best, immediate), Some(immediate));
}

#[test]
fn active_attacker_relevance_still_requires_valid_counter_geometry() {
    let invalid = Config { half_width: f32::NAN, ..config() };
    assert!(!attacker_relevant(invalid, [0.; 3], [0.; 2], [0.; 3], [0.; 2], true));
    assert!(attacker_relevant(config(), [0.; 3], [0.; 2], [100.; 3], [0.; 2], true));
}
