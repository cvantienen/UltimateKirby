use crate::fighters::fighter_kinds::MARIO as FIXTURE_KIND;
use super::{copied_target, target_within_range, AutomaticConfig, Context, OutOfShield};
use crate::shared::observations::gameplay::{
    GameplayContext, MotionTiming, ObservedOpponent as ObservedTarget, Opponent,
};
use crate::shared::native_input::MAPPER_ZR;
use crate::config::settings::AssistSettings;

#[test]
fn recovered_shield_damage_requires_readiness_before_grab_delivery() {
    let c = Context { status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, grounded: true, object: 1,
        kind: FIXTURE_KIND, motion: 1, frame: 0., rate: 1.,
        position: [0.; 2], facing: 1., stopped: false, threatened: false,
        can_jump: false, can_up_smash: false, can_up_special: false };
    let lc = GameplayContext { gameplay: true, status: c.status, motion_kind: 1,
        motion_rate: 1., situation: crate::fighters::native_states::situation::GROUND,
        ..Default::default() };
    let enemy = Opponent { id: 2, status: crate::fighters::native_states::status::ATTACK,
        position: [5., 0.], vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(30.), ..Default::default() };
    let reach = super::simple::Reach { range: 10., height: 10., startup: Some(7.), shielded: true };
    let mut grab = super::simple::Grab::new();
    assert_eq!(grab.sample(true, Context { shield_ready: false, ..c }, lc, [None; 8], Some(enemy), reach).requested, 0);
    assert_ne!(grab.sample(true, c, lc, [None; 8], Some(enemy), reach).requested, 0);
}

#[test]
fn reliability_acquisition_uses_live_follow_instead_of_same_actor_snapshot() {
    let stale = ObservedTarget { id: 2, position: [5.0, 0.0],
        status: crate::fighters::native_states::status::ATTACK,
        situation: crate::fighters::native_states::situation::GROUND,
        motion: 1, frame: 1.0, rate: 1.0, velocity: [0.; 2], air_physics: None,
        vulnerable_in: Some(0.0), actionable_in: Some(10.0) };
    let mut targets = [None; 8];
    targets[0] = Some(stale);
    let live = Opponent { id: 2, position: [30.0, 0.0], vulnerable: false, ..Default::default() };
    let accept = |enemy: Opponent| enemy.vulnerable && target_within_range([0.0; 2], enemy.position, 10.0, 10.0);
    assert!(super::nearest_enemy(0.0, &targets, Some(live), accept).is_none());
    let live = Opponent { position: [6.0, 0.0], vulnerable: true, ..live };
    assert_eq!(super::nearest_enemy(0.0, &targets, Some(live), accept), Some(live));
    assert_eq!(super::nearest_enemy(0.0, &targets, None, accept), Some(copied_target(&stale)));
}

#[test]
fn punish_feasibility_uses_contact_deadline_and_vertical_projection() {
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, input_delay: 2.,
        situation: crate::fighters::native_states::situation::GROUND, ..Default::default() };
    let e = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK, actionable_in: Some(10.),
        ..Default::default() };
    let reach = super::simple::Reach { range: 10., height: 10., startup: Some(7.), shielded: true };
    assert!(super::simple::target_valid(c, lc, e, reach));
    assert!(!super::simple::target_valid(c, lc, e, super::simple::Reach { startup: Some(-1.), ..reach }));
    assert!(!super::simple::target_valid(c, lc, Opponent { actionable_in: Some(9.), ..e }, reach));
    let hit = GameplayContext { shield_hit: true, ..lc };
    let fast = Opponent { actionable_in: Some(0.), ..e };
    assert!(!super::simple::target_valid(c, hit, fast, reach));
    assert!(super::simple::target_valid(c, hit, e, reach));
    assert!(!super::simple::target_valid(c, hit, Opponent { position: [-5., 0.], ..fast }, reach));
    assert!(!super::simple::target_valid(c, hit, Opponent { position: [15., 0.], ..fast }, reach));
    assert!(!super::simple::target_valid(c, lc, Opponent { actionable_in: Some(f32::NAN), ..e }, reach));
    assert!(!super::simple::target_valid(c, lc, Opponent { vulnerable_in: Some(10.), ..e }, reach));
    assert!(!super::simple::target_valid(c, lc, Opponent { vulnerable_in: None, ..e }, reach));
    assert!(!super::simple::target_valid(c, lc, e, super::simple::Reach { startup: None, ..reach }));
    assert!(super::simple::target_valid(c, lc, Opponent { vulnerable_in: Some(9.), ..e }, reach));
    assert!(super::simple::target_valid(c, lc,
        Opponent { vulnerable: false, vulnerable_in: Some(9.), ..e }, reach));
    assert!(!super::simple::target_valid(c, lc,
        Opponent { vulnerable: false, vulnerable_in: Some(10.), ..e }, reach));
    assert!(!super::simple::target_valid(c, lc, Opponent { velocity: [0., 2.], ..e }, reach));
    let approaching = Opponent { position: [15., 0.], velocity: [-1., 0.], ..e };
    assert!(super::simple::target_valid(c, lc, approaching, reach));
    assert!(!super::simple::target_valid(c, lc, Opponent { velocity: [-2., 0.], ..approaching }, reach));
    assert!(!super::simple::target_valid(c, lc, Opponent { actionable_in: None, ..e }, reach));
    let unknown = super::simple::Reach { startup: None, ..reach };
    assert!(!super::simple::target_valid(c, lc, Opponent { actionable_in: None, ..e }, unknown));
    assert!(!super::simple::target_valid(c, lc, Opponent { actionable_in: Some(0.), ..e }, unknown));
}

