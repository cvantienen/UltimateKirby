//! Auxiliary scalar reads are reusable only inside the current synchronous sample lease.
use super::{cached, native};
use std::cell::RefCell;
use std::time::Instant;

const CAPACITY: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
enum Query {
    MotionEndFrame = 1,
    NormalHitFrame = 2,
    CancelFrame = 3,
    ParamFloat = 4,
    IsFlag = 5,
    TransitionEnabled = 6,
    CheckButtonOn = 7,
    AttackInflictionNow = 8,
    AttackActive = 9,
    Scale = 11,
    PosZ = 12,
    PassableGround = 13,
    ClatterTime = 14,
    LinkNodeObjectId = 15,
    TeamOwnerId = 16,
    CancelEnabled = 17,
    RayCheck = 18,
    CheckDeadArea = 19,
    WorkFloat = 20,
    WorkInt = 21,
    PreviousStatus = 22,
    DamagePercent = 23,
    SpeedX = 24,
    SpeedY = 25,
    IsLink = 26,
    StatusKind = 27,
    SituationKind = 28,
    MotionKind = 29,
    MotionFrame = 30,
    MotionRate = 31,
    Facing = 32,
    Team = 33,
    IsStop = 34,
    IsDamageStop = 35,
    PosX = 36,
    PosY = 37,
    ReservedLaunchX = 38,
    ReservedLaunchY = 39,
    TotalHitStatus = 40,
    AttackerEntry = 41,
    #[cfg(test)]
    EffectiveButtonOn = 42,
    #[cfg(test)]
    EffectiveStickX = 43,
    #[cfg(test)]
    EffectiveStickY = 44,
    #[cfg(test)]
    EffectiveCommandFlags = 45,
    #[cfg(test)]
    KineticType = 46,
    #[cfg(test)]
    SlowRate = 47,
    #[cfg(test)]
    WorldMoveSeed = 48,
    #[cfg(test)]
    AttackContactMask = 49,
    #[cfg(test)]
    AttackStatusContactMask = 50,
}

impl Query {
    fn value_type(self) -> u8 {
        super::recording::query_value_type(self as u16).unwrap()
    }
}

struct Observations {
    queries: [super::recording::QueryObservation; CAPACITY],
    controllers: [super::recording::ControllerObservation; 8],
    controller_len: usize,
    len: usize,
    coverage: super::recording::Coverage,
    geometry: [Option<super::recording::GeometryObservation>; super::recording::GEOMETRY_LIMIT],
    geometry_len: usize,
    geometry_coverage: super::recording::GeometryCoverage,
}
thread_local! {
    static OBSERVATIONS: RefCell<Observations> = RefCell::new(Observations {
        queries: [super::recording::QueryObservation { object: 0, update: 0, captured: Instant::now(), query: 1, value_type: 4, args: [0; 5], value: 0 }; CAPACITY],
        controllers: [super::recording::ControllerObservation { detached: false, mapped_captured: None, index: 0, object: 0, update: 0, captured: Instant::now(), current: false, physical: None, mapped: None }; 8],
        len: 0, controller_len: 0, coverage: super::recording::Coverage::default(),
        geometry: [None; super::recording::GEOMETRY_LIMIT], geometry_len: 0,
        geometry_coverage: super::recording::GeometryCoverage::default(),
    });
}

#[cfg(test)]
pub(crate) fn observations(f: impl FnOnce(&[super::recording::QueryObservation], &[super::recording::ControllerObservation], super::recording::Coverage)) {
    if !super::recorder::enabled() { return; }
    OBSERVATIONS.with(|observations| {
        let observations = observations.borrow();
        // The receiver only encodes Rust values under try_lock: no native call,
        // lease mutation, filesystem I/O or reentry occurs while this is borrowed.
        f(&observations.queries[..observations.len], &observations.controllers[..observations.controller_len], observations.coverage);
    });
}

pub(crate) fn finish(sample: super::sampling::MatchSample) {
    if !recording_enabled() { return; }
    OBSERVATIONS.with(|o| {
        let o = o.borrow();
        let details = o.geometry.map(|g| g.unwrap_or(super::recording::GeometryObservation {
            object: 0, update: 0, captured: sample.captured, kind: 1, availability: 2,
            args: [0; 2], node: 0, floats: [0.; 11], ints: [0; 4],
        }));
        super::recorder::enrich(sample, &o.queries[..o.len], &o.controllers[..o.controller_len],
            o.coverage, &details[..o.geometry_len], o.geometry_coverage);
    });
}

pub(crate) fn recording_enabled() -> bool { super::recorder::enabled() }

