//! Typecheck the complete production observation/frame modules on the host.
//! Execute copied-ID snapshots and native adapters against local read-only stubs.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::sequence_config::SequenceLibrary;
use kirby_assist_core::shared::observations::battle_objects::FightersInGame;
use std::sync::{atomic::AtomicUsize, Mutex, OnceLock};
thread_local! {
    static PREDICTION_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
include!("support/native_observation.rs");
#[path = "../../../src/game_reader/memory.rs"]
mod memory;
#[path = "../../../src/game_reader/grabs.rs"]
mod grabs;
#[path = "../../../src/game_reader/native.rs"]
mod native_abi;
#[path = "../../../src/game_reader/recording.rs"]
mod recording;
#[path = "../../../src/game_reader/sampling.rs"]
mod sampling;
include!("support/native_observation_fixture.rs");
observation_fixture!(stop { hit_status: u64 = 0, normal_hit_frame: f32 = 0. } floor { narrow_platform: bool = false });
mod game_reader {
    pub mod recording {
        pub use crate::recording::MatchResult;
    }
    observation_sample_reads!();
    pub use super::native_abi::*;
    use super::{Actor, SOURCES};
    unsafe fn actor<'a>(o: *mut Object) -> &'a Actor {
        &*o.cast::<Actor>()
    }
    observation_status_reads!();
    observation_motion_reads!();
    pub unsafe fn motion_end_frame(_: *mut Object) -> f32 {
        30.
    }
    pub unsafe fn cancel_frame(_: *mut Object, _: u64, _: bool) -> f32 {
        super::PREDICTION_READS.with(|n| n.set(n.get() + 1));
        30.
    }
    pub unsafe fn normal_hit_frame(o: *mut Object, _: u64, _: bool) -> f32 {
        actor(o).normal_hit_frame
    }
    pub unsafe fn cancel_enabled(_: *mut Object) -> bool {
        false
    }
    pub unsafe fn hit_status(o: *mut Object, _: i32) -> u64 {
        actor(o).hit_status
    }
    pub unsafe fn cliff_position(o: *mut Object) -> Vector3 {
        let position = actor(o).position;
        Vector3 {
            x: position[0],
            y: position[1],
            z: position[2],
        }
    }
    observation_identity_reads!();
    pub unsafe fn module_accessor(id: u32) -> *mut Object {
        SOURCES.with(|sources| {
            sources
                .borrow_mut()
                .iter_mut()
                .find(|a| a.id == id)
                .map_or(std::ptr::null_mut(), |a| a.object())
        })
    }
    pub unsafe fn attack_active(o: *mut Object, slot: i32, _: bool) -> bool {
        actor(o).active && slot == 0
    }
    pub unsafe fn attack_geometry(o: *mut Object, _: i32, _: bool) -> *const AttackGeometry {
        &actor(o).geometry
    }
    pub unsafe fn copied_attack_geometry(o: *mut Object, slot: i32, secondary: bool) -> Option<AttackGeometry> {
        Some(copy_attack_geometry(attack_geometry(o, slot, secondary)))
    }
    observation_control_reads!();
    pub unsafe fn ray_check(
        object: *mut Object,
        from: *const Vector2,
        delta: *const Vector2,
        _: bool,
    ) -> u64 {
        if actor(object).narrow_platform && (4.0..=7.0).contains(&(*from).x) { return 0; }
        u64::from((*delta).y < 0. && (*from).y >= 0. && (*from).y + (*delta).y <= 0.)
    }
    pub unsafe fn is_link(_: *mut Object, slot: i32) -> bool {
        assert!(matches!(slot, 0 | 2));
        super::LINK_READS.with(|n| n.set(n.get() + 1));
        super::LINKS.with(|links| links.get() & (1 << slot) != 0)
    }
}
use game_reader as game;
observation_adapter_state!();
#[path = "../../../src/game_reader/reads/frame.rs"]
mod frame;
#[path = "../../../src/game_reader/adapters/hitboxes.rs"]
mod hitboxes;
#[path = "../../../src/game_reader/reads/mod.rs"]
mod observations;

#[test]
fn spacing_and_rule_follow_share_base_predictions_without_sharing_spacing_filter() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    enemy.active = false;
    enemy.position = [12., 0., 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    PREDICTION_READS.with(|n| n.set(0));
    let reads = source_reads();
    let spacing = unsafe { observations::spacing_opponent(&reads, own.object(), 1) }.unwrap();
    assert_eq!(spacing.actionable_in, None, "spacing cannot punish before the last active frame");
    let follow = unsafe { observations::rule_targets(&reads, own.object(), 1,
        observations::RuleTargetQuery { follow: Some(2), watch_shield_punish: false,
            watch_events: false, sequence_follow: true }) }.1.unwrap();
    assert_eq!(follow.actionable_in, Some(29.), "follow retains the unfiltered base recovery");
    assert_eq!(follow.motion, spacing.motion);
    PREDICTION_READS.with(|n| assert_eq!(n.get(), 1));
    unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) };
    PREDICTION_READS.with(|n| assert_eq!(n.get(), 2, "next observation must refresh"));
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn partial_hurtbox_reads_never_grant_a_spacing_opening() {
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (body, vulnerable) in [
        (Body::Measured(BodyBounds { origin: [3., 0., 0.], dimensions: [1., 7., 1.] }), true),
        (Body::Unknown, false), (Body::Inactive, false),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.active = false;
        enemy.body = body;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let observed = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) };
        if body == Body::Unknown {
            assert!(observed.is_none());
            continue;
        }
        let observed = observed.unwrap();
        assert_eq!(observed.vulnerable, vulnerable);
        if vulnerable { assert_eq!(observed.position[0], 3.); }
    }
}