#[test]
fn recovered_guard_damage_can_start_an_up_special_without_grab_readiness() {
    use super::{ground_grab_state, shield_action_status};
    use crate::fighters::native_states::{situation, status};
    use crate::shared::native_input::{MAPPER_B, MAPPER_ZR};
    let enemy = Opponent { id: 2, status: status::ATTACK, position: [8., 0.],
        vulnerable: true, vulnerable_in: Some(0.), actionable_in: Some(30.),
        ..Default::default() };
    for recipe in ["up_special:4", "up_special:4,wait:2"] {
        let backup = configured_recipe(recipe, 0);
        for profile in crate::fighters::fighter_profiles::FighterProfiles::default().all_profiles() {
            let settings = profile.apply(AssistSettings::default());
            let known = crate::assistance::opening::up_b_startup(profile.fighter_kind).is_some_and(|t| t < 30.);
            for stun in [None, Some(-1), Some(1), Some(0)] {
                let status = shield_action_status(status::GUARD_DAMAGE, stun);
                let context = Context { object: 1, kind: profile.fighter_kind, status, motion: 1,
                    frame: 2., rate: 1., stopped: false, grounded: true, position: [0.; 2],
                    facing: 1., shield_ready: ground_grab_state(status), can_grab: false,
                    can_jump: false, can_up_smash: false, can_up_special: true, threatened: false };
                let gameplay = GameplayContext { gameplay: true, situation: situation::GROUND, status,
                    motion_kind: 1, motion_frame: 2., motion_rate: 1., facing: 1.,
                    shield_stun_frames: stun, can_act: false, ..Default::default() };
                let output = OutOfShield::new().sample_automatic_configured(
                    true, context, gameplay, [None; 8], Some(enemy), true, 12., Some(10.),
                    settings, AutomaticConfig { shield_grab: None, backup: Some(&backup) },
                );
                assert_eq!(output.requested & MAPPER_B, if known && stun == Some(0) { MAPPER_B } else { 0 }, "{} stun {stun:?}", profile.name);
                if known && stun == Some(0) {
                    assert_ne!(output.requested & MAPPER_ZR, 0);
                }
            }
        }
    }
}

#[test]
fn shield_punish_uses_copied_airborne_motion_through_startup() {
    use crate::fighters::native_states::{situation, status};
    use crate::shared::observations::gameplay::AirPhysics;
    let target = ObservedTarget {
        id: 2, position: [8., 16.], status: status::ATTACK_AIR, situation: situation::AIR,
        motion: 1, frame: 1., rate: 1., velocity: [0., -0.5],
        air_physics: AirPhysics::new(0.35, 2.),
        vulnerable_in: Some(0.), actionable_in: Some(20.),
    };
    let c = Context { object: 1, kind: 0, grounded: true, status: status::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, situation: situation::GROUND, ..Default::default() };
    let e = copied_target(&target);
    assert!(super::simple::projected_within_range(c, lc, e, 10., 8., 7.));
    let moving_up = copied_target(&ObservedTarget { velocity: [0., 1.], ..target });
    assert!(!super::simple::projected_within_range(c, lc, moving_up, 10., 8., 7.));
}

#[test]
fn catch_opportunities_do_not_rewrite_recovery_punish_deadlines() {
    use crate::fighters::native_states::status;
    for status in [status::WAIT, status::WALK, status::RUN, status::GUARD] {
        let enemy = Opponent { status, vulnerable: true, vulnerable_in: Some(0.),
            actionable_in: Some(0.), ..Default::default() };
        assert!(!super::simple::timing_feasible(enemy, Some(9.)));
        assert!(!super::simple::timing_feasible(enemy, None));
        let recovering = Opponent { actionable_in: Some(10.), ..enemy };
        assert!(super::simple::timing_feasible(recovering, Some(9.)));
        assert!(!super::simple::timing_feasible(recovering, None));
        assert!(!super::simple::timing_feasible(Opponent { vulnerable_in: None, ..recovering }, Some(9.)));
        for invalid in [Some(-1.), Some(f32::NAN), Some(f32::INFINITY)] {
            assert!(!super::simple::timing_feasible(Opponent { actionable_in: invalid, ..enemy }, Some(9.)));
        }
        assert!(!super::simple::timing_feasible(Opponent { actionable_in: Some(9.), ..enemy }, Some(9.)));
        assert!(!super::simple::timing_feasible(Opponent { vulnerable_in: Some(10.), ..enemy }, Some(9.)));
    }
    for status in [status::ATTACK, status::ESCAPE, status::ESCAPE_F, status::ESCAPE_AIR] {
        let enemy = Opponent { status, actionable_in: Some(0.), ..Default::default() };
        assert!(!super::simple::timing_feasible(enemy, Some(9.)));
        assert!(!super::simple::timing_feasible(enemy, None));
    }
}