/// Capture bounded combat scalars even when no assistance policy requests them.
/// Runs after delivery and reuses identical reads already made by assistance.
#[cfg(test)]
pub(crate) unsafe fn capture_battle_facts(index: i32) {
    if !recording_enabled() { return; }
    let Some(sample) = cached::current().filter(|_| cached::complete()) else { return; };
    macro_rules! capture {
        ($fighter:expr, $read:expr) => { capture!($fighter, $read, None) };
        ($fighter:expr, $read:expr, $object:expr) => {{
            if !capture_admitted(&sample, index, $fighter, $object) {
                unavailable_observation();
                cached::unavailable();
                return;
            }
            $read;
            if !capture_admitted(&sample, index, $fighter, $object) {
                unavailable_observation();
                cached::unavailable();
                return;
            }
        }};
    }
    capture!(None, slow_rate());
    capture!(None, world_move_seed());
    use kirby_assist_core::fighters::native_states::{status, work_ids};
    for fighter in sample.fighters.into_iter().flatten() {
        if matches!(fighter.status, status::DEAD | status::REBIRTH) { continue; }
        capture!(Some(&fighter), ());
        let object = native::module_accessor(fighter.id);
        // Pinned lua_const.rs CONTROL_PAD_BUTTON IDs: attack, special, jump,
        // guard, four appeals, catch. These are game-consumed held states,
        // not physical/remote packets or proof of human/CPU/network origin.
        for button in [0, 1, 2, 3, 5, 6, 7, 8, 9] {
            capture!(Some(&fighter), effective_button_on(object, button), Some(object));
        }
        capture!(Some(&fighter), effective_stick_x(object), Some(object));
        capture!(Some(&fighter), effective_stick_y(object), Some(object));
        // Pinned cpp.rs indexes command categories 1–4 with selectors 0–3.
        for category in 0..4 { capture!(Some(&fighter), effective_command_flags(object, category), Some(object)); }
        capture!(Some(&fighter), clatter_time(object, 0), Some(object));
        capture!(Some(&fighter), kinetic_type(object), Some(object));
        capture!(Some(&fighter), attack_contact_mask(object), Some(object));
        capture!(Some(&fighter), attack_status_contact_mask(object), Some(object));
        // Contact masks are scalar observations, not indexed shape geometry.
        capture!(Some(&fighter), attack_infliction_now(object, 0x4), Some(object)); // pinned COLLISION_KIND_MASK_SHIELD
        record_unavailable_indexed_collision_details(fighter.id, sample.update);
        // The legacy packet bundles these facts behind one validity gate. Retain
        // independent scalar observations when that bundle is unavailable.
        if fighter.additional.battle.is_none() {
            capture!(Some(&fighter), pos_z(object), Some(object));
            capture!(Some(&fighter), scale(object), Some(object));
            capture!(Some(&fighter), motion_end_frame(object), Some(object));
            capture!(Some(&fighter), cancel_enabled(object), Some(object));
            capture!(Some(&fighter), passable_ground(object), Some(object));
            capture!(Some(&fighter), attack_infliction_now(object, native::COLLISION_KIND_MASK_HIT), Some(object));
            for slot in 0..8 { capture!(Some(&fighter), attack_active(object, slot, false), Some(object)); }
        }
        if fighter.motion != 0 {
            capture!(Some(&fighter), cancel_frame(object, fighter.motion, false), Some(object));
        }
        if (status::DAMAGE..=status::DAMAGE_FALL).contains(&fighter.status) {
            capture!(Some(&fighter), work_float(object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X), Some(object));
            capture!(Some(&fighter), work_float(object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y), Some(object));
            capture!(Some(&fighter), work_int(object, work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID), Some(object));
            if fighter.status == status::DAMAGE_FLY {
                capture!(Some(&fighter), is_flag(object, work_ids::FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE), Some(object));
            }
        }
    }
}

#[cfg(test)]
unsafe fn capture_admitted(sample: &super::sampling::MatchSample, index: i32,
    fighter: Option<&super::sampling::FighterSample>, expected_object: Option<*mut native::Object>) -> bool {
    if !cached::complete() || !super::coordinator::capture_current(sample, index) {
        return false;
    }
    let Some(fighter) = fighter.or_else(|| sample.fighters.iter().flatten()
        .find(|fighter| fighter.id == sample.local)) else { return false; };
    if !native::is_active(fighter.id) { return false; }
    let object = native::module_accessor(fighter.id);
    if expected_object.is_some_and(|expected| expected != object) { return false; }
    if admitted_object(object) != Some(fighter.id) { return false; }
    // Object identity alone survives a status transition into result/teardown.
    if native::status_kind(object) != fighter.status { return false; }
    if admitted_object(object) != Some(fighter.id) { return false; }
    if native::motion_kind(object) != fighter.motion { return false; }
    admitted_object(object) == Some(fighter.id)
        && super::coordinator::capture_current(sample, index)
}

/// Final output is observable even when policy admission or receipt publication fails.
/// Preserve independently established route provenance, never infer it from output.
pub(crate) fn final_mapped(index: i32, mapped: super::recording::ControllerState) {
    if !super::recorder::enabled() { return; }
    let current = OBSERVATIONS.with(|o| {
        let o = o.borrow();
        o.controllers[..o.controller_len].iter().any(|c| c.index == index && c.current)
    });
    controller(index, None, Some(mapped), current);
}

