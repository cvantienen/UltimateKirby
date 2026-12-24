//! Bounded combat recording. Streaming hands sealed chunks to the background
//! writer during play; with streaming disabled, saving waits for idle.
//! Chunks share a generation and retain absolute update ranges, but each has
//! its own time origin. Queue saturation remains explicit loss, never silence.
//! The writer receives copied bytes, never game pointers.
use super::frame_clock;
use kirby_assist_core::shared::filesystem;
use super::recording::{
    AppendOutcome, ControllerObservation, Coverage, Details, EndReason, GeometryCoverage, GeometryObservation,
    LocalPacket, LocalPackets, LossObservation, LossReason, MatchResult, QueryObservation, Recording,
    RecordingError, CONTROLLER_LIMIT, OBSERVATION_TIMEOUT,
};
use super::sampling::MatchSample;
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions}, io::{Read, Seek, SeekFrom, Write},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LOG_DIRECTORY: &str = "sd:/ultimate/kirby_assist/battle_logs";

const SAVE_GRACE: Duration = Duration::from_millis(500);
// Each filesystem call crosses the Switch service boundary. A 6 MiB
// chunk used to need 1,536 verification reads while the spare filled.
// Keep readback on the 512 KiB writer stack, away from combat callbacks.
const VERIFY_BLOCK: usize = 128 * 1024;
const WRITE_BLOCK: usize = 512 * 1024;
#[path = "recorder_backlog.rs"]
mod recorder_backlog;
use recorder_backlog::Backlog;
static SERVICE: OnceLock<Service> = OnceLock::new();
static STREAM: AtomicBool = AtomicBool::new(false);

pub(crate) fn configure_stream(enabled: bool) {
    STREAM.store(enabled, Ordering::Release);
}
// Unknown/silent observations never clear activity; only phase() authorizes saving.
const ACTIVE: u64 = 1 << 8;
const IDLE: u64 = 1 << 9;
const ENDED: u64 = 1 << 10;
const INTERRUPTED: u64 = 1 << 11;
const WAS_ACTIVE: u64 = 1 << 12;
const WINNERS: u64 = 0xff;
const EXIT_COUNTER: u64 = 1 << 16;
const EXIT_SHIFT: u32 = 32;

fn exit_event(event: u64) -> u64 {
    frame_clock::counter().map_or(event, |counter|
        event | EXIT_COUNTER | (u64::from(counter) << EXIT_SHIFT))
}
static STARTUP_FAILURE: AtomicU64 = AtomicU64::new(0);
static CONTENDED_SAMPLES: AtomicU64 = AtomicU64::new(0);

// Shared only by the mapper and its recorder. The mapper must never wait
// on the writer's state lock. Both handles are created once at installation.
struct PacketQueue {
    packets: Mutex<LocalPackets>,
    contention: AtomicU64,
    reset: AtomicBool,
}

impl PacketQueue {
    fn new() -> Self {
        Self {
            packets: Mutex::new(LocalPackets::new()),
            contention: AtomicU64::new(0),
            reset: AtomicBool::new(false),
        }
    }

    fn try_packets(&self) -> Option<std::sync::MutexGuard<'_, LocalPackets>> {
        let mut packets = self.packets.try_lock().ok()?;
        if self.reset.swap(false, Ordering::AcqRel) {
            packets.discard();
            self.take_drops();
        }
        Some(packets)
    }

    fn take_drops(&self) -> u64 {
        self.contention.swap(0, Ordering::Relaxed)
    }
}

pub(crate) fn local_packet_dropped() {
    if let Some(service) = SERVICE.get() {
        service.queue.contention.fetch_add(1, Ordering::Relaxed);
    }
}

pub(crate) fn local_packet(packet: LocalPacket, counter: Option<u32>) {
    let Some(service) = SERVICE.get() else { return };
    service.record_mapper(packet, counter);
}

impl Service {
    fn record_mapper(&self, packet: LocalPacket, counter: Option<u32>) {
        // The mapper runs after capture_pulse. Its completed report belongs
        // with that counter, even if the next pulse rotates the recording.
        if let Some(tick) = counter {
            if let Ok(mut state) = self.state.try_lock() {
                if state.generation == Some(packet.fence.0)
                    && state.buffer.as_mut().is_some_and(|buffer|
                        buffer.append_mapper_packet(packet.observation, tick, Instant::now()))
                {
                    return;
                }
            }
        }
        // Preserve both timestamps without assigning a counter on contention,
        // missing clock, or a mapper call that straddles a counter change.
        if let Some(mut packets) = self.queue.try_packets() {
            packets.push(packet);
        } else {
            self.queue.contention.fetch_add(1, Ordering::Relaxed);
        }
    }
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
    pub exit_counter: Option<u32>,
    pub chunk_index: u32,
    pub last_tick: Option<u32>,
    pub skipped_ticks: u64,
    // The previous chunk's tick is not in this file's independently verifiable timeline.
    pub seam_skipped_ticks: u64,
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

impl MatchQuality {
    // File headers stay independently decodable. Only the live report combines
    // parts, retaining the latest buffer's byte usage and capacity.
    fn including_previous(mut self, previous: Self) -> Self {
        self.duration = self.duration.saturating_add(previous.duration);
        self.stage = self.stage.or(previous.stage);
        self.longest_interval_us = self.longest_interval_us.max(previous.longest_interval_us);
        macro_rules! accumulate {
            ($($field:ident $(.$metric:ident)?),+) => {
                $(self.$field$(.$metric)? = self.$field$(.$metric)?.saturating_add(previous.$field$(.$metric)?);)+
            };
        }
        accumulate!(skipped_ticks, seam_skipped_ticks, stale, duplicate_updates, out_of_order,
            incomplete_fighters, unresolved_roster_entries, missing_roster_observations,
            missing_stage_observations, fighter_callback_observations, metrics.records,
            metrics.omitted_callbacks, metrics.gaps, metrics.gap_microseconds, metrics.dropped_on_full,
            metrics.missing_fighters, metrics.omitted_queries, metrics.omitted_controllers,
            metrics.omitted_unavailable_queries);
        self
    }

