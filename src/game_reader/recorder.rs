//! Bounded callback recording; the writer receives copied bytes, never game pointers.
use super::{recording::{EndReason, Recording, LossObservation, LossReason, RecordingError}, sampling::MatchSample};
use std::{
    fs::{self, OpenOptions}, io::{Read, Write},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LOG_DIRECTORY: &str = "sd:/ultimate/kirby_assist/battle_logs";
const OBSERVATION_TIMEOUT: Duration = Duration::from_millis(250);
const SAVE_GRACE: Duration = Duration::from_millis(500);
static SERVICE: OnceLock<Service> = OnceLock::new();
// Unknown/silent observations never clear activity; only phase() authorizes saving.
static ACTIVE: AtomicBool = AtomicBool::new(true);
static STARTUP_FAILURE: AtomicU64 = AtomicU64::new(0);
static CONTENDED_SAMPLES: AtomicU64 = AtomicU64::new(0);

fn loss_reason(error: &RecordingError, truncated: bool) -> LossReason {
    match error {
        RecordingError::StaleSample => LossReason::Stale,
        RecordingError::Inactive if truncated => LossReason::BufferExhaustion,
        _ => LossReason::Invalid,
    }
}

pub(super) struct State {
    buffer: Option<Recording>,
    last_observed_update: Option<u64>,
    pending: bool,
    generation: Option<u64>,
    skipped_generation: Option<u64>,
    writing: bool,
    last_sample: Option<Instant>,
    inactive_since: Instant,
    phase_active: bool,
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
            buffer: Some(buffer), last_observed_update: None,
            pending: false, generation: None, skipped_generation: None, writing: false,
            last_sample: None, inactive_since: now, phase_active: true,
            saved: 0, failed: 0, skipped: 0, retry_after: None,
            last_error: None, last_os_error: None, samples: 0, capture_error: None,
            counted_contention: [None; 8],
        }
    }

    pub(super) fn observe(&mut self, sample: MatchSample, now: Instant) {
        self.observe_objects(sample, now, &[]);
    }

    pub(super) fn observe_objects(&mut self, sample: MatchSample, now: Instant, objects: &[super::sampling::ObjectSample]) {
        if self.generation.is_some_and(|generation| generation != sample.generation) {
            self.end(now, EndReason::Interrupted);
        }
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
        if self.pending || self.buffer.is_none() || self.skipped_generation == Some(sample.generation) {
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
        // A finalized full buffer retains its session until an actual end; it
        // must not be recycled by subsequent callbacks from that same match.
        match buffer.append_with_objects(&sample, objects) {
            Ok(_) => {
                self.capture_error = None;
                if let Some(previous) = previous_update {
                    if sample.update > previous.saturating_add(1) {
                        buffer.sample_loss(&sample, LossReason::UpdateDiscontinuity, sample.update - previous - 1,
                            Some((previous + 1, sample.update - 1)), false, 0, 0);
                    }
                }
            },
            Err(error) => {
                self.capture_error = Some(match error {
                    super::recording::RecordingError::StaleSample => "stale sample",
                    super::recording::RecordingError::GenerationChanged => "match generation changed",
                    super::recording::RecordingError::TimestampOutOfOrder => "timestamp out of order",
                    super::recording::RecordingError::UpdateOutOfOrder => "sample update out of order",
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

    pub(super) fn end(&mut self, now: Instant, reason: EndReason) {
        if self.last_sample.take().is_some() { self.inactive_since = now; }
        if self.generation.take().is_some() {
            if let Some(buffer) = self.buffer.as_mut() {
                let _ = buffer.finish(reason);
                self.pending = true;
            }
        }
    }

    pub(super) fn result(&mut self, result: super::recording::MatchResult) {
        // Never attach a later match's result to an older pending recording.
        if self.skipped_generation.is_none() && !self.writing {
            if let Some(buffer) = self.buffer.as_mut() { buffer.set_result(result); }
        }
    }

    pub(super) fn ended(&mut self, now: Instant) {
        self.end(now, EndReason::Ended);
        if self.pending {
            if let Some(buffer) = self.buffer.as_mut() { let _ = buffer.finish(EndReason::Ended); }
        }
        self.phase(false, now);
    }

    pub(super) fn phase(&mut self, active: bool, now: Instant) {
        if self.phase_active && !active { self.inactive_since = now; }
        self.phase_active = active;
    }

    pub(super) fn timeout(&mut self, now: Instant) {
        if !self.phase_active && self.last_sample.is_some_and(|seen| now.saturating_duration_since(seen) >= OBSERVATION_TIMEOUT) {
            self.end(now, EndReason::Interrupted);
        }
    }

    pub(super) fn take_job(&mut self, now: Instant, active: bool) -> Option<Recording> {
        if active || self.phase_active || !self.pending || self.writing
            || now.saturating_duration_since(self.inactive_since) < SAVE_GRACE
            || self.retry_after.is_some_and(|deadline| now < deadline) {
            return None;
        }
        let buffer = self.buffer.take()?;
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
        self.pending = retry;
        self.buffer = Some(buffer);
    }

    pub(super) fn status(&self) -> Status {
        Status { enabled: self.buffer.is_some() || self.writing,
            recording: self.buffer.as_ref().is_some_and(|buffer| buffer.is_active()),
            pending: self.pending || self.writing, saved: self.saved,
            failed: self.failed, skipped: self.skipped,
            waiting_for_idle: self.pending && self.phase_active,
            last_error: self.last_error, last_os_error: self.last_os_error,
            samples: self.samples,
            records: self.buffer.as_ref().map_or(0, |buffer| buffer.metrics().records),
            startup_error: None, capture_error: self.capture_error }
    }
}

pub fn phase(active: bool) {
    // Publish activity before taking the lock to block a worker immediately.
    // Publish idle only after updating the grace deadline under the lock.
    if active { ACTIVE.store(true, Ordering::Release); }
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else { return; };
    if !active && ACTIVE.load(Ordering::Acquire) {
        // A previous active callback may have missed this lock. Its atomic
        // publication still requires a fresh idle grace period.
        state.phase_active = true;
    }
    state.phase(active, Instant::now());
    if !active { ACTIVE.store(false, Ordering::Release); }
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
}
impl LossSlot {
    fn new() -> Self {
        Self { state: AtomicU64::new(0), generation: AtomicU64::new(0), update: AtomicU64::new(0),
            queries: AtomicU64::new(0), controllers: AtomicU64::new(0), domain: AtomicU64::new(0),
            query_dropped: AtomicU64::new(0), controller_dropped: AtomicU64::new(0), unavailable: AtomicU64::new(0) }
    }
}
struct Service { state: Mutex<State>, losses: [LossSlot; 8], unlocated: AtomicU64 }
impl Service {
    fn contend(&self, sample: &MatchSample, queries: usize, controllers: usize, domain: u8) {
        self.contend_coverage(sample, queries, controllers, domain, Default::default());
    }
    fn contend_coverage(&self, sample: &MatchSample, queries: usize, controllers: usize, domain: u8,
        coverage: super::recording::Coverage) {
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
                    domain: slot.domain.load(Ordering::Relaxed) as u8, count: 1, generation: Some(generation),
                    updates: Some((update, update)), captured: None,
                    queries: queries.min(u32::MAX as u64) as u32, controllers: controllers.min(u32::MAX as u64) as u32,
                    lower_bound: false });
                buffer.note_coverage_loss(generation, coverage);
            }
            slot.state.store(0, Ordering::Release);
        }
        let unlocated = self.unlocated.swap(0, Ordering::Relaxed);
        if unlocated != 0 {
            // These losses cannot safely be charged to this recording's counters.
            buffer.note_loss(LossObservation { reason: LossReason::Contention, domain: 1 | 2 | 4,
                count: unlocated, generation: None, updates: None, captured: None,
                queries: 0, controllers: 0, lower_bound: true });
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Status {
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

pub fn install(enabled: bool, _max_mib: u32) {
    if !enabled || SERVICE.get().is_some() { return; }
    let Ok(buffer) = Recording::new(super::recording::DEFAULT_PAYLOAD_LIMIT) else {
        STARTUP_FAILURE.store(1, Ordering::Release);
        return;
    };
    let state = State::new(buffer, Instant::now());
    let service = Service { state: Mutex::new(state), losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
    if SERVICE.set(service).is_err() { return; }
    if std::thread::Builder::new().name("kirby-battle-save".into())
        .stack_size(512 * 1024).spawn(writer).is_err()
    {
        STARTUP_FAILURE.store(2, Ordering::Release);
        if let Some(service) = SERVICE.get() {
            if let Ok(mut state) = service.state.lock() { state.buffer = None; }
        }
    }
}

pub(crate) fn enabled() -> bool { SERVICE.get().is_some() && STARTUP_FAILURE.load(Ordering::Relaxed) == 0 }

pub fn observe(sample: MatchSample, objects: &[super::sampling::ObjectSample]) {
    ACTIVE.store(true, Ordering::Release);
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else {
        service.contend(&sample, 0, 0, 1);
        return;
    };
    service.drain(&mut state);
    state.observe_objects(sample, Instant::now(), objects);
    service.drain(&mut state);
}

/// Attach only copied lease observations; contention is an explicit callback omission.
pub(crate) fn enrich(sample: MatchSample, queries: &[super::recording::QueryObservation], controllers: &[super::recording::ControllerObservation], coverage: super::recording::Coverage) {
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else {
        service.contend_coverage(&sample, queries.len(), controllers.len(), 2 | 4, coverage);
        return;
    };
    service.drain(&mut state);
    let Some(buffer) = state.buffer.as_mut() else { return; };
    // Never charge a newer match's observations to a previous pending recording.
    if buffer.generation() != Some(sample.generation) { return; }
    if let Err(error) = buffer.attach_observations(sample.generation, sample.update, queries, controllers, coverage) {
        buffer.note_omissions(1);
        buffer.note_observation_omissions(queries.len() as u64, controllers.len() as u64, coverage);
        let reason = loss_reason(&error, buffer.truncated());
        let updates_match = queries.iter().all(|q| q.update == sample.update)
            && controllers.iter().all(|c| c.update == sample.update);
        buffer.note_loss(LossObservation { reason, domain: 2 | 4, count: 1,
            generation: Some(sample.generation), updates: updates_match.then_some((sample.update, sample.update)),
            captured: if matches!(error, RecordingError::TimestampOutOfOrder) { None }
                else { super::recording::observation_range(queries, controllers) },
            queries: queries.len() as u32, controllers: controllers.len() as u32, lower_bound: false });
        buffer.note_coverage_loss(sample.generation, coverage);
        if reason == LossReason::BufferExhaustion { buffer.note_full_drop(); }
    }
}

pub fn end() {
    finish(EndReason::Interrupted);
}

pub fn result(result: super::recording::MatchResult) {
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else { return; };
    state.result(result);
}

pub fn ended() {
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else { return; };
    service.drain(&mut state);
    state.ended(Instant::now());
    // A verified result authorizes idle even if subsequent scene callbacks stop.
    ACTIVE.store(false, Ordering::Release);
}

fn finish(reason: EndReason) {
    let Some(service) = SERVICE.get() else { return; };
    let Ok(mut state) = service.state.try_lock() else { return; };
    service.drain(&mut state);
    state.end(Instant::now(), reason);
}

pub fn status() -> Status {
    let startup_error = match STARTUP_FAILURE.load(Ordering::Acquire) {
        1 => Some("RAM buffer allocation failed"),
        2 => Some("save worker could not start"),
        _ => None,
    };
    if startup_error.is_some() { return Status { startup_error, ..Status::default() }; }
    let Some(service) = SERVICE.get() else { return Status::default(); };
    let Ok(state) = service.state.try_lock() else { return Status { enabled: true, ..Status::default() }; };
    let mut status = state.status();
    status.skipped = status.skipped.saturating_add(CONTENDED_SAMPLES.load(Ordering::Relaxed));
    status
}

fn writer() {
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let Some(service) = SERVICE.get() else { return; };
        let job = {
            let Ok(mut state) = service.state.try_lock() else { continue; };
            let now = Instant::now();
            service.drain(&mut state);
            state.timeout(now);
            state.take_job(now, ACTIVE.load(Ordering::Acquire))
        };
        let Some(buffer) = job else { continue; };
        let outcome = save(buffer.bytes());
        if let Ok(mut state) = service.state.lock() {
            state.complete(buffer, outcome);
        }
    }
}

#[cfg(test)]
mod loss_tests {
    use super::*;
    fn sample(now: Instant, generation: u64, update: u64) -> MatchSample {
        MatchSample { generation, update, captured: now, local: 1, stage_id: None,
            roster_ids: [None; 16], fighters: [None; 16] }
    }
    #[test]
    fn atomic_contention_retains_update_once_and_never_crosses_generation() {
        let now = Instant::now();
        let service = Service { state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
            losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
        let mut state = service.state.lock().unwrap();
        state.observe(sample(now, 1, 1), now);
        service.contend(&sample(now, 1, 2), 0, 0, 1);
        service.contend(&sample(now, 2, 9), 5, 1, 2 | 4);
        service.drain(&mut state);
        state.observe(sample(now, 1, 3), now);
        state.ended(now);
        let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
        assert_eq!(buffer.metrics().omitted_callbacks, 1);
        assert_eq!(buffer.metrics().omitted_queries, 0);
        assert_eq!(buffer.bytes()[15] & 1, 1);
        let packet = &buffer.bytes()[128..];
        assert_eq!(u16::from_le_bytes(packet[49..51].try_into().unwrap()), 3);
        assert_eq!(u64::from_le_bytes(packet[71..79].try_into().unwrap()), 2);
    }
    #[test]
    fn rejected_and_missing_updates_have_distinct_ranges_without_inferred_times() {
        let now = Instant::now();
        let mut state = State::new(Recording::new(4096).unwrap(), now);
        state.observe(sample(now, 1, 1), now);
        state.observe(sample(now, 1, 1), now);
        state.observe(sample(now, 1, 4), now);
        state.ended(now);
        let buffer = state.take_job(now + Duration::from_secs(1), false).unwrap();
        assert_eq!(buffer.metrics().omitted_callbacks, 3);
        assert_eq!(buffer.bytes()[15], (1 << 1) | (1 << 6));
        let first = &buffer.bytes()[128..];
        assert_eq!(u16::from_le_bytes(first[49..51].try_into().unwrap()), 7);
        let offset = u32::from_le_bytes(first[..4].try_into().unwrap()) as usize;
        let second = &first[offset..];
        assert_eq!(second[47], 7);
        assert_eq!(u16::from_le_bytes(second[49..51].try_into().unwrap()), 3);
        assert_eq!(u64::from_le_bytes(second[71..79].try_into().unwrap()), 2);
        assert_eq!(u64::from_le_bytes(second[79..87].try_into().unwrap()), 3);
        assert_eq!(u64::from_le_bytes(second[87..95].try_into().unwrap()), 0);
    }
    #[test]
    fn atomic_queue_exhaustion_reports_unlocated_lower_bound() {
        let now = Instant::now();
        let service = Service { state: Mutex::new(State::new(Recording::new(4096).unwrap(), now)),
            losses: std::array::from_fn(|_| LossSlot::new()), unlocated: AtomicU64::new(0) };
        for update in 1..=9 { service.contend(&sample(now, 2, update), 0, 0, 1); }
        let mut state = service.state.lock().unwrap();
        state.observe(sample(now, 1, 1), now);
        service.drain(&mut state);
        let buffer = state.buffer.as_ref().unwrap();
        assert_eq!(buffer.metrics().omitted_callbacks, 0);
        let packet = &buffer.bytes()[128..];
        assert_eq!(u16::from_le_bytes(packet[49..51].try_into().unwrap()), 8);
        assert_eq!(u64::from_le_bytes(packet[55..63].try_into().unwrap()), 1);
    }
}

pub(super) enum SaveError { Active, Io(std::io::Error) }
fn save(bytes: &[u8]) -> Result<(), SaveError> {
    save_to(LOG_DIRECTORY, bytes, || ACTIVE.load(Ordering::Acquire))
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

pub(super) fn save_to(directory: &str, bytes: &[u8], active: impl Fn() -> bool) -> Result<(), SaveError> {
    save_to_at(directory, bytes, active, SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default())
}

pub(super) fn save_to_at(directory: &str, bytes: &[u8], active: impl Fn() -> bool, stamp: Duration) -> Result<(), SaveError> {
    let idle = || if active() { Err(SaveError::Active) } else { Ok(()) };
    idle()?;
    fs::create_dir_all(directory).map_err(SaveError::Io)?;
    let mut path = format!("{directory}/{}", filename(stamp, false));
    if std::path::Path::new(&path).try_exists().map_err(SaveError::Io)?
        || std::path::Path::new(&format!("{path}.tmp")).try_exists().map_err(SaveError::Io)? {
        path = format!("{directory}/{}", filename(stamp, true));
    }
    if std::path::Path::new(&path).try_exists().map_err(SaveError::Io)? {
        return Err(SaveError::Io(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "Battle recording filename already exists")));
    }
    let temporary = format!("{path}.tmp");
    idle()?;
    // Skyline does not let create_new imply create, unlike the host std library.
    let mut file = OpenOptions::new().write(true).create(true).create_new(true).open(&temporary).map_err(SaveError::Io)?;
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
        fs::rename(&temporary, &path).map_err(SaveError::Io)
    })();
    // Interrupted writes leave a .tmp file; do not perform cleanup I/O during a new match.
    if result.is_err() && !active() { let _ = fs::remove_file(&temporary); }
    result
}
