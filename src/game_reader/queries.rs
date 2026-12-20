//! Auxiliary scalar reads are reusable only inside the current synchronous sample lease.
use super::{reader, native};
use std::cell::RefCell;
use std::time::Instant;

pub(crate) const AUXILIARY_READ_LIMIT: u32 = 512;
// One trump press can require 1 origin + 2 * (100 steps + 6 refinements).
// Leave space for concurrent ground support and the required tech reserve.
pub(crate) const RAY_PROBE_LIMIT: u32 = 213 + 18 + REQUIRED_RAY_RESERVE;
pub(crate) const ATTACK_GEOMETRY_LIMIT: u32 = 32;
pub(crate) const JOINT_PROBE_LIMIT: u32 = 64;
pub(crate) const REQUIRED_READ_RESERVE: u32 = 64;
pub(crate) const REQUIRED_RAY_RESERVE: u32 = 32;

const CAPACITY: usize = super::recording::QUERY_LIMIT;

use super::recording::Query;

struct Observations {
    queries: [super::recording::QueryObservation; CAPACITY],
    #[cfg(test)]
    controllers: [super::recording::ControllerObservation; 8],
    #[cfg(test)]
    controller_len: usize,
    len: usize,
    coverage: super::recording::Coverage,
    geometry: [super::recording::GeometryObservation; super::recording::GEOMETRY_LIMIT],
    geometry_len: usize,
    geometry_coverage: super::recording::GeometryCoverage,
}
thread_local! {
    static OBSERVATIONS: RefCell<Observations> = RefCell::new(Observations {
        queries: [super::recording::QueryObservation { object: 0, update: 0, captured: Instant::now(), query: 1, value_type: 4, args: [0; 5], value: 0 }; CAPACITY],
        #[cfg(test)]
        controllers: [super::recording::ControllerObservation { detached: false, mapped_captured: None, index: 0, object: 0, update: 0, captured: Instant::now(), current: false, physical: None, mapped: None }; 8],
        #[cfg(test)]
        controller_len: 0,
        len: 0, coverage: super::recording::Coverage::default(),
        geometry: [super::recording::GeometryObservation {
            object: 0, update: 0, captured: Instant::now(), kind: 1, availability: 2,
            args: [0; 2], node: 0, floats: [0.; 11], ints: [0; 4],
        }; super::recording::GEOMETRY_LIMIT], geometry_len: 0,
        geometry_coverage: super::recording::GeometryCoverage::default(),
    });
}

#[cfg(test)]
pub(crate) fn observations(f: impl FnOnce(&[super::recording::QueryObservation], &[super::recording::ControllerObservation], super::recording::Coverage)) {
    if !collecting_recording() { return; }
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
        // Live mapper packets have their own fence and pre/post timestamps.
        #[cfg(not(test))]
        let controllers = &[];
        #[cfg(test)]
        let controllers = &o.controllers[..o.controller_len];
        super::recorder::enrich(sample, &o.queries[..o.len], controllers,
            o.coverage, &o.geometry[..o.geometry_len], o.geometry_coverage);
    });
}

pub(crate) fn recording_enabled() -> bool { super::recorder::enabled() }