#[test]
fn backup_rejects_known_actionable_and_projected_miss_without_losing_receipt() {
    use crate::shared::native_input::MAPPER_B;
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true,
        situation: crate::fighters::native_states::situation::GROUND, ..Default::default() };
    let e = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK, actionable_in: Some(8.),
        ..Default::default() };
    let lc = GameplayContext { motion_kind: 1, motion_rate: 1., ..lc };
    let timing = super::simple::Timing { delivery: 4, timeout: 120, startup: Some(7.) };
    let mut backup = super::simple::ShieldUpB::new();
    for rejected in [Opponent { actionable_in: Some(7.), ..e }, Opponent { velocity: [2., 0.], ..e }] {
        assert_eq!(backup.sample(true, c, lc, [None; 8], Some(rejected), 10., 10., timing).owned, 0);
    }
    assert_ne!(backup.sample(true, c, lc, [None; 8], Some(e), 10., 10., timing).requested & MAPPER_B, 0);
    backup.acknowledge(1, e.id, true);
    assert_eq!(backup.sample(true, c, lc, [None; 8], Some(Opponent { actionable_in: Some(0.), ..e }), 10., 10., timing).owned, 0);
    assert!(backup.receipt_pending());
}

#[test]
fn immediate_responses_share_readiness_but_preserve_takeover_receipts() {
    use crate::fighters::native_states::{situation, status};
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: status::GUARD, shield_ready: true,
        can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true, threatened: false,
        motion: 1, frame: 0., rate: 1., stopped: false, position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, situation: situation::GROUND,
        motion_kind: 1, motion_rate: 1., ..Default::default() };
    let enemy = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.),
        position: [5., 0.], status: status::ATTACK, actionable_in: Some(30.),
        ..Default::default() };
    let reach = super::simple::Reach { range: 10., height: 10., startup: Some(7.), shielded: true };
    let timing = super::simple::Timing { delivery: 4, timeout: 120, startup: Some(7.) };
    for (actor, gameplay) in [
        (Context { grounded: false, ..c }, lc),
        (Context { stopped: true, ..c }, lc),
        (Context { shield_ready: false, ..c }, lc),
        (Context { status: status::GUARD_DAMAGE, ..c }, lc),
        (c, GameplayContext { stopped: true, ..lc }),
    ] {
        assert_eq!(super::simple::Grab::new().sample(
            true, actor, gameplay, [None; 8], Some(enemy), reach).owned, 0);
        assert_eq!(super::simple::ShieldUpB::new().sample(
            true, actor, gameplay, [None; 8], Some(enemy), 10., 10., timing).owned, 0);
    }
    let mut grab = super::simple::Grab::new();
    let mut up_b = super::simple::ShieldUpB::new();
    assert_ne!(grab.sample(true, c, lc, [None; 8], Some(enemy), reach).owned, 0);
    assert_ne!(up_b.sample(true, c, lc, [None; 8], Some(enemy), 10., 10., timing).owned, 0);
    grab.mapped_grab(enemy.id);
    up_b.acknowledge(1, enemy.id, true);
    assert_eq!(grab.sample(false, c, lc, [None; 8], Some(enemy), reach).owned, 0);
    assert!(grab.delivery_pending());
    assert_eq!(up_b.sample(false, c, lc, [None; 8], Some(enemy), 10., 10., timing).owned, 0);
    assert!(!up_b.receipt_pending());
}

#[test]
fn ultimate_defense_regression_shield_grab_requires_native_catch_readiness() {
    for status in [crate::fighters::native_states::GUARD_ON, crate::fighters::native_states::GUARD] {
        assert!(super::ground_grab_state(status));
        let c = Context { object: 1, kind: FIXTURE_KIND,
            grounded: true, status, shield_ready: true, can_grab: false,
            can_jump: false, can_up_smash: false, can_up_special: false, threatened: false,
            motion: 1, frame: 0., rate: 1., stopped: false,
            position: [0.; 2], facing: 1. };
        let lc = GameplayContext { gameplay: true,
            situation: crate::fighters::native_states::situation::GROUND, ..Default::default() };
        let target = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
            status: crate::fighters::native_states::status::WAIT, ..Default::default() };
        let mut grab = super::simple::Grab::new();
        let reach = super::simple::Reach { range: 10., height: 10., startup: None,
            shielded: true };
        assert_eq!(grab.sample(true, c, lc, [None; 8], Some(target), reach),
            crate::shared::observations::gameplay::ControllerOutput::default());
    }
    for status in [crate::fighters::native_states::GUARD_DAMAGE, crate::fighters::native_states::GUARD_OFF] {
        assert!(!super::ground_grab_state(status));
    }
}

