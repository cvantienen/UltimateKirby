//! Opt-in desktop diagnostics; compact menu indicators use a separate fixed store.
//! Hooks use a nonblocking queue; report formatting stays on the lazy worker.
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, Receiver, SyncSender, TrySendError},
    Mutex, OnceLock,
};
use std::time::Duration;

#[cfg(test)]
#[path = "runtime_logs.rs"]
mod runtime_logs;

pub fn runtime_event(message: &str) {
    write(message);
}

#[cfg(test)]
pub fn runtime_log_page(offset: usize, rows: usize) -> Option<runtime_logs::Page> {
    runtime_logs::page(SESSION.load(Ordering::Acquire), offset, rows)
}

const QUEUE_CAPACITY: usize = 128;
const REPORT_INTERVAL: Duration = Duration::from_millis(250);
// Odd generations are active. Every transition invalidates in-flight work.
static SESSION: AtomicUsize = AtomicUsize::new(1);
static TRAINING: AtomicBool = AtomicBool::new(false);
static SENDER: OnceLock<SyncSender<Envelope>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
static STARTUP: Mutex<Option<String>> = Mutex::new(None);
static LIVE_LOGS: OnceLock<Mutex<LiveLogs>> = OnceLock::new();
static SNAPSHOT_EPOCH: AtomicUsize = AtomicUsize::new(0);
static DROPPED_MESSAGES: AtomicUsize = AtomicUsize::new(0);
static TEXT_QUEUED_BYTES: AtomicUsize = AtomicUsize::new(0);
const TEXT_QUEUE_BYTES: usize = 512 * 1024;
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
    transport: u64,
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
    #[cfg(test)]
    { session() != 0 }
    #[cfg(not(test))]
    { session() != 0 && super::continuous::logs_enabled() && super::continuous::ready() }
}

/// Zero is paused; nonzero tokens identify one uninterrupted recording session.
pub fn session() -> u64 {
    #[cfg(not(test))]
    if !super::continuous::logs_enabled() || !super::continuous::ready() { return 0; }
    let generation = SESSION.load(Ordering::Acquire);
    if generation & 1 != 0 {
        generation as u64
    } else {
        0
    }
}

fn current(session: usize) -> bool {
    session & 1 != 0 && SESSION.load(Ordering::Acquire) == session && active()
}

/// Scene transitions invalidate game-derived snapshots, not the user's recording choice.
pub fn observe(training: bool) {
    if TRAINING.swap(training, Ordering::AcqRel) != training {
        clear_snapshot();
        crate::calibration::clear();
    }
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
    clear_snapshot();
    crate::calibration::clear();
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
    live_output_with_ticket(session, text, super::continuous::log_ticket());
}

fn live_output_with_ticket(session: usize, text: &str, ticket: u64) {
    if !current(session) {
        return;
    }
    // Every build publishes existing live log output through the shared UDP worker.
    // This only queues a bounded copy; it never creates an SD log or waits on the socket.
    super::continuous::publish_log_with_ticket(session as u64, text, ticket);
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
    #[cfg(test)]
    runtime_logs::record(session, text);
}

