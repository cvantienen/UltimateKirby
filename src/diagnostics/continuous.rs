//! Menu-controlled UDP transport; editor permissions remain independently scoped to Training.
#[path = "network.rs"]
mod network;
use kirby_assist_core::{
    telemetry::{self, Sample},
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
static RUNTIME_ACTIVE: AtomicBool = AtomicBool::new(true);

pub(crate) fn set_runtime_active(active: bool) {
    RUNTIME_ACTIVE.store(active, Ordering::Release);
    if !active {
        ACTIVATION.fetch_add(1, Ordering::AcqRel);
        SUBSCRIBED.store(false, Ordering::Release);
        STREAM_SESSION.store(0, Ordering::Release);
        super::lan::revoke();
    }
}
static RAW_ENABLED: AtomicBool = AtomicBool::new(false);
static LOGS_ENABLED: AtomicBool = AtomicBool::new(false);
static ACTIVATION: AtomicU64 = AtomicU64::new(0);
static SEND_GATE: Mutex<()> = Mutex::new(());
#[cfg(test)]
pub(crate) static TEST_STATE: Mutex<()> = Mutex::new(());
static SUBSCRIBED: AtomicBool = AtomicBool::new(false);

pub(crate) fn enabled() -> bool {
    RUNTIME_ACTIVE.load(Ordering::Acquire) && ENABLED.load(Ordering::Acquire)
}

pub(crate) fn raw_enabled() -> bool {
    RUNTIME_ACTIVE.load(Ordering::Acquire) && RAW_ENABLED.load(Ordering::Acquire)
}

pub(crate) fn logs_enabled() -> bool {
    RUNTIME_ACTIVE.load(Ordering::Acquire) && LOGS_ENABLED.load(Ordering::Acquire)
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
        LOGS_ENABLED.store(on, Ordering::Release);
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
        while self.pop().is_some() {}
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
    let previous = SAMPLE_DROPPED.load(Ordering::Relaxed);
    let _ = SAMPLE_DROPPED.compare_exchange(
        previous,
        previous.saturating_add(1),
        Ordering::Relaxed,
        Ordering::Relaxed,
    );
}
const LOG_CAPACITY: usize = 16;
const LOG_BATCH: usize = 4;
static LOG_QUEUE: Mutex<LogQueue> = Mutex::new(LogQueue::new());
static LOG_DROPPED: AtomicU64 = AtomicU64::new(0);
static LOG_SESSION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn set_log_session(session: u64) {
    LOG_SESSION.store(session, Ordering::Release);
}

#[derive(Clone, Copy)]
struct LogEnvelope {
    session: u64,
    activation: u64,
    stream: u64,
    message: telemetry::LogMessage,
}
impl LogEnvelope {
    fn current(&self) -> bool {
        self.session == LOG_SESSION.load(Ordering::Acquire)
            && self.activation == ACTIVATION.load(Ordering::Acquire)
            && self.stream == STREAM_SESSION.load(Ordering::Acquire)
    }
}
static STREAM_SESSION: AtomicU64 = AtomicU64::new(0);
static LAST_SESSION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn session() -> u64 {
    STREAM_SESSION.load(Ordering::Acquire)
}

struct LogQueue {
    messages: [Option<LogEnvelope>; LOG_CAPACITY],
    head: usize,
    length: usize,
}
impl LogQueue {
    const fn new() -> Self {
        Self {
            messages: [None; LOG_CAPACITY],
            head: 0,
            length: 0,
        }
    }
    fn push(&mut self, message: LogEnvelope) -> bool {
        if self.length == LOG_CAPACITY {
            return false;
        }
        self.messages[(self.head + self.length) % LOG_CAPACITY] = Some(message);
        self.length += 1;
        true
    }
    fn pop(&mut self) -> Option<LogEnvelope> {
        if self.length == 0 {
            return None;
        }
        let message = self.messages[self.head].take();
        self.head = (self.head + 1) % LOG_CAPACITY;
        self.length -= 1;
        message
    }
}

/// Copy only already-produced logger output; never wait on the transport worker.
pub(crate) fn publish_log(text: &str) {
    publish_log_for_session(LOG_SESSION.load(Ordering::Acquire), text);
}

pub(crate) fn publish_log_for_session(session: u64, text: &str) {
    let activation = ACTIVATION.load(Ordering::Acquire);
    if !logs_enabled() || !ready() || session != LOG_SESSION.load(Ordering::Acquire) {
        return;
    }
    let message = LogEnvelope {
        session,
        activation,
        stream: STREAM_SESSION.load(Ordering::Acquire),
        message: protocol::bounded_log(text),
    };
    if LOG_QUEUE
        .try_lock()
        .is_ok_and(|mut queue| logs_enabled() && ready() && message.current() && queue.push(message))
    {
        return;
    }
    note_log_drop();
}

// Bounded single attempt: contention may undercount, but never blocks producers.
fn note_log_drop() {
    let previous = LOG_DROPPED.load(Ordering::Relaxed);
    let _ = LOG_DROPPED.compare_exchange(
        previous,
        previous.saturating_add(1),
        Ordering::Relaxed,
        Ordering::Relaxed,
    );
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
    STREAM_SESSION.store(session, Ordering::Release);
    drop(gate);
    if let Ok(mut queue) = QUEUE.try_lock() {
        queue.clear();
    }
    if let Ok(mut logs) = LOG_QUEUE.try_lock() {
        *logs = LogQueue::new();
    }
    let started = Instant::now();
    let mut heartbeat = started;
    let mut subscriber = None;
    let mut sequence = 0u64;
    // Heartbeats have their own sequence so other packet families do not look like loss.
    let mut heartbeat_sequence = 0u64;
    let mut latest_peer = None::<DiagnosticDatagram>;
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
            for mut sample in batch.into_iter().flatten() {
                if !raw_enabled() { continue; }
                sequence = sequence.wrapping_add(1).max(1);
                sample.session = session;
                sample.sequence = sequence;
                sample.sample_us = started.elapsed().as_micros() as u64;
                sample.dropped = SAMPLE_DROPPED.load(Ordering::Relaxed);
                if let Ok(length) = protocol::encode_detail(&sample, &mut wire) {
                    if !send_packet(&socket, &wire[..length], peer)? {
                        note_sample_drop();
                    }
                } else {
                    note_sample_drop();
                }
            }
            let mut messages = [None; LOG_BATCH];
            if let Ok(mut logs) = LOG_QUEUE.try_lock() {
                for message in &mut messages {
                    *message = logs.pop();
                }
            }
            for message in messages.into_iter().flatten() {
                if !logs_enabled() || !message.current() {
                    continue;
                }
                sequence = sequence.wrapping_add(1).max(1);
                if let Ok(length) = protocol::encode_log(
                    &message.message,
                    session,
                    sequence,
                    LOG_DROPPED.load(Ordering::Relaxed),
                    &mut wire,
                ) {
                    match send_packet(&socket, &wire[..length], peer) {
                        Ok(true) => {}
                        Ok(false) => note_log_drop(),
                        Err(error) => {
                            note_log_drop();
                            return Err(error);
                        }
                    }
                } else {
                    note_log_drop();
                }
            }
        } else {
            if let Ok(mut queue) = QUEUE.try_lock() {
                queue.clear();
            }
            if let Ok(mut logs) = LOG_QUEUE.try_lock() {
                *logs = LogQueue::new();
            }
        }
        drop(gate);
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// Transient UDP pressure drops a packet; permanent errors restart the supervised socket.
fn send_packet(socket: &UdpSocket, bytes: &[u8], peer: SocketAddrV4) -> std::io::Result<bool> {
    if !enabled() { return Ok(false); }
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
    fn master_off_revokes_streams_and_blocks_final_send_without_losing_preferences() {
        let _serial = TEST_STATE.lock().unwrap();
        ENABLED.store(true, Ordering::Release);
        RAW_ENABLED.store(true, Ordering::Release);
        LOGS_ENABLED.store(true, Ordering::Release);
        SUBSCRIBED.store(true, Ordering::Release);
        STREAM_SESSION.store(42, Ordering::Release);
        let activation = ACTIVATION.load(Ordering::Acquire);
        set_runtime_active(false);
        assert!(!enabled() && !raw_enabled() && !logs_enabled() && !ready());
        assert_eq!(session(), 0);
        assert_ne!(ACTIVATION.load(Ordering::Acquire), activation);
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver.set_nonblocking(true).unwrap();
        let SocketAddr::V4(peer) = receiver.local_addr().unwrap() else { unreachable!() };
        assert!(!send_packet(&socket, b"disabled", peer).unwrap());
        assert_eq!(receiver.recv_from(&mut [0; 16]).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        set_runtime_active(true);
        assert!(enabled() && raw_enabled() && logs_enabled());
        assert!(!ready(), "ON requires a fresh subscription");
        ENABLED.store(false, Ordering::Release);
        RAW_ENABLED.store(false, Ordering::Release);
        LOGS_ENABLED.store(false, Ordering::Release);
        ACTIVATION.store(activation, Ordering::Release);
    }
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
        let mut wire = [0; telemetry::LOG_PACKET_LEN];
        for i in 0..LOG_CAPACITY {
            assert!(queue.push(LogEnvelope {
                session: 0,
                activation: 0,
                stream: 0,
                message: telemetry::LogMessage::new(&format!("log {i} 🦀")),
            }));
        }
        let envelope = LogEnvelope {
            session: 0,
            activation: 0,
            stream: 0,
            message: telemetry::LogMessage::new("overflow"),
        };
        assert!(!queue.push(envelope));
        for i in 0..LOG_CAPACITY {
            let message = queue.pop().unwrap();
            let n = telemetry::encode_log(&message.message, 1, i as u64, 0, &mut wire).unwrap();
            assert_eq!(
                telemetry::decode_log(&wire[..n]).unwrap().text,
                format!("log {i} 🦀")
            );
        }
        assert!(queue.pop().is_none());
        assert!(queue.push(envelope));
        assert!(queue.pop().is_some());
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
        toggle().unwrap();
        assert!(!enabled() && !ready());
        assert_eq!(session(), 0);
        assert_eq!(ACTIVATION.load(Ordering::Acquire), 1);
        assert!(!current.current(), "UDP reactivation invalidates queued logs");
        QUEUE.lock().unwrap().clear();

        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        network::prepare_udp(&socket).unwrap();
        let address = socket.local_addr().unwrap();
        ENABLED.store(true, Ordering::Release);
        let (finished, result) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            finished.send(serve_socket(socket, 1)).unwrap();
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
        assert!(serve_socket(stale, 1).is_ok(), "old activation cannot restart after OFF/ON");
        toggle().unwrap();
    }
}