#[test]
fn shield_lock_survives_hitstop_and_releases_on_first_clear_poll() {
    let mut oos = OutOfShield::new();
    let mut c = Context {
        object: 1,
        kind: FIXTURE_KIND,
        status: crate::fighters::native_states::GUARD,
        motion: 1,
        frame: 0.,
        rate: 0.,
        stopped: false,
        grounded: true,
        position: [0.; 2],
        facing: 1.,
        shield_ready: true,
        can_grab: true,
        can_jump: true,
        can_up_smash: false, can_up_special: true,
        threatened: true,
    };
    let mut lc = GameplayContext {
        gameplay: true,
        situation: crate::fighters::native_states::situation::GROUND,
        ..Default::default()
    };
    let enemy = |frame| {
        Some(Opponent {
            id: 2,
            status: crate::fighters::native_states::status::ATTACK,
            motion: Some(MotionTiming {
                kind: 2,
                frame,
                rate: 1.,
                remaining: None,
            }),
            ..Default::default()
        })
    };
    let sample = |oos: &mut OutOfShield, c, lc, follow| {
        oos.sample_automatic_configured(
            true,
            c,
            lc,
            [None; 8],
            follow,
            true,
            10.,
            None,
            AssistSettings::default(),
            AutomaticConfig::default(),
        )
    };
    assert_eq!(sample(&mut oos, c, lc, enemy(0.)).requested, MAPPER_ZR);
    c.threatened = false;
    lc.stopped = true;
    for _ in 0..30 {
        assert_eq!(sample(&mut oos, c, lc, enemy(0.)).requested, MAPPER_ZR);
    }
    assert_eq!(sample(&mut oos, c, lc, enemy(20.)).requested, MAPPER_ZR);
    lc.stopped = false;
    for frame in 20..=24 {
        assert_eq!(sample(&mut oos, c, lc, enemy(frame as f32)).owned, 0);
    }
}

#[test]
fn missing_clock_shield_tail_waits_for_native_readiness_not_poll_count() {
    for rate in [0., 1.] {
        let mut oos = OutOfShield::new();
        let mut c = Context {
            object: 1,
            kind: FIXTURE_KIND,
            status: crate::fighters::native_states::GUARD,
            motion: 1,
            frame: 0.,
            rate,
            stopped: false,
            grounded: true,
            position: [0.; 2],
            facing: 1.,
            shield_ready: true,
            can_grab: true,
            can_jump: true,
            can_up_smash: false, can_up_special: true,
            threatened: true,
        };
        let mut lc = GameplayContext {
            gameplay: true,
            situation: crate::fighters::native_states::situation::GROUND,
            ..Default::default()
        };
        let sample = |oos: &mut OutOfShield, c, lc| {
            oos.sample_automatic_configured(
                true,
                c,
                lc,
                [None; 8],
                None,
                true,
                10.,
                None,
                AssistSettings::default(),
                AutomaticConfig::default(),
            )
        };
        for _ in 0..8 {
            assert_eq!(sample(&mut oos, c, lc).requested, MAPPER_ZR);
        }
        c.threatened = false;
        lc.stopped = true;
        assert_eq!(sample(&mut oos, c, lc).requested, MAPPER_ZR);
        lc.stopped = false;
        c.shield_ready = false;
        lc.shield_stun_frames = Some(2);
        for _ in 0..100 {
            assert_eq!(sample(&mut oos, c, lc).requested, MAPPER_ZR);
        }
        lc.shield_stun_frames = Some(0);
        assert_eq!(sample(&mut oos, c, lc).owned, 0);
        c.shield_ready = true;
        c.status = crate::fighters::native_states::GUARD_DAMAGE;
        // The status can lag behind the stun clock. A fresh block holds
        // shield, but a verified zero must not re-arm an expired tail.
        assert_eq!(sample(&mut oos, c, lc).owned, 0);
        lc.shield_stun_frames = Some(2);
        assert_eq!(sample(&mut oos, c, lc).requested, MAPPER_ZR);
        lc.shield_stun_frames = Some(0);
        // A real motion transition can bridge one sample of the old tail.
        sample(&mut oos, c, lc);
        assert_eq!(sample(&mut oos, c, lc).owned, 0);
        c.status = crate::fighters::native_states::GUARD;
        sample(&mut oos, c, lc);
        for _ in 0..100 {
            assert_eq!(sample(&mut oos, c, lc).owned, 0);
        }
    }
}

