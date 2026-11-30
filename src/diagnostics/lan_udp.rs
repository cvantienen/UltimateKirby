//! Bounded ASRQ transactions; only the unified worker owns a socket.
use super::{authorized, Config, GENERATION, RECEIVE_GENERATION};
use std::{
    collections::VecDeque,
    io,
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const CHUNK: usize = 1024;
const HEADER: usize = 28;
const MAX_REQUEST: usize = kirby_assist_core::diagnostic_http::MAX_BODY_BYTES
    + kirby_assist_core::diagnostic_http::MAX_HEADER_BYTES;
const MAX_CHUNKS: usize = MAX_REQUEST.div_ceil(CHUNK);
const LIFETIME: Duration = Duration::from_secs(12);
const RETRY: Duration = Duration::from_millis(150);
const COMPLETED_LIMIT: usize = 64;
static TRANSPORT: Mutex<Option<Transport>> = Mutex::new(None);

struct Packet<'a> {
    kind: u8,
    session: u64,
    id: u64,
    index: usize,
    total: usize,
    payload: &'a [u8],
}
impl<'a> Packet<'a> {
    fn parse(bytes: &'a [u8]) -> Option<Self> {
        if bytes.len() < HEADER
            || bytes.len() > HEADER + CHUNK
            || &bytes[..4] != b"ASRQ"
            || bytes[4] != 1
            || bytes[6..8] != [0, 0]
        {
            return None;
        }
        let packet = Self {
            kind: bytes[5],
            session: u64::from_be_bytes(bytes[8..16].try_into().ok()?),
            id: u64::from_be_bytes(bytes[16..24].try_into().ok()?),
            index: u16::from_be_bytes(bytes[24..26].try_into().ok()?) as usize,
            total: u16::from_be_bytes(bytes[26..28].try_into().ok()?) as usize,
            payload: &bytes[HEADER..],
        };
        (packet.session != 0
            && packet.id != 0
            && (1..=4).contains(&packet.kind)
            && packet.total > 0
            && packet.total <= MAX_CHUNKS
            && packet.index < packet.total
            && match packet.kind {
                1 | 3 => !packet.payload.is_empty(),
                _ => packet.payload.is_empty(),
            })
        .then_some(packet)
    }
}
fn encode(kind: u8, session: u64, id: u64, index: usize, total: usize, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER + payload.len());
    bytes.extend_from_slice(b"ASRQ");
    bytes.extend_from_slice(&[1, kind, 0, 0]);
    bytes.extend_from_slice(&session.to_be_bytes());
    bytes.extend_from_slice(&id.to_be_bytes());
    bytes.extend_from_slice(&(index as u16).to_be_bytes());
    bytes.extend_from_slice(&(total as u16).to_be_bytes());
    bytes.extend_from_slice(payload);
    bytes
}

struct Job {
    session: u64,
    id: u64,
    generation: u64,
    receive_generation: u64,
    write_authorized: bool,
    request: Arc<Vec<u8>>,
    cancelled: Arc<AtomicBool>,
    started: Instant,
}
struct Reply {
    session: u64,
    id: u64,
    response: Vec<u8>,
}
struct Transfer {
    peer: SocketAddr,
    session: u64,
    id: u64,
    generation: u64,
    receive_generation: u64,
    write_authorized: bool,
    total: usize,
    received: usize,
    request: Arc<Vec<u8>>,
    queued: bool,
    cancelled: Arc<AtomicBool>,
    response: Option<Vec<u8>>,
    response_index: usize,
    last_sent: Option<Instant>,
    started: Instant,
}
impl Transfer {
    fn upload(&mut self, packet: &Packet<'_>) -> bool {
        if packet.total != self.total
            || (packet.index + 1 < self.total && packet.payload.len() != CHUNK)
        {
            return false;
        }
        if packet.index < self.received {
            let start = packet.index * CHUNK;
            let end = (start + CHUNK).min(self.request.len());
            return self.request.get(start..end) == Some(packet.payload);
        }
        if packet.index != self.received || self.request.len() + packet.payload.len() > MAX_REQUEST
        {
            return false;
        }
        let Some(request) = Arc::get_mut(&mut self.request) else {
            return false;
        };
        request.extend_from_slice(packet.payload);
        self.received += 1;
        true
    }
}
struct Transport {
    jobs: SyncSender<Job>,
    replies: Receiver<Reply>,
    active: Option<Transfer>,
    completed: VecDeque<u64>,
    session: u64,
    high_water: u64,
}
impl Transport {
    fn cancel(&mut self) {
        if let Some(transfer) = self.active.take() {
            transfer.cancelled.store(true, Ordering::Release);
        }
    }
    fn reconcile(&mut self, peer: Option<(SocketAddr, u64)>) {
        if self.active.as_ref().is_some_and(|t| {
            peer != Some((t.peer, t.session))
                || !authorized(t.generation)
                || t.receive_generation != RECEIVE_GENERATION.load(Ordering::Acquire)
                || t.started.elapsed() >= LIFETIME
        }) {
            self.cancel();
        }
        if let Some((_, session)) = peer {
            if self.session != session {
                self.cancel();
                self.session = session;
                self.high_water = 0;
                self.completed.clear();
            }
        }
    }
    fn remember(&mut self, id: u64) {
        if self.completed.len() == COMPLETED_LIMIT {
            self.completed.pop_front();
        }
        self.completed.push_back(id);
    }
}