    fn observe(&mut self, sample: &MatchSample, previous: Option<Instant>, from_mapper: bool) {
        let add = |counter: &mut u64, n| *counter = counter.saturating_add(n);
        self.stage = sample.stage_id.or(self.stage);
        add(&mut self.fighter_callback_observations, u64::from(!from_mapper));
        add(&mut self.unresolved_roster_entries, sample.context.unresolved_entries);
        add(&mut self.missing_roster_observations, u64::from(sample.roster_ids.iter().all(Option::is_none)));
        add(&mut self.missing_stage_observations, u64::from(sample.stage_id.is_none()));
        if let Some(last) = previous {
            let micros = sample.captured.saturating_duration_since(last).as_micros();
            self.longest_interval_us = self.longest_interval_us.max(micros.min(u64::MAX as u128) as u64);
        }
        let incomplete = sample.fighters.iter().flatten().filter(|f| {
            let extra = &f.additional;
            !super::sampling::is_lifecycle_status(f.status) && (!f.has_recording_pose() || f.stocks.is_none()
                || extra.battle.is_none() || extra.jumps.is_none() || extra.shield.is_none() || extra.hit_status.is_none())
        });
        add(&mut self.incomplete_fighters, incomplete.count() as u64);
    }
}

pub(super) struct State {
    opening: Option<super::controller_capture::Opening>,
    queue: Arc<PacketQueue>,
    quality: Option<MatchQuality>,
    previous_parts: MatchQuality,
    last_capture: Option<Instant>,
    buffer: Option<Recording>,
    spares: Vec<Recording>,
    queued: VecDeque<(Recording, MatchQuality)>,
    staged: usize,
    writing_quality: Option<MatchQuality>,
    last_observed_update: Option<u64>,
    generation: Option<u64>,
    skipped_generation: Option<u64>,
    last_sample: Option<Instant>,
    inactive_since: Instant,
    phase_active: bool,
    last_filename: Option<Arc<str>>,
    saved: u64,
    failed: u64,
    incomplete_generation: Option<u64>,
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
            opening: None,
            queue: Arc::new(PacketQueue::new()),
            quality: None, previous_parts: MatchQuality::default(), last_capture: None,
            spares: Vec::new(), queued: VecDeque::with_capacity(MAX_BUFFERS), staged: 0, writing_quality: None,
            buffer: Some(buffer), last_observed_update: None,
            generation: None, skipped_generation: None,
            last_sample: None, inactive_since: now, phase_active: true,
            last_filename: None, saved: 0, failed: 0, incomplete_generation: None, skipped: 0, retry_after: None,
            last_error: None, last_os_error: None, samples: 0, capture_error: None,
            counted_contention: [None; 8],
        }
    }

    // A full buffer is sealed immediately but remains owned by the match
    // until its generation ends. The writer must not take it early.
    fn pending(&self) -> bool {
        self.generation.is_none() && self.buffer.as_ref().is_some_and(|b| b.finish_reason().is_some())
    }

    #[cfg(test)]
    pub(super) fn observe(&mut self, sample: MatchSample, now: Instant) {
        self.observe_objects(sample, now, &[], true, false);
    }

    pub(super) fn observe_objects(&mut self, sample: MatchSample, now: Instant,
        objects: &[super::sampling::ObjectSample], from_mapper: bool, streaming: bool) {
        if self.generation.is_some_and(|generation| generation != sample.generation) {
            self.end(now, EndReason::Interrupted);
        }
        if self.generation != Some(sample.generation) && self.skipped_generation != Some(sample.generation) {
            self.samples = 0;
            self.capture_error = None;
        }
        self.samples = self.samples.saturating_add(1);
        if let Some(previous) = self.last_sample.replace(now) {
            let gap = now.saturating_duration_since(previous);
            if let Some(buffer) = self.buffer.as_mut().filter(|b| b.is_active() && gap >= OBSERVATION_TIMEOUT) {
                let _ = buffer.note_gap(gap, 0);
            }
        }
        self.rotate_chunk(&sample, objects, streaming);
        if self.pending() || self.buffer.is_none() || !streaming && self.skipped_generation == Some(sample.generation) {
            self.skipped_generation = Some(sample.generation);
            self.skipped = self.skipped.saturating_add(1);
            return;
        }
        let Some(buffer) = self.buffer.as_mut() else { return };
        if self.generation.is_none() {
            self.skipped_generation = None;
            let origin = self.opening.as_ref().and_then(|reports|
                reports.iter().flatten().map(|p| p.captured).min()).unwrap_or(sample.captured);
            if buffer.begin_at(sample.generation, origin).is_err() {
                self.skipped = self.skipped.saturating_add(1);
                return;
            }
            self.quality = Some(MatchQuality { generation: sample.generation, ..Default::default() });
            self.previous_parts = MatchQuality::default();
            self.last_capture = None;
            self.generation = Some(sample.generation);
            self.last_observed_update = None;
            self.counted_contention = [None; 8];
        }
        let previous_update = self.last_observed_update;
        let first_missing = match previous_update {
            Some(last) => last.saturating_add(1),
            None if sample.local == super::recording::NO_LOCAL_FIGHTER => 1,
            None => sample.update,
        };
        let missing = sample.update.saturating_sub(first_missing);
        if missing != 0 {
            let counted = self.counted_contention.iter().flatten()
                .filter(|&&id| (first_missing..sample.update).contains(&id)).count() as u64;
            buffer.note_omissions(missing.saturating_sub(counted));
        }
        self.last_observed_update = previous_update.max(Some(sample.update));
        for update in &mut self.counted_contention {
            if update.is_some_and(|update| update <= sample.update) { *update = None; }
        }
        let recorded = match buffer.append_with_objects(&sample, objects) {
            Ok(AppendOutcome::Truncated) => {
                self.capture_error = Some("recording full");
                false
            }
            Ok(AppendOutcome::Recorded) => {
                if let Some(quality) = self.quality.as_mut() {
                    let previous = self.last_capture.replace(sample.captured);
                    quality.observe(&sample, previous, from_mapper);
                }
                self.capture_error = None;
                true
            }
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
                    RecordingError::StaleSample => "stale sample",
                    RecordingError::GenerationChanged => "match generation changed",
                    RecordingError::TimestampOutOfOrder => "timestamp out of order",
                    RecordingError::UpdateOutOfOrder => "sample update out of order",
                    RecordingError::Inactive if buffer.truncated() => "recording full",
                    RecordingError::Inactive => "buffer finalized",
                    _ => "recording rejected sample",
                });
                buffer.note_omissions(1);
                let reason = loss_reason(&error, buffer.truncated());
                buffer.sample_loss(&sample, reason, (sample.update, sample.update),
                    !matches!(error, RecordingError::TimestampOutOfOrder));
                if reason == LossReason::BufferExhaustion { buffer.note_full_drop(); }
                false
            }
        };
        if !recorded { self.skipped = self.skipped.saturating_add(1); }
        // A rejected first sample still establishes its initial missing range.
        if missing != 0 && (previous_update.is_none() || recorded) {
            buffer.sample_loss(&sample, LossReason::UpdateDiscontinuity, (first_missing, sample.update - 1), false);
        }
    }

    fn rotate_chunk(&mut self, sample: &MatchSample, objects: &[super::sampling::ObjectSample], streaming: bool) {
        if self.spares.is_empty() { return; }
        let Some(buffer) = self.buffer.as_ref() else { return };
        let rematch = self.pending() && buffer.generation() != Some(sample.generation)
            && (streaming || self.skipped_generation != Some(sample.generation));
        // Leave room for a final enriched callback. When all spares are
        // already queued, capture can still use the tail of the active buffer.
        let limit = buffer.payload_limit();
        let threshold = limit - (limit / 4).min(256 * 1024);
        let rotate = streaming && self.generation == Some(sample.generation)
            && (buffer.truncated() || buffer.as_bytes().len() >= threshold);
        if !rematch && !rotate { return; }

        let Some(quality) = self.match_quality() else { return };
        let Some(next) = self.spares.last_mut() else { return };
        if rotate {
            if buffer.validate_packet(sample, None, objects).is_err() { return; }
            // A detached mapper packet can arrive between the two chunks. Preserve
            // the previous packet floor instead of silently dropping it at rotation.
            let Some(origin) = buffer.last_timestamp() else { return };
            if sample.captured < origin || next.begin_at(sample.generation, origin).is_err() { return; }
        }
        let Some(mut sealed) = std::mem::replace(&mut self.buffer, self.spares.pop()) else { return };
        if rotate { let _ = sealed.finish(EndReason::Continued); }
        let quality = MatchQuality { end_reason: sealed.finish_reason(), ..quality };
        self.queued.push_back((sealed, quality));
        if rematch { return; }
        self.previous_parts = quality.including_previous(self.previous_parts);
        // Count the interval across the seam once, in the receiving chunk.
        self.quality = Some(MatchQuality {
            chunk_index: quality.chunk_index.saturating_add(1),
            generation: sample.generation,
            last_tick: quality.last_tick,
            ..Default::default()
        });
        self.capture_error = None;
    }

    fn record_tick(&mut self, tick: Option<u32>) {
        let (Some(buffer), Some(quality)) = (&mut self.buffer, &mut self.quality) else { return; };
        buffer.record_tick(tick);
        if let (Some(last), Some(current)) = (quality.last_tick, tick) {
            let advance = current.wrapping_sub(last);
            if advance <= i32::MAX as u32 {
                let skipped = u64::from(advance.saturating_sub(1));
                if buffer.metrics().records == 1 && skipped != 0 {
                    quality.seam_skipped_ticks = skipped;
                    // Preserve the discontinuity without claiming missing callbacks or a known duration.
                    let _ = buffer.note_gap(Duration::ZERO, 0);
                }
                quality.skipped_ticks = quality.skipped_ticks.saturating_add(skipped);
            }
        }
        quality.last_tick = tick;
    }

    pub(super) fn end(&mut self, now: Instant, reason: EndReason) {
        if self.last_sample.take().is_some() { self.inactive_since = now; }
        let Some(generation) = self.generation.take() else { return };
        self.capture_error = None;
        let Some(buffer) = self.buffer.as_mut() else { return };
        // Drain only this session's detached mapper observations before sealing.
        // Training teardown may delay the idle signal. Bound the final poll
        // window by the last recorded timestamp, never by a delayed save.
        let cutoff = buffer.last_timestamp().and_then(|last| last.checked_add(OBSERVATION_TIMEOUT))
            .map_or(now, |deadline| now.min(deadline));
        let contended = self.queue.take_drops();
        let (dropped, rejected) = if let Some(mut packets) = self.queue.try_packets() {
            let (pending, lost) = packets.drain(Some((generation, 0)), cutoff);
            drop(packets);
            let rejected = pending.into_iter().flatten()
                .filter(|packet| !buffer.append_final_packet(*packet, cutoff)).count() as u64;
            (u64::from(lost), rejected)
        } else {
            self.queue.reset.store(true, Ordering::Release);
            buffer.note_loss(LossObservation { reason: LossReason::Contention, domain: 4,
                count: 1, generation: Some(generation), updates: None, captured: None,
                queries: 0, controllers: 0, lower_bound: true });
            (0, 0)
        };
        let omitted = (dropped + rejected).saturating_add(contended);
        buffer.note_observation_omissions(0, omitted, Default::default());
        let rejection = if buffer.truncated() { LossReason::BufferExhaustion } else { LossReason::Invalid };
        for (count, reason) in [(dropped, LossReason::QueueOverflow), (contended, LossReason::Contention), (rejected, rejection)] {
            if count == 0 { continue; }
            buffer.note_loss(LossObservation {
                reason, domain: 4, count, generation: Some(generation), updates: None, captured: None,
                queries: 0, controllers: count.min(u32::MAX as u64) as u32, lower_bound: false,
            });
        }
        let _ = buffer.finish(reason);
    }

    pub(super) fn result(&mut self, result: MatchResult) {
        // Never attach a later match's result to an older pending recording.
        if self.skipped_generation.is_none() && (self.generation.is_some() || self.pending()) {
            if let Some(buffer) = self.buffer.as_mut() { buffer.set_result(result); }
        }
    }

    pub(super) fn ended(&mut self, now: Instant) {
        self.end(now, EndReason::Ended);
        if self.pending() && self.skipped_generation.is_none() {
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
        self.take_ready_job(now, active, STREAM.load(Ordering::Acquire))
    }

    fn take_ready_job(&mut self, now: Instant, active: bool, streaming: bool) -> Option<Recording> {
        if self.writing_quality.is_some() || self.retry_after.is_some_and(|deadline| now < deadline) {
            return None;
        }
        let idle = !active && !self.phase_active
            && now.saturating_duration_since(self.inactive_since) >= SAVE_GRACE;
        if !(idle || streaming && !self.queued.is_empty()) {
            return None;
        }
        // Only a sealed chunk may be handed off while the match is active.
        let (mut buffer, quality) = if let Some(job) = self.queued.pop_front() {
            job
        } else {
            if !self.pending() { return None; }
            let quality = self.match_quality()?;
            // Ready-Go can clear several seconds before the results screen.
            // Keep only the final buffer available for a late native winner.
            if quality.end_reason == Some(EndReason::Interrupted)
                && quality.exit_counter.is_some()
                && now.saturating_duration_since(self.inactive_since) < Duration::from_secs(8)
            {
                return None;
            }
            self.quality = Some(quality);
            let buffer = std::mem::replace(&mut self.buffer, self.spares.pop())?;
            (buffer, quality)
        };
        seal_quality(&mut buffer, quality);
        self.writing_quality = Some(quality);
        Some(buffer)
    }

    pub(super) fn complete(&mut self, mut buffer: Recording, outcome: Result<(), SaveError>) {
        let Some(quality) = self.writing_quality.take() else { return };
        match outcome {
            Ok(()) => {
                if quality.end_reason != Some(EndReason::Continued) {
                    self.saved = self.saved.saturating_add(1);
                }
                self.retry_after = None;
                self.last_error = None;
                self.last_os_error = None;
                buffer.reset();
                return self.recycle(buffer);
            }
            Err(SaveError::LostPrefix) => {
                self.failed = self.failed.saturating_add(1);
                self.incomplete_generation = Some(quality.generation);
                self.last_error = None;
                self.last_os_error = None;
                self.retry_after = None;
                buffer.reset();
                return self.recycle(buffer);
            }
            Err(SaveError::Active) => {}
            Err(SaveError::Io(error)) => {
                self.failed = self.failed.saturating_add(1);
                self.last_error = Some(error.kind());
                self.last_os_error = error.raw_os_error();
                self.retry_after = Some(Instant::now() + Duration::from_secs(5));
            }
        }
        if self.buffer.is_none() {
            self.buffer = Some(buffer);
        } else {
            self.queued.push_front((buffer, quality));
        }
    }

    fn recycle(&mut self, buffer: Recording) {
        if self.buffer.is_none() {
            self.buffer = Some(buffer);
        } else {
            self.spares.push(buffer);
        }
    }

    fn match_quality(&self) -> Option<MatchQuality> {
        let mut quality = self.quality?;
        if let Some(buffer) = self.buffer.as_ref().filter(|b| b.generation() == Some(quality.generation)) {
            quality.duration = buffer.captured_duration();
            quality.used_bytes = buffer.as_bytes().len();
            quality.capacity = buffer.payload_limit();
            quality.metrics = buffer.metrics();
            quality.end_reason = buffer.finish_reason();
        }
        Some(quality)
    }

    pub(super) fn status(&self) -> Status {
        let pending = self.pending();
        let waiting = pending || !self.queued.is_empty();
        let quality = self.match_quality().map(|q| q.including_previous(self.previous_parts));
        Status {
            last_filename: self.last_filename.clone(), busy: false, quality,
            enabled: self.buffer.is_some() || self.writing_quality.is_some(),
            recording: self.buffer.as_ref().is_some_and(|buffer| buffer.is_active()),
            pending: waiting || self.writing_quality.is_some() || self.staged != 0, saved: self.saved,
            pending_parts: self.staged + self.queued.len() + usize::from(pending) + usize::from(self.writing_quality.is_some()),
            free_buffers: self.spares.len(),
            failed: self.failed, skipped: self.skipped, incomplete_generation: self.incomplete_generation,
            waiting_for_idle: self.phase_active && waiting
                && (self.queued.is_empty() || !STREAM.load(Ordering::Acquire)),
            last_error: self.last_error, last_os_error: self.last_os_error,
            samples: self.samples,
            records: quality.map_or(0, |q| q.metrics.records),
            startup_error: None, capture_error: self.capture_error }
    }
}

