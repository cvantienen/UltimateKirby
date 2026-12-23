//! Single-format, bounded callback recordings (v9). Little-endian primitives,
//! microseconds since begin, and explicit availability/loss; never native writes.
//! The 256-byte header retains the original summaries at offsets 0..128 and
//! stores 16 u64 recorder-quality fields at 128..256: availability (0/1), skipped
//! ticks, stale, duplicate, out-of-order, incomplete fighters, unresolved entries,
//! missing roster, missing stage, fighter callbacks, longest interval, full query/
//! controller/unavailable omission counts, detail stride, reserved zero. No
//! companion file is needed. Records have a 41-byte prefix:
//! length u32, generation/update/elapsed u64, local u32, options u8, slot masks
//! u16, tick u32. Option bit 4 marks an observed global counter (not simulation
//! frame identity). Bit 5 alone marks a raw counter without pacing validation.
//! With neither bit the word is unavailable and zero. Optional fields and bounded TLVs
//! follow the prefix. Controller TLVs retain separate physical/mapped timestamps
//! and explicit detached provenance. Old recording versions are unsupported.
use super::sampling::{FighterSample, MatchSample, ObjectSample, FRESHNESS};
use std::collections::TryReserveError;
use std::time::{Duration, Instant};

pub const DEFAULT_PAYLOAD_LIMIT: usize = 18 * 1024 * 1024;
pub const MAX_PAYLOAD_LIMIT: usize = 24 * 1024 * 1024;

pub const MAGIC: [u8; 8] = *b"KBRYREC\0";
pub const VERSION: u16 = 9;
pub const HEADER_LEN: usize = 256;
/// Recorder-owned samples have no assigned local fighter.
pub use super::sampling::NO_LOCAL_FIGHTER;
pub(super) const RECORD_BASE_LEN: usize = 41;
const FIGHTER_BASE_LEN: usize = 74;
const OBJECT_LEN: usize = 42;

macro_rules! write_le {
    ($out:expr, $($value:expr),+ $(,)?) => {
        $($out.extend_from_slice(&$value.to_le_bytes());)+
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FinishReason {
    Ended = 1,
    Interrupted = 2,
    Shutdown = 3,
    Gap = 4,
    Truncated = 5,
    /// A normal streaming handoff within the same match generation.
    Continued = 6,
}

pub type EndReason = FinishReason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchResult {
    /// Native top-ranked fighter entry IDs, including ties; not object IDs.
    pub winners: u8,
}

#[derive(Debug)]
pub enum RecordingError {
    InvalidLimit,
    InvalidObservation,
    Allocation(TryReserveError),
    Active,
    Inactive,
    GenerationChanged,
    TimestampOutOfOrder,
    StaleSample,
    UpdateOutOfOrder,
}

impl std::fmt::Display for RecordingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Allocation(error) => {
                write!(formatter, "Cannot reserve battle recording buffer: {error}")
            }
            error => write!(formatter, "Battle recording error: {error:?}"),
        }
    }
}