#[test]
fn first_legal_grab_bypasses_native_progress_tail_without_waiting_six_frames() {
    let mut oos = OutOfShield::new();
    let mut c = Context { object: 1, kind: FIXTURE_KIND,
        status: crate::fighters::native_states::GUARD, motion: 1, frame: 0., rate: 0.,
        stopped: false, grounded: true, position: [0.; 2], facing: 1.,
        shield_ready: true, can_grab: true, can_jump: false, can_up_smash: false, can_up_special: false,
        threatened: true };
    let lc = GameplayContext { gameplay: true, status: c.status, facing: 1.,
        motion_kind: 1, motion_rate: 1., ..Default::default() };
    let mut enemy = Opponent { id: 2, position: [5., 0.], vulnerable: true,
        vulnerable_in: Some(0.), actionable_in: Some(20.),
        status: crate::fighters::native_states::status::ATTACK,
        motion: Some(MotionTiming { kind: 2, frame: 0., rate: 1., remaining: Some(20.) }),
        ..Default::default() };
    let sample = |oos: &mut OutOfShield, c, lc, enemy| oos.sample_automatic_configured(
        true, c, lc, [None; 8], Some(enemy), true, 10., Some(7.),
        AssistSettings::default(), AutomaticConfig::default());
    assert_eq!(sample(&mut oos, c, lc, enemy).requested, MAPPER_ZR);
    c.threatened = false;
    enemy.motion.as_mut().unwrap().frame = 1.;
    let output = sample(&mut oos, c, lc, enemy);
    assert_eq!(output.requested, crate::shared::native_input::MAPPER_R | MAPPER_ZR);
}

#[test]
fn threatened_shield_stays_held_without_a_punish_target() {
    let mut oos = OutOfShield::new();
    let context = Context {
        object: 1,
        kind: FIXTURE_KIND,
        status: crate::fighters::native_states::GUARD,
        motion: 1,
        frame: 1.,
        rate: 1.,
        stopped: false,
        grounded: true,
        position: [0.; 2],
        facing: 1.,
        shield_ready: true,
        can_grab: true,
        can_jump: true,
        can_up_smash: false, can_up_special: true,
        threatened: true,
    };
    let mut sample = |context| oos.sample_automatic_configured(
        true,
        context,
        GameplayContext {
            gameplay: true,
            ..Default::default()
        },
        [None; 8],
        None,
        true,
        10.,
        None,
        AssistSettings::default(),
        AutomaticConfig::default(),
    );
    let output = sample(context);
    assert_eq!(output.requested & MAPPER_ZR, MAPPER_ZR);
    assert_eq!(output.owned, crate::assistance::ledge_trap::SEQUENCE_BUTTONS);
    assert_eq!(output.stick, Some([0.; 2]));
    let mut safe = context;
    safe.threatened = false;
    for frame in 2..=6 {
        safe.frame = frame as f32;
        let output = sample(safe);
        assert_eq!(output.owned, 0);
    }
    safe.frame = 7.;
    let output = sample(safe);
    assert_eq!(output.owned, 0);
    let mut stunned = context;
    stunned.status = crate::fighters::native_states::GUARD_DAMAGE;
    stunned.threatened = false;
    let output = sample(stunned);
    assert_eq!(output.requested & MAPPER_ZR, MAPPER_ZR);
    let mut paused = context;
    paused.stopped = true;
    let output = sample(paused);
    assert_eq!(output.requested & MAPPER_ZR, MAPPER_ZR);
}

#[test]
fn target_range_is_inclusive_and_rejects_invalid_facts() {
    assert!(target_within_range([0., 0.], [3., -2.], 3., 2.));
    assert!(!target_within_range([0., 0.], [3.01, 0.], 3., 2.));
    assert!(!target_within_range([0., 0.], [0., 0.], 0., 2.));
    assert!(!target_within_range([0., 0.], [0., 0.], 2., -1.));
    assert!(!target_within_range([f32::NAN, 0.], [0., 0.], 2., 2.));
}

#[test]
fn copied_target_preserves_common_observation_facts() {
    let opponent = copied_target(&ObservedTarget {
        id: 7,
        status: 12,
        motion: 34,
        frame: 5.5,
        rate: 1.25,
        position: [2., -3.],
        situation: crate::fighters::native_states::situation::AIR,
        velocity: [0.5, 0.],
        air_physics: None,
        vulnerable_in: Some(0.),
        actionable_in: Some(4.),
    });

    assert_eq!(opponent.id, 7);
    assert_eq!(opponent.status, 12);
    assert_eq!(opponent.situation, crate::fighters::native_states::situation::AIR);
    assert_eq!(opponent.position, [2., -3.]);
    assert_eq!(opponent.velocity, [0.5, 0.]);
    assert!(opponent.vulnerable);
    assert_eq!(
        opponent.motion,
        Some(MotionTiming {
            kind: 34,
            frame: 5.5,
            rate: 1.25,
            remaining: None,
        })
    );
    assert_eq!(opponent.actionable_in, Some(4.));
}

