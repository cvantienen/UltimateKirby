//! Typecheck the complete production observation/frame modules on the host.
//! Execute copied-ID snapshots and native adapters against local read-only stubs.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::sequence_config::SequenceLibrary;
use kirby_assist_core::shared::observations::battle_objects::FightersInGame;
use std::sync::{atomic::AtomicUsize, Mutex, OnceLock};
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
observation_fixture!(stop {} floor { narrow_platform: bool = false });
thread_local! {
    static MISALIGNED_GEOMETRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MISALIGNED_ACCESSOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
mod game_reader {
    pub mod recording {
        pub use crate::recording::MatchResult;
    }
    observation_sample_reads!();
    pub use super::native_abi::*;
    pub fn auto_reflect_available() -> bool { true }
    use super::{Actor, SOURCES};
    unsafe fn actor<'a>(o: *mut Object) -> &'a Actor {
        &*o.cast::<Actor>()
    }
    observation_status_reads!();
    observation_motion_reads!();
    pub unsafe fn motion_end_frame(_: *mut Object) -> f32 { 60. }
    pub unsafe fn cancel_frame(_: *mut Object, _: u64, _: bool) -> f32 { 45. }
    pub unsafe fn normal_hit_frame(_: *mut Object, _: u64, _: bool) -> f32 { 0. }
    pub unsafe fn cliff_position(_: *mut Object) -> Vector3 {
        Vector3 { x: 0., y: 0., z: 0. }
    }
    pub unsafe fn cancel_enabled(_: *mut Object) -> bool { false }
    pub unsafe fn hit_status(object: *mut Object, _: i32) -> u64 {
        actor(object).whole_status as u64
    }
    observation_identity_reads!();
    pub unsafe fn module_accessor(id: u32) -> *mut Object {
        SOURCES.with(|sources| {
            sources
                .borrow_mut()
                .iter_mut()
                .find(|a| a.id == id)
                .map_or(std::ptr::null_mut(), |a| {
                    let object = a.object();
                    if super::MISALIGNED_ACCESSOR.with(|flag| flag.get()) {
                        object.cast::<u8>().wrapping_add(1).cast()
                    } else {
                        object
                    }
                })
        })
    }
    pub unsafe fn attack_active(o: *mut Object, slot: i32, _: bool) -> bool {
        actor(o).active && slot == 0
    }
    pub unsafe fn copied_attack_geometry(o: *mut Object, slot: i32, secondary: bool) -> Option<AttackGeometry> {
        let data = attack_geometry(o, slot, secondary);
        (!data.is_null() && data.is_aligned()).then(|| copy_attack_geometry(data))
    }
    pub unsafe fn attack_geometry(o: *mut Object, _: i32, _: bool) -> *const AttackGeometry {
        let geometry = &actor(o).geometry as *const AttackGeometry;
        if super::MISALIGNED_GEOMETRY.with(|flag| flag.get()) {
            geometry.cast::<u8>().wrapping_add(1).cast()
        } else {
            geometry
        }
    }
    observation_control_reads!();
    pub unsafe fn ray_check(
        object: *mut Object,
        from: *const Vector2,
        delta: *const Vector2,
        passable: bool,
    ) -> u64 {
        if actor(object).narrow_platform {
            if !passable || (*delta).y >= 0. {
                return 0;
            }
            let t = (6. - (*from).y) / (*delta).y;
            let x = (*from).x + (*delta).x * t;
            return u64::from((0.0..=1.0).contains(&t) && (11.0..=12.0).contains(&x));
        }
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
#[path = "../../../src/game_reader/adapters/defense.rs"]
mod defense;
use defense::{counter, reflect};
#[path = "../../../src/game_reader/reads/frame.rs"]
mod frame;
#[path = "../../../src/game_reader/adapters/hitboxes.rs"]
mod hitboxes;
#[path = "../../../src/game_reader/reads/mod.rs"]
mod observations;

#[path = "../../../src/game_reader/adapters/tech.rs"]
mod tech;


#[test]
fn spacing_skips_invalid_opponent_scale_without_discarding_valid_targets() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for invalid_scale in [0., f32::NAN, 20.] {
        for invalid_first in [false, true] {
            let mut invalid = Box::new(Actor::new(2));
            invalid.scale = invalid_scale;
            invalid.position[0] = 3.;
            invalid.active = false;
            let mut valid = Box::new(Actor::new(3));
            valid.position[0] = 10.;
            valid.active = false;
            SOURCES.with(|sources| *sources.borrow_mut() = if invalid_first {
                vec![invalid, valid]
            } else {
                vec![valid, invalid]
            });
            let reads = source_reads();
            let target = unsafe {
                observations::spacing_opponent_ranked(&reads, own.object(), 1, 4., 20., 12., None)
            }.expect("a bad opponent must not erase the valid spacing target");
            assert_eq!(target.0.id, 3);
        }
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn ordinary_grab_collector_retains_stopped_identity_without_predicting_a_contact() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::spot_dodge::{contact, Context, SpotDodge};
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::CATCH;
    enemy.frame = 5.;
    enemy.position[0] = -5.;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let context = Context {
        object: 1, status: own.status, situation: own.situation, motion: 1, frame: 0.,
        rate: 1., stopped: false, can_spot_dodge: true, position: [0.; 2], velocity: [0.; 2],
    };
    let mut policy = SpotDodge::default();
    let reads = source_reads();
    let targets = unsafe { observations::grab_targets(&reads, own.object(), 1, Default::default()) };
    let observed = targets[0].expect("ordinary grab should be collected");
    let catalog = SEQUENCES.get_or_init(|| Mutex::new(SequenceLibrary::default()));
    let editing = catalog.lock().unwrap();
    let deferred = unsafe { observations::grab_targets(&reads, own.object(), 1, Default::default()) };
    drop(editing);
    assert_eq!(deferred[0].unwrap().reach, observed.reach);
    assert!(unsafe { observations::grab_targets(&reads, own.object(), 1, Default::default()) }[0].is_some());
    assert!(contact(context, observed).is_some(), "first={} last={} frame={} rate={} reach={} motion={} pos={:?}", observed.first, observed.last, observed.frame, observed.rate, observed.reach, observed.motion, observed.position);
    assert_ne!(policy.sample(true, context, targets).requested, 0);
    policy.mapped_dodge(0, 2);
    SOURCES.with(|sources| sources.borrow_mut()[0].stopped = true);
    let reads = source_reads();
    let frozen = unsafe { observations::grab_targets(&reads, own.object(), 1, Default::default()) };
    let target = frozen[0].expect("stopped grabs retain identity");
    assert_eq!(target.rate, 0.);
    assert!(contact(context, target).is_none());
    assert_ne!(policy.sample(true, context, frozen).owned, 0);
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        sources[0].stopped = false;
        sources[0].status = kirby_assist_core::fighters::native_states::status::SPECIAL_LW;
    });
    let reads = source_reads();
    assert!(unsafe { observations::grab_targets(&reads, own.object(), 1, Default::default()) }.iter().all(Option::is_none));
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn committed_follow_keeps_target_identity_without_a_running_hitstop_clock() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.stopped = true;
    enemy.velocity = [3., -2.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    for watch_events in [false, true] {
        let (_, followed) = unsafe {
            observations::rule_targets(
                &source_reads(),
                own.object(),
                1,
                observations::RuleTargetQuery {
                    follow: Some(2),
                    watch_shield_punish: false,
                    watch_events,
                    sequence_follow: true,
                },
            )
        };
        let followed = followed.unwrap();
        assert_eq!(followed.id, 2);
        assert_eq!(followed.velocity, [0.; 2]);
        let motion = followed.motion.unwrap();
        assert_eq!(motion.rate, 0.);
        assert_eq!(motion.remaining, None);
        assert_eq!(followed.actionable_in, None);
    }
}

#[test]
fn roll_read_observes_native_motion_and_recovery_on_the_first_poll() {
    use kirby_assist_core::fighters::native_states::status;
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::ESCAPE_F;
    enemy.motion = kirby_assist_core::shared::timing::motion_hash("escape_f");
    enemy.dodge_clocks = [4, 10];
    enemy.position = [15., 0., 0.];
    enemy.velocity = [-1.5, 0.25];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    for stopped in [false, true] {
        SOURCES.with(|sources| sources.borrow_mut()[0].stopped = stopped);
        let (targets, _) = unsafe { observations::rule_targets(
            &source_reads(), own.object(), 1, observations::RuleTargetQuery {
                follow: None, watch_shield_punish: false, watch_events: true, sequence_follow: false,
            },
        ) };
        let target = targets.into_iter().flatten().next().unwrap();
        assert_eq!(target.vulnerable_in, (!stopped).then_some(14.));
        assert_eq!(target.velocity, if stopped { [0.; 2] } else { [-1.5, 0.25] });
        assert_eq!(target.actionable_in.is_some(), !stopped);
    }
}

#[test]
fn native_reaction_collection_reports_each_configured_dodge_family() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (status, situation, event) in [
        (status::ESCAPE_F, situation::GROUND, 0),
        (status::PASSIVE_FB, situation::GROUND, 0),
        (status::DOWN_STAND_FB, situation::GROUND, 0),
        (status::ESCAPE, situation::GROUND, 1),
        (status::ESCAPE_AIR, situation::AIR, 2),
        (status::ESCAPE_AIR_SLIDE, situation::AIR, 2),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = status;
        enemy.situation = situation;
        enemy.position = [10., 0., 0.];
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let (targets, _) = unsafe { observations::rule_targets(
            &source_reads(), own.object(), 1, observations::RuleTargetQuery {
                follow: None, watch_shield_punish: false, watch_events: true, sequence_follow: false,
            },
        ) };
        let target = targets.into_iter().flatten().next().unwrap();
        assert_eq!(kirby_assist_core::policies::reaction_rules::simple_event_for_status(target.status), Some(event));
        assert_eq!(target.situation, situation);
    }
}

#[test]
fn posture_targets_the_side_after_an_imminent_cross_up() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.position = [2., 0., 0.];
    enemy.velocity = [-2., 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    assert_eq!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3.) }, Some([-4., 0.]));
    SOURCES.with(|sources| sources.borrow_mut()[0].stopped = true);
    assert_eq!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3.) }, Some([2., 0.]));
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    SOURCES.with(|sources| sources.borrow_mut()[0].body = Body::Measured(
        BodyBounds { origin: [-1., 4., 0.], dimensions: [1., 8., 1.] },
    ));
    assert_eq!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3.) }, Some([-1., 0.]));
    SOURCES.with(|sources| sources.borrow_mut()[0].body = Body::Unknown);
    assert!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3.) }.is_none());
}

