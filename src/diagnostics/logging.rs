//! Menu-controlled diagnostics retained only in RAM, independent of game mode.
//! Hooks use a nonblocking queue; report formatting stays on the lazy worker.
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, Receiver, SyncSender, TrySendError},
    Mutex, OnceLock,
};
use std::time::Duration;

#[path = "runtime_logs.rs"]
mod runtime_logs;

pub fn runtime_event(message: &str) {
    write(message);
}

pub fn with_runtime_logs(offset: usize, draw: impl FnMut(&std::ffi::CStr)) -> bool {
    runtime_logs::with_lines(offset, draw)
}

const QUEUE_CAPACITY: usize = 128;
const REPORT_INTERVAL: Duration = Duration::from_millis(250);
// Odd generations are active. Every transition invalidates in-flight work.
static SESSION: AtomicUsize = AtomicUsize::new(1);
static RUNTIME_ACTIVE: AtomicBool = AtomicBool::new(true);

pub(crate) fn set_runtime_active(active: bool) {
    RUNTIME_ACTIVE.store(active, Ordering::Release);
    if !active {
        SESSION.fetch_add(2, Ordering::AcqRel);
        clear_snapshot();
    }
}
static TRAINING: AtomicBool = AtomicBool::new(false);
static SENDER: OnceLock<SyncSender<Envelope>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
static STARTUP: Mutex<Option<String>> = Mutex::new(None);
static LIVE_LOGS: OnceLock<Mutex<LiveLogs>> = OnceLock::new();
static SNAPSHOT_EPOCH: AtomicUsize = AtomicUsize::new(0);
static DROPPED_MESSAGES: AtomicUsize = AtomicUsize::new(0);
#[cfg(test)]
static SNAPSHOT_CARD: Mutex<Option<(usize, usize, std::ffi::CString)>> = Mutex::new(None);
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct LiveLogs {
    session: usize,
    buffer: kirby_assist_core::diagnostic_http::LogBuffer,
}

struct Envelope {
    session: usize,
    message: Message,
}

enum Message {
    Wake,
    Text(String),
    Modes(usize, Box<kirby_assist_core::diagnostics::modes::Report>),
    Configuration(Box<kirby_assist_core::diagnostics::modes::Configuration>),
    Features(Box<(u32, i32, u32, [kirby_assist_core::telemetry::FeatureDetail; kirby_assist_core::telemetry::POLICY_FEATURE_COUNT])>),
    Grab(Box<crate::grab_diagnostics::Report>),
    Calibration(Box<crate::calibration::Report>),
}

pub fn active() -> bool {
    session() != 0
}

/// Zero is paused; nonzero tokens identify one uninterrupted recording session.
pub fn session() -> u64 {
    let generation = SESSION.load(Ordering::Acquire);
    if RUNTIME_ACTIVE.load(Ordering::Acquire) && generation & 1 != 0 {
        generation as u64
    } else {
        0
    }
}

fn current(session: usize) -> bool {
    RUNTIME_ACTIVE.load(Ordering::Acquire)
        && session & 1 != 0 && SESSION.load(Ordering::Acquire) == session
}

/// Scene transitions invalidate game-derived snapshots, not the user's recording choice.
pub fn observe(training: bool) {
    if TRAINING.swap(training, Ordering::AcqRel) != training {
        clear_snapshot();
        crate::calibration::clear();
        crate::performance::clear();
    }
    crate::performance::observe(active());
    start();
}

pub fn toggle() {
    set_enabled(!active());
}

