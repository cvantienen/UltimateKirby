//! Menu-controlled UDP transport; editor permissions remain independently scoped to Training.
#[path = "network.rs"]
mod network;
use kirby_assist_core::{
    telemetry::Sample,
    unified_udp::{
        self as protocol, DiagnosticDatagram, GameContextObservation, TimedFighterObservation,
    },
};
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

/// The worker owns the sole Switch mailbox for all packet families.
const PORT: u16 = protocol::SWITCH_PORT;
/// Native callbacks replace eight copied player slots without blocking.
pub(crate) static FIGHTER_OBSERVATIONS: Mutex<[Option<TimedFighterObservation>; 8]> =
    Mutex::new([None; 8]);
/// Unavailable context is sent explicitly when this copied sample expires.
pub(crate) static GAME_CONTEXT: Mutex<Option<GameContextObservation>> = Mutex::new(None);
static WORKER_STATUS: Mutex<Option<String>> = Mutex::new(None);
/// Reports the master toggle and worker status without waiting on networking.
pub(crate) fn status() -> Option<String> {
    if !enabled() {
        return Some("UDP OFF: no network traffic".into());
    }
    WORKER_STATUS
        .try_lock()
        .ok()
        .and_then(|status| status.clone())
}

// One full bounded roster (16 fighters + 32 projectiles), attack groups and policy details.
const CAPACITY: usize = 512;
const SAMPLE_BATCH: usize = 64;
static STARTED: AtomicBool = AtomicBool::new(false);
static ENABLED: AtomicBool = AtomicBool::new(false);
static RAW_ENABLED: AtomicBool = AtomicBool::new(false);
static LOGS_ENABLED: AtomicBool = AtomicBool::new(false);
static ACTIVATION: AtomicU64 = AtomicU64::new(0);
static SEND_GATE: Mutex<()> = Mutex::new(());
#[cfg(test)]
pub(crate) static TEST_STATE: Mutex<()> = Mutex::new(());
static SUBSCRIBED: AtomicBool = AtomicBool::new(false);

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

pub(crate) fn revoke() {
    let _gate = SEND_GATE.lock().unwrap_or_else(|error| error.into_inner());
    RAW_ENABLED.store(false, Ordering::Release);
    LOGS_ENABLED.store(false, Ordering::Release);
    ENABLED.store(false, Ordering::Release);
    ACTIVATION.fetch_add(1, Ordering::AcqRel);
    SUBSCRIBED.store(false, Ordering::Release);
    STREAM_SESSION.store(0, Ordering::Release);
    if let Ok(mut queue) = QUEUE.lock() {
        queue.clear();
    }
    if let Ok(mut logs) = LOG_QUEUE.lock() {
        LOG_DROPPED.fetch_add(logs.length as u64, Ordering::Relaxed);
        *logs = LogQueue::new();
    }
    super::lan::revoke();
}

pub(crate) fn raw_enabled() -> bool {
    RAW_ENABLED.load(Ordering::Acquire)
}

pub(crate) fn logs_enabled() -> bool {
    LOGS_ENABLED.load(Ordering::Acquire)
}

pub(crate) fn toggle_raw() -> Result<(), String> {
    change_streams(Some(!raw_enabled()), None)
}

pub(crate) fn toggle_logs() -> Result<(), String> {
    change_streams(None, Some(!logs_enabled()))
}

pub(crate) fn toggle() -> Result<(), String> {
    let on = !enabled();
    change_streams(Some(on), Some(on))
}

fn change_streams(raw: Option<bool>, logs: Option<bool>) -> Result<(), String> {
    let _gate = SEND_GATE.try_lock().map_err(|_| "UDP busy; retry toggle")?;
    let mut samples = QUEUE.try_lock().map_err(|_| "Telemetry busy; retry toggle")?;
    let mut messages = LOG_QUEUE.try_lock().map_err(|_| "Logs busy; retry toggle")?;
    let previous = (raw_enabled(), logs_enabled());
    if let Some(on) = raw {
        RAW_ENABLED.store(on, Ordering::Release);
        samples.clear();
    }
    if let Some(on) = logs {
        LOG_ACTIVATION.fetch_add(1, Ordering::AcqRel);
        LOGS_ENABLED.store(on, Ordering::Release);
        LOG_DROPPED.fetch_add(messages.length as u64, Ordering::Relaxed);
        *messages = LogQueue::new();
    }
    let on = raw_enabled() || logs_enabled();
    if ENABLED.swap(on, Ordering::AcqRel) != on {
        ACTIVATION.fetch_add(1, Ordering::AcqRel);
        if !on {
            SUBSCRIBED.store(false, Ordering::Release);
            STREAM_SESSION.store(0, Ordering::Release);
            super::lan::revoke();
        } else if !start() {
            ENABLED.store(false, Ordering::Release);
            RAW_ENABLED.store(previous.0, Ordering::Release);
            LOGS_ENABLED.store(previous.1, Ordering::Release);
            return Err("Cannot start UDP worker; retry toggle".into());
        }
    }
    Ok(())
}
static QUEUE: Mutex<SampleQueue> = Mutex::new(SampleQueue::new());
static SAMPLE_DROPPED: AtomicU64 = AtomicU64::new(0);