fn counter_scan(own: &mut Actor) -> Option<kirby_assist_core::policies::counter::Threat> {
    counter_scan_with(&source_reads(), own)
}

fn counter_scan_with(reads: &frame::FrameReads, own: &mut Actor) -> Option<kirby_assist_core::policies::counter::Threat> {
    unsafe {
        counter::observe(
            reads,
            own.object(),
            1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA,
            Some(kirby_assist_core::policies::counter::Config {
                startup: 5.0,
                input_delay: 0.0,
                margin: 0.0,
                half_width: 6.0,
                height: 16.0,
                half_depth: 4.0,
            }),
            true,
        )
        .unwrap()
        .2
    }
}

#[test]
fn counter_observer_admits_only_final_airborne_hitstun_and_actionable_tumble() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    own.situation = situation::AIR;
    own.special_enabled = false;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::ATTACK_LW3;
    enemy.active = false;
    enemy.active = true;
    enemy.geometry.situation = situation::ATTACK_GROUND_MASK | situation::ATTACK_AIR_MASK;
    enemy.position[0] = 11.;
    enemy.velocity[0] = -1.;
    enemy.id = 0x1000_0002;
    enemy.motion = 0;
    enemy.frame = 0.;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    for state in [status::DAMAGE_AIR, status::DAMAGE_FLY, status::DAMAGE_FALL] {
        own.status = state;
        for remaining in [9., 1., 0., -1.] {
            own.reaction = remaining;
            assert!(
                counter_scan(&mut own).is_some(),
                "status {state}, remaining {remaining}"
            );
        }
        for remaining in [10., -20., f32::NAN, f32::INFINITY] {
            own.reaction = remaining;
            let reads = source_reads();
            assert!(unsafe {
                counter::observe(
                    &reads,
                    own.object(),
                    1,
                    kirby_assist_core::fighters::fighter_kinds::LUCINA,
                    Some(
                        kirby_assist_core::policies::counter::Config::for_fighter(
                            kirby_assist_core::fighters::fighter_kinds::LUCINA,
                            kirby_assist_core::fighters::fighter_tuning::Tuning::default(),
                        )
                        .unwrap(),
                    ),
                    true,
                )
            }
            .is_none());
        }
        own.reaction = 0.;
        own.stopped = true;
        assert!(counter_scan(&mut own).is_none());
        own.stopped = false;
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_adapter_damage_stop_preserves_receipts_and_releases_without_fresh_press() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::counter::{Config, Counter};
    use kirby_assist_core::fighters::{fighter_kinds::LUCINA, native_states::{situation, status}};
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    let mut own = Actor::new(1);
    own.situation = situation::AIR;
    own.special_enabled = false;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::ATTACK_LW3;
    enemy.active = false;
    enemy.active = true;
    enemy.geometry.situation = situation::ATTACK_GROUND_MASK | situation::ATTACK_AIR_MASK;
    enemy.position[0] = 11.;
    enemy.velocity[0] = -1.;
    enemy.id = 0x1000_0002;
    enemy.motion = 0;
    enemy.frame = 0.;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    let config = Config::for_fighter(LUCINA, Default::default()).unwrap();
    for state in [status::DAMAGE_AIR, status::DAMAGE_FLY, status::DAMAGE_FALL] {
        for releasing in [false, true] {
            own.status = state;
            own.reaction = 9.;
            own.stopped = false;
            let observe = |own: &mut Actor| unsafe {
                counter::observe(&source_reads(), own.object(), 1, LUCINA, Some(config), true)
            };
            let (config, context, threat) = observe(&mut own).unwrap();
            assert!(context.recovery_input && context.can_special);
            let mut policy = Counter::new();
            assert_eq!(policy.sample(true, Some(config), context, threat).requested, MAPPER_B);
            policy.mapped();
            if releasing {
                for tick in 0..64 {
                    policy.poll_receipt(tick);
                    if !policy.awaiting_receipt() { break; }
                }
                assert!(!policy.awaiting_receipt());
                assert!(policy.active(), "test hitstop before the release watchdog expires");
            }
            own.stopped = true;
            for _ in 0..3 {
                let (config, context, threat) = observe(&mut own).unwrap();
                assert!(context.recovery_input);
                assert!(!context.can_special);
                assert!(threat.is_none());
                assert_eq!(policy.sample(true, Some(config), context, threat), ControllerOutput::NONE);
                assert!(policy.active());
                assert_eq!(policy.awaiting_receipt(), !releasing);
                let mut fresh = Counter::new();
                assert_eq!(fresh.sample(true, Some(config), context, threat), ControllerOutput::NONE);
                assert!(!fresh.active());
            }
            own.stopped = false;
            let (config, context, threat) = observe(&mut own).unwrap();
            let resumed = policy.sample(true, Some(config), context, threat);
            assert_eq!(resumed.requested, 0);
            assert!(policy.active());
            if releasing {
                assert_ne!(resumed.owned, 0);
                policy.mapped_release();
                assert!(!policy.active());
            } else {
                own.status = status::SPECIAL_LW;
                own.frame = 0.;
                own.stopped = true;
                let (config, context, threat) = observe(&mut own).unwrap();
                assert_eq!(policy.sample(true, Some(config), context, threat), ControllerOutput::NONE);
                assert_eq!(policy.confirmed_target(), Some(0x1000_0002));
            }
            own.status = state;
            own.stopped = true;
            for remaining in [10., f32::NAN, f32::INFINITY] {
                own.reaction = remaining;
                assert!(observe(&mut own).is_none());
            }
            own.reaction = 0.;
            LINKS.with(|links| links.set(1));
            assert!(observe(&mut own).is_none());
            LINKS.with(|links| links.set(0));
            own.status = status::CAPTURE_WAIT;
            assert!(observe(&mut own).is_none());
        }
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_observer_does_not_turn_close_root_startup_into_contact() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    enemy.active = false;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut()[0].stopped = true);
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_prefers_observed_projectile_contact_to_a_close_startup_guess() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    enemy.active = false;
    let active = kirby_assist_core::fighters::fighter_data::fighter(enemy.kind)
        .unwrap().move_for_motion(enemy.motion).unwrap().active[0];
    enemy.frame = f32::from(active.first) - 1.;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    assert!(counter_scan(&mut own).is_none());

    let mut shot = Box::new(Actor::new(0x1000_0003));
    shot.geometry.power = 5.;
    shot.position[0] = 12.;
    shot.velocity[0] = -1.;
    SOURCES.with(|sources| sources.borrow_mut().push(shot));
    let measured = counter_scan(&mut own).unwrap();
    assert_eq!(measured.id, 0x1000_0003);
    assert!(measured.in_frames > 0.);
}

