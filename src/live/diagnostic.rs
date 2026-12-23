//! Skyline listener output. Hooks only update bounded counters and copy values.
//! The worker never takes the gameplay lock or reads native objects.
use super::{mapper::Poll, State, LOCAL_PARTICIPANT, RUNTIME_ENABLED, TRAINING_PASSTHROUGH};
use kirby_assist_core::shared::reliability::{DecisionRecord, ExpectedAction, Latency, Rejection};
use std::sync::{
    atomic::{AtomicU64, Ordering::Relaxed},
    Mutex,
};
use std::time::{Duration, Instant};

type Outcome = (DecisionRecord, Option<ExpectedAction>, Option<i32>);

#[derive(Default)]
struct Window {
    passive: u64,
    pass: u64,
    menu: u64,
    assist: u64,
    latency: Latency,
    stages: [u64; 4],
    trace: Option<Trace>,
    trace_busy: u64,
    outcomes: [Option<Outcome>; 8],
    outcome_count: usize,
}

impl Window {
    fn observe_trace(&mut self, current: Trace) {
        if let Some(outcome) = current.outcome {
            if self.trace.as_ref().and_then(|prior| prior.outcome) != Some(outcome) {
                let index = self.outcome_count % self.outcomes.len();
                self.outcomes[index] = Some(outcome);
                self.outcome_count += 1;
            }
        }
        self.trace = Some(current);
    }

    fn recent_outcomes(&self) -> impl Iterator<Item = Outcome> + '_ {
        let start = self.outcome_count.saturating_sub(self.outcomes.len());
        (start..self.outcome_count).filter_map(|i| self.outcomes[i % self.outcomes.len()])
    }
}

#[derive(Default)]
pub(super) struct Stages {
    capture: u64,
    sampled: u64,
    prepared: u64,
}

impl Stages {
    pub(super) fn after_capture(start: Option<Instant>) -> Self {
        let capture = start.map_or(0, |t| t.elapsed().as_micros() as u64);
        Self { capture, sampled: capture, prepared: capture }
    }

    pub(super) fn after_sample(&mut self, start: Option<Instant>) {
        self.sampled = start.map_or(0, |t| t.elapsed().as_micros() as u64);
    }

    pub(super) fn after_prepare(&mut self, start: Option<Instant>, end: Option<Instant>) {
        self.prepared = start.zip(end).map_or(0, |(a, b)| b.saturating_duration_since(a).as_micros() as u64);
    }

    fn split(self, total: u64) -> [u64; 4] {
        [self.capture, self.sampled.saturating_sub(self.capture),
         self.prepared.saturating_sub(self.sampled), total.saturating_sub(self.prepared)]
    }
}

pub(super) enum Route {
    Passive,
    Pass,
    Menu,
    Assist,
}

impl From<&Poll> for Route {
    fn from(poll: &Poll) -> Self {
        match poll {
            Poll::Pass => Self::Pass,
            Poll::Menu(_) => Self::Menu,
            Poll::Assist(..) => Self::Assist,
        }
    }
}

#[derive(Default)]
pub(super) struct Trace {
    slot: Option<i32>,
    kind: Option<i32>,
    last: Option<DecisionRecord>,
    outcome: Option<Outcome>,
    skips: (u64, Option<Rejection>),
}

impl Trace {
    pub(super) fn capture(state: &State) -> Self {
        let trace = &state.delivery.trace;
        Self {
            slot: state.session_route.mapping_index,
            kind: state.session_route.fighter_kind,
            last: trace.records().next_back().copied(),
            outcome: trace.outcome_details(),
            skips: trace.skips(),
        }
    }
}

