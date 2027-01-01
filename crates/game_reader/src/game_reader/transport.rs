//! One trusted LAN observer. Only the worker owns sockets; callbacks never wait for it.
use std::{
    collections::VecDeque,
    io::{self, ErrorKind},
    net::IpAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*},
        Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(test)]
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
};
#[cfg(not(test))]
use switch_socket::Socket as TcpStream;

const PORT: u16 = 42420;
const HEADER: usize = 60;
const LIMIT: usize = 512 * 1024;
const HELLO: u8 = 1;
const FRAME: u8 = 2;
const END: u8 = 3;
const HEARTBEAT: u8 = 4;
const SLOTS: usize = 8;
const POLL: Duration = Duration::from_millis(2);
static ENABLED: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static ERROR: AtomicBool = AtomicBool::new(false);
static SESSION: AtomicU64 = AtomicU64::new(0);
// A worker can finish the hello while the user switches TCP off and back on.
static SESSION_EPOCH: AtomicU64 = AtomicU64::new(0);
static NEXT: AtomicU64 = AtomicU64::new(1);
static EPOCH: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static DROPS: AtomicU64 = AtomicU64::new(0);
static FAILURES: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static QUEUED: AtomicUsize = AtomicUsize::new(0);
static FPS: AtomicU64 = AtomicU64::new(0);
static RATE: AtomicU64 = AtomicU64::new(0);
static QUEUE: OnceLock<Mutex<Queue>> = OnceLock::new();

// The standalone rustc harness runs the transport without the plugin SDK.
#[cfg(not(test))]
pub fn status() -> game_reader_api::Status {
    game_reader_api::Status {
        enabled: ENABLED.load(Acquire),
        connected: session() != 0,
        error: ERROR.load(Relaxed),
        frames: FRAMES.load(Relaxed),
        dropped: DROPS.load(Relaxed),
        read_failures: FAILURES.load(Relaxed),
        queued: QUEUED.load(Relaxed),
        bytes: BYTES.load(Relaxed),
        fps: FPS.load(Relaxed),
        bytes_per_sec: RATE.load(Relaxed),
        ..Default::default()
    }
}

pub fn session() -> u64 {
    let id = SESSION.load(Acquire);
    if id != 0 && active(SESSION_EPOCH.load(Relaxed)) { id } else { 0 }
}
pub fn dropped() {
    DROPS.fetch_add(1, Relaxed);
}
pub fn read_failures(n: u64) {
    FAILURES.fetch_add(n, Relaxed);
}

pub fn set_enabled(on: bool) {
    if ENABLED.swap(on, AcqRel) == on {
        return;
    }
    EPOCH.fetch_add(1, AcqRel);
    SESSION.store(0, Release);
    ERROR.store(false, Relaxed);
    if on
        && !STARTED.swap(true, AcqRel)
        && thread::Builder::new()
            .name("game-reader-tcp".into())
            .stack_size(128 * 1024)
            .spawn(worker)
            .is_err()
    {
        STARTED.store(false, Release);
        ENABLED.store(false, Release);
        ERROR.store(true, Relaxed);
    }
}

pub(super) trait Frame: Send + std::any::Any {
    fn encode(&mut self, out: &mut Vec<u8>) -> bool;
}

struct Slot {
    packet: Vec<u8>,
    boundary: bool,
    deferred: bool,
    frame: Option<Box<dyn Frame>>,
}

struct Queue {
    free: Vec<Slot>,
    ready: VecDeque<Slot>,
    generation: Option<u64>,
    origin: Instant,
}

impl Queue {
    fn new() -> Self {
        Self {
            free: (0..SLOTS)
                .map(|_| Slot {
                    packet: Vec::with_capacity(HEADER + 16),
                    boundary: false,
                    deferred: false,
                    frame: None,
                })
                .collect(),
            ready: VecDeque::with_capacity(SLOTS),
            generation: None,
            origin: Instant::now(),
        }
    }

    fn discard_pending(&mut self) {
        self.free.extend(self.ready.drain(..));
        self.generation = None;
    }