#[test]
fn counter_observer_waits_for_native_geometry_even_inside_startup_horizon() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::counter::Counter;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.kind = kirby_assist_core::fighters::fighter_kinds::YOSHI;
    enemy.status = status::ATTACK_AIR;
    enemy.motion = kirby_assist_core::shared::timing::motion_hash("attack_air_f");
    enemy.frame = 0.;
    enemy.position[0] = 12.;
    enemy.active = false;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    let config = kirby_assist_core::policies::counter::Config {
        startup: 5.,
        input_delay: 0.,
        margin: 0.,
        half_width: 6.,
        height: 16.,
        half_depth: 4.,
    };
    let mut policy = Counter::new();
    let first_active = kirby_assist_core::fighters::fighter_data::fighter(
        kirby_assist_core::fighters::fighter_kinds::YOSHI,
    )
    .unwrap()
    .move_for_motion(kirby_assist_core::shared::timing::motion_hash(
        "attack_air_f",
    ))
    .unwrap()
    .active[0]
        .first;
    for (frame, expected) in [
        (0., false),
        (f32::from(first_active) - config.horizon() - 1., false),
        (f32::from(first_active) - config.horizon(), false),
    ] {
        SOURCES.with(|s| s.borrow_mut()[0].frame = frame);
        let reads = source_reads();
        let (_, context, threat) = unsafe {
            counter::observe(
                &reads,
                own.object(),
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                Some(config),
                true,
            )
            .unwrap()
        };
        assert_eq!(threat.is_some(), expected, "enemy frame {frame}");
        assert_eq!(
            policy.sample(true, Some(config), context, threat).requested,
            if expected { MAPPER_B } else { 0 }
        );
    }
    SOURCES.with(|s| s.borrow_mut()[0].position[0] = 60.);
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_observer_does_not_expire_frozen_active_geometry() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.special_enabled = true;
    own.velocity[0] = 1.0;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    enemy.geometry.power = 5.0;
    enemy.position[0] = 12.0;
    enemy.stopped = true;
    let data = kirby_assist_core::fighters::fighter_data::fighter(
        kirby_assist_core::fighters::fighter_kinds::KIRBY,
    )
    .unwrap()
    .move_for_motion(enemy.motion)
    .unwrap();
    enemy.frame = f32::from(data.active[0].last);
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert_eq!(counter_scan(&mut own).unwrap().in_frames, 4.0);
    SOURCES.with(|s| s.borrow_mut()[0].stopped = false);
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_observer_forecasts_final_active_frame_for_ground_and_air() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    for where_ in [situation::GROUND, situation::AIR] {
        let mut own = Actor::new(1);
        own.situation = where_;
        own.special_enabled = true;
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
        enemy.geometry.power = 5.0;
        enemy.geometry.situation = situation::ATTACK_GROUND_MASK | situation::ATTACK_AIR_MASK;
        enemy.position[0] = 8.5;
        enemy.velocity[0] = -1.0;
        let data = kirby_assist_core::fighters::fighter_data::fighter(
            kirby_assist_core::fighters::fighter_kinds::KIRBY,
        )
        .unwrap()
        .move_for_motion(enemy.motion)
        .unwrap();
        enemy.frame = f32::from(data.active[0].last);
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        let contact = counter_scan(&mut own).unwrap().in_frames;
        assert!(
            (contact - 0.5).abs() < 0.001,
            "situation {where_}: {contact}"
        );
        SOURCES.with(|s| s.borrow_mut().clear());
    }
}

#[test]
fn counter_rejects_forced_states_and_capture_without_safety() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    for invalid in [
        status::DAMAGE,
        status::CAPTURE_WAIT,
        status::REBIRTH,
        status::WAIT,
    ] {
        let mut own = Actor::new(1);
        own.status = invalid;
        own.special_enabled = true;
        own.guard_enabled = true;
        LINKS.with(|links| links.set(if invalid == status::WAIT { 1 } else { 0 }));
        let reads = source_reads();
        let observed = unsafe {
            counter::observe(
                &reads,
                own.object(),
                1,
                kirby_assist_core::fighters::fighter_kinds::LUCINA,
                kirby_assist_core::policies::counter::Config::for_fighter(
                    kirby_assist_core::fighters::fighter_kinds::LUCINA,
                    kirby_assist_core::fighters::fighter_tuning::Tuning::default(),
                ),
                true,
            )
        };
        assert!(observed.is_none(), "status {invalid}");
    }
    LINKS.with(|links| links.set(0));
}

#[test]
fn final_nine_airborne_hitstun_buffers_fresh_bucket() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::game_and_watch::Config;
    use kirby_assist_core::fighters::game_and_watch::Reflector;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    let mut own = Actor::new(1);
    own.kind = kirby_assist_core::fighters::fighter_kinds::MR_GAME_AND_WATCH;
    own.situation = situation::AIR;
    own.status = status::DAMAGE_FLY;
    let mut shot = Box::new(Actor::new(0x10000002));
    shot.geometry.power = 5.0;
    shot.geometry.reflectable = 1;
    shot.geometry.situation = situation::ATTACK_AIR_MASK;
    SOURCES.with(|s| *s.borrow_mut() = vec![shot]);
    let mut tuning = kirby_assist_core::fighters::fighter_tuning::Tuning::default();
    tuning.set("reflect_default", "true").unwrap();
    let config = Config::for_fighter(own.kind, tuning).unwrap();

    for (remaining, expected) in [
        (10.0, false),
        (9.0, true),
        (8.0, true),
        (0.0, true),
        (f32::NAN, false),
    ] {
        own.reaction = remaining;
        let reads = source_reads();
        let observed = unsafe {
            reflect::observe(&reads, own.object(), 1, own.kind, Some(config), None, true)
        };
        assert_eq!(observed.is_some(), expected);
        if let Some((config, context, contact)) = observed {
            assert!(context.can_special);
            assert_eq!(
                Reflector::new()
                    .sample(true, Some(config), context, contact)
                    .requested,
                MAPPER_B
            );
        }
    }
    own.reaction = 9.0;
    for (state, where_, stopped, linked) in [
        (status::DAMAGE_FLY, situation::AIR, true, false),
        (status::DAMAGE_FLY, situation::AIR, false, true),
        (status::DAMAGE_FLY, situation::GROUND, false, false),
        (status::CAPTURE_WAIT, situation::AIR, false, false),
        (status::DAMAGE_SLEEP_START, situation::AIR, false, false),
    ] {
        own.status = state;
        own.situation = where_;
        own.stopped = stopped;
        LINKS.with(|links| links.set(u32::from(linked)));
        let reads = source_reads();
        let observed = unsafe {
            reflect::observe(&reads, own.object(), 1, own.kind, Some(config), None, true)
        };
        assert!(observed.is_none());
    }
    LINKS.with(|links| links.set(0));
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn guard_forecast_does_not_translate_a_hitbox_past_known_active_expiry() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    let mut own = Actor::new(1);
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let motion = kirby_assist_core::shared::timing::motion_hash("attack_lw3");
    let last = kirby_assist_core::fighters::fighter_data::fighter(kind)
        .unwrap()
        .move_for_motion(motion)
        .unwrap()
        .last_active()
        .unwrap() as f32;
    for (at, expected) in [(last + 0.5, false), (last - 4., true)] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.motion = motion;
        enemy.frame = at;
        enemy.geometry.x = 12.;
        enemy.geometry.y = 8.;
        enemy.velocity = [-1., 0.];
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        assert_eq!(
            unsafe {
                observations::incoming_fighter_attack(
                    &source_reads(),
                    own.object(),
                    1,
                    [0.; 2],
                    [0.; 2],
                    Envelope::default(),
                )
            },
            expected
        );
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn guard_bounds_ganondorf_down_tilt_on_its_first_observed_active_frame() {
    use kirby_assist_core::fighters::{fighter_kinds::GANONDORF, native_states::status};
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    use kirby_assist_core::shared::timing::motion_hash;

    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (frame_number, expected) in [(8., true), (9., false)] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.kind = GANONDORF;
        enemy.status = status::ATTACK_LW3;
        enemy.motion = motion_hash("attack_lw3");
        enemy.frame = frame_number;
        enemy.geometry.x = 12.;
        enemy.geometry.y = 8.;
        enemy.velocity = [-1., 0.];
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let incoming = unsafe {
            observations::incoming_fighter_attack(
                &source_reads(),
                own.object(),
                1,
                [0.; 2],
                [0.; 2],
                Envelope::default(),
            )
        };
        assert_eq!(incoming, expected, "motion frame {frame_number}");
    }
}

