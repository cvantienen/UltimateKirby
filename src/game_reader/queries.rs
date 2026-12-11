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
    HitStatus = 10,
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
}
thread_local! {
    static OBSERVATIONS: RefCell<Observations> = RefCell::new(Observations {
        queries: [super::recording::QueryObservation { object: 0, update: 0, captured: Instant::now(), query: 1, value_type: 4, args: [0; 5], value: 0 }; CAPACITY],
        controllers: [super::recording::ControllerObservation { index: 0, object: 0, update: 0, captured: Instant::now(), current: false, physical: None, mapped: None }; 8],
        len: 0, controller_len: 0, coverage: super::recording::Coverage::default(),
    });
}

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
    observations(|queries, controllers, coverage| super::recorder::enrich(sample, queries, controllers, coverage));
}

pub(crate) fn recording_enabled() -> bool { super::recorder::enabled() }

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
    let Some(sample) = cached::current().filter(|_| cached::complete()) else { dropped_controller(); return; };
    OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        observations.coverage.scope |= 2;
        let slot = observations.controllers[..observations.controller_len].iter().position(|c| c.index == index)
            .or_else(|| (observations.controller_len < 8).then_some(observations.controller_len));
        if let Some(slot) = slot {
            let previous = (slot < observations.controller_len).then_some(observations.controllers[slot]);
            if slot == observations.controller_len { observations.controller_len += 1; }
            observations.controllers[slot] = super::recording::ControllerObservation {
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

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache {
        entries: [None; CAPACITY],
        len: 0,
        epoch: 0,
    }) };
}

pub(super) fn clear() {
    if super::recorder::enabled() {
        OBSERVATIONS.with(|o| {
            let mut o = o.borrow_mut();
            o.len = 0; o.controller_len = 0;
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
    if !cached::complete() {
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

fn invalid_vector() -> native::Vector3 {
    native::Vector3 { x: f32::NAN, y: f32::NAN, z: f32::NAN }
}

/// # Safety
/// `object` must have readable native-object provenance. Copy the returned
/// geometry immediately, before any further native call.
pub unsafe fn attack_geometry(
    object: *mut native::Object,
    attack_slot: i32,
    use_secondary_slot: bool,
) -> *const native::AttackGeometry {
    if admitted_object(object).is_none() {
        cached::unavailable();
        return std::ptr::null();
    }
    let before = permit();
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let geometry = native::attack_geometry(object, attack_slot, use_secondary_slot);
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
    let mut result = invalid_vector();
    native::joint_position(object, joint_hash, &offset, &mut result, apply_transform);
    if admitted_object(object) != id || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
        || ![result.x, result.y, result.z].iter().all(|v| v.is_finite())
    {
        cached::unavailable();
        result = invalid_vector();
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
    let result = native::cliff_position(object);
    if admitted_object(object) != id || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
        || ![result.x, result.y, result.z].iter().all(|v| v.is_finite())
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
mod observation_tests {
    #[test]
    fn nonfinite_query_results_are_counted_but_not_published() {
        super::clear();
        let key = super::Key { id: 1, query: super::Query::ParamFloat, args: [0; 5] };
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            super::observe_query(key, value.to_bits() as u64, 1);
        }
        super::observations(|queries, _, coverage| {
            assert!(queries.is_empty());
            assert_eq!(coverage.unavailable_queries, 3);
        });
    }
}