struct SampleQueue {
    samples: [Option<Sample>; CAPACITY],
    head: usize,
    length: usize,
}
impl SampleQueue {
    const fn new() -> Self {
        Self {
            samples: [None; CAPACITY],
            head: 0,
            length: 0,
        }
    }
    fn len(&self) -> usize {
        self.length
    }
    fn is_empty(&self) -> bool {
        self.length == 0
    }
    fn clear(&mut self) {
        while self.pop().is_some() {
            note_sample_drop();
        }
    }
    fn push(&mut self, sample: Sample) -> bool {
        if self.length == CAPACITY {
            return false;
        }
        self.samples[(self.head + self.length) % CAPACITY] = Some(sample);
        self.length += 1;
        true
    }
    fn pop(&mut self) -> Option<Sample> {
        if self.length == 0 {
            return None;
        }
        let sample = self.samples[self.head].take();
        self.head = (self.head + 1) % CAPACITY;
        self.length -= 1;
        sample
    }
}

fn note_sample_drop() {
    let _ = SAMPLE_DROPPED.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
        Some(value.saturating_add(1))
    });
}
const LOG_CAPACITY: usize = 16;
const LOG_QUEUE_BYTES: usize = 512 * 1024;
static LOG_ACTIVATION: AtomicU64 = AtomicU64::new(0);
static LOG_OMITTED: AtomicU64 = AtomicU64::new(0);
static LOG_OMISSION_FIRST: AtomicU64 = AtomicU64::new(0);
static LOG_OMISSION_LAST: AtomicU64 = AtomicU64::new(0);
static LOG_QUEUE: Mutex<LogQueue> = Mutex::new(LogQueue::new());
static LOG_DROPPED: AtomicU64 = AtomicU64::new(0);
static LOG_SESSION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn set_log_session(session: u64) {
    LOG_SESSION.store(session, Ordering::Release);
    LOG_ACTIVATION.fetch_add(1, Ordering::AcqRel);
}

struct LogEnvelope {
    session: u64,
    activation: u64,
    stream: u64,
    message: String,
    log_activation: u64,
}
impl LogEnvelope {
    fn current(&self) -> bool {
        self.session == LOG_SESSION.load(Ordering::Acquire)
            && self.activation == ACTIVATION.load(Ordering::Acquire)
            && self.stream == STREAM_SESSION.load(Ordering::Acquire)
            && self.log_activation == LOG_ACTIVATION.load(Ordering::Acquire)
    }
}
static STREAM_SESSION: AtomicU64 = AtomicU64::new(0);
static LAST_SESSION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn session() -> u64 {
    STREAM_SESSION.load(Ordering::Acquire)
}

struct LogQueue {
    messages: [Option<LogEnvelope>; LOG_CAPACITY],
    bytes: usize,
    head: usize,
    length: usize,
}
impl LogQueue {
    const fn new() -> Self {
        Self {
            messages: [const { None }; LOG_CAPACITY],
            bytes: 0,
            head: 0,
            length: 0,
        }
    }
    fn push(&mut self, message: LogEnvelope) -> bool {
        if self.length == LOG_CAPACITY || self.bytes + message.message.len() > LOG_QUEUE_BYTES {
            return false;
        }
        self.bytes += message.message.len();
        self.messages[(self.head + self.length) % LOG_CAPACITY] = Some(message);
        self.length += 1;
        true
    }
    fn pop(&mut self) -> Option<LogEnvelope> {
        if self.length == 0 {
            return None;
        }
        let message = self.messages[self.head].take();
        self.bytes -= message.as_ref().map_or(0, |item| item.message.len());
        self.head = (self.head + 1) % LOG_CAPACITY;
        self.length -= 1;
        message
    }
}