pub(super) fn start_worker() -> Result<(), String> {
    let mut state = TRANSPORT
        .try_lock()
        .map_err(|_| "Editor transport busy; retry")?;
    if state.is_some() {
        return Ok(());
    }
    let (jobs, requests) = mpsc::sync_channel::<Job>(1);
    let (results, replies) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("kirby-editor-dispatch".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            while let Ok(job) = requests.recv() {
                let allowed = || {
                    !job.cancelled.load(Ordering::Acquire)
                        && job.started.elapsed() < LIFETIME
                        && authorized(job.generation)
                        && job.receive_generation == RECEIVE_GENERATION.load(Ordering::Acquire)
                };
                if !allowed() {
                    continue;
                }
                let mut input = io::Cursor::new(job.request.as_slice());
                let parsed = kirby_assist_core::diagnostic_http::read_request(&mut input, allowed);
                let mut response = Vec::new();
                match parsed {
                    Ok(request) if input.position() as usize == input.get_ref().len() => {
                        if request.method == kirby_assist_core::diagnostic_http::Method::Put && !job.write_authorized {
                            let _ = super::respond(&mut response, 403, b"{\"error\":\"Receive permission was not granted when request started\"}", None, allowed);
                        } else {
                        let _ = super::dispatch(
                            &mut response,
                            &Config::default(),
                            request,
                            Instant::now(),
                            job.generation,
                            allowed,
                        );
                        }
                    }
                    _ => {
                        let _ = super::respond(
                            &mut response,
                            400,
                            b"{\"error\":\"Invalid editor request\"}",
                            None,
                            allowed,
                        );
                    }
                }
                if allowed() && !response.is_empty() && response.len() <= MAX_REQUEST {
                    let mut reply = Reply {
                        session: job.session,
                        id: job.id,
                        response,
                    };
                    while allowed() {
                        match results.try_send(reply) {
                            Ok(()) | Err(mpsc::TrySendError::Disconnected(_)) => break,
                            Err(mpsc::TrySendError::Full(pending)) => {
                                reply = pending;
                                std::thread::sleep(Duration::from_millis(1));
                            }
                        }
                    }
                }
            }
        })
        .map_err(|e| format!("Cannot start editor dispatch: {e}"))?;
    *state = Some(Transport {
        jobs,
        replies,
        active: None,
        completed: VecDeque::with_capacity(COMPLETED_LIMIT),
        session: 0,
        high_water: 0,
    });
    Ok(())
}

