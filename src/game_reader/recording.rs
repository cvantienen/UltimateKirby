//! Portable, bounded callback recordings. Version 5 uses little-endian primitives,
//! retaining the v4 128-byte header and TLVs 1-3. Loss TLV 4 is documented
//! by LossObservation below. Header 15 is reason bitmap (reason minus one),
//! 121 is loss domain bitmap; flag bit 6 marks incomplete/unavailable details.
//! Header counts and loss/coverage summaries overlap: never sum them blindly.
//! Loss timestamps are observation times, not inferred missing-frame intervals.
//! IEEE-754 f32 bits, microseconds since begin (never inferred frames), and slot masks.
//! Header offsets: magic 0, version 8, header size 10, time unit 12, flags 13,
//! finish reason 14, payload limit 16, record limit 24, generation 32, count 40,
//! byte length 48, omitted callbacks 56, gap count 64, gap microseconds 72,
//! first/last update 80/88, last elapsed microseconds 96, full-buffer drops 104,
//! missing roster fighters 112; version 2 winner entry mask at 120 (header flag
//! bit 4 means authoritative result present); remaining bytes are reserved zeroes.
//! DEAD/REBIRTH fighter packets retain identity/status; combat scalars are zero,
//! situation is UNAVAILABLE, and optional combat facts are absent.
//! Records: u32 total length, generation/update/elapsed u64, local u32, option
//! flags u8 (stage/input), roster/fighter slot masks u16, optional stage i32,
//! roster IDs u32 in slot order, fighters in slot order, optional input metadata.
//! Fighter wire order follows `write_fighter`; optional values follow their u16
//! presence mask in bit order. Boolean groups use bit masks in array order.
//! Version 2 adds fighter option bit 7: entry i32, depth/scale/motion-end f32,
//! cancel/passable-ground/hit-infliction u8 mask, active attack slots u16,
//! capture-target presence u8 mask and present IDs u32, dead-area classification i32.
//! Version 3 adds fighter option bit 8: contact slot mask u8 (down/left/right/up),
//! present contacts with position/normal f32 pairs and material u64. Record option
//! bit 2 adds an attack-observed object count u32 after input, then 42-byte objects:
//! id u32, kind i32, owner u64, status i32, position[3]/velocity[2] f32, attacks u16.
//! Objects are bounded attack-observed weapon/items, not exhaustive enumeration.
//! Version 4 record option bit 3 adds u32 extension length and TLVs: u16 kind,
//! u32 payload length. Query kind 1 (72 bytes): object u32, update/elapsed u64,
//! query u16, value type/source u8, args[5]/value u64. Source 1 is native.
//! Controller kind 2: index i32, object u32, update/elapsed u64, flags u8
//! (physical/mapped/current bits 0/1/2; bit 3 means mapped triggers unavailable;
//! v8 bit4 means detached local mapper packet with unknown update/fighter;
//! v8 bit5 inserts mapped capture elapsed u64 immediately after flags),
//! present 32-byte controller states. Physical buttons are held bits only;
//! mapped axes are unnormalized native i8 values copied as f32, and its absent
//! triggers are zero placeholders explicitly marked by bit 3.
//! Coverage kind 3 (16 bytes): scope, query drops, controller drops, unavailable
//! scalar queries as u32. Scope bits scalar lease/controller/bounded objects.
//! Header 122/124/126 contain saturated u16 omitted query/controller/unavailable
//! counts (lost extensions included); flag bit 5 marks counter saturation.
//! Header elapsed at 96 includes the latest retained extension observation.
//! Scope is not exhaustive API coverage: geometry and direct reads are excluded.
//! Records remain callback observations, not guaranteed simulation-frame snapshots.
use super::sampling::{FighterSample, MatchSample, ObjectSample, FRESHNESS};
use std::collections::TryReserveError;
use std::time::{Duration, Instant};

