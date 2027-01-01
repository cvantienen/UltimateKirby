//! Independent KBRYREC v9 frames. All timestamps are microseconds relative to
//! the earliest observation in this payload, including detached mapper polls.
//! The 256-byte header retains the original summaries at offsets 0..128 and
//! stores 16 u64 recorder-quality fields at 128..256: availability (0/1), skipped
//! ticks, stale, duplicate, out-of-order, incomplete fighters, unresolved entries,
//! missing roster, missing stage, fighter callbacks, longest interval, full query/
//! controller/unavailable omission counts, detail stride, optional exit counter. No
//! companion file is needed. Records have a 41-byte prefix:
//! length u32, generation/update/elapsed u64, local u32, options u8, slot masks
//! u16, tick u32. Option bit 4 marks an observed global counter (not simulation
//! frame identity). Only validated counters are published.
use super::sampling::{FighterSample, MatchSample, ObjectSample};
use std::time::{Duration, Instant};

const FRAME_LIMIT: usize = 524_288;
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
    Continued = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchResult {
    /// Native top-ranked fighter entry IDs, including ties; not object IDs.
    pub winners: u8,
}

#[derive(Debug)]
pub enum RecordingError {
    InvalidLimit,
    InvalidObservation,
    StaleSample,
}

/// Copied controller values only; callers define button bits and axis semantics.
/// Axes and trigger values are preserved without normalization.
#[derive(Clone, Copy, Debug, Default)]
pub struct ControllerState {
    pub buttons: u64,
    pub sticks: [f32; 4],
    pub triggers: [f32; 2],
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

pub(crate) use game_reader_api::recording_schema::{self as wire, Query, query_value_type};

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
    fence: Option<(u64, u64)>,
    polls: Vec<ControllerObservation>,
    dropped: u32,
}

impl LocalPackets {
    pub(crate) const fn new() -> Self { Self { fence: None, polls: Vec::new(), dropped: 0 } }

    pub(crate) fn push(&mut self, packet: LocalPacket) {
        if self.fence.is_some_and(|old| old != packet.fence) { self.discard(); }
        self.fence = Some(packet.fence);
        if packet.observation.index as usize >= CONTROLLER_LIMIT || self.polls.len() == CONTROLLER_LIMIT {
            self.drop_one();
        } else {
            self.polls.push(packet.observation);
        }
    }

    pub(crate) fn drop_one(&mut self) { self.dropped = self.dropped.saturating_add(1); }

    pub(crate) fn discard(&mut self) {
        self.fence = None;
        self.polls.clear();
        self.dropped = 0;
    }

    pub(crate) fn drain<R>(&mut self, fence: Option<(u64, u64)>, now: Instant,
        consume: impl FnOnce(&[ControllerObservation], u32) -> R) -> R {
        let count = self.polls.len();
        self.polls.retain(|poll| self.fence == fence && now.checked_duration_since(poll.captured)
            .is_some_and(|age| age <= OBSERVATION_TIMEOUT));
        let dropped = self.dropped.saturating_add((count - self.polls.len()) as u32);
        let result = consume(&self.polls, dropped);
        self.discard();
        result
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
    fn observations(&self) -> impl Iterator<Item = (u64, Instant, bool)> + '_ {
        self.queries.iter().map(|q| (q.update, q.captured, false))
            .chain(self.controllers.iter().flat_map(|c| {
                std::iter::once(c.captured).chain(c.mapped_captured)
                    .map(move |time| (c.update, time, c.detached))
            }))
            .chain(self.geometry.iter().map(|g| (g.update, g.captured, false)))
    }
}

#[path = "recording_encoding.rs"]
mod encoding;
use encoding::*;

#[cfg(test)]
pub(crate) fn encode(
    out: &mut Vec<u8>, sample: &MatchSample, tick: u32, from_mapper: bool,
    objects: &[ObjectSample], batch: Details<'_>,
) -> Result<(), RecordingError> {
    let stamp = FrameStamp { tick, from_mapper, completed: Instant::now() };
    encode_at(out, sample, stamp, objects, batch, &[])
}

/// The source tick and its last callback time travel together through the worker queue.
#[derive(Clone, Copy)]
pub(crate) struct FrameStamp {
    pub tick: u32,
    pub from_mapper: bool,
    pub completed: Instant,
}

