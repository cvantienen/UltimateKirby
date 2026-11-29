//! Diagnostic-only UDP snapshots, independent of Training permissions and state.
#[path = "network.rs"]
mod network;
use kirby_assist_core::telemetry::{self, Sample};
use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Mutex},
    time::{Duration, Instant},
};

const PORT: u16 = 4244;

const CAPACITY: usize = 32;
static STARTED: AtomicBool = AtomicBool::new(false);
static SUBSCRIBED: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Vec<Sample>> = Mutex::new(Vec::new());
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
        Self { messages: [None; LOG_CAPACITY], head: 0, length: 0 }
    }
    fn push(&mut self, message: telemetry::LogMessage) -> bool {
        if self.length == LOG_CAPACITY { return false; }
        self.messages[(self.head + self.length) % LOG_CAPACITY] = Some(message);
        self.length += 1;
        true
    }
    fn pop(&mut self) -> Option<telemetry::LogMessage> {
        if self.length == 0 { return None; }
        let message = self.messages[self.head].take();
        self.head = (self.head + 1) % LOG_CAPACITY;
        self.length -= 1;
        message
    }
}

/// Copy only already-produced logger output; never wait on the transport worker.
pub(crate) fn publish_log(text: &str) {
    if !ready() { return; }
    if LOG_QUEUE.try_lock().is_ok_and(|mut queue| queue.push(telemetry::LogMessage::new(text))) {
        return;
    }
    note_log_drop();
}

// Bounded single attempt: contention may undercount, but never blocks producers.
fn note_log_drop() {
    let previous = LOG_DROPPED.load(Ordering::Relaxed);
    let _ = LOG_DROPPED.compare_exchange(previous, previous.saturating_add(1),
        Ordering::Relaxed, Ordering::Relaxed);
}

pub(crate) fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if std::thread::Builder::new().name("kirby-readonly-stream".into())
        .stack_size(256 * 1024).spawn(|| {
            let _ = serve();
            SUBSCRIBED.store(false, Ordering::Release);
            STREAM_SESSION.store(0, Ordering::Release);
            STARTED.store(false, Ordering::Release);
        }).is_err() {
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
    if let Ok(mut queue) = QUEUE.try_lock() {
        if queue.len() < CAPACITY {
            queue.push(sample);
        }
    }
}

fn subscribe(subscriber: &mut Option<(SocketAddrV4, Instant)>, bytes: &[u8], peer: SocketAddr, now: Instant) {
    let SocketAddr::V4(peer) = peer else { return; };
    if bytes == telemetry::SUBSCRIPTION && telemetry::private_peer(peer)
        && subscriber.is_none_or(|(current, renewed)| current == peer
            || now.saturating_duration_since(renewed) >= telemetry::SUBSCRIBER_LEASE) {
        *subscriber = Some((peer, now));
    }
}

fn serve() -> std::io::Result<()> {
    let socket = network::socket_result(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT)))?;
    network::prepare_udp(&socket)?;
    let mut subscriber: Option<(SocketAddrV4, Instant)> = None;
    let mut request = [0; 64];
    let mut wire = [0; 1200];
    let started = Instant::now();
    let session = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |time| time.as_nanos().min(u64::MAX as u128).max(1) as u64);
    STREAM_SESSION.store(session, Ordering::Release);
    let mut sequence = 0u64;
    let mut heartbeat = Instant::now();
    loop {
        for _ in 0..16 {
            match network::socket_result(socket.recv_from(&mut request)) {
                Ok((n, peer)) => subscribe(&mut subscriber, &request[..n], peer, Instant::now()),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        if subscriber.is_some_and(|(_, renewed)| renewed.elapsed() >= telemetry::SUBSCRIBER_LEASE) {
            subscriber = None;
        }
        SUBSCRIBED.store(subscriber.is_some(), Ordering::Release);
        let mut batch = QUEUE.lock().map(|mut queue| std::mem::take(&mut *queue))
            .unwrap_or_default();
        if let Some((peer, _)) = subscriber {
            if batch.is_empty() && heartbeat.elapsed() >= Duration::from_secs(1) {
                batch.push(Sample { object_id: u32::MAX, kind: -1, ..Sample::default() });
            }
            if !batch.is_empty() {
                heartbeat = Instant::now();
            }
            for mut sample in batch {
                sequence = sequence.wrapping_add(1);
                sample.session = session;
                sample.sequence = sequence;
                sample.sample_us = started.elapsed().as_micros() as u64;
                if let Ok(n) = telemetry::encode(&sample, &[], &mut wire) {
                    let _ = network::socket_result(socket.send_to(&wire[..n], peer));
                }
            }
        }
        // All snapshots go first; logs have their own bounded queue and send quota.
        if let Ok(mut logs) = LOG_QUEUE.try_lock() {
            if let Some((peer, _)) = subscriber {
                for _ in 0..LOG_BATCH {
                    let Some(message) = logs.pop() else { break; };
                    sequence = sequence.wrapping_add(1);
                    if let Ok(n) = telemetry::encode_log(&message, session, sequence,
                        LOG_DROPPED.load(Ordering::Relaxed), &mut wire) {
                        if network::socket_result(socket.send_to(&wire[..n], peer)).is_err() {
                            note_log_drop();
                        }
                    }
                }
            } else {
                *logs = LogQueue::new();
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subscription_rejects_public_peers_and_takeover_until_expiry() {
        let now = Instant::now();
        let mut subscriber = None;
        let first = "192.168.1.20:1234".parse().unwrap();
        let second = "192.168.1.21:1234".parse().unwrap();
        subscribe(&mut subscriber, telemetry::SUBSCRIPTION, "8.8.8.8:1234".parse().unwrap(), now);
        assert!(subscriber.is_none());
        subscribe(&mut subscriber, b"invalid", first, now);
        assert!(subscriber.is_none());
        subscribe(&mut subscriber, telemetry::SUBSCRIPTION, first, now);
        subscribe(&mut subscriber, telemetry::SUBSCRIPTION, second, now);
        assert_eq!(SocketAddr::V4(subscriber.unwrap().0), first);
        subscribe(&mut subscriber, telemetry::SUBSCRIPTION, second, now + telemetry::SUBSCRIBER_LEASE);
        assert_eq!(SocketAddr::V4(subscriber.unwrap().0), second);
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
            assert_eq!(telemetry::decode_log(&wire[..n]).unwrap().text, format!("log {i} 🦀"));
        }
        assert!(queue.pop().is_none());
        assert!(queue.push(telemetry::LogMessage::new("wrapped")));
        assert!(queue.pop().is_some());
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
        for _ in 0..CAPACITY + 10 { publish(Sample::default()); }
        assert_eq!(QUEUE.lock().unwrap().len(), CAPACITY);
        let dropped = LOG_DROPPED.load(Ordering::Relaxed);
        {
            let _guard = LOG_QUEUE.lock().unwrap();
            publish_log("contended");
        }
        for _ in 0..LOG_CAPACITY + 5 { publish_log("copied"); }
        assert_eq!(LOG_QUEUE.lock().unwrap().length, LOG_CAPACITY);
        assert_eq!(LOG_DROPPED.load(Ordering::Relaxed), dropped + 6);
        *LOG_QUEUE.lock().unwrap() = LogQueue::new();
        SUBSCRIBED.store(false, Ordering::Release);
        QUEUE.lock().unwrap().clear();
    }
}
