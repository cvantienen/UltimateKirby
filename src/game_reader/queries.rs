//! Auxiliary scalar reads are reusable only inside the current synchronous sample lease.
use super::{reader, native};
use std::cell::RefCell;
use std::time::Instant;

// Cache misses always read through. Scratch space is reused across captures.
const CAPACITY: usize = 1024;

use super::recording::Query;

struct Observations {
    queries: Vec<super::recording::QueryObservation>,
    #[cfg(test)]
    controllers: [super::recording::ControllerObservation; 8],
    #[cfg(test)]
    controller_len: usize,
    coverage: super::recording::Coverage,
    geometry: Vec<super::recording::GeometryObservation>,
    geometry_coverage: super::recording::GeometryCoverage,
}
thread_local! {
    static OBSERVATIONS: RefCell<Observations> = RefCell::new(Observations {
        queries: Vec::with_capacity(4096),
        #[cfg(test)]
        controllers: [super::recording::ControllerObservation { detached: false, mapped_captured: None, index: 0, object: 0, update: 0, captured: Instant::now(), current: false, physical: None, mapped: None }; 8],
        #[cfg(test)]
        controller_len: 0,
        coverage: super::recording::Coverage::default(),
        geometry: Vec::with_capacity(4096),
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
        f(&observations.queries, &observations.controllers[..observations.controller_len], observations.coverage);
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
        super::recorder::enrich(sample, &o.queries, controllers,
            o.coverage, &o.geometry, o.geometry_coverage);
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
        // All named CONTROL_PAD_BUTTON selectors are game-consumed held states,
        // not physical/remote packets or proof of human/CPU/network origin.
        for button in 0..super::sampling::BUTTON_COUNT {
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
pub(crate) use battle_details::{capture_object_attacks, capture_recording_details};
#[cfg(not(test))]
#[path = "queries/collisions.rs"]
mod collisions;
#[cfg(not(test))]
pub(crate) use collisions::capture_collision_details;

// The lease uses a live fighter for cache identity only. Revalidate each
// actor separately so one status change cannot hide the other fighter.
fn recording_lease_matches(sample: &super::sampling::MatchSample) -> bool {
    reader::query_stamp().is_some_and(|(generation, update, captured, _)| {
        (generation, update, captured) == (sample.generation, sample.update, sample.captured)
    })
}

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
                queries: observations.queries.len(),
                geometry: observations.geometry.len(),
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
                observations.queries.truncate(self.queries);
                observations.geometry.truncate(self.geometry);
                observations.geometry_coverage = self.geometry_coverage;
            });
            unavailable_observation();
        }
        valid
    }
}

#[cfg(test)]
#[test]
fn saturated_recording_counts_loss_without_growing_or_invalidating_assistance() {
    let _capture = RecordingCapture::enter();
    let mut sample = super::sampling::MatchSample::empty(Instant::now());
    sample.local = 1;
    sample.roster_ids[0] = Some(1);
    sample.fighters[0] = Some(super::sampling::FighterSample::identity_only(1, 0, 0));
    let _lease = reader::SampleLease::install(Some(sample));
    assert!(reader::complete());
    let limit = OBSERVATIONS.with(|slot| slot.borrow().queries.capacity());
    for _ in 0..limit + 2 {
        observe_query(Key { id: 1, query: Query::TrainingMode, args: [0; 5] }, 1, 1);
    }
    OBSERVATIONS.with(|slot| {
        let batch = slot.borrow();
        assert_eq!(batch.queries.len(), limit);
        assert_eq!(batch.queries.capacity(), limit);
        assert_eq!(batch.coverage.query_dropped, 2);
    });
    clear();
    assert!(reader::complete());
}