    fn reserve(&mut self, kind: u8, generation: u64) -> Option<&mut Slot> {
        // The first accepted frame is the start marker. Evict only ordinary
        // work, appending the new boundary after every surviving packet.
        let boundary = kind == END || (kind == FRAME && self.generation != Some(generation));
        let mut slot = match self.free.pop() {
            Some(slot) => slot,
            None if boundary => {
                let victim = self.ready.iter().position(|s| !s.boundary)?;
                dropped();
                self.ready.remove(victim)?
            }
            None => return None,
        };
        if kind == FRAME {
            self.generation = Some(generation);
        }
        if kind == END && self.generation == Some(generation) {
            self.generation = None;
        }
        slot.boundary = boundary;
        slot.deferred = false;
        let packet = &mut slot.packet;
        packet.clear();
        packet.resize(HEADER, 0);
        packet[5] = kind;
        packet[28..36].copy_from_slice(&generation.to_le_bytes());
        packet[36..44].copy_from_slice(&(self.origin.elapsed().as_micros() as u64).to_le_bytes());
        self.ready.push_back(slot);
        self.ready.back_mut()
    }

    fn push(&mut self, kind: u8, generation: u64, payload: &[u8]) -> bool {
        if payload.len() > LIMIT {
            return false;
        }
        let Some(slot) = self.reserve(kind, generation) else {
            return false;
        };
        slot.packet.extend_from_slice(payload);
        true
    }
}

pub(super) fn defer<T: Frame + Default>(
    id: u64,
    generation: u64,
    copy: impl FnOnce(&mut T),
) -> bool {
    let Some(mut q) = QUEUE.get().and_then(|q| q.try_lock().ok()) else {
        return false;
    };
    if id == 0 || session() != id {
        return false;
    }
    let Some(slot) = q.reserve(FRAME, generation) else {
        return false;
    };
    let frame = slot.frame.get_or_insert_with(|| Box::<T>::default());
    let erased: &mut dyn std::any::Any = frame.as_mut();
    copy(
        erased
            .downcast_mut::<T>()
            .expect("one recorder type per queue"),
    );
    slot.deferred = true;
    QUEUED.store(q.ready.len(), Relaxed);
    true
}

pub fn publish(id: u64, kind: u8, generation: u64, payload: &[u8]) -> bool {
    let Some(mut q) = QUEUE.get().and_then(|q| q.try_lock().ok()) else {
        return false;
    };
    if id == 0 || session() != id || !q.push(kind, generation, payload) {
        return false;
    }
    QUEUED.store(q.ready.len(), Relaxed);
    true
}

fn header(packet: &mut [u8], id: u64, seq: u64) {
    let size = (packet.len() - HEADER) as u32;
    packet[..5].copy_from_slice(b"KBTM\x01");
    packet[8..12].copy_from_slice(&size.to_le_bytes());
    packet[12..20].copy_from_slice(&id.to_le_bytes());
    packet[20..28].copy_from_slice(&seq.to_le_bytes());
    packet[44..52].copy_from_slice(&DROPS.load(Relaxed).to_le_bytes());
    packet[52..60].copy_from_slice(&FAILURES.load(Relaxed).to_le_bytes());
}

fn active(epoch: u64) -> bool {
    ENABLED.load(Acquire) && EPOCH.load(Acquire) == epoch
}

