//! Exercise the production coordinator, collector and reuse layer without Switch APIs.
#![allow(dead_code, unused_imports)]
thread_local! { static CAPTURE_ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(true) }; }
thread_local! {
    static CAPTURED_GEOMETRY: RefCell<(Vec<game_reader::recording::GeometryObservation>, game_reader::recording::GeometryCoverage)> = RefCell::new((Vec::new(), Default::default()));
}
use std::cell::{Cell, RefCell};
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
use std::time::{Duration, Instant};

thread_local! {
    static WORLD: RefCell<Vec<Box<native::Object>>> = const { RefCell::new(Vec::new()) };
    static READY: Cell<bool> = const { Cell::new(true) };
    static RECORDED_SAMPLES: Cell<u32> = const { Cell::new(0) };
    static READS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static INVALID_RESOURCES: Cell<bool> = const { Cell::new(false) };
    static POSITION_OVERRIDE: Cell<Option<[f32; 2]>> = const { Cell::new(None) };
    static OWNER_DRIFT: Cell<bool> = const { Cell::new(false) };
    static OWNER_READS: Cell<u32> = const { Cell::new(0) };
    static ATTACK_MODE: Cell<u8> = const { Cell::new(0) };
    static STATUS_CHANGE_ON_DAMAGE_READ: Cell<Option<(u32, i32)>> = const { Cell::new(None) };
}
mod native {
    pub unsafe fn status_changing(_: *mut Object) -> bool { false }
    pub unsafe fn next_status_kind(_: *mut Object) -> i32 { -1 }
    pub unsafe fn previous_situation_kind(_: *mut Object) -> i32 { 0 }
    pub unsafe fn motion_ended(_: *mut Object) -> bool { false }
    use super::*;
    pub const ALL_KINETIC_ENERGY_RESERVES: i32 = -1;
    pub const COLLISION_KIND_MASK_HIT: i32 = 2;
    pub unsafe fn game_entry_id(id: u32) -> i32 { id as i32 - 1 }
    pub unsafe fn ground_touch_position(_: *mut Object, _: u32) -> Vector2 {
        READS.with(|r| r.borrow_mut().push("ground_touch_position"));
        Vector2 { x: 1., y: 2. }
    }
    pub unsafe fn ground_touch_normal(_: *mut Object, _: u32) -> Vector2 {
        READS.with(|r| r.borrow_mut().push("ground_touch_normal"));
        Vector2 { x: 0., y: 1. }
    }
    pub unsafe fn ground_touch_material(_: *mut Object, _: u32) -> u64 {
        READS.with(|r| r.borrow_mut().push("ground_touch_material"));
        7
    }
    #[repr(C)]
    pub struct Vector2 {
        pub x: f32,
        pub y: f32,
    }
    #[repr(C)]
    pub struct Vector3 {
        pub x: f32,
        pub y: f32,
        pub z: f32,
    }
    #[derive(Clone, Copy)]
    pub struct AttackGeometry {
        pub x: f32, pub y: f32, pub z: f32, pub x2: f32, pub y2: f32, pub z2: f32,
        pub size: f32, pub power: f32, pub slip: f32, pub hitlag: f32, pub sdi: f32,
        pub node: u64, pub angle: i32, pub kbg: i32, pub fkb: i32, pub bkb: i32,
        pub check_type: u16, pub situation: u16,
    }
    pub unsafe fn copy_attack_geometry_prefix(data: *const AttackGeometry) -> AttackGeometry {
        data.read()
    }
    pub unsafe fn kinetic_type(_: *mut Object) -> i32 {
        READS.with(|r| r.borrow_mut().push("kinetic_type"));
        3
    }
    pub unsafe fn attack_contact_mask(_: *mut Object) -> i32 { 0 }
    pub unsafe fn attack_status_contact_mask(_: *mut Object) -> i32 { 6 }
    pub unsafe fn is_training_mode() -> bool { false }
    pub unsafe fn slow_rate() -> f32 {
        READS.with(|r| r.borrow_mut().push("slow_rate"));
        0.5
    }
    pub unsafe fn world_move_seed() -> u64 {
        READS.with(|r| r.borrow_mut().push("world_move_seed"));
        u64::MAX
    }
    pub unsafe fn grab_active(_: *mut Object, slot: i32) -> bool {
        READS.with(|r| r.borrow_mut().push("grab_active"));
        slot == 0
    }
    pub unsafe fn grab_node(_: *mut Object, _: i32) -> u64 { 0x1234 }
    pub unsafe fn indexed_hit_status(_: *mut Object, _: i32, _: i32) -> i32 { 2 }
    static ATTACK: AttackGeometry = AttackGeometry {
        x: 1., y: 2., z: 3., x2: 4., y2: 5., z2: 6., size: 2., power: 7.,
        slip: 0., hitlag: 1., sdi: 1., node: 9, angle: 45, kbg: 100, fkb: 0, bkb: 20,
        check_type: 0, situation: 3,
    };
    pub unsafe fn attack_geometry(_: *mut Object, _: i32, _: bool) -> *const AttackGeometry {
        READS.with(|r| r.borrow_mut().push("attack_geometry"));
        match ATTACK_MODE.with(Cell::get) {
            0 => std::ptr::null(),
            2 => {
                let _nested = game_reader::cached::SampleLease::install(game_reader::cached::current());
                &ATTACK
            }
            3 => {
                WORLD.with(|w| w.borrow_mut()[0].active = false);
                &ATTACK
            }
            _ => &ATTACK,
        }
    }
    pub unsafe fn joint_position(
        _: *mut Object, _: u64, offset: *const Vector3, output: *mut Vector3, _: bool,
    ) {
        READS.with(|r| r.borrow_mut().push("joint_position"));
        output.write(Vector3 { x: (*offset).x, y: (*offset).y, z: (*offset).z });
    }
    pub unsafe fn cliff_position(_: *mut Object) -> Vector3 {
        READS.with(|r| r.borrow_mut().push("cliff_position"));
        Vector3 { x: 1.0, y: 2.0, z: 3.0 }
    }
    pub unsafe fn ray_check(
        _: *mut Object, origin: *const Vector2, displacement: *const Vector2, passable: bool,
    ) -> u64 {
        READS.with(|r| r.borrow_mut().push("ray_check"));
        ((*origin).x + (*origin).y + (*displacement).x + (*displacement).y) as u64
            + passable as u64
    }
    pub unsafe fn check_dead_area(point: *const Vector3) -> i32 {
        READS.with(|r| r.borrow_mut().push("check_dead_area"));
        ((*point).x + (*point).y + (*point).z) as i32
    }
    pub struct Object {
        pub id: u32,
        pub damage: f32,
        pub stopped: bool,
        pub active: bool,
        pub status: i32,
    }
    pub fn object_pointer_aligned(o: *const Object) -> bool {
        !o.is_null() && o.is_aligned()
    }
    pub unsafe fn battle_object_id(o: *mut Object) -> u32 {
        (*o).id
    }
    pub unsafe fn is_active(id: u32) -> bool {
        WORLD.with(|w| w.borrow().iter().any(|o| o.id == id && o.active))
    }
    pub unsafe fn module_accessor(id: u32) -> *mut Object {
        WORLD.with(|w| {
            w.borrow_mut()
                .iter_mut()
                .find(|o| o.id == id && o.active)
                .map(|o| &mut **o as *mut _)
                .unwrap_or(std::ptr::null_mut())
        })
    }
    macro_rules! scalar {
        ($name:ident, $ty:ty, $value:expr) => {
            pub unsafe fn $name(o: *mut Object) -> $ty {
                READS.with(|r| r.borrow_mut().push(stringify!($name)));
                ($value)(o)
            }
        };
    }
    scalar!(status_kind, i32, |o: *mut Object| (*o).status);
    scalar!(situation_kind, i32, |_| 0);
    scalar!(motion_kind, u64, |_| 123);
    scalar!(motion_frame, f32, |_| 2.0);
    scalar!(motion_rate, f32, |_| 1.0);
    scalar!(facing, f32, |_| 1.0);
    scalar!(team, u64, |_| 0);
    scalar!(is_stop, bool, |o: *mut Object| (*o).stopped);
    scalar!(is_damage_stop, bool, |o: *mut Object| (*o).stopped);
    scalar!(pos_x, f32, |o: *mut Object| POSITION_OVERRIDE.with(|position| {
        position.get().map_or((*o).id as f32, |position| position[0])
    }));
    scalar!(pos_y, f32, |_| POSITION_OVERRIDE.with(|position| {
        position.get().map_or(0.0, |position| position[1])
    }));
    scalar!(hitstop_remaining, u64, |_| 3);
    scalar!(motion_end_frame, f32, |_| 30.0);
    scalar!(scale, f32, |_| 1.0);
    scalar!(pos_z, f32, |_| 0.0);
    scalar!(passable_ground, bool, |_| false);
    scalar!(cancel_enabled, bool, |_| true);
    pub unsafe fn team_owner_id(o: *mut Object) -> u64 {
        READS.with(|r| r.borrow_mut().push("team_owner_id"));
        let read = OWNER_READS.with(|n| { let value = n.get(); n.set(value + 1); value });
        u64::from((*o).id) + u64::from(OWNER_DRIFT.with(Cell::get) && read != 0)
    }