#[cfg(test)]
#[test]
fn failed_detail_reads_only_discard_their_own_batch() {
    clear();
    let checkpoint = DetailCheckpoint::begin();
    let append = || observe_query(Key { id: 1, query: Query::TrainingMode, args: [0; 5] }, 1, 1);
    let _capture = RecordingCapture::enter();
    append();
    OBSERVATIONS.with(|slot| slot.borrow_mut().geometry_coverage.dropped = 1);
    assert!(!checkpoint.finish(false));
    OBSERVATIONS.with(|slot| {
        let batch = slot.borrow();
        assert_eq!((batch.queries.len(), batch.geometry.len(), batch.geometry_coverage.dropped), (0, 0, 0));
        assert_eq!(batch.coverage.unavailable_queries, 1);
    });

    let stale = DetailCheckpoint::begin();
    clear();
    append();
    assert!(!stale.finish(false));
    OBSERVATIONS.with(|slot| {
        let batch = slot.borrow();
        assert_eq!(batch.queries.len(), 1);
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
        if observations.queries.len() == observations.queries.capacity() {
            observations.coverage.query_dropped = observations.coverage.query_dropped.saturating_add(1);
            return;
        }
        observations.queries.push(super::recording::QueryObservation {
            object: key.id, update, captured: Instant::now(), query: key.query as u16,
            value_type: key.query.value_type(), args: key.args, value,
        });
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
    previous: u16,
}

impl Key {
    // Spread nearby slots, object IDs and float bit patterns. Full keys
    // are still compared, so collisions cannot substitute another read.
    fn bucket(self) -> usize {
        let mut bits = (self.id as u64) << 32 | self.query as u64;
        for arg in self.args {
            bits = bits.rotate_left(11) ^ arg;
        }
        (bits.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - CAPACITY.ilog2())) as usize
    }
}

struct Cache {
    entries: [Option<Entry>; CAPACITY],
    // One-based links let us clear the index without touching all entries.
    heads: [u16; CAPACITY],
    len: usize,
    epoch: u64,
}

impl Cache {
    fn get(&self, key: Key, bucket: usize) -> Option<u64> {
        let mut link = self.heads[bucket];
        while link != 0 {
            let entry = self.entries[usize::from(link) - 1].as_ref()?;
            if entry.key == key { return Some(entry.value); }
            link = entry.previous;
        }
        None
    }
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
// Only the active prefix belongs to this lease. Overflow reads through without eviction.
struct GeometryCache<T: Copy, const N: usize> {
    entries: [Option<T>; N],
    len: usize,
}
impl<T: Copy, const N: usize> GeometryCache<T, N> {
    const fn new() -> Self { Self { entries: [None; N], len: 0 } }
    fn iter(&self) -> impl Iterator<Item = &T> { self.entries[..self.len].iter().flatten() }
    fn push(&mut self, value: T) {
        if self.len < N {
            self.entries[self.len] = Some(value);
            self.len += 1;
        }
    }
}
thread_local! {
    static COPIED_ATTACKS: RefCell<GeometryCache<CopiedAttackEntry, 64>> = const { RefCell::new(GeometryCache::new()) };
    static JOINTS: RefCell<GeometryCache<JointEntry, 128>> = const { RefCell::new(GeometryCache::new()) };
    static SNAPSHOT_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache {
        entries: [None; CAPACITY],
        heads: [0; CAPACITY],
        len: 0,
        epoch: 0,
    }) };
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
    COPIED_ATTACKS.with(|entries| entries.borrow_mut().len = 0);
    JOINTS.with(|entries| entries.borrow_mut().len = 0);
    if collecting_recording() {
        OBSERVATIONS.with(|o| {
            let mut o = o.borrow_mut();
            o.queries.clear();
            #[cfg(test)]
            { o.controller_len = 0; }
            o.geometry.clear();
            o.geometry_coverage = super::recording::GeometryCoverage::default();
            o.coverage = super::recording::Coverage { scope: 1, ..Default::default() };
        });
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len != 0 { cache.heads.fill(0); }
        cache.len = 0;
        cache.epoch = cache.epoch.wrapping_add(1);
    });
}

/// A callback can re-enter the reader and restore the same sample. The cache
/// epoch distinguishes that case without keeping a borrow across native calls.
struct QueryLease {
    stamp: (u64, u64, Instant, u32),
    epoch: u64,
}

impl QueryLease {
    fn current() -> Option<Self> {
        Some(Self { stamp: permit()?, epoch: CACHE.with(|cache| cache.borrow().epoch) })
    }

    fn unchanged(&self) -> bool {
        permit() == Some(self.stamp) && CACHE.with(|cache| cache.borrow().epoch) == self.epoch
    }

    unsafe fn for_object(object: *mut native::Object) -> Option<(Self, u32)> {
        let lease = Self::current()?;
        let id = admitted_object(object)?;
        lease.unchanged().then_some((lease, id))
    }

    unsafe fn still_admitted(&self, object: *mut native::Object, id: u32) -> bool {
        admitted_object(object) == Some(id) && self.unchanged()
    }
}

