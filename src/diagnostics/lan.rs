//! Training permission and dispatch layer for the shared UDP transport.
#[path = "lan_udp.rs"]
mod udp;
use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

const LEASE: Duration = Duration::from_millis(100);
static ENABLED: AtomicBool = AtomicBool::new(false);
static RECEIVING: AtomicBool = AtomicBool::new(false);
static RECEIVE_GENERATION: AtomicU64 = AtomicU64::new(0);
static STATUS: Mutex<Option<String>> = Mutex::new(None);
static RELOAD: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);
static ACTIVATION: AtomicU64 = AtomicU64::new(0);
static OBSERVATION: Mutex<Option<(Instant, bool, u64)>> = Mutex::new(None);

pub(crate) fn observe(training: bool, editing: bool) {
    if !training {
        revoke();
        return;
    }
    let generation = GENERATION.load(Ordering::Acquire);
    if let Ok(mut observation) = OBSERVATION.try_lock() {
        let generation = if observation
            .is_some_and(|(seen, _, old)| old == generation && seen.elapsed() >= LEASE)
        {
            match GENERATION.compare_exchange(
                generation,
                generation.wrapping_add(1),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => generation.wrapping_add(1),
                Err(_) => return,
            }
        } else {
            generation
        };
        *observation = Some((Instant::now(), editing, generation));
    }
}
pub(crate) fn revoke() {
    GENERATION.fetch_add(1, Ordering::AcqRel);
    ENABLED.store(false, Ordering::Release);
    RECEIVING.store(false, Ordering::Release);
    if let Ok(mut observation) = OBSERVATION.try_lock() {
        *observation = None;
    }
}
pub(crate) fn enabled() -> bool {
    super::continuous::enabled()
        && ENABLED.load(Ordering::Acquire)
        && ACTIVATION.load(Ordering::Acquire) == GENERATION.load(Ordering::Acquire)
}
pub(crate) fn receiving() -> bool {
    enabled() && RECEIVING.load(Ordering::Acquire)
}
pub(crate) fn toggle_receiving() -> Result<(), String> {
    let result = toggle_receiving_inner();
    if let Err(error) = &result {
        set_status(error.clone());
    }
    result
}
fn toggle_receiving_inner() -> Result<(), String> {
    RECEIVE_GENERATION.fetch_add(1, Ordering::AcqRel);
    if RECEIVING.swap(false, Ordering::AcqRel) {
        listener_ready();
        return Ok(());
    }
    let generation = GENERATION.load(Ordering::Acquire);
    if !authorized(generation) || !fresh(true) {
        return Err("Connect first; open Training editor and save/discard local drafts".into());
    }
    RECEIVING.store(true, Ordering::Release);
    if !authorized(generation) || !fresh(true) {
        RECEIVING.store(false, Ordering::Release);
        return Err("Training editor permission expired".into());
    }
    listener_ready();
    Ok(())
}
pub(crate) fn toggle() -> Result<(), String> {
    let result = toggle_inner();
    if let Err(error) = &result {
        set_status(error.clone());
    }
    result
}
fn toggle_inner() -> Result<(), String> {
    if !super::continuous::enabled() {
        return Err("Enable master UDP networking first".into());
    }
    if enabled() {
        revoke();
        set_status("Editing disabled; master UDP remains enabled on 4244");
        return Ok(());
    }
    let generation = GENERATION.load(Ordering::Acquire);
    if !fresh(true) {
        return Err("Open the Training editor before activating LAN".into());
    }
    udp::start_worker()?;
    RECEIVING.store(false, Ordering::Release);
    ACTIVATION.store(generation, Ordering::Release);
    ENABLED.store(true, Ordering::Release);
    if !authorized(generation) || !fresh(true) {
        revoke();
        return Err("Training editor permission expired".into());
    }
    listener_ready();
    Ok(())
}
pub(crate) fn status() -> Option<String> {
    STATUS.try_lock().ok().and_then(|status| status.clone())
}
fn set_status(message: impl Into<String>) {
    let message = message.into();
    crate::logging::write(&message);
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(message);
}
fn listener_ready() {
    if enabled() && fresh(false) {
        set_status("LISTENING — Training edit permission on shared UDP 4244");
    }
}
pub(crate) fn request_reload() {
    RELOAD.store(true, Ordering::Release);
}
pub(crate) fn reload_pending() -> bool {
    RELOAD.load(Ordering::Acquire)
}
pub(crate) fn take_reload() -> bool {
    RELOAD.swap(false, Ordering::AcqRel)
}
fn fresh(editing: bool) -> bool {
    OBSERVATION.try_lock().ok().is_some_and(|observation| {
        observation.is_some_and(|(seen, open, generation)| {
            generation == GENERATION.load(Ordering::Acquire)
                && seen.elapsed() < LEASE
                && (!editing || open)
        })
    })
}
fn authorized(generation: u64) -> bool {
    enabled() && fresh(false) && generation == GENERATION.load(Ordering::Acquire)
}