/// Copy only already-produced logger output; never wait on the transport worker.
pub(crate) fn publish_log(text: &str) {
    publish_log_for_session(LOG_SESSION.load(Ordering::Acquire), text);
}

pub(crate) fn log_ticket() -> u64 {
    if logs_enabled() && ready() { LOG_ACTIVATION.load(Ordering::Acquire).wrapping_add(1) } else { 0 }
}

pub(crate) fn publish_log_with_ticket(session: u64, text: &str, ticket: u64) {
    if ticket == 0 || ticket != log_ticket() {
        if session & 1 != 0 && session == LOG_SESSION.load(Ordering::Acquire) { note_log_omission(); }
        return;
    }
    publish_log_for_session(session, text);
}

pub(crate) fn publish_log_for_session(session: u64, text: &str) {
    if session & 1 == 0 || session != LOG_SESSION.load(Ordering::Acquire) { return; }
    if !logs_enabled() || !ready() {
        note_log_omission();
        return;
    }
    if text.len() > protocol::MAX_TEXT_REPORT {
        note_log_drop();
        return;
    }
    let message = LogEnvelope {
        session,
        activation: ACTIVATION.load(Ordering::Acquire),
        stream: STREAM_SESSION.load(Ordering::Acquire),
        log_activation: LOG_ACTIVATION.load(Ordering::Acquire),
        message: text.to_owned(),
    };
    if LOG_QUEUE.try_lock().is_ok_and(|mut queue| logs_enabled() && ready() && message.current() && queue.push(message)) { return; }
    note_log_drop();
}

fn note_log_drop() { LOG_DROPPED.fetch_add(1, Ordering::Relaxed); }

fn note_log_omission() {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| time.as_micros().min(u64::MAX as u128) as u64);
    let _ = LOG_OMISSION_FIRST.compare_exchange(0, now, Ordering::Relaxed, Ordering::Relaxed);
    LOG_OMISSION_LAST.store(now, Ordering::Relaxed);
    LOG_OMITTED.fetch_add(1, Ordering::Relaxed);
}

struct TextTransfer {
    envelope: LogEnvelope,
    report: u64,
    part: u16,
    attempts: u8,
    sent: Option<Instant>,
}
impl Drop for TextTransfer {
    fn drop(&mut self) {
        if usize::from(self.part) < self.envelope.message.len().max(1).div_ceil(protocol::TEXT_CHUNK) { note_log_drop(); }
    }
}
impl TextTransfer {
    fn acknowledge(&mut self, report: u64, part: u16) -> bool {
        if self.report != report || self.part != part || self.sent.is_none() { return false; }
        self.part += 1;
        self.attempts = 0;
        self.sent = None;
        usize::from(self.part) >= self.envelope.message.len().max(1).div_ceil(protocol::TEXT_CHUNK)
    }
}