#[test]
fn search_activity_withholds_animation_based_recovery_without_creating_an_attack() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (searches, expected) in [(0, Some(29.)), (1, None), (u64::MAX, None)] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
        enemy.active = false;
        enemy.searches = searches;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let follow = unsafe { observations::rule_targets(&source_reads(), own.object(), 1,
            observations::RuleTargetQuery { follow: Some(2), watch_shield_punish: false,
                watch_events: false, sequence_follow: true }) }.1.unwrap();
        assert_eq!(follow.actionable_in, expected);
    }
}

#[test]
fn follow_only_never_substitutes_a_closer_opponent_for_a_missing_target() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut nearby = Box::new(Actor::new(2));
    nearby.position = [1., 0., 0.];
    let mut locked = Box::new(Actor::new(3));
    locked.position = [30., 0., 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![nearby, locked]);
    let mut roster = [None; 16];
    roster[0] = Some(2);
    roster[5] = Some(3);
    STATE.lock().unwrap().session_route.ledge_roster = Some((roster, 0));
    for follow in [Some(3), Some(4), None] {
        let (targets, enemy) = unsafe {
            observations::rule_targets(&frame::FrameReads::default(), own.object(), 1,
                observations::RuleTargetQuery { follow, watch_shield_punish: false,
                    watch_events: false, sequence_follow: true })
        };
        assert!(targets.iter().all(Option::is_none));
        assert_eq!(enemy.map(|e| e.id), follow.filter(|&id| id == 3));
    }
    STATE.lock().unwrap().session_route.ledge_roster = None;
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn missing_vulnerability_does_not_become_a_known_contact_deadline() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.whole_status = -1;
    enemy.normal_hit_frame = 2.;
    enemy.position = [12., 0., 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let reads = source_reads();
    let target = unsafe { observations::spacing_opponent(&reads, own.object(), 1) }.unwrap();
    assert!(!target.vulnerable);
    assert_eq!(target.vulnerable_in, None);
    assert_eq!(target.actionable_in, Some(0.), "independent known facts survive");
    assert_eq!(reads.opponent_information(2, || panic!("shared information missing")).vulnerability, None);
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn ledge_observer_skips_nonfinite_candidates_instead_of_hiding_valid_target() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (position, velocity) in [
        ([f32::NAN, 0., 0.], [0.; 2]),
        ([0.; 3], [f32::INFINITY, 0.]),
    ] {
        let mut invalid = Box::new(Actor::new(2));
        invalid.status = kirby_assist_core::fighters::native_states::status::CLIFF_WAIT;
        invalid.position = position;
        invalid.velocity = velocity;
        let mut valid = Box::new(Actor::new(3));
        valid.status = kirby_assist_core::fighters::native_states::status::CLIFF_WAIT;
        valid.position = [1., 0., 0.];
        SOURCES.with(|sources| *sources.borrow_mut() = vec![invalid, valid]);
        let mut roster = [None; 16];
        roster[0] = Some(2);
        roster[1] = Some(3);
        STATE.lock().unwrap().session_route.ledge_roster = Some((roster, 0));
        let target = unsafe {
            observations::nearest_ledge_opponent(
                &frame::FrameReads::default(),
                own.object(),
                1,
                kirby_assist_core::config::settings::AssistSettings::default(),
            )
        };
        assert_eq!(target.map(|target| target.id), Some(3));
    }
    STATE.lock().unwrap().session_route.ledge_roster = None;
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn mario_roll_uses_both_native_countdowns_even_before_intangibility() {
    use kirby_assist_core::fighters::native_states::status;
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    // Switch2, Final Destination, match 18, updates 93, 96, 97, 102 and 107.
    // Mario's stale roll ran at 0.909x, but the counters are already in ticks.
    for (clocks, hit, changing, expected) in [
        ([4, 10], 0, false, Some(14.)),
        ([1, 10], 0, false, Some(11.)),
        ([0, 10], 2, false, Some(10.)),
        ([0, 5], 2, false, Some(5.)),
        ([0, 0], 0, false, Some(0.)),
        ([0, 0], 2, false, None),
        ([0, 5], 0, false, None),
        ([4, 10], 0, true, None),
        ([-1, 10], 0, false, None),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = status::ESCAPE_B;
        enemy.position = [-18.31, 0., 0.];
        enemy.dodge_clocks = clocks;
        enemy.hit_status = hit;
        enemy.changing_status = changing;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let target = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
        assert_eq!(target.vulnerable_in, expected, "clocks {clocks:?}, hit {hit}, changing {changing}");
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn spacing_observer_supplies_timing_and_ranks_full_spatial_distance() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut overhead = Box::new(Actor::new(2));
    overhead.position = [1., 80., 0.];
    let mut nearby = Box::new(Actor::new(3));
    nearby.position = [12., 0., 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![overhead, nearby]);
    let target =
        unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
    assert_eq!(target.id, 3);
    assert!(target.vulnerable);
    assert_eq!(target.vulnerable_in, Some(0.));
    assert_eq!(target.actionable_in, Some(0.));
    assert_eq!(target.motion.unwrap().remaining, Some(29.));
    assert_eq!(target.attack_active, Some(true));
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn live_spacing_attacks_inside_reach_and_intercepts_a_safe_approach() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::auto_spacing::{Config, Spacing};
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    let mut own = Actor::new(1);
    let c = GameplayContext { gameplay: true, facing: 1., can_tilt: true,
        ground_brake: Some(0.1), walk_stick: Some(0.7),
        can_down_tilt: true, can_control: true, safe_ground: [true; 2], ..Default::default() };
    let cfg = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        ..Config::default() };
    for (x, vx) in [(12., 0.), (19., -0.2)] {
        let mut target = Box::new(Actor::new(2));
        target.position = [x, 0., 0.];
        target.velocity = [vx, 0.];
        target.active = false;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![target]);
        let target = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
        assert_eq!(target.actionable_in, Some(0.));
        assert_eq!(target.attack_active, Some(false));
        let out = Spacing::default().sample(1, true, cfg, c, Some(target));
        assert!(out.attack);
        assert_eq!(out.controller.stick, Some([0.; 2]));
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn spacing_uses_scaled_threat_reach_native_walk_limit_and_final_active_frame() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::{fighter_data, native_states::status};
    let mut own = Actor::new(1);
    for (scale, frame, opening) in [(1., 1., false), (2., 13., true), (1., 29., false)] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.position = [15., 0., 0.];
        enemy.active = false;
        enemy.status = status::ATTACK_LW3;
        enemy.frame = frame;
        enemy.scale = scale;
        let reach = fighter_data::spacing_reach(enemy.kind, enemy.status, false);
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let reads = source_reads();
        let (target, radius) = unsafe {
            observations::spacing_opponent_ranked(&reads, own.object(), 1, 4., 15., 12., None)
        }.unwrap();
        assert_eq!(radius, reach * scale);
        assert_eq!(target.actionable_in.is_some(), opening);
        let (min, max) = unsafe { reads.walk_limits(own.object()) }.unwrap();
        assert!(min > 0. && min < max);
        assert_eq!(max, 95. / 127.);
    }
}