pub fn phase(active: bool) {
    if !active { super::objects::clear(); }
    if let Some(service) = SERVICE.get() {
        service.publish_event(if active { ACTIVE } else { exit_event(IDLE) });
    }
}

pub(super) fn unread_tail(generation: u64, first: u64, last: u64) {
    if let Some(service) = SERVICE.get() {
        service.defer(DeferredLoss::Unread { generation, first, last });
    }
}

// Copy only counts. No borrowed samples or controller packets outlive the poll.
enum DeferredLoss {
    Unread { generation: u64, first: u64, last: u64 },
    Contended {
        generation: u64,
        update: u64,
        domain: u8,
        queries: u64,
        controllers: u64,
        geometry: u64,
        coverage: Coverage,
        geometry_coverage: GeometryCoverage,
    },
}
// One sealed part can be in flight. A preempted writer can delay the
// exchange of that part, but never holds the active capture lock.
#[derive(Default)]
struct Transfer {
    job: Option<(Recording, MatchQuality)>,
    done: Option<(Recording, Result<Arc<str>, SaveError>)>,
    recycled: Option<Recording>,
    outstanding: usize,
    saved: u64,
    failed: u64,
    incomplete_generation: Option<u64>,
    last_filename: Option<Arc<str>>,
    last_error: Option<std::io::Error>,
}