fn send(socket: &mut TcpStream, mut bytes: &[u8], epoch: u64) -> io::Result<()> {
    let start = Instant::now();
    while !bytes.is_empty() {
        if !active(epoch) || start.elapsed() > Duration::from_millis(500) {
            return Err(ErrorKind::TimedOut.into());
        }
        match socket.write(bytes) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(POLL),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn serve(mut socket: TcpStream, epoch: u64, queue: &Mutex<Queue>) -> io::Result<()> {
    #[cfg(test)]
    socket.set_nonblocking(true)?;
    #[cfg(test)]
    socket.set_nodelay(true)?;
    ERROR.store(false, Relaxed);
    let id = NEXT.fetch_add(1, Relaxed);
    let mut control = [0; HEADER];
    control[5] = HELLO;
    header(&mut control, id, 0);
    send(&mut socket, &control, epoch)?;
    let origin = Instant::now();
    queue.lock().unwrap().origin = origin;
    SESSION_EPOCH.store(epoch, Relaxed);
    SESSION.store(id, Release);
    let mut encoded = Vec::with_capacity(LIMIT);
    let mut outgoing = Vec::with_capacity(HEADER + LIMIT);
    let mut seq = 1;
    let mut last = origin;
    let mut frames = 0;
    let mut bytes = 0;
    #[cfg(not(test))]
    let mut screens = super::screens::Screens::default();
    while active(epoch) {
        #[cfg(not(test))]
        screens.poll(id);
        #[cfg(not(test))]
        if socket.disconnected()? {
            break;
        }
        #[cfg(test)]
        match socket.read(&mut [0]) {
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => (),
            _ => break,
        }
        if last.elapsed() >= Duration::from_secs(1) {
            let seconds = last.elapsed().as_secs_f64();
            FPS.store((frames as f64 / seconds).round() as u64, Relaxed);
            RATE.store((bytes as f64 / seconds) as u64, Relaxed);
            last = Instant::now();
            frames = 0;
            bytes = 0;
            let mut q = queue.lock().unwrap();
            if q.ready.is_empty() {
                q.push(HEARTBEAT, 0, &[]);
            }
        }
        let packet = {
            let mut q = queue.lock().unwrap();
            let p = q.ready.pop_front();
            QUEUED.store(q.ready.len(), Relaxed);
            p
        };
        let Some(mut slot) = packet else {
            thread::sleep(POLL);
            continue;
        };
        outgoing.clear();
        outgoing.extend_from_slice(&slot.packet);
        if slot.deferred {
            encoded.clear();
            if !slot.frame.as_mut().is_some_and(|f| f.encode(&mut encoded)) || encoded.len() > LIMIT
            {
                queue.lock().unwrap().free.push(slot);
                dropped();
                continue;
            }
            outgoing.extend_from_slice(&encoded);
        }
        queue.lock().unwrap().free.push(slot);
        header(&mut outgoing, id, seq);
        send(&mut socket, &outgoing, epoch)?;
        let frame = u64::from(outgoing[5] == FRAME);
        let size = outgoing.len() as u64;
        seq += 1;
        frames += frame;
        bytes += size;
        FRAMES.fetch_add(frame, Relaxed);
        BYTES.fetch_add(size, Relaxed);
    }
    Ok(())
}

fn listen(epoch: u64) -> io::Result<()> {
    #[cfg(not(test))]
    let listener = TcpStream::bind(PORT)?;
    #[cfg(test)]
    let listener = TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, PORT))?;
    #[cfg(test)]
    listener.set_nonblocking(true)?;
    ERROR.store(false, Relaxed);
    let queue = QUEUE.get_or_init(|| Mutex::new(Queue::new()));
    while active(epoch) {
        match listener.accept() {
            Ok((socket, addr)) if matches!(addr.ip(),IpAddr::V4(ip) if ip.is_private()) => {
                let result = serve(socket, epoch, queue);
                if let Err(e) = &result {
                    println!("[game_reader] TCP client: {e}");
                }
                SESSION.store(0, Release);
                queue.lock().unwrap().discard_pending();
                QUEUED.store(0, Relaxed);
                FPS.store(0, Relaxed);
                RATE.store(0, Relaxed);
                ERROR.store(result.is_err() && active(epoch), Relaxed);
            }
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn worker() {
    loop {
        let epoch = EPOCH.load(Acquire);
        if active(epoch) {
            if let Err(e) = listen(epoch) {
                if active(epoch) && !ERROR.swap(true, Relaxed) {
                    println!("[game_reader] TCP listener: {e}");
                }
            }
        }
        thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_queue_refuses_new_frames_without_reordering_or_growing() {
        let mut q = Queue::new();
        for i in 0..SLOTS {
            assert!(q.push(2, 42, &[i as u8]));
        }
        assert!(!q.push(2, 42, &[255]));
        for i in 0..SLOTS {
            let packet = q.ready.pop_front().unwrap();
            assert_eq!(&packet.packet[HEADER..], &[i as u8]);
        }
    }

    #[test]
    fn boundaries_displace_ordinary_frames_without_overtaking_survivors() {
        let mut q = Queue::new();
        for i in 0..SLOTS {
            assert!(q.push(FRAME, 1, &[i as u8]));
        }
        assert!(q.push(END, 1, &[8]));
        assert!(q.push(FRAME, 2, &[9]));
        assert!(!q.push(FRAME, 2, &[10]));
        assert!(q.push(END, 2, &[11]));
        assert_eq!(
            q.ready.iter().map(|s| s.packet[HEADER]).collect::<Vec<_>>(),
            [0, 4, 5, 6, 7, 8, 9, 11]
        );
        q.discard_pending();
        for generation in 1..=4 {
            assert!(q.push(FRAME, generation, &[]));
            assert!(q.push(END, generation, &[]));
        }
        assert!(!q.push(FRAME, 5, &[]));
        assert!(q.ready.iter().all(|s| s.boundary));
    }

    #[test]
    fn discarding_a_session_recycles_every_slot_without_replaying_old_packets() {
        let mut queue = Queue::new();
        for _ in 0..SLOTS {
            assert!(queue.push(FRAME, 1, &[1, 2]));
        }
        queue.discard_pending();
        for _ in 0..SLOTS {
            assert!(queue.push(FRAME, 2, &[3]));
        }
        assert!(queue.ready.iter().all(|slot| slot.packet[HEADER..] == [3]));
    }

    static SESSION_TEST: Mutex<()> = Mutex::new(());

    #[test]
    fn late_hello_cannot_resume_capture_after_disable_and_reenable() {
        let _guard = SESSION_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let epoch = EPOCH.load(Acquire);
        ENABLED.store(true, Release);
        SESSION_EPOCH.store(epoch.wrapping_sub(2), Relaxed);
        SESSION.store(99, Release);
        assert_eq!(session(), 0);
        SESSION_EPOCH.store(epoch, Relaxed);
        assert_eq!(session(), 99);
        ENABLED.store(false, Release);
        assert_eq!(session(), 0);
        SESSION.store(0, Release);
    }

    #[test]
    fn loopback_fences_sessions_and_rejects_inbound_commands() {
        let _guard = SESSION_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let queue = QUEUE.get_or_init(|| Mutex::new(Queue::new()));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        ENABLED.store(true, Release);
        let mut previous = 0;
        for _ in 0..2 {
            let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            client
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let socket = listener.accept().unwrap().0;
            let worker = thread::spawn(move || serve(socket, 0, queue));
            let mut hello = [0; HEADER];
            client.read_exact(&mut hello).unwrap();
            assert_eq!(&hello[..6], b"KBTM\x01\x01");
            let id = u64::from_le_bytes(hello[12..20].try_into().unwrap());
            assert_ne!(id, previous);
            let start = Instant::now();
            #[derive(Default)]
            struct Probe(Option<thread::ThreadId>);
            impl Frame for Probe {
                fn encode(&mut self, out: &mut Vec<u8>) -> bool {
                    assert_ne!(self.0, Some(thread::current().id()));
                    out.extend_from_slice(&[3, 4]);
                    true
                }
            }
            while !defer(id, 42, |probe: &mut Probe| {
                probe.0 = Some(thread::current().id())
            }) {
                assert!(start.elapsed() < Duration::from_secs(2));
                thread::yield_now();
            }
            while !publish(id, 3, 42, &[7]) {
                assert!(start.elapsed() < Duration::from_secs(2));
                thread::yield_now();
            }
            assert!(!publish(previous, 2, 42, &[1]));
            let mut frame = [0; HEADER + 2];
            client.read_exact(&mut frame).unwrap();
            assert_eq!(frame[5], FRAME);
            assert_eq!(&frame[HEADER..], &[3, 4]);
            assert_eq!(u64::from_le_bytes(frame[20..28].try_into().unwrap()), 1);
            let mut end = [0; HEADER + 1];
            client.read_exact(&mut end).unwrap();
            assert_eq!(&end[..12], b"KBTM\x01\x03\0\0\x01\0\0\0");
            assert_eq!(u64::from_le_bytes(end[28..36].try_into().unwrap()), 42);
            assert_eq!(end[HEADER], 7);
            client.write_all(b"!").unwrap();
            assert_eq!(client.read(&mut hello).unwrap(), 0);
            worker.join().unwrap().unwrap();
            previous = id;
        }
        ENABLED.store(false, Release);
        SESSION.store(0, Release);
    }
}
