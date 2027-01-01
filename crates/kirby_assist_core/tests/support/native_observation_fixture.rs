// Included once per test binary so the production modules share its crate root.
#[path = "stable_objects.rs"]
mod stable_objects;
use stable_objects::StableObjects;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::assistance::ledge_trap::LedgeTrap;
use kirby_assist_core::sequence_config::SequenceLibrary;
use std::sync::{atomic::AtomicUsize, Mutex, OnceLock};
#[path = "../../../kirby_assist/src/reader_client/reads/frame.rs"]
mod frame;
use observations as targets;
#[path = "../../../kirby_assist/src/reader_client/grab_forecast.rs"]
mod grab_forecast;
#[path = "opponent_clock.rs"]
mod opponent_clock;
#[path = "native_observation.rs"]
mod game_reader;
#[path = "../../../../crates/game_reader/src/game_reader/grabs.rs"]
mod grabs;
#[path = "../../../kirby_assist/src/reader_client/adapters/hitboxes.rs"]
mod hitboxes;
#[path = "../../../../crates/game_reader/src/game_reader/memory.rs"]
mod memory;
#[path = "../../../../crates/game_reader/src/game_reader/native.rs"]
mod native_abi;
#[path = "../../../kirby_assist/src/reader_client/reads/mod.rs"]
mod observations;
#[path = "../../../../crates/game_reader/src/game_reader/recording.rs"]
mod recording;
#[path = "../../../../crates/game_reader/src/game_reader/scene.rs"]
mod scene;
#[path = "../../../../crates/game_reader/src/game_reader/sampling.rs"]
mod sampling;
use game_reader as game;
use kirby_assist_core::fighters::native_states::{situation, status};
use kirby_assist_core::shared::timing::motion_hash;

struct Menu;
impl Menu {
    fn preview_slot(
        &self,
    ) -> Option<kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot> {
        None
    }
}
struct State {
    combat: CombatState,
    presentation: PresentationState,
}
struct CombatState {
    ledge: kirby_assist_core::assistance::ledge_trap::Runtime,
}
struct PresentationState {
    settings_menu: Option<Menu>,
}
static STATE: Mutex<State> = Mutex::new(State {
    combat: CombatState {
        ledge: kirby_assist_core::assistance::ledge_trap::Runtime::new(),
    },
    presentation: PresentationState {
        settings_menu: None,
    },
});
static PROFILES: OnceLock<FighterProfiles> = OnceLock::new();
static SEQUENCES: OnceLock<Mutex<SequenceLibrary>> = OnceLock::new();
static MANAGER_SLOT: AtomicUsize = AtomicUsize::new(0);
mod attack_sources {
    use super::SOURCES;
    use kirby_assist_core::shared::observations::projectiles::ProjectileKey;
    pub fn projectiles(result: &mut Vec<ProjectileKey>) {
        SOURCES.with(|sources| {
            result.extend(
                sources
                    .borrow()
                    .iter()
                    .filter(|a| matches!(a.id >> 28, 1 | 4))
                    .map(|source| ProjectileKey {
                        id: source.id,
                        generation: 1,
                    }),
            );
        });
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

mod native_params {
    pub const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
    pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
    pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
    pub const PARAM_DAMAGE_FLY_TOP_GRAVITY: u64 = 0x1a58828323;
    pub const PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED: u64 = 0x1d71e21b0b;
}
thread_local! {
    static MISALIGNED_GEOMETRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static MISALIGNED_ACCESSOR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };

    static FIGHTER_PARAM_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static CURRENT_SAMPLE: std::cell::Cell<Option<sampling::MatchSample>> = const { std::cell::Cell::new(None) };
    static LINKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static LINK_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static INVALIDATE_GEOMETRY_ON_SCALE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SOURCES: std::cell::RefCell<StableObjects<Actor>> = const { std::cell::RefCell::new(Vec::new()) };
}
#[repr(C)]
struct Actor {
    header: u64,
    id: u32,
    whole_status: i32,
    searches: u64,
    body: kirby_assist_core::shared::observations::projectile_geometry::Body,
    grab: Result<Option<grabs::Grab>, grabs::ReadError>,
    shield_bubble:
        Option<kirby_assist_core::shared::observations::projectile_geometry::GuardBubble>,
    status: i32,
    situation: i32,
    kind: i32,
    previous_status: i32,
    attacker_entry: i32,
    hit_now: bool,
    hit_latched: bool,
    captor: u64,
    position: [f32; 3],
    scale: f32,
    velocity: [f32; 2],
    gravity: f32,
    stopped: bool,
    remaining_stop: u64,
    hit_status: u64,
    normal_hit_frame: f32,
    reaction: f32,
    dodge_clocks: [i32; 2],
    changing_status: bool,
    guard: u32,
    passive_disabled: bool,
    air_escape: bool,
    guard_enabled: bool,
    special_enabled: bool,
    floor_enabled: bool,
    contacts: [bool; 4],
    narrow_platform: bool,
    active: bool,
    motion: u64,
    frame: f32,
    geometry: native_abi::AttackGeometry,
}
impl Actor {
    fn new(id: u32) -> Self {
        let mut geometry: native_abi::AttackGeometry = unsafe { std::mem::zeroed() };
        geometry.power = 5.;
        geometry.target_category = 0x3f;
        geometry.target_part = 0x1f;
        geometry.shield = 1;
        geometry.properties_known = 1;
        geometry.y = 8.;
        geometry.size = 2.;
        geometry.situation = situation::ATTACK_GROUND_MASK;
        Self {
            whole_status: 0,
            searches: 0,
            body: kirby_assist_core::shared::observations::projectile_geometry::Body::Unsupported,
            grab: Ok(None),
            shield_bubble: None,
            header: 0,
            id,
            status: status::WAIT,
            situation: situation::GROUND,
            kind: kirby_assist_core::fighters::fighter_kinds::KIRBY,
            previous_status: status::WAIT,
            attacker_entry: -1,
            hit_now: false,
            hit_latched: false,
            captor: u64::MAX,
            position: [0.; 3],
            scale: 1.,
            velocity: [0.; 2],
            gravity: 0.08,
            stopped: false,
            remaining_stop: 0,
            hit_status: 0,
            normal_hit_frame: 0.,
            reaction: 60.,
            dodge_clocks: [0; 2],
            changing_status: false,
            guard: 0,
            passive_disabled: false,
            air_escape: false,
            guard_enabled: false,
            special_enabled: false,
            floor_enabled: true,
            contacts: [false; 4],
            narrow_platform: false,
            active: true,
            motion: motion_hash("attack_lw3"),
            frame: 1.,
            geometry,
        }
    }
    fn at(id: u32, x: f32) -> Self {
        Self {
            position: [x, 0., 0.],
            ..Self::new(id)
        }
    }