pub(crate) fn controller(index: i32, physical: Option<super::recording::ControllerState>, mapped: Option<super::recording::ControllerState>, current: bool) {
    if !super::recorder::enabled() { return; }
    if !(0..8).contains(&index) { dropped_controller(); return; }
    let valid = |state: super::recording::ControllerState| state.sticks.into_iter().chain(state.triggers).all(f32::is_finite);
    if physical.is_some_and(|state| !valid(state)) || mapped.is_some_and(|state| !valid(state)) {
        dropped_controller(); return;
    }
    // Auxiliary read failures revoke assistance, not an already-copied controller
    // packet. current() still requires a fresh local fighter in this lease.
    let Some(sample) = cached::current() else { dropped_controller(); return; };
    OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        observations.coverage.scope |= 2;
        let slot = observations.controllers[..observations.controller_len].iter().position(|c| c.index == index)
            .or_else(|| (observations.controller_len < 8).then_some(observations.controller_len));
        if let Some(slot) = slot {
            let previous = (slot < observations.controller_len).then_some(observations.controllers[slot]);
            if slot == observations.controller_len { observations.controller_len += 1; }
            observations.controllers[slot] = super::recording::ControllerObservation {
                detached: false, mapped_captured: None,
                index, object: if current { sample.local } else { 0 }, update: sample.update, captured: Instant::now(), current,
                physical: physical.or(previous.and_then(|c| c.physical)), mapped,
            };
        } else { observations.coverage.controller_dropped = observations.coverage.controller_dropped.saturating_add(1); }
    });
}

fn dropped_controller() {
    OBSERVATIONS.with(|o| {
        let mut o = o.borrow_mut();
        o.coverage.controller_dropped = o.coverage.controller_dropped.saturating_add(1);
    });
}

fn observe_query(key: Key, value: u64, update: u64) {
    if !super::recorder::enabled() { return; }
    if key.query.value_type() == 4 && !f32::from_bits(value as u32).is_finite() {
        unavailable_observation(); return;
    }
    OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        if observations.len < CAPACITY {
            let index = observations.len;
            observations.queries[index] = super::recording::QueryObservation {
                object: key.id, update, captured: Instant::now(), query: key.query as u16,
                value_type: key.query.value_type(), args: key.args, value,
            };
            observations.len += 1;
        } else { observations.coverage.query_dropped = observations.coverage.query_dropped.saturating_add(1); }
    });
}

fn unavailable_observation() {
    if !super::recorder::enabled() { return; }
    OBSERVATIONS.with(|o| {
        let mut o = o.borrow_mut();
        o.coverage.unavailable_queries = o.coverage.unavailable_queries.saturating_add(1);
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    id: u32,
    query: Query,
    args: [u64; 5],
}

#[derive(Clone, Copy)]
struct Entry {
    key: Key,
    value: u64,
}

struct Cache {
    entries: [Option<Entry>; CAPACITY],
    len: usize,
    epoch: u64,
}

#[derive(Clone, Copy, Default)]
struct CaptureBudget {
    reads: usize,
    rays: usize,
    geometry: usize,
    joints: usize,
    exhausted: usize,
}

#[cfg(test)]
#[derive(Clone, Copy, Default)]
pub(crate) struct CaptureMetrics {
    pub reads: usize,
    pub rays: usize,
    pub geometry: usize,
    pub joints: usize,
    pub exhausted: usize,
}

#[cfg(test)]
pub(crate) fn capture_metrics() -> CaptureMetrics {
    CAPTURE_BUDGET.with(|budget| budget.get().map_or(CaptureMetrics::default(), |b| CaptureMetrics {
        reads: b.reads, rays: b.rays, geometry: b.geometry, joints: b.joints,
        exhausted: b.exhausted,
    }))
}
#[derive(Clone, Copy)]
struct CopiedAttackEntry {
    id: u32,
    slot: i32,
    secondary: bool,
    value: Option<native::AttackGeometry>,
}
#[derive(Clone, Copy)]
struct JointEntry {
    id: u32,
    args: [u64; 5],
    value: [f32; 3],
}
thread_local! {
    static COPIED_ATTACKS: RefCell<[Option<CopiedAttackEntry>; 32]> = const { RefCell::new([None; 32]) };
    static JOINTS: RefCell<[Option<JointEntry>; 64]> = const { RefCell::new([None; 64]) };
    static OPTIONAL_PROBE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CAPTURE_BUDGET: std::cell::Cell<Option<CaptureBudget>> = const { std::cell::Cell::new(None) };
    static SNAPSHOT_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache {
        entries: [None; CAPACITY],
        len: 0,
        epoch: 0,
    }) };
}

/// Optional edge searches may exhaust their ray allowance without invalidating
/// unrelated combat facts. The caller must discard their partial result.
pub(crate) struct OptionalProbeLease(bool, usize);
impl OptionalProbeLease {
    pub(crate) fn acquire() -> Self {
        Self(OPTIONAL_PROBE.with(|probe| probe.replace(true)),
            CAPTURE_BUDGET.with(|budget| budget.get().map_or(0, |b| b.exhausted)))
    }
    pub(crate) fn complete(&self) -> bool {
        CAPTURE_BUDGET.with(|budget| budget.get().is_none_or(|b| b.exhausted == self.1))
    }
}
impl Drop for OptionalProbeLease {
    fn drop(&mut self) { OPTIONAL_PROBE.with(|probe| probe.set(self.0)); }
}

/// One bounded acquisition window on the game thread. Native identity checks
/// remain mandatory and are not counted as optional combat/probe acquisition.
pub(crate) struct CaptureLease(Option<CaptureBudget>);
impl CaptureLease {
    pub(crate) fn acquire() -> Self {
        Self(CAPTURE_BUDGET.with(|budget| budget.replace(Some(CaptureBudget::default()))))
    }
}
impl Drop for CaptureLease {
    fn drop(&mut self) {
        CAPTURE_BUDGET.with(|budget| budget.set(self.0));
    }
}