#[test]
fn guard_and_counter_agree_on_damaging_contact_and_ignore_invalid_power() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    let mut own = Actor::new(1);
    own.special_enabled = true;
    for power in [0., -1., f32::NAN, f32::INFINITY, 3.] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
        enemy.geometry.power = power;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        let result = unsafe {
            observations::incoming_fighter_assessment(
                &source_reads(), own.object(), 1, [0.; 2], [0.; 2], Envelope::default(),
            )
        };
        assert_eq!(result.imminent(1.), power == 3., "power={power}");
        assert_eq!(counter_scan(&mut own).is_some(), power == 3., "power={power}");
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn nearby_hitboxes_use_geometry_and_situation_instead_of_root_or_startup() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    let mut own = Actor::new(1);
    for id in [2, 0x10000002, 0x40000002] {
        for (offset, mask, expected) in [
            ([0., 8., 0.], situation::ATTACK_GROUND_MASK, true),
            ([0., 8., 50.], situation::ATTACK_GROUND_MASK, false),
            ([0., 80., 0.], situation::ATTACK_GROUND_MASK, false),
            ([0., 8., 0.], situation::ATTACK_AIR_MASK, false),
        ] {
            let mut enemy = Box::new(Actor::new(id));
            // Isolate active geometry from the independent catalog startup warning.
            enemy.motion = 0;
            enemy.geometry.x = offset[0];
            enemy.geometry.y = offset[1];
            enemy.geometry.z = offset[2];
            enemy.geometry.situation = mask;
            SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
            assert_eq!(
                unsafe {
                    observations::incoming_fighter_attack(
                        &source_reads(),
                        own.object(),
                        1,
                        [0.; 2],
                        [0.; 2],
                        Envelope::default(),
                    )
                },
                expected,
                "source={id:#x} offset={offset:?} mask={mask}"
            );
        }
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn distant_roots_do_not_hide_disjoint_fighter_weapon_or_item_hitboxes() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for id in [2, 0x10000002, 0x40000002] {
        let mut enemy = Box::new(Actor::new(id));
        enemy.position[0] = 200.;
        enemy.geometry.x = -200.;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        assert!(unsafe {
            observations::incoming_fighter_attack(
                &source_reads(),
                own.object(),
                1,
                [0.; 2],
                [0.; 2],
                kirby_assist_core::policies::autopilot_guard::Envelope::default(),
            )
        });
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn incoming_assessment_retains_source_geometry_and_warning_provenance() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::{Envelope, IncomingAssessment};
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    for (active, offset, motion, status, expected) in [
        (true, 0., 0, status::WAIT, 0),
        // A catalog/side-special root warning cannot overwrite an observed miss.
        (true, 80., kirby_assist_core::shared::timing::motion_hash("attack_lw3"), status::SPECIAL_S, 1),
        (true, f32::NAN, 0, status::WAIT, 2),
        (false, 0., kirby_assist_core::shared::timing::motion_hash("attack_lw3"), status::WAIT, 3),
        (false, 0., 0, status::SPECIAL_S, 4),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.active = active;
        enemy.geometry.y = offset + 8.;
        enemy.motion = motion;
        enemy.status = status;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        let reads = source_reads();
        let assessment = unsafe {
            observations::incoming_fighter_assessment(
                &reads, own.object(), 1, [0.; 2], [0.; 2], Envelope::default(),
            )
        };
        assert_eq!(assessment.source(), (expected != 4).then_some(2));
        assert_eq!(assessment.imminent(3.), expected == 0);
        match expected {
            0 => {
                assert!(matches!(assessment, IncomingAssessment::ObservedGeometry { hit: true, time: Some(0.), .. }));
                assert!(assessment.contact().is_some());
            }
            1 => assert!(matches!(assessment, IncomingAssessment::ObservedGeometry { hit: false, time: None, .. })),
            2 => {
                assert!(matches!(assessment, IncomingAssessment::WarningOnly { requires_guard: true, .. }));
                assert!(assessment.contact().is_none());
            }
            3 => assert!(matches!(assessment, IncomingAssessment::CatalogEstimate { .. })),
            _ => assert_eq!(assessment, IncomingAssessment::Clear),
        }
        assert_eq!(unsafe {
            observations::incoming_fighter_attack(
                &reads, own.object(), 1, [0.; 2], [0.; 2], Envelope::default(),
            )
        }, assessment.requires_guard());
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn typed_guard_cache_preserves_evidence_for_boolean_consumers_without_rescanning() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::{Envelope, IncomingAssessment};
    let reads = frame::FrameReads::default();
    let evidence = IncomingAssessment::ObservedGeometry { source: Some(2), time: Some(3.), hit: true };
    assert_eq!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || evidence), evidence);
    assert!(reads.guard_threat(1, [0.; 2], [0.; 2], Envelope::default(), || panic!("cached boolean must not rescan")));
    assert_eq!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || panic!("cached evidence must not rescan")), evidence);
}

#[test]
fn repeated_guard_consumers_share_one_scan_but_changed_inputs_refresh_it() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    let reads = frame::FrameReads::default();
    let calls = std::cell::Cell::new(0);
    let scan = || { calls.set(calls.get() + 1); true };
    assert!(reads.guard_threat(1, [0.; 2], [0.; 2], Envelope::default(), scan));
    assert!(reads.guard_threat(1, [0.; 2], [0.; 2], Envelope::default(), scan));
    assert_eq!(calls.get(), 1);
    assert!(reads.guard_threat(1, [1., 0.], [0.; 2], Envelope::default(), scan));
    assert!(reads.guard_threat(1, [1., 0.], [0.; 2],
        Envelope { forecast: 2., ..Envelope::default() }, scan));
    assert_eq!(calls.get(), 3);
    let next = frame::FrameReads::default();
    assert!(next.guard_threat(1, [0.; 2], [0.; 2], Envelope::default(), scan));
    assert_eq!(calls.get(), 4);
}

#[test]
fn harmless_hitboxes_cannot_exhaust_guard_scan_and_latch_shield() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    SOURCES.with(|sources| {
        *sources.borrow_mut() = (2..20)
            .map(|id| {
                let mut enemy = Box::new(Actor::new(id));
                enemy.position = [200., 100., 0.];
                enemy.motion = 0;
                enemy.status = kirby_assist_core::fighters::native_states::status::WAIT;
                enemy
            })
            .collect();
    });
    assert!(!unsafe {
        observations::incoming_fighter_attack(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    });
}

#[test]
fn distant_unavailable_geometry_does_not_create_a_stage_wide_guard_warning() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.position = [200., 100., 0.];
    enemy.geometry.x = f32::NAN;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(!unsafe {
        observations::incoming_fighter_attack(
            &source_reads(), own.object(), 1, [0.; 2], [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    });
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn unavailable_active_geometry_preserves_conservative_guard_warning() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.geometry.x = f32::NAN;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(unsafe {
        observations::incoming_fighter_attack(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    });
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn misaligned_attack_geometry_is_uncertainty_not_a_native_read() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    SOURCES.with(|s| *s.borrow_mut() = vec![Box::new(Actor::new(2))]);
    MISALIGNED_GEOMETRY.with(|flag| flag.set(true));
    let threat = unsafe {
        observations::incoming_fighter_attack(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    };
    MISALIGNED_GEOMETRY.with(|flag| flag.set(false));
    SOURCES.with(|s| s.borrow_mut().clear());
    assert!(threat);
}

#[test]
fn misaligned_attack_accessor_is_rejected_before_identity_and_module_reads() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    SOURCES.with(|s| *s.borrow_mut() = vec![Box::new(Actor::new(2))]);
    MISALIGNED_ACCESSOR.with(|flag| flag.set(true));
    let threat = unsafe {
        observations::incoming_fighter_attack(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    };
    MISALIGNED_ACCESSOR.with(|flag| flag.set(false));
    SOURCES.with(|s| s.borrow_mut().clear());
    assert!(!threat);
}

#[test]
fn stopped_defender_does_not_project_reserved_kinetic_speed() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.stopped = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.position[0] = 50.;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(!unsafe {
        observations::incoming_fighter_attack(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [8., 0.],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    });
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn attack_geometry_is_copied_before_the_next_native_call() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    SOURCES.with(|s| *s.borrow_mut() = vec![Box::new(Actor::new(2))]);
    INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.set(true));
    let threat = unsafe {
        observations::incoming_fighter_attack(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    };
    INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.set(false));
    SOURCES.with(|s| s.borrow_mut().clear());
    assert!(threat);
}

#[test]
fn only_moving_fighters_use_fighter_startup_tables() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    let mut own = Actor::new(1);
    for (id, stopped, expected) in [
        (2, false, true),
        (2, true, false),
        (0x10000002, false, false),
        (0x40000002, false, false),
    ] {
        let mut enemy = Box::new(Actor::new(id));
        enemy.active = false;
        enemy.stopped = stopped;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        assert_eq!(
            unsafe {
                observations::incoming_fighter_attack(
                    &source_reads(),
                    own.object(),
                    1,
                    [0.; 2],
                    [0.; 2],
                    Envelope::default(),
                )
            },
            expected
        );
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn stopped_projectile_keeps_current_geometry_without_projecting_frozen_speed() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    let mut own = Actor::new(1);
    for (x, stopped, expected) in [(50., false, true), (50., true, false), (0., true, true)] {
        let mut enemy = Box::new(Actor::new(0x10000002));
        enemy.position[0] = x;
        enemy.velocity[0] = -8.;
        enemy.stopped = stopped;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        assert_eq!(
            unsafe {
                observations::incoming_fighter_attack(
                    &source_reads(),
                    own.object(),
                    1,
                    [0.; 2],
                    [0.; 2],
                    Envelope::default(),
                )
            },
            expected
        );
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn unknown_defender_bounds_or_unsupported_attack_size_cannot_prove_a_guard_gap() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::Envelope;
    for scenario in 0..8 {
        let mut own = Actor::new(1);
        let mut enemy = Box::new(Actor::new(0x10000002));
        enemy.position[0] = 200.;
        match scenario {
            0 => own.scale = 0.,
            1 => own.scale = f32::NAN,
            2 => own.scale = 11.,
            3 => own.position[2] = f32::NAN,
            4 => own.position[0] = f32::NAN,
            5 => { enemy.geometry.size = 101.; enemy.position[0] = 10.; },
            6 => own.scale = 0.5,
            _ => own.scale = 2.,
        }
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        let position = [own.position[0], own.position[1]];
        assert_eq!(
            unsafe {
                observations::incoming_fighter_attack(
                    &source_reads(),
                    own.object(),
                    1,
                    position,
                    [0.; 2],
                    Envelope::default(),
                )
            },
            scenario < 6,
            "scenario {scenario}"
        );
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn ordinary_combat_states_never_enter_native_tech_prediction() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    for current in [status::WAIT, status::ATTACK_LW3, status::ATTACK_AIR, status::SPECIAL_N] {
        own.status = current;
        let assessment = assess_native_tech(&mut own, Default::default());
        assert_eq!(assessment.reason, "not_tech_status");
        assert_eq!(assessment.contact_in, None);
    }
}

#[test]
fn ordinary_air_damage_tracks_recovery_without_tech_guard_feedback() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_AIR;
    own.guard = 1 << 0x3;
    for remaining in [10., 9., 5., 15.] {
        own.reaction = remaining;
        let feedback = unsafe { tech::input_feedback(own.object(), own.status) };
        assert_eq!(feedback, (false, Some(remaining)));
    }
}

#[test]
fn native_tech_feedback_retains_delivery_and_advances_frozen_pose_lockout() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::survival::tech_input::TechContext;
    use kirby_assist_core::shared::survival::tech_input::TechInput;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position[1] = 2.;
    own.velocity[1] = -2.;
    let mut input = TechInput::default();
    let sample = |input: &mut TechInput, own: &mut Actor| {
        let assessment = unsafe {
            tech::assess_tech(
                &source_reads(),
                own.object(),
                true,
                5.,
                1.,
                false,
                kirby_assist_core::shared::survival::tech_prediction::Body::default(),
                &mut Default::default(),
            )
        };
        let (guard, reaction) = unsafe { tech::input_feedback(own.object(), own.status) };
        input.sample_with_native_delivery(
            true,
            true,
            2,
            TechContext {
                object: 1,
                status: own.status,
                motion: 1,
                frame: 0.,
                rate: 0.,
                stopped: false,
                remaining_stop: 0,
                contact_in: assessment.contact_in,
                input_delay: tech::TECH_INPUT_DELAY_FRAMES,
                previous_guard: false,
                prepare_guard: assessment.contact_in.is_some(),
            },
            reaction,
            12,
            guard,
        )
    };
    assert!(sample(&mut input, &mut own).press);
    input.mapped_press();
    for _ in 0..10 {
        assert!(sample(&mut input, &mut own).press);
    }
    own.guard = 1 << 0x10;
    assert!(!sample(&mut input, &mut own).press);
    own.guard = 0;
    own.reaction -= 1.;
    assert!(!sample(&mut input, &mut own).press);
    own.reaction -= 1.;
    assert!(sample(&mut input, &mut own).press);
    own.air_escape = true;
    assert!(!sample(&mut input, &mut own).press);
    own.air_escape = false;
    own.passive_disabled = true;
    assert!(!sample(&mut input, &mut own).press);
}

#[test]
fn native_tech_forecast_sweeps_narrow_platforms_and_rejects_disabled_floor() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::survival::tech_prediction::Body;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position = [0., 10., 0.];
    own.velocity = [5., -2.];
    own.narrow_platform = true;
    assert!(assess_native_tech(&mut own, Body::default())
        .contact_in
        .is_some());
    own.floor_enabled = false;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
    own.narrow_platform = false;
    own.position = [0., 2., 0.];
    own.velocity = [0., -2.];
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
}

#[test]
fn tech_probes_use_observed_fighter_scale() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::shared::survival::tech_prediction::Body;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position = [7., 10., 0.];
    own.velocity = [0., -2.];
    own.narrow_platform = true;
    assert!(assess_native_tech(&mut own, Body::default()).contact_in.is_none());
    own.scale = 2.;
    assert!(assess_native_tech(&mut own, Body::default()).contact_in.is_some());
}