impl std::error::Error for RecordingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Allocation(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendOutcome {
    Recorded,
    Truncated,
}

/// Copied controller values only; callers define button bits and axis semantics.
/// Axes and trigger values are preserved without normalization.
#[derive(Clone, Copy, Debug, Default)]
pub struct ControllerState {
    pub buttons: u64,
    pub sticks: [f32; 4],
    pub triggers: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct InputMetadata {
    pub controller_id: u32,
    pub physical: Option<ControllerState>,
    pub mapped: Option<ControllerState>,
}

/// Exact successful auxiliary read, not an inferred snapshot field.
#[derive(Clone, Copy, Debug)]
pub struct QueryObservation {
    pub object: u32,
    pub update: u64,
    pub captured: Instant,
    pub query: u16,
    /// 1 boolean, 2 sign-extended i32, 3 u64, 4 f32 bits in low 32 bits.
    pub value_type: u8,
    pub args: [u64; 5],
    pub value: u64,
}

pub(crate) use kirby_assist_core::recording_schema::{self as wire, Query, query_value_type};

/// TLV 5: 112-byte copied detail, never a native pointer.
/// Kinds: local attack prefix=1, joint transform=2, world cliff anchor=3,
/// grab slot presence/node=4, indexed hurt status=5, hurtbox=6, grab capsule=7.
/// World shield=8, reflector=9, absorber=10. Search offsets=11 (local).
/// Search world=12, defensive axes=13..15, local defensive offsets=16..18.
/// Shape fields are start/end, native radius, then optional XYZ scale.
/// Local fields retain the source joint. Axis records hold three native vectors.
/// Availability: available=1, absent=2, nonfinite=3, invalid lease=4.
#[derive(Clone, Copy, Debug)]
pub struct GeometryObservation {
    pub object: u32,
    pub update: u64,
    pub captured: Instant,
    pub kind: u8,
    pub availability: u8,
    pub args: [u64; 2],
    pub node: u64,
    pub floats: [f32; 11],
    pub ints: [i32; 4],
}
pub const CONTROLLER_LIMIT: usize = wire::CONTROLLER.limit;
/// TLV 6: dropped, deduplicated, unavailable detail counts (u32).
#[derive(Clone, Copy, Default, Debug)]
pub struct GeometryCoverage {
    pub dropped: u32,
    pub deduplicated: u32,
    pub unavailable: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct ControllerObservation {
    /// Detached mapper observations have no verified fighter-sample update.
    pub detached: bool,
    /// Separate post-trampoline timestamp; `captured` is the physical read time.
    pub mapped_captured: Option<Instant>,
    pub index: i32,
    pub object: u32,
    pub update: u64,
    pub captured: Instant,
    pub current: bool,
    pub physical: Option<ControllerState>,
    pub mapped: Option<ControllerState>,
}

pub(super) const OBSERVATION_TIMEOUT: Duration = Duration::from_millis(250);

/// Bounded mapper history. Repeated polls retain their own timestamps.
#[derive(Clone, Copy)]
pub(crate) struct LocalPacket {
    pub fence: (u64, u64),
    pub observation: ControllerObservation,
}

pub(crate) struct LocalPackets {
    slots: [Option<LocalPacket>; CONTROLLER_LIMIT],
    dropped: u32,
}

impl LocalPackets {
    pub(crate) const fn new() -> Self { Self { slots: [None; CONTROLLER_LIMIT], dropped: 0 } }

    pub(crate) fn push(&mut self, packet: LocalPacket) {
        if packet.observation.index as usize >= CONTROLLER_LIMIT {
            self.drop_one();
        } else if let Some(slot) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(packet);
        } else {
            self.drop_one();
        }
    }

    pub(crate) fn drop_one(&mut self) { self.dropped = self.dropped.saturating_add(1); }

    pub(crate) fn discard(&mut self) {
        *self = Self::new();
    }

    pub(crate) fn drain(
        &mut self,
        fence: Option<(u64, u64)>,
        now: Instant,
    ) -> ([Option<ControllerObservation>; CONTROLLER_LIMIT], u32) {
        let mut copied = [None; CONTROLLER_LIMIT];
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let Some(packet) = slot.take() else { continue };
            let age = now.checked_duration_since(packet.observation.captured);
            if Some(packet.fence) == fence && age.is_some_and(|age| age <= OBSERVATION_TIMEOUT) {
                copied[index] = Some(packet.observation);
            } else {
                self.dropped = self.dropped.saturating_add(1);
            }
        }
        (copied, std::mem::take(&mut self.dropped))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Coverage {
    /// Instrumented paths: scalar lease=1, controller callback=2, bounded objects=4.
    /// Does not mean all native APIs, geometry, controllers or objects were read.
    pub scope: u32,
    pub query_dropped: u32,
    pub controller_dropped: u32,
    pub unavailable_queries: u32,
}

/// Borrowed observations for one update. Detached controller packets carry
/// their own timestamps and need not share the reader's update number.
#[derive(Clone, Copy, Default)]
pub(crate) struct Details<'a> {
    pub queries: &'a [QueryObservation],
    pub controllers: &'a [ControllerObservation],
    pub coverage: Coverage,
    pub geometry: &'a [GeometryObservation],
    pub geometry_coverage: GeometryCoverage,
}

impl Details<'_> {
    pub fn is_empty(&self) -> bool {
        self.queries.is_empty() && self.controllers.is_empty() && self.geometry.is_empty()
            && self.coverage.query_dropped == 0 && self.coverage.controller_dropped == 0
            && self.coverage.unavailable_queries == 0 && self.geometry_coverage.dropped == 0
            && self.geometry_coverage.unavailable == 0 && self.geometry_coverage.deduplicated == 0
    }

    fn observations(&self) -> impl Iterator<Item = (u64, Instant, bool)> + '_ {
        self.queries.iter().map(|q| (q.update, q.captured, false))
            .chain(self.controllers.iter().flat_map(|c| {
                std::iter::once(c.captured).chain(c.mapped_captured)
                    .map(move |time| (c.update, time, c.detached))
            }))
            .chain(self.geometry.iter().map(|g| (g.update, g.captured, false)))
    }

    fn range(&self) -> Option<(Instant, Instant)> {
        let mut times = self.observations().map(|(_, time, _)| time);
        let first = times.next()?;
        Some(times.fold((first, first), |(min, max), time| (min.min(time), max.max(time))))
    }
}

