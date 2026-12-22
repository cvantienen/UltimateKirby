// Expand separately in each host binary; actors and samples stay thread-local.
macro_rules! observation_fixture {
    (stop { $($stop_field:ident: $stop_ty:ty = $stop_value:expr),* $(,)? }
     floor { $($floor_field:ident: $floor_ty:ty = $floor_value:expr),* $(,)? }) => {
mod native_params {
    pub const PARAM_GROUND_BRAKE: u64 = 0x0c8cc9db76;
    pub const PARAM_AIR_ACCEL_Y: u64 = 0xba18057d9;
    pub const PARAM_AIR_SPEED_Y_STABLE: u64 = 0x12ec5626fe;
    pub const PARAM_DAMAGE_FLY_TOP_GRAVITY: u64 = 0x1a58828323;
    pub const PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED: u64 = 0x1d71e21b0b;
}
thread_local! {
    static FIGHTER_PARAM_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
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
    whole_status: i32,
    searches: u64,
    body: kirby_assist_core::shared::observations::projectile_geometry::Body,
    grab: Result<Option<grabs::Grab>, grabs::ReadError>,
    shield_bubble: Option<kirby_assist_core::shared::observations::projectile_geometry::GuardBubble>,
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
    stopped: bool,
    remaining_stop: u64,
    $($stop_field: $stop_ty,)*
    reaction: f32,
    dodge_clocks: [i32; 2],
    changing_status: bool,
    guard: u32,
    passive_disabled: bool,
    air_escape: bool,
    guard_enabled: bool,
    special_enabled: bool,
    floor_enabled: bool,
    $($floor_field: $floor_ty,)*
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
        geometry.situation =
            kirby_assist_core::fighters::native_states::situation::ATTACK_GROUND_MASK;
        Self {
            whole_status: 0,
            searches: 0,
            body: kirby_assist_core::shared::observations::projectile_geometry::Body::Unsupported,
            grab: Ok(None),
            shield_bubble: None,
            header: 0,
            id,
            status: kirby_assist_core::fighters::native_states::status::WAIT,
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            kind: kirby_assist_core::fighters::fighter_kinds::KIRBY,
            previous_status: kirby_assist_core::fighters::native_states::status::WAIT,
            attacker_entry: -1,
            hit_now: false,
            hit_latched: false,
            captor: u64::MAX,
            position: [0.; 3],
            scale: 1.,
            velocity: [0.; 2],
            stopped: false,
            remaining_stop: 0,
            $($stop_field: $stop_value,)*
            reaction: 60.,
            dodge_clocks: [0; 2],
            changing_status: false,
            guard: 0,
            passive_disabled: false,
            air_escape: false,
            guard_enabled: false,
            special_enabled: false,
            floor_enabled: true,
            $($floor_field: $floor_value,)*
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
static ROSTER_TEST_LOCK: Mutex<()> = Mutex::new(());

fn source_reads() -> frame::FrameReads {
    let reads = frame::FrameReads::default();
    {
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

struct ObservationTestGuard(std::sync::MutexGuard<'static, ()>);
impl Drop for ObservationTestGuard {
    fn drop(&mut self) {
        CURRENT_SAMPLE.with(|sample| sample.set(None));
        SOURCES.with(|sources| sources.borrow_mut().clear());
        LINKS.with(|links| links.set(0));
        LINK_READS.with(|reads| reads.set(0));
        INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.set(false));
        STATE.lock().unwrap().session_route.ledge_roster = None;
    }
}
fn observation_test() -> ObservationTestGuard {
    // FrameReads uses STATE.try_lock(), so serialize readers as well as writers.
    ObservationTestGuard(ROSTER_TEST_LOCK.lock().unwrap_or_else(|error| error.into_inner()))
}
    };
}