    macro_rules! auxiliary {
        ($name:ident, $ty:ty, $value:expr $(, $arg:ident: $arg_ty:ty)*) => {
            pub unsafe fn $name(_: *mut Object $(, $arg: $arg_ty)*) -> $ty {
                READS.with(|r| r.borrow_mut().push(stringify!($name)));
                $value
            }
        };
    }
    auxiliary!(normal_hit_frame, f32, motion_hash as f32 + alternate as u8 as f32,
        motion_hash: u64, alternate: bool);
    auxiliary!(cancel_frame, f32, motion_hash as f32 + alternate as u8 as f32,
        motion_hash: u64, alternate: bool);
    auxiliary!(param_float, f32, table as f32 + parameter as f32,
        table: u64, parameter: u64);
    auxiliary!(is_flag, bool, flag != 0, flag: i32);
    auxiliary!(transition_enabled, bool, term != 0, term: i32);
    auxiliary!(ground_touch, bool, mask == 0x8, mask: u32);
    auxiliary!(whole_hit_status, i32, index, index: i32);
    auxiliary!(check_button_on, bool, button != 0, button: i32);
    auxiliary!(get_stick_x, f32, -0.5);
    auxiliary!(get_stick_y, f32, 0.75);
    auxiliary!(game_command_flags, i32, if category == 3 { i32::MIN } else { category }, category: i32);
    auxiliary!(attack_infliction_now, bool, mask != 0, mask: i32);
    auxiliary!(attack_active, bool, slot == 0 && !alternate, slot: i32, alternate: bool);
    auxiliary!(hit_status, u64, index as u64, index: i32);
    auxiliary!(clatter_time, f32, kind as f32 + 12.0, kind: i32);
    auxiliary!(link_node_object_id, u64, kind as u64, kind: i32);
    pub unsafe fn stage_id() -> i32 {
        READS.with(|r| r.borrow_mut().push("stage_id"));
        7
    }
    pub unsafe fn fighter_kind(_: u32) -> i32 {
        READS.with(|r| r.borrow_mut().push("fighter_kind"));
        6
    }
    pub unsafe fn previous_status(_: *mut Object, _: u32) -> i32 {
        READS.with(|r| r.borrow_mut().push("previous_status"));
        0
    }
    pub unsafe fn damage_percent(o: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("damage_percent"));
        STATUS_CHANGE_ON_DAMAGE_READ.with(|change| {
            if let Some((_, status)) = change.get().filter(|&(id, _)| id == (*o).id) {
                (*o).status = status;
                change.set(None);
            }
        });
        (*o).damage
    }
    pub unsafe fn speed_x(_: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("speed_x"));
        0.0
    }
    pub unsafe fn speed_y(_: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("speed_y"));
        0.0
    }
    pub unsafe fn is_link(_: *mut Object, slot: i32) -> bool {
        READS.with(|r| r.borrow_mut().push("is_link"));
        slot == 2
    }
    pub unsafe fn work_float(_: *mut Object, key: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("work_float"));
        if INVALID_RESOURCES.with(|invalid| invalid.get()) && matches!(key, 0x6 | 0x8) {
            return f32::NAN;
        }
        match key { 0x6 => 40., 0x8 => 50., _ => 12. }
    }
    pub unsafe fn work_int(_: *mut Object, key: i32) -> i32 {
        READS.with(|r| r.borrow_mut().push("work_int"));
        if INVALID_RESOURCES.with(|invalid| invalid.get()) && matches!(key, 0x10000002 | 0x10000003) {
            return -1;
        }
        match key { 0x10000002 => 1, 0x10000003 => 2, _ => 4 }
    }
}
#[path = "."]
mod game_reader {
    pub(crate) use super::native;
    pub mod recorder {
        pub fn enabled() -> bool { super::super::CAPTURE_ENABLED.with(|e| e.get()) }
        pub fn observe(_: super::sampling::MatchSample, _: &[super::sampling::ObjectSample]) {
            super::super::RECORDED_SAMPLES.with(|samples| samples.set(samples.get() + 1));
        }
        pub fn enrich(_: super::sampling::MatchSample, _: &[super::recording::QueryObservation], _: &[super::recording::ControllerObservation], _: super::recording::Coverage, geometry: &[super::recording::GeometryObservation], coverage: super::recording::GeometryCoverage) {
            super::super::CAPTURED_GEOMETRY.with(|g| *g.borrow_mut() = (geometry.to_vec(), coverage));
        }
        pub fn result(_: super::recording::MatchResult) {}
        pub fn end() {}
        pub fn phase(_: bool) {}
        pub fn ended() {}
    }
    pub mod battle_capture {
        pub fn counter() -> Option<u32> { Some(77) }
        pub unsafe fn current(sample: &super::sampling::MatchSample) -> bool {
            super::coordinator::packet_fence().is_some_and(|(generation, _, _)| generation == sample.generation)
                && crate::live::observations::recording_active() == Some(true)
                && sample.stage_id.is_some_and(|id| super::native::stage_id() == id)
        }
    }
    #[path = "../../../src/game_reader/capture_profile.rs"]
    pub mod capture_profile;
    #[path = "../../../src/game_reader/objects.rs"]
    pub mod objects;
    pub fn publish_objects(sample: &sampling::MatchSample, captured: [Option<sampling::ObjectSample>; 32]) {
        objects::publish(sample, captured);
    }
    #[path = "../../../src/game_reader/recording.rs"]
    pub mod recording;
    #[path = "../../../src/game_reader/baseline.rs"]
    pub mod baseline;
    #[path = "../../../src/game_reader/cached.rs"]
    pub mod cached;
    #[path = "../../../src/game_reader/queries.rs"]
    pub mod queries;
    #[path = "../../../src/game_reader/coordinator.rs"]
    pub mod coordinator;
    #[path = "../../../src/game_reader/sampling.rs"]
    pub mod sampling;
}
mod live {
    pub struct Config {
        pub player_index: u32,
    }
    pub static CONFIG: std::sync::OnceLock<Config> = std::sync::OnceLock::new();
    pub mod controller {
        pub struct Controller {
            pub connected: u8,
        }
        pub unsafe fn selected_controller(
            wrapper: *mut std::ffi::c_void,
            index: i32,
            _: u32,
        ) -> Option<*mut Controller> {
            (index == 0 && !wrapper.is_null()).then_some(wrapper.cast())
        }
        pub unsafe fn connected(c: *mut Controller) -> u8 {
            (*c).connected
        }
    }
    pub mod native_params {
        pub const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
        pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
        pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
    }
    pub mod observations {
        pub unsafe fn fighter_hit_points(_: u32) -> Option<(f32, f32)> { None }
        pub unsafe fn fighter_is_cpu(_: u32) -> Option<bool> { Some(false) }
        pub unsafe fn recording_entry_count() -> Option<i32> {
            Some(super::super::WORLD.with(|world| world.borrow().len() as i32))
        }
        pub unsafe fn recording_result() -> Option<bool> { Some(false) }
        pub unsafe fn recording_match_result() -> Option<crate::game_reader::recording::MatchResult> { None }
        pub unsafe fn recording_active() -> Option<bool> {
            Some(super::super::READY.with(|r| r.get()))
        }
        pub unsafe fn battle_menu_ready_go() -> Option<bool> {
            Some(super::super::READY.with(|r| r.get()))
        }
        pub unsafe fn roster_with_missing_entries() -> Option<([Option<u32>; 16], u64)> {
            let mut ids = [None; 16];
            let mut missing = 0;
            super::super::WORLD.with(|w| {
                for (i, o) in w.borrow().iter().enumerate() {
                    if !o.active {
                        missing += 1;
                        continue;
                    }
                    ids[i] = Some(o.id);
                }
                Some((ids, missing))
            })
        }
        pub unsafe fn fighter_stock_count(id: u32) -> Option<u64> {
            super::super::READS.with(|r| r.borrow_mut().push("stock_count"));
            Some(u64::from(id))
        }
        pub unsafe fn valid_local_route(id: u32, index: i32) -> bool {
            index == 0 && id == 1
        }
    }
}
fn reset() {
    let _ = live::CONFIG.set(live::Config { player_index: 0 });
    WORLD.with(|w| {
        *w.borrow_mut() = vec![
            Box::new(native::Object {
                id: 1,
                damage: 10.0,
                stopped: false,
                active: true,
                status: 0,
            }),
            Box::new(native::Object {
                id: 2,
                damage: 20.0,
                stopped: true,
                active: true,
                status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
            }),
        ]
    });
    READS.with(|r| r.borrow_mut().clear());
    READY.with(|r| r.set(true));
    INVALID_RESOURCES.with(|invalid| invalid.set(false));
    POSITION_OVERRIDE.with(|position| position.set(None));
    ATTACK_MODE.with(|mode| mode.set(0));
    STATUS_CHANGE_ON_DAMAGE_READ.with(|change| change.set(None));
    game_reader::coordinator::invalidate();
    game_reader::objects::clear();
}
#[test]
fn incomplete_manager_roster_keeps_only_verified_local_controls() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_some());
    WORLD.with(|world| {
        world.borrow_mut().push(Box::new(native::Object {
            id: 3, damage: 0., stopped: false, active: false, status: 0,
        }));
    });
    READS.with(|reads| reads.borrow_mut().clear());
    for _ in 0..30 {
        let local = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
        assert_eq!(local.local, 1);
        assert!(local.fighter(1, local.captured).is_some());
        assert!(local.combat_roster(local.captured).is_none());
        assert!(local.opponent_sample(None).is_none());
        assert!(local.opponent_sample(Some(2)).is_none());
        assert!(local.fighter(2, local.captured).is_none());
    }
    WORLD.with(|world| world.borrow_mut()[0].active = false);
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::coordinator::latest().is_none());
    assert!(game_reader::coordinator::packet_fence().is_none());
    WORLD.with(|world| world.borrow_mut()[0].active = true);
    WORLD.with(|world| world.borrow_mut()[2].active = true);
    let restored = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(restored.roster_ids[..3], [Some(1), Some(2), Some(3)]);
    assert!(restored.opponent_clock(None).is_none());
    assert_eq!(restored.opponent_sample(Some(3)).unwrap().id, 3);
    assert!(restored.opponent_sample(Some(1)).is_none());
    assert!(restored.opponent_sample(Some(4)).is_none());
    assert!(restored.opponent_sample(None).is_none());
    let mut partial = restored;
    partial.fighters[2] = None;
    assert!(partial.opponent_sample(None).is_none());
    assert!(partial.opponent_sample(Some(3)).is_none());
    partial.roster_ids[2] = None;
    assert_eq!(partial.opponent_sample(None).unwrap().id, 2);
}

