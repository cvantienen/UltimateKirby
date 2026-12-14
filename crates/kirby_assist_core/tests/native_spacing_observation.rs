//! Typecheck the complete production observation/frame modules on the host.
//! Execute copied-ID snapshots and native adapters against local read-only stubs.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::sequence_config::SequenceLibrary;
use kirby_assist_core::shared::observations::battle_objects::FightersInGame;
use std::sync::{atomic::AtomicUsize, Mutex, OnceLock};
include!("support/native_observation.rs");
#[path = "../../../src/game_reader/native.rs"]
mod native_abi;
#[path = "../../../src/game_reader/recording.rs"]
mod recording;
#[path = "../../../src/game_reader/sampling.rs"]
mod sampling;
mod native_params {
    pub const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
    pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
    pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
}
thread_local! {
    static CURRENT_SAMPLE: std::cell::Cell<Option<sampling::MatchSample>> = const { std::cell::Cell::new(None) };
    static LINKS:std::cell::Cell<u32>=const{std::cell::Cell::new(0)};
    static LINK_READS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};
    static INVALIDATE_GEOMETRY_ON_SCALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SOURCES: std::cell::RefCell<Vec<Box<Actor>>> = const { std::cell::RefCell::new(Vec::new()) };
}
#[repr(C)]
struct Actor {
    header: u64,
    id: u32,
    status: i32,
    situation: i32,
    kind: i32,
    previous_status: i32,
    attacker_entry: i32,
    hit_now: bool,
    captor: u64,
    position: [f32; 3],
    scale: f32,
    velocity: [f32; 2],
    stopped: bool,
    remaining_stop: u64,
    hit_status: u64,
    normal_hit_frame: f32,
    reaction: f32,
    guard: u32,
    passive_disabled: bool,
    air_escape: bool,
    guard_enabled: bool,
    special_enabled: bool,
    floor_enabled: bool,
    active: bool,
    motion: u64,
    frame: f32,
    geometry: native_abi::AttackGeometry,
}
impl Actor {
    fn new(id: u32) -> Self {
        let mut geometry: native_abi::AttackGeometry = unsafe { std::mem::zeroed() };
        geometry.y = 8.;
        geometry.size = 2.;
        geometry.situation =
            kirby_assist_core::fighters::native_states::situation::ATTACK_GROUND_MASK;
        Self {
            header: 0,
            id,
            status: kirby_assist_core::fighters::native_states::status::WAIT,
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            kind: kirby_assist_core::fighters::fighter_kinds::KIRBY,
            previous_status: kirby_assist_core::fighters::native_states::status::WAIT,
            attacker_entry: -1,
            hit_now: false,
            captor: u64::MAX,
            position: [0.; 3],
            scale: 1.,
            velocity: [0.; 2],
            stopped: false,
            remaining_stop: 0,
            hit_status: 0,
            normal_hit_frame: 0.,
            reaction: 60.,
            guard: 0,
            passive_disabled: false,
            air_escape: false,
            guard_enabled: false,
            special_enabled: false,
            floor_enabled: true,
            active: true,
            motion: kirby_assist_core::shared::timing::motion_hash("attack_lw3"),
            frame: 1.,
            geometry,
        }
    }
    fn object(&mut self) -> *mut native_abi::Object {
        (self as *mut Self).cast()
    }
}
mod game_reader {
    pub mod recording {
        pub use crate::recording::MatchResult;
    }
    pub fn current() -> Option<super::sampling::MatchSample> {
        super::CURRENT_SAMPLE
            .with(|sample| sample.get())
            .filter(|sample| {
                sample
                    .fighter(sample.local, std::time::Instant::now())
                    .is_some()
            })
    }
    pub use kirby_assist_core::shared::native_input::controller_index;
    pub unsafe fn manager_pointer(slot: *const *mut Object) -> *mut Object {
        slot.read()
    }
    pub unsafe fn copy_attack_geometry(data: *const AttackGeometry) -> AttackGeometry {
        data.read()
    }
    pub use super::native_abi::*;
    use super::{Actor, SOURCES};
    unsafe fn actor<'a>(o: *mut Object) -> &'a Actor {
        &*o.cast::<Actor>()
    }
    observation_status_reads!();
    pub unsafe fn scale(o: *mut Object) -> f32 {
        if super::INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.get()) {
            (*o.cast::<super::Actor>()).geometry.size = 0.;
        }
        actor(o).scale
    }
    pub unsafe fn motion_kind(o: *mut Object) -> u64 {
        actor(o).motion
    }
    pub unsafe fn motion_frame(o: *mut Object) -> f32 {
        actor(o).frame
    }
    pub unsafe fn motion_rate(_: *mut Object) -> f32 {
        1.
    }
    pub unsafe fn motion_end_frame(_: *mut Object) -> f32 {
        30.
    }
    pub unsafe fn cancel_frame(_: *mut Object, _: u64, _: bool) -> f32 {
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
        _: *mut Object,
        from: *const Vector2,
        delta: *const Vector2,
        _: bool,
    ) -> u64 {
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
#[path = "../../../src/game_reader/live/game_reads/frame.rs"]
mod frame;
#[path = "../../../src/game_reader/live/defense/hitboxes.rs"]
mod hitboxes;
#[path = "../../../src/game_reader/live/game_reads/observations.rs"]
mod observations;
static ROSTER_TEST_LOCK: Mutex<()> = Mutex::new(());

fn source_reads() -> frame::FrameReads {
    let reads = frame::FrameReads::default();
    {
        let _lock = ROSTER_TEST_LOCK.lock().unwrap();
        let mut roster = [None; 16];
        SOURCES.with(|sources| {
            for (slot, source) in sources
                .borrow()
                .iter()
                .filter(|a| a.id >> 28 == 0)
                .enumerate()
                .take(16)
            {
                roster[slot] = Some(source.id);
            }
        });
        STATE.lock().unwrap().session_route.ledge_roster = Some((roster, 0));
        assert_eq!(reads.roster(), Some(roster));
        STATE.lock().unwrap().session_route.ledge_roster = None;
    }
    reads
}

#[test]
fn ledge_observer_skips_nonfinite_candidates_instead_of_hiding_valid_target() {
    let _lock = ROSTER_TEST_LOCK.lock().unwrap();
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
fn spacing_observer_supplies_timing_and_ranks_full_spatial_distance() {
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
fn live_neutral_opponent_can_trigger_predictive_wall_out_without_a_recovery_window() {
    use kirby_assist_core::policies::auto_spacing::{Config, Spacing};
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    let mut own = Actor::new(1);
    let mut target = Box::new(Actor::new(2));
    target.position = [12., 0., 0.];
    target.active = false;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![target]);
    let target = unsafe { observations::spacing_opponent(&source_reads(), own.object(), 1) }.unwrap();
    assert_eq!(target.actionable_in, Some(0.));
    assert_eq!(target.attack_active, Some(false));
    let c = GameplayContext { gameplay: true, facing: 1., can_tilt: true,
        can_down_tilt: true, can_control: true, safe_ground: [true; 2], ..Default::default() };
    let cfg = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        ..Config::default() };
    let out = Spacing::default().sample(1, true, cfg, c, Some(target));
    assert!(out.attack);
    assert_eq!(out.controller.stick, Some([0.; 2]));
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn spacing_ranks_imminent_crossing_over_nearer_separating_target() {
    let mut own = Actor::new(1);
    for side in [-1., 1.] {
        let mut leaving = Box::new(Actor::new(2));
        leaving.position = [side * 25., 0., 0.];
        leaving.velocity = [side * 4., 0.];
        let mut incoming = Box::new(Actor::new(3));
        incoming.position = [-side * 30., 0., 0.];
        incoming.velocity = [side * 5., 0.];
        SOURCES.with(|sources| *sources.borrow_mut() = vec![leaving, incoming]);
        let target = unsafe { observations::spacing_opponent_ranked(
            &source_reads(), own.object(), 1, 4., 20., 12.) }.unwrap();
        assert_eq!(target.id, 3);
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn spacing_observer_does_not_forecast_deadlines_through_unknown_stop_duration() {
    use kirby_assist_core::policies::auto_spacing::{can_intercept, Config};
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut own = Actor::new(1);
    let context = GameplayContext { gameplay: true, situation: situation::AIR,
        status: status::FALL, facing: 1., can_air_attack: true, can_control: true,
        ..Default::default() };
    let config = Config { fighter_kind: kirby_assist_core::fighters::fighter_kinds::LUCINA,
        engagement_height: 0., ..Default::default() };
    for (stopped, vulnerable) in [(false, false), (true, false), (true, true)] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.position = [10., 0., 0.];
        enemy.status = status::ATTACK;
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
        assert!(!can_intercept(config, context, target),
            "unknown stop duration or current protection cannot establish a safe punish");
    }
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn spacing_observer_preserves_drift_but_not_frozen_or_invalid_velocity() {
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