struct Service {
    lifecycle: AtomicU64,
    transfer: Mutex<Transfer>,
    report: Mutex<Status>,
    queue: Arc<PacketQueue>,
    state: Mutex<State>,
    losses: [Mutex<Option<DeferredLoss>>; 8],
    has_losses: AtomicBool,
    unlocated: AtomicU64,
}
impl Service {
    fn new(state: State) -> Self {
        Self {
            lifecycle: AtomicU64::new(ACTIVE),
            transfer: Mutex::new(Transfer::default()),
            report: Mutex::new(state.status()),
            queue: Arc::clone(&state.queue),
            state: Mutex::new(state),
            losses: Default::default(),
            has_losses: AtomicBool::new(false),
            unlocated: AtomicU64::new(0),
        }
    }

    // Keep terminal facts until a lock holder consumes them. A newer active
    // phase prevents premature finalization while earlier events are queued.
    fn publish_event(&self, event: u64) {
        if event == ACTIVE {
            self.lifecycle.fetch_or(ACTIVE, Ordering::AcqRel);
            return;
        }
        let mut old = self.lifecycle.load(Ordering::Acquire);
        loop {
            // Each verified mask already includes ties. Never combine results.
            let mut next = old;
            if event & WINNERS != 0 { next &= !WINNERS; }
            if event & IDLE != 0 && old & ACTIVE != 0 {
                next = (next & !ACTIVE) | WAS_ACTIVE;
            }
            // A later result can arrive after the counter reset. Keep the first boundary.
            let incoming = if old & IDLE != 0 { event & (EXIT_COUNTER - 1) } else { event };
            match self.lifecycle.compare_exchange_weak(old, next | incoming, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return,
                Err(current) => old = current,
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

    fn publish_status(&self, state: &State) {
        if let Ok(mut report) = self.report.try_lock() { *report = state.status(); }
    }

    fn refresh_state(&self, state: &mut State) {
        self.collect_save(state);
        self.apply_events(state);
        self.drain(state);
    }

    fn collect_save(&self, state: &mut State) {
        let Ok(mut slot) = self.transfer.try_lock() else { return };
        if let Some(buffer) = slot.recycled.take() {
            state.writing_quality = None;
            state.recycle(buffer);
        }
        if let Some((buffer, outcome)) = slot.done.take() {
            let result = outcome.map(|name| {
                if buffer.finish_reason() != Some(EndReason::Continued) { state.last_filename = Some(name); }
            });
            state.complete(buffer, result);
        }
        state.saved += std::mem::take(&mut slot.saved);
        state.failed += std::mem::take(&mut slot.failed);
        state.staged = slot.outstanding;
        if let Some(generation) = slot.incomplete_generation.take() {
            state.incomplete_generation = Some(generation);
            state.last_error = None;
            state.last_os_error = None;
        }
        if let Some(name) = slot.last_filename.take() {
            state.last_filename = Some(name);
            state.last_error = None;
            state.last_os_error = None;
        }
        if let Some(error) = slot.last_error.take() {
            state.last_error = Some(error.kind());
            state.last_os_error = error.raw_os_error();
        }
    }

    fn offer_part(&self, state: &mut State, now: Instant) {
        if state.queued.is_empty() || state.writing_quality.is_some() { return; }
        let Ok(mut slot) = self.transfer.try_lock() else { return };
        if let Some(buffer) = state.take_ready_job(now, true, true) {
            slot.job = Some((buffer, state.writing_quality.expect("sealed part")));
        }
    }

    fn next_save(&self) -> Option<(Recording, MatchQuality)> {
        if let Some(job) = self.transfer.try_lock().ok()?.job.take() { return Some(job); }
        self.service_idle(true)
    }

    // A blocked packer still owns a sealed part. Process teardown and SD
    // failures while it waits, without taking another part or locking in play.
    fn service_idle(&self, take_job: bool) -> Option<(Recording, MatchQuality)> {
        if self.lifecycle.load(Ordering::Acquire) & ACTIVE != 0 { return None; }
        let mut state = self.state.try_lock().ok()?;
        if self.lifecycle.load(Ordering::Acquire) & ACTIVE != 0 { return None; }
        self.refresh_state(&mut state);
        let now = Instant::now();
        state.timeout(now);
        let job = if take_job {
            state.take_job(now, self.active()).map(|b| (b, state.writing_quality.expect("sealed part")))
        } else { None };
        self.publish_status(&state);
        job
    }

    fn apply_events(&self, state: &mut State) {
        let events = self.lifecycle.fetch_and(ACTIVE, Ordering::AcqRel);
        let now = Instant::now();
        if events & !ACTIVE != 0 { self.drain(state); }
        if events & WINNERS != 0 {
            state.result(MatchResult { winners: (events & WINNERS) as u8 });
        }
        if events & WAS_ACTIVE != 0 { state.phase_active = true; }
        if events & EXIT_COUNTER != 0 && state.generation.is_some() {
            if let Some(quality) = state.quality.as_mut() {
                quality.exit_counter = Some((events >> EXIT_SHIFT) as u32);
            }
        }
        if events & ENDED != 0 {
            state.ended(now);
        } else if events & IDLE != 0 {
            state.phase(false, now);
        } else if events & INTERRUPTED != 0 {
            state.end(now, EndReason::Interrupted);
        }
        if events & ACTIVE != 0 { state.phase(true, now); }
    }

    fn contend(&self, sample: &MatchSample, batch: Option<Details<'_>>) {
        CONTENDED_SAMPLES.fetch_add(1, Ordering::Relaxed);
        let Details { queries, controllers, coverage, geometry, geometry_coverage } = batch.unwrap_or_default();
        let has_geometry = !geometry.is_empty() || geometry_coverage.dropped != 0 || geometry_coverage.unavailable != 0;
        let domain = if batch.is_none() { 1 } else if has_geometry { 2 | 4 | 8 } else { 2 | 4 };
        self.defer(DeferredLoss::Contended {
            generation: sample.generation, update: sample.update, domain,
            queries: queries.len() as u64, controllers: controllers.len() as u64,
            geometry: geometry.len() as u64, coverage, geometry_coverage,
        });
    }

    fn defer(&self, loss: DeferredLoss) {
        // Independent, bounded slots let concurrent producers skip busy entries.
        for slot in &self.losses {
            let Ok(mut entry) = slot.try_lock() else { continue };
            if entry.is_some() { continue; }
            *entry = Some(loss);
            drop(entry);
            self.has_losses.store(true, Ordering::Release);
            return;
        }
        self.unlocated.fetch_add(1, Ordering::Relaxed);
        self.has_losses.store(true, Ordering::Release);
    }

    fn drain(&self, state: &mut State) {
        if !self.has_losses.load(Ordering::Acquire) { return; }
        let Some(buffer) = state.buffer.as_mut() else { return };
        let Some(generation) = buffer.generation() else { return };
        self.has_losses.swap(false, Ordering::AcqRel);
        for slot in &self.losses {
            let Ok(mut entry) = slot.try_lock() else {
                self.has_losses.store(true, Ordering::Release);
                continue;
            };
            let Some(loss) = entry.take() else { continue };
            drop(entry);
            if let DeferredLoss::Unread { generation: source, first, last } = loss {
                if source != generation || first > last { continue; }
                let count = (last - first).saturating_add(1);
                buffer.note_omissions(count);
                buffer.note_loss(LossObservation {
                    reason: LossReason::UpdateDiscontinuity, domain: 1, count,
                    generation: Some(source), updates: Some((first, last)), captured: None,
                    queries: 0, controllers: 0, lower_bound: false,
                });
                state.skipped = state.skipped.saturating_add(count);
                continue;
            }
            let DeferredLoss::Contended { generation: source, update, queries, controllers, geometry,
                domain, coverage, geometry_coverage } = loss else { continue };
            if source != generation { continue; }
            if domain != 1 {
                buffer.note_omissions(1);
            } else if state.last_observed_update.is_none_or(|last| update > last)
                && !state.counted_contention.contains(&Some(update)) {
                buffer.note_omissions(1);
                if let Some(entry) = state.counted_contention.iter_mut().find(|entry| entry.is_none()) {
                    *entry = Some(update);
                }
            }
            buffer.note_observation_omissions(queries, controllers, coverage);
            buffer.note_loss(LossObservation {
                reason: LossReason::Contention, domain, count: (queries + controllers + geometry).max(1),
                generation: Some(generation), updates: Some((update, update)), captured: None,
                queries: queries.min(u32::MAX as u64) as u32, controllers: controllers.min(u32::MAX as u64) as u32,
                lower_bound: false,
            });
            buffer.note_coverage_loss(generation, coverage);
            buffer.note_geometry_loss(generation, geometry_coverage);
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
    pub pending_parts: usize,
    pub free_buffers: usize,
    pub last_filename: Option<Arc<str>>,
    pub busy: bool,
    pub quality: Option<MatchQuality>,
    pub enabled: bool,
    pub recording: bool,
    pub pending: bool,
    pub saved: u64,
    pub failed: u64,
    pub incomplete_generation: Option<u64>,
    pub skipped: u64,
    pub waiting_for_idle: bool,
    pub last_error: Option<std::io::ErrorKind>,
    pub last_os_error: Option<i32>,
    pub samples: u64,
    pub records: u64,
    pub startup_error: Option<&'static str>,
    pub capture_error: Option<&'static str>,
}

// The total payload budget includes the active, queued and writing buffers.
// Preallocate both queues at installation. The callback only transfers
// ownership, and a failed save goes back ahead of all later parts.
const MAX_BUFFERS: usize = 6;
const STREAM_PART_BYTES: usize = 2 * 1024 * 1024;

fn backlog_bytes(max_mib: u32) -> usize {
    max_mib as usize * 1024 * 1024 - 4 * STREAM_PART_BYTES
}

fn configured_buffers(max_mib: u32, streaming: bool) -> Result<(Recording, Vec<Recording>), RecordingError> {
    if !(1..=24).contains(&max_mib) { return Err(RecordingError::InvalidLimit); }
    let count = if streaming { (max_mib as usize / 4).clamp(2, MAX_BUFFERS) } else { 2 };
    let limit = max_mib as usize * 1024 * 1024 / count;
    allocate_buffers(count, limit)
}

fn allocate_buffers(count: usize, limit: usize) -> Result<(Recording, Vec<Recording>), RecordingError> {
    let mut spares = Vec::with_capacity(count - 1);
    for _ in 1..count { spares.push(Recording::new(limit)?); }
    Ok((Recording::new(limit)?, spares))
}

pub fn install(enabled: bool, max_mib: u32) {
    if !enabled || SERVICE.get().is_some() { return; }
    let streaming = STREAM.load(Ordering::Acquire);
    // For larger streaming budgets split the existing reservation between
    // three capture buffers, one readback source and the packed queue.
    let pipeline = streaming && (12..=24).contains(&max_mib);
    // Keep more of the same budget in compressed storage during SD stalls.
    let buffers = if pipeline {
        allocate_buffers(3, STREAM_PART_BYTES)
    } else {
        configured_buffers(max_mib, streaming)
    };
    let Ok((buffer, spares)) = buffers else {
        STARTUP_FAILURE.store(1, Ordering::Release);
        return;
    };
    let mut state = State::new(buffer, Instant::now());
    state.spares = spares;
    let service = Service::new(state);
    if SERVICE.set(service).is_err() { return; }
    let started = if pipeline {
        start_pipeline(backlog_bytes(max_mib), STREAM_PART_BYTES)
    } else {
        start_writer(writer)
    };
    if !started {
        STARTUP_FAILURE.store(2, Ordering::Release);
        if let Some(service) = SERVICE.get() {
            if let Ok(mut state) = service.state.lock() { state.buffer = None; state.spares.clear(); }
        }
    }
}

pub(crate) fn enabled() -> bool { SERVICE.get().is_some() && STARTUP_FAILURE.load(Ordering::Relaxed) == 0 }

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CaptureAction {
    RetryOpening,
    Enrich,
    Retry,
    Backpressure,
    Suspended,
}

impl State {
    pub(super) fn capture_action(&self, sample: &MatchSample) -> CaptureAction {
        let buffer = self.buffer.as_ref().filter(|b| b.generation() == Some(sample.generation));
        if self.skipped_generation == Some(sample.generation) || buffer.is_some_and(Recording::truncated) {
            // The dropped tick was counted. Only a future tick can use a returned spare.
            return if STREAM.load(Ordering::Acquire) { CaptureAction::Backpressure } else { CaptureAction::Suspended };
        }
        if buffer.is_some_and(Recording::is_active) && self.last_observed_update == Some(sample.update)
            && self.capture_error.is_none()
        {
            CaptureAction::Enrich
        } else {
            CaptureAction::Retry
        }
    }
}

pub(super) fn observe(sample: MatchSample, objects: &[super::sampling::ObjectSample],
    from_mapper: bool, tick: Option<u32>, observed: Option<u32>) -> CaptureAction {
    let Some(service) = SERVICE.get() else { return CaptureAction::Retry; };
    service.publish_event(ACTIVE);
    let Ok(mut state) = service.state.try_lock() else {
        service.contend(&sample, None);
        return if sample.update == 1 && observed == Some(0) {
            CaptureAction::RetryOpening
        } else {
            CaptureAction::Retry
        };
    };
    service.refresh_state(&mut state);
    let streaming = STREAM.load(Ordering::Acquire);
    let now = Instant::now();
    let (opening, expired) = if sample.update == 1 {
        super::controller_capture::take_opening(observed, sample.captured)
    } else { (None, 0) };
    state.opening = opening;
    state.observe_objects(sample, now, objects, from_mapper, streaming);
    if streaming { service.offer_part(&mut state, now); }
    service.drain(&mut state);
    let action = state.capture_action(&sample);
    if action == CaptureAction::Enrich {
        if expired != 0 {
            if let Some(buffer) = state.buffer.as_mut() {
                buffer.note_observation_omissions(0, expired, Default::default());
            }
        }
        state.record_tick(tick);
        if let (None, Some(raw), Some(buffer)) = (tick, observed, state.buffer.as_mut()) {
            buffer.record_raw_tick(raw);
        }
    } else {
        service.publish_status(&state);
    }
    action
}

/// Attach only copied lease observations; contention is an explicit callback omission.
pub(crate) fn enrich(sample: MatchSample, queries: &[QueryObservation], controllers: &[ControllerObservation], coverage: Coverage,
    geometry: &[GeometryObservation], geometry_coverage: GeometryCoverage) {
    let Some(service) = SERVICE.get() else { return; };
    let batch = Details { queries, controllers, coverage, geometry, geometry_coverage };
    let Ok(mut state) = service.state.try_lock() else {
        service.contend(&sample, Some(batch));
        return;
    };
    service.drain(&mut state);
    enrich_state(&mut state, sample, batch);
    service.publish_status(&state);
}

fn enrich_state(state: &mut State, sample: MatchSample, batch: Details<'_>) {
    let mut coverage = batch.coverage;
    let Some(buffer) = state.buffer.as_mut() else { return; };
    // Never charge a newer match's observations to a previous pending recording.
    if buffer.generation() != Some(sample.generation) { return; }
    let empty = ControllerObservation {
        detached: false, mapped_captured: None, index: 0, object: 0, update: sample.update,
        captured: sample.captured, current: false, physical: None, mapped: None,
    };
    let mut combined = [empty; CONTROLLER_LIMIT];
    let mut len = 0;
    if let Some(opening) = state.opening.take() {
        for report in opening.into_iter().flatten() {
            combined[len] = report;
            len += 1;
        }
    }
    let opening_count = len;
    // Already copied mapper packets carry their own generation. A boundary
    // crossing can revoke the live fence after the matching base was accepted.
    let fence = Some((sample.generation, 0));
    let mut count_drops = |count| coverage.controller_dropped = coverage.controller_dropped.saturating_add(count);
    if let Some(mut packets) = state.queue.try_packets() {
        let now = Instant::now();
        let (packets, dropped) = packets.drain(fence, now);
        count_drops(dropped);
        for packet in packets.into_iter().flatten() {
            if len < combined.len() && buffer.accepts_local_packet(&packet, now) {
                combined[len] = packet; len += 1;
            } else { count_drops(1); }
        }
    }
    count_drops(state.queue.take_drops().min(u32::MAX as u64) as u32);
    // The detached packet owns exact pre/post timestamps. Do not overwrite it
    // with assistance-path observations taken later in the same mapper poll.
    for controller in batch.controllers {
        if !combined[..len].iter().any(|packet| packet.index == controller.index) {
            if len < combined.len() { combined[len] = *controller; len += 1; }
            else { count_drops(1); }
        }
    }
    if len != 0 { coverage.scope |= 2; }
    let batch = Details { controllers: &combined[..len], coverage, ..batch };
    if buffer.details_attached(sample.generation, sample.update) && batch.is_empty() {
        return;
    }
    match buffer.attach_batch_with_policy(sample.generation, sample.update, batch,
        STREAM.load(Ordering::Acquire), opening_count) {
        Ok(AppendOutcome::Truncated) => state.capture_error = Some("recording full"),
        Ok(_) => {}
        Err(error) => {
            let reason = loss_reason(&error, buffer.truncated());
            let timestamps_valid = !matches!(error, RecordingError::TimestampOutOfOrder);
            // Validation is atomic. A bad auxiliary read must not discard a
            // separately valid controller timeline already drained from the queue.
            let mut rejected = batch;
            if !batch.controllers.is_empty() && (!batch.queries.is_empty() || !batch.geometry.is_empty())
                && buffer.controls_fit(batch.controllers) {
                let controls = Details {
                    controllers: batch.controllers,
                    coverage: Coverage { scope: 2, ..Default::default() },
                    ..Default::default()
                };
                if matches!(buffer.attach_batch_with_policy(sample.generation, sample.update, controls, false, opening_count),
                    Ok(AppendOutcome::Recorded)) {
                    rejected.controllers = &[];
                }
            }
            buffer.reject_details(sample.generation, sample.update, rejected, reason, timestamps_valid);
        }
    }
}

pub fn ended(result: Option<MatchResult>) {
    super::objects::clear();
    if let Some(service) = SERVICE.get() {
        service.publish_event(exit_event(ENDED | IDLE | result.map_or(0, |result| u64::from(result.winners))));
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
    let Ok(report) = service.report.try_lock() else { return Status { enabled: true, busy: true, ..Status::default() }; };
    let mut status = report.clone();
    status.skipped = status.skipped.saturating_add(CONTENDED_SAMPLES.load(Ordering::Relaxed));
    status
}

// Allow only our two workers to migrate between the cores the OS grants
// this process. Use the same SDK affinity call as Skyline's thread backend.
fn schedule_worker(pack: bool) {
    #[cfg(not(test))]
    unsafe {
        use nnsdk::nn::os;
        unsafe extern "C" {
            #[link_name = "_ZN2nn2os17SetThreadCoreMaskEPNS0_10ThreadTypeEim"]
            fn set_thread_core_mask(thread: *mut os::ThreadType, ideal: i32, mask: u64);
        }
        let worker = os::GetCurrentThread();
        let mask = os::GetThreadAvailableCoreMask();
        if mask.count_ones() > 1 {
            let ideal = if pack { 63 - mask.leading_zeros() } else { mask.trailing_zeros() };
            set_thread_core_mask(worker, ideal as i32, mask);
        }
        if os::GetThreadPriority(worker) > 16 {
            os::ChangeThreadPriority(worker, 16);
        }
    }
    #[cfg(test)]
    let _ = pack;
}

// Only background threads touch the packed queue. Backpressure leaves
// the original sealed part with the producer until the writer frees space.
fn start_writer(writer: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name("kirby-battle-save".into())
        .stack_size(512 * 1024).spawn(writer).is_ok()
}

fn start_pipeline(capacity: usize, part_size: usize) -> bool {
    let Ok(queue) = Backlog::new(capacity) else { return false; };
    let mut output = Vec::new();
    if output.try_reserve_exact(part_size).is_err() { return false; }
    let backlog = Arc::new(Mutex::new(queue));
    let consumer = Arc::clone(&backlog);
    if !start_writer(move || write_backlog(consumer, output)) { return false; }
    std::thread::Builder::new().name("kirby-battle-pack".into())
        .stack_size(128 * 1024).spawn(move || stage_parts(backlog)).is_ok()
}

fn stage_parts(backlog: Arc<Mutex<Backlog>>) {
    schedule_worker(true);
    let Some(service) = SERVICE.get() else { return };
    loop {
        let Some((mut buffer, quality)) = service.next_save() else {
            std::thread::sleep(Duration::from_millis(8));
            continue;
        };
        let mut blocked_at = None;
        loop {
            let Ok(mut queue) = backlog.lock() else { return };
            // Only the consumer can free space. Don't recompress a multi-MiB
            // part under the queue lock while an SD retry is in progress.
            if blocked_at != Some(queue.len()) && queue.push(buffer.as_bytes(), quality) {
                buffer.reset();
                let Ok(mut slot) = service.transfer.lock() else { return };
                slot.outstanding += 1;
                slot.recycled = Some(buffer);
                break;
            }
            blocked_at = Some(queue.len());
            drop(queue);
            let _ = service.service_idle(false);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn write_backlog(backlog: Arc<Mutex<Backlog>>, mut bytes: Vec<u8>) {
    schedule_worker(false);
    let Some(service) = SERVICE.get() else { return };
    let mut output = MatchWriter::default();
    loop {
        let Ok(mut queue) = backlog.lock() else { return };
        let job = queue.pop(&mut bytes);
        drop(queue);
        let Some(quality) = job else {
            if Arc::strong_count(&backlog) == 1 { return; }
            std::thread::sleep(Duration::from_millis(12));
            continue;
        };
        loop {
            let outcome = output.save(&bytes, quality);
            let Ok(mut slot) = service.transfer.lock() else { return };
            match outcome {
                Ok(name) => {
                    slot.outstanding -= 1;
                    if quality.end_reason != Some(EndReason::Continued) {
                        slot.saved += 1;
                        slot.last_filename = Some(name);
                    }
                    slot.last_error = None;
                    break;
                }
                Err(SaveError::Io(error)) => {
                    slot.failed += 1;
                    slot.last_error = Some(error);
                }
                Err(SaveError::LostPrefix) => {
                    slot.outstanding -= 1;
                    slot.failed += 1;
                    slot.incomplete_generation = Some(quality.generation);
                    slot.last_error = None;
                    break;
                }
                Err(SaveError::Active) => {}
            }
            drop(slot);
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

fn writer() {
    let mut output = MatchWriter::default();
    loop {
        let Some(service) = SERVICE.get() else { return; };
        let Some((buffer, quality)) = service.next_save() else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let outcome = output.save(buffer.as_bytes(), quality);
        let Ok(mut slot) = service.transfer.lock() else { return };
        slot.done = Some((buffer, outcome));
    }
}

#[cfg(test)]
owned_recorder_tests!();

pub(super) enum SaveError { Active, LostPrefix, Io(std::io::Error) }

impl From<std::io::Error> for SaveError {
    fn from(error: std::io::Error) -> Self { Self::Io(error) }
}

#[path = "match_writer.rs"]
mod match_writer;
use match_writer::MatchWriter;

fn seal_quality(buffer: &mut Recording, quality: MatchQuality) {
    buffer.set_quality([
        1, quality.skipped_ticks.saturating_sub(quality.seam_skipped_ticks), quality.stale, quality.duplicate_updates,
        quality.out_of_order, quality.incomplete_fighters, quality.unresolved_roster_entries,
        quality.missing_roster_observations, quality.missing_stage_observations,
        quality.fighter_callback_observations, quality.longest_interval_us,
        quality.metrics.omitted_queries, quality.metrics.omitted_controllers,
        quality.metrics.omitted_unavailable_queries, 1,
        quality.exit_counter.map_or(0, |counter| (1 << 32) | u64::from(counter)),
    ]);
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
    save_files(directory, bytes, None, &mut Vec::new(), active, stamp).map(|_| ())
}

pub(super) fn save_files(directory: &str, bytes: &[u8], details: Option<MatchQuality>,
    unfinished: &mut Vec<String>, active: impl Fn() -> bool, stamp: Duration) -> Result<Arc<str>, SaveError> {
    let idle = || if active() { Err(SaveError::Active) } else { Ok(()) };
    idle()?;
    fs::create_dir_all(directory)?;
    let descriptor = details.map(|q| {
        let stage = q.stage.map_or_else(|| "unknown".to_owned(), |id| id.to_string());
        let seconds = q.duration.as_secs();
        let end = match q.end_reason {
            Some(EndReason::Ended) => "ended",
            Some(EndReason::Interrupted) => "interrupted",
            Some(EndReason::Shutdown) => "shutdown",
            Some(EndReason::Gap) => "gap",
            Some(EndReason::Truncated) => "buffer-full",
            Some(EndReason::Continued) => "continued",
            None => "unfinished",
        };
        format!("_match-{}_stage-{stage}_{}m{:02}s_{end}", q.generation, seconds / 60, seconds % 60)
    }).unwrap_or_default();
    let (path, temporary, file) = reserve(directory, &descriptor, stamp, unfinished, idle)?;
    write_verified(file, &temporary, 0, &[], bytes, idle)?;
    if filesystem::exists(&path)? {
        return Err(SaveError::Io(std::io::ErrorKind::AlreadyExists.into()));
    }
    idle()?;
    fs::rename(&temporary, &path)?;
    unfinished.pop();
    Ok(Arc::from(path.rsplit('/').next().unwrap_or(&path)))
}

fn reserve(directory: &str, descriptor: &str, stamp: Duration, unfinished: &mut Vec<String>,
    idle: impl Fn() -> Result<(), SaveError>) -> Result<(String, String, fs::File), SaveError> {
    // Only clean failed reservations from this writer, never an active stream prefix.
    for index in (0..unfinished.len()).rev() {
        idle()?;
        if let Err(error) = fs::remove_file(&unfinished[index]) {
            if !filesystem::is_not_found(&error) { continue; }
        }
        unfinished.swap_remove(index);
    }
    if unfinished.len() >= 16 { unfinished.remove(0); }
    let mut attempt = 0u64;
    loop {
        idle()?;
        let date = filename(stamp, attempt > 0);
        let stem = date.trim_end_matches(".bin");
        let suffix = if attempt < 2 { String::new() } else { format!("_{attempt}") };
        let path = format!("{directory}/{stem}{descriptor}{suffix}.bin");
        let temporary = format!("{path}.tmp");
        attempt += 1;
        // Reserve this stem before checking its completed files. A concurrent
        // writer can publish and release its reservation between attempts.
        // Skyline requires create even when exclusive creation is requested.
        let file = match OpenOptions::new().write(true).truncate(false).create(true).create_new(true).open(&temporary) {
            Ok(file) => file,
            Err(error) if filesystem::already_exists(&error) => continue,
            Err(error) => return Err(SaveError::Io(error)),
        };
        unfinished.push(temporary.clone());
        if !filesystem::exists(&path)? {
            return Ok((path, temporary, file));
        }
        drop(file);
        idle()?;
        fs::remove_file(temporary)?;
        unfinished.pop();
    }
}

fn write_verified(mut file: fs::File, temporary: &str, offset: u64, prefix: &[u8], bytes: &[u8],
    idle: impl Fn() -> Result<(), SaveError>) -> Result<(), SaveError> {
    idle()?;
    // Skyline's filesystem rejects writes beyond EOF, unlike the host filesystem.
    let end = offset + prefix.len() as u64 + bytes.len() as u64;
    if file.metadata()?.len() < offset { return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into()); }
    file.set_len(end)?;
    if offset != 0 { file.seek(SeekFrom::Start(offset))?; }
    if !prefix.is_empty() { file.write_all(prefix)?; }
    for chunk in bytes.chunks(WRITE_BLOCK) {
        idle()?;
        file.write_all(chunk)?;
    }
    idle()?;
    file.flush()?;
    idle()?;
    file.sync_all()?;
    drop(file);
    idle()?;
    let mut verification = fs::File::open(temporary)?;
    if verification.metadata()?.len() != end {
        return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "Battle log length mismatch")));
    }
    let mut scratch = [0u8; VERIFY_BLOCK];
    if offset != 0 { verification.seek(SeekFrom::Start(offset))?; }
    for expected in prefix.chunks(scratch.len()).chain(bytes.chunks(scratch.len())) {
        idle()?;
        verification.read_exact(&mut scratch[..expected.len()])?;
        if &scratch[..expected.len()] != expected {
            return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, "Battle log verification failed")));
        }
    }
    drop(verification);
    idle()?;
    Ok(())
}