#[test]
fn battle_capture_records_opponent_damage_facts_without_policy_demand_and_reuses_reads() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    READS.with(|reads| reads.borrow_mut().clear());
    unsafe { game_reader::queries::capture_battle_facts(0); }
    game_reader::queries::observations(|queries, _, coverage| {
        assert_eq!(coverage.query_dropped, 0);
        assert!(queries.iter().any(|q| q.query == 47 && q.value == 0.5_f32.to_bits() as u64));
        assert!(!queries.iter().any(|q| q.query == 48));
        assert!(!READS.with(|reads| reads.borrow().contains(&"world_move_seed")));
        for id in [1, 2] {
            assert!(queries.iter().any(|q| q.object == id && q.query == 14));
            assert!(queries.iter().any(|q| q.object == id && q.query == 46 && q.value == 3));
            assert!(queries.iter().any(|q| q.object == id && q.query == 49 && q.value == 0));
            assert!(queries.iter().any(|q| q.object == id && q.query == 50 && q.value == 6));
            assert!(queries.iter().any(|q| q.object == id && q.query == 3));
            let buttons: Vec<_> = queries.iter().filter(|q| q.object == id && q.query == 42).collect();
            assert_eq!(buttons.iter().map(|q| q.args[0]).collect::<Vec<_>>(), [0, 1, 2, 3, 5, 6, 7, 8, 9]);
            assert!(buttons.iter().all(|q| q.value_type == 1 && q.value == (q.args[0] != 0) as u64));
            for (query, value) in [(43, -0.5_f32), (44, 0.75_f32)] {
                let q = queries.iter().find(|q| q.object == id && q.query == query).unwrap();
                assert_eq!(q.value_type, 4);
                assert_eq!(q.value, value.to_bits() as u64);
            }
            let commands: Vec<_> = queries.iter().filter(|q| q.object == id && q.query == 45).collect();
            assert_eq!(commands.iter().map(|q| q.args[0]).collect::<Vec<_>>(), [0, 1, 2, 3]);
            assert_eq!(commands[3].value, i32::MIN as u64);
        }
        for query in [38, 39, 41, 5] {
            assert!(queries.iter().any(|q| q.object == 2 && q.query == query));
            assert!(!queries.iter().any(|q| q.object == 1 && q.query == query));
        }
    });
    let admission_read = |name: &&&'static str| matches!(**name, "stage_id" | "status_kind" | "motion_kind");
    let before = READS.with(|reads| reads.borrow().iter()
        .filter(|name| !admission_read(name)).copied().collect::<Vec<_>>());
    let admission_before = READS.with(|reads| reads.borrow().iter().filter(admission_read).count());
    unsafe {
        game_reader::queries::capture_battle_facts(0);
        game_reader::queries::clatter_time(native::module_accessor(2), 0);
    }
    // Capture rechecks native lifecycle/identity even when combat scalars are cached.
    assert_eq!(READS.with(|reads| reads.borrow().iter()
        .filter(|name| !admission_read(name)).copied().collect::<Vec<_>>()), before);
    assert!(READS.with(|reads| reads.borrow().iter().filter(admission_read).count()) > admission_before);
    game_reader::queries::finish(sample);
    CAPTURED_GEOMETRY.with(|g| {
        let (details, coverage) = &*g.borrow();
        assert_eq!(details.len(), 4);
        assert_eq!(coverage.dropped, 0);
        for id in [1, 2] {
            for kind in [4, 5] {
                let detail = details.iter().find(|d| d.object == id && d.kind == kind).unwrap();
                assert_eq!(detail.availability, 4);
                assert_eq!((detail.node, detail.ints[0], detail.args), (0, 0, [0; 2]));
            }
        }
    });
}

#[test]
fn battle_capture_preserves_independent_facts_when_battle_bundle_is_absent() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let mut sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    sample.fighters.iter_mut().flatten().find(|fighter| fighter.id == 1).unwrap().additional.battle = None;
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    unsafe { game_reader::queries::capture_battle_facts(0); }
    game_reader::queries::observations(|queries, _, coverage| {
        assert_eq!(coverage.query_dropped, 0);
        for query in [12, 11, 1, 17, 13, 8] {
            assert!(queries.iter().any(|q| q.object == 1 && q.query == query));
            assert!(!queries.iter().any(|q| q.object == 2 && q.query == query
                && (query != 8 || q.args[0] != 4)));
        }
        assert!(queries.iter().any(|q| q.object == 2 && q.query == 8 && q.args[0] == 4));
        let attacks: Vec<_> = queries.iter().filter(|q| q.object == 1 && q.query == 9).collect();
        assert_eq!(attacks.len(), 8);
        assert!(attacks.iter().all(|q| q.args[1] == 0));
    });
}

#[test]
fn battle_capture_skips_disabled_logging_and_missing_leases() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let lease = game_reader::cached::SampleLease::install(Some(sample));
    READS.with(|reads| reads.borrow_mut().clear());
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    unsafe { game_reader::queries::capture_battle_facts(0); }
    assert!(READS.with(|reads| reads.borrow().is_empty()));
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    drop(lease);
    let _lease = game_reader::cached::SampleLease::install(None);
    unsafe { game_reader::queries::capture_battle_facts(0); }
    assert!(READS.with(|reads| reads.borrow().is_empty()));
}

#[test]
fn battle_capture_does_not_query_lifecycle_opponents() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let mut sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    for status in [kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH] {
        sample.fighters.iter_mut().flatten().find(|fighter| fighter.id == 2).unwrap().status = status;
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        unsafe { game_reader::queries::capture_battle_facts(0); }
        game_reader::queries::observations(|queries, _, _| {
            assert!(queries.iter().any(|query| query.object == 1));
            assert!(!queries.iter().any(|query| query.object == 2));
        });
    }
}

#[test]
fn independent_object_tracker_validates_categories_and_removes_inactive_objects() {
    let _lock = TEST_LOCK.lock().unwrap();
    reset();
    for id in [0x10000001, 0x40000001] {
        WORLD.with(|w| w.borrow_mut().push(Box::new(native::Object {
            id, damage: 0., stopped: false, active: true, status: 4,
        })));
        unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    }
    unsafe { game_reader::objects::remember(native::module_accessor(1)); }
    let collected = unsafe { game_reader::objects::collect() };
    assert_eq!(collected.iter().flatten().count(), 2);
    assert!(collected.iter().flatten().all(|object| object.active_attacks == 1));
    WORLD.with(|w| w.borrow_mut().iter_mut().find(|o| o.id == 0x10000001).unwrap().active = false);
    assert_eq!(unsafe { game_reader::objects::collect() }.iter().flatten().count(), 1);
    game_reader::coordinator::invalidate();
    assert_eq!(unsafe { game_reader::objects::collect() }.iter().flatten().count(), 1);
    game_reader::objects::clear();
    assert_eq!(unsafe { game_reader::objects::collect() }.iter().flatten().count(), 0);
}

#[test]
fn coordinator_rejects_a_local_status_change_during_capture() {
    use kirby_assist_core::fighters::native_states::status;

    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_some());

    STATUS_CHANGE_ON_DAMAGE_READ.with(|change| change.set(Some((1, status::DAMAGE))));
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::coordinator::latest().is_none());

    let next = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(next.fighter(1, Instant::now()).unwrap().status, status::DAMAGE);
}

#[test]
fn coordinator_samples_all_fighters_and_reuses_only_within_the_mapper_lease() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe {
        game_reader::coordinator::sample_mapper(
            (&mut controller as *mut live::controller::Controller).cast(),
            0,
        )
    }
    .unwrap();
    assert_eq!(sample.fighters.iter().flatten().count(), 2);
    let enemy = sample.fighter(2, Instant::now()).unwrap();
    assert_eq!(enemy.hitstop, Some(3));
    assert_eq!(enemy.reaction, Some(12.0));
    assert!(enemy.capture);
    assert_eq!(sample.fighter(1, Instant::now()).unwrap().hitstop, None);
    let object = unsafe { native::module_accessor(2) };
    let before = READS.with(|r| r.borrow().len());
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        unsafe {
            assert_eq!(game_reader::cached::damage_percent(object, 0), 20.0);
            assert_eq!(game_reader::cached::motion_frame(object), 2.0);
            assert_eq!(game_reader::cached::hitstop_remaining(object), 3);
            assert!(game_reader::cached::is_link(object, 2));
        }
        assert_eq!(READS.with(|r| r.borrow().len()), before);
    }
    unsafe {
        game_reader::cached::damage_percent(object, 0);
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(!game_reader::cached::complete());
    assert!(game_reader::cached::counts()
        .iter()
        .any(|c| c.name == "damage_percent" && c.native >= 2 && c.reused >= 1));
}
#[test]
fn new_updates_refresh_values_and_loading_or_disconnect_revokes_the_snapshot() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let first = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    WORLD.with(|w| w.borrow_mut()[1].damage = 35.0);
    let next = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_ne!(next.identity(), first.identity());
    assert_eq!(next.identity().generation, first.identity().generation);
    assert_eq!(next.fighter(2, Instant::now()).unwrap().damage, 35.0);
    assert!(next
        .fighter(2, next.captured + Duration::from_millis(36))
        .is_none());
    READY.with(|r| r.set(false));
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::coordinator::latest().is_none());
    READY.with(|r| r.set(true));
    controller.connected = 0;
    assert_eq!(controller.connected, 0);
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
}
#[test]
fn duplicate_roster_ids_invalid_fighters_and_missing_local_are_not_published() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut sampler = game_reader::sampling::Sampler::new();
    let mut ids = [None; 16];
    ids[..4].copy_from_slice(&[Some(1), Some(1), Some(2), Some(9)]);
    WORLD.with(|w| w.borrow_mut()[1].damage = f32::NAN);
    sampler.collect(
        1,
        ids,
        &mut game_reader::baseline::NativeSource,
        Instant::now(),
    );
    assert_eq!(sampler.latest.unwrap().fighters.iter().flatten().count(), 1);
    assert_eq!(sampler.metrics.missing, 2);
    assert_eq!(sampler.latest.unwrap().roster(Instant::now()).unwrap()[..4],
        [Some(1), None, Some(2), Some(9)]);
    WORLD.with(|w| w.borrow_mut()[0].active = false);
    sampler.collect(
        1,
        ids,
        &mut game_reader::baseline::NativeSource,
        Instant::now(),
    );
    let partial = sampler.latest.unwrap();
    assert!(partial.fighters.iter().flatten().all(|fighter| fighter.id != 1));
    assert_eq!(partial.roster_ids[0], Some(1));
    assert!(sampler.metrics.rejected > 0);
}