fn acquire_read(query: Option<Query>) -> bool {
    CAPTURE_BUDGET.with(|budget| {
        let Some(mut current) = budget.get() else { return true; };
        let optional = query == Some(Query::RayCheck) && OPTIONAL_PROBE.with(std::cell::Cell::get);
        let read_limit = super::capture_profile::AUXILIARY_READ_LIMIT as usize
            - if optional { super::capture_profile::REQUIRED_READ_RESERVE as usize } else { 0 };
        let ray_limit = super::capture_profile::RAY_PROBE_LIMIT as usize
            - if optional { super::capture_profile::REQUIRED_RAY_RESERVE as usize } else { 0 };
        let exhausted = current.reads >= read_limit
            || query == Some(Query::RayCheck) && current.rays >= ray_limit;
        if exhausted {
            current.exhausted += 1;
            budget.set(Some(current));
            return false;
        }
        current.reads += 1;
        if query == Some(Query::RayCheck) { current.rays += 1; }
        budget.set(Some(current));
        true
    })
}
fn acquire_geometry(joint: bool) -> bool {
    CAPTURE_BUDGET.with(|budget| {
        let Some(mut current) = budget.get() else { return true; };
        if current.reads >= super::capture_profile::AUXILIARY_READ_LIMIT as usize
            || if joint {
                current.joints >= super::capture_profile::JOINT_PROBE_LIMIT as usize
            } else {
                current.geometry >= super::capture_profile::ATTACK_GEOMETRY_LIMIT as usize
            }
        {
            current.exhausted += 1;
            budget.set(Some(current));
            return false;
        }
        current.reads += 1;
        if joint { current.joints += 1; } else { current.geometry += 1; }
        budget.set(Some(current));
        true
    })
}

/// Prevents auxiliary native acquisition while assistance evaluates a published snapshot.
/// Restores the previous phase on unwind and nested evaluation.
pub(crate) struct SnapshotOnlyLease(bool);
impl SnapshotOnlyLease {
    pub(crate) fn acquire() -> Self {
        Self(SNAPSHOT_ONLY.with(|phase| phase.replace(true)))
    }
}
impl Drop for SnapshotOnlyLease {
    fn drop(&mut self) {
        SNAPSHOT_ONLY.with(|phase| phase.set(self.0));
    }
}

pub(super) fn clear() {
    COPIED_ATTACKS.with(|entries| *entries.borrow_mut() = [None; 32]);
    JOINTS.with(|entries| *entries.borrow_mut() = [None; 64]);
    if super::recorder::enabled() {
        OBSERVATIONS.with(|o| {
            let mut o = o.borrow_mut();
            o.len = 0; o.controller_len = 0;
            o.geometry_len = 0;
            o.geometry_coverage = super::recording::GeometryCoverage::default();
            o.coverage = super::recording::Coverage { scope: 1, ..Default::default() };
        });
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.entries = [None; CAPACITY];
        cache.len = 0;
        cache.epoch = cache.epoch.wrapping_add(1);
    });
}

/// # Safety
/// The caller must establish readable native-object provenance for `object`;
/// alignment and identity checks cannot prove arbitrary memory is readable.
pub(super) unsafe fn admitted_object(object: *mut native::Object) -> Option<u32> {
    // Reject unleased or stale reads before dereferencing the supplied object.
    let before = permit()?;
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    if !native::object_pointer_aligned(object) {
        return None;
    }
    let id = native::battle_object_id(object);
    if id == u32::MAX {
        return None;
    }
    // Do not keep a sample or cache borrow across a native call.
    if id >> 28 == 0 {
        let sample = cached::current()?;
        sample.fighter(id, Instant::now())?;
    }
    if !native::is_active(id) || native::module_accessor(id) != object {
        return None;
    }
    if native::battle_object_id(object) != id || permit() != Some(before)
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        return None;
    }
    Some(id)
}

fn permit() -> Option<(u64, u64, Instant, u32)> {
    if SNAPSHOT_ONLY.with(std::cell::Cell::get) || !cached::complete() {
        return None;
    }
    let sample = cached::current()?;
    sample.fighter(sample.local, Instant::now())?;
    Some((sample.generation, sample.update, sample.captured, sample.local))
}

unsafe fn scalar(
    object: *mut native::Object,
    query: Query,
    args: [u64; 5],
    missing: u64,
    read: impl FnOnce() -> u64,
) -> u64 {
    spatial_or_scalar(Some(object), query, args, missing, read)
}

unsafe fn spatial_or_scalar(
    object: Option<*mut native::Object>,
    query: Query,
    args: [u64; 5],
    missing: u64,
    read: impl FnOnce() -> u64,
) -> u64 {
    let Some(before) = permit() else {
        unavailable_observation();
        cached::unavailable();
        return missing;
    };
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let id = match object {
        Some(object) => admitted_object(object),
        None => Some(before.3),
    };
    let Some(id) = id else {
        unavailable_observation();
        cached::unavailable();
        return missing;
    };
    if permit() != Some(before) || CACHE.with(|cache| cache.borrow().epoch) != epoch {
        unavailable_observation();
        cached::unavailable();
        return missing;
    }
    let key = Key { id, query, args };
    let found = CACHE.with(|cache| {
        let cache = cache.borrow();
        cache.entries[..cache.len]
            .iter()
            .flatten()
            .find(|entry| entry.key == key)
            .map(|entry| entry.value)
    });
    if let Some(value) = found {
        return value;
    }
    if !acquire_read(Some(query)) {
        unavailable_observation();
        if query != Query::RayCheck || !OPTIONAL_PROBE.with(std::cell::Cell::get) {
            cached::unavailable();
        }
        return missing;
    }
    let value = read();
    let same_object = match object {
        Some(object) => admitted_object(object) == Some(id),
        None => true,
    };
    // Native reads may reenter a mapper or invalidate the object. Never publish
    // their result into a different lease, even if its sample was restored.
    if !same_object || permit() != Some(before)
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        unavailable_observation();
        cached::unavailable();
        return missing;
    }
    observe_query(key, value, before.1);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len < CAPACITY {
            let index = cache.len;
            cache.entries[index] = Some(Entry { key, value });
            cache.len += 1;
        }
    });
    value
}