fn set_enabled(enabled: bool) {
    let previous = SESSION.load(Ordering::Acquire);
    if (previous & 1 != 0) == enabled {
        return;
    }
    if SESSION
        .compare_exchange(
            previous,
            previous.wrapping_add(1),
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_err()
    {
        return;
    }
    DROPPED_MESSAGES.store(0, Ordering::Relaxed);
    super::continuous::set_log_session(SESSION.load(Ordering::Acquire) as u64);
    crate::performance::observe(enabled);
    clear_snapshot();
    crate::calibration::clear();
    if let Some(logs) = LIVE_LOGS.get() {
        if let Ok(mut logs) = logs.try_lock() {
            *logs = LiveLogs::default();
        }
    }
    if enabled {
        start();
        replay_startup(session());
        runtime_event("Configured logging enabled");
    }
    enqueue(|| Message::Wake);
}

/// Starts only the bounded RAM logger; networking has separate opt-in switches.
pub fn start() {
    if !active() || STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let (sender, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
    if std::thread::Builder::new()
        .name("kirby-assist-log".into())
        .spawn(move || writer_loop(receiver))
        .is_ok()
    {
        let _ = SENDER.set(sender);
        super::continuous::set_log_session(SESSION.load(Ordering::Acquire) as u64);
    } else {
        STARTED.store(false, Ordering::Release);
    }
}

fn live_output(session: usize, text: &str) {
    if !current(session) {
        return;
    }
    // Every build publishes existing live log output through the shared UDP worker.
    // This only queues a bounded copy; it never creates an SD log or waits on the socket.
    super::continuous::publish_log_for_session(session as u64, text);
    let logs = LIVE_LOGS.get_or_init(|| Mutex::new(LiveLogs::default()));
    let mut logs = logs.lock().unwrap_or_else(|e| e.into_inner());
    if !current(session) {
        return;
    }
    if logs.session != session {
        *logs = LiveLogs {
            session,
            ..Default::default()
        };
    }
    logs.buffer.push(text);
    runtime_logs::record(text);
}

pub(crate) fn live_logs(after: u64) -> String {
    let session = SESSION.load(Ordering::Acquire);
    let empty = || kirby_assist_core::diagnostic_http::LogBuffer::default().logs_json(after);
    if !current(session) {
        return empty();
    }
    let Some(logs) = LIVE_LOGS.get() else {
        return empty();
    };
    let logs = logs.lock().unwrap_or_else(|e| e.into_inner());
    if logs.session != session || !current(session) {
        return empty();
    }
    let json = logs.buffer.logs_json(after);
    if current(session) {
        json
    } else {
        empty()
    }
}

pub fn clear_snapshot() {
    SNAPSHOT_EPOCH.fetch_add(1, Ordering::AcqRel);
    #[cfg(test)]
    if let Ok(mut card) = SNAPSHOT_CARD.try_lock() {
        *card = None;
    }
}

#[cfg(test)]
fn publish_snapshot(session: usize, epoch: usize, text: String) {
    if !current(session) || epoch != SNAPSHOT_EPOCH.load(Ordering::Acquire) {
        return;
    }
    if let Ok(text) = std::ffi::CString::new(text) {
        if let Ok(mut card) = SNAPSHOT_CARD.lock() {
            if current(session) && epoch == SNAPSHOT_EPOCH.load(Ordering::Acquire) {
                *card = Some((session, epoch, text));
            }
        }
    }
}

#[cfg(test)]
pub fn with_snapshot(draw: impl FnOnce(&std::ffi::CStr)) -> bool {
    if let Ok(card) = SNAPSHOT_CARD.try_lock() {
        if let Some((session, epoch, text)) = card.as_ref() {
            if current(*session) && *epoch == SNAPSHOT_EPOCH.load(Ordering::Acquire) {
                draw(text);
                return true;
            }
        }
    }
    false
}

fn bounded_text(message: &str) -> &str {
    let mut end = message
        .len()
        .min(kirby_assist_core::diagnostic_http::MAX_LOG_EVENT_BYTES);
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    &message[..end]
}

/// Retains only the latest bounded startup status, without starting any output worker.
pub fn retain_startup(message: &str) {
    runtime_event(message);
    if let Ok(mut startup) = STARTUP.try_lock() {
        *startup = Some(bounded_text(message).to_owned());
    }
}

fn replay_startup(session: u64) {
    if let Ok(startup) = STARTUP.try_lock() {
        if let Some(message) = startup.as_deref() {
            write_for_session(session, message);
        }
    }
}

pub fn write(message: &str) {
    write_for_session(session(), message);
}

pub fn write_for_session(session: u64, message: &str) {
    enqueue_for_session(session, || Message::Text(bounded_text(message).to_owned()));
}

pub fn write_owned(message: String) {
    write_owned_for_session(session(), message);
}

pub fn write_owned_for_session(session: u64, mut message: String) {
    enqueue_for_session(session, || {
        message.truncate(bounded_text(&message).len());
        // Do not retain the caller's potentially unbounded allocation in the queue.
        Message::Text(message.into_boxed_str().into_string())
    });
}

pub fn write_grab(report: crate::grab_diagnostics::Report) {
    enqueue(|| Message::Grab(Box::new(report)));
}

pub fn write_calibration(report: crate::calibration::Report) {
    enqueue(|| Message::Calibration(Box::new(report)));
}

pub fn write_modes(report: kirby_assist_core::diagnostics::modes::Report) {
    write_modes_for_session(session(), report);
}

pub fn write_modes_for_session(
    session: u64,
    report: kirby_assist_core::diagnostics::modes::Report,
) {
    enqueue_for_session(session, || {
        Message::Modes(SNAPSHOT_EPOCH.load(Ordering::Acquire), Box::new(report))
    });
}

pub fn write_features_for_session(session: u64, report: (u32, i32, u32, [kirby_assist_core::telemetry::FeatureDetail; kirby_assist_core::telemetry::POLICY_FEATURE_COUNT])) {
    enqueue_for_session(session, || Message::Features(Box::new(report)));
}

pub fn write_configuration(config: kirby_assist_core::diagnostics::modes::Configuration) {
    enqueue(|| Message::Configuration(Box::new(config)));
}

fn enqueue(message: impl FnOnce() -> Message) {
    enqueue_for_session(session(), message);
}

fn enqueue_for_session(session: u64, message: impl FnOnce() -> Message) {
    let Ok(session) = usize::try_from(session) else {
        return;
    };
    if !current(session) {
        return;
    }
    start();
    if let Some(sender) = SENDER.get() {
        enqueue_message(
            sender,
            Envelope {
                session,
                message: message(),
            },
        );
    }
}

fn enqueue_message(sender: &SyncSender<Envelope>, message: Envelope) {
    if !current(message.session) {
        return;
    }
    crate::performance::health::queue_enter();
    if let Err(error) = sender.try_send(message) {
        crate::performance::health::queue_leave();
        match error {
            TrySendError::Full(_) | TrySendError::Disconnected(_) => {
                DROPPED_MESSAGES.fetch_add(1, Ordering::Relaxed);
                crate::performance::health::event(crate::performance::health::Event::LogDropped);
            }
        }
    }
}

fn report_dropped_messages(session: usize) {
    if !current(session) { return; }
    let dropped = DROPPED_MESSAGES.swap(0, Ordering::Relaxed);
    if dropped != 0 {
        live_output(session, &format!("LOG LOSS: {dropped} queued messages dropped since the last report (queue full or disconnected). Missing events are not evidence that assistance did not run."));
    }
}

fn writer_loop(receiver: Receiver<Envelope>) {
    let mut last_report = std::time::Instant::now();
    loop {
        if !RUNTIME_ACTIVE.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        // Switch's blocking mpmc wait can abort while unregistering a receiver.
        // Polling keeps the bounded queue without entering that native wait path.
        let received = receiver.try_recv();
        match received {
            Ok(message) => {
                crate::performance::health::queue_leave();
                output_message(message);
                for message in receiver.try_iter().take(63) {
                    crate::performance::health::queue_leave();
                    output_message(message);
                }
            }
            Err(mpsc::TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(10)),
            Err(mpsc::TryRecvError::Disconnected) => break,
        }
        let session = SESSION.load(Ordering::Acquire);
        if current(session) {
            if last_report.elapsed() >= REPORT_INTERVAL {
                last_report = std::time::Instant::now();
                report_dropped_messages(session);
                if let Some(report) = crate::performance::report() {
                    live_output(session, &report);
                }
            }
        } else if let Some(logs) = LIVE_LOGS.get() {
            if let Ok(mut logs) = logs.try_lock() {
                if !active() {
                    *logs = LiveLogs::default();
                }
            }
        }
    }
}

fn output_message(envelope: Envelope) {
    let session = envelope.session;
    if !current(session) {
        return;
    }
    let _work = crate::performance::health::Trace::new(crate::performance::health::Lane::LogWork);
    let text = match envelope.message {
        Message::Wake => return,
        Message::Text(text) => text,
        Message::Modes(epoch, report) => {
            #[cfg(test)]
            publish_snapshot(session, epoch, report.card_text());
            #[cfg(not(test))]
            let _ = epoch;
            report.format()
        }
        Message::Features(report) => {
            let (object_id, kind, changed, details) = *report;
            for (index, detail) in details.iter().enumerate() {
                if changed & (1 << index) != 0 {
                    live_output(session, &detail.log_text(object_id, kind, index));
                }
            }
            return;
        }
        Message::Configuration(config) => config.format(),
        Message::Grab(report) => report.format(),
        Message::Calibration(report) => {
            if current(session) {
                crate::calibration::publish(&report);
            }
            report.format()
        }
    };
    live_output(session, &text);
}

#[cfg(test)]
#[path = "../../tests/unit/diagnostics/logging.rs"]
mod tests;