#[test]
fn unknown_situations_cannot_establish_combat_candidates_or_opponent_clocks() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut sampler = game_reader::sampling::Sampler::new();
    let mut ids = [None; 16];
    ids[..2].copy_from_slice(&[Some(1), Some(2)]);
    sampler.collect(1, ids, &mut game_reader::baseline::NativeSource, Instant::now());
    let mut sample = sampler.latest.unwrap();
    sample.fighters[1].as_mut().unwrap().team = 1;
    for situation in [-1, 3, i32::MAX] {
        sample.fighters[1].as_mut().unwrap().situation = situation;
        assert!(!sample.fighters[1].unwrap().has_combat_state());
        assert_eq!(sample.combat_roster(sample.captured).unwrap()[1], None);
        assert!(sample.opponent_clock(Some(2)).is_none());
    }
    for situation in [0, 1, 2] {
        sample.fighters[1].as_mut().unwrap().situation = situation;
        assert!(sample.fighters[1].unwrap().has_combat_state());
        assert_eq!(sample.combat_roster(sample.captured).unwrap()[1], Some(2));
    }
}

#[test]
fn production_hook_samples_before_assistance_gates_and_does_not_resample_from_commands() {
    let source = include_str!("../../../src/live.rs");
    let mapper = source
        .split("unsafe fn map_controls(")
        .nth(1)
        .unwrap()
        .split("unsafe fn observe_commands(")
        .next()
        .unwrap();
    assert!(
        mapper.find("game::sample_mapper(wrapper, index, capture.baseline.as_ref())").unwrap()
            < mapper
                .find("mapper::prepare_poll(wrapper, index")
                .unwrap()
    );
    assert!(mapper.contains("game::SampleLease::install(sample)"));
    let commands = source
        .split("unsafe fn observe_commands(")
        .nth(1)
        .unwrap()
        .split("unsafe fn observe_master_presence(")
        .next()
        .unwrap();
    assert_eq!(commands.matches("install_mapper_if_ready();").count(), 1);
    assert!(!commands.contains("RUNTIME_ENABLED"));
    assert!(!commands.contains("observation::observe_fighter"));
}

#[test]
fn stale_baseline_does_not_read_memory_and_nonbaseline_keys_stay_in_acquisition() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut sampler = game_reader::sampling::Sampler::new();
    let mut ids = [None; 16];
    ids[0] = Some(1);
    sampler.collect(
        1,
        ids,
        &mut game_reader::baseline::NativeSource,
        Instant::now(),
    );
    let sample = sampler.latest.unwrap();
    let object = unsafe { native::module_accessor(1) };
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        let before = READS.with(|r| r.borrow().len());
        unsafe {
            game_reader::cached::damage_percent(object, 1);
        }
        assert_eq!(READS.with(|r| r.borrow().len()), before + 1);
    }
    let mut stale = sample;
    stale.captured = Instant::now() - Duration::from_millis(40);
    let _lease = game_reader::cached::SampleLease::install(Some(stale));
    WORLD.with(|w| w.borrow_mut()[0].damage = 55.0);
    let before = READS.with(|r| r.borrow().len());
    assert!(unsafe { game_reader::cached::damage_percent(object, 0) }.is_nan());
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(!game_reader::cached::complete());
}

#[test]
fn decision_modules_only_consume_copied_facts() {
    for source in [
        include_str!("../../../src/live/decisions/publication.rs"),
        include_str!("../../../src/live/decisions/defense_sampling.rs"),
        include_str!("../../../src/live/decisions/ledge_sampling.rs"),
        include_str!("../../../src/live/decisions/reaction_sampling.rs"),
        include_str!("../../../src/live/decisions/survival_sampling.rs"),
    ] {
        assert!(!source.contains("game::"));
        assert!(!source.contains("unsafe fn"));
        assert!(!source.contains("crate::game_reader"));
        assert!(!source.contains("p.object"));
    }
}

#[test]
fn auxiliary_queries_share_exact_keys_and_refresh_at_lease_boundaries() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let before = READS.with(|r| r.borrow().len());
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        for _ in 0..8 {
            assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 2) }, 12.);
        }
        assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 3) }, 13.);
        assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
        assert!(game_reader::cached::complete());
        game_reader::queries::controller(2, Some(game_reader::recording::ControllerState { buttons: 42, ..Default::default() }), None, false);
        game_reader::queries::controller(2, None, Some(game_reader::recording::ControllerState { buttons: 7, ..Default::default() }), true);
        game_reader::queries::observations(|queries, controllers, coverage| {
            assert_eq!(queries.len(), 2);
            assert_eq!(queries[0].object, 1);
            assert_eq!(queries[0].update, sample.update);
            assert!(queries[0].captured >= sample.captured);
            assert_eq!((queries[0].query, queries[0].value_type), (4, 4));
            assert_eq!(queries[0].args, [10, 2, 0, 0, 0]);
            assert_eq!(queries[0].value, 12f32.to_bits() as u64);
            assert_eq!(controllers.len(), 1);
            assert_eq!(controllers[0].physical.unwrap().buttons, 42);
            assert_eq!(controllers[0].mapped.unwrap().buttons, 7);
            assert!(controllers[0].current);
            assert_eq!(coverage.scope, 3);
        });
    }
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 2) }, 12.);
        assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    }
    assert!(unsafe { game_reader::queries::param_float(std::ptr::null_mut(), 10, 2) }.is_nan());
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
}

#[test]
fn exact_launch_vulnerability_and_attacker_queries_do_not_add_native_reads() {
    use kirby_assist_core::fighters::native_states::work_ids::*;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    let before = READS.with(|r| r.borrow().len());
    for _ in 0..2 {
        unsafe {
            game_reader::cached::work_float(object, FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X);
            game_reader::cached::work_float(object, FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y);
            game_reader::cached::work_int(object, FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID);
            game_reader::queries::hit_status(object, 0);
        }
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before + 4);
    game_reader::queries::observations(|queries, _, _| {
        let actual: Vec<_> = queries.iter().map(|q| (q.query, q.value_type, q.args)).collect();
        assert_eq!(actual, vec![
            (38, 4, [FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X as u64, 0, 0, 0, 0]),
            (39, 4, [FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y as u64, 0, 0, 0, 0]),
            (41, 2, [FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID as u64, 0, 0, 0, 0]),
            (40, 3, [0; 5]),
        ]);
    });
}

#[test]
fn passthrough_output_keeps_unknown_route_and_copied_physical_input() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    game_reader::queries::controller(0, Some(game_reader::recording::ControllerState { buttons: 42, ..Default::default() }), None, false);
    let mut physical_time = None;
    game_reader::queries::observations(|_, c, _| physical_time = Some(c[0].captured));
    game_reader::queries::controller(0, None, Some(game_reader::recording::ControllerState { buttons: 7, ..Default::default() }), false);
    game_reader::queries::observations(|_, controllers, _| {
        assert_eq!(controllers.len(), 1);
        assert_eq!(controllers[0].object, 0);
        assert!(!controllers[0].current);
        assert_eq!(Some(controllers[0].captured), physical_time);
        assert!(controllers[0].mapped_captured.unwrap() >= controllers[0].captured);
        assert_eq!(controllers[0].physical.unwrap().buttons, 42);
        assert_eq!(controllers[0].mapped.unwrap().buttons, 7);
    });
    game_reader::queries::controller(0, None, Some(game_reader::recording::ControllerState::default()), true);
    game_reader::queries::controller(0, None, Some(game_reader::recording::ControllerState { buttons: 8, ..Default::default() }), true);
    game_reader::queries::observations(|_, controllers, _| {
        assert_eq!(controllers[0].object, sample.local);
        assert!(controllers[0].current);
        assert_eq!(controllers[0].mapped.unwrap().buttons, 8);
    });
}

#[test]
fn final_controller_capture_survives_unavailable_assistance_facts() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    game_reader::queries::controller(0, Some(game_reader::recording::ControllerState { buttons: 42, ..Default::default() }), None, false);
    assert!(unsafe { game_reader::queries::scale(std::ptr::null_mut()) }.is_nan());
    assert!(!game_reader::cached::complete());
    game_reader::queries::controller(0, None, Some(game_reader::recording::ControllerState { buttons: 7, ..Default::default() }), false);
    game_reader::queries::observations(|_, controllers, coverage| {
        assert_eq!(coverage.controller_dropped, 0);
        assert_eq!(controllers.len(), 1);
        assert_eq!(controllers[0].physical.unwrap().buttons, 42);
        assert_eq!(controllers[0].mapped.unwrap().buttons, 7);
        assert!(!controllers[0].current);
    });
    assert!(!game_reader::cached::complete());
    drop(_lease);
    let _lease = game_reader::cached::SampleLease::install(None);
    game_reader::queries::controller(0, None, Some(game_reader::recording::ControllerState::default()), false);
    game_reader::queries::observations(|_, controllers, coverage| {
        assert!(controllers.is_empty());
        assert_eq!(coverage.controller_dropped, 1);
    });
}