#[test]
fn fighter_air_parameter_cache_keeps_objects_regimes_and_observations_separate() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    FIGHTER_PARAM_READS.with(|count| count.set(0));
    let reads = frame::FrameReads::default();
    let normal = unsafe { reads.air_physics(own.object(), false) }.unwrap();
    let steep = unsafe { reads.air_physics(own.object(), true) }.unwrap();
    assert_ne!(normal, steep);
    assert_eq!(unsafe { reads.air_physics(own.object(), false) }, Some(normal));
    assert_eq!(unsafe { reads.air_physics(enemy.object(), false) }, Some(normal));
    assert_eq!(FIGHTER_PARAM_READS.with(std::cell::Cell::get), 6);
    let next = frame::FrameReads::default();
    assert_eq!(unsafe { next.air_physics(own.object(), false) }, Some(normal));
    assert_eq!(FIGHTER_PARAM_READS.with(std::cell::Cell::get), 8);
}

#[test]
fn native_floor_contact_and_airborne_forecast_share_guard_delivery_without_mode_holds() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::survival::tech_input::TechContext;
    use kirby_assist_core::shared::survival::tech_input::TechInput;
    use kirby_assist_core::shared::survival::tech_prediction::Body;
    for where_ in [situation::GROUND, situation::AIR] {
        let mut own = Actor::new(1);
        own.status = status::DAMAGE_FLY;
        own.situation = where_;
        own.position[1] = 2.;
        own.velocity[1] = -2.;
        let assessment = assess_native_tech(&mut own, Body::default());
        assert!(assessment.contact_in.is_some());
        if where_ == situation::GROUND {
            assert_eq!(assessment.contact_in, Some(0.));
        }
        let context = TechContext {
            object: 1,
            status: own.status,
            motion: own.motion,
            frame: own.frame,
            rate: 1.,
            stopped: false,
            remaining_stop: 0,
            contact_in: assessment.contact_in,
            input_delay: tech::TECH_INPUT_DELAY_FRAMES,
            previous_guard: false,
            prepare_guard: true,
        };
        let mut input = TechInput::default();
        let sample = |input: &mut TechInput, own: &mut Actor| {
            let (guard, reaction) = unsafe { tech::input_feedback(own.object(), own.status) };
            input.sample_with_native_delivery(true, true, 28, context, reaction, 12, guard)
        };
        assert!(sample(&mut input, &mut own).press);
        input.mapped_press();
        assert!(sample(&mut input, &mut own).press);
        own.guard = 1 << 0x3;
        assert!(!sample(&mut input, &mut own).press);
        own.air_escape = true;
        assert_eq!(
            assess_native_tech(&mut own, Body::default()).contact_in,
            None
        );
        own.air_escape = false;
        own.passive_disabled = true;
        assert_eq!(
            assess_native_tech(&mut own, Body::default()).contact_in,
            None
        );
        own.passive_disabled = false;
        own.status = status::FALL;
        assert_eq!(
            assess_native_tech(&mut own, Body::default()).contact_in,
            None
        );
    }
}

#[test]
fn native_hitstop_forecast_includes_frozen_frames_before_contact() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position[1] = 2.;
    own.velocity[1] = -2.;
    let assess = |own: &mut Actor| unsafe {
        let stopped = own.stopped;
        tech::assess_tech(
            &source_reads(),
            own.object(),
            true,
            5.,
            1.,
            stopped,
            kirby_assist_core::shared::survival::tech_prediction::Body::default(),
            &mut Default::default(),
        )
    };
    let moving = assess(&mut own).contact_in.unwrap();
    own.stopped = true;
    own.remaining_stop = 5;
    assert_eq!(assess(&mut own).contact_in, Some(moving + 5.));
    own.remaining_stop = 20;
    assert_eq!(assess(&mut own).contact_in, None);
}
fn assess_native_tech(
    own: &mut Actor,
    body: kirby_assist_core::shared::survival::tech_prediction::Body,
) -> tech::TechAssessment {
    unsafe {
        let stopped = own.stopped;
        tech::assess_tech(
            &source_reads(),
            own.object(),
            true,
            5.,
            1.,
            stopped,
            body,
            &mut Default::default(),
        )
    }
}

#[test]
fn capture_states_do_not_request_tech() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    for kind in [status::CATCHED_GANON, status::CATCHED_AIR_END_GANON,
        status::CATCHED_AIR_GANON, status::CATCHED_AIR_FALL_GANON] {
        own.status = kind;
        assert!(assess_native_tech(&mut own, Default::default()).contact_in.is_none());
    }
}

#[test]
fn native_tech_forecast_uses_resolved_tuned_body_and_rejects_invalid_geometry() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::fighter_tuning::Tuning;
    use kirby_assist_core::fighters::fighter_tuning::TECH_FLOOR_ORIGIN;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::survival::tech_prediction::Body;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position[1] = 7.;
    own.velocity[1] = -2.;
    let mut tuning = Tuning::default();
    let default_contact = assess_native_tech(&mut own, tuning.tech_body())
        .contact_in
        .unwrap();
    tuning.0[TECH_FLOOR_ORIGIN] = Some(4.);
    let tuned_contact = assess_native_tech(&mut own, tuning.tech_body())
        .contact_in
        .unwrap();
    assert!(tuned_contact > default_contact);
    assert_eq!(
        assess_native_tech(
            &mut own,
            Body {
                floor_origin: f32::NAN,
                ..Body::default()
            }
        )
        .contact_in,
        None
    );
}

#[test]
fn native_tech_takeover_only_releases_guard_when_configured() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::survival::tech_input::TechContext;
    use kirby_assist_core::shared::survival::tech_input::TechInput;
    use kirby_assist_core::shared::survival::tech_prediction::Body;
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position[1] = 2.;
    own.velocity[1] = -2.;
    let assessment = assess_native_tech(&mut own, Body::default());
    for takeover in [false, true] {
        let mut input = TechInput::default();
        let output = input.sample_with_native_delivery(
            true,
            takeover,
            2,
            TechContext {
                object: 1,
                status: own.status,
                motion: 1,
                frame: 0.,
                rate: 1.,
                stopped: false,
                remaining_stop: 0,
                contact_in: assessment.contact_in,
                input_delay: 1.,
                previous_guard: true,
                prepare_guard: true,
            },
            Some(60.),
            12,
            true,
        );
        assert!(!output.press);
        assert_eq!(output.owns_guard, takeover);
        let mut input = TechInput::default();
        let output = input.sample_with_native_delivery(
            true,
            takeover,
            2,
            TechContext {
                object: 1,
                status: own.status,
                motion: 1,
                frame: 0.,
                rate: 1.,
                stopped: false,
                remaining_stop: 0,
                contact_in: assessment.contact_in,
                input_delay: 1.,
                previous_guard: false,
                prepare_guard: true,
            },
            Some(60.),
            12,
            false,
        );
        assert!(output.press);
        assert_eq!(output.owns_guard, takeover);
    }
}