/// Starts one supervisor; failed sockets are retried without stopping the stream.
pub(crate) fn start() -> bool {
    if !enabled() {
        return false;
    }
    if STARTED.swap(true, Ordering::AcqRel) {
        return true;
    }
    if std::thread::Builder::new()
        .name("kirby-unified-udp".into())
        .stack_size(1024 * 1024)
        .spawn(|| loop {
            if !enabled() {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            if let Ok(mut status) = WORKER_STATUS.try_lock() {
                *status = Some("UDP ON: waiting for desktop4245".into());
            }
            let result = serve();
            SUBSCRIBED.store(false, Ordering::Release);
            STREAM_SESSION.store(0, Ordering::Release);
            let _ = super::lan::pump_unified(None);
            if let Err(error) = result {
                if let Ok(mut status) = WORKER_STATUS.try_lock() {
                    *status = Some(format!("UDP retry in 1 second: {error}"));
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        })
        .is_err()
    {
        STARTED.store(false, Ordering::Release);
        return false;
    }
    true
}

pub(crate) fn ready() -> bool {
    enabled() && SUBSCRIBED.load(Ordering::Acquire)
}

pub(crate) fn publish(sample: Sample) {
    if !raw_enabled() || !ready() {
        return;
    }
    if QUEUE
        .try_lock()
        .is_ok_and(|mut queue| raw_enabled() && ready() && queue.push(sample))
    {
        return;
    }
    note_sample_drop();
}

/// Valid ASMS requests alone learn a private desktop on its constant mailbox.
fn subscribe(
    subscriber: &mut Option<(SocketAddrV4, Instant)>,
    bytes: &[u8],
    peer: SocketAddr,
    now: Instant,
) -> Option<DiagnosticDatagram> {
    let SocketAddr::V4(peer) = peer else {
        return None;
    };
    let packet = DiagnosticDatagram::decode(bytes, 1)?;
    if peer.port() != protocol::DESKTOP_PORT
        || !peer.ip().is_private()
        || subscriber.is_some_and(|(current, renewed)| {
            current != peer && now.saturating_duration_since(renewed) < Duration::from_secs(3)
        })
    {
        return None;
    }
    *subscriber = Some((peer, now));
    Some(packet)
}

/// Runs bounded queues and every protocol family on exactly one nonblocking socket.
fn serve() -> std::io::Result<()> {
    let Ok(gate) = SEND_GATE.try_lock() else {
        return Ok(());
    };
    if !enabled() {
        return Ok(());
    }
    let activation = ACTIVATION.load(Ordering::Acquire);
    let socket = network::socket_result(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)))?;
    network::prepare_udp(&socket)?;
    drop(gate);
    serve_socket(socket, activation)
}

fn serve_socket(socket: UdpSocket, activation: u64) -> std::io::Result<()> {
    let Ok(gate) = SEND_GATE.try_lock() else {
        return Ok(());
    };
    if !enabled() || ACTIVATION.load(Ordering::Acquire) != activation {
        return Ok(());
    }
    let session = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| {
            time.as_nanos().min(u64::MAX as u128).max(1) as u64
        });
    let session = session.max(LAST_SESSION.load(Ordering::Relaxed).wrapping_add(1).max(1));
    LAST_SESSION.store(session, Ordering::Relaxed);
    LOG_ACTIVATION.fetch_add(1, Ordering::AcqRel);
    STREAM_SESSION.store(session, Ordering::Release);
    LOG_ACTIVATION.fetch_add(1, Ordering::AcqRel);
    drop(gate);
    if let Ok(mut queue) = QUEUE.try_lock() {
        queue.clear();
    }
    if let Ok(mut logs) = LOG_QUEUE.try_lock() {
        LOG_DROPPED.fetch_add(logs.length as u64, Ordering::Relaxed);
        *logs = LogQueue::new();
    }
    let started = Instant::now();
    let mut heartbeat = started;
    let mut subscriber = None;
    let mut sequence = 0u64;
    // Heartbeats have their own sequence so other packet families do not look like loss.
    let mut heartbeat_sequence = 0u64;
    let mut raw_sequence = 0u64;
    let mut latest_peer = None::<DiagnosticDatagram>;
    let mut text_transfer: Option<TextTransfer> = None;
    let mut report_id = 0u64;
    let mut loss_announced = 0;
    let mut received = 0u64;
    let mut last_observations = [None; 8];
    let mut request = [0; 1200];
    let mut wire = [0; 1200];
    loop {
        let Ok(gate) = SEND_GATE.try_lock() else {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        };
        if !enabled() || ACTIVATION.load(Ordering::Acquire) != activation {
            return Ok(());
        }
        if subscriber.is_some_and(|(_, renewed): (SocketAddrV4, Instant)| {
            renewed.elapsed() >= Duration::from_secs(3)
        }) {
            return Ok(());
        }
        if let Some((SocketAddr::V4(peer), bytes)) =
            super::lan::pump_unified(subscriber.map(|(peer, _)| (SocketAddr::V4(peer), session)))
        {
            send_packet(&socket, &bytes, peer)?;
        }
        for _ in 0..64 {
            match network::socket_result(socket.recv_from(&mut request)) {
                Ok((length, peer)) => {
                    if let Some(packet) =
                        subscribe(&mut subscriber, &request[..length], peer, Instant::now())
                    {
                        if latest_peer.is_some_and(|current| {
                            current.sender_session_identifier != packet.sender_session_identifier
                        }) {
                            // Rotate the Switch identity too, so old transfers cannot replay after a desktop restart.
                            return Ok(());
                        }
                        if latest_peer.is_none_or(|current| {
                            current.sender_session_identifier != packet.sender_session_identifier
                                || packet.sender_packet_sequence_number
                                    > current.sender_packet_sequence_number
                        }) {
                            latest_peer = Some(packet);
                        }
                        received = received.saturating_add(1);
                    } else if request[..length].starts_with(b"ASLA") {
                        if subscriber.is_some_and(|(current, renewed)| SocketAddr::V4(current) == peer && renewed.elapsed() < Duration::from_secs(3)) {
                            if let Some((report, part)) = protocol::decode_text_ack(&request[..length], session) {
                                if text_transfer.as_mut().is_some_and(|transfer| transfer.envelope.current() && transfer.acknowledge(report, part)) { text_transfer = None; }
                            }
                        }
                    } else if request[..length].starts_with(b"ASRQ") {
                        let lease_valid = subscriber.is_some_and(|(current, renewed)| {
                            SocketAddr::V4(current) == peer
                                && renewed.elapsed() < Duration::from_secs(3)
                        });
                        if let Some(reply) = super::lan::accept_unified_datagram(
                            &request[..length],
                            peer,
                            session,
                            lease_valid,
                        ) {
                            if let SocketAddr::V4(peer) = peer {
                                send_packet(&socket, &reply, peer)?;
                            }
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        SUBSCRIBED.store(subscriber.is_some(), Ordering::Release);
        if let Some((peer, _)) = subscriber {
            if heartbeat.elapsed() >= Duration::from_millis(10) {
                heartbeat = Instant::now();
                sequence = sequence.wrapping_add(1).max(1);
                heartbeat_sequence = heartbeat_sequence.wrapping_add(1).max(1);
                let packet = DiagnosticDatagram {
                    sender_session_identifier: session,
                    sender_packet_sequence_number: heartbeat_sequence,
                    sender_monotonic_timestamp_microseconds: started.elapsed().as_micros() as u64,
                    acknowledged_peer_packet_sequence_number: latest_peer
                        .map_or(0, |packet| packet.sender_packet_sequence_number),
                    echoed_peer_monotonic_timestamp_microseconds: latest_peer
                        .map_or(0, |packet| packet.sender_monotonic_timestamp_microseconds),
                    sender_received_packet_count: received,
                    example_application_value: 0,
                }
                .encode(2);
                send_packet(&socket, &packet, peer)?;
                if raw_enabled() {
                let context = GAME_CONTEXT
                    .try_lock()
                    .ok()
                    .and_then(|context| *context)
                    .filter(|context| context.sampled_instant.elapsed() < protocol::MAX_SAMPLE_AGE);
                send_packet(
                    &socket,
                    &protocol::encode_game_context(session, sequence, context),
                    peer,
                )?;
                let observations = FIGHTER_OBSERVATIONS
                    .try_lock()
                    .map(|observations| *observations)
                    .unwrap_or([None; 8]);
                for (entry, sample) in observations.into_iter().enumerate() {
                    let Some(sample) = sample else {
                        continue;
                    };
                    if sample.sampled_instant.elapsed() >= protocol::MAX_SAMPLE_AGE
                        || last_observations[entry] == Some(sample.sampled_instant)
                    {
                        continue;
                    }
                    sequence = sequence.wrapping_add(1).max(1);
                    let sent = send_packet(
                        &socket,
                        &protocol::encode_fighter_observation(
                            sample.observation,
                            session,
                            sequence,
                            sample.sampled_instant.elapsed().as_micros() as u64,
                        ),
                        peer,
                    )?;
                    if sent {
                        last_observations[entry] = Some(sample.sampled_instant);
                    }
                }
                }
            }
            let mut batch = [None; SAMPLE_BATCH];
            if let Ok(mut queue) = QUEUE.try_lock() {
                for sample in &mut batch {
                    *sample = queue.pop();
                    if sample.is_none() {
                        break;
                    }
                }
            }
            let batch_len = batch.iter().flatten().count();
            for (index, mut sample) in batch.into_iter().flatten().enumerate() {
                if !raw_enabled() { continue; }
                raw_sequence = raw_sequence.wrapping_add(1).max(1);
                sample.session = session;
                sample.sequence = raw_sequence;
                sample.sample_us = started.elapsed().as_micros() as u64;
                sample.dropped = SAMPLE_DROPPED.load(Ordering::Relaxed);
                if let Ok(length) = protocol::encode_detail(&sample, &mut wire) {
                    match send_packet(&socket, &wire[..length], peer) {
                        Ok(true) => {}
                        Ok(false) => note_sample_drop(),
                        Err(error) => {
                            // The remaining copied batch is discarded when this session exits.
                            for _ in index..batch_len {
                                note_sample_drop();
                            }
                            return Err(error);
                        }
                    }
                } else {
                    note_sample_drop();
                }
            }
            if text_transfer.as_ref().is_some_and(|transfer| !logs_enabled() || !transfer.envelope.current()) {
                text_transfer = None;
            }
            if logs_enabled() && text_transfer.is_none() {
                let omitted = LOG_OMITTED.swap(0, Ordering::Relaxed);
                let dropped = LOG_DROPPED.load(Ordering::Relaxed);
                let message = if omitted != 0 || dropped != loss_announced {
                    let first = LOG_OMISSION_FIRST.swap(0, Ordering::Relaxed);
                    let last = LOG_OMISSION_LAST.load(Ordering::Relaxed);
                    let text = format!("TEXT LOSS: uncaptured_reports={omitted}, interval_unix_us={first}..{last}, unrecoverable_reports_total={dropped}; no disconnected backlog; overflow/oversize/retry/session invalidation may lose whole reports.");
                    loss_announced = dropped;
                    Some(LogEnvelope { session: LOG_SESSION.load(Ordering::Acquire), activation, stream: session,
                        log_activation: LOG_ACTIVATION.load(Ordering::Acquire), message: text })
                } else { LOG_QUEUE.try_lock().ok().and_then(|mut logs| logs.pop()) };
                if let Some(envelope) = message {
                    if envelope.current() {
                        report_id = report_id.wrapping_add(1).max(1);
                        text_transfer = Some(TextTransfer { envelope, report: report_id, part: 0, attempts: 0, sent: None });
                    } else { note_log_drop(); }
                }
            }
            if let Some(transfer) = text_transfer.as_mut() {
                if transfer.sent.is_none_or(|sent| sent.elapsed() >= protocol::TEXT_RETRY) {
                    if transfer.attempts >= protocol::TEXT_ATTEMPTS {
                        text_transfer = None;
                    } else {
                        let length = protocol::encode_text_chunk(transfer.envelope.message.as_bytes(), session,
                            transfer.report, transfer.envelope.session, transfer.part,
                            LOG_DROPPED.load(Ordering::Relaxed), &mut wire).expect("bounded text report");
                        transfer.attempts += 1;
                        transfer.sent = Some(Instant::now());
                        send_packet(&socket, &wire[..length], peer)?;
                    }
                }
            }
        } else {
            if let Ok(mut queue) = QUEUE.try_lock() {
                queue.clear();
            }
            if let Ok(mut logs) = LOG_QUEUE.try_lock() {
                LOG_DROPPED.fetch_add(logs.length as u64, Ordering::Relaxed);
                *logs = LogQueue::new();
            }
        }
        drop(gate);
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// Transient UDP pressure drops a packet; permanent errors restart the supervised socket.
fn send_packet(socket: &UdpSocket, bytes: &[u8], peer: SocketAddrV4) -> std::io::Result<bool> {
    match network::socket_result(socket.send_to(bytes, peer)) {
        Ok(length) => Ok(length == bytes.len()),
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock
                    | std::io::ErrorKind::Interrupted
                    | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_private_fixed_port_heartbeats_can_lease_the_worker() {
        let packet = DiagnosticDatagram {
            sender_session_identifier: 1,
            sender_packet_sequence_number: 1,
            sender_monotonic_timestamp_microseconds: 0,
            acknowledged_peer_packet_sequence_number: 0,
            echoed_peer_monotonic_timestamp_microseconds: 0,
            sender_received_packet_count: 0,
            example_application_value: 0,
        }
        .encode(1);
        let now = Instant::now();
        let mut subscriber = None;
        assert!(subscribe(
            &mut subscriber,
            &packet,
            "192.168.1.2:4243".parse().unwrap(),
            now
        )
        .is_none());
        assert!(subscribe(
            &mut subscriber,
            &packet,
            "8.8.8.8:4245".parse().unwrap(),
            now
        )
        .is_none());
        let first = "192.168.1.2:4245".parse().unwrap();
        let second = "192.168.1.3:4245".parse().unwrap();
        assert!(subscribe(&mut subscriber, &packet, first, now).is_some());
        assert!(subscribe(&mut subscriber, &packet, second, now).is_none());
        assert!(subscribe(&mut subscriber, b"KATM SUBSCRIBE 1", first, now).is_none());
        assert!(subscribe(
            &mut subscriber,
            &packet,
            second,
            now + Duration::from_secs(3)
        )
        .is_some());
    }
    #[test]
    fn log_queue_is_bounded_fifo_and_copies_utf8_text() {
        let mut queue = LogQueue::new();
        assert!(queue.pop().is_none());
        for i in 0..LOG_CAPACITY {
            assert!(queue.push(LogEnvelope { session: 0, activation: 0, stream: 0, log_activation: 0,
                message: format!("log {i} 🦀") }));
        }
        assert!(!queue.push(LogEnvelope { session: 0, activation: 0, stream: 0, log_activation: 0,
            message: "overflow".into() }));
        for i in 0..LOG_CAPACITY { assert_eq!(queue.pop().unwrap().message, format!("log {i} 🦀")); }
        assert!(queue.pop().is_none());
        assert_eq!(queue.bytes, 0);
        for _ in 0..2 { assert!(queue.push(LogEnvelope { session: 0, activation: 0, stream: 0,
            log_activation: 0, message: "x".repeat(protocol::MAX_TEXT_REPORT) })); }
        assert!(!queue.push(LogEnvelope { session: 0, activation: 0, stream: 0,
            log_activation: 0, message: "overflow".into() }));
    }
    #[test]
    fn text_transfer_only_advances_for_matching_sent_part() {
        let mut transfer = TextTransfer { envelope: LogEnvelope { session: 1, activation: 0,
            stream: 1, log_activation: 0, message: "🦀".repeat(300) }, report: 7, part: 0,
            attempts: 0, sent: None };
        assert!(!transfer.acknowledge(7, 0));
        assert_eq!(transfer.part, 0);
        transfer.sent = Some(Instant::now());
        assert!(!transfer.acknowledge(8, 0));
        assert!(!transfer.acknowledge(7, 1));
        assert!(!transfer.acknowledge(7, 0));
        assert_eq!(transfer.part, 1);
        assert!(!transfer.acknowledge(7, 0));
        transfer.sent = Some(Instant::now());
        assert!(transfer.acknowledge(7, 1));
    }
    #[test]
    fn sample_queue_retains_complete_roster_and_wraps_without_allocating() {
        let mut queue = Box::new(SampleQueue::new());
        for sequence in 0..448 {
            assert!(queue.push(Sample {
                sequence,
                ..Sample::default()
            }));
        }
        for sequence in 0..SAMPLE_BATCH as u64 {
            assert_eq!(queue.pop().unwrap().sequence, sequence);
        }
        for sequence in 448..576 {
            assert!(queue.push(Sample {
                sequence,
                ..Sample::default()
            }));
        }
        assert!(!queue.push(Sample::default()));
        for sequence in SAMPLE_BATCH as u64..576 {
            assert_eq!(queue.pop().unwrap().sequence, sequence);
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn raw_discard_and_concurrent_drop_accounting_are_explicit() {
        let _serial = TEST_STATE.lock().unwrap();
        let before = SAMPLE_DROPPED.load(Ordering::Relaxed);
        let mut queue = Box::new(SampleQueue::new());
        assert!(queue.push(Sample::default()));
        assert!(queue.push(Sample::default()));
        queue.clear();
        queue.clear();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..100 {
                        note_sample_drop();
                    }
                });
            }
        });
        assert_eq!(SAMPLE_DROPPED.load(Ordering::Relaxed), before + 402);
    }

    #[test]
    fn master_shutdown_revokes_streams_and_discards_pending_packets() {
        let _serial = TEST_STATE.lock().unwrap();
        ENABLED.store(true, Ordering::Release);
        RAW_ENABLED.store(true, Ordering::Release);
        LOGS_ENABLED.store(true, Ordering::Release);
        SUBSCRIBED.store(true, Ordering::Release);
        STREAM_SESSION.store(42, Ordering::Release);
        set_log_session(1);
        publish(Sample::default());
        publish_log("queued before shutdown");
        let activation = ACTIVATION.load(Ordering::Acquire);
        revoke();
        assert!(!enabled() && !raw_enabled() && !logs_enabled() && !ready());
        assert_eq!(STREAM_SESSION.load(Ordering::Acquire), 0);
        assert_ne!(ACTIVATION.load(Ordering::Acquire), activation);
        publish(Sample::default());
        publish_log("after shutdown");
        assert!(QUEUE.lock().unwrap().is_empty());
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
    }

    #[test]
    fn no_subscriber_means_no_queue_and_active_queue_is_bounded() {
        let _serial = TEST_STATE.lock().unwrap();
        assert!(!enabled());
        assert!(!start());
        assert!(!STARTED.load(Ordering::Acquire));
        assert!(serve().is_ok());
        SUBSCRIBED.store(true, Ordering::Release);
        publish(Sample::default());
        publish_log("disabled with an old subscriber");
        assert!(QUEUE.lock().unwrap().is_empty());
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        ENABLED.store(true, Ordering::Release);
        RAW_ENABLED.store(true, Ordering::Release);
        LOGS_ENABLED.store(true, Ordering::Release);
        {
            let _gate = SEND_GATE.lock().unwrap();
            assert!(toggle().is_err());
            assert!(enabled());
        }
        SUBSCRIBED.store(false, Ordering::Release);
        QUEUE.lock().unwrap().clear();
        publish(Sample::default());
        publish_log("no subscriber");
        assert!(QUEUE.lock().unwrap().is_empty());
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        SUBSCRIBED.store(true, Ordering::Release);
        toggle_raw().unwrap();
        assert!(!raw_enabled() && logs_enabled() && enabled());
        for session in [0, 2] {
            set_log_session(session);
            publish_log_for_session(session, "inactive recording");
            assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        }
        set_log_session(1);
        publish(Sample::default());
        publish_log("logs only");
        assert!(QUEUE.lock().unwrap().is_empty());
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 1);
        toggle_raw().unwrap();
        toggle_logs().unwrap();
        assert!(raw_enabled() && !logs_enabled() && enabled());
        publish_log("must not forward");
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        toggle_logs().unwrap();
        let sample_dropped = SAMPLE_DROPPED.load(Ordering::Relaxed);
        for _ in 0..CAPACITY + 10 {
            publish(Sample::default());
        }
        assert_eq!(QUEUE.lock().unwrap().len(), CAPACITY);
        assert_eq!(SAMPLE_DROPPED.load(Ordering::Relaxed), sample_dropped + 10);
        {
            let _guard = QUEUE.lock().unwrap();
            publish(Sample::default());
        }
        assert_eq!(SAMPLE_DROPPED.load(Ordering::Relaxed), sample_dropped + 11);
        set_log_session(1);
        publish_log_for_session(1, "old Training session");
        let old = LOG_QUEUE.lock().unwrap().pop().unwrap();
        assert!(old.current());
        set_log_session(3);
        assert!(!old.current(), "Training transition invalidates queued logs");
        publish_log_for_session(1, "late Training session");
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        publish_log_for_session(3, "current Training session");
        let current = LOG_QUEUE.lock().unwrap().pop().unwrap();
        assert!(current.current());
        STREAM_SESSION.store(9, Ordering::Release);
        assert!(!current.current(), "desktop reconnect invalidates queued logs");
        STREAM_SESSION.store(current.stream, Ordering::Release);
        let ticket = log_ticket();
        LOG_ACTIVATION.fetch_add(1, Ordering::AcqRel);
        let omitted = LOG_OMITTED.load(Ordering::Relaxed);
        publish_log_with_ticket(3, "deferred before reconnect", ticket);
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        assert_eq!(LOG_OMITTED.load(Ordering::Relaxed), omitted + 1);
        let dropped = LOG_DROPPED.load(Ordering::Relaxed);
        {
            let _guard = LOG_QUEUE.lock().unwrap();
            publish_log("contended");
        }
        for _ in 0..LOG_CAPACITY + 5 {
            publish_log("copied");
        }
        assert_eq!(LOG_QUEUE.lock().unwrap().length, LOG_CAPACITY);
        assert_eq!(LOG_DROPPED.load(Ordering::Relaxed), dropped + 6);
        *LOG_QUEUE.lock().unwrap() = LogQueue::new();
        STREAM_SESSION.store(7, Ordering::Release);
        let previous_activation = ACTIVATION.load(Ordering::Acquire);
        toggle().unwrap();
        assert!(!enabled() && !ready());
        assert_eq!(session(), 0);
        let activation = ACTIVATION.load(Ordering::Acquire);
        assert_eq!(activation, previous_activation.wrapping_add(1));
        assert!(!current.current(), "UDP reactivation invalidates queued logs");
        QUEUE.lock().unwrap().clear();

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        network::prepare_udp(&socket).unwrap();
        let address = socket.local_addr().unwrap();
        ENABLED.store(true, Ordering::Release);
        let (finished, result) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            finished.send(serve_socket(socket, activation)).unwrap();
        });
        let deadline = Instant::now() + Duration::from_secs(2);
        while session() == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_ne!(session(), 0);
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        for _ in 0..128 {
            client.send_to(b"malformed", address).unwrap();
        }
        while toggle().is_err() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!enabled());
        assert!(result.recv_timeout(Duration::from_secs(2)).unwrap().is_ok());
        worker.join().unwrap();
        assert!(UdpSocket::bind(address).is_ok(), "disabled worker must release its socket");
        let stale = UdpSocket::bind("127.0.0.1:0").unwrap();
        ENABLED.store(true, Ordering::Release);
        assert!(serve_socket(stale, activation).is_ok(), "old activation cannot restart after OFF/ON");
        toggle().unwrap();
    }
}