pub const DEFAULT_PAYLOAD_LIMIT: usize = 18 * 1024 * 1024;
pub const MAX_PAYLOAD_LIMIT: usize = 24 * 1024 * 1024;
pub const DEFAULT_MAX_RECORDS: u64 = 100_000;
pub const MAGIC: [u8; 8] = *b"KBRYREC\0";
pub const VERSION: u16 = 8;
pub const HEADER_LEN: usize = 128;
const RECORD_BASE_LEN: usize = 37;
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
}

pub type EndReason = FinishReason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchResult {
    /// Native top-ranked fighter entry IDs, including ties; not object IDs.
    pub winners: u8,
}

/// Worker-facing owner; moving it to a pending writer transfers the single buffer.
pub struct Recording(RecordingBuffer);

impl Recording {
    pub fn new(max_bytes: usize) -> Result<Self, RecordingError> {
        RecordingBuffer::new(max_bytes, DEFAULT_MAX_RECORDS).map(Self)
    }
    pub fn begin(&mut self, sample: &MatchSample) -> Result<(), RecordingError> {
        self.0.begin(sample.generation, sample.captured)
    }
    pub fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
    pub fn truncated(&self) -> bool {
        self.0.finish_reason() == Some(FinishReason::Truncated)
    }
}

impl std::ops::Deref for Recording {
    type Target = RecordingBuffer;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for Recording {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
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

pub(crate) fn observation_range(queries: &[QueryObservation], controllers: &[ControllerObservation]) -> Option<(Instant, Instant)> {
    let mut captured = queries.iter().map(|q| q.captured).chain(controllers.iter().flat_map(|c| [Some(c.captured), c.mapped_captured].into_iter().flatten()));
    let first = captured.next()?;
    Some(captured.fold((first, first), |(min, max), value| (min.min(value), max.max(value))))
}

pub(crate) fn detail_range(queries: &[QueryObservation], controllers: &[ControllerObservation], geometry: &[GeometryObservation]) -> Option<(Instant, Instant)> {
    let range = observation_range(queries, controllers);
    geometry.iter().fold(range, |range, g| Some(match range {
        Some((first, last)) => (first.min(g.captured), last.max(g.captured)),
        None => (g.captured, g.captured),
    }))
}

macro_rules! recording_queries {
    ($($variant:ident = $id:literal, $name:literal, $kind:literal, $version:literal,
        [$(($arg:literal, $arg_type:literal)),*];)*) => {
        #[allow(dead_code)]
        #[derive(Clone, Copy, PartialEq, Eq)]
        #[repr(u16)]
        pub(crate) enum Query { $($variant = $id,)* }

        pub(crate) fn query_value_type(query: u16) -> Option<u8> {
            match query { $($id => Some($kind),)* _ => None }
        }
    };
}

// No filesystem access or host-only parser is needed by the Switch.
include!("../../tools/workbench_app/recording_queries.rs");

/// Version 6 TLV 5: 112-byte copied detail, never a native pointer.
/// Kinds: local attack prefix=1, joint transform=2, world cliff anchor=3,
/// grab slot presence/node=4, indexed hurt status=5 (kinds 4/5 since version 8).
/// Indexed observations do not enumerate hurtboxes or describe grab volumes.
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
pub const GEOMETRY_LIMIT: usize = 16;
/// Version 6 TLV 6: dropped, deduplicated, unavailable detail counts (u32).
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

#[derive(Clone, Copy, Debug, Default)]
pub struct Coverage {
    /// Instrumented paths: scalar lease=1, controller callback=2, bounded objects=4.
    /// Does not mean all native APIs, geometry, controllers or objects were read.
    pub scope: u32,
    pub query_dropped: u32,
    pub controller_dropped: u32,
    pub unavailable_queries: u32,
}

/// Optional v4 TLV 4, 64 bytes: reason/domain u8, known flags u16,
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
pub struct RecordingBuffer {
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
    active: bool,
    metrics: RecordingMetrics,
    result: Option<MatchResult>,
    last_record: usize,
    extension_start: Option<usize>,
    loss_reasons: u8,
    loss_domains: u8,
    observations_attached: bool,
    loss_count: u8,
}

impl RecordingBuffer {
    pub fn new(payload_limit: usize, max_records: u64) -> Result<Self, RecordingError> {
        if payload_limit < HEADER_LEN || payload_limit > MAX_PAYLOAD_LIMIT || max_records == 0 {
            return Err(RecordingError::InvalidLimit);
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(payload_limit)
            .map_err(RecordingError::Allocation)?;
        bytes.resize(payload_limit, 0);
        bytes.clear();
        Ok(Self {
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
            active: false,
            metrics: RecordingMetrics::default(),
            result: None,
            last_record: 0,
            extension_start: None,
            loss_reasons: 0,
            loss_domains: 0,
            observations_attached: false,
            loss_count: 0,
        })
    }

    pub fn with_defaults() -> Result<Self, RecordingError> {
        Self::new(DEFAULT_PAYLOAD_LIMIT, DEFAULT_MAX_RECORDS)
    }

    /// Starts a recording, replacing previous finalized bytes without reallocating.
    pub fn begin(&mut self, generation: u64, origin: Instant) -> Result<(), RecordingError> {
        if self.active {
            return Err(RecordingError::Active);
        }
        self.reset();
        self.bytes.resize(HEADER_LEN, 0);
        self.generation = generation;
        self.origin = Some(origin);
        self.active = true;
        self.finalize_header();
        Ok(())
    }

    /// Discards the recording, retaining its allocation, even when active.
    pub fn reset(&mut self) {
        self.bytes.clear();
        self.origin = None;
        self.active = false;
        self.reason = None;
        self.flags = 0;
        self.metrics = RecordingMetrics::default();
        self.result = None;
        self.last_elapsed = 0;
        self.packet_floor = 0;
        self.first_update = 0;
        self.last_update = 0;
        self.extension_start = None;
        self.loss_reasons = 0;
        self.loss_domains = 0;
        self.observations_attached = false;
        self.loss_count = 0;
    }

    /// Explicit callback omissions/sampling gaps; callers must not report the same
    /// gap twice. Generation changes are rejected rather than silently merged.
    pub fn note_gap(
        &mut self,
        duration: Duration,
        omitted_callbacks: u64,
    ) -> Result<(), RecordingError> {
        if !self.active {
            return Err(RecordingError::Inactive);
        }
        self.flags |= 2;
        self.metrics.gaps = self.metrics.gaps.saturating_add(1);
        self.metrics.omitted_callbacks = self
            .metrics
            .omitted_callbacks
            .saturating_add(omitted_callbacks);
        self.metrics.gap_microseconds = self
            .metrics
            .gap_microseconds
            .saturating_add(micros(duration));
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

    fn append_packet(
        &mut self,
        sample: &MatchSample,
        input: Option<&InputMetadata>,
        objects: &[ObjectSample],
    ) -> Result<AppendOutcome, RecordingError> {
        if !self.active {
            return Err(RecordingError::Inactive);
        }
        if sample.generation != self.generation {
            return Err(RecordingError::GenerationChanged);
        }
        if objects.len() > 32 {
            return Err(RecordingError::InvalidLimit);
        }
        if objects.iter().enumerate().any(|(index, object)| {
            !matches!(object.id >> 28, 1 | 4)
                || objects[..index].iter().any(|previous| previous.id == object.id)
                || object.position.iter().chain(object.velocity.iter()).any(|v| !v.is_finite())
        }) || input.is_some_and(|input| input.controller_id >= 8) {
            return Err(RecordingError::InvalidObservation);
        }
        let age = Instant::now()
            .checked_duration_since(sample.captured)
            .ok_or(RecordingError::TimestampOutOfOrder)?;
        if age > FRESHNESS {
            return Err(RecordingError::StaleSample);
        }
        let elapsed = sample
            .captured
            .checked_duration_since(self.origin.unwrap())
            .ok_or(RecordingError::TimestampOutOfOrder)?;
        let elapsed = micros(elapsed);
        if elapsed < self.last_elapsed {
            return Err(RecordingError::TimestampOutOfOrder);
        }
        if self.metrics.records != 0 && sample.update <= self.last_update {
            return Err(RecordingError::UpdateOutOfOrder);
        }
        let length = RECORD_BASE_LEN
            + usize::from(sample.stage_id.is_some()) * 4
            + sample.roster_ids.iter().flatten().count() * 4
            + sample
                .fighters
                .iter()
                .flatten()
                .map(fighter_len)
                .sum::<usize>()
            + input.map_or(0, input_len)
            + if objects.is_empty() {
                0
            } else {
                4 + objects.len() * OBJECT_LEN
            };
        if self.metrics.records >= self.max_records
            || length > self.payload_limit - self.bytes.len()
        {
            self.metrics.dropped_on_full = self.metrics.dropped_on_full.saturating_add(1);
            self.metrics.omitted_callbacks = self.metrics.omitted_callbacks.saturating_add(1);
            self.sample_loss(sample, LossReason::BufferExhaustion, 1, Some((sample.update, sample.update)), true, 0, 0);
            self.finish(FinishReason::Truncated)?;
            return Ok(AppendOutcome::Truncated);
        }
        let before = self.bytes.len();
        self.last_record = before;
        self.extension_start = None;
        self.observations_attached = false;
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
        write_le!(out, roster_mask, fighter_mask);
        if let Some(stage) = sample.stage_id {
            out.extend_from_slice(&stage.to_le_bytes());
        }
        for id in sample.roster_ids.iter().flatten() {
            out.extend_from_slice(&id.to_le_bytes());
        }
        for fighter in sample.fighters.iter().flatten() {
            write_fighter(out, fighter);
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
                && now.checked_duration_since(time).is_some_and(|age| age <= FRESHNESS)
        })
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
        if !self.active { return Err(RecordingError::Inactive); }
        if generation != self.generation { return Err(RecordingError::GenerationChanged); }
        if self.metrics.records == 0 || update != self.last_update {
            return Err(RecordingError::UpdateOutOfOrder);
        }
        if self.observations_attached || queries.len() > 256 || controllers.len() > 8 || geometry.len() > GEOMETRY_LIMIT {
            return Err(RecordingError::InvalidLimit);
        }
        for q in queries {
            if query_value_type(q.query) != Some(q.value_type)
                || (q.value_type == 1 && q.value > 1)
                || (q.value_type == 2 && (q.value as i32 as i64 as u64) != q.value)
                || (q.value_type == 4 && (q.value > u32::MAX as u64 || !f32::from_bits(q.value as u32).is_finite())) {
                return Err(RecordingError::InvalidObservation);
            }
        }
        if coverage.scope & !7 != 0 { return Err(RecordingError::InvalidObservation); }
        for c in controllers {
            if !(0..8).contains(&c.index)
                || (c.detached && (c.update != 0 || c.object != 0 || c.current || c.physical.is_none()))
                || c.mapped_captured.is_some_and(|time| c.mapped.is_none() || time < c.captured)
                || [c.physical, c.mapped].into_iter().flatten()
                .any(|state| state.sticks.into_iter().chain(state.triggers).any(|v| !v.is_finite())) {
                return Err(RecordingError::InvalidObservation);
            }
        }
        for g in geometry {
            if !(1..=5).contains(&g.kind) || !(1..=4).contains(&g.availability)
                || g.floats.iter().any(|v| !v.is_finite())
                || (g.kind >= 4 && (g.args != [0; 2] || g.floats.iter().any(|v| *v != 0.)
                    || g.ints[1..].iter().any(|v| *v != 0)
                    || (g.kind == 4 && !(0..=1).contains(&g.ints[0]))
                    || (g.kind == 4 && g.ints[0] == 0 && g.node != 0)
                    || (g.kind == 5 && (g.node != 0 || !(0..=3).contains(&g.ints[0])))))
                || (g.availability != 1 && (g.floats.iter().any(|v| *v != 0.)
                    || g.ints.iter().any(|v| *v != 0) || g.node != 0)) {
                return Err(RecordingError::InvalidObservation);
            }
        }
        let origin = self.origin.unwrap();
        let now = Instant::now();
        for (observed_update, captured) in queries.iter().map(|q| (q.update, q.captured))
            .chain(controllers.iter().filter(|c| !c.detached).flat_map(|c| [Some((c.update, c.captured)), c.mapped_captured.map(|time| (c.update, time))].into_iter().flatten()))
            .chain(geometry.iter().map(|g| (g.update, g.captured))) {
            if observed_update != update { return Err(RecordingError::UpdateOutOfOrder); }
            let age = now.checked_duration_since(captured)
                .ok_or(RecordingError::TimestampOutOfOrder)?;
            if age > FRESHNESS {
                return Err(RecordingError::StaleSample);
            }
            if captured < origin || micros(captured.duration_since(origin)) < self.last_elapsed {
                return Err(RecordingError::TimestampOutOfOrder);
            }
        }
        for c in controllers.iter().filter(|c| c.detached) {
            if !self.accepts_local_packet(c, now) { return Err(RecordingError::TimestampOutOfOrder); }
        }
        let extension = queries.len() * 78 + controllers.iter().map(|c|
            31 + usize::from(c.mapped_captured.is_some()) * 8 + usize::from(c.physical.is_some()) * 32 + usize::from(c.mapped.is_some()) * 32
        ).sum::<usize>() + 22 + geometry.len() * 118 + 18;
        let prefix = usize::from(self.extension_start.is_none()) * 4;
        if extension + prefix > self.payload_limit - self.bytes.len() {
            self.metrics.dropped_on_full = self.metrics.dropped_on_full.saturating_add(1);
            self.note_omissions(1);
            self.note_observation_omissions(queries.len() as u64, controllers.len() as u64, coverage);
            self.note_loss(LossObservation { reason: LossReason::BufferExhaustion,
                domain: 2 | 4 | if geometry.is_empty() { 0 } else { 8 },
                count: (queries.len() + controllers.len() + geometry.len()) as u64, generation: Some(generation),
                updates: Some((update, update)), captured: detail_range(queries, controllers, geometry), queries: queries.len() as u32,
                controllers: controllers.len() as u32, lower_bound: false });
            self.note_coverage_loss(generation, coverage);
            self.note_geometry_loss(generation, geometry_coverage);
            self.finish(FinishReason::Truncated)?;
            return Ok(AppendOutcome::Truncated);
        }
        let observed_elapsed = queries.iter().map(|q| q.captured).chain(controllers.iter().flat_map(|c| [Some(c.captured), c.mapped_captured].into_iter().flatten()))
            .chain(geometry.iter().map(|g| g.captured))
            .map(|captured| micros(captured.duration_since(origin))).max().unwrap_or(self.last_elapsed);
        self.observations_attached = true;
        let start = self.extension_start.unwrap_or(self.bytes.len());
        self.extension_start = Some(start);
        let out = &mut self.bytes;
        out[self.last_record + 32] |= 8;
        let old = u32::from_le_bytes(out[self.last_record..self.last_record + 4].try_into().unwrap());
        out[self.last_record..self.last_record + 4].copy_from_slice(&(old + extension as u32 + prefix as u32).to_le_bytes());
        if prefix != 0 { out.extend_from_slice(&0u32.to_le_bytes()); }
        let previous = u32::from_le_bytes(out[start..start + 4].try_into().unwrap());
        out[start..start + 4].copy_from_slice(&(previous + extension as u32).to_le_bytes());
        for q in queries {
            write_tlv(out, 1, 72);
            write_le!(out, q.object, q.update, micros(q.captured.duration_since(origin)), q.query);
            out.extend_from_slice(&[q.value_type, 1]);
            for arg in q.args { out.extend_from_slice(&arg.to_le_bytes()); }
            out.extend_from_slice(&q.value.to_le_bytes());
        }
        for c in controllers {
            let len = 25 + usize::from(c.mapped_captured.is_some()) * 8 + usize::from(c.physical.is_some()) * 32 + usize::from(c.mapped.is_some()) * 32;
            write_tlv(out, 2, len as u32);
            write_le!(out, c.index, c.object, c.update, micros(c.captured.duration_since(origin)));
            out.push(u8::from(c.physical.is_some()) | (u8::from(c.mapped.is_some()) << 1)
                | (u8::from(c.current) << 2) | (u8::from(c.mapped.is_some()) << 3)
                | (u8::from(c.detached) << 4) | (u8::from(c.mapped_captured.is_some()) << 5));
            if let Some(time) = c.mapped_captured { out.extend_from_slice(&micros(time.duration_since(origin)).to_le_bytes()); }
            for state in [c.physical, c.mapped].into_iter().flatten() { write_controller(out, state); }
        }
        write_tlv(out, 3, 16);
        for value in [coverage.scope, coverage.query_dropped, coverage.controller_dropped, coverage.unavailable_queries] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for g in geometry {
            write_tlv(out, 5, 112);
            write_le!(out, g.object, g.update, micros(g.captured.duration_since(origin)));
            out.extend_from_slice(&[g.kind, g.availability, 1, 0]);
            for arg in g.args { out.extend_from_slice(&arg.to_le_bytes()); }
            out.extend_from_slice(&g.node.to_le_bytes());
            for value in g.floats { out.extend_from_slice(&value.to_le_bytes()); }
            for value in g.ints { out.extend_from_slice(&value.to_le_bytes()); }
            out.extend_from_slice(&0u32.to_le_bytes());
        }
        write_tlv(out, 6, 12);
        for value in [geometry_coverage.dropped, geometry_coverage.deduplicated, geometry_coverage.unavailable] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        if !controllers.is_empty() { self.flags |= 1; }
        self.last_elapsed = self.last_elapsed.max(observed_elapsed);
        self.note_observation_omissions(0, 0, coverage);
        self.note_coverage_loss(generation, coverage);
        Ok(AppendOutcome::Recorded)
    }

    pub(crate) fn note_coverage_loss(&mut self, generation: u64, coverage: Coverage) {
        if coverage.query_dropped != 0 || coverage.controller_dropped != 0 {
            self.note_loss(LossObservation { reason: LossReason::QueueOverflow,
                domain: u8::from(coverage.query_dropped != 0) * 2 | u8::from(coverage.controller_dropped != 0) * 4,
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
        if coverage.dropped != 0 {
            self.note_loss(LossObservation { reason: LossReason::QueueOverflow, domain: 8,
                count: u64::from(coverage.dropped), generation: Some(generation), updates: None,
                captured: None, queries: 0, controllers: 0, lower_bound: false });
        }
        let unavailable = u64::from(coverage.unavailable);
        if unavailable != 0 {
            self.note_loss(LossObservation { reason: LossReason::Invalid, domain: 8,
                count: unavailable, generation: Some(generation), updates: None, captured: None,
                queries: 0, controllers: 0, lower_bound: false });
        }
    }

    /// Loss summaries never allocate or reserve. Header bitmaps survive exhaustion;
    /// bit 6 means that detailed loss TLVs could not all be retained.
    pub(crate) fn note_loss(&mut self, loss: LossObservation) {
        if self.origin.is_none() || loss.generation.is_some_and(|g| g != self.generation) { return; }
        self.loss_reasons |= 1 << (loss.reason as u8 - 1);
        self.loss_domains |= loss.domain;
        if loss.lower_bound || loss.generation.is_none() { self.flags |= 64; }
        let elapsed = loss.captured.and_then(|(first, last)| {
            let origin = self.origin?;
            if last < first { return None; }
            Some((micros(first.checked_duration_since(origin)?), micros(last.checked_duration_since(origin)?)))
        });
        let updates = loss.updates.filter(|(first, last)| first <= last);
        let extra = 70 + usize::from(self.extension_start.is_none()) * 4;
        if self.loss_count >= 64 || loss.reason == LossReason::BufferExhaustion || !self.active || self.metrics.records == 0 || extra > self.payload_limit - self.bytes.len() {
            self.flags |= 64;
            self.finalize_header();
            return;
        }
        let extension = match self.extension_start {
            Some(start) => start,
            None => {
                let start = self.bytes.len();
                self.bytes.extend_from_slice(&0u32.to_le_bytes());
                self.bytes[self.last_record + 32] |= 8;
                self.extension_start = Some(start);
                start
            }
        };
        self.loss_count += 1;
        write_tlv(&mut self.bytes, 4, 64);
        self.bytes.extend_from_slice(&[loss.reason as u8, loss.domain]);
        let known = u16::from(loss.generation.is_some()) | (u16::from(updates.is_some()) << 1)
            | (u16::from(elapsed.is_some()) << 2) | (u16::from(loss.lower_bound) << 3);
        write_le!(self.bytes, known, 0u32);
        for value in [loss.count, loss.generation.unwrap_or(0), updates.map_or(0, |v| v.0),
            updates.map_or(0, |v| v.1), elapsed.map_or(0, |v| v.0), elapsed.map_or(0, |v| v.1)] {
            self.bytes.extend_from_slice(&value.to_le_bytes());
        }
        write_le!(self.bytes, loss.queries, loss.controllers);
        let total = self.bytes.len() - self.last_record;
        self.bytes[self.last_record..self.last_record + 4].copy_from_slice(&(total as u32).to_le_bytes());
        let length = self.bytes.len() - extension - 4;
        self.bytes[extension..extension + 4].copy_from_slice(&(length as u32).to_le_bytes());
        self.finalize_header();
    }

    pub(crate) fn sample_loss(&mut self, sample: &MatchSample, reason: LossReason, count: u64,
        updates: Option<(u64, u64)>, timed: bool, queries: u32, controllers: u32) {
        self.note_loss(LossObservation { reason, domain: if queries != 0 || controllers != 0 {
            u8::from(queries != 0) * 2 | u8::from(controllers != 0) * 4
        } else { 1 }, count, generation: Some(sample.generation), updates,
            captured: timed.then_some((sample.captured, sample.captured)), queries, controllers, lower_bound: false });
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
        if self.reason.is_some() {
            if self.reason == Some(FinishReason::Interrupted) && reason == FinishReason::Ended {
                self.reason = Some(reason);
                self.finalize_header();
            }
            return Ok(());
        }
        if !self.active {
            return Err(RecordingError::Inactive);
        }
        self.reason = Some(reason);
        self.active = false;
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
    pub fn payload_limit(&self) -> usize {
        self.payload_limit
    }
    pub fn is_active(&self) -> bool {
        self.active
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
        for (offset, value) in [
            (16, self.payload_limit as u64),
            (24, self.max_records),
            (32, self.generation),
            (40, self.metrics.records),
            (48, length),
            (56, self.metrics.omitted_callbacks),
            (64, self.metrics.gaps),
            (72, self.metrics.gap_microseconds),
            (80, self.first_update),
            (88, self.last_update),
            (96, self.last_elapsed),
            (104, self.metrics.dropped_on_full),
            (112, self.metrics.missing_fighters),
        ] {
            header[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
        }
    }
}

fn micros(duration: Duration) -> u64 {
    duration.as_micros().min(u64::MAX as u128) as u64
}
fn slot_mask<T, const N: usize>(slots: &[Option<T>; N]) -> u16 {
    slots
        .iter()
        .enumerate()
        .fold(0, |mask, (i, slot)| mask | (u16::from(slot.is_some()) << i))
}
fn bool_mask<const N: usize>(values: &[bool; N]) -> u16 {
    values
        .iter()
        .enumerate()
        .fold(0, |mask, (i, value)| mask | (u16::from(*value) << i))
}
fn fighter_options(f: &FighterSample) -> u16 {
    u16::from(f.hitstop.is_some())
        | (u16::from(f.reaction.is_some()) << 1)
        | (u16::from(f.shield_stun.is_some()) << 2)
        | (u16::from(f.additional.shield.is_some()) << 3)
        | (u16::from(f.additional.jumps.is_some()) << 4)
        | (u16::from(f.additional.hit_status.is_some()) << 5)
        | (u16::from(f.stocks.is_some()) << 6)
        | (u16::from(f.additional.battle.is_some()) << 7)
        | (u16::from(f.additional.surfaces.iter().any(Option::is_some)) << 8)
}
fn fighter_len(f: &FighterSample) -> usize {
    FIGHTER_BASE_LEN
        + usize::from(f.hitstop.is_some()) * 8
        + usize::from(f.reaction.is_some()) * 4
        + usize::from(f.shield_stun.is_some()) * 4
        + usize::from(f.additional.shield.is_some()) * 8
        + usize::from(f.additional.jumps.is_some()) * 8
        + usize::from(f.additional.hit_status.is_some()) * 4
        + usize::from(f.stocks.is_some()) * 8
        + f.additional.battle.map_or(0, |battle| {
            24 + battle.capture_targets.iter().flatten().count() * 4
        })
        + if f.additional.surfaces.iter().any(Option::is_some) {
            1 + f.additional.surfaces.iter().flatten().count() * 24
        } else {
            0
        }
}
fn write_fighter(out: &mut Vec<u8>, f: &FighterSample) {
    write_le!(out, f.id, f.kind, f.team);
    for value in [f.status, f.previous_status, f.situation] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&f.motion.to_le_bytes());
    for value in [
        f.frame,
        f.rate,
        f.position[0],
        f.position[1],
        f.facing,
        f.velocity[0],
        f.velocity[1],
        f.damage,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.push(bool_mask(&[
        f.stopped,
        f.damage_stop,
        f.capture,
        f.capture_links[0],
        f.capture_links[1],
    ]) as u8);
    out.push(bool_mask(&f.additional.ground_contact) as u8);
    write_le!(out, bool_mask(&f.additional.transitions), fighter_options(f));
    write_optional(out, f.hitstop.map(u64::to_le_bytes));
    write_optional(out, f.reaction.map(f32::to_le_bytes));
    write_optional(out, f.shield_stun.map(i32::to_le_bytes));
    if let Some(value) = f.additional.shield {
        write_le!(out, value.current, value.maximum);
    }
    if let Some(value) = f.additional.jumps {
        write_le!(out, value.used, value.maximum);
    }
    write_optional(out, f.additional.hit_status.map(i32::to_le_bytes));
    write_optional(out, f.stocks.map(u64::to_le_bytes));
    if let Some(battle) = f.additional.battle {
        out.extend_from_slice(&battle.entry_id.to_le_bytes());
        for value in [battle.position_z, battle.scale, battle.motion_end] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(bool_mask(&[
            battle.cancel_enabled,
            battle.passable_ground,
            battle.infliction_hit,
        ]) as u8);
        out.extend_from_slice(&battle.active_attacks.to_le_bytes());
        out.push(slot_mask(&battle.capture_targets) as u8);
        for target in battle.capture_targets.into_iter().flatten() {
            out.extend_from_slice(&target.to_le_bytes());
        }
        out.extend_from_slice(&battle.dead_area.to_le_bytes());
    }
    if f.additional.surfaces.iter().any(Option::is_some) {
        out.push(slot_mask(&f.additional.surfaces) as u8);
        for surface in f.additional.surfaces.iter().flatten() {
            for value in surface.position.into_iter().chain(surface.normal) {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(&surface.material.to_le_bytes());
        }
    }
}
fn input_len(input: &InputMetadata) -> usize {
    5 + usize::from(input.physical.is_some()) * 32 + usize::from(input.mapped.is_some()) * 32
}
fn write_input(out: &mut Vec<u8>, input: &InputMetadata) {
    out.extend_from_slice(&input.controller_id.to_le_bytes());
    out.push(u8::from(input.physical.is_some()) | (u8::from(input.mapped.is_some()) << 1));
    for state in [input.physical, input.mapped].into_iter().flatten() {
        write_controller(out, state);
    }
}

fn write_optional<const N: usize>(out: &mut Vec<u8>, bytes: Option<[u8; N]>) {
    if let Some(bytes) = bytes {
        out.extend_from_slice(&bytes);
    }
}

fn write_tlv(out: &mut Vec<u8>, kind: u16, length: u32) {
    write_le!(out, kind, length);
}
fn write_controller(out: &mut Vec<u8>, state: ControllerState) {
    out.extend_from_slice(&state.buttons.to_le_bytes());
    for value in state.sticks.into_iter().chain(state.triggers) {
        out.extend_from_slice(&value.to_le_bytes());
    }
}