struct Config {
    peer: Ipv4Addr,
    token: String,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            peer: Ipv4Addr::UNSPECIFIED,
            token: String::new(),
        }
    }
}
impl Config {
    fn permits(&self, peer: Ipv4Addr) -> bool {
        if self.peer.is_unspecified() {
            peer.is_private()
        } else {
            peer == self.peer
        }
    }
}

pub(crate) fn accept_unified_datagram(
    bytes: &[u8],
    peer: SocketAddr,
    session: u64,
    lease_valid: bool,
) -> Option<Vec<u8>> {
    udp::accept(bytes, peer, session, lease_valid)
}
pub(crate) fn pump_unified(peer: Option<(SocketAddr, u64)>) -> Option<(SocketAddr, Vec<u8>)> {
    udp::pump(peer)
}

fn dispatch<W: std::io::Write>(
    stream: &mut W,
    config: &Config,
    request: kirby_assist_core::diagnostic_http::Request,
    started: Instant,
    generation: u64,
    transport_allowed: impl Fn() -> bool,
) -> Result<(), String> {
    use kirby_assist_core::diagnostic_http::{self as http, Method, Route};
    let log_session = crate::logging::session();
    let allowed = || {
        transport_allowed() && authorized(generation) && started.elapsed() < Duration::from_secs(2)
    };
    if !allowed() {
        return Err("Training authorization expired".into());
    }
    if !config.token.is_empty() && !http::constant_time_eq(&request.token, &config.token) {
        return respond(
            stream,
            403,
            b"{\"error\":\"Pairing rejected\"}",
            None,
            allowed,
        );
    }
    match (request.method, request.route) {
        (Method::Get, Route::Status) => {
            let body = format!(
                "{{\"protocol\":2,\"training\":true,\"udp_port\":4244,\"telemetry_port\":4244,\"desktop_port\":4245,\"editing\":{},\"receiving\":{}}}",
                fresh(true), receiving()
            );
            respond(stream, 200, body.as_bytes(), None, allowed)
        }
        (Method::Get, Route::Logs { after }) => {
            let body = crate::logging::live_logs(after);
            respond(stream, 200, body.as_bytes(), None, allowed)
        }
        (Method::Get, Route::Sequences) => match crate::live::settings_menu::lan_read() {
            Ok((body, revision)) => respond(stream, 200, &body, Some(&revision), allowed),
            Err(error) => {
                crate::logging::write_owned_for_session(log_session, format!("LAN READ rejected: {error}"));
                respond(
                    stream,
                    409,
                    b"{\"error\":\"File unavailable or save busy; see live logs\"}",
                    None,
                    allowed,
                )
            },
        },
        (Method::Put, Route::Sequences) => {
            let receive_generation = RECEIVE_GENERATION.load(Ordering::Acquire);
            if !fresh(true) || !receiving() {
                return respond(
                    stream,
                    403,
                    b"{\"error\":\"Enable Receive config edits and open the Training editor before saving\"}",
                    None,
                    allowed,
                );
            }
            let save_allowed = || {
                transport_allowed()
                    && authorized(generation)
                    && started.elapsed() < Duration::from_secs(10)
            };
            match crate::live::settings_menu::lan_write(
                &request.body,
                request.revision.as_deref().unwrap_or(""),
                || {
                    save_allowed()
                        && fresh(true)
                        && receiving()
                        && receive_generation == RECEIVE_GENERATION.load(Ordering::Acquire)
                },
            ) {
                Ok(()) => respond(
                    stream,
                    200,
                    b"{\"saved\":true,\"reloaded\":true}",
                    None,
                    save_allowed,
                ),
                Err(error) => {
                    crate::logging::write_owned_for_session(log_session, format!("LAN SAVE rejected: {error}"));
                    respond(
                        stream,
                        409,
                        b"{\"error\":\"Save rejected; reload file and inspect live logs\"}",
                        None,
                        save_allowed,
                    )
                },
            }
        }
        _ => respond(
            stream,
            405,
            b"{\"error\":\"Unsupported request\"}",
            None,
            allowed,
        ),
    }
}

fn respond<W: std::io::Write>(
    stream: &mut W,
    status: u16,
    body: &[u8],
    revision: Option<&str>,
    allowed: impl FnMut() -> bool,
) -> Result<(), String> {
    use kirby_assist_core::diagnostic_http::{write_response, ContentType, Response};
    let response = Response {
        status,
        content_type: if revision.is_some() {
            ContentType::Text
        } else {
            ContentType::Json
        },
        revision: revision.map(str::to_owned),
        body: body.to_vec(),
    };
    write_response(stream, &response, allowed).map_err(|e| format!("{e:?}"))
}