static WINDOW: Mutex<Option<Window>> = Mutex::new(None);
static MISSED: AtomicU64 = AtomicU64::new(0);
pub(super) static COMMANDS: AtomicU64 = AtomicU64::new(0);
pub(super) static FIGHTERS: AtomicU64 = AtomicU64::new(0);
pub(super) static MAPPERS: AtomicU64 = AtomicU64::new(0);
pub(super) static BUSY: AtomicU64 = AtomicU64::new(0);
pub(super) static DELIVERY_BUSY: AtomicU64 = AtomicU64::new(0);
pub(super) static ADMISSION_FAILED: AtomicU64 = AtomicU64::new(0);
pub(super) static MONITOR_CHORD: AtomicU64 = AtomicU64::new(0);
pub(super) static ABANDONED: AtomicU64 = AtomicU64::new(0);
pub(super) static MENU_NO_PAD: AtomicU64 = AtomicU64::new(0);
pub(super) static MENU_POLLS: AtomicU64 = AtomicU64::new(0);
pub(super) static DRAW_CALLS: AtomicU64 = AtomicU64::new(0);
pub(super) static CARDS: AtomicU64 = AtomicU64::new(0);
pub(crate) static UNSELECTED: AtomicU64 = AtomicU64::new(0);
pub(crate) static DISCONNECTED: AtomicU64 = AtomicU64::new(0);
pub(crate) static NOT_READY: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_FAILED: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_TICK: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_PHASE: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_STAGE: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_ROSTER: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_ROUTE: AtomicU64 = AtomicU64::new(0);
pub(crate) static READ_LOCAL: AtomicU64 = AtomicU64::new(0);
pub(super) static RESET_SESSION: AtomicU64 = AtomicU64::new(0);
pub(super) static RESET_ROUTE: AtomicU64 = AtomicU64::new(0);
pub(super) static RESET_DISCONNECT: AtomicU64 = AtomicU64::new(0);
pub(super) static RESET_MASTER: AtomicU64 = AtomicU64::new(0);
pub(crate) static STALE: AtomicU64 = AtomicU64::new(0);
pub(crate) static SAMPLED: AtomicU64 = AtomicU64::new(0);
pub(crate) static UNRESOLVED: AtomicU64 = AtomicU64::new(0);
pub(crate) static MISSING_FIGHTERS: AtomicU64 = AtomicU64::new(0);
pub(crate) static FIGHTER_SAMPLES: AtomicU64 = AtomicU64::new(0);
pub(crate) static IDENTITY_ONLY: AtomicU64 = AtomicU64::new(0);
pub(crate) static ITEM_FAILURES: AtomicU64 = AtomicU64::new(0);

// A completed poll contributes its route and latency together or neither.
// This lock is independent of STATE and the mapper never waits for the worker.
pub(super) fn completed(route: Route, us: u64, stages: Stages, trace: Option<Trace>) {
    let Ok(mut slot) = WINDOW.try_lock() else {
        MISSED.fetch_add(1, Relaxed);
        return;
    };
    let window = slot.get_or_insert_with(Window::default);
    match route {
        Route::Passive => window.passive += 1,
        Route::Pass => window.pass += 1,
        Route::Menu => window.menu += 1,
        Route::Assist => window.assist += 1,
    }
    window.latency.observe(us);
    for (sum, elapsed) in window.stages.iter_mut().zip(stages.split(us)) {
        *sum = sum.saturating_add(elapsed);
    }
    if let Some(current) = trace {
        window.observe_trace(current);
    } else if super::CONFIG
        .get()
        .is_some_and(|config| config.decision_trace_enabled)
    {
        window.trace_busy += 1;
    }
}

fn decision(seconds: u64, record: DecisionRecord, expected: Option<ExpectedAction>, status: Option<i32>) {
    let priority_lost = record.priority_lost();
    skyline_log!("[kirby_assist] t={seconds}s decision generation={} update={} tick={} clock={:?} local={} target={:?} owner={:?} phase={:?} reason={:?} requested={:#x} mapped={:#x} proposed={:#x} blocked={:#x} grab_blocked={:#x} priority_lost={priority_lost:#x} expected={expected:?} result_status={status:?} tech={:?} tech_cooldown={}",
        record.snapshot.generation, record.snapshot.update, record.input_tick, record.clock, record.snapshot.local,
        record.target, record.owner, record.phase, record.rejection, record.requested,
        record.observed, record.proposed, record.blocked, record.grab_blocked, record.tech_reason, record.tech_cooldown);
}

