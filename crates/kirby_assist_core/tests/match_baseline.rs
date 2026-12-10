//! Exercise the production coordinator, collector and reuse layer without Switch APIs.
#![allow(dead_code, unused_imports)]
use std::cell::{Cell, RefCell};
static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
use std::time::{Duration, Instant};

thread_local! {
    static WORLD: RefCell<Vec<Box<native::Object>>> = const { RefCell::new(Vec::new()) };
    static READY: Cell<bool> = const { Cell::new(true) };
    static READS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}
mod native {
    use super::*;
    pub const ALL_KINETIC_ENERGY_RESERVES: i32 = -1;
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
    scalar!(pos_x, f32, |o: *mut Object| (*o).id as f32);
    scalar!(pos_y, f32, |_| 0.0);
    scalar!(hitstop_remaining, u64, |_| 3);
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
    pub unsafe fn work_float(_: *mut Object, _: i32) -> f32 {
        READS.with(|r| r.borrow_mut().push("work_float"));
        12.0
    }
    pub unsafe fn work_int(_: *mut Object, _: i32) -> i32 {
        READS.with(|r| r.borrow_mut().push("work_int"));
        4
    }
}
#[path = "."]
mod game_reader {
    pub(crate) use super::native;
    #[path = "../../../src/game_reader/baseline.rs"]
    pub mod baseline;
    #[path = "../../../src/game_reader/cached.rs"]
    pub mod cached;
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
    pub mod observations {
        pub unsafe fn battle_menu_ready_go() -> Option<bool> {
            Some(super::super::READY.with(|r| r.get()))
        }
        pub unsafe fn fighter_ids() -> Option<[Option<u32>; 16]> {
            let mut ids = [None; 16];
            super::super::WORLD.with(|w| {
                for (i, o) in w.borrow().iter().enumerate() {
                    ids[i] = Some(o.id);
                }
            });
            Some(ids)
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
    game_reader::coordinator::invalidate();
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
    assert!(next.update > first.update);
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
    WORLD.with(|w| w.borrow_mut()[0].active = false);
    sampler.collect(
        1,
        ids,
        &mut game_reader::baseline::NativeSource,
        Instant::now(),
    );
    assert!(sampler.latest.is_none());
    assert!(sampler.metrics.rejected > 0);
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
        mapper.find("game::sample_mapper(wrapper, index)").unwrap()
            < mapper
                .find("mapper::admit_mapper_callback(wrapper, index)")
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
    assert!(
        commands.find("install_mapper_if_ready();").unwrap()
            < commands.find("if !RUNTIME_ENABLED").unwrap()
    );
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