pub(crate) fn live_logs(after: u64) -> String {
    let generation = SESSION.load(Ordering::Acquire);
    let recording = if generation & 1 != 0 { generation } else { generation.wrapping_sub(1) };
    let empty = || kirby_assist_core::diagnostic_http::LogBuffer::default().logs_json(after);
    let Some(logs) = LIVE_LOGS.get() else {
        return empty();
    };
    let logs = logs.lock().unwrap_or_else(|e| e.into_inner());
    if logs.session != recording || SESSION.load(Ordering::Acquire) != generation {
        return empty();
    }
    let json = logs.buffer.logs_json(after);
    if SESSION.load(Ordering::Acquire) == generation {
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

const MAX_TEXT_REPORT: usize = kirby_assist_core::unified_udp::MAX_TEXT_REPORT;

fn admitted_text(message: &str) -> bool {
    if message.len() <= MAX_TEXT_REPORT { return true; }
    DROPPED_MESSAGES.fetch_add(1, Ordering::Relaxed);
    false
}

/// Retains only the latest bounded startup status, without starting any output worker.
pub fn retain_startup(message: &str) {
    runtime_event(message);
    if admitted_text(message) {
        if let Ok(mut startup) = STARTUP.try_lock() {
            *startup = Some(message.to_owned());
        }
    }
}

fn replay_startup(session: u64) {
    if let Ok(startup) = STARTUP.try_lock() {
        if let Some(message) = startup.as_deref() {
            if let Some(sender) = SENDER.get() {
                enqueue_message(sender, Envelope { session: session as usize, transport: super::continuous::log_ticket(),
                    message: Message::Text(message.to_owned()) });
            }
        }
    }
}

pub fn write(message: &str) {
    write_for_session(session(), message);
}

pub fn write_for_session(session: u64, message: &str) {
    if session != self::session() || session == 0 { return; }
    if admitted_text(message) {
        enqueue_for_session(session, || Message::Text(message.to_owned()));
    }
}

pub fn write_owned(message: String) {
    write_owned_for_session(session(), message);
}

pub fn write_owned_for_session(session: u64, message: String) {
    if session != self::session() || session == 0 { return; }
    if admitted_text(&message) {
        // Do not retain a caller's oversized spare allocation in the bounded queue.
        enqueue_for_session(session, || Message::Text(message.into_boxed_str().into_string()));
    }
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
                transport: super::continuous::log_ticket(),
            },
        );
    }
}

fn enqueue_message(sender: &SyncSender<Envelope>, message: Envelope) {
    if !current(message.session) {
        return;
    }
    let bytes = match &message.message { Message::Text(text) => text.len(), _ => 0 };
    if TEXT_QUEUED_BYTES.fetch_update(Ordering::AcqRel, Ordering::Acquire,
        |queued| (queued + bytes <= TEXT_QUEUE_BYTES).then_some(queued + bytes)).is_err() {
        DROPPED_MESSAGES.fetch_add(1, Ordering::Relaxed);
        return;
    }
    if let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) = sender.try_send(message) {
        TEXT_QUEUED_BYTES.fetch_sub(bytes, Ordering::AcqRel);
        DROPPED_MESSAGES.fetch_add(1, Ordering::Relaxed);
    }
}

fn report_dropped_messages(session: usize) {
    if !current(session) { return; }
    let dropped = DROPPED_MESSAGES.swap(0, Ordering::Relaxed);
    if dropped != 0 {
        live_output(session, &format!("LOG LOSS: {dropped} queued messages dropped since the last report (queue full, oversize report or disconnected). Missing events are not evidence that assistance did not run."));
    }
}

fn writer_loop(receiver: Receiver<Envelope>) {
    let mut last_report = std::time::Instant::now();
    loop {
        if !active() {
            for message in receiver.try_iter() {
                if let Message::Text(text) = message.message {
                    TEXT_QUEUED_BYTES.fetch_sub(text.len(), Ordering::AcqRel);
                }
            }
            std::thread::sleep(REPORT_INTERVAL);
            continue;
        }
        // Switch's blocking mpmc wait can abort while unregistering a receiver.
        // Polling keeps the bounded queue without entering that native wait path.
        let received = receiver.try_recv();
        match received {
            Ok(message) => {
                output_queued_message(message);
                for message in receiver.try_iter().take(63) {
                    output_queued_message(message);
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
            }
        }
    }
}

fn output_queued_message(envelope: Envelope) {
    if let Message::Text(text) = &envelope.message {
        TEXT_QUEUED_BYTES.fetch_sub(text.len(), Ordering::AcqRel);
    }
    output_message(envelope);
}

fn output_message(envelope: Envelope) {
    let session = envelope.session;
    let transport = envelope.transport;
    if !current(session) {
        return;
    }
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
                    live_output_with_ticket(session, &detail.log_text(object_id, kind, index), transport);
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
    live_output_with_ticket(session, &text, transport);
}

#[cfg(test)]
#[path = "../../tests/unit/diagnostics/logging.rs"]
mod tests;