/// Optional TLV 4, 64 bytes: reason/domain u8, known flags u16,
/// reserved u32, count/generation/update start/end/elapsed start/end u64,
/// query/controller counts u32. Known flags: generation=1, updates=2,
/// elapsed=4, count lower bound=8. Domain: callbacks=1, queries=2,
/// controllers=4, scope=8. Scope exclusions are not missing events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum LossReason {
    Contention = 1,
    Invalid = 2,
    Stale = 3,
    QueueOverflow = 4,
    BufferExhaustion = 5,
    Uninstrumented = 6,
    UpdateDiscontinuity = 7,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LossObservation {
    pub reason: LossReason,
    pub domain: u8,
    pub count: u64,
    pub generation: Option<u64>,
    pub updates: Option<(u64, u64)>,
    pub captured: Option<(Instant, Instant)>,
    pub queries: u32,
    pub controllers: u32,
    pub lower_bound: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordingMetrics {
    pub records: u64,
    pub omitted_callbacks: u64,
    pub gaps: u64,
    pub gap_microseconds: u64,
    pub dropped_on_full: u64,
    pub missing_fighters: u64,
    pub omitted_queries: u64,
    pub omitted_controllers: u64,
    pub omitted_unavailable_queries: u64,
}

/// Owns exactly one preallocated buffer. `payload_limit` includes the header;
/// `allocated_capacity` reports the allocator's actual reservation. Append and
/// finish never reserve, allocate, perform I/O, or touch native state.
/// Move this object to a writer, then call begin/reset to recycle its allocation.
/// `into_bytes` alternatively transfers the allocation to a caller.
pub struct Recording {
    bytes: Vec<u8>,
    payload_limit: usize,
    max_records: u64,
    generation: u64,
    origin: Option<Instant>,
    last_elapsed: u64,
    packet_floor: u64,
    first_update: u64,
    last_update: u64,
    flags: u8,
    reason: Option<FinishReason>,
    metrics: RecordingMetrics,
    result: Option<MatchResult>,
    last_record: usize,
    extension_start: Option<usize>,
    loss_reasons: u8,
    loss_domains: u8,
    observations_attached: bool,
    controller_count: usize,
    coverage_offset: usize,
    loss_count: u8,
}

impl Recording {
    pub fn new(max_bytes: usize) -> Result<Self, RecordingError> {
        Self::with_limits(max_bytes, (max_bytes / RECORD_BASE_LEN) as u64)
    }
    pub(super) fn record_tick(&mut self, tick: Option<u32>) {
        if self.metrics.records == 0 { return; }
        let offset = self.last_record;
        self.bytes[offset + 32] = (self.bytes[offset + 32] & !48) | (u8::from(tick.is_some()) << 4);
        self.bytes[offset + 37..offset + 41].copy_from_slice(&tick.unwrap_or(0).to_le_bytes());
    }

    pub(super) fn record_raw_tick(&mut self, value: u32) {
        if self.metrics.records == 0 { return; }
        let offset = self.last_record;
        self.bytes[offset + 32] = (self.bytes[offset + 32] & !48) | 32;
        self.bytes[offset + 37..offset + 41].copy_from_slice(&value.to_le_bytes());
    }

    pub(super) fn set_quality(&mut self, counters: [u64; 16]) {
        write_counters(&mut self.bytes[128..HEADER_LEN], counters);
    }
    pub fn begin(&mut self, sample: &MatchSample) -> Result<(), RecordingError> {
        self.begin_at(sample.generation, sample.captured)
    }
    pub fn truncated(&self) -> bool {
        self.finish_reason() == Some(FinishReason::Truncated)
    }

    pub fn with_limits(payload_limit: usize, max_records: u64) -> Result<Self, RecordingError> {
        if payload_limit < HEADER_LEN || payload_limit > MAX_PAYLOAD_LIMIT || max_records == 0 {
            return Err(RecordingError::InvalidLimit);
        }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(payload_limit).map_err(RecordingError::Allocation)?;
        bytes.resize(payload_limit, 0);
        bytes.clear();
        Ok(Self::empty(bytes, payload_limit, max_records))
    }

    fn empty(bytes: Vec<u8>, payload_limit: usize, max_records: u64) -> Self {
        Self {
            bytes,
            payload_limit,
            max_records,
            generation: 0,
            origin: None,
            last_elapsed: 0,
            packet_floor: 0,
            first_update: 0,
            last_update: 0,
            flags: 0,
            reason: None,
            metrics: RecordingMetrics::default(),
            result: None,
            last_record: 0,
            extension_start: None,
            loss_reasons: 0,
            loss_domains: 0,
            observations_attached: false,
            controller_count: 0,
            coverage_offset: 0,
            loss_count: 0,
        }
    }

    /// Starts a recording, replacing previous finalized bytes without reallocating.
    pub fn begin_at(&mut self, generation: u64, origin: Instant) -> Result<(), RecordingError> {
        if self.is_active() {
            return Err(RecordingError::Active);
        }
        self.reset();
        self.bytes.resize(HEADER_LEN, 0);
        self.generation = generation;
        self.origin = Some(origin);
        self.finalize_header();
        Ok(())
    }

    /// Discards the recording, retaining its allocation, even when active.
    pub fn reset(&mut self) {
        let mut bytes = std::mem::take(&mut self.bytes);
        bytes.clear();
        *self = Self::empty(bytes, self.payload_limit, self.max_records);
    }

    /// Explicit callback omissions/sampling gaps; callers must not report the same
    /// gap twice. Generation changes are rejected rather than silently merged.
    pub fn note_gap(&mut self, duration: Duration, omitted_callbacks: u64) -> Result<(), RecordingError> {
        if !self.is_active() {
            return Err(RecordingError::Inactive);
        }
        self.flags |= 2;
        self.metrics.gaps = self.metrics.gaps.saturating_add(1);
        self.metrics.omitted_callbacks = self.metrics.omitted_callbacks.saturating_add(omitted_callbacks);
        self.metrics.gap_microseconds = self.metrics.gap_microseconds.saturating_add(micros(duration));
        Ok(())
    }

    pub fn append(&mut self, sample: &MatchSample) -> Result<AppendOutcome, RecordingError> {
        self.append_with_objects(sample, &[])
    }

    pub fn append_with_objects(
        &mut self,
        sample: &MatchSample,
        objects: &[ObjectSample],
    ) -> Result<AppendOutcome, RecordingError> {
        self.append_packet(sample, None, objects)
    }

    pub fn append_with_input(
        &mut self,
        sample: &MatchSample,
        input: Option<&InputMetadata>,
    ) -> Result<AppendOutcome, RecordingError> {
        self.append_packet(sample, input, &[])
    }

    fn active_origin(&self, generation: u64) -> Result<Instant, RecordingError> {
        if !self.is_active() { return Err(RecordingError::Inactive); }
        if self.generation != generation { return Err(RecordingError::GenerationChanged); }
        self.origin.ok_or(RecordingError::Inactive)
    }

    fn checked_elapsed(&self, origin: Instant, captured: Instant, now: Instant) -> Result<u64, RecordingError> {
        use RecordingError::{StaleSample, TimestampOutOfOrder};
        if now.checked_duration_since(captured).ok_or(TimestampOutOfOrder)? > FRESHNESS {
            return Err(StaleSample);
        }
        let elapsed = micros(captured.checked_duration_since(origin).ok_or(TimestampOutOfOrder)?);
        if elapsed < self.last_elapsed { return Err(TimestampOutOfOrder); }
        Ok(elapsed)
    }

    // Check the old part's clock and update floor before handing it to the
    // writer. A fresh part has no previous update against which to validate.
    pub(super) fn validate_packet(
        &self,
        sample: &MatchSample,
        input: Option<&InputMetadata>,
        objects: &[ObjectSample],
    ) -> Result<u64, RecordingError> {
        let origin = self.origin.ok_or(RecordingError::Inactive)?;
        if objects.len() > MAX_PAYLOAD_LIMIT / OBJECT_LEN {
            return Err(RecordingError::InvalidLimit);
        }
        // The decoder associates each fighter with the identity in the same
        // roster slot. A missing pose is allowed, a different fighter is not.
        if sample.fighters.iter().zip(&sample.roster_ids)
            .any(|(fighter, id)| fighter.as_ref().is_some_and(|f| Some(f.id) != *id))
        {
            return Err(RecordingError::InvalidObservation);
        }
        if objects.iter().enumerate().any(|(index, object)| {
            !matches!(object.id >> 28, 1 | 4)
                || objects[..index].iter().any(|previous| previous.id == object.id)
                || object.position.iter().chain(object.velocity.iter()).any(|v| !v.is_finite())
        }) || input.is_some_and(|input| input.controller_id >= 8) {
            return Err(RecordingError::InvalidObservation);
        }
        let elapsed = self.checked_elapsed(origin, sample.captured, Instant::now())?;
        if (self.metrics.records != 0 || self.last_update != 0) && sample.update <= self.last_update {
            return Err(RecordingError::UpdateOutOfOrder);
        }
        Ok(elapsed)
    }

    fn append_packet(
        &mut self,
        sample: &MatchSample,
        input: Option<&InputMetadata>,
        objects: &[ObjectSample],
    ) -> Result<AppendOutcome, RecordingError> {
        self.active_origin(sample.generation)?;
        let elapsed = self.validate_packet(sample, input, objects)?;
        let mut length = RECORD_BASE_LEN
            + usize::from(sample.stage_id.is_some()) * 4
            + sample.roster_ids.iter().flatten().count() * 4
            + input.map_or(0, input_len)
            + if objects.is_empty() { 0 } else { 4 + objects.len() * OBJECT_LEN };
        let mut options = [0; super::sampling::CAPACITY];
        for (fighter, mask) in sample.fighters.iter().flatten().zip(&mut options) {
            let (bits, bytes) = fighter_layout(fighter);
            *mask = bits;
            length += bytes;
        }
        if self.metrics.records >= self.max_records || length > self.payload_limit - self.bytes.len() {
            self.metrics.dropped_on_full = self.metrics.dropped_on_full.saturating_add(1);
            self.metrics.omitted_callbacks = self.metrics.omitted_callbacks.saturating_add(1);
            self.sample_loss(sample, LossReason::BufferExhaustion, (sample.update, sample.update), true);
            self.finish(FinishReason::Truncated)?;
            return Ok(AppendOutcome::Truncated);
        }
        let before = self.bytes.len();
        self.last_record = before;
        self.extension_start = None;
        self.observations_attached = false;
        self.controller_count = 0;
        self.coverage_offset = 0;
        self.loss_count = 0;
        let roster_mask = slot_mask(&sample.roster_ids);
        let fighter_mask = slot_mask(&sample.fighters);
        let out = &mut self.bytes;
        write_le!(out, (length as u32), sample.generation, sample.update, elapsed, sample.local);
        out.push(
            u8::from(sample.stage_id.is_some())
                | (u8::from(input.is_some()) << 1)
                | (u8::from(!objects.is_empty()) << 2),
        );
        write_le!(out, roster_mask, fighter_mask, 0u32);
        if let Some(stage) = sample.stage_id {
            out.extend_from_slice(&stage.to_le_bytes());
        }
        for id in sample.roster_ids.iter().flatten() {
            out.extend_from_slice(&id.to_le_bytes());
        }
        for (fighter, mask) in sample.fighters.iter().flatten().zip(options) {
            write_fighter(out, fighter, mask);
        }
        if let Some(input) = input {
            write_input(out, input);
            self.flags |= 1;
        }
        if !objects.is_empty() {
            out.extend_from_slice(&(objects.len() as u32).to_le_bytes());
            for object in objects {
                write_le!(out, object.id, object.kind, object.owner, object.status);
                for value in object.position.into_iter().chain(object.velocity) {
                    out.extend_from_slice(&value.to_le_bytes());
                }
                out.extend_from_slice(&object.active_attacks.to_le_bytes());
            }
        }
        debug_assert_eq!(self.bytes.len() - before, length);
        let missing = (roster_mask & !fighter_mask).count_ones() as u64;
        if missing != 0 {
            self.flags |= 4;
        }
        self.metrics.missing_fighters = self.metrics.missing_fighters.saturating_add(missing);
        if self.metrics.records == 0 {
            self.first_update = sample.update;
        }
        self.metrics.records += 1;
        self.last_update = sample.update;
        self.packet_floor = self.last_elapsed;
        self.last_elapsed = elapsed;
        Ok(AppendOutcome::Recorded)
    }

    pub(crate) fn details_attached(&self, generation: u64, update: u64) -> bool {
        self.generation == generation && self.last_update == update && self.observations_attached
    }

    pub(crate) fn accepts_local_packet(&self, packet: &ControllerObservation, now: Instant) -> bool {
        let Some(origin) = self.origin else { return false; };
        [Some(packet.captured), packet.mapped_captured].into_iter().flatten().all(|time| {
            time.checked_duration_since(origin).is_some_and(|elapsed| micros(elapsed) >= self.packet_floor)
                && now.checked_duration_since(time).is_some_and(|age| age <= OBSERVATION_TIMEOUT)
        })
    }

    /// A matching clock anchors a physical/mapped pair in time. It does
    /// not establish which fighter consumed the input.
    pub(super) fn append_mapper_packet(&mut self, packet: ControllerObservation, tick: u32, now: Instant) -> bool {
        if !self.observations_attached || self.metrics.records == 0
            || self.bytes[self.last_record + 32] & 48 == 0
            || self.bytes[self.last_record + 37..self.last_record + 41] != tick.to_le_bytes()
            || packet.mapped_captured.is_none()
            || self.last_timestamp().is_none_or(|last| packet.captured < last)
        {
            return false;
        }
        self.append_local_packet(packet, now, true)
    }

    /// Preserve a late or unmatched report at exit without inventing a tick.
    pub(super) fn append_final_packet(&mut self, packet: ControllerObservation, now: Instant) -> bool {
        self.append_local_packet(packet, now, false)
    }

    fn append_local_packet(&mut self, packet: ControllerObservation, now: Instant, same_counter: bool) -> bool {
        if !self.is_active() || self.metrics.records == 0 || !packet.detached
            || self.controller_count >= CONTROLLER_LIMIT || !self.accepts_local_packet(&packet, now)
        {
            return false;
        }
        let controllers = std::slice::from_ref(&packet);
        let batch = Details { controllers, coverage: Coverage { scope: 2, ..Default::default() }, ..Default::default() };
        let mut size = wire::CONTROLLER.encoded_len() + controller_extra(&packet);
        if !self.observations_attached {
            size += wire::COVERAGE.encoded_len() + wire::GEOMETRY_COVERAGE.encoded_len();
        }
        if !self.extension_fits(size) || validate_details(batch).is_err() {
            return false;
        }
        let Some(origin) = self.origin else { return false };
        let start = self.begin_extension();
        if self.observations_attached {
            write_controllers(&mut self.bytes, origin, controllers, same_counter, false);
        } else {
            // A contended enrichment can leave the final base without coverage.
            // Record only the actual controller scope using the exit cutoff above.
            self.coverage_offset = write_details(&mut self.bytes, origin, batch, 0);
            self.observations_attached = true;
        }
        self.finish_extension(start, size);
        self.bytes[self.coverage_offset] |= 2;
        self.flags |= 1;
        self.controller_count += 1;
        self.last_elapsed = self.last_elapsed.max(micros(packet.mapped_captured.unwrap_or(packet.captured).duration_since(origin)));
        true
    }

    /// Atomically enrich only the latest matching callback packet. Never allocates.
    pub fn attach_observations(
        &mut self, generation: u64, update: u64, queries: &[QueryObservation],
        controllers: &[ControllerObservation], coverage: Coverage,
    ) -> Result<AppendOutcome, RecordingError> {
        self.attach_details(generation, update, queries, controllers, coverage, &[], GeometryCoverage::default())
    }

    pub fn attach_details(
        &mut self, generation: u64, update: u64, queries: &[QueryObservation],
        controllers: &[ControllerObservation], coverage: Coverage,
        geometry: &[GeometryObservation], geometry_coverage: GeometryCoverage,
    ) -> Result<AppendOutcome, RecordingError> {
        self.attach_batch(generation, update, Details {
            queries, controllers, coverage, geometry, geometry_coverage,
        })
    }

    pub(crate) fn attach_batch(&mut self, generation: u64, update: u64, batch: Details<'_>)
        -> Result<AppendOutcome, RecordingError>
    {
        self.attach_batch_with_policy(generation, update, batch, false, 0)
    }

    pub(super) fn attach_batch_with_policy(&mut self, generation: u64, update: u64,
        mut batch: Details<'_>, streaming: bool, opening_count: usize) -> Result<AppendOutcome, RecordingError>
    {
        let Details { queries, controllers, coverage, geometry, geometry_coverage } = batch;
        let origin = self.active_origin(generation)?;
        if self.metrics.records == 0 || update != self.last_update {
            return Err(RecordingError::UpdateOutOfOrder);
        }
        if self.observations_attached || controllers.len() > CONTROLLER_LIMIT {
            return Err(RecordingError::InvalidLimit);
        }
        if opening_count > controllers.len() || (opening_count != 0 && (
            update != 1 || self.metrics.records != 1 || self.bytes[self.last_record + 32] & 48 == 0
            || self.bytes[self.last_record + 37..self.last_record + 41] != 0u32.to_le_bytes()
            || controllers[..opening_count].iter().any(|p| !p.detached || p.mapped_captured.is_none_or(|t|
                t < p.captured || t > self.last_timestamp().unwrap_or(origin)))
        )) { return Err(RecordingError::InvalidLimit); }
        validate_details(batch)?;
        let now = Instant::now();
        let mut latest = self.last_elapsed;
        for (observed_update, captured, detached) in batch.observations() {
            if !detached {
                if observed_update != update { return Err(RecordingError::UpdateOutOfOrder); }
                latest = latest.max(self.checked_elapsed(origin, captured, now)?);
            }
        }
        // Detached polls have an independent ordering floor inside the packet.
        for packet in controllers.iter().filter(|c| c.detached) {
            if !self.accepts_local_packet(packet, now) { return Err(RecordingError::TimestampOutOfOrder); }
            latest = latest.max(micros(packet.mapped_captured.unwrap_or(packet.captured).duration_since(origin)));
        }
        let controls = controllers.iter().map(|c| wire::CONTROLLER.encoded_len() + controller_extra(c)).sum::<usize>()
            + wire::COVERAGE.encoded_len()
            + wire::GEOMETRY_COVERAGE.encoded_len();
        let mut extension = controls + geometry.len() * wire::GEOMETRY.encoded_len()
            + queries.iter().map(|q| wire::COMPACT_QUERY.encoded_len()
                + std::mem::size_of_val(query_args(q))).sum::<usize>();
        let partial = streaming && !self.extension_fits(extension) && self.extension_fits(controls);
        if partial {
            // All spares may be waiting on SD. Preserve the base, counter and
            // controller timeline in the remaining bytes until rotation resumes.
            batch.queries = &[];
            batch.geometry = &[];
            batch.coverage.query_dropped = coverage.query_dropped.saturating_add(queries.len() as u32);
            batch.geometry_coverage.dropped = geometry_coverage.dropped.saturating_add(geometry.len() as u32);
            extension = controls;
            latest = batch.observations().fold(self.last_elapsed, |last, (_, time, _)|
                last.max(micros(time.duration_since(origin))));
        } else if !self.extension_fits(extension) {
            self.reject_details(generation, update, batch, LossReason::BufferExhaustion, true);
            self.finish(FinishReason::Truncated)?;
            return Ok(AppendOutcome::Truncated);
        }
        self.observations_attached = true;
        let start = self.begin_extension();
        self.controller_count = controllers.len();
        self.coverage_offset = write_details(&mut self.bytes, origin, batch, opening_count);
        self.finish_extension(start, extension);
        if !controllers.is_empty() { self.flags |= 1; }
        self.last_elapsed = latest;
        self.note_observation_omissions(0, 0, batch.coverage);
        if partial {
            self.note_full_drop();
            self.note_loss(LossObservation {
                reason: LossReason::BufferExhaustion,
                domain: u8::from(!queries.is_empty()) * 2 | u8::from(!geometry.is_empty()) * 8,
                generation: Some(generation), updates: Some((update, update)), captured: None,
                count: (queries.len() + geometry.len()) as u64, queries: queries.len() as u32,
                controllers: 0, lower_bound: false,
            });
        }
        self.note_coverage_loss(generation, coverage);
        self.note_geometry_loss(generation, geometry_coverage);
        Ok(AppendOutcome::Recorded)
    }

    /// Use the same accounting for rejected batches and a full recording.
    pub(crate) fn reject_details(&mut self, generation: u64, update: u64, batch: Details<'_>,
        reason: LossReason, timestamps_valid: bool) {
        let Details { queries, controllers, coverage, geometry, geometry_coverage } = batch;
        let same_update = batch.observations().all(|(id, _, detached)| detached || id == update);
        self.note_omissions(1);
        self.note_observation_omissions(queries.len() as u64, controllers.len() as u64, coverage);
        self.note_loss(LossObservation {
            reason, domain: 2 | 4 | if geometry.is_empty() { 0 } else { 8 },
            count: (queries.len() + controllers.len() + geometry.len()).max(1) as u64,
            generation: Some(generation), updates: same_update.then_some((update, update)),
            captured: if timestamps_valid { batch.range() } else { None },
            queries: queries.len() as u32, controllers: controllers.len() as u32, lower_bound: false,
        });
        self.note_coverage_loss(generation, coverage);
        self.note_geometry_loss(generation, geometry_coverage);
        if reason == LossReason::BufferExhaustion { self.note_full_drop(); }
    }

    // Details and loss records share one length-prefixed extension. Reserve
    // the prefix only once and derive both lengths from bytes actually written.
    fn extension_fits(&self, length: usize) -> bool {
        let prefix = if self.extension_start.is_none() { 4 } else { 0 };
        length + prefix <= self.payload_limit - self.bytes.len()
    }

    fn begin_extension(&mut self) -> usize {
        if self.extension_start.is_none() {
            self.extension_start = Some(self.bytes.len());
            self.bytes.extend_from_slice(&0u32.to_le_bytes());
            self.bytes[self.last_record + 32] |= 8;
        }
        self.bytes.len()
    }

    fn finish_extension(&mut self, start: usize, expected: usize) {
        debug_assert_eq!(self.bytes.len() - start, expected);
        let extension = self.extension_start.expect("extension started");
        let total = self.bytes.len() - self.last_record;
        let length = self.bytes.len() - extension - 4;
        self.bytes[self.last_record..self.last_record + 4].copy_from_slice(&(total as u32).to_le_bytes());
        self.bytes[extension..extension + 4].copy_from_slice(&(length as u32).to_le_bytes());
    }

    pub(crate) fn note_coverage_loss(&mut self, generation: u64, coverage: Coverage) {
        if coverage.query_dropped != 0 || coverage.controller_dropped != 0 {
            self.note_loss(LossObservation { reason: LossReason::QueueOverflow,
                domain: (u8::from(coverage.query_dropped != 0) * 2) | (u8::from(coverage.controller_dropped != 0) * 4),
                count: coverage.query_dropped as u64 + coverage.controller_dropped as u64,
                generation: Some(generation), updates: None, captured: None,
                queries: coverage.query_dropped, controllers: coverage.controller_dropped, lower_bound: false });
        }
        if self.loss_reasons & (1 << (LossReason::Uninstrumented as u8 - 1)) == 0 {
            self.note_loss(LossObservation { reason: LossReason::Uninstrumented, domain: 8,
                count: 0, generation: Some(generation), updates: None, captured: None,
                queries: 0, controllers: 0, lower_bound: false });
        }
    }

    pub(crate) fn note_geometry_loss(&mut self, generation: u64, coverage: GeometryCoverage) {
        for (count, reason) in
            [(coverage.dropped, LossReason::QueueOverflow), (coverage.unavailable, LossReason::Invalid)]
        {
            if count != 0 {
                self.note_loss(LossObservation { reason, domain: 8, count: u64::from(count),
                    generation: Some(generation), updates: None, captured: None,
                    queries: 0, controllers: 0, lower_bound: false });
            }
        }
    }

    /// Loss summaries never allocate or reserve. Header bitmaps survive exhaustion;
    /// bit 6 means that detailed loss TLVs could not all be retained.
    pub(crate) fn note_loss(&mut self, loss: LossObservation) {
        let Some(origin) = self.origin else { return };
        if loss.generation.is_some_and(|g| g != self.generation) { return; }
        self.loss_reasons |= 1 << (loss.reason as u8 - 1);
        self.loss_domains |= loss.domain;
        if loss.lower_bound || loss.generation.is_none() { self.flags |= 64; }
        let elapsed = loss.captured.and_then(|(first, last)| {
            if last < first { return None; }
            Some((micros(first.checked_duration_since(origin)?), micros(last.checked_duration_since(origin)?)))
        });
        let updates = loss.updates.filter(|(first, last)| first <= last);
        if usize::from(self.loss_count) >= wire::LOSS.limit
            || loss.reason == LossReason::BufferExhaustion
            || !self.is_active() || self.metrics.records == 0
            || !self.extension_fits(wire::LOSS.encoded_len())
        {
            self.flags |= 64;
            self.finalize_header();
            return;
        }
        let start = self.begin_extension();
        self.loss_count += 1;
        let known = u16::from(loss.generation.is_some()) | (u16::from(updates.is_some()) << 1)
            | (u16::from(elapsed.is_some()) << 2) | (u16::from(loss.lower_bound) << 3);
        wire::write_loss(&mut self.bytes, loss.reason as u8, loss.domain, known, 0, loss.count,
            loss.generation.unwrap_or(0), updates.unwrap_or_default().into(),
            elapsed.unwrap_or_default().into(), loss.queries, loss.controllers);
        self.finish_extension(start, wire::LOSS.encoded_len());
        self.finalize_header();
    }

    pub(crate) fn sample_loss(&mut self, sample: &MatchSample, reason: LossReason, updates: (u64, u64), timed: bool) {
        self.note_loss(LossObservation {
            reason, domain: 1, count: updates.1 - updates.0 + 1,
            generation: Some(sample.generation), updates: Some(updates),
            captured: timed.then_some((sample.captured, sample.captured)),
            queries: 0, controllers: 0, lower_bound: false,
        });
    }

    pub(crate) fn note_observation_omissions(&mut self, queries: u64, controllers: u64, coverage: Coverage) {
        self.metrics.omitted_queries = self.metrics.omitted_queries.saturating_add(queries).saturating_add(coverage.query_dropped as u64);
        self.metrics.omitted_controllers = self.metrics.omitted_controllers.saturating_add(controllers).saturating_add(coverage.controller_dropped as u64);
        self.metrics.omitted_unavailable_queries = self.metrics.omitted_unavailable_queries.saturating_add(coverage.unavailable_queries as u64);
        if self.reason.is_some() { self.finalize_header(); }
    }

    pub(crate) fn note_full_drop(&mut self) {
        self.metrics.dropped_on_full = self.metrics.dropped_on_full.saturating_add(1);
        self.finalize_header();
    }

    /// Account for callback loss without inventing a timed sampling gap.
    pub fn note_omissions(&mut self, omitted: u64) {
        self.metrics.omitted_callbacks = self.metrics.omitted_callbacks.saturating_add(omitted);
        if omitted != 0 {
            self.flags |= 2;
        }
        if self.reason.is_some() {
            self.finalize_header();
        }
    }

    /// A later verified result may refine an interruption, but never truncation.
    pub fn finish(&mut self, reason: FinishReason) -> Result<(), RecordingError> {
        if self.origin.is_none() { return Err(RecordingError::Inactive); }
        if let Some(previous) = self.reason {
            if (previous, reason) != (FinishReason::Interrupted, FinishReason::Ended) { return Ok(()); }
        }
        self.reason = Some(reason);
        if reason == FinishReason::Truncated {
            self.flags |= 8;
        }
        self.finalize_header();
        Ok(())
    }

    pub fn set_result(&mut self, result: MatchResult) {
        if self.origin.is_none() || self.bytes.len() < HEADER_LEN {
            return;
        }
        self.result = Some(result);
        self.flags |= 16;
        self.finalize_header();
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
    pub fn allocated_capacity(&self) -> usize {
        self.bytes.capacity()
    }
    pub(super) fn last_timestamp(&self) -> Option<Instant> {
        self.origin?.checked_add(self.captured_duration())
    }
    pub fn captured_duration(&self) -> Duration {
        Duration::from_micros(self.last_elapsed)
    }
    pub fn payload_limit(&self) -> usize {
        self.payload_limit
    }
    pub fn is_active(&self) -> bool {
        self.origin.is_some() && self.reason.is_none()
    }
    pub fn generation(&self) -> Option<u64> {
        self.origin.map(|_| self.generation)
    }
    pub fn finish_reason(&self) -> Option<FinishReason> {
        self.reason
    }
    pub fn metrics(&self) -> RecordingMetrics {
        self.metrics
    }

    fn finalize_header(&mut self) {
        let length = self.bytes.len() as u64;
        let header = &mut self.bytes[..HEADER_LEN];
        header[..8].copy_from_slice(&MAGIC);
        header[8..10].copy_from_slice(&VERSION.to_le_bytes());
        header[10..12].copy_from_slice(&(HEADER_LEN as u16).to_le_bytes());
        header[12] = 1; // Time unit: microseconds.
        header[13] = self.flags;
        header[14] = self.reason.map_or(0, |reason| reason as u8);
        header[15] = self.loss_reasons;
        header[121] = self.loss_domains;
        header[120] = self.result.map_or(0, |result| result.winners);
        for (offset, value) in [(122, self.metrics.omitted_queries), (124, self.metrics.omitted_controllers), (126, self.metrics.omitted_unavailable_queries)] {
            header[offset..offset + 2].copy_from_slice(&(value.min(u16::MAX as u64) as u16).to_le_bytes());
            if value > u16::MAX as u64 { header[13] |= 32; }
        }
        let counters = [
            self.payload_limit as u64, self.max_records, self.generation, self.metrics.records, length,
            self.metrics.omitted_callbacks, self.metrics.gaps, self.metrics.gap_microseconds,
            self.first_update, self.last_update, self.last_elapsed, self.metrics.dropped_on_full,
            self.metrics.missing_fighters,
        ];
        write_counters(&mut header[16..120], counters);
    }
}

#[path = "recording_encoding.rs"]
mod encoding;
use encoding::*;