#[test]
fn nested_leases_restore_outer_snapshot_and_rejection_state() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _outer = game_reader::cached::SampleLease::install(Some(sample));
    assert_eq!(unsafe { game_reader::cached::damage_percent(object, 0) }, 10.);
    {
        let _inner = game_reader::cached::SampleLease::install(None);
        assert!(unsafe { game_reader::queries::scale(object) }.is_nan());
        assert!(!game_reader::cached::complete());
        game_reader::queries::controller(0, None, Some(game_reader::recording::ControllerState::default()), false);
        game_reader::queries::observations(|_, controllers, coverage| {
            assert!(controllers.is_empty());
            assert_eq!(coverage.controller_dropped, 1);
        });
    }
    assert!(game_reader::cached::complete());
    assert_eq!(unsafe { game_reader::cached::damage_percent(object, 0) }, 10.);
    assert!(unsafe { game_reader::queries::scale(std::ptr::null_mut()) }.is_nan());
    {
        let _inner = game_reader::cached::SampleLease::install(Some(sample));
        assert!(game_reader::cached::complete());
    }
    assert!(!game_reader::cached::complete());
}

#[test]
fn spatial_queries_are_copied_deduplicated_and_invalidated_without_native_reads() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let origin = native::Vector2 { x: 1., y: 2. };
    let delta = native::Vector2 { x: 3., y: 4. };
    let point = native::Vector3 { x: 1., y: 2., z: 3. };
    let before = READS.with(|r| r.borrow().len());
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    for _ in 0..8 {
        assert_eq!(unsafe { game_reader::queries::ray_check(object, &origin, &delta, false) }, 10);
        assert_eq!(unsafe { game_reader::queries::check_dead_area(&point) }, 6);
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
    assert_eq!(unsafe { game_reader::queries::ray_check(object, &origin, &delta, true) }, 11);
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    let invalid = native::Vector2 { x: f32::NAN, y: 0. };
    assert_eq!(unsafe { game_reader::queries::ray_check(object, &invalid, &delta, false) }, 0);
    assert_eq!(READS.with(|r| r.borrow().len()), before + 3);
    assert!(!game_reader::cached::complete());
}

#[test]
fn optional_scalar_exhaustion_discards_feature_but_preserves_required_capture() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper(
        (&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _sample = game_reader::cached::SampleLease::install(Some(sample));
    let _capture = game_reader::queries::CaptureLease::acquire();
    let feature = game_reader::queries::optional_feature(|| {
        for parameter in 0..449 {
            unsafe { game_reader::queries::param_float(object, 77, parameter); }
        }
        Some(true)
    });
    assert_eq!(feature, None);
    assert!(game_reader::cached::complete());
    assert!(unsafe { game_reader::queries::param_float(object, 88, 0) }.is_finite());
    assert!(game_reader::cached::complete());
}

#[test]
fn optional_edge_probe_exhaustion_preserves_combat_and_reserves_required_probes() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper(
        (&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _sample = game_reader::cached::SampleLease::install(Some(sample));
    let _capture = game_reader::queries::CaptureLease::acquire();
    let delta = native::Vector2 { x: 0., y: -6. };
    {
        let optional = game_reader::queries::OptionalProbeLease::acquire();
        let limit = game_reader::capture_profile::RAY_PROBE_LIMIT
            - game_reader::capture_profile::REQUIRED_RAY_RESERVE;
        for x in 0..limit {
            let origin = native::Vector2 { x: x as f32, y: 2. };
            unsafe { game_reader::queries::ray_check(object, &origin, &delta, true); }
        }
        let before = READS.with(|r| r.borrow().len());
        let origin = native::Vector2 { x: limit as f32, y: 2. };
        assert_eq!(unsafe { game_reader::queries::ray_check(object, &origin, &delta, true) }, 0);
        assert_eq!(READS.with(|r| r.borrow().len()), before);
        assert!(!optional.complete());
        assert!(game_reader::cached::complete());
    }
    let origin = native::Vector2 { x: 300., y: 2. };
    unsafe { game_reader::queries::ray_check(object, &origin, &delta, true); }
    assert!(game_reader::cached::complete());
    assert!(unsafe { game_reader::queries::param_float(object, 1, 0) }.is_finite());
}

#[test]
fn capture_budget_reuses_exact_queries_and_rejects_exhausted_probes_without_native_reads() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper(
        (&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    let _sample = game_reader::cached::SampleLease::install(Some(sample));
    let _capture = game_reader::queries::CaptureLease::acquire();
    let delta = native::Vector2 { x: 0., y: -6. };
    for x in 0..game_reader::capture_profile::RAY_PROBE_LIMIT {
        let origin = native::Vector2 { x: x as f32, y: 2. };
        unsafe { game_reader::queries::ray_check(object, &origin, &delta, true); }
    }
    let before = READS.with(|r| r.borrow().iter().filter(|name| **name == "ray_check").count());
    let origin = native::Vector2 { x: 0., y: 2. };
    unsafe { game_reader::queries::ray_check(object, &origin, &delta, true); }
    assert_eq!(READS.with(|r| r.borrow().iter().filter(|name| **name == "ray_check").count()), before);
    let exhausted = native::Vector2 { x: game_reader::capture_profile::RAY_PROBE_LIMIT as f32, y: 2. };
    assert_eq!(unsafe { game_reader::queries::ray_check(object, &exhausted, &delta, true) }, 0);
    assert_eq!(READS.with(|r| r.borrow().iter().filter(|name| **name == "ray_check").count()), before);
    assert!(!game_reader::cached::complete());
}

#[test]
fn full_query_cache_does_not_evict_or_replay_overflow_and_stale_reads_are_rejected() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        for key in 0..256 {
            assert_eq!(unsafe { game_reader::queries::param_float(object, 1, key) }, (key + 1) as f32);
        }
        let before = READS.with(|r| r.borrow().len());
        assert_eq!(unsafe { game_reader::queries::param_float(object, 1, 0) }, 1.);
        assert_eq!(READS.with(|r| r.borrow().len()), before);
        for _ in 0..2 {
            assert_eq!(unsafe { game_reader::queries::param_float(object, 1, 256) }, 257.);
        }
        assert_eq!(READS.with(|r| r.borrow().len()), before + 2);
        game_reader::queries::observations(|queries, _, coverage| {
            assert_eq!(queries.len(), 256);
            assert_eq!(coverage.query_dropped, 2);
        });
    }
    let stale = game_reader::sampling::MatchSample { captured: Instant::now() - Duration::from_millis(40), ..sample };
    let _lease = game_reader::cached::SampleLease::install(Some(stale));
    let before = READS.with(|r| r.borrow().len());
    assert!(unsafe { game_reader::queries::scale(object) }.is_nan());
    assert!(!unsafe { game_reader::queries::transition_enabled(object, 1) });
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(game_reader::cached::current().is_none());
}

#[test]
fn geometry_queries_require_a_reader_lease_and_write_only_caller_scratch() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let object = unsafe { native::module_accessor(1) };
    let local = native::Vector3 { x: 1., y: 2., z: 3. };
    let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
    let before = READS.with(|r| r.borrow().len());
    unsafe {
        assert!(game_reader::queries::copied_attack_geometry(object, 0, false).is_none());
        game_reader::queries::joint_position(object, 1, &local, &mut world, true);
        assert!(game_reader::queries::cliff_position(object).x.is_nan());
    }
    assert!([world.x, world.y, world.z].iter().all(|v| v.is_nan()));
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert_eq!(WORLD.with(|w| w.borrow()[0].damage), 10.);
}

#[test]
fn copied_geometry_and_world_transforms_share_exact_keys_only_within_callback() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    ATTACK_MODE.with(|mode| mode.set(1));
    for callback in 0..2 {
        let mut current = sample;
        current.generation += callback;
        current.update += callback;
        let _lease = game_reader::cached::SampleLease::install(Some(current));
        let _budget = game_reader::queries::CaptureLease::acquire();
        READS.with(|reads| reads.borrow_mut().clear());
        for _consumer in 0..3 {
            let data = unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.unwrap();
            assert_eq!((data.node, data.size, data.power), (9, 2., 7.));
            let local = native::Vector3 { x: data.x, y: data.y, z: data.z };
            let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
            unsafe { game_reader::queries::joint_position(object, data.node, &local, &mut world, true); }
            assert_eq!([world.x, world.y, world.z], [1., 2., 3.]);
        }
        assert_eq!(READS.with(|r| r.borrow().iter().filter(|&&name| name == "attack_geometry").count()), 1);
        assert_eq!(READS.with(|r| r.borrow().iter().filter(|&&name| name == "joint_position").count()), 1);
        for (slot, secondary, id) in [(1, false, 1), (0, true, 1), (0, false, 2)] {
            let other = unsafe { native::module_accessor(id) };
            assert!(unsafe { game_reader::queries::copied_attack_geometry(other, slot, secondary) }.is_some());
        }
        for (node, x, transform) in [(10, 1., true), (9, -0., true), (9, 0., true), (9, 1., false)] {
            let local = native::Vector3 { x, y: 2., z: 3. };
            let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
            unsafe { game_reader::queries::joint_position(object, node, &local, &mut world, transform); }
        }
        let metrics = game_reader::queries::capture_metrics();
        assert_eq!((metrics.geometry, metrics.joints, metrics.reads, metrics.exhausted), (4, 5, 9, 0));
        assert!(game_reader::cached::complete());
    }
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_some());
        WORLD.with(|world| world.borrow_mut()[0].active = false);
        READS.with(|reads| reads.borrow_mut().clear());
        assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
        assert!(READS.with(|reads| reads.borrow().is_empty()));
    }
    let _lease = game_reader::cached::SampleLease::install(None);
    READS.with(|reads| reads.borrow_mut().clear());
    assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
    assert!(READS.with(|reads| reads.borrow().is_empty()));
}