pub(super) fn accept(
    bytes: &[u8],
    peer: SocketAddr,
    session: u64,
    lease_valid: bool,
) -> Option<Vec<u8>> {
    let mut state = TRANSPORT.try_lock().ok()?;
    let transport = state.as_mut()?;
    if !lease_valid {
        return None;
    }
    transport.reconcile(Some((peer, session)));
    let packet = Packet::parse(bytes)?;
    if packet.session != session {
        return None;
    }
    let SocketAddr::V4(address) = peer else {
        return None;
    };
    if !Config::default().permits(*address.ip()) {
        return None;
    }
    let generation = GENERATION.load(Ordering::Acquire);
    if !authorized(generation) {
        return None;
    }
    if packet.kind == 1 {
        let matching = transport
            .active
            .as_ref()
            .is_some_and(|t| t.id == packet.id && t.peer == peer && t.session == session);
        if !matching {
            if packet.index != 0 || packet.id <= transport.high_water || transport.active.is_some()
            {
                return None;
            }
            // Reserve each ID before execution, so expiry/cache eviction cannot replay a save.
            transport.high_water = packet.id;
            transport.active = Some(Transfer {
                peer,
                session,
                id: packet.id,
                generation,
                receive_generation: RECEIVE_GENERATION.load(Ordering::Acquire),
                write_authorized: super::fresh(true) && super::receiving(),
                total: packet.total,
                received: 0,
                request: Arc::new(Vec::with_capacity(MAX_REQUEST)),
                queued: false,
                cancelled: Arc::new(AtomicBool::new(false)),
                response: None,
                response_index: 0,
                last_sent: None,
                started: Instant::now(),
            });
        }
        let transfer = transport.active.as_mut()?;
        if !transfer.upload(&packet) {
            return None;
        }
        Some(encode(
            2,
            session,
            packet.id,
            packet.index,
            packet.total,
            &[],
        ))
    } else if packet.kind == 4 {
        let transfer = transport.active.as_mut()?;
        if transfer.id != packet.id
            || transfer.peer != peer
            || transfer.session != session
            || transfer.last_sent.is_none()
        {
            return None;
        }
        let total = transfer.response.as_ref()?.len().div_ceil(CHUNK);
        if packet.total != total || packet.index != transfer.response_index {
            return None;
        }
        transfer.response_index += 1;
        transfer.last_sent = None;
        if transfer.response_index == total {
            transport.remember(packet.id);
            transport.cancel();
        }
        None
    } else {
        None
    }
}

pub(super) fn pump(peer: Option<(SocketAddr, u64)>) -> Option<(SocketAddr, Vec<u8>)> {
    let mut state = TRANSPORT.try_lock().ok()?;
    let transport = state.as_mut()?;
    transport.reconcile(peer);
    // Drain at most one stale reply; no waits and no filesystem work here.
    if let Ok(reply) = transport.replies.try_recv() {
        if let Some(transfer) = transport
            .active
            .as_mut()
            .filter(|t| t.session == reply.session && t.id == reply.id)
        {
            transfer.response = Some(reply.response);
        }
    }
    let transfer = transport.active.as_mut()?;
    if transfer.received == transfer.total && !transfer.queued {
        let job = Job {
            session: transfer.session,
            id: transfer.id,
            generation: transfer.generation,
            receive_generation: transfer.receive_generation,
            write_authorized: transfer.write_authorized,
            request: transfer.request.clone(),
            cancelled: transfer.cancelled.clone(),
            started: transfer.started,
        };
        if transport.jobs.try_send(job).is_ok() {
            transfer.queued = true;
        }
    }
    let response = transfer.response.as_ref()?;
    if transfer
        .last_sent
        .is_some_and(|sent| sent.elapsed() < RETRY)
    {
        return None;
    }
    let index = transfer.response_index;
    let start = index * CHUNK;
    let end = (start + CHUNK).min(response.len());
    let bytes = encode(
        3,
        transfer.session,
        transfer.id,
        index,
        response.len().div_ceil(CHUNK),
        &response[start..end],
    );
    transfer.last_sent = Some(Instant::now());
    Some((transfer.peer, bytes))
}

#[cfg(test)]
mod tests {
    use super::super::{observe, revoke, ACTIVATION, ENABLED, RECEIVING};
    use super::*;
    static TEST_GATE: Mutex<()> = Mutex::new(());

    fn activate() -> (SocketAddr, Receiver<Job>, SyncSender<Reply>) {
        revoke();
        observe(true, true);
        ACTIVATION.store(GENERATION.load(Ordering::Acquire), Ordering::Release);
        ENABLED.store(true, Ordering::Release);
        let (jobs, requests) = mpsc::sync_channel(1);
        let (results, replies) = mpsc::sync_channel(1);
        *TRANSPORT.lock().unwrap() = Some(Transport {
            jobs,
            replies,
            active: None,
            completed: VecDeque::with_capacity(COMPLETED_LIMIT),
            session: 0,
            high_water: 0,
        });
        ("192.168.1.20:4245".parse().unwrap(), requests, results)
    }

