//! Typecheck the complete production observation/frame modules on the host.
//! Execute copied-ID snapshots and native adapters against local read-only stubs.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
include!("support/native_observation_fixture.rs");
thread_local! {
    static PREDICTION_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

use kirby_assist_core::assistance::auto_spacing::{Config, Spacing};
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};

#[path = "support/spacing_bodies.rs"]
mod spacing_bodies;

fn follow_query(follow: Option<u32>) -> observations::RuleTargetQuery {
    observations::RuleTargetQuery {
        follow,
        watch_shield_punish: false,
        watch_events: false,
        sequence_follow: true,
    }
}

mod scenario {
    use super::{game, native_abi::{Object, Vector2, Vector3}};
    pub unsafe fn motion_end_frame(_: *mut Object) -> f32 {
        30.
    }
    pub unsafe fn cancel_frame(_: *mut Object, _: u64, _: bool) -> f32 {
        super::PREDICTION_READS.with(|n| n.set(n.get() + 1));
        30.
    }
    pub unsafe fn normal_hit_frame(o: *mut Object, _: u64, _: bool) -> f32 {
        game::actor(o).normal_hit_frame
    }
    pub unsafe fn hit_status(o: *mut Object, _: i32) -> u64 {
        game::actor(o).hit_status
    }
    pub unsafe fn cliff_position(o: *mut Object) -> Vector3 {
        let position = game::actor(o).position;
        Vector3 {
            x: position[0],
            y: position[1],
            z: position[2],
        }
    }
    pub unsafe fn ray_check(
        object: *mut Object,
        from: *const Vector2,
        delta: *const Vector2,
        _: bool,
    ) -> u64 {
        if game::actor(object).narrow_platform && (4.0..=7.0).contains(&(*from).x) { return 0; }
        u64::from((*delta).y < 0. && (*from).y >= 0. && (*from).y + (*delta).y <= 0.)
    }
}

#[test]
fn spacing_and_rule_follow_share_base_predictions_without_sharing_spacing_filter() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::down_tilt(2);
    enemy.active = false;
    enemy.position = [12., 0., 0.];
    set_sources([enemy]);
    PREDICTION_READS.with(|n| n.set(0));
    let reads = source_reads();
    let spacing = spacing_target(&reads, &mut own).unwrap();
    assert_eq!(spacing.actionable_in, None, "spacing cannot punish before the last active frame");
    let follow = unsafe { observations::rule_targets(&reads, own.object(), 1,
        follow_query(Some(2))) }.1.unwrap();
    assert_eq!(follow.actionable_in, Some(29.), "follow retains the unfiltered base recovery");
    assert_eq!(follow.motion, spacing.motion);
    PREDICTION_READS.with(|n| assert_eq!(n.get(), 1));
    spacing_target(&source_reads(), &mut own);
    PREDICTION_READS.with(|n| assert_eq!(n.get(), 2, "next observation must refresh"));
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
        let mut enemy = Actor::new(2);
        enemy.active = false;
        enemy.body = body;
        set_sources([enemy]);
        let observed = spacing_target(&source_reads(), &mut own);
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
        let mut enemy = Actor::down_tilt(2);
        enemy.active = false;
        enemy.searches = searches;
        set_sources([enemy]);
        let follow = unsafe { observations::rule_targets(&source_reads(), own.object(), 1,
            follow_query(Some(2))) }.1.unwrap();
        assert_eq!(follow.actionable_in, expected);
    }
}

#[test]
fn follow_only_never_substitutes_a_closer_opponent_for_a_missing_target() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    set_sources([Actor::at(2, 1.), Actor::at(3, 30.)]);
    let mut roster = [None; 16];
    roster[0] = Some(2);
    roster[5] = Some(3);
    for follow in [Some(3), Some(4), None] {
        let (targets, enemy) = unsafe {
            observations::rule_targets(&frame::FrameReads::with_roster(roster), own.object(), 1,
                follow_query(follow))
        };
        assert!(targets.iter().all(Option::is_none));
        assert_eq!(enemy.map(|e| e.id), follow.filter(|&id| id == 3));
    }
}

#[test]
fn missing_vulnerability_does_not_become_a_known_contact_deadline() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.whole_status = -1;
    enemy.normal_hit_frame = 2.;
    enemy.position = [12., 0., 0.];
    set_sources([enemy]);
    let reads = source_reads();
    let target = spacing_target(&reads, &mut own).unwrap();
    assert!(!target.vulnerable);
    assert_eq!(target.vulnerable_in, None);
    assert_eq!(target.actionable_in, Some(0.), "independent known facts survive");
    assert_eq!(reads.opponent_information(2, || panic!("shared information missing")).vulnerability, None);
}