#[test]
fn copied_targets_reject_punishes_after_known_actionable_deadlines() {
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true,
        situation: crate::fighters::native_states::situation::GROUND, ..Default::default() };
    let target = ObservedTarget { id: 2, position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK,
        situation: crate::fighters::native_states::situation::GROUND,
        motion: 1, frame: 1., rate: 1., velocity: [0.; 2], air_physics: None,
        vulnerable_in: Some(0.), actionable_in: Some(6.) };
    let reach = super::simple::Reach { range: 10., height: 10., startup: Some(7.), shielded: true };
    for deadline in [Some(0.), Some(6.), Some(7.), None] {
        let copied = copied_target(&ObservedTarget { actionable_in: deadline, ..target });
        assert!(!super::simple::target_valid(c, lc, copied, reach));
    }
    let deadline = Some(8.);
    let copied = copied_target(&ObservedTarget { actionable_in: deadline, ..target });
    assert!(super::simple::target_valid(c, lc, copied, reach));
}

fn configured_recipe(actions: &str, delay: u16) -> crate::sequence_config::Sequence {
    let owner = crate::fighters::fighter_profiles::profile_name(FIXTURE_KIND).unwrap();
    let text = format!("[{owner}.auto_react.response]\nstart_delay={delay}\ndefault=false\nreaction=auto_shield_grab:10:10\nactions={actions}\n");
    crate::sequence_config::Catalog::parse(&text).unwrap().entries()[0].sequence
}

#[test]
fn configured_contact_counts_wait_setup_and_queue_compensation() {
    let kind = FIXTURE_KIND;
    let sequence = configured_recipe("wait:3,short_hop:2,up_special:4", 4);
    let contact = super::Contact::recipe(&sequence, kind, Some(7.), 2.);
    assert!(contact.startup.is_none());
    assert!(!contact.within_opening(Opponent { vulnerable_in: Some(0.),
        actionable_in: Some(120.), ..Default::default() }, 0., 0., false));
    let sequence = configured_recipe("wait:3,input:r:0:0:4", 4);
    assert_eq!(super::Contact::recipe(&sequence, kind, Some(7.), 2.).horizon(), 12.);
    let sequence = configured_recipe("wait:3,input:r:0:0:4", 0);
    let contact = super::Contact::recipe(&sequence, kind, Some(7.), 0.);
    let enemy = Opponent { vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(8.), ..Default::default() };
    assert!(!contact.within_opening(enemy, 0., 0., false));
    assert!(!contact.within_opening(enemy, 0., 2., false));
    assert!(contact.within_opening(enemy, 0., 3., false));
    assert!(contact.within_opening(enemy, 0., 0., true));
    assert!(!contact.within_opening(enemy, 1., 0., true));
    assert!(!contact.within_opening(Opponent { vulnerable_in: None, ..enemy }, 0., 0., true));
    assert!(!contact.within_opening(Opponent { actionable_in: None, ..enemy }, 0., 0., true));
}

#[test]
fn configured_grab_admission_and_live_wait_use_authored_contact_not_placeholder() {
    let sequence = configured_recipe("wait:3,input:r:0:0:4", 0);
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, can_act: true, status: c.status,
        motion_kind: 1, motion_rate: 1., facing: 1.,
        situation: crate::fighters::native_states::situation::GROUND, ..Default::default() };
    let e = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK, actionable_in: Some(10.),
        ..Default::default() };
    let sample = |oos: &mut OutOfShield, lc, e| oos.sample_automatic_configured(true,
        c, lc, [None; 8], Some(e), true, 10., Some(7.), AssistSettings::default(),
        AutomaticConfig { shield_grab: Some(&sequence), backup: None });
    let mut oos = OutOfShield::new();
    assert_eq!(sample(&mut oos, lc, e).owned, 0);
    assert!(!oos.configured_committed());
    let e = Opponent { actionable_in: Some(11.), ..e };
    assert_ne!(sample(&mut oos, lc, e).owned, 0);
    assert!(oos.configured_committed());
    let advanced = GameplayContext { motion_frame: 1., ..lc };
    assert_eq!(sample(&mut oos, advanced, Opponent { actionable_in: Some(9.), ..e }).owned, 0);
    assert!(!oos.configured_committed());
    let idle = Opponent { status: crate::fighters::native_states::status::WAIT,
        actionable_in: Some(0.), ..e };
    assert_eq!(sample(&mut oos, lc, idle).owned, 0);
    assert_eq!(sample(&mut oos, GameplayContext { motion_frame: 1., ..lc }, idle).requested, 0);
    assert_eq!(sample(&mut oos, GameplayContext { motion_frame: 2., ..lc }, idle).requested, 0);
    assert_eq!(sample(&mut oos, GameplayContext { motion_frame: 3., ..lc }, idle).owned, 0);
}

