//! Diagnostic-only UDP snapshots, independent of Training permissions and state.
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
/// A small status string is independent of Training permissions and menus.
pub(crate) fn status() -> Option<String> {
    WORKER_STATUS
        .try_lock()
        .ok()
        .and_then(|status| status.clone())
}

// One full bounded roster (16 fighters + 32 projectiles), attack groups and policy details.
const CAPACITY: usize = 512;
const SAMPLE_BATCH: usize = 64;
static STARTED: AtomicBool = AtomicBool::new(false);
static SUBSCRIBED: AtomicBool = AtomicBool::new(false);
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
static STREAM_SESSION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn session() -> u64 {
    STREAM_SESSION.load(Ordering::Acquire)
}

struct LogQueue {
    messages: [Option<telemetry::LogMessage>; LOG_CAPACITY],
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
    fn push(&mut self, message: telemetry::LogMessage) -> bool {
        if self.length == LOG_CAPACITY {
            return false;
        }
        self.messages[(self.head + self.length) % LOG_CAPACITY] = Some(message);
        self.length += 1;
        true
    }
    fn pop(&mut self) -> Option<telemetry::LogMessage> {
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
    if !ready() {
        return;
    }
    if LOG_QUEUE
        .try_lock()
        .is_ok_and(|mut queue| queue.push(protocol::bounded_log(text)))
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
pub(crate) fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if std::thread::Builder::new()
        .name("kirby-unified-udp".into())
        .stack_size(1024 * 1024)
        .spawn(|| loop {
            if let Ok(mut status) = WORKER_STATUS.try_lock() {
                *status = Some("Always-on UDP: waiting for desktop4245".into());
            }
            let result = serve();
            SUBSCRIBED.store(false, Ordering::Release);
            STREAM_SESSION.store(0, Ordering::Release);
            let _ = super::lan::pump_unified(None);
            if let Ok(mut status) = WORKER_STATUS.try_lock() {
                *status = Some(format!(
                    "Always-on UDP retry in 1 second: {:?}",
                    result.err()
                ));
            }
            std::thread::sleep(Duration::from_secs(1));
        })
        .is_err()
    {
        STARTED.store(false, Ordering::Release);
    }
}

pub(crate) fn ready() -> bool {
    SUBSCRIBED.load(Ordering::Acquire)
}

pub(crate) fn publish(sample: Sample) {
    if !ready() {
        return;
    }
    if QUEUE
        .try_lock()
        .is_ok_and(|mut queue| ready() && queue.push(sample))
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
    let socket = network::socket_result(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)))?;
    network::prepare_udp(&socket)?;
    let session = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| {
            time.as_nanos().min(u64::MAX as u128).max(1) as u64
        });
    STREAM_SESSION.store(session, Ordering::Release);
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
        if subscriber.is_some_and(|(_, renewed): (SocketAddrV4, Instant)| {
            renewed.elapsed() >= Duration::from_secs(3)
        }) {
            subscriber = None;
            latest_peer = None;
        }
        let _ =
            super::lan::pump_unified(subscriber.map(|(peer, _)| (SocketAddr::V4(peer), session)))
                .map(|(peer, bytes)| socket.send_to(&bytes, peer));
        for _ in 0..64 {
            match network::socket_result(socket.recv_from(&mut request)) {
                Ok((length, peer)) => {
                    if let Some(packet) =
                        subscribe(&mut subscriber, &request[..length], peer, Instant::now())
                    {
                        if latest_peer.is_none_or(|current| {
                            current.sender_session_identifier != packet.sender_session_identifier
                        }) {
                            last_observations.fill(None);
                            let _ = super::lan::pump_unified(None);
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
                            let _ = network::socket_result(socket.send_to(&reply, peer));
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
                    send_packet(
                        &socket,
                        &protocol::encode_fighter_observation(
                            sample.observation,
                            session,
                            sequence,
                            sample.sampled_instant.elapsed().as_micros() as u64,
                        ),
                        peer,
                    )?;
                    last_observations[entry] = Some(sample.sampled_instant);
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
                sequence = sequence.wrapping_add(1).max(1);
                sample.session = session;
                sample.sequence = sequence;
                sample.sample_us = started.elapsed().as_micros() as u64;
                sample.dropped = SAMPLE_DROPPED.load(Ordering::Relaxed);
                if let Ok(length) = protocol::encode_detail(&sample, &mut wire) {
                    send_packet(&socket, &wire[..length], peer)?;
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
                sequence = sequence.wrapping_add(1).max(1);
                if let Ok(length) = protocol::encode_log(
                    &message,
                    session,
                    sequence,
                    LOG_DROPPED.load(Ordering::Relaxed),
                    &mut wire,
                ) {
                    send_packet(&socket, &wire[..length], peer)?;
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
        std::thread::sleep(Duration::from_millis(1));
    }
}
/// Transient UDP pressure drops a packet; permanent errors restart the supervised socket.
fn send_packet(socket: &UdpSocket, bytes: &[u8], peer: SocketAddrV4) -> std::io::Result<()> {
    match network::socket_result(socket.send_to(bytes, peer)) {
        Ok(length) if length == bytes.len() => Ok(()),
        Ok(_) => {
            note_sample_drop();
            Ok(())
        }
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::WouldBlock
                    | std::io::ErrorKind::Interrupted
                    | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            note_sample_drop();
            Ok(())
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
        let mut wire = [0; telemetry::LOG_PACKET_LEN];
        for i in 0..LOG_CAPACITY {
            assert!(queue.push(telemetry::LogMessage::new(&format!("log {i} 🦀"))));
        }
        assert!(!queue.push(telemetry::LogMessage::new("overflow")));
        for i in 0..LOG_CAPACITY {
            let message = queue.pop().unwrap();
            let n = telemetry::encode_log(&message, 1, i as u64, 0, &mut wire).unwrap();
            assert_eq!(
                telemetry::decode_log(&wire[..n]).unwrap().text,
                format!("log {i} 🦀")
            );
        }
        assert!(queue.pop().is_none());
        assert!(queue.push(telemetry::LogMessage::new("wrapped")));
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
        SUBSCRIBED.store(false, Ordering::Release);
        QUEUE.lock().unwrap().clear();
        publish(Sample::default());
        publish_log("no subscriber");
        assert!(QUEUE.lock().unwrap().is_empty());
        assert_eq!(LOG_QUEUE.lock().unwrap().length, 0);
        SUBSCRIBED.store(true, Ordering::Release);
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
        SUBSCRIBED.store(false, Ordering::Release);
        QUEUE.lock().unwrap().clear();
    }
}