macro_rules! arguments {
    () => { [0; 5] };
    ($arg:ident) => { [$arg as u64, 0, 0, 0, 0] };
    ($first:ident, $second:ident) => { [$first as u64, $second as u64, 0, 0, 0] };
}

macro_rules! float_query {
    ($name:ident, $query:ident $(, $arg:ident: $ty:ty)*) => {
        pub unsafe fn $name(object: *mut native::Object $(, $arg: $ty)*) -> f32 {
            let args = arguments!($($arg),*);
            f32::from_bits(scalar(object, Query::$query, args, f32::NAN.to_bits() as u64,
                || native::$name(object $(, $arg)*).to_bits() as u64) as u32)
        }
    };
}

macro_rules! bool_query {
    ($name:ident, $query:ident, $missing:expr $(, $arg:ident: $ty:ty)*) => {
        pub unsafe fn $name(object: *mut native::Object $(, $arg: $ty)*) -> bool {
            let args = arguments!($($arg),*);
            scalar(object, Query::$query, args, $missing as u64,
                || native::$name(object $(, $arg)*) as u64) != 0
        }
    };
}

macro_rules! integer_query {
    ($name:ident, $query:ident $(, $arg:ident: $ty:ty)*) => {
        pub unsafe fn $name(object: *mut native::Object $(, $arg: $ty)*) -> u64 {
            let args = arguments!($($arg),*);
            scalar(object, Query::$query, args, u64::MAX,
                || native::$name(object $(, $arg)*))
        }
    };
}

macro_rules! signed_query {
    ($name:ident, $query:ident) => {
        pub unsafe fn $name(object: *mut native::Object) -> i32 {
            scalar(object, Query::$query, arguments!(), (-1_i32) as u64,
                || native::$name(object) as u64) as i32
        }
    };
}

signed_query!(status_kind, StatusKind);
signed_query!(situation_kind, SituationKind);
/// Native kinetic mode, not the constituent energy velocities.
#[cfg(test)]
pub unsafe fn kinetic_type(object: *mut native::Object) -> i32 {
    scalar(object, Query::KineticType, [0; 5], (-1_i32) as u64,
        || native::kinetic_type(object) as u64) as i32
}

/// Current native collision-kind mask; not an ordered event or target identity.
#[cfg(test)]
pub unsafe fn attack_contact_mask(object: *mut native::Object) -> i32 {
    scalar(object, Query::AttackContactMask, [0; 5], 0,
        || native::attack_contact_mask(object) as u64) as i32
}

/// Contact latch for the current native status; never a new-hit confirmation.
#[cfg(test)]
pub unsafe fn attack_status_contact_mask(object: *mut native::Object) -> i32 {
    scalar(object, Query::AttackStatusContactMask, [0; 5], 0,
        || native::attack_status_contact_mask(object) as u64) as i32
}

/// Native global slow multiplier; not a simulation update counter.
#[cfg(test)]
pub unsafe fn slow_rate() -> f32 {
    f32::from_bits(spatial_or_scalar(None, Query::SlowRate, [0; 5],
        f32::NAN.to_bits() as u64, || native::slow_rate().to_bits() as u64) as u32)
}

/// Native world-move seed, not a complete RNG state snapshot.
#[cfg(test)]
pub unsafe fn world_move_seed() -> u64 {
    spatial_or_scalar(None, Query::WorldMoveSeed, [0; 5], 0, || native::world_move_seed())
}

float_query!(motion_frame, MotionFrame);
float_query!(motion_rate, MotionRate);
float_query!(facing, Facing);
float_query!(pos_x, PosX);
float_query!(pos_y, PosY);
integer_query!(motion_kind, MotionKind);
integer_query!(team, Team);
bool_query!(is_stop, IsStop, true);
bool_query!(is_damage_stop, IsDamageStop, true);

float_query!(motion_end_frame, MotionEndFrame);
float_query!(normal_hit_frame, NormalHitFrame, motion_hash: u64, alternate: bool);
float_query!(cancel_frame, CancelFrame, motion_hash: u64, alternate: bool);
float_query!(param_float, ParamFloat, parameter_table_hash: u64, parameter_hash: u64);
float_query!(scale, Scale);
float_query!(pos_z, PosZ);
float_query!(clatter_time, ClatterTime, clatter_kind: i32);
pub unsafe fn work_float(object: *mut native::Object, work_id: i32) -> f32 {
    use kirby_assist_core::fighters::native_states::work_ids::*;
    let query = match work_id {
        FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X => Query::ReservedLaunchX,
        FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y => Query::ReservedLaunchY,
        _ => Query::WorkFloat,
    };
    f32::from_bits(scalar(object, query, arguments!(work_id), f32::NAN.to_bits() as u64,
        || native::work_float(object, work_id).to_bits() as u64) as u32)
}
float_query!(damage_percent, DamagePercent, damage_slot: i32);
float_query!(speed_x, SpeedX, reserve_type: i32);
float_query!(speed_y, SpeedY, reserve_type: i32);