thread_local! {
    static RECORDING_CAPTURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn collecting_recording() -> bool {
    if cfg!(test) { return recording_enabled(); }
    RECORDING_CAPTURE.with(std::cell::Cell::get)
}

pub(super) struct RecordingCapture(bool);

impl RecordingCapture {
    pub(super) fn enter() -> Self {
        Self(RECORDING_CAPTURE.with(|active| active.replace(true)))
    }
}

impl Drop for RecordingCapture {
    fn drop(&mut self) {
        RECORDING_CAPTURE.with(|active| active.set(self.0));
    }
}

/// Capture bounded combat scalars even when no assistance policy requests them.
/// Runs after delivery and reuses identical reads already made by assistance.
#[cfg(test)]
pub(crate) unsafe fn capture_battle_facts(index: i32) {
    if !recording_enabled() { return; }
    let Some(sample) = reader::current().filter(|_| reader::complete()) else { return; };
    macro_rules! capture {
        ($fighter:expr, $read:expr) => { capture!($fighter, $read, None) };
        ($fighter:expr, $read:expr, $object:expr) => {{
            if !capture_admitted(&sample, Some(index), $fighter, $object) {
                unavailable_observation();
                reader::unavailable();
                return;
            }
            $read;
            if !capture_admitted(&sample, Some(index), $fighter, $object) {
                unavailable_observation();
                reader::unavailable();
                return;
            }
        }};
    }
    capture!(None, slow_rate());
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

#[path = "queries/battle_details.rs"]
mod battle_details;
pub(crate) use battle_details::capture_recording_details;
#[cfg(not(test))]
#[path = "queries/collisions.rs"]
mod collisions;
#[cfg(not(test))]
pub(crate) use collisions::capture_collision_details;

/// A failed native read can invalidate a whole group of related observations.
/// Never rewind a replacement lease installed during a callback.
struct DetailCheckpoint {
    epoch: u64,
    queries: usize,
    geometry: usize,
    geometry_coverage: super::recording::GeometryCoverage,
}

impl DetailCheckpoint {
    fn begin() -> Self {
        let epoch = CACHE.with(|cache| cache.borrow().epoch);
        OBSERVATIONS.with(|slot| {
            let observations = slot.borrow();
            Self {
                epoch,
                queries: observations.len,
                geometry: observations.geometry_len,
                geometry_coverage: observations.geometry_coverage,
            }
        })
    }

    fn finish(self, valid: bool) -> bool {
        if CACHE.with(|cache| cache.borrow().epoch) != self.epoch {
            return false;
        }
        if !valid {
            OBSERVATIONS.with(|slot| {
                let mut observations = slot.borrow_mut();
                observations.len = self.queries;
                observations.geometry_len = self.geometry;
                observations.geometry_coverage = self.geometry_coverage;
            });
            unavailable_observation();
        }
        valid
    }
}

#[cfg(test)]
#[test]
fn failed_detail_reads_only_discard_their_own_batch() {
    clear();
    let checkpoint = DetailCheckpoint::begin();
    OBSERVATIONS.with(|slot| {
        let mut batch = slot.borrow_mut();
        batch.len = 1;
        batch.geometry_len = 1;
        batch.geometry_coverage.dropped = 1;
    });
    assert!(!checkpoint.finish(false));
    OBSERVATIONS.with(|slot| {
        let batch = slot.borrow();
        assert_eq!((batch.len, batch.geometry_len, batch.geometry_coverage.dropped), (0, 0, 0));
        assert_eq!(batch.coverage.unavailable_queries, 1);
    });

    let stale = DetailCheckpoint::begin();
    clear();
    OBSERVATIONS.with(|slot| slot.borrow_mut().len = 1);
    assert!(!stale.finish(false));
    OBSERVATIONS.with(|slot| {
        let batch = slot.borrow();
        assert_eq!(batch.len, 1);
        assert_eq!(batch.coverage.unavailable_queries, 0);
    });
    clear();
}

unsafe fn capture_admitted(sample: &super::sampling::MatchSample, index: Option<i32>,
    fighter: Option<&super::sampling::FighterSample>, expected_object: Option<*mut native::Object>) -> bool {
    let current = || match index {
        Some(index) => super::reader::capture_current(sample, index),
        None => super::battle_capture::current(sample),
    };
    if !reader::complete() || !current() {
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
        && current()
}

#[cfg(test)]
pub(crate) fn controller(index: i32, physical: Option<super::recording::ControllerState>, mapped: Option<super::recording::ControllerState>, current: bool) {
    if !collecting_recording() { return; }
    if !(0..8).contains(&index) { dropped_controller(); return; }
    let valid = |state: super::recording::ControllerState| state.sticks.into_iter().chain(state.triggers).all(f32::is_finite);
    if physical.is_some_and(|state| !valid(state)) || mapped.is_some_and(|state| !valid(state)) {
        dropped_controller(); return;
    }
    // Auxiliary read failures revoke assistance, not an already-copied controller
    // packet. current() still requires a fresh local fighter in this lease.
    let Some(sample) = reader::current() else { dropped_controller(); return; };
    OBSERVATIONS.with(|observations| {
        let mut observations = observations.borrow_mut();
        observations.coverage.scope |= 2;
        let slot = observations.controllers[..observations.controller_len].iter().position(|c| c.index == index)
            .or_else(|| (observations.controller_len < 8).then_some(observations.controller_len));
        if let Some(slot) = slot {
            let previous = (slot < observations.controller_len).then_some(observations.controllers[slot]);
            if slot == observations.controller_len { observations.controller_len += 1; }
            let now = Instant::now();
            let captured = previous.filter(|c| physical.is_none() && c.physical.is_some())
                .map_or(now, |c| c.captured);
            observations.controllers[slot] = super::recording::ControllerObservation {
                detached: false, mapped_captured: mapped.map(|_| now),
                index, object: if current { sample.local } else { 0 }, update: sample.update, captured, current,
                physical: physical.or(previous.and_then(|c| c.physical)), mapped,
            };
        } else { observations.coverage.controller_dropped = observations.coverage.controller_dropped.saturating_add(1); }
    });
}

#[cfg(test)]
fn dropped_controller() {
    OBSERVATIONS.with(|o| {
        let mut o = o.borrow_mut();
        o.coverage.controller_dropped = o.coverage.controller_dropped.saturating_add(1);
    });
}

fn observe_query(key: Key, value: u64, update: u64) {
    if !collecting_recording() { return; }
    if matches!(key.query, Query::StatusChanging | Query::NextStatusKind
        | Query::PreviousSituationKind | Query::MotionEnded) && value == u64::MAX {
        unavailable_observation(); return;
    }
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
    if !collecting_recording() { return; }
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
    static COPIED_ATTACKS: RefCell<[Option<CopiedAttackEntry>; 64]> = const { RefCell::new([None; 64]) };
    static JOINTS: RefCell<[Option<JointEntry>; 128]> = const { RefCell::new([None; 128]) };
    static OPTIONAL_PROBE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CAPTURE_BUDGET: std::cell::Cell<Option<CaptureBudget>> = const { std::cell::Cell::new(None) };
    static SNAPSHOT_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache {
        entries: [None; CAPACITY],
        len: 0,
        epoch: 0,
    }) };
}

/// Optional feature reads may exhaust their allowance without invalidating
/// unrelated combat facts. The caller must discard their partial result.
pub(crate) fn optional_feature<T>(collect: impl FnOnce() -> Option<T>) -> Option<T> {
    let lease = OptionalProbeLease::acquire();
    let result = collect();
    lease.complete().then_some(result).flatten()
}

/// A verified counter contact survives unrelated optional-budget exhaustion.
/// An incomplete scan without a contact must not be published as clear.
pub(crate) fn optional_counter(
    collect: impl FnOnce() -> Option<(
        kirby_assist_core::policies::counter::Config,
        kirby_assist_core::policies::counter::Context,
        Option<kirby_assist_core::policies::counter::Threat>,
    )>,
) -> Option<(
    kirby_assist_core::policies::counter::Config,
    kirby_assist_core::policies::counter::Context,
    Option<kirby_assist_core::policies::counter::Threat>,
)> {
    let lease = OptionalProbeLease::acquire();
    let result = collect()?;
    (lease.complete() || result.2.is_some()).then_some(result)
}

/// Bounds optional acquisition while preserving required-query reserves.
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

// Recorder traversal is bounded by the roster and verified selectors rather
// than assistance budgets. Fixed output buffers still account for overflow.
fn acquire_read(query: Option<Query>) -> bool {
    if RECORDING_CAPTURE.with(std::cell::Cell::get) {
        return true;
    }
    CAPTURE_BUDGET.with(|budget| {
        let Some(mut current) = budget.get() else { return true; };
        let optional = OPTIONAL_PROBE.with(std::cell::Cell::get);
        let read_limit = AUXILIARY_READ_LIMIT as usize
            - if optional { REQUIRED_READ_RESERVE as usize } else { 0 };
        let ray_limit = RAY_PROBE_LIMIT as usize
            - if optional { REQUIRED_RAY_RESERVE as usize } else { 0 };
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
    if RECORDING_CAPTURE.with(std::cell::Cell::get) {
        return true;
    }
    CAPTURE_BUDGET.with(|budget| {
        let Some(mut current) = budget.get() else { return true; };
        let reserve = if OPTIONAL_PROBE.with(std::cell::Cell::get) {
            REQUIRED_READ_RESERVE as usize
        } else {
            0
        };
        if current.reads >= AUXILIARY_READ_LIMIT as usize - reserve
            || if joint {
                current.joints >= JOINT_PROBE_LIMIT as usize
            } else {
                current.geometry >= ATTACK_GEOMETRY_LIMIT as usize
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
    COPIED_ATTACKS.with(|entries| *entries.borrow_mut() = [None; 64]);
    JOINTS.with(|entries| *entries.borrow_mut() = [None; 128]);
    if collecting_recording() {
        OBSERVATIONS.with(|o| {
            let mut o = o.borrow_mut();
            o.len = 0;
            #[cfg(test)]
            { o.controller_len = 0; }
            o.geometry_len = 0;
            o.geometry_coverage = super::recording::GeometryCoverage::default();
            o.coverage = super::recording::Coverage { scope: 1, ..Default::default() };
        });
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        // Lookups only visit the initialized prefix. Appends overwrite old entries.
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
        reader::current_fighter(id)?;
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
    if SNAPSHOT_ONLY.with(std::cell::Cell::get) {
        return None;
    }
    reader::query_stamp()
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
        reader::unavailable();
        return missing;
    };
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let id = match object {
        Some(object) => admitted_object(object),
        None if query == Query::SlowRate => {
            Some(super::recording::NO_LOCAL_FIGHTER)
        }
        None => Some(before.3),
    };
    let Some(id) = id else {
        unavailable_observation();
        reader::unavailable();
        return missing;
    };
    if permit() != Some(before) || CACHE.with(|cache| cache.borrow().epoch) != epoch {
        unavailable_observation();
        reader::unavailable();
        return missing;
    }
    // These exact fighter facts were copied with the pose. Keep articles,
    // secondary slots and other collision masks on the native query path.
    if id >> 28 == 0 && !collecting_recording() && matches!(query,
        Query::AttackActive | Query::AttackInflictionNow | Query::CancelEnabled
        | Query::PassableGround | Query::IsLink)
    {
        if let Some(fighter) = reader::current_fighter(id).filter(|f| f.has_combat_state()) {
            if query == Query::IsLink {
                match args[0] {
                    0 => return u64::from(fighter.capture_links[0]),
                    2 => return u64::from(fighter.capture_links[1]),
                    _ => {}
                }
            }
            if let Some(battle) = fighter.additional.battle {
                let value = match query {
                    Query::AttackActive if args[0] < 8 && args[1] == 0 =>
                        Some(battle.active_attacks & (1 << args[0]) != 0),
                    Query::AttackInflictionNow if args[0] == native::COLLISION_KIND_MASK_HIT as u64 =>
                        Some(battle.infliction_hit),
                    Query::CancelEnabled => Some(battle.cancel_enabled),
                    Query::PassableGround => Some(battle.passable_ground),
                    _ => None,
                };
                if let Some(value) = value { return u64::from(value); }
            }
        }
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
        if !OPTIONAL_PROBE.with(std::cell::Cell::get) {
            reader::unavailable();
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
        reader::unavailable();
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

pub use super::sampling::NativeReadiness;

/// Copies readiness facts without interpreting them as action permissions.
/// # Safety
/// `object` must be a live fighter accessor in the current callback lease.
pub unsafe fn readiness(object: *mut native::Object) -> NativeReadiness {
    if !collecting_recording() {
        let Some(id) = admitted_object(object) else {
            reader::unavailable();
            return NativeReadiness::default();
        };
        if let Some(fighter) = reader::current_fighter(id) {
            return fighter.additional.readiness;
        }
    }
    let status_changing = optional_read(object, Query::StatusChanging,
        || Some(u64::from(native::status_changing(object)))).map(|v| v != 0);
    let next_status = if status_changing == Some(true) {
        optional_read(object, Query::NextStatusKind, || {
            let value = native::next_status_kind(object);
            (value >= 0).then_some(value as u64)
        }).map(|v| v as i32)
    } else { None };
    let previous_situation = optional_read(object, Query::PreviousSituationKind, || {
        let value = native::previous_situation_kind(object);
        (0..=2).contains(&value).then_some(value as u64)
    }).map(|v| v as i32);
    let motion_ended = optional_read(object, Query::MotionEnded,
        || Some(u64::from(native::motion_ended(object)))).map(|v| v != 0);
    NativeReadiness { status_changing, next_status, previous_situation, motion_ended }
}

unsafe fn optional_read(object: *mut native::Object, query: Query,
    read: impl FnOnce() -> Option<u64>) -> Option<u64> {
    let _optional = OptionalProbeLease::acquire();
    let value = scalar(object, query, [0; 5], u64::MAX,
        || read().unwrap_or(u64::MAX));
    (value != u64::MAX).then_some(value)
}
/// Native kinetic mode, not the constituent energy velocities.
pub unsafe fn kinetic_type(object: *mut native::Object) -> i32 {
    scalar(object, Query::KineticType, [0; 5], (-1_i32) as u64,
        || native::kinetic_type(object) as u64) as i32
}

/// Current native collision-kind mask; not an ordered event or target identity.
pub unsafe fn attack_contact_mask(object: *mut native::Object) -> i32 {
    scalar(object, Query::AttackContactMask, [0; 5], 0,
        || native::attack_contact_mask(object) as u64) as i32
}

/// Contact latch for the current native status; never a new-hit confirmation.
pub unsafe fn attack_status_contact_mask(object: *mut native::Object) -> i32 {
    scalar(object, Query::AttackStatusContactMask, [0; 5], 0,
        || native::attack_status_contact_mask(object) as u64) as i32
}

/// Raw native slow-rate scalar.
#[cfg(test)]
pub unsafe fn slow_rate() -> f32 {
    f32::from_bits(spatial_or_scalar(None, Query::SlowRate, [0; 5],
        f32::NAN.to_bits() as u64, || native::slow_rate().to_bits() as u64) as u32)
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
        reader::unavailable();
        return false;
    };
    if let Some(fighter) = reader::current_fighter(id) {
        if let Some(enabled) = fighter.transition(transition_term) {
            return enabled;
        }
    }
    scalar(object, Query::TransitionEnabled, arguments!(transition_term), 0,
        || native::transition_enabled(object, transition_term) as u64) != 0
}
unsafe fn effective_button_on(object: *mut native::Object, button: i32) {
    scalar(object, Query::EffectiveButtonOn, arguments!(button), 0,
        || native::check_button_on(object, button) as u64);
}

unsafe fn effective_stick_x(object: *mut native::Object) {
    scalar(object, Query::EffectiveStickX, [0; 5], f32::NAN.to_bits() as u64,
        || native::get_stick_x(object).to_bits() as u64);
}

unsafe fn effective_stick_y(object: *mut native::Object) {
    scalar(object, Query::EffectiveStickY, [0; 5], f32::NAN.to_bits() as u64,
        || native::get_stick_y(object).to_bits() as u64);
}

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
integer_query!(attack_part_size, AttackPartSize);
integer_query!(shield_group_count, ShieldGroupCount);
integer_query!(reflector_group_count, ReflectorGroupCount);
integer_query!(absorber_group_count, AbsorberGroupCount);
integer_query!(search_active_part_count, SearchActivePartCount);
/// Paired whole-body and total status from the current fighter observation.
pub(crate) unsafe fn target_vulnerability(object: *mut native::Object) -> Option<bool> {
    let id = admitted_object(object)?;
    let whole = reader::current_fighter(id)?.additional.hit_status?;
    let total = hit_status(object, 0);
    super::sampling::target_vulnerability(whole, total)
}

/// Fighter slot activity collected alongside the pose used for targeting.
pub(crate) unsafe fn fighter_attack_active(object: *mut native::Object) -> Option<bool> {
    let id = admitted_object(object)?;
    let context = reader::current_fighter(id)?.additional.battle?;
    Some(context.active_attacks != 0)
}

#[cfg(test)]
integer_query!(link_node_object_id, LinkNodeObjectId, link_kind: i32);
integer_query!(team_owner_id, TeamOwnerId);

#[cfg(test)]
pub unsafe fn ground_touch(object: *mut native::Object, mask: u32) -> bool {
    let Some(id) = admitted_object(object) else {
        reader::unavailable();
        return false;
    };
    if let Some(fighter) = reader::current().and_then(|sample| sample.fighter(id, Instant::now())) {
        if let Some(index) = [0x8, 0x2, 0x4, 0x1].iter().position(|value| *value == mask) {
            return fighter.additional.ground_contact[index];
        }
    }
    reader::unavailable();
    false
}

#[cfg(test)]
pub unsafe fn whole_hit_status(object: *mut native::Object, index: i32) -> i32 {
    let Some(id) = admitted_object(object) else {
        reader::unavailable();
        return -1;
    };
    if index == 0 {
        if let Some(value) = reader::current()
            .and_then(|sample| sample.fighter(id, Instant::now()))
            .and_then(|fighter| fighter.additional.hit_status)
        {
            return value;
        }
    }
    reader::unavailable();
    -1
}

#[path = "queries/geometry.rs"]
mod geometry;
pub use geometry::{check_dead_area, cliff_position, copied_attack_geometry, joint_position, ray_check};
use geometry::record_unavailable_indexed_collision_details;

#[cfg(test)]
#[path = "../../tests/unit/game_reader/query_observations.rs"]
mod observation_tests;

#[cfg(not(test))]
pub(crate) use geometry::{fighter_body, fighter_grabs};

/// Supplement ATTACK callbacks with live items already attacking when tracking began.
/// No item can evict a tracked source or impersonate a new ATTACK generation.
#[cfg(not(test))]
pub(crate) unsafe fn include_active_items(
    sources: &mut [Option<kirby_assist_core::shared::observations::projectiles::ProjectileKey>],
) {
    use kirby_assist_core::shared::observations::projectiles::ProjectileKey;
    if !sources.contains(&None) { return; }
    let extra = optional_feature(|| {
        let before = permit()?;
        if !acquire_read(None) { return None; }
        let ids = super::items::collect().ok()?;
        let mut active = [None; 4];
        for (slot, id) in active.iter_mut().zip(ids.into_iter().flatten()
            .filter(|id| !sources.iter().flatten().any(|key| key.id == *id))) {
            let object = native::module_accessor(id);
            if admitted_object(object) != Some(id) { return None; }
            for index in 0..8 {
                if !acquire_read(None) { return None; }
                if native::attack_active(object, index, false) {
                    *slot = Some(ProjectileKey { id, generation: 0 });
                    break;
                }
            }
            if admitted_object(object) != Some(id) { return None; }
        }
        (permit() == Some(before)).then_some(active)
    });
    if let Some(extra) = extra {
        for (slot, key) in sources.iter_mut().filter(|s| s.is_none()).zip(extra.into_iter().flatten()) {
            *slot = Some(key);
        }
    }
}