#[test]
fn spacing_ranks_imminent_crossing_over_nearer_separating_target() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for side in [-1., 1.] {
        let mut leaving = Box::new(Actor::new(2));
        leaving.position = [side * 25., 0., 0.];
        leaving.velocity = [side * 4., 0.];
        let mut incoming = Box::new(Actor::new(3));
        incoming.position = [-side * 30., 0., 0.];
        incoming.velocity = [side * 5., 0.];
        SOURCES.with(|sources| *sources.borrow_mut() = vec![leaving, incoming]);
        let (target, _) = unsafe { observations::spacing_opponent_ranked(
            &source_reads(), own.object(), 1, 4., 20., 12., None) }.unwrap();
        assert_eq!(target.id, 3);
        // A measured hit from the farther fighter wins over root proximity.
        let mut ranked = |source| unsafe { observations::spacing_opponent_ranked(
            &source_reads(), own.object(), 1, 4., 20., 12., Some(source)) };
        assert_eq!(ranked(2).unwrap().0.id, 2);
        assert!(ranked(0x10000002).is_none());
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn spacing_observer_does_not_forecast_deadlines_through_unknown_stop_duration() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::auto_spacing::{Spacing, Config};
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut own = Actor::new(1);
    let context = GameplayContext { gameplay: true, situation: situation::AIR,
        status: status::FALL, facing: 1., can_air_attack: true, can_control: true,
        air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.08, 1.5),
        ..Default::default() };
    let config = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        engagement_height: 12., ..Default::default() };
    for (stopped, vulnerable) in [(false, false), (true, false), (true, true)] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.position = [10., 0., 0.];
        enemy.status = status::DAMAGE;
        enemy.reaction = 29.;
        enemy.stopped = stopped;
        enemy.active = false;
        enemy.hit_status = u64::from(!vulnerable);
        enemy.normal_hit_frame = 2.;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let target = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
        assert_eq!(target.vulnerable, vulnerable);
        assert_eq!(target.vulnerable_in, if vulnerable { Some(0.) }
            else if stopped { None } else { Some(1.) });
        assert_eq!(target.actionable_in, if stopped { None } else { Some(29.) });
        assert_eq!(target.motion.unwrap().remaining, if stopped { None } else { Some(29.) });
        assert_eq!(Spacing::default().sample(1, true, config, context, Some(target)).attack, !stopped,
            "only a running clock can establish contact after protection ends");
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn native_recovery_clocks_override_animation_for_spacing_and_punish() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::auto_spacing::{Spacing, Config};
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    let mut own = Actor::new(1);
    let context = GameplayContext { gameplay: true, facing: 1., can_tilt: true,
        can_down_tilt: true, can_control: true, safe_ground: [true; 2], ..Default::default() };
    let config = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        ..Config::default() };
    for state in [status::DAMAGE, status::DAMAGE_AIR, status::DAMAGE_FLY, status::DAMAGE_FALL, status::GUARD_DAMAGE] {
        for (remaining, stopped, expected) in [
            (2., false, Some(2.)), (60., false, Some(60.)),
            (0., false, Some(0.)), (-1., false, None),
            (121., false, None), (60., true, None),
        ] {
            let mut enemy = Box::new(Actor::new(2));
            enemy.status = state;
            enemy.position = [12., 0., 0.];
            enemy.active = false;
            enemy.reaction = remaining;
            enemy.stopped = stopped;
            SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
            let target = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
            assert_eq!(target.actionable_in, expected, "status {state}, reaction {remaining}, stop {stopped}");
            assert_eq!(target.motion.unwrap().remaining, if stopped { None } else { Some(29.) });
            if expected.is_none_or(|frames| frames <= 2.) || state == status::GUARD_DAMAGE {
                assert!(!Spacing::default().sample(1, true, config, context, Some(target)).attack);
            } else {
                assert!(Spacing::default().sample(1, true, config, context, Some(target)).attack);
            }
        }
    }
    for remaining in [f32::NAN, f32::INFINITY] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = status::DAMAGE;
        enemy.reaction = remaining;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let target = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
        assert_eq!(target.actionable_in, None);
    }
}

