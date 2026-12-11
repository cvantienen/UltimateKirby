//! Portable, bounded callback recordings. Version 3 uses little-endian primitives,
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
//! Records remain callback observations, not guaranteed simulation-frame snapshots.
use super::sampling::{FighterSample, MatchSample, ObjectSample, FRESHNESS};
use std::collections::TryReserveError;
use std::time::{Duration, Instant};

pub const DEFAULT_PAYLOAD_LIMIT: usize = 18 * 1024 * 1024;
pub const DEFAULT_MAX_RECORDS: u64 = 100_000;
pub const MAGIC: [u8; 8] = *b"KBRYREC\0";
pub const VERSION: u16 = 3;
pub const HEADER_LEN: usize = 128;
const RECORD_BASE_LEN: usize = 37;
const FIGHTER_BASE_LEN: usize = 74;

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
            Self::Allocation(error) => write!(formatter, "Cannot reserve battle recording buffer: {error}"),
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecordingMetrics {
    pub records: u64,
    pub omitted_callbacks: u64,
    pub gaps: u64,
    pub gap_microseconds: u64,
    pub dropped_on_full: u64,
    pub missing_fighters: u64,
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
    first_update: u64,
    last_update: u64,
    flags: u8,
    reason: Option<FinishReason>,
    active: bool,
    metrics: RecordingMetrics,
    result: Option<MatchResult>,
}

impl RecordingBuffer {
    pub fn new(payload_limit: usize, max_records: u64) -> Result<Self, RecordingError> {
        if payload_limit < HEADER_LEN || payload_limit > u32::MAX as usize || max_records == 0 {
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
            first_update: 0,
            last_update: 0,
            flags: 0,
            reason: None,
            active: false,
            metrics: RecordingMetrics::default(),
            result: None,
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
        self.first_update = 0;
        self.last_update = 0;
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

    pub fn append_with_objects(&mut self, sample: &MatchSample, objects: &[ObjectSample]) -> Result<AppendOutcome, RecordingError> {
        self.append_packet(sample, None, objects)
    }

    pub fn append_with_input(
        &mut self,
        sample: &MatchSample,
        input: Option<&InputMetadata>,
    ) -> Result<AppendOutcome, RecordingError> {
        self.append_packet(sample, input, &[])
    }

    fn append_packet(&mut self, sample: &MatchSample, input: Option<&InputMetadata>, objects: &[ObjectSample]) -> Result<AppendOutcome, RecordingError> {
        if !self.active {
            return Err(RecordingError::Inactive);
        }
        if sample.generation != self.generation {
            return Err(RecordingError::GenerationChanged);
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
            + if objects.is_empty() { 0 } else { 4 + objects.len() * 42 };
        if self.metrics.records >= self.max_records
            || length > self.payload_limit - self.bytes.len()
        {
            self.metrics.dropped_on_full = self.metrics.dropped_on_full.saturating_add(1);
            self.metrics.omitted_callbacks = self.metrics.omitted_callbacks.saturating_add(1);
            self.finish(FinishReason::Truncated)?;
            return Ok(AppendOutcome::Truncated);
        }
        let before = self.bytes.len();
        let roster_mask = slot_mask(&sample.roster_ids);
        let fighter_mask = slot_mask(&sample.fighters);
        let out = &mut self.bytes;
        out.extend_from_slice(&(length as u32).to_le_bytes());
        out.extend_from_slice(&sample.generation.to_le_bytes());
        out.extend_from_slice(&sample.update.to_le_bytes());
        out.extend_from_slice(&elapsed.to_le_bytes());
        out.extend_from_slice(&sample.local.to_le_bytes());
        out.push(u8::from(sample.stage_id.is_some()) | (u8::from(input.is_some()) << 1)
            | (u8::from(!objects.is_empty()) << 2));
        out.extend_from_slice(&roster_mask.to_le_bytes());
        out.extend_from_slice(&fighter_mask.to_le_bytes());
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
                out.extend_from_slice(&object.id.to_le_bytes());
                out.extend_from_slice(&object.kind.to_le_bytes());
                out.extend_from_slice(&object.owner.to_le_bytes());
                out.extend_from_slice(&object.status.to_le_bytes());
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
        self.last_elapsed = elapsed;
        Ok(AppendOutcome::Recorded)
    }

    /// Account for callback loss without inventing a timed sampling gap.
    pub fn note_omissions(&mut self, omitted: u64) {
        self.metrics.omitted_callbacks = self.metrics.omitted_callbacks.saturating_add(omitted);
        if omitted != 0 { self.flags |= 2; }
        if self.reason.is_some() { self.finalize_header(); }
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
        if self.origin.is_none() || self.bytes.len() < HEADER_LEN { return; }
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
        header[120] = self.result.map_or(0, |result| result.winners);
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
fn slot_mask<T>(slots: &[Option<T>; 16]) -> u16 {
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
        } else { 0 }
}
fn write_fighter(out: &mut Vec<u8>, f: &FighterSample) {
    out.extend_from_slice(&f.id.to_le_bytes());
    out.extend_from_slice(&f.kind.to_le_bytes());
    out.extend_from_slice(&f.team.to_le_bytes());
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
    out.extend_from_slice(&bool_mask(&f.additional.transitions).to_le_bytes());
    out.extend_from_slice(&fighter_options(f).to_le_bytes());
    if let Some(value) = f.hitstop {
        out.extend_from_slice(&value.to_le_bytes());
    }
    if let Some(value) = f.reaction {
        out.extend_from_slice(&value.to_le_bytes());
    }
    if let Some(value) = f.shield_stun {
        out.extend_from_slice(&value.to_le_bytes());
    }
    if let Some(value) = f.additional.shield {
        out.extend_from_slice(&value.current.to_le_bytes());
        out.extend_from_slice(&value.maximum.to_le_bytes());
    }
    if let Some(value) = f.additional.jumps {
        out.extend_from_slice(&value.used.to_le_bytes());
        out.extend_from_slice(&value.maximum.to_le_bytes());
    }
    if let Some(value) = f.additional.hit_status {
        out.extend_from_slice(&value.to_le_bytes());
    }
    if let Some(value) = f.stocks {
        out.extend_from_slice(&value.to_le_bytes());
    }
    if let Some(battle) = f.additional.battle {
        out.extend_from_slice(&battle.entry_id.to_le_bytes());
        for value in [battle.position_z, battle.scale, battle.motion_end] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(bool_mask(&[battle.cancel_enabled, battle.passable_ground, battle.infliction_hit]) as u8);
        out.extend_from_slice(&battle.active_attacks.to_le_bytes());
        out.push(u8::from(battle.capture_targets[0].is_some()) | (u8::from(battle.capture_targets[1].is_some()) << 1));
        for target in battle.capture_targets.into_iter().flatten() {
            out.extend_from_slice(&target.to_le_bytes());
        }
        out.extend_from_slice(&battle.dead_area.to_le_bytes());
    }
    if f.additional.surfaces.iter().any(Option::is_some) {
        out.push(f.additional.surfaces.iter().enumerate().fold(0u8, |mask, (i, value)| mask | (u8::from(value.is_some()) << i)));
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
        out.extend_from_slice(&state.buttons.to_le_bytes());
        for value in state.sticks.into_iter().chain(state.triggers) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}