#[test]
fn stopped_ledge_opponent_freezes_copied_clock_and_air_projection() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::CLIFF_JUMP3;
    enemy.situation = situation::AIR;
    enemy.velocity = [2., -1.];
    enemy.frame = 10.;
    enemy.stopped = true;
    let native_motion = enemy.motion;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let stopped = unsafe {
        observations::nearest_ledge_opponent(&source_reads(), own.object(), 1, Default::default())
    }.unwrap();
    assert_eq!(stopped.velocity, [0.; 2]);
    let motion = stopped.motion.unwrap();
    assert_eq!((motion.kind, motion.frame, motion.rate), (native_motion, 10., 0.));
    assert!(motion.remaining.is_none());
    assert!(stopped.air_physics.is_none());
    assert!(stopped.actionable_in.is_none());
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        let native = &mut sources[0];
        assert_eq!((native.motion, native.frame, native.velocity), (native_motion, 10., [2., -1.]));
        native.stopped = false;
    });
    let resumed = unsafe {
        observations::nearest_ledge_opponent(&source_reads(), own.object(), 1, Default::default())
    }.unwrap();
    assert_eq!(resumed.velocity, [2., -1.]);
    assert_eq!(resumed.motion.unwrap().rate, 1.);
    assert!(resumed.air_physics.is_some());
    assert!(resumed.actionable_in.is_some());
}

#[test]
fn real_frame_cache_keeps_sixteen_actor_roster_copies_scoped_to_one_observation() {
    let _fixture = observation_test();
    let roster = std::array::from_fn(|i| Some(i as u32));
    STATE.lock().unwrap().session_route.ledge_roster = Some((roster, 1));
    let reads = frame::FrameReads::default();
    assert_eq!(reads.roster(), Some(roster));
    STATE.lock().unwrap().session_route.ledge_roster = None;
    assert_eq!(reads.roster(), Some(roster));
    assert_eq!(frame::FrameReads::default().roster(), None);
    assert_eq!(reads.known_statuses(), [None; 16]);
}

#[test]
fn reader_snapshot_supplies_roster_and_clocks_before_policy_reads() {
    let _fixture = observation_test();
    let stale_roster = std::array::from_fn(|i| (i == 0).then_some(99));
    STATE.lock().unwrap().session_route.ledge_roster = Some((stale_roster, 1));
    let reads = frame::FrameReads::default();
    assert_eq!(reads.roster(), Some(stale_roster));
    let fighter = sampling::FighterSample {
        id: 1,
        kind: 0,
        team: 0,
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        previous_status: 0,
        situation: 0,
        motion: 1,
        frame: 2.,
        rate: 1.,
        position: [0.; 2],
        facing: 1.,
        velocity: [0.; 2],
        damage: 0.,
        stopped: false,
        damage_stop: false,
        capture: false,
        capture_links: [false; 2],
        hitstop: None,
        reaction: None,
        shield_stun: None,
        additional: sampling::AdditionalFighterFacts {
            readiness: sampling::NativeReadiness { status_changing: Some(false), ..Default::default() },
            ..Default::default()
        },
        stocks: None,
    };
    let mut sample = sampling::MatchSample {
        generation: 1,
        update: 1,
        captured: std::time::Instant::now(),
        local: 1,
        context: Default::default(), stage_id: None,
        roster_ids: std::array::from_fn(|i| match i {
            0 => Some(1),
            1 => Some(2),
            _ => None,
        }),
        fighters: [None; 16],
    };
    sample.fighters[0] = Some(fighter);
    sample.fighters[1] = Some(sampling::FighterSample {
        id: 2,
        team: 1,
        stopped: true,
        ..fighter
    });
    assert!(sample.opponent_clock(None).is_none());
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let mut roster = [None; 16];
    roster[0] = Some(1);
    roster[1] = Some(2);
    assert_eq!(
        reads.roster(),
        Some(roster),
        "reader identities replace memoized legacy roster"
    );
    let statuses = reads.known_statuses();
    assert_eq!(statuses[0], Some((1, fighter.status)));
    assert_eq!(statuses[1], Some((2, fighter.status)));
    assert!(
        reads.known_guard_clock(1, Some(2)).is_none(),
        "stopped opponents cannot advance guard tails"
    );
    sample.fighters[1].as_mut().unwrap().stopped = false;
    assert_eq!(sample.opponent_clock(None).unwrap().id, 2);
    for changing in [Some(true), None] {
        let mut partial = sample;
        partial.fighters[1].as_mut().unwrap().additional.readiness.status_changing = changing;
        CURRENT_SAMPLE.with(|current| current.set(Some(partial)));
        assert_eq!(reads.roster().unwrap()[1], None);
        assert!(reads.known_guard_clock(1, Some(2)).is_none());
        assert!(partial.opponent_clock(Some(2)).is_none());
        assert_eq!(reads.known_statuses()[1], Some((2, fighter.status)));
    }
    let mut incomplete_free_for_all = sample;
    incomplete_free_for_all.roster_ids[2] = Some(3);
    assert!(incomplete_free_for_all.opponent_clock(None).is_none());
    use kirby_assist_core::policies::grab_handoff::GrabHandoff;
    let own = kirby_assist_core::shared::observations::gameplay::GameplayContext {
        status: fighter.status,
        situation: fighter.situation,
        motion_kind: fighter.motion,
        motion_frame: fighter.frame,
        motion_rate: fighter.rate,
        ..Default::default()
    };
    assert!(incomplete_free_for_all.opponent_clock(Some(3)).is_none());
    let mut bound = GrabHandoff::new();
    bound.observe_native(true, Some(own));
    bound.mapped_for(0, None, Some(2), true, false, true);
    bound.mapped_for(1, None, Some(3), true, true, true);
    assert_eq!(bound.target(), Some(2));
    for frame in 0..=30 {
        let mut unrelated = sample.opponent_clock(Some(2)).unwrap();
        unrelated.id = 3;
        unrelated.motion.as_mut().unwrap().frame = frame as f32;
        bound.observe_enemy_progress(own, Some(unrelated));
    }
    assert!(bound.pending());
    let mut missing_clock = GrabHandoff::new();
    let mut duel_clock = GrabHandoff::new();
    for handoff in [&mut missing_clock, &mut duel_clock] {
        handoff.observe_native(true, Some(own));
        handoff.mapped(0, None, true, false, true);
        assert!(handoff.pending());
    }
    for update in 0..=30 {
        sample.fighters[1].as_mut().unwrap().frame = update as f32;
        incomplete_free_for_all.fighters[1] = sample.fighters[1];
        bound.observe_enemy_progress(own, incomplete_free_for_all.opponent_clock(bound.target()));
        missing_clock.observe_enemy_progress(own, incomplete_free_for_all.opponent_clock(None));
        duel_clock.observe_enemy_progress(own, sample.opponent_clock(None));
    }
    assert!(!bound.pending());
    assert_eq!(bound.target(), None);
    assert!(missing_clock.pending(), "missing third fighter cannot expire the receipt");
    assert!(!duel_clock.pending(), "legitimate duel progress still expires the receipt");
    sample.fighters[1].as_mut().unwrap().frame = 2.;
    let mut missing_local_identity = sample;
    missing_local_identity.roster_ids[0] = None;
    assert!(missing_local_identity.opponent_clock(None).is_none());
    let mut duplicate_identity = sample;
    duplicate_identity.roster_ids[0] = Some(2);
    assert!(duplicate_identity.opponent_clock(None).is_none());
    let mut reversed_duel = sample;
    reversed_duel.roster_ids.swap(0, 1);
    assert_eq!(reversed_duel.opponent_clock(None).unwrap().id, 2);
    let mut teammate = sample;
    teammate.fighters[1].as_mut().unwrap().team = fighter.team;
    assert!(teammate.opponent_clock(None).is_none());
    assert!(teammate.opponent_clock(Some(2)).is_none());
    let mut stopped = sample;
    stopped.fighters[0].as_mut().unwrap().stopped = true;
    assert!(stopped.opponent_clock(Some(2)).is_none());
    let mut duplicate = sample;
    duplicate.roster_ids[2] = Some(2);
    assert!(duplicate.opponent_clock(Some(2)).is_none());
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let (id, clock) = reads.known_guard_clock(1, Some(2)).unwrap();
    assert_eq!(id, 2);
    assert_eq!(
        (clock.motion, clock.frame, clock.rate, clock.stopped),
        (1, 2., 1., false)
    );

    for (status, motion, rate) in [
        (kirby_assist_core::fighters::native_states::status::GUARD, 1, 1.),
        (fighter.status, 0, 1.),
        (fighter.status, 1, f32::NAN),
    ] {
        sample.fighters[1] = Some(sampling::FighterSample {
            id: 2, team: 1, status, motion, rate, ..fighter
        });
        CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
        assert!(reads.known_guard_clock(1, Some(2)).is_none(),
            "a reused reader must not retain an old advancing clock");
    }
    let status = kirby_assist_core::fighters::native_states::status::REBIRTH;
    sample.fighters[1] = Some(sampling::FighterSample::identity_only(2, fighter.kind, status));
    sample.roster_ids[2] = Some(3);
    sample.fighters[2] = Some(sampling::FighterSample { id: 3, ..fighter });
    sample.roster_ids[3] = Some(4);
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let fresh = frame::FrameReads::default();
    assert_eq!(fresh.roster().unwrap()[..4], [Some(1), None, Some(3), None]);
    assert!(reads.known_statuses().contains(&Some((2, status))));
    assert!(reads.known_guard_clock(1, Some(2)).is_none());
    assert_eq!(fresh.known_guard_clock(1, Some(3)).unwrap().0, 3);
}