/// # Safety
/// The caller must establish readable native-object provenance for `object`;
/// alignment and identity checks cannot prove arbitrary memory is readable.
pub(super) unsafe fn admitted_object(object: *mut native::Object) -> Option<u32> {
    // Reject unleased or stale reads before dereferencing the supplied object.
    let lease = QueryLease::current()?;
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
    (native::battle_object_id(object) == id && lease.unchanged()).then_some(id)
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
    let admission = match object {
        Some(object) => QueryLease::for_object(object),
        None => QueryLease::current().filter(QueryLease::unchanged).map(|lease| {
            let id = if query == Query::SlowRate { super::recording::NO_LOCAL_FIGHTER } else { lease.stamp.3 };
            (lease, id)
        }),
    };
    let Some((lease, id)) = admission else {
        unavailable_observation();
        reader::unavailable();
        return missing;
    };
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
            if query == Query::AttackActive && args[0] < 8 && args[1] == 0 {
                return u64::from(fighter.additional.active_attacks & (1 << args[0]) != 0);
            }
            if let Some(battle) = fighter.additional.battle {
                let value = match query {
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
    let bucket = key.bucket();
    let found = CACHE.with(|cache| cache.borrow().get(key, bucket));
    if let Some(value) = found {
        return value;
    }
    let value = read();
    let valid = match object {
        Some(object) => lease.still_admitted(object, id),
        None => lease.unchanged(),
    };
    if !valid {
        unavailable_observation();
        reader::unavailable();
        return missing;
    }
    observe_query(key, value, lease.stamp.1);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len < CAPACITY {
            let index = cache.len;
            let previous = cache.heads[bucket];
            cache.entries[index] = Some(Entry { key, value, previous });
            cache.heads[bucket] = (index + 1) as u16;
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
    ($name:ident, $query:ident, $missing:expr $(, $arg:ident: $ty:ty)*) => {
        pub unsafe fn $name(object: *mut native::Object $(, $arg: $ty)*) -> i32 {
            let args = arguments!($($arg),*);
            let missing: i32 = $missing;
            scalar(object, Query::$query, args, missing as u64,
                || native::$name(object $(, $arg)*) as u64) as i32
        }
    };
}

// The schema supplies argument types and explicit fallbacks. Reads with
// special admission, native aliases or different recording IDs stay local.
kirby_assist_core::standard_recording_queries!();

/// Raw native slow-rate scalar.
#[cfg(test)]
pub unsafe fn slow_rate() -> f32 {
    f32::from_bits(spatial_or_scalar(None, Query::SlowRate, [0; 5],
        f32::NAN.to_bits() as u64, || native::slow_rate().to_bits() as u64) as u32)
}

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

pub unsafe fn work_int(object: *mut native::Object, work_id: i32) -> i32 {
    use kirby_assist_core::fighters::native_states::work_ids;
    let query = match work_id {
        work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID => Query::AttackerEntry,
        work_ids::FIGHTER_INSTANCE_WORK_ID_INT_INVALID_CATCH_FRAME => Query::CatchLockout,
        _ => Query::WorkInt,
    };
    scalar(object, query, arguments!(work_id), (-1_i32) as u64,
        || native::work_int(object, work_id) as u64) as i32
}

pub unsafe fn transition_enabled(object: *mut native::Object, transition_term: i32) -> bool {
    let Some(id) = admitted_object(object) else {
        reader::unavailable();
        return false;
    };
    if let Some(fighter) = reader::current_fighter(id) {
        if !fighter.has_combat_state() {
            reader::unavailable();
            return false;
        }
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

unsafe fn effective_command_flags(object: *mut native::Object, category: i32) {
    scalar(object, Query::EffectiveCommandFlags, arguments!(category), (-1_i32) as u64,
        || native::game_command_flags(object, category) as u64);
}

integer_query!(hit_status, TotalHitStatus, hit_status_index: i32);
/// Paired whole-body and total status from the current fighter observation.
pub(crate) unsafe fn target_vulnerability(object: *mut native::Object) -> Option<bool> {
    let id = admitted_object(object)?;
    let fighter = reader::current_fighter(id)?;
    if !fighter.stable_combat_pose() { return None; }
    let whole = fighter.additional.hit_status?;
    let total = hit_status(object, 0);
    super::sampling::target_vulnerability(whole, total)
}

/// Fighter slot activity collected alongside the pose used for targeting.
pub(crate) unsafe fn fighter_attack_active(object: *mut native::Object) -> Option<bool> {
    let id = admitted_object(object)?;
    let fighter = reader::current_fighter(id)?;
    fighter.stable_combat_pose().then_some(fighter.additional.active_attacks != 0)
}

#[cfg(test)]
integer_query!(link_node_object_id, LinkNodeObjectId, link_kind: i32);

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

#[path = "queries/volumes.rs"]
mod volumes;
#[cfg(not(test))]
pub(crate) use volumes::{bucket_inactive, guard_bubble};

#[path = "queries/attack_properties.rs"]
mod attack_properties;

#[path = "queries/geometry.rs"]
mod geometry;
pub use geometry::{check_dead_area, cliff_position, copied_attack_geometry, joint_position, ray_check};
#[cfg(test)]
use geometry::record_unavailable_indexed_collision_details;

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

#[cfg(not(test))]
pub(crate) use geometry::{fighter_body, fighter_grabs};

pub(crate) unsafe fn capture_articles(sample: &super::sampling::MatchSample, articles: &[super::articles::Article]) {
    if !collecting_recording() || !super::battle_capture::current(sample) { return; }
    for article in articles {
        let id = article.fighter;
        if !sample.fighters.iter().flatten().any(|f| f.id == id && f.has_recording_pose()) {
            unavailable_observation();
            continue;
        }
        if article.selector == -1 {
            if let Some(weapon) = article.weapon {
                observe_query(Key { id, query: Query::LinkNodeObjectId, args: [12, 0, 0, 0, 0] },
                    u64::from(weapon), sample.update);
            }
            continue;
        }
        observe_query(Key { id, query: Query::ArticleCount, args: [article.selector as u64, 0, 0, 0, 0] },
            article.count as u64, sample.update);
        if let Some(weapon) = article.weapon {
            observe_query(Key { id, query: Query::ArticleIdentity, args: [article.selector as u64, article.count as u64, 0, 0, 0] },
                u64::from(weapon), sample.update);
        }
        if article.weapon.is_none() || article.count > 1 {
            unavailable_observation();
        }
    }
}

pub(crate) fn capture_commands(sample: &super::sampling::MatchSample) {
    if !collecting_recording() { return; }
    let now = Instant::now();
    let mut sequence = 0;
    super::objects::drain_commands(sample.generation, |command| {
        let Some(age) = now.checked_duration_since(command.time) else {
            unavailable_observation();
            return;
        };
        let id = command.id;
        let args = [sequence, age.as_micros() as u64, u64::from(command.tick.is_some()),
            u64::from(command.tick.unwrap_or_default()), 0];
        observe_query(Key { id, query: Query::AttackCommandSource, args }, u64::from(id), sample.update);
        if let Some(values) = command.dead_range {
            for (component, value) in values.into_iter().enumerate() {
                let args = [component as u64, sequence, 0, 0, 0];
                observe_query(Key { id, query: Query::DeadRangeComponent, args },
                    u64::from(value.to_bits()), sample.update);
            }
        }
        sequence += 1;
    });
}

/// Supplement ATTACK callbacks with active items and fighter articles, even mid-match.
pub(crate) unsafe fn include_active_sources(
    sources: &mut Vec<kirby_assist_core::shared::observations::projectiles::ProjectileKey>,
) {
    use kirby_assist_core::shared::observations::projectiles::ProjectileKey;
    thread_local! { static IDS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) }; }
    let Some(before) = permit() else { return };
    let initial = sources.len();
    let mut include = |id| {
        if !native::is_active(id) || sources.iter().any(|key| key.id == id) { return; }
        let object = native::module_accessor(id);
        if admitted_object(object) == Some(id)
            && (0..super::sampling::ATTACK_CAPACITY).any(|slot| native::attack_active(object, slot, false))
            && admitted_object(object) == Some(id) {
            sources.push(ProjectileKey { id, generation: 0 });
        }
    };
    IDS.with(|scratch| {
        let Ok(mut ids) = scratch.try_borrow_mut() else { return };
        if super::items::collect(&mut ids).is_err() { return; }
        for &id in ids.iter() { include(id); }
    });
    if let Some(sample) = reader::current() {
        super::articles::scan(&sample, |article| {
            if let Some(id) = article.weapon { include(id); }
        });
    }
    if permit() != Some(before) { sources.truncate(initial); }
}
