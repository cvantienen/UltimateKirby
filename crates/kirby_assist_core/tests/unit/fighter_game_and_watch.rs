use super::*;
use crate::shared::native_input::MAPPER_B;

fn context(status: i32, frame: f32) -> Context {
    Context {
        kind: GAMEWATCH,
        situation: crate::fighters::native_states::situation::GROUND,
        facing: 1.0,
        can_special: status == crate::fighters::native_states::status::WAIT,
        gauge: 0.0,
        stopped: false,
        animation: AnimationSample {
            object: 1,
            status,
            kind: if status == crate::fighters::native_states::status::WAIT {
                1
            } else {
                2
            },
            frame,
            auxiliary: 0.0,
        },
    }
}

fn config() -> Config {
    Config {
        startup: 6.0,
        margin: 4.0,
        input_delay: 0,
        half_width: 5.0,
        height: 16.0,
        half_depth: 5.0,
    }
}

#[test]
fn projectile_requests_down_special_and_keeps_receipt_when_it_disappears() {
    let mut reflector = Reflector::new();
    let threat = Threat {
        id: 0x10000005,
        generation: 1,
        in_frames: 8.0,
        direction: 1.0,
    };
    let initial = reflector.sample(
        true,
        Some(config()),
        context(crate::fighters::native_states::status::WAIT, 1.0),
        Some(threat),
    );
    assert_eq!(initial.requested & MAPPER_B, MAPPER_B);
    assert_eq!(initial.stick, Some([0.0, -1.0]));
    reflector.mapped(1);
    assert!(reflector.awaiting_receipt());
    let pending = reflector.sample(
        true,
        Some(config()),
        context(crate::fighters::native_states::status::WAIT, 2.0),
        None,
    );
    assert_eq!(pending.requested, 0);
    assert!(reflector.awaiting_receipt());
    reflector.sample(
        true,
        Some(config()),
        context(crate::fighters::native_states::status::SPECIAL_LW, 1.0),
        None,
    );
    assert!(!reflector.active());
}

#[test]
fn hitstop_pauses_a_mapped_reflection_but_capture_cancels_it() {
    use crate::fighters::native_states::status;
    let mut reflector = Reflector::new();
    let threat = Threat { id: 5, generation: 1, in_frames: 4., direction: 1. };
    let mut own = context(status::WAIT, 1.);
    assert_eq!(reflector.sample(true, Some(config()), own, Some(threat)).requested, MAPPER_B);
    reflector.mapped(1);
    own.stopped = true;
    assert_eq!(reflector.sample(true, Some(config()), own, None), ControllerOutput::NONE);
    assert!(reflector.awaiting_receipt());
    own.animation.status = status::CAPTURE_WAIT;
    assert_eq!(reflector.sample(true, Some(config()), own, None), ControllerOutput::NONE);
    assert!(!reflector.active());
}

#[test]
fn movement_requests_oil_panic_when_transition_term_lags() {
    let threat = Threat {
        id: 0x10000005,
        generation: 1,
        in_frames: 8.0,
        direction: 1.0,
    };
    for status in [
        crate::fighters::native_states::status::WALK,
        crate::fighters::native_states::status::RUN,
        crate::fighters::native_states::status::TURN_RUN_BRAKE,
        crate::fighters::native_states::status::JUMP_SQUAT,
        crate::fighters::native_states::status::SQUAT_WAIT,
    ] {
        let mut reflector = Reflector::new();
        let mut moving = context(status, 2.0);
        moving.can_special =
            crate::fighters::native_states::moving_down_special_input(status, moving.situation);
        let output = reflector.sample(true, Some(config()), moving, Some(threat));
        assert_eq!(output.requested & MAPPER_B, MAPPER_B, "status {status}");
        assert_eq!(output.stick, Some([0.0, -1.0]));
        reflector.mapped(1);
        assert!(reflector.awaiting_receipt());
        reflector.sample(
            true,
            Some(config()),
            context(crate::fighters::native_states::status::SPECIAL_LW, 1.0),
            None,
        );
        assert!(!reflector.active());
    }
}