#[test]
fn spacing_observer_preserves_drift_but_not_frozen_or_invalid_velocity() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (velocity, stopped, expected) in [
        ([2., -1.], false, Some([2., -1.])),
        ([2., -1.], true, Some([0.; 2])),
        ([f32::NAN, 0.], false, None),
        ([0., f32::INFINITY], false, None),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.velocity = velocity;
        enemy.stopped = stopped;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let reads = source_reads();
        let target = unsafe { observations::spacing_opponent(&reads, own.object(), 1) };
        assert_eq!(target.map(|target| target.velocity), expected);
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn ledge_selection_uses_the_current_pass_roster_after_session_roster_changes() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::CLIFF_WAIT;
    enemy.position[0] = 2.;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let reads = source_reads();
    let target = unsafe {
        observations::nearest_ledge_opponent(
            &reads, own.object(), 1,
            kirby_assist_core::config::settings::AssistSettings::default(),
        )
    };
    assert_eq!(target.map(|t| t.id), Some(2));
    assert!(!unsafe { reads.hostile_to(own.object(), u64::MAX) });
}

#[test]
fn ground_movement_rejects_a_gap_even_if_the_destination_is_supported() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.narrow_platform = true;
    unsafe {
        assert_eq!(observations::ground_support(own.object(), [0., 0.], 3.), [true, false]);
        assert!(!observations::supported_path(own.object(), [0., 0.], 1., 16.));
        assert!(observations::supported_path(own.object(), [0., 0.], -1., 16.));
        assert_eq!(observations::ground_support(own.object(), [10., 0.], -3.), [false, true]);
        assert_eq!(observations::ground_support(own.object(), [0., 0.], f32::NAN), [false; 2]);
    }
}