/// Validate against the callback time, never the worker's dequeue time.
pub(crate) fn encode_at(
    out: &mut Vec<u8>, sample: &MatchSample, stamp: FrameStamp,
    objects: &[ObjectSample], mut batch: Details<'_>, extra: &[u8],
) -> Result<(), RecordingError> {
    let FrameStamp { tick, from_mapper, completed: now } = stamp;
    if !sample.stamp().fresh_at(now) {
        return Err(RecordingError::StaleSample);
    }
    if sample.generation == 0 || sample.update == 0 || objects.len() > FRAME_LIMIT / OBJECT_LEN
        || sample.fighters.iter().zip(&sample.roster_ids)
            .any(|(fighter, id)| fighter.as_ref().is_some_and(|f| Some(f.id) != *id))
        || objects.iter().enumerate().any(|(index, object)| {
            !matches!(object.id >> 28, 1 | 4)
                || objects[..index].iter().any(|previous| previous.id == object.id)
                || object.position.iter().chain(object.velocity.iter()).any(|v| !v.is_finite())
        }) {
        return Err(RecordingError::InvalidObservation);
    }
    validate_details(batch)?;
    let mut options = [0; super::sampling::CAPACITY];
    let mut base = RECORD_BASE_LEN + usize::from(sample.stage_id.is_some()) * 4
        + sample.roster_ids.iter().flatten().count() * 4
        + if objects.is_empty() { 0 } else { 4 + objects.len() * OBJECT_LEN };
    for (fighter, mask) in sample.fighters.iter().flatten().zip(&mut options) {
        let (bits, bytes) = fighter_layout(fighter);
        *mask = bits;
        base += bytes;
    }
    let fixed = HEADER_LEN + base + 4 + COVERAGE_LEN + extra.len()
        + batch.controllers.iter().map(controller_len).sum::<usize>()
        + batch.queries.iter().map(|q| wire::COMPACT_QUERY.encoded_len()
            + std::mem::size_of_val(query_args(q))).sum::<usize>();
    let available = FRAME_LIMIT.checked_sub(fixed).ok_or(RecordingError::InvalidLimit)?;
    let retained = batch.geometry.len().min(available / wire::GEOMETRY.encoded_len());
    batch.geometry_coverage.dropped = batch.geometry_coverage.dropped
        .saturating_add((batch.geometry.len() - retained) as u32);
    batch.geometry = &batch.geometry[..retained];
    let length = fixed + retained * wire::GEOMETRY.encoded_len();
    let mut origin = sample.captured;
    let mut latest = origin;
    for (update, time, detached) in batch.observations() {
        if time > now || (detached && now.duration_since(time) > OBSERVATION_TIMEOUT)
            || (!detached && (update != sample.update || time < sample.captured)) {
            return Err(RecordingError::InvalidObservation);
        }
        origin = origin.min(time);
        latest = latest.max(time);
    }
    let roster_mask = slot_mask(&sample.roster_ids);
    let fighter_mask = slot_mask(&sample.fighters);
    let missing = u64::from((roster_mask & !fighter_mask).count_ones());
    let incomplete = sample.fighters.iter().flatten().filter(|f| {
        let extra = &f.additional;
        !super::sampling::is_lifecycle_status(f.status) && (!f.has_recording_pose() || f.stocks.is_none()
            || extra.battle.is_none() || extra.jumps.is_none() || extra.shield.is_none() || extra.hit_status.is_none())
    }).count() as u64;
    let coverage = batch.coverage;
    let omissions = [coverage.query_dropped, coverage.controller_dropped, coverage.unavailable_queries];
    out.clear();
    out.try_reserve_exact(FRAME_LIMIT).map_err(|_| RecordingError::InvalidLimit)?;
    out.resize(HEADER_LEN, 0);
    out[..8].copy_from_slice(&MAGIC);
    out[8..10].copy_from_slice(&VERSION.to_le_bytes());
    out[10..12].copy_from_slice(&(HEADER_LEN as u16).to_le_bytes());
    out[12] = 1;
    out[13] = u8::from(!batch.controllers.is_empty()) | (u8::from(missing != 0) << 2);
    out[14] = FinishReason::Continued as u8;
    write_counters(&mut out[16..120], [FRAME_LIMIT as u64, 1, sample.generation, 1, length as u64,
        0, 0, 0, sample.update, sample.update, micros(latest.duration_since(origin)), 0, missing]);
    for (i, value) in omissions.into_iter().enumerate() {
        if value > u16::MAX as u32 { out[13] |= 32; }
        let offset = 122 + 2 * i;
        out[offset..offset+2].copy_from_slice(&(value.min(u16::MAX as u32) as u16).to_le_bytes());
    }
    write_counters(&mut out[128..HEADER_LEN], [1, 0, 0, 0, 0, incomplete,
        sample.context.unresolved_entries, u64::from(roster_mask == 0), u64::from(sample.stage_id.is_none()),
        u64::from(!from_mapper), 0, omissions[0].into(), omissions[1].into(), omissions[2].into(), 1, 0]);
    let flags = bit_mask([sample.stage_id.is_some(), false, !objects.is_empty(), true, true]) as u8;
    write_le!(out, ((length - HEADER_LEN) as u32), sample.generation, sample.update,
        micros(sample.captured.duration_since(origin)), sample.local, flags, roster_mask, fighter_mask, tick);
    write_optional(out, sample.stage_id.map(i32::to_le_bytes));
    for id in sample.roster_ids.iter().flatten() { write_le!(out, id); }
    for (fighter, mask) in sample.fighters.iter().flatten().zip(options) {
        write_fighter(out, fighter, mask);
    }
    if !objects.is_empty() {
        write_le!(out, (objects.len() as u32));
        for object in objects {
            write_le!(out, object.id, object.kind, object.owner, object.status);
            for value in object.position.into_iter().chain(object.velocity) { write_le!(out, value); }
            write_le!(out, object.active_attacks);
        }
    }
    write_le!(out, ((length - HEADER_LEN - base - 4) as u32));
    write_details(out, origin, batch);
    out.extend_from_slice(extra);
    debug_assert_eq!(out.len(), length);
    Ok(())
}
