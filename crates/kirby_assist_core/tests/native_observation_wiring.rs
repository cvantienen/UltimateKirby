//! Typecheck the complete production observation/frame modules on the host.
//! Execute copied-ID snapshots and native adapters against local read-only stubs.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::ledge_position::LedgePosition;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::sequence_config::SequenceLibrary;
use kirby_assist_core::shared::observations::battle_objects::FightersInGame;
use std::sync::{atomic::AtomicUsize, Mutex, OnceLock};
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
    static MISALIGNED_GEOMETRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MISALIGNED_ACCESSOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
    reaction: f32,
    guard: u32,
    passive_disabled: bool,
    air_escape: bool,
    guard_enabled: bool,
    special_enabled: bool,
    floor_enabled: bool,
    narrow_platform: bool,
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
            reaction: 60.,
            guard: 0,
            passive_disabled: false,
            air_escape: false,
            guard_enabled: false,
            special_enabled: false,
            floor_enabled: true,
            narrow_platform: false,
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
    pub unsafe fn status_kind(o: *mut Object) -> i32 {
        actor(o).status
    }
    pub unsafe fn situation_kind(o: *mut Object) -> i32 {
        actor(o).situation
    }
    pub unsafe fn is_stop(o: *mut Object) -> bool {
        actor(o).stopped
    }
    pub unsafe fn is_damage_stop(o: *mut Object) -> bool {
        actor(o).stopped
    }
    pub unsafe fn hitstop_remaining(o: *mut Object) -> u64 {
        actor(o).remaining_stop
    }
    pub unsafe fn facing(_: *mut Object) -> f32 {
        1.0
    }
    pub unsafe fn pos_x(o: *mut Object) -> f32 {
        actor(o).position[0]
    }
    pub unsafe fn pos_y(o: *mut Object) -> f32 {
        actor(o).position[1]
    }
    pub unsafe fn pos_z(o: *mut Object) -> f32 {
        actor(o).position[2]
    }
    pub unsafe fn speed_x(o: *mut Object, _: i32) -> f32 {
        actor(o).velocity[0]
    }
    pub unsafe fn speed_y(o: *mut Object, _: i32) -> f32 {
        actor(o).velocity[1]
    }
    pub unsafe fn team(o: *mut Object) -> u64 {
        u64::from(actor(o).id != 1)
    }
    pub unsafe fn attack_infliction_now(o: *mut Object, mask: i32) -> bool {
        assert_eq!(mask, COLLISION_KIND_MASK_HIT);
        actor(o).hit_now
    }
    pub unsafe fn work_int(o: *mut Object, key: i32) -> i32 {
        assert_eq!(key, kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID);
        actor(o).attacker_entry
    }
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
    pub unsafe fn previous_status(o: *mut Object, index: u32) -> i32 {
        assert_eq!(index, 0);
        actor(o).previous_status
    }
    pub unsafe fn fighter_kind(id: u32) -> i32 {
        let object = module_accessor(id);
        if object.is_null() {
            kirby_assist_core::fighters::fighter_kinds::KIRBY
        } else {
            actor(object).kind
        }
    }
    pub unsafe fn link_node_object_id(o: *mut Object, slot: i32) -> u64 {
        assert_eq!(slot, 0);
        actor(o).captor
    }
    pub unsafe fn is_active(id: u32) -> bool {
        !module_accessor(id).is_null()
    }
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
    pub unsafe fn joint_position(
        o: *mut Object,
        _: u64,
        p: *const Vector3,
        out: *mut Vector3,
        _: bool,
    ) {
        let a = actor(o);
        *out = Vector3 {
            x: a.position[0] + (*p).x,
            y: a.position[1] + (*p).y,
            z: a.position[2] + (*p).z,
        };
    }
    pub unsafe fn get_stick_x(_: *mut Object) -> f32 { 0. }
    pub unsafe fn get_stick_y(_: *mut Object) -> f32 { 0. }
    pub unsafe fn game_command_flags(_: *mut Object, _: i32) -> i32 { 0 }
    pub unsafe fn check_button_on(o: *mut Object, button: i32) -> bool {
        assert!(matches!(button, 0x3 | 0x10));
        actor(o).guard & (1 << button) != 0
    }
    pub unsafe fn is_flag(o: *mut Object, _: i32) -> bool {
        actor(o).passive_disabled
    }
    pub unsafe fn transition_enabled(o: *mut Object, term: i32) -> bool {
        use kirby_assist_core::fighters::native_states::transition_terms as t;
        match term {
            t::CONT_ESCAPE_AIR => actor(o).air_escape,
            t::CONT_GUARD_ON => actor(o).guard_enabled,
            t::CONT_SPECIAL_LW => actor(o).special_enabled,
            t::PASSIVE | t::PASSIVE_FB => actor(o).floor_enabled,
            _ => false,
        }
    }
    pub unsafe fn param_float(_: *mut Object, key: u64, _: u64) -> f32 {
        match key {
            super::native_params::PARAM_AIR_ACCEL_Y => 0.08,
            super::native_params::PARAM_AIR_SPEED_Y_STABLE => 2.0,
            super::native_params::PARAM_GROUND_BRAKE => 0.1,
            _ => panic!("unexpected parameter {key}"),
        }
    }
    pub unsafe fn work_float(o: *mut Object, key: i32) -> f32 {
        use kirby_assist_core::fighters::native_states::work_ids as w;
        match key {
            w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME => actor(o).reaction,
            w::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE => 0.0,
            w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X => actor(o).velocity[0],
            w::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y => actor(o).velocity[1],
            _ => panic!("unexpected work field {key}"),
        }
    }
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
struct Menu;
impl Menu {
    fn preview_slot(
        &self,
    ) -> Option<kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot> {
        None
    }
}
struct State {
    session_route: SessionRouteState,
    combat: CombatState,
    presentation: PresentationState,
}
struct SessionRouteState {
    ledge_roster: Option<(FightersInGame, i64)>,
}
struct CombatState {
    ledge: kirby_assist_core::policies::ledge_trap::Runtime,
    ledge_position: Option<LedgePosition>,
}
struct PresentationState {
    settings_menu: Option<Menu>,
}
static STATE: Mutex<State> = Mutex::new(State {
    session_route: SessionRouteState { ledge_roster: None },
    combat: CombatState {
        ledge: kirby_assist_core::policies::ledge_trap::Runtime::new(),
        ledge_position: None,
    },
    presentation: PresentationState {
        settings_menu: None,
    },
});
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<SequenceLibrary>> = OnceLock::new();
static MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
mod attack_sources {
    use super::*;
    pub fn projectiles() -> [Option<kirby_assist_core::fighters::game_and_watch::ProjectileKey>; 32]
    {
        let mut result = [None; 32];
        SOURCES.with(|sources| {
            for (slot, source) in sources
                .borrow()
                .iter()
                .filter(|a| matches!(a.id >> 28, 1 | 4))
                .enumerate()
                .take(32)
            {
                result[slot] = Some(kirby_assist_core::fighters::game_and_watch::ProjectileKey {
                    id: source.id,
                    generation: 1,
                });
            }
        });
        result
    }
    pub fn forget(id: u32) {
        SOURCES.with(|sources| sources.borrow_mut().retain(|a| a.id != id));
    }
    pub fn sources() -> [Option<u32>; 32] {
        SOURCES.with(|sources| {
            let sources = sources.borrow();
            std::array::from_fn(|i| sources.get(i).map(|a| a.id))
        })
    }
}
#[path = "../../../src/game_reader/live/defense/counter.rs"]
mod counter;
#[path = "../../../src/game_reader/live/game_reads/frame.rs"]
mod frame;
#[path = "../../../src/game_reader/live/defense/hitboxes.rs"]
mod hitboxes;
#[path = "../../../src/game_reader/live/game_reads/observations.rs"]
mod observations;
#[path = "../../../src/game_reader/live/defense/reflect.rs"]
mod reflect;
#[path = "../../../src/game_reader/live/survival/tech.rs"]
mod tech;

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
fn ordinary_grab_collector_retains_stopped_identity_without_predicting_a_contact() {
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
    let targets = unsafe { observations::grab_targets(&reads, own.object(), 1) };
    let observed = targets[0].expect("ordinary grab should be collected");
    assert!(contact(context, observed).is_some(), "first={} last={} frame={} rate={} reach={} motion={} pos={:?}", observed.first, observed.last, observed.frame, observed.rate, observed.reach, observed.motion, observed.position);
    assert_ne!(policy.sample(true, context, targets).requested, 0);
    policy.mapped_dodge(0, 2);
    SOURCES.with(|sources| sources.borrow_mut()[0].stopped = true);
    let reads = source_reads();
    let frozen = unsafe { observations::grab_targets(&reads, own.object(), 1) };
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
    assert!(unsafe { observations::grab_targets(&reads, own.object(), 1) }.iter().all(Option::is_none));
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

fn counter_scan(own: &mut Actor) -> Option<kirby_assist_core::fighters::auto_counter::Threat> {
    let reads = source_reads();
    unsafe {
        counter::observe(
            &reads,
            own.object(),
            1,
            kirby_assist_core::fighters::fighter_kinds::LUCINA,
            Some(kirby_assist_core::fighters::auto_counter::Config {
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
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    own.situation = situation::AIR;
    own.special_enabled = false;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::ATTACK_LW3;
    enemy.active = false;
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
        for remaining in [10., f32::NAN, f32::INFINITY] {
            own.reaction = remaining;
            let reads = source_reads();
            assert!(unsafe {
                counter::observe(
                    &reads,
                    own.object(),
                    1,
                    kirby_assist_core::fighters::fighter_kinds::LUCINA,
                    Some(
                        kirby_assist_core::fighters::auto_counter::Config::for_fighter(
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
    use kirby_assist_core::fighters::auto_counter::{Config, Counter};
    use kirby_assist_core::fighters::{fighter_kinds::LUCINA, native_states::{situation, status}};
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
    use kirby_assist_core::shared::native_input::MAPPER_B;
    let mut own = Actor::new(1);
    own.situation = situation::AIR;
    own.special_enabled = false;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::ATTACK_LW3;
    enemy.active = false;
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
                }
                assert!(!policy.awaiting_receipt());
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
                assert_eq!(policy.confirmed_target(), Some(2));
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
fn counter_observer_sees_close_startup_but_not_frozen_animation() {
    let mut own = Actor::new(1);
    own.special_enabled = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = kirby_assist_core::fighters::native_states::status::ATTACK_LW3;
    enemy.active = false;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(counter_scan(&mut own).is_some());
    SOURCES.with(|s| s.borrow_mut()[0].stopped = true);
    assert!(counter_scan(&mut own).is_none());
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn counter_observer_waits_until_slow_close_startup_enters_contact_horizon() {
    use kirby_assist_core::fighters::auto_counter::Counter;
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
    let config = kirby_assist_core::fighters::auto_counter::Config {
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
        (f32::from(first_active) - config.horizon(), true),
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
                kirby_assist_core::fighters::auto_counter::Config::for_fighter(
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
                    &frame::FrameReads::default(),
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
fn nearby_hitboxes_use_geometry_and_situation_instead_of_root_or_startup() {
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
                        &frame::FrameReads::default(),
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
    let mut own = Actor::new(1);
    for id in [2, 0x10000002, 0x40000002] {
        let mut enemy = Box::new(Actor::new(id));
        enemy.position[0] = 200.;
        enemy.geometry.x = -200.;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        assert!(unsafe {
            observations::incoming_fighter_attack(
                &frame::FrameReads::default(),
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
    use kirby_assist_core::policies::autopilot_guard::{Envelope, IncomingAssessment};
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    for (active, offset, motion, status, expected) in [
        (true, 0., 0, status::WAIT, 0),
        // A catalog/side-special root warning cannot overwrite an observed miss.
        (true, 80., kirby_assist_core::shared::timing::motion_hash("attack_lw3"), status::SPECIAL_S, 1),
        (true, f32::NAN, 0, status::WAIT, 2),
        (false, 0., kirby_assist_core::shared::timing::motion_hash("attack_lw3"), status::WAIT, 3),
        (false, 0., 0, status::SPECIAL_S, 2),
    ] {
        let mut enemy = Box::new(Actor::new(2));
        enemy.active = active;
        enemy.geometry.y = offset + 8.;
        enemy.motion = motion;
        enemy.status = status;
        SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
        let reads = frame::FrameReads::default();
        let assessment = unsafe {
            observations::incoming_fighter_assessment(
                &reads, own.object(), 1, [0.; 2], [0.; 2], Envelope::default(),
            )
        };
        assert_eq!(assessment.source(), Some(2));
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
            _ => assert!(matches!(assessment, IncomingAssessment::CatalogEstimate { .. })),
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
    use kirby_assist_core::policies::autopilot_guard::{Envelope, IncomingAssessment};
    let reads = frame::FrameReads::default();
    let evidence = IncomingAssessment::ObservedGeometry { source: Some(2), time: Some(3.), hit: true };
    assert_eq!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || evidence), evidence);
    assert!(reads.guard_threat(1, [0.; 2], [0.; 2], Envelope::default(), || panic!("cached boolean must not rescan")));
    assert_eq!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || panic!("cached evidence must not rescan")), evidence);
}

#[test]
fn repeated_guard_consumers_share_one_scan_but_changed_inputs_refresh_it() {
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
            &frame::FrameReads::default(),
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
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.position = [200., 100., 0.];
    enemy.geometry.x = f32::NAN;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(!unsafe {
        observations::incoming_fighter_attack(
            &frame::FrameReads::default(), own.object(), 1, [0.; 2], [0.; 2],
            kirby_assist_core::policies::autopilot_guard::Envelope::default(),
        )
    });
    SOURCES.with(|s| s.borrow_mut().clear());
}

#[test]
fn unavailable_active_geometry_preserves_conservative_guard_warning() {
    let mut own = Actor::new(1);
    let mut enemy = Box::new(Actor::new(2));
    enemy.geometry.x = f32::NAN;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(unsafe {
        observations::incoming_fighter_attack(
            &frame::FrameReads::default(),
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
    let mut own = Actor::new(1);
    SOURCES.with(|s| *s.borrow_mut() = vec![Box::new(Actor::new(2))]);
    MISALIGNED_GEOMETRY.with(|flag| flag.set(true));
    let threat = unsafe {
        observations::incoming_fighter_attack(
            &frame::FrameReads::default(),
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
    let mut own = Actor::new(1);
    SOURCES.with(|s| *s.borrow_mut() = vec![Box::new(Actor::new(2))]);
    MISALIGNED_ACCESSOR.with(|flag| flag.set(true));
    let threat = unsafe {
        observations::incoming_fighter_attack(
            &frame::FrameReads::default(),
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
    let mut own = Actor::new(1);
    own.stopped = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.position[0] = 50.;
    SOURCES.with(|s| *s.borrow_mut() = vec![enemy]);
    assert!(!unsafe {
        observations::incoming_fighter_attack(
            &frame::FrameReads::default(),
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
    let mut own = Actor::new(1);
    SOURCES.with(|s| *s.borrow_mut() = vec![Box::new(Actor::new(2))]);
    INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.set(true));
    let threat = unsafe {
        observations::incoming_fighter_attack(
            &frame::FrameReads::default(),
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
                    &frame::FrameReads::default(),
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
                    &frame::FrameReads::default(),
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
                    &frame::FrameReads::default(),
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
fn native_tech_feedback_retains_delivery_and_advances_frozen_pose_lockout() {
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
                &frame::FrameReads::default(),
                own.object(),
                true,
                5.,
                false,
                kirby_assist_core::shared::survival::tech_prediction::Body::default(),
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
            7,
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
fn native_floor_contact_and_airborne_forecast_share_guard_delivery_without_mode_holds() {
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
            input.sample_with_native_delivery(true, true, 28, context, reaction, 12, 7, guard)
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
            &frame::FrameReads::default(),
            own.object(),
            true,
            5.,
            stopped,
            kirby_assist_core::shared::survival::tech_prediction::Body::default(),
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
            &frame::FrameReads::default(),
            own.object(),
            true,
            5.,
            stopped,
            body,
        )
    }
}

#[test]
fn native_grounded_flame_choke_validates_captor_and_release_predecessor() {
    use kirby_assist_core::fighters::fighter_kinds;
    use kirby_assist_core::fighters::native_states::fighter_status;
    use kirby_assist_core::fighters::native_states::situation;
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::shared::survival::tech_prediction::Body;
    let mut own = Actor::new(1);
    own.status = status::CATCHED_GANON;
    own.captor = 2;
    let mut captor = Box::new(Actor::new(2));
    captor.kind = fighter_kinds::GANONDORF;
    captor.status = fighter_status::GANON_SPECIAL_S_CATCH;
    captor.frame = 27.;
    SOURCES.with(|s| *s.borrow_mut() = vec![captor]);
    LINKS.with(|l| l.set(1));
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        Some(4.)
    );
    for scenario in 0..7 {
        SOURCES.with(|s| {
            let mut s = s.borrow_mut();
            let captor = &mut s[0];
            captor.kind = fighter_kinds::GANONDORF;
            captor.status = fighter_status::GANON_SPECIAL_S_CATCH;
            captor.situation = situation::GROUND;
            captor.stopped = false;
            captor.frame = 27.;
            match scenario {
                0 => captor.kind = fighter_kinds::KIRBY,
                1 => captor.status = fighter_status::GANON_SPECIAL_AIR_S_CATCH,
                2 => captor.situation = situation::AIR,
                3 => captor.stopped = true,
                4 => captor.frame = f32::NAN,
                5 => own.captor = u64::MAX,
                _ => LINKS.with(|l| l.set(0)),
            }
        });
        assert_eq!(
            assess_native_tech(&mut own, Body::default()).contact_in,
            None,
            "scenario {scenario}"
        );
        own.captor = 2;
    }
    SOURCES.with(|s| {
        let mut s = s.borrow_mut();
        s[0].kind = fighter_kinds::GANONDORF;
        s[0].status = fighter_status::GANON_SPECIAL_S_CATCH;
        s[0].frame = 27.;
    });
    LINKS.with(|l| l.set(1));
    own.situation = situation::AIR;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
    own.situation = situation::GROUND;
    own.stopped = true;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
    own.stopped = false;
    own.air_escape = true;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
    own.air_escape = false;
    SOURCES.with(|s| s.borrow_mut().clear());
    LINKS.with(|l| l.set(0));
    own.status = status::CATCHED_AIR_END_GANON;
    own.previous_status = status::CATCHED_GANON;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        Some(0.)
    );
    for previous in [
        status::CATCHED_AIR_GANON,
        status::CATCHED_AIR_FALL_GANON,
        status::WAIT,
    ] {
        own.previous_status = previous;
        assert_eq!(
            assess_native_tech(&mut own, Body::default()).contact_in,
            None
        );
    }
    own.previous_status = status::CATCHED_GANON;
    own.floor_enabled = false;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
    own.floor_enabled = true;
    own.passive_disabled = true;
    assert_eq!(
        assess_native_tech(&mut own, Body::default()).contact_in,
        None
    );
    for aerial in [status::CATCHED_AIR_GANON, status::CATCHED_AIR_FALL_GANON] {
        own.status = aerial;
        assert_eq!(
            assess_native_tech(&mut own, Body::default()).contact_in,
            None
        );
    }
}

#[test]
fn native_tech_forecast_uses_resolved_tuned_body_and_rejects_invalid_geometry() {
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
            7,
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
            7,
            false,
        );
        assert!(output.press);
        assert_eq!(output.owns_guard, takeover);
    }
}

#[test]
fn real_frame_cache_keeps_sixteen_actor_roster_copies_scoped_to_one_observation() {
    let _lock = ROSTER_TEST_LOCK.lock().unwrap();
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
    let _lock = ROSTER_TEST_LOCK.lock().unwrap();
    struct ResetSample;
    impl Drop for ResetSample {
        fn drop(&mut self) {
            CURRENT_SAMPLE.with(|sample| sample.set(None));
            STATE.lock().unwrap().session_route.ledge_roster = None;
        }
    }
    let _reset = ResetSample;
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
        additional: sampling::AdditionalFighterFacts::default(),
        stocks: None,
    };
    let mut sample = sampling::MatchSample {
        generation: 1,
        update: 1,
        captured: std::time::Instant::now(),
        local: 1,
        stage_id: None,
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
        stopped: true,
        ..fighter
    });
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
        reads.known_guard_clock(1).is_none(),
        "stopped opponents cannot advance guard tails"
    );
    sample.fighters[1].as_mut().unwrap().stopped = false;
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let fresh = frame::FrameReads::default();
    let (id, clock) = fresh.known_guard_clock(1).unwrap();
    assert_eq!(id, 2);
    assert_eq!(
        (clock.motion, clock.frame, clock.rate, clock.stopped),
        (1, 2., 1., false)
    );
}

#[test]
fn capture_stop_link_is_protected_but_partner_tether_does_not_look_like_a_capture() {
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
    use kirby_assist_core::fighters::native_states::status;
    let mut own = Actor::new(1);
    own.hit_now = true;
    let mut enemy = Box::new(Actor::new(2));
    enemy.status = status::SLIP;
    enemy.position = [8.0, 3.0, 0.0];
    enemy.attacker_entry = 7;
    SOURCES.with(|sources| *sources.borrow_mut() = vec![enemy]);
    let snapshot = |own: &mut Actor| unsafe {
        observations::combat_targets(&source_reads(), own.object(), 1, true, false).0[0].unwrap()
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
    own.hit_now = false;
    assert!(
        !snapshot(&mut own).hit_confirmed,
        "last attacker alone can be stale"
    );
    SOURCES.with(|sources| sources.borrow_mut().clear());
}

#[test]
fn counter_observer_invalid_earliest_animation_cannot_erase_valid_contact() {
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