#[test]
fn air_jump_and_fall_request_oil_panic_but_guard_does_not() {
    let threat = Threat {
        id: 7,
        generation: 1,
        in_frames: 8.0,
        direction: 1.0,
    };
    for status in [
        crate::fighters::native_states::status::JUMP,
        crate::fighters::native_states::status::JUMP_AERIAL,
        crate::fighters::native_states::status::FALL,
        crate::fighters::native_states::status::FALL_AERIAL,
    ] {
        let mut airborne = context(status, 2.0);
        airborne.situation = crate::fighters::native_states::situation::AIR;
        airborne.can_special = true;
        let output = Reflector::new().sample(true, Some(config()), airborne, Some(threat));
        assert_eq!(output.requested & MAPPER_B, MAPPER_B, "status {status}");
    }
    assert!(movable(
        crate::fighters::native_states::status::GUARD_OFF,
        crate::fighters::native_states::situation::GROUND
    ));
    assert!(!movable(
        crate::fighters::native_states::status::GUARD,
        crate::fighters::native_states::situation::GROUND
    ));
}

#[test]
fn final_hitstun_recovery_requests_only_fresh_facing_oil_panic() {
    use crate::fighters::native_states::situation::AIR;
    use crate::fighters::native_states::status;
    let shot = Threat {
        id: 7,
        generation: 1,
        in_frames: 4.0,
        direction: 1.0,
    };
    let mut recovery = context(status::DAMAGE_FLY, 1.0);
    recovery.situation = AIR;
    for (remaining, expected) in [(10.0, false), (9.0, true), (0.0, true), (f32::NAN, false)] {
        recovery.can_special =
            crate::fighters::native_states::airborne_damage_input(status::DAMAGE_FLY, AIR, Some(remaining));
        let output = Reflector::new().sample(true, Some(config()), recovery, Some(shot));
        assert_eq!(output.requested == MAPPER_B, expected);
    }
    recovery.can_special = true;
    let mut reflector = Reflector::new();
    assert_eq!(
        reflector
            .sample(true, Some(config()), context(status::WAIT, 1.0), Some(shot))
            .requested,
        MAPPER_B
    );
    reflector.mapped(0);
    assert_eq!(
        reflector
            .sample(true, Some(config()), recovery, Some(shot))
            .requested,
        MAPPER_B
    );
    assert!(!reflector.awaiting_receipt(), "recovery must discard the pre-hit receipt");
    reflector.cancel();
    let fresh = Threat {
        generation: 2,
        ..shot
    };
    assert_eq!(
        reflector
            .sample(true, Some(config()), recovery, Some(fresh))
            .requested,
        MAPPER_B
    );
    reflector.mapped(1);
    assert_eq!(
        reflector
            .sample(true, Some(config()), recovery, None)
            .requested,
        0
    );
    assert!(reflector.awaiting_receipt());
    let mut confirm = context(status::SPECIAL_LW, 1.0);
    confirm.situation = AIR;
    reflector.sample(true, Some(config()), confirm, None);
    assert!(!reflector.active());
    for mut blocked in [
        Context {
            facing: -1.0,
            ..recovery
        },
        Context {
            stopped: true,
            ..recovery
        },
        Context {
            animation: AnimationSample {
                status: status::CAPTURE_WAIT,
                ..recovery.animation
            },
            ..recovery
        },
    ] {
        blocked.can_special = true;
        assert_eq!(
            Reflector::new()
                .sample(true, Some(config()), blocked, Some(fresh))
                .requested,
            0
        );
    }
}

#[test]
fn approaching_projectile_geometry_requests_oil_panic() {
    let projectile = Hitbox {
        start: [28.0, 8.0, 0.0],
        end: [28.0, 8.0, 0.0],
        radius: 2.0,
        velocity: [-3.0, 0.0],
    };
    let threat = predict(
        config(),
        [0.0; 3],
        [0.0; 2],
        1.0,
        0x10000005,
        projectile,
        true,
        false,
    )
    .unwrap();
    assert!((config().startup..=config().startup + config().margin).contains(&threat.in_frames));
    let output = Reflector::new().sample(
        true,
        Some(config()),
        context(crate::fighters::native_states::status::WAIT, 1.0),
        Some(threat),
    );
    assert_eq!(output.requested & MAPPER_B, MAPPER_B);
}

#[test]
fn full_bucket_blocks_input_but_late_projectile_requests_immediately() {
    let threat = Threat {
        id: 0x10000005,
        generation: 1,
        in_frames: 2.0,
        direction: 1.0,
    };
    let mut reflector = Reflector::new();
    assert_eq!(
        reflector
            .sample(
                true,
                Some(config()),
                context(crate::fighters::native_states::status::WAIT, 1.0),
                Some(threat)
            )
            .requested
            & MAPPER_B,
        MAPPER_B
    );
    let mut full = context(crate::fighters::native_states::status::WAIT, 1.0);
    full.gauge = 3.0;
    assert_eq!(
        reflector
            .sample(
                true,
                Some(config()),
                full,
                Some(Threat {
                    in_frames: 8.0,
                    ..threat
                })
            )
            .requested,
        0
    );
}