fn worker() {
    let Some(config) = super::CONFIG.get() else {
        return;
    };
    let boot = Instant::now();
    let mut previous = Trace::default();
    let mut interval = boot;
    let mut sequence = 0u64;
    loop {
        std::thread::sleep(Duration::from_secs(2));
        let Ok(mut slot) = WINDOW.try_lock() else {
            continue;
        };
        let window = slot.take().unwrap_or_default();
        drop(slot);
        let now = Instant::now();
        let t = now.duration_since(boot).as_secs();
        let span = now.duration_since(interval).as_millis();
        interval = now;

        // Drain every counter before the first potentially slow listener write.
        let [commands, fighters, calls, busy, missed] =
            [&COMMANDS, &FIGHTERS, &MAPPERS, &BUSY, &MISSED].map(|c| c.swap(0, Relaxed));
        let [polls, no_pad, draws, cards] =
            [&MENU_POLLS, &MENU_NO_PAD, &DRAW_CALLS, &CARDS].map(|c| c.swap(0, Relaxed));
        let [delivery, admission, monitor, abandoned] = [
            &DELIVERY_BUSY,
            &ADMISSION_FAILED,
            &MONITOR_CHORD,
            &ABANDONED,
        ]
        .map(|c| c.swap(0, Relaxed));
        let [other, disconnected, not_ready, failed, stale, sampled] = [
            &UNSELECTED,
            &DISCONNECTED,
            &NOT_READY,
            &READ_FAILED,
            &STALE,
            &SAMPLED,
        ]
        .map(|c| c.swap(0, Relaxed));
        let [unresolved, missing, observed, identities, item_errors] =
            [&UNRESOLVED, &MISSING_FIGHTERS, &FIGHTER_SAMPLES, &IDENTITY_ONLY, &ITEM_FAILURES]
                .map(|c| c.swap(0, Relaxed));
        let [tick, phase, stage, roster, route, local] =
            [&READ_TICK, &READ_PHASE, &READ_STAGE, &READ_ROSTER, &READ_ROUTE, &READ_LOCAL]
                .map(|counter| counter.swap(0, Relaxed));
        let [session, lost, disconnect, master] =
            [&RESET_SESSION, &RESET_ROUTE, &RESET_DISCONNECT, &RESET_MASTER]
                .map(|counter| counter.swap(0, Relaxed));
        let recorder = super::game::recording_status();
        sequence = sequence.wrapping_add(1);
        skyline_log!("[kirby_assist] t={t}s interval_ms={span} runtime={} local_active={} training_passthrough={} commands={commands} fighter_callbacks={fighters} mapper_calls={calls} busy={busy} missed_stats={missed} window={sequence}",
            RUNTIME_ENABLED.load(Relaxed), LOCAL_PARTICIPANT.load(Relaxed), TRAINING_PASSTHROUGH.load(Relaxed));
        skyline_log!("[kirby_assist] t={t}s menu scene_polls={polls} hid_unavailable={no_pad} draw_callbacks={draws} cards_drawn={cards}");
        if !super::passive_execution() {
            skyline_log!("[kirby_assist] t={t}s controller player_index={} unselected_or_invalid={other} disconnected={disconnected} scene_not_ready={not_ready} read_failed={failed} stale_or_changed={stale} sampled={sampled}",
                config.player_index);
        }
        if (tick | phase | stage | roster | route | local) != 0 {
            skyline_log!("[kirby_assist] t={t}s read_failures tick={tick} phase={phase} stage={stage} roster={roster} route={route} local_state={local}");
        }
        if (session | lost | disconnect | master) != 0 {
            skyline_log!("[kirby_assist] t={t}s delivery_resets session={session} lost_route={lost} participation_revoked={disconnect} master={master}");
        }
        if (unresolved | missing | observed | identities | item_errors) != 0 {
            skyline_log!("[kirby_assist] t={t}s reader combat_samples={observed} identity_only={identities} missing_fighters={missing} unresolved_entries={unresolved} item_errors={item_errors}");
        }
        if recorder.enabled {
            if let Some(q) = recorder.quality {
                skyline_log!("[kirby_assist] t={t}s recorder generation={} stage={:?} records={} bytes={}/{} skipped_ticks={} unavailable_queries={} omitted_queries={} reason={:?} streaming={} pending={} waiting_idle={} saved={} seam_skipped_ticks={}",
                    q.generation, q.stage, q.metrics.records, q.used_bytes, q.capacity, q.skipped_ticks,
                    q.metrics.omitted_unavailable_queries, q.metrics.omitted_queries, q.end_reason,
                    config.battle_log_stream_enabled, recorder.pending, recorder.waiting_for_idle, recorder.saved, q.seam_skipped_ticks);
            }
            if recorder.capture_error.is_some() || recorder.last_error.is_some() {
                skyline_log!("[kirby_assist] t={t}s recorder capture_error={:?} save_error={:?} skipped={} failed={}",
                    recorder.capture_error, recorder.last_error, recorder.skipped, recorder.failed);
            }
        }
        if (delivery | admission | monitor | abandoned) != 0 {
            skyline_log!("[kirby_assist] t={t}s fallback delivery_busy={delivery} admission_failed={admission} monitor_chord={monitor} abandoned={abandoned}");
        }
        let latency = window.latency;
        if latency.samples != 0 {
            let [capture, sample, prepare, other] = window.stages.map(|time| time / latency.samples);
            skyline_log!("[kirby_assist] t={t}s mapper completed={} passive={} pass={} menu={} assist={} mean_us={} max_us={} over_250us={} over_750us={} trace_busy={} capture_mean_us={capture} sample_mean_us={sample} prepare_mean_us={prepare} other_mean_us={other} window={sequence}",
                latency.samples, window.passive, window.pass, window.menu, window.assist,
                latency.total_us / latency.samples, latency.maximum_us, latency.over_250_us,
                latency.over_750_us, window.trace_busy);
        }
        let Some(trace) = window.trace.as_ref() else { continue };
        let overwritten = window.outcome_count.saturating_sub(window.outcomes.len());
        skyline_log!("[kirby_assist] t={t}s trace slot={:?} fighter_kind={:?} skipped_total={} last_skip={:?} outcome_overwrites={overwritten}",
            trace.slot, trace.kind, trace.skips.0, trace.skips.1);
        for (record, expected, status) in window.recent_outcomes() {
            if Some((record, expected, status)) != previous.outcome {
                decision(t, record, expected, status);
            }
        }
        if trace.last != previous.last && trace.last != trace.outcome.map(|event| event.0) {
            if let Some(record) = trace.last {
                decision(t, record, None, None);
            }
        }
        previous = window.trace.unwrap();
    }
}

#[cfg(test)]
#[path = "../../tests/unit/game_reader/diagnostic.rs"]
mod tests;

pub(super) fn start(readers: bool) {
    #[cfg(not(test))]
    if readers {
        let guard = super::game::hurtboxes::guard_failure();
        skyline_log!(
            "[kirby_assist] readers hurtboxes_verified={} failed_guard={guard} grabs_verified={}",
            guard == 0,
            super::game::grabs::verified()
        );
    }
    if let Some(error) = super::game::recording_status().startup_error {
        skyline_log!("[kirby_assist] ERROR recorder unavailable: {error}");
    }
    if let Err(error) = std::thread::Builder::new()
        .name("kirby-skyline".into())
        .spawn(worker)
    {
        skyline_log!("[kirby_assist] ERROR cannot start Skyline reporting worker: {error}");
    }
}