#[test]
fn configured_grab_checks_the_authored_timeout_before_replacing_a_missed_target() {
    use crate::fighters::native_states::{situation, status};
    let mut sequence = configured_recipe("wait:3,input:r:0:0:4", 0);
    sequence.timeout = 2;
    let shield = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: status::GUARD, shield_ready: true, can_grab: true,
        can_jump: true, can_up_smash: false, can_up_special: true, threatened: false, motion: 1, frame: 0.,
        rate: 1., stopped: false, position: [0.; 2], facing: 1. };
    let enemy = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: status::ATTACK, actionable_in: Some(20.), ..Default::default() };
    let mut oos = OutOfShield::new();
    let mut sample = |frame, target| {
        let context = GameplayContext { gameplay: true, can_act: true, status: shield.status,
            motion_kind: 1, motion_rate: 1., motion_frame: frame, facing: 1.,
            situation: situation::GROUND, ..Default::default() };
        oos.sample_automatic_configured(true, shield, context, [None; 8], Some(target), true,
            10., Some(7.), AssistSettings::default(), AutomaticConfig { shield_grab: Some(&sequence), backup: None })
    };
    for frame in [0., 1., 1., 2.] {
        assert_ne!(sample(frame, enemy).owned, 0);
    }
    assert_eq!(sample(3., Opponent { actionable_in: Some(7.), ..enemy }).owned, 0);
    assert!(!oos.configured_committed());
}

#[test]
fn configured_backup_validates_its_attack_and_rechecks_moving_target() {
    let sequence = configured_recipe("wait:3,up_special:4", 0);
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: false, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, can_act: true, status: c.status,
        motion_kind: 1, motion_rate: 1., facing: 1.,
        situation: crate::fighters::native_states::situation::GROUND, ..Default::default() };
    let startup = crate::assistance::opening::up_b_startup(c.kind).unwrap();
    let e = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK,
        actionable_in: Some(startup + 3.), ..Default::default() };
    let sample = |oos: &mut OutOfShield, lc, e| oos.sample_automatic_configured(true,
        c, lc, [None; 8], Some(e), true, 10., None, AssistSettings::default(),
        AutomaticConfig { shield_grab: None, backup: Some(&sequence) });
    let mut oos = OutOfShield::new();
    assert_eq!(sample(&mut oos, lc, e).owned, 0);
    let e = Opponent { actionable_in: Some(startup + 4.), ..e };
    assert_ne!(sample(&mut oos, lc, e).owned, 0);
    let moved = Opponent { velocity: [3., 0.], ..e };
    assert_eq!(sample(&mut oos, GameplayContext { motion_frame: 1., ..lc }, moved).owned, 0);
    assert!(!oos.configured_committed());
}

#[test]
fn configured_cstick_contact_requires_both_mapping_timings_to_fit() {
    let sequence = configured_recipe("wait:3,cstick:1:0:4", 0);
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: false, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, status: c.status, can_act: true,
        facing: 1., motion_kind: 1, motion_rate: 1., ..Default::default() };
    let e = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK, actionable_in: Some(60.), ..Default::default() };
    let contact = super::Contact::recipe(&sequence, c.kind, None, 0.);
    assert!(contact.valid(c, lc, e, 10., 10., 0., false));
    assert!(!contact.valid(c, lc, Opponent { actionable_in: Some(3.), ..e }, 10., 10., 0., false));
    assert!(!contact.valid(c, lc, Opponent { velocity: [2., 0.], ..e }, 10., 10., 0., false));
    // A moving target reaches us at the latest startup, but the earlier
    // mapping would whiff. Shield responses must check both endpoints.
    let variable = super::Contact { setup: 3., earliest_startup: Some(2.), startup: Some(8.), grab: false };
    let moving = Opponent { position: [20., 0.], velocity: [-1., 0.], ..e };
    assert_eq!(variable.contact_times(2., 1., false), Some([6., 12.]));
    assert_eq!(variable.contact_times(2., 1., true), Some([4., 10.]));
    assert_eq!(variable.contact_times(2., f32::NAN, false), None);
    for shield_hit in [false, true] {
        let context = GameplayContext { shield_hit, ..lc };
        assert!(!variable.valid(c, context, moving, 10., 10., 0., false));
        assert!(variable.valid(c, context, moving, 16., 10., 0., false));
    }
    let mut oos = OutOfShield::new();
    let output = oos.sample_automatic_configured(true, c, lc, [None; 8], Some(e),
        true, 10., None, AssistSettings::default(),
        AutomaticConfig { shield_grab: None, backup: Some(&sequence) });
    assert_ne!(output.owned, 0);
    assert!(oos.configured_committed());
}

#[test]
fn configured_relative_setup_is_conservative_and_unknown_long_wait_abstains() {
    let kind = FIXTURE_KIND;
    let sequence = configured_recipe("input:zr:0:0:2,opponent_input:none:0.5:0:3,input:r:0:0:4", 0);
    assert_eq!(super::Contact::recipe(&sequence, kind, Some(7.), 0.).horizon(), 12.);
    for frames in [4, 300] {
        let sequence = configured_recipe(&format!("tap:zr:0:0:1:2:{frames},input:r:0:0:4"), 0);
        assert_eq!(super::Contact::recipe(&sequence, kind, Some(7.), 0.).horizon(), frames as f32 + 7.);
    }
    let sequence = configured_recipe("wait:150,cstick:1:0:4", 0);
    let contact = super::Contact::recipe(&sequence, kind, None, 0.);
    let c = Context { object: 1, kind, grounded: true,
        status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, ..Default::default() };
    let e = Opponent { id: 2, vulnerable: true, vulnerable_in: Some(0.), position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK, ..Default::default() };
    assert!(!contact.valid(c, lc, e, 10., 10., 0., false));
    assert!(!contact.valid(c, lc, Opponent { actionable_in: Some(150.), ..e }, 10., 10., 0., false));
}