pub unsafe fn previous_status(object: *mut native::Object, history_index: u32) -> i32 {
    scalar(object, Query::PreviousStatus, arguments!(history_index), (-1_i32) as u64,
        || native::previous_status(object, history_index) as u64) as i32
}

pub unsafe fn work_int(object: *mut native::Object, work_id: i32) -> i32 {
    let query = if work_id == kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID {
        Query::AttackerEntry
    } else { Query::WorkInt };
    scalar(object, query, arguments!(work_id), (-1_i32) as u64,
        || native::work_int(object, work_id) as u64) as i32
}

bool_query!(is_flag, IsFlag, true, flag: i32);
pub unsafe fn transition_enabled(object: *mut native::Object, transition_term: i32) -> bool {
    let Some(id) = admitted_object(object) else {
        cached::unavailable();
        return false;
    };
    if let Some(fighter) = cached::current().and_then(|sample| sample.fighter(id, Instant::now())) {
        if let Some(enabled) = fighter.transition(transition_term) {
            return enabled;
        }
    }
    scalar(object, Query::TransitionEnabled, arguments!(transition_term), 0,
        || native::transition_enabled(object, transition_term) as u64) != 0
}
#[cfg(test)]
unsafe fn effective_button_on(object: *mut native::Object, button: i32) {
    scalar(object, Query::EffectiveButtonOn, arguments!(button), 0,
        || native::check_button_on(object, button) as u64);
}

#[cfg(test)]
unsafe fn effective_stick_x(object: *mut native::Object) {
    scalar(object, Query::EffectiveStickX, [0; 5], f32::NAN.to_bits() as u64,
        || native::get_stick_x(object).to_bits() as u64);
}

#[cfg(test)]
unsafe fn effective_stick_y(object: *mut native::Object) {
    scalar(object, Query::EffectiveStickY, [0; 5], f32::NAN.to_bits() as u64,
        || native::get_stick_y(object).to_bits() as u64);
}

#[cfg(test)]
unsafe fn effective_command_flags(object: *mut native::Object, category: i32) {
    scalar(object, Query::EffectiveCommandFlags, arguments!(category), (-1_i32) as u64,
        || native::game_command_flags(object, category) as u64);
}

bool_query!(check_button_on, CheckButtonOn, false, button: i32);
bool_query!(attack_infliction_now, AttackInflictionNow, false, collision_mask: i32);
bool_query!(attack_active, AttackActive, true, attack_slot: i32, alternate: bool);
bool_query!(passable_ground, PassableGround, true);
bool_query!(cancel_enabled, CancelEnabled, false);
bool_query!(is_link, IsLink, true, link_kind: i32);

integer_query!(hit_status, TotalHitStatus, hit_status_index: i32);
integer_query!(link_node_object_id, LinkNodeObjectId, link_kind: i32);
integer_query!(team_owner_id, TeamOwnerId);

#[cfg(test)]
pub unsafe fn ground_touch(object: *mut native::Object, mask: u32) -> bool {
    let Some(id) = admitted_object(object) else {
        cached::unavailable();
        return false;
    };
    if let Some(fighter) = cached::current().and_then(|sample| sample.fighter(id, Instant::now())) {
        if let Some(index) = [0x8, 0x2, 0x4, 0x1].iter().position(|value| *value == mask) {
            return fighter.additional.ground_contact[index];
        }
    }
    cached::unavailable();
    false
}

#[cfg(test)]
pub unsafe fn whole_hit_status(object: *mut native::Object, index: i32) -> i32 {
    let Some(id) = admitted_object(object) else {
        cached::unavailable();
        return -1;
    };
    if index == 0 {
        if let Some(value) = cached::current()
            .and_then(|sample| sample.fighter(id, Instant::now()))
            .and_then(|fighter| fighter.additional.hit_status)
        {
            return value;
        }
    }
    cached::unavailable();
    -1
}

fn observe_geometry(mut detail: super::recording::GeometryObservation) {
    if !recording_enabled() { return; }
    if detail.floats.iter().any(|v| !v.is_finite()) { detail.availability = 3; }
    if detail.availability != 1 { detail.floats = [0.; 11]; detail.ints = [0; 4]; detail.node = 0; }
    OBSERVATIONS.with(|o| {
        let mut o = o.borrow_mut();
        if o.geometry[..o.geometry_len].iter().flatten().any(|g|
            g.object == detail.object && g.kind == detail.kind && g.args == detail.args
            && g.node == detail.node && g.availability == detail.availability
            && g.floats.map(f32::to_bits) == detail.floats.map(f32::to_bits) && g.ints == detail.ints) {
            o.geometry_coverage.deduplicated = o.geometry_coverage.deduplicated.saturating_add(1);
            return;
        }
        if detail.availability != 1 { o.geometry_coverage.unavailable = o.geometry_coverage.unavailable.saturating_add(1); }
        if o.geometry_len == super::recording::GEOMETRY_LIMIT {
            o.geometry_coverage.dropped = o.geometry_coverage.dropped.saturating_add(1);
            return;
        }
        let index = o.geometry_len;
        o.geometry[index] = Some(detail); o.geometry_len += 1;
    });
}