    #[test]
    fn envelope_rejects_legacy_versions_reserved_and_oversized_payloads() {
        let valid = encode(1, 7, 1, 0, 1, b"x");
        assert!(Packet::parse(&valid).is_some());
        for position in [0, 4, 6] {
            let mut invalid = valid.clone();
            invalid[position] ^= 1;
            assert!(Packet::parse(&invalid).is_none());
        }
        assert!(Packet::parse(&encode(1, 7, 1, 0, 1, &[0; CHUNK + 1])).is_none());
        assert!(Packet::parse(&encode(1, 0, 1, 0, 1, b"x")).is_none());
        assert!(Packet::parse(&encode(4, 7, 1, 0, 1, b"x")).is_none());
        assert!(Packet::parse(&encode(1, 7, 1, 1, 1, b"x")).is_none());
    }

    #[test]
    fn stop_wait_retries_ack_loss_without_duplicate_dispatch_or_response_gaps() {
        let _serial = TEST_GATE.lock().unwrap();
        let (peer, requests, replies) = activate();
        let first = encode(1, 7, 10, 0, 2, &[b'a'; CHUNK]);
        let last = encode(1, 7, 10, 1, 2, b"end");
        assert!(accept(&last, peer, 7, true).is_none());
        assert!(accept(&first, peer, 7, true).is_some());
        assert!(accept(&encode(1, 7, 10, 0, 2, &[b'b'; CHUNK]), peer, 7, true).is_none());
        assert!(accept(&first, peer, 7, true).is_some());
        assert!(accept(&last, peer, 7, true).is_some());
        assert!(pump(Some((peer, 7))).is_none());
        let job = requests.try_recv().unwrap();
        assert_eq!(job.request.len(), CHUNK + 3);
        assert!(accept(&last, peer, 7, true).is_some());
        pump(Some((peer, 7)));
        assert!(requests.try_recv().is_err());
        replies
            .send(Reply {
                session: 7,
                id: 10,
                response: vec![b'z'; CHUNK + 2],
            })
            .unwrap();
        let (_, response) = pump(Some((peer, 7))).unwrap();
        assert_eq!(Packet::parse(&response).unwrap().index, 0);
        assert!(pump(Some((peer, 7))).is_none());
        TRANSPORT
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .active
            .as_mut()
            .unwrap()
            .last_sent = Some(Instant::now() - RETRY);
        assert_eq!(pump(Some((peer, 7))).unwrap().1, response);
        accept(&encode(4, 7, 10, 1, 2, &[]), peer, 7, true);
        assert!(pump(Some((peer, 7))).is_none());
        accept(&encode(4, 7, 10, 0, 2, &[]), peer, 7, true);
        let (_, next) = pump(Some((peer, 7))).unwrap();
        assert_eq!(Packet::parse(&next).unwrap().payload, b"zz");
        accept(&encode(4, 7, 10, 1, 2, &[]), peer, 7, true);
        assert!(accept(&first, peer, 7, true).is_none());
        assert!(job.cancelled.load(Ordering::Acquire));
        *TRANSPORT.lock().unwrap() = None;
        revoke();
    }

    #[test]
    fn renewed_switch_identity_cancels_old_jobs_and_accepts_restarted_desktop_ids() {
        let _serial = TEST_GATE.lock().unwrap();
        let (peer, requests, replies) = activate();
        assert!(accept(&encode(1, 7, 100, 0, 1, b"old"), peer, 7, true).is_some());
        pump(Some((peer, 7)));
        let old = requests.try_recv().unwrap();
        pump(None);
        assert!(old.cancelled.load(Ordering::Acquire));
        assert!(accept(&encode(1, 8, 1, 0, 1, b"new"), peer, 8, true).is_some());
        replies.try_send(Reply { session: 7, id: 100, response: b"stale".to_vec() }).unwrap();
        assert!(pump(Some((peer, 8))).is_none());
        let new = requests.try_recv().unwrap();
        assert_eq!(new.request.as_slice(), b"new");
        assert!(accept(&encode(1, 7, 101, 0, 1, b"late"), peer, 8, true).is_none());
        RECEIVE_GENERATION.fetch_add(1, Ordering::AcqRel);
        pump(Some((peer, 8)));
        assert!(new.cancelled.load(Ordering::Acquire));
        *TRANSPORT.lock().unwrap() = None;
        revoke();
    }

