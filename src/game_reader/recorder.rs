//! Bounded callback recording; the writer receives copied bytes, never game pointers.
#[path = "frame_clock.rs"]
pub(crate) mod frame_clock;
use super::{recording::{EndReason, Recording, LossObservation, LossReason, RecordingError}, sampling::MatchSample};
use std::{
    fs::{self, OpenOptions}, io::{Read, Write},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LOG_DIRECTORY: &str = "sd:/ultimate/kirby_assist/battle_logs";
const OBSERVATION_TIMEOUT: Duration = Duration::from_millis(250);
const SAVE_GRACE: Duration = Duration::from_millis(500);
static SERVICE: OnceLock<Service> = OnceLock::new();
// Unknown/silent observations never clear activity; only phase() authorizes saving.
const ACTIVE: u64 = 1 << 8;
const IDLE: u64 = 1 << 9;
const ENDED: u64 = 1 << 10;
const INTERRUPTED: u64 = 1 << 11;
const WAS_ACTIVE: u64 = 1 << 12;
const WINNERS: u64 = 0xff;
static STARTUP_FAILURE: AtomicU64 = AtomicU64::new(0);
static CONTENDED_SAMPLES: AtomicU64 = AtomicU64::new(0);
static LOCAL_PACKETS: Mutex<super::local_packets::Packets> = Mutex::new(super::local_packets::Packets::new());
static PACKET_CONTENTION: AtomicU64 = AtomicU64::new(0);
static PACKET_RESET: AtomicBool = AtomicBool::new(false);

fn reset_packets(packets: &mut super::local_packets::Packets) {
    if PACKET_RESET.swap(false, Ordering::AcqRel) {
        packets.discard();
        PACKET_CONTENTION.swap(0, Ordering::Relaxed);
    }
}

pub(crate) fn local_packet_dropped() { PACKET_CONTENTION.fetch_add(1, Ordering::Relaxed); }

pub(crate) fn local_packet(packet: super::local_packets::Packet) {
    if let Ok(mut packets) = LOCAL_PACKETS.try_lock() {
        reset_packets(&mut packets);
        packets.push(packet);
    }
    else { PACKET_CONTENTION.fetch_add(1, Ordering::Relaxed); }
}

fn loss_reason(error: &RecordingError, truncated: bool) -> LossReason {
    match error {
        RecordingError::StaleSample => LossReason::Stale,
        RecordingError::Inactive if truncated => LossReason::BufferExhaustion,
        _ => LossReason::Invalid,
    }
}

/// Quality of the retained match, including while the writer owns its bytes.
/// Update IDs count sampler observations. They are not simulation frame IDs.
#[derive(Clone, Copy, Default, Debug)]
pub struct MatchQuality {
    pub part: u64,
    pub continues: bool,
    pub last_tick: Option<u32>,
    pub skipped_ticks: u64,
    pub stage: Option<i32>,
    pub duration: Duration,
    pub used_bytes: usize,
    pub capacity: usize,
    pub generation: u64,
    pub metrics: super::recording::RecordingMetrics,
    pub end_reason: Option<EndReason>,
    pub stale: u64,
    pub duplicate_updates: u64,
    pub out_of_order: u64,
    pub incomplete_fighters: u64,
    pub unresolved_roster_entries: u64,
    pub missing_roster_observations: u64,
    pub missing_stage_observations: u64,
    pub fighter_callback_observations: u64,
    pub longest_interval_us: u64,
}

pub(super) struct State {
    quality: Option<MatchQuality>,
    last_capture: Option<Instant>,
    buffer: Option<Recording>,
    spare: Option<Recording>,
    queued: Option<(Recording, MatchQuality)>,
    writing_quality: Option<MatchQuality>,
    streaming: bool,
    last_observed_update: Option<u64>,
    pending: bool,
    generation: Option<u64>,
    skipped_generation: Option<u64>,
    writing: bool,
    last_sample: Option<Instant>,
    inactive_since: Instant,
    phase_active: bool,
    last_filename: Option<Arc<str>>,
    saved: u64,
    failed: u64,
    skipped: u64,
    retry_after: Option<Instant>,
    last_error: Option<std::io::ErrorKind>,
    last_os_error: Option<i32>,
    samples: u64,
    capture_error: Option<&'static str>,
    counted_contention: [Option<u64>; 8],
}
impl State {
    pub(super) fn new(buffer: Recording, now: Instant) -> Self {
        Self {
            quality: None, last_capture: None,
            spare: None, queued: None, writing_quality: None, streaming: false,
            buffer: Some(buffer), last_observed_update: None,
            pending: false, generation: None, skipped_generation: None, writing: false,
            last_sample: None, inactive_since: now, phase_active: true,
            last_filename: None, saved: 0, failed: 0, skipped: 0, retry_after: None,
            last_error: None, last_os_error: None, samples: 0, capture_error: None,
            counted_contention: [None; 8],
        }
    }

    // Swap ownership only between observations, never between a sample and its details.
    fn rotate(&mut self, generation: u64) {
        let continuing = self.generation == Some(generation);
        if self.spare.is_none() { return; }
        if !self.pending && !(continuing && self.buffer.as_ref().is_some_and(Recording::needs_rotation)) {
            return;
        }
        let Some(mut quality) = self.match_quality() else { return; };
        let Some(current) = self.buffer.as_mut() else { return; };
        let mut next = self.spare.take().unwrap();
        if continuing {
            // Keep existing binary end codes readable by older tools.
            let _ = current.finish(EndReason::Interrupted);
            quality.continues = true;
            quality.end_reason = current.finish_reason();
            next.continue_from(current);
            self.quality = Some(MatchQuality { generation, stage: quality.stage,
                part: quality.part + 1, last_tick: quality.last_tick,
                ..Default::default() });
        }
        self.pending = false;
        std::mem::swap(current, &mut next);
        self.queued = Some((next, quality));
    }

    #[cfg(test)]
    pub(super) fn observe(&mut self, sample: MatchSample, now: Instant) {
        self.observe_objects(sample, now, &[], 0, true);
    }

    pub(super) fn observe_objects(&mut self, sample: MatchSample, now: Instant, objects: &[super::sampling::ObjectSample], unresolved_entries: u64, from_mapper: bool) {
        if self.generation.is_some_and(|generation| generation != sample.generation) {
            self.end(now, EndReason::Interrupted);
        }
        self.rotate(sample.generation);
        if self.generation != Some(sample.generation)
            && self.skipped_generation != Some(sample.generation)
        {
            self.samples = 0;
            self.capture_error = None;
        }
        self.samples = self.samples.saturating_add(1);
        if let Some(previous) = self.last_sample {
            let gap = now.saturating_duration_since(previous);
            if gap >= OBSERVATION_TIMEOUT {
                if let Some(buffer) = self.buffer.as_mut() {
                    if buffer.is_active() { let _ = buffer.note_gap(gap, 0); }
                }
            }
        }
        self.last_sample = Some(now);
        if self.pending || self.buffer.is_none() || (!self.streaming && self.skipped_generation == Some(sample.generation)) {
            self.skipped_generation = Some(sample.generation);
            self.skipped = self.skipped.saturating_add(1);
            return;
        }
        let Some(buffer) = self.buffer.as_mut() else { return; };
        if self.generation.is_none() {
            self.skipped_generation = None;
            if buffer.begin(&sample).is_err() {
                self.skipped = self.skipped.saturating_add(1);
                return;
            }
            self.quality = Some(MatchQuality { generation: sample.generation, part: 1, ..Default::default() });
            self.last_capture = None;
            self.generation = Some(sample.generation);
            self.last_observed_update = None;
            self.counted_contention = [None; 8];
        }
        let previous_update = self.last_observed_update;
        if let Some(previous) = previous_update {
            if sample.update > previous.saturating_add(1) {
                let overlap = self.counted_contention.iter().flatten()
                    .filter(|&&update| update > previous && update < sample.update).count() as u64;
                buffer.note_omissions((sample.update - previous - 1).saturating_sub(overlap));
            }
        }
        if self.last_observed_update.map_or(true, |previous| sample.update > previous) {
            self.last_observed_update = Some(sample.update);
        }
        for update in &mut self.counted_contention {
            if update.is_some_and(|update| update <= sample.update) { *update = None; }
        }
        match buffer.append_with_objects(&sample, objects) {
            Ok(super::recording::AppendOutcome::Truncated) => {
                self.capture_error = Some("recording full");
                self.skipped = self.skipped.saturating_add(1);
            }
            Ok(super::recording::AppendOutcome::Recorded) => {
                if previous_update.is_none() && sample.local == super::recording::NO_LOCAL_FIGHTER && sample.update > 1 {
                    let missed = sample.update - 1;
                    buffer.note_omissions(missed);
                    buffer.sample_loss(&sample, LossReason::UpdateDiscontinuity, missed, Some((1, missed)), false, 0, 0);
                }
                if let Some(q) = self.quality.as_mut() {
                    q.stage = sample.stage_id.or(q.stage);
                    if !from_mapper {
                        q.fighter_callback_observations = q.fighter_callback_observations.saturating_add(1);
                    }
                    q.unresolved_roster_entries = q.unresolved_roster_entries.saturating_add(unresolved_entries);
                    if sample.roster_ids.iter().all(Option::is_none) {
                        q.missing_roster_observations = q.missing_roster_observations.saturating_add(1);
                    }
                    if sample.stage_id.is_none() {
                        q.missing_stage_observations = q.missing_stage_observations.saturating_add(1);
                    }
                    if let Some(last) = self.last_capture.replace(sample.captured) {
                        let interval = sample.captured.saturating_duration_since(last);
                        q.longest_interval_us = q.longest_interval_us.max(interval.as_micros().min(u64::MAX as u128) as u64);
                    }
                    for fighter in sample.fighters.iter().flatten() {
                        if !super::sampling::is_lifecycle_status(fighter.status)
                            && (!fighter.has_combat_state() || fighter.additional.battle.is_none()
                                || fighter.additional.jumps.is_none()
                                || fighter.additional.shield.is_none() || fighter.additional.hit_status.is_none()
                                || fighter.stocks.is_none())
                        {
                            q.incomplete_fighters = q.incomplete_fighters.saturating_add(1);
                        }
                    }
                }
                self.capture_error = None;
                if let Some(previous) = previous_update {
                    if sample.update > previous.saturating_add(1) {
                        buffer.sample_loss(&sample, LossReason::UpdateDiscontinuity, sample.update - previous - 1,
                            Some((previous + 1, sample.update - 1)), false, 0, 0);
                    }
                }
            },
            Err(error) => {
                if let Some(q) = self.quality.as_mut() {
                    match error {
                        RecordingError::StaleSample => q.stale = q.stale.saturating_add(1),
                        RecordingError::UpdateOutOfOrder if previous_update == Some(sample.update) =>
                            q.duplicate_updates = q.duplicate_updates.saturating_add(1),
                        RecordingError::TimestampOutOfOrder | RecordingError::UpdateOutOfOrder =>
                            q.out_of_order = q.out_of_order.saturating_add(1),
                        _ => {}
                    }
                }
                self.capture_error = Some(match error {
                    super::recording::RecordingError::StaleSample => "stale sample",
                    super::recording::RecordingError::GenerationChanged => "match generation changed",
                    super::recording::RecordingError::TimestampOutOfOrder => "timestamp out of order",
                    super::recording::RecordingError::UpdateOutOfOrder => "sample update out of order",
                    super::recording::RecordingError::Inactive if buffer.truncated() => "recording full",
                    super::recording::RecordingError::Inactive => "buffer finalized",
                    _ => "recording rejected sample",
                });
                buffer.note_omissions(1);
                let reason = loss_reason(&error, buffer.truncated());
                buffer.sample_loss(&sample, reason, 1, Some((sample.update, sample.update)),
                    !matches!(error, RecordingError::TimestampOutOfOrder), 0, 0);
                if reason == LossReason::BufferExhaustion {
                    buffer.note_full_drop();
                }
                self.skipped = self.skipped.saturating_add(1);
            }
        }
    }

    fn record_tick(&mut self, tick: Option<u32>) {
        let (Some(buffer), Some(quality)) = (&mut self.buffer, &mut self.quality) else { return; };
        buffer.record_tick(tick);
        if let (Some(last), Some(current)) = (quality.last_tick, tick) {
            quality.skipped_ticks += u64::from(current.wrapping_sub(last).saturating_sub(1));
        }
        quality.last_tick = tick;
    }

    pub(super) fn end(&mut self, now: Instant, reason: EndReason) {
        if self.last_sample.take().is_some() { self.inactive_since = now; }
        if let Some(generation) = self.generation.take() {
            if let Some(buffer) = self.buffer.as_mut() {
                // Charge unflushed packets to their ending session, never the
                // next match. No synthetic terminal sample is introduced.
                let contended = PACKET_CONTENTION.swap(0, Ordering::Relaxed);
                let dropped = if let Ok(mut packets) = LOCAL_PACKETS.try_lock() {
                    reset_packets(&mut packets);
                    u64::from(packets.drain(None, now).1)
                } else {
                    // Discard the old queue at its next lock acquisition. Its
                    // unknown contents belong only to this ending session.
                    PACKET_RESET.store(true, Ordering::Release);
                    buffer.note_loss(LossObservation { reason: LossReason::Contention, domain: 4,
                        count: 1, generation: Some(generation), updates: None, captured: None,
                        queries: 0, controllers: 0, lower_bound: true });
                    0
                };
                buffer.note_observation_omissions(0, dropped.saturating_add(contended), Default::default());
                let _ = buffer.finish(reason);
                self.pending = true;
            }
        }
    }

    pub(super) fn result(&mut self, result: super::recording::MatchResult) {
        // Never attach a later match's result to an older pending recording.
        if self.skipped_generation.is_none() && (self.generation.is_some() || self.pending) {
            if let Some(buffer) = self.buffer.as_mut() { buffer.set_result(result); }
        }
    }

    pub(super) fn ended(&mut self, now: Instant) {
        self.end(now, EndReason::Ended);
        if self.pending && self.skipped_generation.is_none() {
            if let Some(buffer) = self.buffer.as_mut() { let _ = buffer.finish(EndReason::Ended); }
        }
        self.phase(false, now);
    }

    pub(super) fn phase(&mut self, active: bool, now: Instant) {
        if !active {
            if self.phase_active { self.inactive_since = now; }
            // Stop appends immediately when GO ends, even without a result
            // callback. The save worker still waits for the idle grace period.
            self.end(now, EndReason::Interrupted);
        }
        self.phase_active = active;
    }

    pub(super) fn timeout(&mut self, now: Instant) {
        if !self.phase_active && self.last_sample.is_some_and(|seen| now.saturating_duration_since(seen) >= OBSERVATION_TIMEOUT) {
            self.end(now, EndReason::Interrupted);
        }
    }

    pub(super) fn take_job(&mut self, now: Instant, active: bool) -> Option<Recording> {
        if self.writing || self.retry_after.is_some_and(|deadline| now < deadline) { return None; }
        if let Some((buffer, quality)) = self.queued.take() {
            self.writing = true;
            self.writing_quality = Some(quality);
            return Some(buffer);
        }
        if active || self.phase_active || !self.pending
            || now.saturating_duration_since(self.inactive_since) < SAVE_GRACE {
            return None;
        }
        self.quality = self.match_quality();
        let buffer = self.buffer.take()?;
        self.buffer = self.spare.take();
        self.writing_quality = self.quality;
        self.pending = false;
        self.writing = true;
        Some(buffer)
    }

    pub(super) fn complete(&mut self, mut buffer: Recording, outcome: Result<(), SaveError>) {
        self.writing = false;
        let retry = outcome.is_err();
        match outcome {
            Ok(()) => {
                self.saved = self.saved.saturating_add(1);
                self.retry_after = None;
                self.last_error = None;
                self.last_os_error = None;
                buffer.reset();
            }
            Err(SaveError::Active) => {}
            Err(SaveError::Io(error)) => {
                self.failed = self.failed.saturating_add(1);
                self.last_error = Some(error.kind());
                self.last_os_error = error.raw_os_error();
                self.retry_after = Some(Instant::now() + Duration::from_secs(5));
            }
        }
        let quality = self.writing_quality.take();
        if self.buffer.is_none() {
            self.pending = retry;
            self.buffer = Some(buffer);
        } else if retry {
            self.queued = Some((buffer, quality.expect("saved recording has quality")));
        } else {
            self.spare = Some(buffer);
        }
    }

    fn match_quality(&self) -> Option<MatchQuality> {
        let mut quality = self.quality?;
        if let Some(buffer) = self.buffer.as_ref().filter(|b| b.generation() == Some(quality.generation)) {
            quality.duration = buffer.captured_duration();
            quality.used_bytes = buffer.bytes().len();
            quality.capacity = buffer.payload_limit();
            quality.metrics = buffer.metrics();
            quality.end_reason = buffer.finish_reason();
        }
        Some(quality)
    }

    pub(super) fn status(&self) -> Status {
        Status { last_filename: self.last_filename.clone(), busy: false, quality: self.match_quality(), enabled: self.buffer.is_some() || self.writing,
            recording: self.buffer.as_ref().is_some_and(|buffer| buffer.is_active()),
            pending: self.pending || self.writing || self.queued.is_some(), saved: self.saved,
            failed: self.failed, skipped: self.skipped,
            waiting_for_idle: self.pending && self.phase_active,
            last_error: self.last_error, last_os_error: self.last_os_error,
            samples: self.samples,
            records: self.buffer.as_ref().map_or(0, |buffer| buffer.metrics().records),
            startup_error: None, capture_error: self.capture_error }
    }
}

pub fn phase(active: bool) {
    if !active { super::objects::clear(); }
    if let Some(service) = SERVICE.get() {
        service.publish_event(if active { ACTIVE } else { IDLE });
    }
}

struct LossSlot {
    state: AtomicU64,
    generation: AtomicU64,
    update: AtomicU64,
    queries: AtomicU64,
    controllers: AtomicU64,
    domain: AtomicU64,
    query_dropped: AtomicU64,
    controller_dropped: AtomicU64,
    unavailable: AtomicU64,
    geometry: AtomicU64,
    geometry_dropped: AtomicU64,
    geometry_unavailable: AtomicU64,
}
impl LossSlot {
    fn new() -> Self {
        Self { state: AtomicU64::new(0), generation: AtomicU64::new(0), update: AtomicU64::new(0),
            queries: AtomicU64::new(0), controllers: AtomicU64::new(0), domain: AtomicU64::new(0),
            query_dropped: AtomicU64::new(0), controller_dropped: AtomicU64::new(0), unavailable: AtomicU64::new(0),
            geometry: AtomicU64::new(0), geometry_dropped: AtomicU64::new(0), geometry_unavailable: AtomicU64::new(0) }
    }
}
struct Service { lifecycle: AtomicU64, state: Mutex<State>, losses: [LossSlot; 8], unlocated: AtomicU64 }
impl Service {
    // Keep terminal facts until a lock holder consumes them. A newer active
    // phase prevents premature finalization while earlier events are queued.
    fn publish_event(&self, event: u64) {
        if event == ACTIVE {
            self.lifecycle.fetch_or(ACTIVE, Ordering::AcqRel);
        } else {
            let mut old = self.lifecycle.load(Ordering::Acquire);
            loop {
                let next = if event & IDLE != 0 {
                    let grace = if old & ACTIVE != 0 { WAS_ACTIVE } else { 0 };
                    let clear = if event & WINNERS != 0 { ACTIVE | WINNERS } else { ACTIVE };
                    (old & !clear) | event | grace
                } else if event & WINNERS != 0 {
                    // Each verified mask already includes ties. Never combine results.
                    (old & !WINNERS) | event
                } else {
                    old | event
                };
                match self.lifecycle.compare_exchange_weak(old, next, Ordering::AcqRel, Ordering::Acquire) {
                    Ok(_) => break,
                    Err(current) => old = current,
                }
            }
        }
    }

    #[cfg(test)]
    fn signal(&self, event: u64) {
        self.publish_event(event);
        if let Ok(mut state) = self.state.try_lock() {
            self.apply_events(&mut state);
        }
    }

    fn active(&self) -> bool {
        self.lifecycle.load(Ordering::Acquire) & (ACTIVE | WAS_ACTIVE) != 0
    }

    fn apply_events(&self, state: &mut State) {
        let events = self.lifecycle.fetch_and(ACTIVE, Ordering::AcqRel);
        let now = Instant::now();
        if events & !ACTIVE != 0 { self.drain(state); }
        if events & WINNERS != 0 {
            state.result(super::recording::MatchResult { winners: (events & WINNERS) as u8 });
        }
        if events & WAS_ACTIVE != 0 { state.phase_active = true; }
        if events & ENDED != 0 {
            state.ended(now);
        } else if events & IDLE != 0 {
            state.phase(false, now);
        } else if events & INTERRUPTED != 0 {
            state.end(now, EndReason::Interrupted);
        }
        if events & ACTIVE != 0 { state.phase(true, now); }
    }

    fn contend(&self, sample: &MatchSample, queries: usize, controllers: usize, domain: u8) {
        self.contend_coverage(sample, queries, controllers, domain, Default::default());
    }
    fn contend_coverage(&self, sample: &MatchSample, queries: usize, controllers: usize, domain: u8,
        coverage: super::recording::Coverage) {
        self.contend_details_inner(sample, queries, controllers, domain, coverage, 0, Default::default());
    }
    fn contend_details(&self, sample: &MatchSample, queries: usize, controllers: usize,
        coverage: super::recording::Coverage, geometry: usize, geometry_coverage: super::recording::GeometryCoverage) {
        let domain = 2 | 4 | if geometry != 0 || geometry_coverage.dropped != 0 || geometry_coverage.unavailable != 0 { 8 } else { 0 };
        self.contend_details_inner(sample, queries, controllers, domain, coverage, geometry, geometry_coverage);
    }
    fn contend_details_inner(&self, sample: &MatchSample, queries: usize, controllers: usize, domain: u8,
        coverage: super::recording::Coverage, geometry: usize, geometry_coverage: super::recording::GeometryCoverage) {
        CONTENDED_SAMPLES.fetch_add(1, Ordering::Relaxed);
        for slot in &self.losses {
            if slot.state.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_err() { continue; }
            slot.generation.store(sample.generation, Ordering::Relaxed);
            slot.update.store(sample.update, Ordering::Relaxed);
            slot.queries.store(queries as u64, Ordering::Relaxed);
            slot.controllers.store(controllers as u64, Ordering::Relaxed);
            slot.domain.store(domain as u64, Ordering::Relaxed);
            slot.query_dropped.store(coverage.query_dropped as u64, Ordering::Relaxed);
            slot.controller_dropped.store(coverage.controller_dropped as u64, Ordering::Relaxed);
            slot.unavailable.store(coverage.unavailable_queries as u64, Ordering::Relaxed);
            slot.geometry.store(geometry as u64, Ordering::Relaxed);
            slot.geometry_dropped.store(geometry_coverage.dropped as u64, Ordering::Relaxed);
            slot.geometry_unavailable.store(geometry_coverage.unavailable as u64, Ordering::Relaxed);
            slot.state.store(2, Ordering::Release);
            return;
        }
        self.unlocated.fetch_add(1, Ordering::Relaxed);
    }
    fn drain(&self, state: &mut State) {
        let Some(buffer) = state.buffer.as_mut() else { return; };
        let Some(generation) = buffer.generation() else { return; };
        for slot in &self.losses {
            if slot.state.load(Ordering::Acquire) != 2 { continue; }
            if slot.generation.load(Ordering::Relaxed) == generation {
                let update = slot.update.load(Ordering::Relaxed);
                let queries = slot.queries.load(Ordering::Relaxed);
                let controllers = slot.controllers.load(Ordering::Relaxed);
                if slot.domain.load(Ordering::Relaxed) & 1 != 0 {
                    if state.last_observed_update.map_or(true, |last| update > last)
                        && !state.counted_contention.contains(&Some(update)) {
                        buffer.note_omissions(1);
                        if let Some(entry) = state.counted_contention.iter_mut().find(|entry| entry.is_none()) {
                            *entry = Some(update);
                        }
                    }
                } else { buffer.note_omissions(1); }
                let coverage = super::recording::Coverage { scope: 0,
                    query_dropped: slot.query_dropped.load(Ordering::Relaxed) as u32,
                    controller_dropped: slot.controller_dropped.load(Ordering::Relaxed) as u32,
                    unavailable_queries: slot.unavailable.load(Ordering::Relaxed) as u32 };
                buffer.note_observation_omissions(queries, controllers, coverage);
                buffer.note_loss(LossObservation { reason: LossReason::Contention,
                    domain: slot.domain.load(Ordering::Relaxed) as u8,
                    count: if slot.domain.load(Ordering::Relaxed) & 1 != 0 { 1 }
                        else { (queries + controllers + slot.geometry.load(Ordering::Relaxed)).max(1) },
                    generation: Some(generation),
                    updates: Some((update, update)), captured: None,
                    queries: queries.min(u32::MAX as u64) as u32, controllers: controllers.min(u32::MAX as u64) as u32,
                    lower_bound: false });
                buffer.note_coverage_loss(generation, coverage);
                buffer.note_geometry_loss(generation, super::recording::GeometryCoverage {
                    dropped: slot.geometry_dropped.load(Ordering::Relaxed) as u32,
                    unavailable: slot.geometry_unavailable.load(Ordering::Relaxed) as u32, deduplicated: 0 });
            }
            slot.state.store(0, Ordering::Release);
        }
        let unlocated = self.unlocated.swap(0, Ordering::Relaxed);
        if unlocated != 0 {
            // These losses cannot safely be charged to this recording's counters.
            buffer.note_loss(LossObservation { reason: LossReason::Contention, domain: 1 | 2 | 4 | 8,
                count: unlocated, generation: None, updates: None, captured: None,
                queries: 0, controllers: 0, lower_bound: true });
        }
    }
}

#[derive(Clone, Default)]
pub struct Status {
    pub last_filename: Option<Arc<str>>,
    pub busy: bool,
    pub quality: Option<MatchQuality>,
    pub enabled: bool,
    pub recording: bool,
    pub pending: bool,
    pub saved: u64,
    pub failed: u64,
    pub skipped: u64,
    pub waiting_for_idle: bool,
    pub last_error: Option<std::io::ErrorKind>,
    pub last_os_error: Option<i32>,
    pub samples: u64,
    pub records: u64,
    pub startup_error: Option<&'static str>,
    pub capture_error: Option<&'static str>,
}

fn configured_buffers(max_mib: u32) -> Result<(Recording, Recording), RecordingError> {
    if !(1..=24).contains(&max_mib) { return Err(RecordingError::InvalidLimit); }
    let half = max_mib as usize * 512 * 1024;
    Ok((Recording::with_ticks(half)?, Recording::with_ticks(half)?))
}

pub fn install(enabled: bool, max_mib: u32) {
    if !enabled || SERVICE.get().is_some() { return; }
    let Ok((buffer, spare)) = configured_buffers(max_mib) else {
        STARTUP_FAILURE.store(1, Ordering::Release);
        return;
    };
    let mut state = State::new(buffer, Instant::now());
    state.spare = Some(spare);
    state.streaming = true;
    let service = Service { lifecycle: AtomicU64::new(ACTIVE), state: Mutex::new(state), losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
    if SERVICE.set(service).is_err() { return; }
    if std::thread::Builder::new().name("kirby-battle-save".into())
        .stack_size(512 * 1024).spawn(writer).is_err()
    {
        STARTUP_FAILURE.store(2, Ordering::Release);
        if let Some(service) = SERVICE.get() {
            if let Ok(mut state) = service.state.lock() { state.buffer = None; state.spare = None; }
        }
    }
}

pub(crate) fn enabled() -> bool { SERVICE.get().is_some() && STARTUP_FAILURE.load(Ordering::Relaxed) == 0 }

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CaptureAction {
    Enrich,
    Retry,
    Suspended,
}

impl State {
    pub(super) fn capture_action(&self, sample: &MatchSample) -> CaptureAction {
        if self.skipped_generation == Some(sample.generation) {
            return if self.streaming { CaptureAction::Retry } else { CaptureAction::Suspended };
        }
        let Some(buffer) = self.buffer.as_ref().filter(|b| b.generation() == Some(sample.generation)) else {
            return CaptureAction::Retry;
        };
        if buffer.truncated() && !self.streaming {
            CaptureAction::Suspended
        } else if buffer.is_active() && self.last_observed_update == Some(sample.update)
            && self.capture_error.is_none()
        {
            CaptureAction::Enrich
        } else {
            CaptureAction::Retry
        }
    }
}

pub(super) fn observe(sample: MatchSample, objects: &[super::sampling::ObjectSample], unresolved_entries: u64, from_mapper: bool, tick: Option<u32>) -> CaptureAction {
    let Some(service) = SERVICE.get() else { return CaptureAction::Retry; };
    service.lifecycle.fetch_or(ACTIVE, Ordering::AcqRel);
    let Ok(mut state) = service.state.try_lock() else {
        service.contend(&sample, 0, 0, 1);
        return CaptureAction::Retry;
    };
    service.apply_events(&mut state);
    service.drain(&mut state);
    state.observe_objects(sample, Instant::now(), objects, unresolved_entries, from_mapper);
    service.drain(&mut state);
    let action = state.capture_action(&sample);
    if action == CaptureAction::Enrich {
        state.record_tick(tick);
    }
    action
}

/// Attach only copied lease observations; contention is an explicit callback omission.
pub(crate) fn enrich(sample: MatchSample, queries: &[super::recording::QueryObservation], controllers: &[super::recording::ControllerObservation], coverage: super::recording::Coverage,
    geometry: &[super::recording::GeometryObservation], geometry_coverage: super::recording::GeometryCoverage) {
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else {
        service.contend_details(&sample, queries.len(), controllers.len(), coverage, geometry.len(), geometry_coverage);
        return;
    };
    service.drain(&mut state);
    enrich_state(&mut state, sample, queries, controllers, coverage, geometry, geometry_coverage);
}

fn enrich_state(state: &mut State, sample: MatchSample, queries: &[super::recording::QueryObservation],
    controllers: &[super::recording::ControllerObservation], mut coverage: super::recording::Coverage,
    geometry: &[super::recording::GeometryObservation], geometry_coverage: super::recording::GeometryCoverage) {
    let Some(buffer) = state.buffer.as_mut() else { return; };
    // Never charge a newer match's observations to a previous pending recording.
    if buffer.generation() != Some(sample.generation) { return; }
    let mut combined = [None; 8];
    let mut len = 0;
    let fence = super::battle_capture::packet_fence()
        .filter(|(generation, _)| *generation == sample.generation);
    if let Ok(mut packets) = LOCAL_PACKETS.try_lock() {
        reset_packets(&mut packets);
        let now = Instant::now();
        let (packets, dropped) = packets.drain(fence, now);
        coverage.controller_dropped = coverage.controller_dropped.saturating_add(dropped);
        for packet in packets.into_iter().flatten() {
            if buffer.accepts_local_packet(&packet, now) {
                combined[len] = Some(packet); len += 1;
            } else { coverage.controller_dropped = coverage.controller_dropped.saturating_add(1); }
        }
    }
    coverage.controller_dropped = coverage.controller_dropped.saturating_add(PACKET_CONTENTION.swap(0, Ordering::Relaxed).min(u32::MAX as u64) as u32);
    // The detached packet owns exact pre/post timestamps. Do not overwrite it
    // with assistance-path observations taken later in the same mapper poll.
    for controller in controllers {
        if !combined[..len].iter().flatten().any(|packet| packet.index == controller.index) {
            if len < 8 { combined[len] = Some(*controller); len += 1; }
            else { coverage.controller_dropped = coverage.controller_dropped.saturating_add(1); }
        }
    }
    if len != 0 { coverage.scope |= 2; }
    let combined = combined.map(|packet| packet.unwrap_or(super::recording::ControllerObservation {
        detached: false, mapped_captured: None, index: 0, object: 0, update: sample.update,
        captured: sample.captured, current: false, physical: None, mapped: None,
    }));
    let controllers = &combined[..len];
    if buffer.details_attached(sample.generation, sample.update)
        && queries.is_empty() && controllers.is_empty() && geometry.is_empty()
        && coverage.query_dropped == 0 && coverage.controller_dropped == 0 && coverage.unavailable_queries == 0
        && geometry_coverage.dropped == 0 && geometry_coverage.unavailable == 0 && geometry_coverage.deduplicated == 0 {
        return;
    }
    if let Err(error) = buffer.attach_details(sample.generation, sample.update, queries, controllers, coverage, geometry, geometry_coverage) {
        buffer.note_omissions(1);
        buffer.note_observation_omissions(queries.len() as u64, controllers.len() as u64, coverage);
        let reason = loss_reason(&error, buffer.truncated());
        let updates_match = queries.iter().all(|q| q.update == sample.update)
            && controllers.iter().filter(|c| !c.detached).all(|c| c.update == sample.update)
            && geometry.iter().all(|g| g.update == sample.update);
        buffer.note_loss(LossObservation { reason,
            domain: 2 | 4 | if geometry.is_empty() { 0 } else { 8 },
            count: (queries.len() + controllers.len() + geometry.len()).max(1) as u64,
            generation: Some(sample.generation), updates: updates_match.then_some((sample.update, sample.update)),
            captured: if matches!(error, RecordingError::TimestampOutOfOrder) { None }
                else { super::recording::detail_range(queries, controllers, geometry) },
            queries: queries.len() as u32, controllers: controllers.len() as u32, lower_bound: false });
        buffer.note_coverage_loss(sample.generation, coverage);
        buffer.note_geometry_loss(sample.generation, geometry_coverage);
        if reason == LossReason::BufferExhaustion { buffer.note_full_drop(); }
    }
}

pub fn ended(result: Option<super::recording::MatchResult>) {
    super::objects::clear();
    if let Some(service) = SERVICE.get() {
        service.publish_event(ENDED | IDLE | result.map_or(0, |result| u64::from(result.winners)));
    }
}

pub fn status() -> Status {
    let startup_error = match STARTUP_FAILURE.load(Ordering::Acquire) {
        1 => Some("RAM buffer allocation failed"),
        2 => Some("save worker could not start"),
        _ => None,
    };
    if startup_error.is_some() { return Status { startup_error, ..Status::default() }; }
    let Some(service) = SERVICE.get() else { return Status::default(); };
    let Ok(state) = service.state.try_lock() else { return Status { enabled: true, busy: true, ..Status::default() }; };
    let mut status = state.status();
    status.skipped = status.skipped.saturating_add(CONTENDED_SAMPLES.load(Ordering::Relaxed));
    status
}

fn writer() {
    let mut unfinished = Vec::new();
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let Some(service) = SERVICE.get() else { return; };
        let job = {
            let Ok(mut state) = service.state.try_lock() else { continue; };
            service.apply_events(&mut state);
            let now = Instant::now();
            service.drain(&mut state);
            state.timeout(now);
            state.take_job(now, service.active()).map(|buffer| (buffer, state.writing_quality))
        };
        let Some((buffer, quality)) = job else { continue; };
        let outcome = save(&buffer, quality, &mut unfinished);
        if let Ok(mut state) = service.state.lock() {
            let outcome = outcome.map(|name| state.last_filename = Some(name));
            state.complete(buffer, outcome);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/game_reader/recorder_loss.rs"]
mod loss_tests;

pub(super) enum SaveError { Active, Io(std::io::Error) }
fn save(buffer: &Recording, quality: Option<MatchQuality>, unfinished: &mut Vec<String>) -> Result<Arc<str>, SaveError> {
    // Only the dedicated writer touches the filesystem. Waiting for idle here
    // would prevent the second buffer from ever becoming available mid-match.
    let bytes = buffer.bytes();
    let summary = quality.map(|quality| {
        let mut report = quality_report(bytes, quality);
        append_ticks(&mut report, buffer.ticks());
        report
    });
    save_files(LOG_DIRECTORY, bytes, quality, summary.as_deref(), unfinished, || false,
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default())
}

// One entry per retained record, in binary order. Keep missing ticks explicit.
fn append_ticks(report: &mut String, ticks: &[Option<u32>]) {
    use std::fmt::Write;
    let mut fallback = 0usize;
    report.push_str("global_counter_by_record=");
    for (index, &tick) in ticks.iter().enumerate() {
        if index != 0 { report.push(','); }
        if let Some(value) = tick {
            let _ = write!(report, "{value}");
        } else {
            fallback += 1;
            report.push('-');
        }
    }
    let _ = writeln!(report, "\nfallback_records={fallback}");
}

fn quality_report(bytes: &[u8], quality: MatchQuality) -> String {
    use std::fmt::Write;
    let metrics = quality.metrics;
    let mut records = bytes.get(super::recording::HEADER_LEN..).unwrap_or_default();
    let header_u64 = |offset| bytes.get(offset..offset + 8)
        .map(|field| u64::from_le_bytes(field.try_into().unwrap()));
    let mut count = 0;
    let mut previous = None;
    while let Some(prefix) = records.get(..4) {
        let length = u32::from_le_bytes(prefix.try_into().unwrap()) as usize;
        if length < super::recording::RECORD_BASE_LEN || length > records.len() { break; }
        let generation = u64::from_le_bytes(records[4..12].try_into().unwrap());
        let update = u64::from_le_bytes(records[12..20].try_into().unwrap());
        let elapsed = u64::from_le_bytes(records[20..28].try_into().unwrap());
        if generation != quality.generation
            || previous.is_some_and(|(last_update, last_elapsed)| update <= last_update || elapsed < last_elapsed)
        {
            break;
        }
        previous = Some((update, elapsed));
        records = &records[length..];
        count += 1;
    }
    let framing_valid = bytes.starts_with(&super::recording::MAGIC)
        && bytes.get(8..10) == Some(super::recording::VERSION.to_le_bytes().as_slice())
        && bytes.get(10..12) == Some((super::recording::HEADER_LEN as u16).to_le_bytes().as_slice())
        && header_u64(32) == Some(quality.generation)
        && header_u64(40) == Some(count) && header_u64(48) == Some(bytes.len() as u64)
        && records.is_empty() && count == metrics.records && count > 0;
    let authoritative_result = bytes.get(13).is_some_and(|flags| flags & (1 << 4) != 0);
    let lossy_or_incomplete = bytes.get(13).is_none_or(|flags| flags & 0b0110_1100 != 0);
    let loss_reasons = bytes.get(15).copied().unwrap_or_default();
    let loss_domains = bytes.get(121).copied().unwrap_or_default();
    let coverage_complete = quality.skipped_ticks == 0 && quality.part <= 1 && !quality.continues && framing_valid && !lossy_or_incomplete && loss_reasons == 0
        && quality.end_reason == Some(EndReason::Ended)
        && metrics.omitted_callbacks == 0 && metrics.gaps == 0 && metrics.dropped_on_full == 0
        && metrics.missing_fighters == 0 && quality.unresolved_roster_entries == 0
        && quality.missing_roster_observations == 0 && quality.missing_stage_observations == 0
        && quality.incomplete_fighters == 0 && quality.stale == 0 && quality.duplicate_updates == 0
        && quality.out_of_order == 0 && metrics.omitted_queries == 0 && metrics.omitted_controllers == 0
        && metrics.omitted_unavailable_queries == 0;
    let mut report = String::new();
    let _ = writeln!(report, "part={}\ncontinues={}", quality.part, quality.continues);
    let _ = writeln!(report, "generation={}\nend_reason={:?}\nauthoritative_result={}\nframing_valid={}\nobservation_coverage_complete={}\ndeterministic_replay=unverified\nsimulation_frame_clock=unavailable",
        quality.generation, quality.end_reason, authoritative_result, framing_valid, coverage_complete);
    let _ = writeln!(report, "loss_reason_mask={loss_reasons:#04x}\nloss_domain_mask={loss_domains:#04x}");
    let counters = [
        ("retained_observations", metrics.records),
        ("global_counter_skipped", quality.skipped_ticks),
        ("fighter_callback_observations", quality.fighter_callback_observations),
        ("omitted_observations", metrics.omitted_callbacks),
        ("capture_gaps", metrics.gaps),
        ("gap_microseconds", metrics.gap_microseconds),
        ("longest_capture_interval_us", quality.longest_interval_us),
        ("buffer_full_drops", metrics.dropped_on_full),
        ("missing_fighter_samples", metrics.missing_fighters),
        ("unresolved_roster_entries", quality.unresolved_roster_entries),
        ("missing_roster_observations", quality.missing_roster_observations),
        ("missing_stage_observations", quality.missing_stage_observations),
        ("incomplete_fighter_states", quality.incomplete_fighters),
        ("stale_observations", quality.stale),
        ("duplicate_update_ids", quality.duplicate_updates),
        ("out_of_order_observations", quality.out_of_order),
        ("omitted_queries", metrics.omitted_queries),
        ("unavailable_queries", metrics.omitted_unavailable_queries),
        ("omitted_controller_packets", metrics.omitted_controllers),
    ];
    for (name, value) in counters { let _ = writeln!(report, "{name}={value}"); }
    report
}

pub(super) fn filename(stamp: Duration, precise: bool) -> String {
    let seconds = stamp.as_secs();
    let days = (seconds / 86_400) as i64 + 719_468;
    let era = days / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = month_index + if month_index < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    let hour = seconds / 3600 % 24;
    let minute = seconds / 60 % 60;
    let second = seconds % 60;
    let fraction = if precise { format!(".{:03}", stamp.subsec_millis()) } else { String::new() };
    format!("battle_{year:04}-{month:02}-{day:02}_{hour:02}-{minute:02}-{second:02}{fraction}_UTC.bin")
}

#[cfg(test)]
pub(super) fn save_to(directory: &str, bytes: &[u8], active: impl Fn() -> bool) -> Result<(), SaveError> {
    save_to_at(directory, bytes, active, SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default())
}

#[cfg(test)]
pub(super) fn save_to_at(directory: &str, bytes: &[u8], active: impl Fn() -> bool, stamp: Duration) -> Result<(), SaveError> {
    save_files(directory, bytes, None, None, &mut Vec::new(), active, stamp).map(|_| ())
}

pub(super) fn save_files(directory: &str, bytes: &[u8], details: Option<MatchQuality>, quality: Option<&str>,
    unfinished: &mut Vec<String>, active: impl Fn() -> bool, stamp: Duration) -> Result<Arc<str>, SaveError> {
    let idle = || if active() { Err(SaveError::Active) } else { Ok(()) };
    idle()?;
    // Only retry cleanup of files this writer created. Never scan or delete
    // other temporary files. All cleanup runs on the save worker.
    while let Some(path) = unfinished.last() {
        idle()?;
        // A locked orphan must not prevent saving the retained recording.
        let _ = fs::remove_file(path);
        unfinished.pop();
    }
    idle()?;
    fs::create_dir_all(directory).map_err(SaveError::Io)?;
    let descriptor = details.map(|q| {
        let stage = q.stage.map_or_else(|| "unknown".to_owned(), |id| id.to_string());
        let seconds = q.duration.as_secs();
        let end = match q.end_reason {
            Some(EndReason::Ended) => "ended",
            Some(EndReason::Interrupted) => "interrupted",
            Some(EndReason::Shutdown) => "shutdown",
            Some(EndReason::Gap) => "gap",
            Some(EndReason::Truncated) => "buffer-full",
            None => "unfinished",
        };
        let part = if q.continues || q.part > 1 { format!("_part-{:04}", q.part) } else { String::new() };
        let end = if q.continues && q.end_reason != Some(EndReason::Truncated) { "continued" } else { end };
        format!("_match-{}_stage-{stage}_{}m{:02}s{part}_{end}", q.generation, seconds / 60, seconds % 60)
    }).unwrap_or_default();
    let mut attempt = 0u64;
    let (path, temporary, mut file) = loop {
        idle()?;
        let date = filename(stamp, attempt > 0);
        let stem = date.trim_end_matches(".bin");
        let suffix = if attempt < 2 { String::new() } else { format!("_{attempt}") };
        let path = format!("{directory}/{stem}{descriptor}{suffix}.bin");
        let temporary = format!("{path}.tmp");
        attempt += 1;
        // Reserve this stem before checking its completed files. A concurrent
        // writer can publish and release its reservation between attempts.
        let file = match OpenOptions::new().write(true).create(true).create_new(true).open(&temporary) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(SaveError::Io(error)),
        };
        unfinished.push(temporary.clone());
        let mut occupied = false;
        for candidate in [&path[..], &format!("{path}.quality.txt"), &format!("{path}.quality.txt.tmp")] {
            if std::path::Path::new(candidate).try_exists().map_err(SaveError::Io)? {
                occupied = true;
                break;
            }
        }
        if !occupied { break (path, temporary, file); }
        drop(file);
        idle()?;
        fs::remove_file(temporary).map_err(SaveError::Io)?;
        unfinished.pop();
    };
    let result = (|| {
        idle()?;
        // Skyline's filesystem rejects writes beyond EOF, unlike the host filesystem.
        file.set_len(bytes.len() as u64).map_err(SaveError::Io)?;
        for chunk in bytes.chunks(64 * 1024) {
            idle()?;
            file.write_all(chunk).map_err(SaveError::Io)?;
        }
        idle()?;
        file.sync_all().map_err(SaveError::Io)?;
        drop(file);
        idle()?;
        let mut verification = fs::File::open(&temporary).map_err(SaveError::Io)?;
        if verification.metadata().map_err(SaveError::Io)?.len() != bytes.len() as u64 {
            return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "Battle log length mismatch")));
        }
        let mut scratch = [0u8; 4096];
        for expected in bytes.chunks(scratch.len()) {
            idle()?;
            verification.read_exact(&mut scratch[..expected.len()]).map_err(SaveError::Io)?;
            if &scratch[..expected.len()] != expected {
                return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "Battle log verification failed")));
            }
        }
        drop(verification);
        idle()?;
        if let Some(quality) = quality {
            let report = format!("{path}.quality.txt");
            let pending = format!("{report}.tmp");
            let mut file = OpenOptions::new().write(true).create(true).create_new(true)
                .open(&pending).map_err(SaveError::Io)?;
            unfinished.push(pending.clone());
            idle()?;
            file.set_len(quality.len() as u64).map_err(SaveError::Io)?;
            file.write_all(quality.as_bytes()).map_err(SaveError::Io)?;
            file.sync_all().map_err(SaveError::Io)?;
            drop(file);
            idle()?;
            fs::rename(&pending, &report).map_err(SaveError::Io)?;
            unfinished.pop();
            unfinished.push(report);
            fs::rename(&temporary, &path).map_err(SaveError::Io)
        } else {
            fs::rename(&temporary, &path).map_err(SaveError::Io)
        }
    })();
    result?;
    unfinished.clear();
    Ok(Arc::from(path.rsplit('/').next().unwrap_or(&path)))
}