fn geometry_detail(id: u32, update: u64, kind: u8, args: [u64; 2]) -> super::recording::GeometryObservation {
    super::recording::GeometryObservation { object: id, update, captured: Instant::now(), kind,
        availability: 1, args, node: 0, floats: [0.; 11], ints: [0; 4] }
}

#[cfg(test)]
fn record_unavailable_indexed_collision_details(id: u32, update: u64) {
    // Zero selectors do not establish an allocated grab/hurt slot. Preserve
    // format coverage without calling getters whose prerequisites are unknown.
    for kind in [4, 5] {
        let mut detail = geometry_detail(id, update, kind, [0; 2]);
        detail.availability = 4;
        observe_geometry(detail);
    }
}

fn invalid_vector() -> native::Vector3 {
    native::Vector3 { x: f32::NAN, y: f32::NAN, z: f32::NAN }
}

/// Copies the pinned current attack prefix once per validated callback lease.
/// No native address is retained; misses are reusable only in the same lease.
/// # Safety
/// `object` must have readable native-object provenance and the selected attack
/// slot must satisfy the same prerequisites as `attack_geometry`.
pub unsafe fn copied_attack_geometry(
    object: *mut native::Object,
    attack_slot: i32,
    use_secondary_slot: bool,
) -> Option<native::AttackGeometry> {
    let Some(before) = permit() else { cached::unavailable(); return None; };
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let Some(id) = admitted_object(object) else { cached::unavailable(); return None; };
    if permit() != Some(before) || CACHE.with(|cache| cache.borrow().epoch) != epoch {
        cached::unavailable();
        return None;
    }
    let found = COPIED_ATTACKS.with(|entries| entries.borrow().iter().flatten()
        .find(|entry| entry.id == id && entry.slot == attack_slot
            && entry.secondary == use_secondary_slot).map(|entry| entry.value));
    if let Some(value) = found { return value; }
    if !acquire_geometry(false) { cached::unavailable(); return None; }
    let pointer = native::attack_geometry(object, attack_slot, use_secondary_slot);
    // Copy before even an identity getter: native calls may invalidate the address.
    let copied = if !pointer.is_null() && pointer.is_aligned() {
        Some(native::copy_attack_geometry_prefix(pointer))
    } else { None };
    let valid = admitted_object(object) == Some(id) && permit() == Some(before)
        && CACHE.with(|cache| cache.borrow().epoch) == epoch;
    let mut detail = geometry_detail(id, before.1, 1,
        [attack_slot as i64 as u64, u64::from(use_secondary_slot)]);
    detail.availability = if !valid { 4 } else if copied.is_none() { 2 } else { 1 };
    if let Some(g) = copied {
        detail.node = g.node;
        detail.floats = [g.x, g.y, g.z, g.x2, g.y2, g.z2, g.size, g.power, g.slip, g.hitlag, g.sdi];
        detail.ints = [g.angle, g.kbg, g.fkb, g.bkb];
    }
    observe_geometry(detail);
    if !valid { cached::unavailable(); return None; }
    COPIED_ATTACKS.with(|entries| {
        if let Some(entry) = entries.borrow_mut().iter_mut().find(|entry| entry.is_none()) {
            *entry = Some(CopiedAttackEntry { id, slot: attack_slot,
                secondary: use_secondary_slot, value: copied });
        }
    });
    copied
}

/// # Safety
/// `object` must have readable native-object provenance. Copy the returned
/// geometry immediately, before any further native call.
pub unsafe fn attack_geometry(
    object: *mut native::Object,
    attack_slot: i32,
    use_secondary_slot: bool,
) -> *const native::AttackGeometry {
    let Some(id) = admitted_object(object) else {
        cached::unavailable();
        return std::ptr::null();
    };
    let before = permit();
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    if !acquire_geometry(false) {
        cached::unavailable();
        return std::ptr::null();
    }
    let geometry = native::attack_geometry(object, attack_slot, use_secondary_slot);
    // Copy the pinned prefix immediately; no identity getter or other native call first.
    let copied = if recording_enabled() && !geometry.is_null() && geometry.is_aligned() {
        let g = native::copy_attack_geometry_prefix(geometry);
        Some((g.node, [g.x, g.y, g.z, g.x2, g.y2, g.z2, g.size, g.power, g.slip, g.hitlag, g.sdi],
            [g.angle, g.kbg, g.fkb, g.bkb]))
    } else { None };
    let valid = before.is_some() && permit() == before
        && CACHE.with(|cache| cache.borrow().epoch) == epoch;
    if let Some((_, update, _, _)) = before {
        let mut detail = geometry_detail(id, update, 1, [attack_slot as i64 as u64, u64::from(use_secondary_slot)]);
        detail.availability = if !valid { 4 } else if copied.is_none() { 2 } else { 1 };
        if let Some((node, floats, ints)) = copied {
            detail.node = node; detail.floats = floats; detail.ints = ints;
        }
        observe_geometry(detail);
    }
    // Only Rust lease checks here: another native call could invalidate geometry.
    if before.is_none() || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        cached::unavailable();
        return std::ptr::null();
    }
    geometry
}