#[test]
fn ledge_observer_skips_nonfinite_candidates_instead_of_hiding_valid_target() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (position, velocity) in [
        ([f32::NAN, 0., 0.], [0.; 2]),
        ([0.; 3], [f32::INFINITY, 0.]),
    ] {
        let mut invalid = Actor::new(2);
        invalid.status = status::CLIFF_WAIT;
        invalid.position = position;
        invalid.velocity = velocity;
        let mut valid = Actor::new(3);
        valid.status = status::CLIFF_WAIT;
        valid.position = [1., 0., 0.];
        set_sources([invalid, valid]);
        let target = unsafe {
            observations::nearest_ledge_opponent(
                &source_reads(),
                own.object(),
                1,
                Default::default(), None, false,
            )
        };
        assert_eq!(target.map(|target| target.id), Some(3));
    }
}

#[test]
fn mario_roll_uses_both_native_countdowns_even_before_intangibility() {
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
        let mut enemy = Actor::new(2);
        enemy.status = status::ESCAPE_B;
        enemy.position = [-18.31, 0., 0.];
        enemy.dodge_clocks = clocks;
        enemy.hit_status = hit;
        enemy.changing_status = changing;
        set_sources([enemy]);
        let target = spacing_target(&source_reads(), &mut own).unwrap();
        assert_eq!(target.vulnerable_in, expected, "clocks {clocks:?}, hit {hit}, changing {changing}");
    }
}

#[test]
fn spacing_observer_supplies_timing_and_ranks_full_spatial_distance() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut overhead = Actor::new(2);
    overhead.position = [1., 80., 0.];
    set_sources([overhead, Actor::at(3, 12.)]);
    let target = spacing_target(&source_reads(), &mut own).unwrap();
    assert_eq!(target.id, 3);
    assert!(target.vulnerable);
    assert_eq!(target.vulnerable_in, Some(0.));
    assert_eq!(target.actionable_in, Some(0.));
    assert_eq!(target.motion.unwrap().remaining, Some(29.));
    assert_eq!(target.attack_active, Some(true));
}

#[test]
fn live_spacing_requires_both_measurements_before_a_first_use_poke() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let c = GameplayContext { gameplay: true, facing: 1., can_forward_tilt: true, can_up_tilt: true,
        ground_brake: Some(0.1), walk_stick: Some(0.7),
        can_down_tilt: true, can_control: true, safe_ground: [true; 2], ..Default::default() };
    let cfg = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        ..Config::default() };
    for (x, vx) in [(12., 0.), (19., -0.2)] {
        let mut target = Actor::at(2, x);
        target.velocity = [vx, 0.];
        target.active = false;
        set_sources([target]);
        let target = spacing_target(&source_reads(), &mut own).unwrap();
        assert_eq!(target.actionable_in, Some(0.));
        assert_eq!(target.attack_active, Some(false));
        let out = Spacing::default().sample(1, true, cfg, c, Some(target));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, None);
        assert!(Spacing::new().sample(1, true, cfg, spacing_bodies::measured(c, target), Some(target)).attack);
    }
}

#[test]
fn spacing_opens_on_the_first_native_recovery_frame_after_the_final_swing() {
    use kirby_assist_core::fighters::{fighter_data, fighter_kinds};
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (kind, state, name) in [
        (fighter_kinds::MARIO, status::ATTACK_LW4, "attack_lw4"),
        (fighter_kinds::GANONDORF, status::ATTACK_LW3, "attack_lw3"),
        (fighter_kinds::MARIO, status::CATCH, "catch"),
        (fighter_kinds::MARIO, status::ATTACK_S3, "attack_s3_hi"),
        (fighter_kinds::MARIO, status::ATTACK_S4, "attack_s4_lw"),
    ] {
        let motion = motion_hash(name);
        let end = if state == status::CATCH {
            f32::from(fighter_data::ordinary_grab(kind, state).unwrap().last)
        } else if let Some(label) = match state {
            status::ATTACK_S3 => Some("Forward Tilt"),
            status::ATTACK_S4 => Some("Forward Smash"),
            _ => None,
        } {
            f32::from(fighter_data::named_move(kind, label).unwrap().last_active().unwrap())
        } else {
            f32::from(fighter_data::fighter(kind).unwrap().move_for_motion(motion).unwrap().last_active().unwrap())
        };
        for (frame, ready) in [(end - 0.5, false), (end, true), (end + 0.5, true)] {
            let mut enemy = Actor::at(2, 15.);
            enemy.active = false;
            enemy.kind = kind;
            enemy.status = state;
            enemy.motion = motion;
            enemy.frame = frame;
            set_sources([enemy]);
            let target = unsafe {
                observations::spacing_opponent_ranked(&source_reads(), own.object(), 1, None)
            }.unwrap();
            assert_eq!(target.actionable_in.is_some(), ready, "{kind} {name} {frame}");
        }
    }
}