#[test]
fn copied_geometry_rejects_reentry_identity_loss_and_snapshot_phase_before_reuse() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    for mode in [0, 1, 2, 3] {
        WORLD.with(|w| w.borrow_mut()[0].active = true);
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        ATTACK_MODE.with(|value| value.set(mode));
        let result = unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) };
        assert_eq!(result.is_some(), mode == 1);
        let before = READS.with(|reads| reads.borrow().len());
        if mode == 0 {
            assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
            assert_eq!(READS.with(|reads| reads.borrow().len()), before);
        }
        if mode <= 1 {
            let phase = game_reader::queries::SnapshotOnlyLease::acquire();
            assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
            drop(phase);
        }
        assert!(unsafe { game_reader::queries::copied_attack_geometry(object, 0, false) }.is_none());
        assert_eq!(READS.with(|reads| reads.borrow().len()), before);
    }
}

fn copied_status_test_sample() -> game_reader::sampling::FighterSample {
    use game_reader::sampling::Source;
    reset();
    game_reader::baseline::NativeSource.fighter(1).unwrap()
}

#[test]
fn copied_status_categories_cover_verified_ranges_without_native_reads() {
    use kirby_assist_core::fighters::native_states::status as s;
    let _guard = TEST_LOCK.lock().unwrap();
    let mut fighter = copied_status_test_sample();
    READS.with(|r| r.borrow_mut().clear());
    for current in (s::DAMAGE_SONG_START..=s::DAMAGE_SONG_END)
        .chain(s::DAMAGE_SLEEP_START..=s::SLEEP_END)
    {
        fighter.status = current;
        assert!(fighter.status_facts().sleeping, "sleep status {current:#x}");
    }
    for current in [s::DAMAGE_SONG_START - 1, s::DAMAGE_SONG_END + 1,
        s::DAMAGE_SLEEP_START - 1, s::SLEEP_END + 1]
    {
        fighter.status = current;
        assert!(!fighter.status_facts().sleeping);
    }
    for current in s::DOWN..=s::DOWN_REFLECT_LR {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(facts.knockdown);
        assert_eq!(facts.getup, (s::DOWN_STAND..=s::DOWN_STAND_ATTACK).contains(&current));
    }
    for current in s::FURAFURA_STAND..=s::FURAFURA_END {
        fighter.status = current;
        assert!(fighter.status_facts().stunned);
        assert!(!fighter.status_facts().knockdown);
    }
    for current in [s::SHIELD_BREAK_FLY, s::SHIELD_BREAK_FALL, s::SHIELD_BREAK_DOWN,
        s::DAMAGE, s::DAMAGE_FLY]
    {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(!facts.stunned && !facts.knockdown && !facts.getup);
    }
    for current in [s::BURY - 1, s::BURY, s::BURY + 1] {
        fighter.status = current;
        assert_eq!(fighter.status_facts().buried, current == s::BURY);
    }
    assert!(READS.with(|r| r.borrow().is_empty()));
}

#[test]
fn copied_recovery_and_special_facts_are_narrow_and_kind_specific() {
    use kirby_assist_core::fighters::{fighter_kinds as kind,
        native_states::{fighter_status as fs, status as s}};
    let _guard = TEST_LOCK.lock().unwrap();
    let mut fighter = copied_status_test_sample();
    READS.with(|r| r.borrow_mut().clear());
    for current in s::CLIFF_ATTACK..=s::CLIFF_JUMP3 {
        fighter.status = current;
        assert!(fighter.status_facts().ledge_recovery);
    }
    for current in [s::CLIFF_CATCH_MOVE, s::CLIFF_CATCH, s::CLIFF_WAIT, s::CLIFF_JUMP3 + 1] {
        fighter.status = current;
        assert!(!fighter.status_facts().ledge_recovery);
    }
    for current in [s::FALL_SPECIAL, s::LANDING_FALL_SPECIAL] {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert_eq!(facts.special_fall, current == s::FALL_SPECIAL);
        assert!(!facts.special);
    }
    fighter.kind = -1;
    for current in s::SPECIAL_N..=s::SPECIAL_LW {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(facts.special);
        assert_eq!(facts.up_special, current == s::SPECIAL_HI);
    }
    fighter.kind = kind::KIRBY;
    for current in [fs::KIRBY_SPECIAL_HI2, fs::KIRBY_SPECIAL_HI3, fs::KIRBY_SPECIAL_HI4] {
        fighter.status = current;
        let facts = fighter.status_facts();
        assert!(facts.special && facts.up_special);
        fighter.kind = -1;
        let facts = fighter.status_facts();
        assert!(!facts.special && !facts.up_special);
        fighter.kind = kind::KIRBY;
    }
    fighter.status = -1;
    fighter.previous_status = s::SPECIAL_HI;
    assert_eq!(fighter.status_facts(), game_reader::sampling::StatusFacts::default());
    assert!(READS.with(|r| r.borrow().is_empty()));
}

#[test]
fn baseline_captures_resources_contact_permissions_stocks_and_stage_without_repeat_reads() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let fighter = sample.fighter(1, Instant::now()).unwrap();
    assert_eq!(sample.stage_id, Some(7));
    assert_eq!(fighter.stocks, None);
    assert!(!READS.with(|reads| reads.borrow().contains(&"stock_count")));
    let shield = fighter.additional.shield.unwrap();
    assert_eq!((shield.current, shield.maximum), (40., 50.));
    let jumps = fighter.additional.jumps.unwrap();
    assert_eq!((jumps.used, jumps.maximum, jumps.remaining()), (1, 2, 1));
    assert_eq!(fighter.additional.ground_contact, [true, false, false, false]);
    assert_eq!(fighter.additional.hit_status, Some(0));
    let object = unsafe { native::module_accessor(1) };
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    let before = READS.with(|r| r.borrow().len());
    for _ in 0..8 {
        assert_eq!(unsafe { game_reader::cached::work_float(object, 0x6) }, 40.);
        assert_eq!(unsafe { game_reader::cached::work_float(object, 0x8) }, 50.);
        assert_eq!(unsafe { game_reader::cached::work_int(object, 0x10000002) }, 1);
        assert_eq!(unsafe { game_reader::queries::whole_hit_status(object, 0) }, 0);
        assert!(unsafe { game_reader::queries::ground_touch(object, 0x8) });
        for term in game_reader::sampling::OBSERVED_TRANSITIONS {
            assert!(unsafe { game_reader::queries::transition_enabled(object, term) });
        }
    }
    assert_eq!(READS.with(|r| r.borrow().len()), before);
    assert!(game_reader::cached::complete());
}

#[test]
fn coordinator_capture_survives_unavailable_recording_storage() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    RECORDED_SAMPLES.with(|samples| samples.set(0));
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let cost_before = game_reader::capture_profile::additional_native_reads();
    let sample = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(game_reader::capture_profile::additional_native_reads() - cost_before, 0);
    assert_eq!(sample.fighter(1, Instant::now()).unwrap().stocks, None);
    assert_eq!(sample.fighter(2, Instant::now()).unwrap().damage, 20.);
    assert!(sample.fighters.iter().flatten().all(|fighter|
        fighter.additional.surfaces.iter().all(Option::is_none)));
    READS.with(|reads| {
        let reads = reads.borrow();
        for name in ["ground_touch_position", "ground_touch_normal", "ground_touch_material"] {
            assert_eq!(reads.iter().filter(|read| **read == name).count(), 0);
        }
        assert_eq!(reads.iter().filter(|read| **read == "stock_count").count(), 0);
    });
    assert!(unsafe { game_reader::coordinator::capture_current(&sample, 0) });
    assert_eq!(RECORDED_SAMPLES.with(|samples| samples.get()), 0);
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        let fresh = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
        assert_ne!(fresh.identity(), sample.identity());
        assert_eq!(game_reader::cached::current().unwrap().identity(), sample.identity());
        assert!(!unsafe { game_reader::coordinator::capture_current(&sample, 0) });
    }
    assert!(sample.fighter(1, sample.captured + Duration::from_millis(36)).is_none());
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let next = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(next.generation, sample.generation);
    assert!(next.update > sample.update);
    assert_eq!(RECORDED_SAMPLES.with(|samples| samples.get()), 0);
    READY.with(|ready| ready.set(false));
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::coordinator::packet_fence().is_none());
}

#[test]
fn object_capture_requires_demand_and_keeps_remembered_identities_without_storage() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let id = 0x10000001;
    WORLD.with(|world| world.borrow_mut().push(Box::new(native::Object {
        id, damage: 0., stopped: false, active: true, status: 0,
    })));
    unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    READS.with(|reads| reads.borrow_mut().clear());
    assert!(unsafe { game_reader::objects::collect_if_requested(false) }.iter().all(Option::is_none));
    assert!(READS.with(|reads| reads.borrow().is_empty()));
    let cost_before = game_reader::capture_profile::additional_native_reads();
    let objects = unsafe { game_reader::objects::collect_if_requested(true) };
    assert_eq!(game_reader::capture_profile::additional_native_reads() - cost_before, 16);
    assert_eq!(objects.iter().flatten().map(|object| object.id).collect::<Vec<_>>(), [id]);
    READS.with(|reads| {
        let reads = reads.borrow();
        assert_eq!(reads.iter().filter(|read| **read == "attack_active").count(), 8);
        assert_eq!(reads.len(), 19); // Includes final status, kind and owner validation.
    });
    RECORDED_SAMPLES.with(|samples| samples.set(0));
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert!(game_reader::objects::latest(&sample).is_none());
    game_reader::publish_objects(&sample, objects);
    assert_eq!(game_reader::objects::latest(&sample).unwrap().iter().flatten()
        .map(|object| object.id).collect::<Vec<_>>(), [id]);
    assert_eq!(RECORDED_SAMPLES.with(|samples| samples.get()), 0);
    let fresh = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_ne!(fresh.identity(), sample.identity());
    assert_eq!(game_reader::objects::latest(&sample).unwrap().iter().flatten()
        .map(|object| object.id).collect::<Vec<_>>(), [id]);
    assert!(game_reader::objects::latest(&fresh).is_none());
    game_reader::objects::while_snapshot_locked(|| {
        game_reader::objects::clear();
        assert!(game_reader::objects::latest(&sample).is_none());
    });
    assert!(game_reader::objects::latest(&sample).is_none());
    unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    WORLD.with(|world| world.borrow_mut().last_mut().unwrap().active = false);
    assert!(unsafe { game_reader::objects::collect_if_requested(true) }.iter().all(Option::is_none));
}