#[test]
fn baseline_facts_replace_lazy_native_values_without_surviving_the_lease() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut actor = Actor::new(1);
    actor.status = status::RUN;
    actor.position = [91., 92., 0.];
    let object = actor.object();
    let reads = frame::FrameReads::default();
    assert_eq!(unsafe { reads.status_kind(object) }, status::RUN);
    assert_eq!(unsafe { reads.pos_x(object) }, 91.);

    let mut fighter = sampling::FighterSample::identity_only(1, 0, status::WAIT);
    fighter.situation = situation::GROUND;
    fighter.previous_status = status::DASH;
    fighter.motion = 1;
    fighter.frame = 4.;
    fighter.rate = 0.5;
    fighter.position = [3., 7.];
    fighter.velocity = [-2., 1.];
    fighter.team = 17;
    fighter.facing = -1.;
    fighter.stopped = true;
    fighter.capture_links = [false, true];
    let mut sample = sampling::MatchSample {
        generation: 1, update: 1, captured: std::time::Instant::now(), local: 1,
        context: Default::default(), stage_id: None,
        roster_ids: std::array::from_fn(|i| (i == 0).then_some(1)),
        fighters: std::array::from_fn(|i| (i == 0).then_some(fighter)),
    };
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    // Baseline reads need no state lock and take precedence over cached native facts.
    let _state = STATE.lock().unwrap();
    unsafe {
        assert_eq!(reads.status_kind(object), status::WAIT);
        assert_eq!(reads.previous_status(object, 0), status::DASH);
        assert_eq!(reads.situation_kind(object), situation::GROUND);
        assert_eq!((reads.motion_kind(object), reads.motion_frame(object), reads.motion_rate(object)), (1, 4., 0.5));
        assert_eq!((reads.pos_x(object), reads.pos_y(object)), (3., 7.));
        assert_eq!((reads.speed_x(object), reads.speed_y(object)), (-2., 1.));
        assert_eq!((reads.team(object), reads.facing(object)), (17, -1.));
        assert!(reads.is_stop(object));
        assert!(reads.capture_link(object));
        assert!(reads.scale(object).is_nan(), "missing optional geometry stays unknown");
        assert!(reads.motion_end_frame(object).is_nan());
    }
    assert!(!reads.shield_available(1));
    for (current, ready) in [(0., false), (12., true)] {
        sample.fighters[0].as_mut().unwrap().additional.shield =
            Some(sampling::ShieldHealth { current, maximum: 50. });
        CURRENT_SAMPLE.with(|active| active.set(Some(sample)));
        assert_eq!(reads.shield_available(1), ready);
    }
    sample.fighters[0].as_mut().unwrap().status = status::DASH;
    sample.fighters[0].as_mut().unwrap().position[0] = 9.;
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    assert_eq!(unsafe { reads.status_kind(object) }, status::DASH);
    assert_eq!(unsafe { reads.pos_x(object) }, 9.);
    assert_eq!(reads.known_statuses()[0], Some((1, status::DASH)));
    CURRENT_SAMPLE.with(|current| current.set(None));
    assert_eq!(unsafe { reads.status_kind(object) }, status::RUN);
    assert_eq!(unsafe { reads.pos_x(object) }, 91.);
}

#[test]
fn capture_stop_link_is_protected_but_partner_tether_does_not_look_like_a_capture() {
    let _fixture = observation_test();
    for (links, captured) in [(0, false), (1, true), (1 << 2, true), (1 << 12, false)] {
        LINKS.with(|v| v.set(links));
        LINK_READS.with(|v| v.set(0));
        let mut header = [0u64, 1];
        let object = header.as_mut_ptr().cast::<game::Object>();
        let reads = frame::FrameReads::default();
        for _ in 0..100 {
            assert_eq!(unsafe { reads.capture_link(object) }, captured);
        }
        assert!(
            LINK_READS.with(|v| v.get()) <= 2,
            "same observation caches both capture-link checks"
        );
    }
}

#[export_name = "\u{1}_ZN3app7fighter20get_fighter_entry_idEj"]
unsafe extern "C" fn trip_entry_id(id: u32) -> i32 {
    id as i32 - 1
}

#[test]
fn trip_snapshot_requires_victim_attacker_match_as_well_as_global_hit() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    own.hit_now = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::SLIP;
    enemy.position = [8.0, 3.0, 0.0];
    enemy.attacker_entry = 7;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let snapshot = |own: &mut Actor| unsafe {
        let reads = if CURRENT_SAMPLE.with(|s| s.get().is_some()) {
            frame::FrameReads::default()
        } else {
            source_reads()
        };
        observations::combat_targets(&reads, own.object(), 1, true, false).0[0].unwrap()
    };
    let target = snapshot(&mut own);
    assert!(
        !target.hit_confirmed,
        "global HIT is not victim attribution"
    );
    assert_eq!(target.relative_position, [8.0, 3.0]);
    assert!(target.grounded);
    SOURCES.with(|sources| sources.borrow_mut()[0].attacker_entry = 0);
    assert!(snapshot(&mut own).hit_confirmed);
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    for side in [-1., 1.] {
        SOURCES.with(|sources| sources.borrow_mut()[0].body = Body::Measured(BodyBounds {
            origin: [side * 20., 0., 0.], dimensions: [4., 8., 2.],
        }));
        assert_eq!(snapshot(&mut own).relative_position, [side * 20., 3.]);
    }
    SOURCES.with(|sources| sources.borrow_mut()[0].body = Body::Unsupported);
    own.hit_now = false;
    assert!(
        !snapshot(&mut own).hit_confirmed,
        "last attacker alone can be stale"
    );
    own.hit_latched = true;
    assert!(!snapshot(&mut own).hit_confirmed);
    own.status = status::ATTACK_LW3;
    assert!(snapshot(&mut own).hit_confirmed);
    SOURCES.with(|sources| sources.borrow_mut()[0].attacker_entry = 1);
    assert!(!snapshot(&mut own).hit_confirmed, "no verified duel");
    let mut sample = sampling::MatchSample {
        generation: 1, update: 1, captured: std::time::Instant::now(), local: 1,
        context: Default::default(), stage_id: None,
        roster_ids: std::array::from_fn(|i| (i < 2).then_some(i as u32 + 1)),
        fighters: [None; 16],
    };
    for (idx, status) in [status::ATTACK_LW3, 135].into_iter().enumerate() {
        let mut f = sampling::FighterSample::identity_only(idx as u32 + 1, 0, status);
        f.team = idx as u64;
        f.additional.readiness.status_changing = Some(false);
        f.situation = 0;
        f.motion = 1;
        f.rate = 1.;
        f.frame = 3.;
        f.facing = 1.;
        f.position = [idx as f32 * 7., 0.];
        f.velocity = [0.; 2];
        sample.fighters[idx] = Some(f);
    }
    CURRENT_SAMPLE.with(|s| s.set(Some(sample)));
    assert!(snapshot(&mut own).hit_confirmed, "13.0.5 duel slip with self entry");
    own.hit_latched = false;
    assert!(!snapshot(&mut own).hit_confirmed);
    own.hit_latched = true;
    sample.context.unresolved_entries = 1;
    CURRENT_SAMPLE.with(|s| s.set(Some(sample)));
    assert!(!snapshot(&mut own).hit_confirmed);
    sample.context.unresolved_entries = 0;
    sample.roster_ids[2] = Some(3);
    CURRENT_SAMPLE.with(|s| s.set(Some(sample)));
    assert!(!snapshot(&mut own).hit_confirmed);
    CURRENT_SAMPLE.with(|s| s.set(None));
    SOURCES.with(|sources| sources.borrow_mut()[0].attacker_entry = 7);
    assert!(!snapshot(&mut own).hit_confirmed);
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn counter_observer_invalid_earliest_animation_cannot_erase_valid_contact() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.special_enabled = true;
    for invalid_first in [true, false] {
        let mut invalid = Box::new(Actor::new(2));
        invalid.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
        invalid.motion = 0;
        invalid.geometry.power = 5.0;
        let mut valid = Box::new(Actor::new(3));
        valid.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
        valid.geometry.power = 5.0;
        SOURCES.with(|s| {
            *s.borrow_mut() = if invalid_first {
                vec![invalid, valid]
            } else {
                vec![valid, invalid]
            }
        });
        assert_eq!(counter_scan(&mut own).unwrap().id, 3);
    }
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_observer_tracks_motionless_projectiles_but_rejects_helpers_and_misses() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut shot = Box::new(Actor::new(0x1000_0002));
    shot.motion = 0;
    shot.frame = f32::NAN;
    shot.geometry.power = 5.0;
    shot.position[0] = 12.0;
    shot.velocity[0] = -1.0;
    SOURCES.with(|s| *s.borrow_mut() = vec![shot]);
    assert_eq!(counter_scan(&mut own).unwrap().id, 0x1000_0002);
    SOURCES.with(|s| {
        s.borrow_mut()[0].kind =
            kirby_assist_core::shared::observations::battle_objects::WEAPON_KIND_ROSETTA_TICO
    });
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| {
        let mut s = s.borrow_mut();
        s[0].kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
        s[0].position[0] = 100.0;
    });
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_observer_does_not_fabricate_missing_active_hitbox() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    enemy.active = false;
    let data = kirby_assist_core::fighters::fighter_data::fighter(enemy.kind)
        .unwrap()
        .move_for_motion(enemy.motion)
        .unwrap();
    enemy.frame = f32::from(data.active[0].first);
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn incoming_scan_keeps_measured_contact_after_an_earlier_root_warning() {
    let _fixture = observation_test();
    use kirby_assist_core::policies::autopilot_guard::{Envelope, IncomingAssessment};
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    let mut warning = Box::new(Actor::new(2));
    warning.active = false;
    warning.status = status::SPECIAL_S;
    warning.motion = 0;
    let mut contact = Box::new(Actor::new(3));
    contact.position[0] = 200.;
    contact.geometry.x = -200.;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![warning, contact]);
    let assessment = unsafe {
        observations::incoming_fighter_assessment(
            &source_reads(), own.object(), 1, [0.; 2], [0.; 2],
            Envelope::default(),
        )
    };
    assert!(matches!(assessment, IncomingAssessment::ObservedGeometry {
        source: Some(3), time: Some(0.), hit: true,
    }));
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn posture_braking_prediction_stops_at_rest_instead_of_crossing_the_player() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::RUN_BRAKE;
    enemy.position = [0.5, 0., 0.];
    enemy.velocity = [-0.2, 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let offset = unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 4.) }.unwrap();
    assert!((offset[0] - 0.3).abs() < 0.001);
}