#[test]
fn spacing_does_not_commit_to_animation_recovery_after_jabs_or_aerials() {
    use kirby_assist_core::fighters::fighter_kinds::MARIO;
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (state, name, frame, situation) in [
        (status::ATTACK, "attack_11", 3., situation::GROUND),
        (status::ATTACK, "attack_12", 4., situation::GROUND),
        (status::ATTACK_AIR, "attack_air_n", 27., situation::AIR),
    ] {
        let mut enemy = Actor::at(2, 15.);
        enemy.active = false;
        enemy.kind = MARIO;
        enemy.status = state;
        enemy.situation = situation;
        enemy.motion = motion_hash(name);
        enemy.frame = frame;
        set_sources([enemy]);
        let target = spacing_target(&source_reads(), &mut own).unwrap();
        assert_eq!(target.actionable_in, None, "{name}");
    }
}

#[test]
fn spacing_uses_native_walk_limit_and_final_active_frame() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (scale, frame, opening) in [(1., 1., false), (2., 13., true), (1., 29., false)] {
        let mut enemy = Actor::at(2, 15.);
        enemy.active = false;
        enemy.status = status::ATTACK_LW3;
        enemy.frame = frame;
        enemy.scale = scale;
        set_sources([enemy]);
        let reads = source_reads();
        let target = unsafe {
            observations::spacing_opponent_ranked(&reads, own.object(), 1, None)
        }.unwrap();
        assert_eq!(target.actionable_in.is_some(), opening);
        let (min, max) = unsafe { reads.walk_limits(own.object()) }.unwrap();
        assert!(min > 0. && min < max);
        assert_eq!(max, 95. / 127.);
    }
}

#[test]
fn spacing_ranks_measured_source_then_distance_without_projected_reach() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for side in [-1., 1.] {
        let mut leaving = Actor::at(2, side * 25.);
        leaving.velocity = [side * 4., 0.];
        let mut incoming = Actor::at(3, -side * 30.);
        incoming.velocity = [side * 5., 0.];
        set_sources([leaving, incoming]);
        let mut ranked = |source| unsafe {
            observations::spacing_opponent_ranked(&source_reads(), own.object(), 1, source)
        };
        assert_eq!(ranked(None).unwrap().id, 2);
        // A measured hit from the farther fighter wins over root proximity.
        assert_eq!(ranked(Some(3)).unwrap().id, 3);
        assert!(ranked(Some(0x10000002)).is_none());
    }
}

#[test]
fn spacing_observer_does_not_forecast_deadlines_through_unknown_stop_duration() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let context = GameplayContext { gameplay: true, situation: situation::AIR,
        status: status::FALL, facing: 1., can_air_attack: true, can_control: true,
        air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.08, 1.5),
        ..Default::default() };
    let config = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        ..Default::default() };
    for (stopped, vulnerable) in [(false, false), (true, false), (true, true)] {
        let mut enemy = Actor::at(2, 10.);
        enemy.status = status::DAMAGE;
        enemy.reaction = 29.;
        enemy.stopped = stopped;
        enemy.active = false;
        enemy.hit_status = u64::from(!vulnerable);
        enemy.normal_hit_frame = 2.;
        set_sources([enemy]);
        let target = spacing_target(&source_reads(), &mut own).unwrap();
        assert_eq!(target.vulnerable, vulnerable);
        assert_eq!(target.vulnerable_in, if vulnerable { Some(0.) }
            else if stopped { None } else { Some(1.) });
        assert_eq!(target.actionable_in, if stopped { None } else { Some(29.) });
        assert_eq!(target.motion.unwrap().remaining, if stopped { None } else { Some(29.) });
        assert_eq!(Spacing::new().sample(1, true, config, spacing_bodies::measured(context, target), Some(target)).attack, !stopped);
    }
}