    fn down_tilt(id: u32) -> Self {
        Self {
            status: status::ATTACK_LW3,
            ..Self::new(id)
        }
    }

    fn object(&mut self) -> *mut native_abi::Object {
        (self as *mut Self).cast()
    }
}
static ROSTER_TEST_LOCK: Mutex<()> = Mutex::new(());

fn set_sources(actors: impl IntoIterator<Item = Actor>) {
    SOURCES.with(|sources| *sources.borrow_mut() = actors.into_iter().map(Box::new).collect());
}

fn source_reads() -> frame::FrameReads {
    let mut roster = [None; 16];
    SOURCES.with(|sources| {
        let sources = sources.borrow();
        let fighters = sources.iter().filter(|actor| actor.id >> 28 == 0);
        for (slot, fighter) in roster.iter_mut().zip(fighters) {
            *slot = Some(fighter.id);
        }
    });
    frame::FrameReads::with_roster(roster)
}

struct ObservationTestGuard(std::sync::MutexGuard<'static, ()>);
impl Drop for ObservationTestGuard {
    fn drop(&mut self) {
        MISALIGNED_GEOMETRY.set(false);
        MISALIGNED_ACCESSOR.set(false);
        CURRENT_SAMPLE.with(|sample| sample.set(None));
        SOURCES.with(|sources| sources.borrow_mut().clear());
        LINKS.with(|links| links.set(0));
        LINK_READS.with(|reads| reads.set(0));
        INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.set(false));
    }
}
fn observation_test() -> ObservationTestGuard {
    ObservationTestGuard(
        ROSTER_TEST_LOCK
            .lock()
            .unwrap_or_else(|error| error.into_inner()),
    )
}

fn spacing_target(reads: &frame::FrameReads, own: &mut Actor)
    -> Option<kirby_assist_core::shared::observations::gameplay::Opponent>
{
    unsafe { observations::spacing_opponent_ranked(reads, own.object(), 1, None) }
}