#[test]
fn configured_raw_attack_and_mixed_inputs_only_resolve_unambiguous_startup() {
    let kind = FIXTURE_KIND;
    for action in ["input:a+b:0:1:4", "input:r+b:0:1:4",
        "input:x+b:0:1:4", "input:r+a:0:0:4", "input:b:1:0:4",
        "short_hop:2,up_special:4"] {
        let sequence = configured_recipe(&format!("wait:3,{action}"), 0);
        let contact = super::Contact::recipe(&sequence, kind, Some(7.), 0.);
        assert!(contact.startup.is_none(), "{action}");
    }
    for (action, name) in [("input:a:1:0:4", "Forward Smash"),
        ("input:a:0.6:0:4", "Forward Tilt"), ("input:a:0:1:4", "Up Smash")] {
        let sequence = configured_recipe(&format!("wait:3,{action}"), 0);
        let startup = crate::fighters::fighter_data::named_move(kind, name).unwrap()
            .active.iter().map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
        assert_eq!(super::Contact::recipe(&sequence, kind, None, 0.).horizon(), 3. + startup);
    }
    let sequence = configured_recipe("wait:3,input:a:0:0:4", 0);
    let jab = crate::fighters::fighter_data::named_move(kind, "Jab 1").unwrap();
    let startup = jab.active.iter().map(|span| f32::from(span.first)).min_by(f32::total_cmp).unwrap();
    assert_eq!(super::Contact::recipe(&sequence, kind, None, 0.).horizon(), 3. + startup);
    let sequence = configured_recipe("wait:3,up_special:4", 0);
    assert_eq!(super::Contact::recipe(&sequence, kind, None, 0.).horizon(),
        3. + crate::assistance::opening::up_b_startup(kind).unwrap());
}

#[test]
fn timed_shield_response_requires_air_kinetics_for_either_actor() {
    use crate::fighters::native_states::situation;
    let c = Context { object: 1, kind: FIXTURE_KIND,
        grounded: true, status: crate::fighters::native_states::GUARD,
        shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
        threatened: false, motion: 1, frame: 0., rate: 1., stopped: false,
        position: [0.; 2], facing: 1. };
    let lc = GameplayContext { gameplay: true, situation: situation::GROUND,
        shield_hit: true, ..Default::default() };
    let e = Opponent { id: 2, situation: situation::AIR, position: [5., 0.],
        status: crate::fighters::native_states::status::ATTACK_AIR,
        vulnerable: true, vulnerable_in: Some(0.), actionable_in: Some(30.),
        ..Default::default() };
    assert!(!super::simple::projected_within_range(c, lc, e, 20., 20., 7.));
    let physics = crate::shared::observations::gameplay::AirPhysics::new(0.08, 2.).unwrap();
    let e = Opponent { air_physics: Some(physics), ..e };
    assert!(super::simple::projected_within_range(c, lc, e, 20., 20., 7.));
    let air = GameplayContext { situation: situation::AIR, ..lc };
    assert!(!super::simple::projected_within_range(c, air, e, 20., 20., 7.));
    assert!(super::simple::projected_within_range(c,
        GameplayContext { air_physics: Some(physics), ..air }, e, 20., 20., 7.));
}

#[test]
fn shield_holds_on_first_hitstop_or_new_threat_even_without_a_pending_hit() {
    use crate::fighters::native_states::{situation, status};
    for (stop, threat, stun) in [(true, false, 0), (false, true, 0), (false, false, 3)] {
        let mut runtime = super::Runtime::new();
        let shield = Context { object: 1, kind: FIXTURE_KIND, grounded: true, status: status::GUARD,
            shield_ready: true, can_grab: true, can_jump: true, can_up_smash: false, can_up_special: true,
            threatened: false, motion: 1, frame: 0., rate: 1., stopped: false, position: [0.; 2], facing: 1. };
        let mut context = GameplayContext { gameplay: true, status: shield.status, situation: situation::GROUND,
            stopped: stop, shield_threat: threat, shield_stun_frames: Some(stun), ..Default::default() };
        let allowed = runtime.admit_response(true, shield.status, shield, &mut context);
        runtime.evaluate(|p| p.sample_automatic_configured(
            allowed, shield, context, [None; 8], None, true, 10., None,
            AssistSettings::default(), AutomaticConfig::default(),
        ));
        assert!(runtime.passive_guard());
        assert_eq!(runtime.output().requested, MAPPER_ZR);
    }
}