#[test]
fn native_recovery_clocks_override_animation_for_spacing_and_punish() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let context = GameplayContext { gameplay: true, facing: 1., can_forward_tilt: true, can_up_tilt: true,
        can_down_tilt: true, can_control: true, safe_ground: [true; 2], ..Default::default() };
    let config = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        ..Config::default() };
    for state in [status::DAMAGE, status::DAMAGE_AIR, status::DAMAGE_FLY, status::DAMAGE_FALL, status::GUARD_DAMAGE] {
        for (remaining, stopped, expected) in [
            (2., false, Some(2.)), (60., false, Some(60.)),
            (0., false, Some(0.)), (-1., false, None),
            (121., false, None), (60., true, None),
        ] {
            let mut enemy = Actor::at(2, 12.);
            enemy.status = state;
            enemy.active = false;
            enemy.reaction = remaining;
            enemy.stopped = stopped;
            set_sources([enemy]);
            let target = spacing_target(&source_reads(), &mut own).unwrap();
            assert_eq!(target.actionable_in, expected, "status {state}, reaction {remaining}, stop {stopped}");
            assert_eq!(target.motion.unwrap().remaining, if stopped { None } else { Some(29.) });
            let attack = Spacing::new().sample(1, true, config, spacing_bodies::measured(context, target), Some(target)).attack;
            assert_eq!(attack, expected.is_some() && state != status::GUARD_DAMAGE);
        }
    }
    for remaining in [f32::NAN, f32::INFINITY] {
        let mut enemy = Actor::new(2);
        enemy.status = status::DAMAGE;
        enemy.reaction = remaining;
        set_sources([enemy]);
        let target = spacing_target(&source_reads(), &mut own).unwrap();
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
        let mut enemy = Actor::new(2);
        enemy.velocity = velocity;
        enemy.stopped = stopped;
        set_sources([enemy]);
        let reads = source_reads();
        let target = spacing_target(&reads, &mut own);
        assert_eq!(target.map(|target| target.velocity), expected);
    }
}

#[test]
fn ledge_selection_uses_the_current_pass_roster_after_session_roster_changes() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.status = status::CLIFF_WAIT;
    enemy.position[0] = 2.;
    set_sources([enemy]);
    let reads = source_reads();
    let target = unsafe {
        observations::nearest_ledge_opponent(
            &reads, own.object(), 1,
            Default::default(), None, false,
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
        assert_eq!(observations::spacing_support(own.object(), [-5., 0.], 1., 0.), [true; 2]);
        assert_eq!(observations::spacing_support(own.object(), [-5., 0.], 1., 6.), [true, false]);
        assert_eq!(observations::spacing_support(own.object(), [-5., 0.], 3., 6.), [false; 2]);
        assert_eq!(observations::spacing_support(own.object(), [0.; 2], 1., f32::NAN), [false; 2]);
        assert_eq!(observations::ground_support(own.object(), [0., 0.], 3.), [true, false]);
        assert!(!observations::supported_path(own.object(), [0., 0.], 1., 16.));
        assert!(observations::supported_path(own.object(), [0., 0.], -1., 16.));
        assert_eq!(observations::ground_support(own.object(), [10., 0.], -3.), [false, true]);
        assert_eq!(observations::ground_support(own.object(), [0., 0.], f32::NAN), [false; 2]);
    }
}

#[test]
fn native_dodge_events_use_current_roots_even_when_hurtboxes_are_missing() {
    use kirby_assist_core::shared::observations::projectile_geometry::Body;
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (status, situation) in [(status::ESCAPE_F, situation::GROUND),
        (status::ESCAPE, situation::GROUND), (status::ESCAPE_AIR, situation::AIR),
        (status::ESCAPE_AIR_SLIDE, situation::AIR)]
    {
        for body in [Body::Inactive, Body::Unknown] {
            let mut enemy = Actor::at(2, 10.);
            enemy.status = status;
            enemy.situation = situation;
            enemy.previous_status = status::CLIFF_WAIT;
            enemy.body = body;
            enemy.hit_status = 2;
            set_sources([enemy]);
            let query = observations::RuleTargetQuery { watch_events: true, ..follow_query(None) };
            let (targets, _) = unsafe { observations::rule_targets(&source_reads(), own.object(), 1, query) };
            let observed = targets[0].unwrap();
            assert_eq!(observed.status, status);
            assert_eq!(observed.position, [10., 0.]);
        }
    }
}