/// # Safety
/// Object and input vector require readable provenance; output must be writable
/// caller-owned scratch, not game-owned state.
pub unsafe fn joint_position(
    object: *mut native::Object,
    joint_hash: u64,
    local_offset: *const native::Vector3,
    world_position: *mut native::Vector3,
    apply_transform: bool,
) {
    if world_position.is_null() || !world_position.is_aligned() {
        cached::unavailable();
        return;
    }
    if local_offset.is_null() || !local_offset.is_aligned() {
        cached::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let before = permit();
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let id = admitted_object(object);
    if before.is_none() || id.is_none() || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        cached::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let offset = native::Vector3 {
        x: (*local_offset).x, y: (*local_offset).y, z: (*local_offset).z,
    };
    if ![offset.x, offset.y, offset.z].iter().all(|v| v.is_finite()) {
        cached::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let args = [joint_hash, u64::from(offset.x.to_bits()), u64::from(offset.y.to_bits()),
        u64::from(offset.z.to_bits()), u64::from(apply_transform)];
    let found = JOINTS.with(|entries| entries.borrow().iter().flatten()
        .find(|entry| Some(entry.id) == id && entry.args == args).map(|entry| entry.value));
    if let Some([x, y, z]) = found {
        world_position.write(native::Vector3 { x, y, z });
        return;
    }
    if !acquire_geometry(true) {
        cached::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let mut result = invalid_vector();
    native::joint_position(object, joint_hash, &offset, &mut result, apply_transform);
    if admitted_object(object) != id || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
        || ![result.x, result.y, result.z].iter().all(|v| v.is_finite())
    {
        cached::unavailable();
        result = invalid_vector();
    }
    if let (Some(id), Some((_, update, _, _))) = (id, before) {
        let mut detail = geometry_detail(id, update, 2, [joint_hash, u64::from(apply_transform)]);
        detail.node = joint_hash;
        detail.floats[..6].copy_from_slice(&[offset.x, offset.y, offset.z, result.x, result.y, result.z]);
        observe_geometry(detail);
        if permit() == before && CACHE.with(|cache| cache.borrow().epoch) == epoch {
            JOINTS.with(|entries| {
                if let Some(entry) = entries.borrow_mut().iter_mut().find(|entry| entry.is_none()) {
                    *entry = Some(JointEntry { id, args, value: [result.x, result.y, result.z] });
                }
            });
        }
    }
    world_position.write(result);
}

/// # Safety
/// `object` must have readable native-object provenance.
pub unsafe fn cliff_position(object: *mut native::Object) -> native::Vector3 {
    let before = permit();
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let id = admitted_object(object);
    if before.is_none() || id.is_none() || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        cached::unavailable();
        return invalid_vector();
    }
    if !acquire_read(None) {
        cached::unavailable();
        return invalid_vector();
    }
    let result = native::cliff_position(object);
    let valid = admitted_object(object) == id && permit() == before
        && CACHE.with(|cache| cache.borrow().epoch) == epoch;
    if let (Some(id), Some((_, update, _, _))) = (id, before) {
        let mut detail = geometry_detail(id, update, 3, [0; 2]);
        detail.availability = if valid { 1 } else { 4 };
        detail.floats[..3].copy_from_slice(&[result.x, result.y, result.z]);
        observe_geometry(detail);
    }
    if !valid || ![result.x, result.y, result.z].iter().all(|v| v.is_finite())
    {
        cached::unavailable();
        return invalid_vector();
    }
    result
}

/// # Safety
/// Object and vector pointers must have readable native provenance for this call.
pub unsafe fn ray_check(
    object: *mut native::Object,
    origin: *const native::Vector2,
    displacement: *const native::Vector2,
    passable: bool,
) -> u64 {
    if permit().is_none() || origin.is_null() || !origin.is_aligned()
        || displacement.is_null() || !displacement.is_aligned()
    {
        cached::unavailable();
        return 0;
    }
    let origin = native::Vector2 { x: (*origin).x, y: (*origin).y };
    let displacement = native::Vector2 {
        x: (*displacement).x, y: (*displacement).y,
    };
    let coordinates = [origin.x, origin.y, displacement.x, displacement.y];
    if !coordinates.iter().all(|v| v.is_finite()) {
        cached::unavailable();
        return 0;
    }
    let args = [origin.x.to_bits() as u64, origin.y.to_bits() as u64,
        displacement.x.to_bits() as u64, displacement.y.to_bits() as u64,
        passable as u64];
    scalar(object, Query::RayCheck, args, 0,
        || native::ray_check(object, &origin, &displacement, passable))
}

/// # Safety
/// `point` must point to a readable native-layout vector for this call.
pub unsafe fn check_dead_area(point: *const native::Vector3) -> i32 {
    if permit().is_none() || point.is_null() || !point.is_aligned() {
        cached::unavailable();
        return -1;
    }
    let point = native::Vector3 { x: (*point).x, y: (*point).y, z: (*point).z };
    if ![point.x, point.y, point.z].iter().all(|v| v.is_finite()) {
        cached::unavailable();
        return -1;
    }
    let args = [point.x.to_bits() as u64, point.y.to_bits() as u64,
        point.z.to_bits() as u64, 0, 0];
    spatial_or_scalar(None, Query::CheckDeadArea, args, (-1_i32) as u64,
        || native::check_dead_area(&point) as u64) as i32
}

#[cfg(test)]
#[path = "../../tests/unit/game_reader/query_observations.rs"]
mod observation_tests;