    #[test]
    fn expired_and_revoked_transactions_cannot_be_replayed_or_save_later() {
        let _serial = TEST_GATE.lock().unwrap();
        let (peer, requests, _) = activate();
        let request = encode(1, 7, 10, 0, 1, b"request");
        assert!(accept(&request, peer, 8, true).is_none());
        assert!(accept(&request, peer, 7, false).is_none());
        assert!(accept(&request, peer, 7, true).is_some());
        pump(Some((peer, 7)));
        let job = requests.try_recv().unwrap();
        // Traffic from an unleased peer cannot cancel a legitimate request.
        accept(&request, "192.168.1.21:4245".parse().unwrap(), 7, false);
        assert!(!job.cancelled.load(Ordering::Acquire));
        pump(None);
        assert!(job.cancelled.load(Ordering::Acquire));
        assert!(accept(&request, peer, 7, true).is_none());
        assert!(accept(&encode(1, 7, 11, 0, 1, b"request"), peer, 7, true).is_some());
        TRANSPORT
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .active
            .as_mut()
            .unwrap()
            .started = Instant::now() - LIFETIME;
        pump(Some((peer, 7)));
        assert!(accept(&encode(1, 7, 11, 0, 1, b"request"), peer, 7, true).is_none());
        let mut state = TRANSPORT.lock().unwrap();
        let transport = state.as_mut().unwrap();
        for id in 0..100 {
            transport.remember(id);
        }
        assert_eq!(transport.completed.len(), COMPLETED_LIMIT);
        drop(state);
        RECEIVING.store(true, Ordering::Release);
        observe(false, false);
        assert!(!super::super::receiving());
        assert!(accept(&encode(1, 7, 12, 0, 1, b"request"), peer, 7, true).is_none());
        *TRANSPORT.lock().unwrap() = None;
    }
    #[test]
    fn dedicated_worker_preserves_status_tokens_receive_and_generation_gates() {
        let _serial = TEST_GATE.lock().unwrap();
        let (peer, _, _) = activate();
        let dispatch = |wire: &[u8], config: &Config, generation: u64| {
            let request = kirby_assist_core::diagnostic_http::read_request(
                &mut io::Cursor::new(wire),
                || true,
            )
            .unwrap();
            let mut response = Vec::new();
            let result = super::super::dispatch(
                &mut response,
                config,
                request,
                Instant::now(),
                generation,
                || true,
            );
            (result, String::from_utf8(response).unwrap())
        };
        let generation = GENERATION.load(Ordering::Acquire);
        let (_, status) = dispatch(
            b"GET /status HTTP/1.1\r\n\r\n",
            &Config::default(),
            generation,
        );
        assert!(status.contains("\"protocol\":2"));
        assert!(status.contains("\"telemetry_port\":4244"));
        let put = b"PUT /sequences HTTP/1.1\r\nContent-Length: 0\r\n\r\n";
        assert!(dispatch(put, &Config::default(), generation)
            .1
            .contains("403 Forbidden"));
        assert!(dispatch(
            b"GET /status HTTP/1.1\r\n\r\n",
            &Config {
                token: "required-token".into(),
                ..Config::default()
            },
            generation
        )
        .1
        .contains("403 Forbidden"));
        let (denied, body) = dispatch(put, &Config::default(), generation.wrapping_add(1));
        assert!(denied.is_err() && body.is_empty());
        *TRANSPORT.lock().unwrap() = None;
        start_worker().unwrap();
        assert!(accept(
            &encode(1, 7, 10, 0, 1, b"GET /status HTTP/1.1\r\n\r\n"),
            peer,
            7,
            true
        )
        .is_some());
        let started = Instant::now();
        let response = loop {
            observe(true, true);
            if let Some((_, response)) = pump(Some((peer, 7))) {
                break response;
            }
            assert!(started.elapsed() < Duration::from_secs(1));
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(
            std::str::from_utf8(Packet::parse(&response).unwrap().payload)
                .unwrap()
                .contains("200 OK")
        );
        accept(&encode(4, 7, 10, 0, 1, &[]), peer, 7, true);
        assert!(accept(&encode(1, 7, 11, 0, 1, put), peer, 7, true).is_some());
        // Opening receive after the upload starts must not elevate the queued request.
        RECEIVING.store(true, Ordering::Release);
        let started = Instant::now();
        let response = loop {
            observe(true, true);
            if let Some((_, response)) = pump(Some((peer, 7))) {
                break response;
            }
            assert!(started.elapsed() < Duration::from_secs(1));
            std::thread::sleep(Duration::from_millis(1));
        };
        assert!(
            std::str::from_utf8(Packet::parse(&response).unwrap().payload)
                .unwrap()
                .contains("403 Forbidden")
        );
        pump(None);
        *TRANSPORT.lock().unwrap() = None;
        revoke();
    }
}