#[test]
fn projectile_base_information_and_source_scope_are_shared_only_in_one_observation() {
    let _fixture = observation_test();
    let id = 0x10000001;
    let mut projectile = Box::new(Actor::new(id));
    projectile.position = [10., 8., 0.];
    projectile.velocity = [-2., 0.];
    SOURCES.with(|sources| *sources.borrow_mut() = vec![projectile]);
    let reads = frame::FrameReads::default();
    let key = reads.projectile_sources()[0];
    let first = unsafe { reads.projectile_information(key) }.unwrap();
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        sources[0].position[0] = 50.;
        sources[0].velocity[0] = -8.;
        sources[0].stopped = true;
        sources.push(Box::new(Actor::new(0x40000002)));
    });
    assert_eq!(unsafe { reads.projectile_information(key) }, Some(first));
    assert_eq!(reads.projectile_sources().len(), 1);
    let next = frame::FrameReads::default();
    assert_eq!(next.projectile_sources().len(), 2);
    let changed = unsafe { next.projectile_information(key) }.unwrap();
    assert_eq!(changed.position, [50., 8.]);
    assert_eq!(changed.velocity, [-8., 0.]);
    assert!(changed.stopped);
    assert!(changed.hostile_to(0));
    assert!(!changed.hostile_to(u64::MAX));
}

#[test]
fn unreadable_projectile_information_is_unknown_until_a_new_observation() {
    let _fixture = observation_test();
    let id = 0x10000001;
    let mut projectile = Box::new(Actor::new(id));
    projectile.velocity[0] = f32::NAN;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![projectile]);
    let reads = frame::FrameReads::default();
    let key = reads.projectile_sources()[0];
    assert_eq!(unsafe { reads.projectile_information(key) }, None);
    SOURCES.with(|sources| sources.borrow_mut()[0].velocity[0] = -1.);
    assert_eq!(unsafe { reads.projectile_information(key) }, None);
    assert!(unsafe { frame::FrameReads::default().projectile_information(key) }.is_some());
}

#[test]
fn ledge_hanger_cannot_mask_a_ground_spacing_target() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut own = Actor::new(1);
    let mut hanging = Box::new(Actor::new(2));
    hanging.situation = situation::CLIFF;
    hanging.status = status::CLIFF_WAIT;
    hanging.position[0] = 2.;
    let mut standing = Box::new(Actor::new(3));
    standing.position[0] = 14.;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![hanging, standing]);
    let reads = source_reads();
    let selected = unsafe { observations::spacing_opponent(&reads, own.object(), 1) };
    assert_eq!(selected.unwrap().id, 3);
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn measured_grab_contact_overrides_reach_and_unknown_active_slots_never_estimate() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::CATCH;
    use kirby_assist_core::policies::spot_dodge::GrabForecast::*;
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    let mut own = Actor::new(1);
    own.body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [2., 6., 1.] });
    let active = grabs::Grab {
        slot: 0, active: true, suppressed: false, bone: 1, target_status: 0,
        situation_mask: 1, geometry: Some(([1., 3., 0.], [1., 3., 0.], 1.)), source_collision: 0,
    };
    for (frame, grab, expected) in [
        (1., Ok(None), Estimate),
        (1., Err(grabs::ReadError::Changed), NoContact),
        (8., Err(grabs::ReadError::UnsupportedLayout), NoContact),
        (8., Ok(None), NoContact),
        (8., Ok(Some(active)), Contact(0.)),
        (8., Ok(Some(grabs::Grab { suppressed: true, ..active })), NoContact),
        (8., Ok(Some(grabs::Grab { situation_mask: 2, ..active })), NoContact),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = CATCH;
        enemy.frame = frame;
        enemy.position[0] = 100.;
        enemy.grab = grab;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let targets = unsafe { observations::grab_targets(&source_reads(), own.object(), 1, Default::default()) };
        assert_eq!(targets[0].unwrap().forecast, expected);
    }
}

#[test]
fn ordinary_grab_forecast_requires_grounded_attacker() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut own = Actor::new(1);
    for situation in [situation::AIR, situation::CLIFF, -1] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.status = status::CATCH;
        enemy.situation = situation;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let targets = unsafe { observations::grab_targets(&source_reads(), own.object(), 1, Default::default()) };
        assert!(targets.iter().all(Option::is_none));
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}


#[test]
fn guard_uses_the_live_bubble_only_while_shielding() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    let mut own = Actor::new(1);
    use kirby_assist_core::shared::observations::projectile_geometry::GuardBubble;
    own.shield_bubble = Some(GuardBubble { center: [11., 6., 0.], radius: 4. });
    let mut enemy = Box::new(Actor::new(2));
    enemy.geometry.x = 13.;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    let body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [2., 12., 3.] });
    for (state, defender, expected) in [
        (status::WAIT, body, false), (status::GUARD, body, true), (status::GUARD, Body::Inactive, true),
    ] {
        own.status = state;
        let reads = source_reads();
        reads.set_defender(1, defender);
        let threat = unsafe { observations::incoming_fighter_assessment(
            &reads, own.object(), 1, [0.; 2], [0.; 2], Default::default(),
        ) };
        assert_eq!(threat.imminent(1.), expected, "{state}, {defender:?}");
    }
}

#[test]
fn guard_and_counter_use_the_same_measured_body_and_reject_partial_reads() {
    let _fixture = observation_test();
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.geometry.x = 22.;
    enemy.geometry.y = 5.;
    enemy.geometry.power = 3.;
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    for (body, expected) in [
        (Body::Measured(BodyBounds { origin: [22., 0., 0.], dimensions: [3., 8., 2.] }), true),
        (Body::Unsupported, false), (Body::Inactive, false), (Body::Unknown, false),
    ] {
        let reads = source_reads();
        reads.set_defender(1, body);
        let threat = unsafe {
            observations::incoming_fighter_assessment(
                &reads, own.object(), 1, [0.; 2], [0.; 2], Default::default(),
            )
        };
        assert_eq!(threat.imminent(1.), expected, "{body:?}");
        assert_eq!(counter_scan_with(&reads, &mut own).is_some(), expected, "{body:?}");
    }
}

#[test]
fn shield_and_counter_anticipate_facing_strikes_but_respect_misses_and_unavailable_bodies() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::policies::autopilot_guard::IncomingAssessment;
    use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};
    let mut own = Actor::new(1);
    let body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [3., 12., 3.] });
    own.special_enabled = true;
    for (x, frame, active, defender, expected) in [
        (-9., 1., false, body, true),
        (9., 1., false, body, false),
        (-9., 1., false, Body::Unknown, false),
        (-9., 1., false, Body::Inactive, false),
        (-9., 4., false, body, false),
        (-9., 1., true, body, false),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.position[0] = x;
        enemy.status = status::ATTACK_LW3;
        enemy.motion = kirby_assist_core::shared::timing::motion_hash("attack_lw3");
        enemy.frame = frame;
        enemy.active = active;
        enemy.geometry.y = 80.;
        SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
        let reads = source_reads();
        reads.set_defender(1, defender);
        let threat = unsafe {
            observations::incoming_fighter_assessment(
                &reads, own.object(), 1, [0.; 2], [0.; 2], Default::default(),
            )
        };
        assert_eq!(threat.imminent(0.), expected, "{threat:?}");
        let counter = counter_scan_with(&reads, &mut own);
        assert_eq!(counter.map(|hit| (hit.id, hit.in_frames)), expected.then_some((2, 3.)));
        if expected {
            assert_eq!(threat, IncomingAssessment::PredictedStrike { source: 2, time: 3. });
            assert!(!threat.contact_within(0., 4.));
        }
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}