#[test]
fn baseline_surface_prefetch_is_suspended_but_explicit_recording_capture_remains() {
    use game_reader::sampling::Source;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let fighter = game_reader::baseline::NativeSource.fighter(1).unwrap();
    assert_eq!(fighter.additional.ground_contact, [true, false, false, false]);
    assert!(fighter.additional.surfaces.iter().all(Option::is_none));
    READS.with(|reads| {
        let reads = reads.borrow();
        for name in ["ground_touch_position", "ground_touch_normal", "ground_touch_material"] {
            assert_eq!(reads.iter().filter(|read| **read == name).count(), 0);
        }
    });
    let fighter = game_reader::baseline::NativeSource::with_surfaces(false).fighter(1).unwrap();
    assert!(fighter.additional.surfaces.iter().all(Option::is_none));
    let fighter = game_reader::baseline::NativeSource::with_surfaces(true).fighter(1).unwrap();
    assert!(fighter.additional.surfaces[0].is_some());
    assert!(!CAPTURE_ENABLED.with(|enabled| enabled.get()));
}

#[test]
fn baseline_rejects_nonfinite_xy_before_native_dead_area_probe() {
    use game_reader::sampling::Source;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let fighter = game_reader::baseline::NativeSource.fighter(1).unwrap();
    assert_eq!(fighter.additional.battle.unwrap().dead_area, 1);
    assert_eq!(READS.with(|reads| reads.borrow().iter()
        .filter(|name| **name == "check_dead_area").count()), 1);
    for axis in 0..2 {
        for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut position = [1., 0.];
            position[axis] = invalid;
            POSITION_OVERRIDE.with(|override_position| override_position.set(Some(position)));
            READS.with(|reads| reads.borrow_mut().clear());
            assert!(game_reader::baseline::NativeSource.fighter(1).is_none());
            assert!(!READS.with(|reads| reads.borrow().contains(&"check_dead_area")));
        }
    }
}

#[test]
fn invalid_resource_values_remain_unknown_and_cannot_trigger_native_fallback() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    INVALID_RESOURCES.with(|invalid| invalid.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let fighter = sample.fighter(1, Instant::now()).unwrap();
    assert!(fighter.additional.shield.is_none());
    assert!(fighter.additional.jumps.is_none());
    let object = unsafe { native::module_accessor(1) };
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    let before = READS.with(|r| r.borrow().len());
    assert!(unsafe { game_reader::cached::work_float(object, 0x6) }.is_nan());
    assert!(!game_reader::cached::complete());
    assert_eq!(READS.with(|r| r.borrow().len()), before);
}

#[test]
fn lifecycle_snapshots_keep_status_without_combat_reads_or_losing_opponents() {
    use game_reader::sampling::{Sampler, Source};
    use kirby_assist_core::fighters::native_states::{status, situation};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut sampler = Sampler::new();
    for status in [status::DEAD, status::REBIRTH] {
        WORLD.with(|world| world.borrow_mut()[0].status = status);
        READS.with(|reads| reads.borrow_mut().clear());
        let fighter = game_reader::baseline::NativeSource.fighter(1).unwrap();
        assert_eq!(fighter.status, status);
        assert_eq!(fighter.situation, situation::UNAVAILABLE);
        assert!(fighter.additional.shield.is_none());
        assert!(!READS.with(|reads| reads.borrow().contains(&"motion_frame")));
        let mut ids = [None; 16];
        ids[..2].copy_from_slice(&[Some(1), Some(2)]);
        sampler.collect(1, ids, &mut game_reader::baseline::NativeSource, Instant::now());
        assert_eq!(sampler.latest.unwrap().fighters.iter().flatten().count(), 2);
    }
}

#[test]
fn local_death_and_rebirth_reject_samples_but_respawn_reacquires_same_match() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let first = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    for status in [kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH] {
        WORLD.with(|world| world.borrow_mut()[0].status = status);
        assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
        assert!(game_reader::coordinator::latest().is_none());
    }
    WORLD.with(|world| world.borrow_mut()[0].status = 0);
    let respawn = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    assert_eq!(respawn.generation, first.generation);
    assert!(respawn.update > first.update);
    assert_eq!(respawn.local, 1);
    assert_eq!(respawn.fighters.iter().flatten().count(), 2);
}

#[test]
fn consecutive_capture_rejects_out_of_play_local_without_opponent_reads() {
    use kirby_assist_core::fighters::native_states::status;
    let _guard = TEST_LOCK.lock().unwrap();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    for status in [status::DEAD, status::REBIRTH, status::STANDBY, status::ENTRY, status::LOSE] {
        reset();
        let mut controller = live::controller::Controller { connected: 1 };
        let wrapper = (&mut controller as *mut live::controller::Controller).cast();
        let first = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
        WORLD.with(|world| world.borrow_mut()[0].status = status);
        READS.with(|reads| reads.borrow_mut().clear());
        assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
        READS.with(|reads| {
            let reads = reads.borrow();
            let expected_status_reads = if matches!(status, status::DEAD | status::REBIRTH) { 2 } else { 1 };
            assert_eq!(reads.iter().filter(|&&read| read == "status_kind").count(), expected_status_reads);
            assert!(!reads.contains(&"damage_percent"));
        });
        assert!(game_reader::coordinator::packet_fence().is_none());
        WORLD.with(|world| world.borrow_mut()[0].status = 0);
        let next = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
        assert_eq!(next.generation, first.generation);
        assert!(next.update > first.update);
    }
}

#[test]
fn disabled_recording_skips_capture_and_nonfinite_queries_are_unavailable_only() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 2) }, 12.);
        game_reader::queries::observations(|_, _, _| panic!("disabled capture invoked receiver"));
    }
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    assert_eq!(unsafe { game_reader::queries::param_float(object, 10, 3) }, 13.);
    game_reader::queries::controller(-1, None, None, false);
    game_reader::queries::controller(0, Some(game_reader::recording::ControllerState {
        sticks: [f32::NAN; 4], ..Default::default()
    }), None, false);
    game_reader::queries::observations(|queries, controllers, coverage| {
        assert_eq!(queries.len(), 1);
        assert!(controllers.is_empty());
        assert_eq!(coverage.controller_dropped, 2);
    });
}


#[test]
fn existing_geometry_reads_are_deduplicated_bounded_and_reset_per_lease() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    let mut controller = live::controller::Controller { connected: 1 };
    let sample = unsafe { game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0) }.unwrap();
    let object = unsafe { native::module_accessor(1) };
    {
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        unsafe {
            game_reader::queries::cliff_position(object);
            game_reader::queries::cliff_position(object);
            game_reader::queries::copied_attack_geometry(object, 0, false);
            let local = native::Vector3 { x: 1., y: 2., z: 3. };
            let mut world = native::Vector3 { x: 0., y: 0., z: 0. };
            for joint in 0..20 {
                game_reader::queries::joint_position(object, joint, &local, &mut world, true);
            }
        }
        game_reader::queries::finish(sample);
        CAPTURED_GEOMETRY.with(|g| {
            let (details, coverage) = &*g.borrow();
            assert_eq!(details.len(), 16);
            assert_eq!(coverage.deduplicated, 1);
            assert_eq!(coverage.dropped, 6);
            assert_eq!(coverage.unavailable, 1);
            assert_eq!(details[0].kind, 3);
            assert_eq!(&details[0].floats[..3], &[1., 2., 3.]);
            assert_eq!(details[1].availability, 2);
            assert!(details.iter().all(|d| d.update == sample.update && d.object == 1));
        });
    }
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    game_reader::queries::finish(sample);
    CAPTURED_GEOMETRY.with(|g| {
        assert!(g.borrow().0.is_empty());
        assert_eq!(g.borrow().1.dropped, 0);
    });
}