#[test]
fn native_size_changes_projectile_contact_without_changing_startup() {
    let cfg = config();
    let giant = cfg.scaled_body(2.).unwrap();
    assert_eq!(giant.startup, cfg.startup);
    assert_eq!(giant.horizon(), cfg.horizon());
    let hit = Hitbox { start: [10., 8., 0.], end: [10., 8., 0.], radius: 1., velocity: [0.; 2] };
    assert!(predict(cfg, [0.; 3], [0.; 2], 1., 7, hit, true, false).is_none());
    assert!(predict(giant, [0.; 3], [0.; 2], 1., 7, hit, true, false).is_some());
    for invalid in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(cfg.scaled_body(invalid).is_none());
    }
}

#[test]
fn late_damage_recovery_can_retry_a_previously_attempted_projectile_once() {
    use crate::fighters::native_states::{situation, status};
    let mut reflector = Reflector::new();
    let t = Threat { id: 7, generation: 1, in_frames: 8., direction: 1. };
    assert_eq!(reflector.sample(true, Some(config()), context(status::WAIT, 1.), Some(t)).requested, MAPPER_B);
    reflector.mapped(1);
    let mut c = context(status::SPECIAL_LW, 1.);
    reflector.sample(true, Some(config()), c, None);
    assert_eq!(reflector.sample(true, Some(config()), context(status::WAIT, 2.), Some(t)), ControllerOutput::NONE);
    c = context(status::DAMAGE_AIR, 3.);
    c.situation = situation::AIR;
    c.can_special = true;
    assert_eq!(reflector.sample(true, Some(config()), c, Some(t)).requested, MAPPER_B);
    reflector.mapped(3);
    assert_eq!(reflector.sample(true, Some(config()), c, Some(t)), ControllerOutput::NONE);
    assert!(reflector.awaiting_receipt());
    for tick in 4..100 {
        reflector.poll_receipt(tick);
    }
    assert!(!reflector.active());
    assert!(!reflector.targets().accepts(t.key(), true));
    assert_eq!(reflector.sample(true, Some(config()), c, None), ControllerOutput::NONE);
    assert_eq!(reflector.sample(true, Some(config()), c, Some(t)), ControllerOutput::NONE);
    let next = Threat { generation: 2, ..t };
    assert_eq!(reflector.sample(true, Some(config()), c, Some(next)).requested, MAPPER_B);
}

#[test]
fn invalid_reflector_settings_never_reserve_inputs() {
    use crate::fighters::native_states::status;
    let t = Threat { id: 7, generation: 1, in_frames: 4., direction: 1. };
    for cfg in [Config { startup: f32::NAN, ..config() },
        Config { margin: f32::INFINITY, ..config() },
        Config { half_width: 0., ..config() },
        Config { height: f32::NAN, ..config() }] {
        let mut reflector = Reflector::new();
        assert_eq!(reflector.sample(true, Some(cfg), context(status::WAIT, 1.), Some(t)), ControllerOutput::NONE);
        assert!(!reflector.active());
    }
}

#[test]
fn reflector_includes_controller_delay_and_uses_the_first_confirmed_turn_frame() {
    use crate::fighters::native_states::status;
    let cfg = config().with_input_delay(3).unwrap();
    assert_eq!(cfg.horizon(), config().horizon() + 3.);
    assert_eq!(cfg.startup, config().startup);
    assert_eq!(config().with_input_delay(120).unwrap().horizon(), 40.);
    let shot = Hitbox { start: [-21., 8., 0.], end: [-21., 8., 0.], radius: 2., velocity: [1., 0.] };
    let detect = |cfg| predict(cfg, [0.; 3], [0.; 2], 1., 0x10000005, shot, true, false);
    assert!(detect(config()).is_none());
    let threat = detect(cfg).unwrap();
    let mut policy = Reflector::new();
    let turn = policy.sample(true, Some(cfg), context(status::WAIT, 1.), Some(threat));
    assert_eq!(turn.stick, Some([-0.6, 0.]));
    let turning = policy.sample(true, Some(cfg), context(status::WAIT, 2.), Some(threat));
    assert_eq!(turning.stick, turn.stick);
    let mut ready = context(status::WAIT, 3.);
    ready.facing = -1.;
    let press = policy.sample(true, Some(cfg), ready, Some(threat));
    assert_eq!(press.requested, MAPPER_B);
}