#[test]
fn recording_only_disconnect_and_post_delivery_details() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
    RECORDED_SAMPLES.with(|n| n.set(0));
    let mut controller = live::controller::Controller { connected: 0 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    assert!(unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.is_none());
    assert!(game_reader::coordinator::packet_fence().is_none());
    assert_eq!(RECORDED_SAMPLES.with(|n| n.get()), 0);
    controller.connected = 1;
    assert_eq!(controller.connected, 1);
    let mut sample = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    // Exercise a round previously skipped by the match context sampler.
    sample.update = 5;
    assert_eq!(sample.fighter(2, sample.captured).unwrap().stocks, None);
    assert_eq!(RECORDED_SAMPLES.with(|n| n.get()), 0);
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    let _budget = game_reader::queries::CaptureLease::acquire();
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    use game_reader::recording::Query;
    game_reader::queries::observations(|queries, _, coverage| {
        assert_eq!(coverage.query_dropped, 0);
        assert_eq!(coverage.scope, 1 | 4);
        for id in [1, 2] {
            let count = |key: Query| queries.iter().filter(|q| q.object == id && q.query == key as u16).count();
            assert_eq!(count(Query::TransitionEnabled), 6);
            assert_eq!(count(Query::EffectiveButtonOn), 9);
            assert_eq!(count(Query::EffectiveStickX), 1);
            assert_eq!(count(Query::EffectiveStickY), 1);
            let flags: Vec<_> = queries.iter()
                .filter(|q| q.object == id && q.query == Query::EffectiveCommandFlags as u16)
                .map(|q| (q.args[0], q.value))
                .collect();
            assert_eq!(flags, [(0, 0), (1, 1), (2, 2), (3, i32::MIN as u64)]);
            for timer in [0x10000051, 0x10000004, 0x10000092, 0x10000093, 0x1000009A, 0x10000079] {
                assert!(queries.iter().any(|q| q.object == id && q.query == Query::WorkInt as u16
                    && q.args[0] == timer && q.update == sample.update));
            }
        }
        for key in [Query::SlowRate, Query::TrainingMode, Query::WorldMoveSeed, Query::ManagerEntryCount] {
            assert!(queries.iter().any(|q| q.query == key as u16 && q.update == sample.update));
        }
        for key in [Query::ReservedLaunchX, Query::ReservedLaunchY, Query::AttackerEntry] {
            assert!(queries.iter().any(|q| q.object == 2 && q.query == key as u16));
        }
    });
    let reads = game_reader::queries::capture_metrics().reads;
    // Four command categories per fighter in addition to the 72 other reads.
    assert_eq!(reads, 80);
    unsafe { game_reader::queries::capture_recording_details(&sample); }
    assert_eq!(game_reader::queries::capture_metrics().reads, reads);
}

#[test]
fn recorder_rejects_motion_and_hitstop_drift_independently() {
    use game_reader::baseline::{NativeSource, recording_timing_matches};
    use game_reader::sampling::Source;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut source = NativeSource::for_recording();
    let mut moving = source.fighter(1).unwrap();
    let mut frozen = source.fighter(2).unwrap();
    unsafe {
        assert!(recording_timing_matches(&moving));
        assert!(recording_timing_matches(&frozen));
        moving.frame += 1.;
        assert!(!recording_timing_matches(&moving));
        assert!(recording_timing_matches(&frozen));
        frozen.hitstop = Some(2);
        assert!(!recording_timing_matches(&frozen));
        frozen.hitstop = Some(3);
        WORLD.with(|world| world.borrow_mut()[1].stopped = false);
        assert!(!recording_timing_matches(&frozen));
    }
}

#[test]
fn mapper_reuses_only_a_matching_complete_capture_and_owns_its_clock() {
    use game_reader::coordinator::{sample_mapper, sample_mapper_with_capture};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let mut recorded = unsafe { sample_mapper(wrapper, 0) }.unwrap();
    let previous = recorded.update;
    recorded.local = game_reader::recording::NO_LOCAL_FIGHTER;
    recorded.generation = u64::MAX;
    recorded.update = 10000;
    recorded.fighters[1].as_mut().unwrap().stocks = Some(2);
    let sample = |source, tick| {
        READS.with(|reads| reads.borrow_mut().clear());
        let next = unsafe { sample_mapper_with_capture(wrapper, 0, Some(&(source, tick))) }.unwrap();
        let slots = READS.with(|r| r.borrow().iter().filter(|v| **v == "attack_active").count());
        (next, slots)
    };
    let (shared, slots) = sample(recorded, 77);
    assert_eq!(slots, 0);
    assert_eq!(shared.local, 1);
    assert_ne!(shared.generation, recorded.generation);
    assert_eq!(shared.update, previous + 1);
    assert_eq!(shared.captured, recorded.captured);
    assert_eq!(shared.fighters[1].unwrap().stocks, Some(2));
    assert_eq!(sample(recorded, 78).1, 16);
    for invalid in 0..5 {
        let mut changed = recorded;
        match invalid {
            0 => changed.fighters[1] = None,
            1 => changed.stage_id = Some(99),
            2 => changed.roster_ids.swap(0, 1),
            3 => changed.captured -= std::time::Duration::from_secs(1),
            _ => changed.fighters[0].as_mut().unwrap().frame += 1.,
        }
        let (independent, slots) = sample(changed, 77);
        assert_eq!(slots, 16);
        assert_eq!(independent.fighters[1].unwrap().stocks, None);
    }
}

#[test]
fn assistance_reuses_exact_battle_fields_but_not_other_slots_or_masks() {
    use game_reader::queries as q;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    CAPTURE_ENABLED.with(|enabled| enabled.set(false));
    let mut controller = live::controller::Controller { connected: 1 };
    let wrapper = (&mut controller as *mut live::controller::Controller).cast();
    let sample = unsafe { game_reader::coordinator::sample_mapper(wrapper, 0) }.unwrap();
    let f = sample.fighters[0].unwrap();
    let battle = f.additional.battle.unwrap();
    let _lease = game_reader::cached::SampleLease::install(Some(sample));
    let _budget = q::CaptureLease::acquire();
    let object = unsafe { native::module_accessor(f.id) };
    unsafe {
        assert_eq!(q::cancel_enabled(object), battle.cancel_enabled);
        assert_eq!(q::passable_ground(object), battle.passable_ground);
        assert_eq!(q::is_link(object, 2), f.capture_links[1]);
        assert_eq!(q::attack_infliction_now(object, native::COLLISION_KIND_MASK_HIT), battle.infliction_hit);
        for slot in 0..8 {
            assert_eq!(q::attack_active(object, slot, false), battle.active_attacks & (1 << slot) != 0);
        }
        assert_eq!(q::capture_metrics().reads, 0);
        q::attack_active(object, 0, true);
        q::attack_infliction_now(object, 4);
        assert_eq!(q::capture_metrics().reads, 2);
    }
    CAPTURE_ENABLED.with(|enabled| enabled.set(true));
}

#[test]
fn recorder_objects_preserve_owner_and_reject_ownership_drift() {
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let id = 0x40000001;
    WORLD.with(|world| world.borrow_mut().push(Box::new(native::Object {
        id, damage: 0., stopped: false, active: true, status: 42,
    })));
    unsafe { game_reader::objects::remember(native::module_accessor(id)); }
    let copied = unsafe { game_reader::objects::collect() }.into_iter().flatten().next().unwrap();
    assert_eq!(copied.owner, u64::from(id));
    assert_eq!(copied.status, 42);
    assert_eq!(copied.position, [id as f32, 0., 0.]);
    OWNER_READS.with(|reads| reads.set(0));
    OWNER_DRIFT.with(|drift| drift.set(true));
    let changed = unsafe { game_reader::objects::collect() };
    OWNER_DRIFT.with(|drift| drift.set(false));
    assert!(changed.iter().all(Option::is_none));
}

#[test]
fn recorder_baseline_copies_supported_fighter_facts_without_policy_dependency() {
    use game_reader::sampling::Source;
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    let mut source = game_reader::baseline::NativeSource::for_recording();
    let fighter = source.fighter(1).unwrap();
    assert_eq!((fighter.id, fighter.status, fighter.situation), (1, 0, 0));
    assert_eq!((fighter.motion, fighter.frame, fighter.rate), (123, 2., 1.));
    assert_eq!(fighter.position, [1., 0.]);
    assert_eq!(fighter.damage, 10.);
    assert_eq!(fighter.capture, fighter.capture_links.into_iter().any(|link| link));
    assert!(fighter.additional.transitions.into_iter().all(|enabled| enabled));
    let battle = fighter.additional.battle.unwrap();
    assert_eq!((battle.entry_id, battle.position_z, battle.scale, battle.motion_end), (0, 0., 1., 30.));
    assert!(battle.cancel_enabled);
    assert!(!battle.passable_ground);
    assert_eq!(battle.dead_area, 1);
    let surface = fighter.additional.surfaces[0].unwrap();
    assert_eq!((surface.position, surface.normal, surface.material), ([1., 2.], [0., 1.], 7));
    assert!(fighter.additional.surfaces[1..].iter().all(Option::is_none));
    assert!(unsafe { game_reader::baseline::recording_timing_matches(&fighter) });
}

#[test]
fn recorder_details_rotate_across_larger_rosters_without_losing_base_fighters() {
    use game_reader::recording::{self, Query};
    let _guard = TEST_LOCK.lock().unwrap();
    reset();
    WORLD.with(|world| {
        for id in 3..=5 {
            world.borrow_mut().push(Box::new(native::Object {
                id, damage: id as f32, stopped: false, active: true, status: 0,
            }));
        }
    });
    let mut controller = live::controller::Controller { connected: 1 };
    let mut sample = unsafe {
        game_reader::coordinator::sample_mapper((&mut controller as *mut live::controller::Controller).cast(), 0)
    }.unwrap();
    assert_eq!(sample.fighters.iter().flatten().count(), 5);
    let mut visited = Vec::new();
    for batch in 0..3 {
        sample.update = 1 + batch * recording::DETAIL_STRIDE;
        sample.captured = Instant::now();
        let _lease = game_reader::cached::SampleLease::install(Some(sample));
        let _budget = game_reader::queries::CaptureLease::acquire();
        unsafe { game_reader::queries::capture_recording_details(&sample); }
        game_reader::queries::observations(|queries, _, coverage| {
            let ids: Vec<_> = queries.iter().filter(|query| query.query == Query::EffectiveStickX as u16)
                .map(|query| query.object).collect();
            assert_eq!(ids, if batch == 0 { vec![1, 2] } else if batch == 1 { vec![3, 4] } else { vec![5] });
            assert_eq!(coverage.query_dropped, 0);
            assert_eq!(coverage.scope & 4, 4);
            assert!(queries.iter().all(|query| query.update == sample.update));
            visited.extend(ids);
        });
        assert_eq!(sample.fighters.iter().flatten().count(), 5);
    }
    assert_eq!(visited, vec![1, 2, 3, 4, 5]);
}
