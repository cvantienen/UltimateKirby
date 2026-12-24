//! Session-only, single-client editor. No file paths or controller commands on the wire.
use super::{settings_menu, PROFILES};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{
    io::{self, ErrorKind},
    net::IpAddr,
    sync::atomic::{
        AtomicBool, AtomicU64,
        Ordering::{AcqRel, Acquire, Release},
    },
    thread,
    time::{Duration, Instant},
};
use switch_socket::Socket;

const PORT: u16 = 42421;
const LIMIT: usize = kirby_assist_core::sequence_config::MAX_FILE_BYTES as usize;
static EPOCH: AtomicU64 = AtomicU64::new(0);
static CODE: AtomicU64 = AtomicU64::new(0);
static PAIRED: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicBool = AtomicBool::new(false);

pub(super) fn toggle() {
    EPOCH.fetch_add(1, AcqRel);
}

pub(super) fn status() -> String {
    let code = CODE.load(Acquire);
    if FAILED.load(Acquire) {
        "Unavailable".into()
    } else if EPOCH.load(Acquire) & 1 == 0 {
        "Off".into()
    } else if PAIRED.load(Acquire) {
        "Paired".into()
    } else if code == 0 {
        "Starting".into()
    } else {
        format!("{code:012X}")
    }
}

fn random(bytes: &mut [u8]) -> io::Result<()> {
    let mut ptr = 0usize;
    unsafe {
        let symbol = c"_ZN2nn6crypto36GenerateCryptographicallyRandomBytesEPvm";
        if skyline::nn::ro::LookupSymbol(&mut ptr, symbol.as_ptr().cast()) != 0
            || ptr == 0
            || ptr % 4 != 0
        {
            return Err(io::Error::other("SDK random generator unavailable"));
        }
        let fill: unsafe extern "C" fn(*mut u8, usize) = std::mem::transmute(ptr);
        fill(bytes.as_mut_ptr(), bytes.len());
    }
    if bytes.iter().all(|b| *b == 0) {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(())
}

struct Peer {
    socket: Socket,
    epoch: u64,
    key: [u8; 6],
    nonce: [u8; 32],
    sequence: u64,
}

impl Peer {
    fn transfer(
        &mut self,
        len: usize,
        idle: bool,
        mut run: impl FnMut(&mut Socket, usize) -> io::Result<usize>,
    ) -> io::Result<()> {
        let mut deadline = Instant::now() + Duration::from_secs(if idle { 900 } else { 8 });
        let mut pos = 0;
        while pos < len {
            if self.epoch != EPOCH.load(Acquire) || Instant::now() >= deadline {
                return Err(ErrorKind::TimedOut.into());
            }
            match run(&mut self.socket, pos) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => {
                    if pos == 0 && idle {
                        deadline = Instant::now() + Duration::from_secs(8);
                    }
                    pos += n;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(if pos == 0 && idle { 20 } else { 3 }))
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    fn read(&mut self, data: &mut [u8], idle: bool) -> io::Result<()> {
        self.transfer(data.len(), idle, |s, i| s.read(&mut data[i..]))
    }
    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        self.transfer(data.len(), false, |s, i| s.write(&data[i..]))
    }
    fn mac(&self, side: u8, body: &[u8]) -> Hmac<Sha256> {
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).unwrap();
        mac.update(b"KLE1");
        mac.update(&self.nonce);
        mac.update(&[side]);
        mac.update(&self.sequence.to_le_bytes());
        mac.update(body);
        mac
    }
    fn serve(mut self) -> io::Result<()> {
        let mut nonce = [0; 32];
        random(&mut nonce[..16])?;
        self.send(&nonce[..16])?;
        self.read(&mut nonce[16..], false)?;
        self.nonce = nonce;
        let mut loaded = None;
        loop {
            let mut size = [0; 4];
            let paired = self.sequence != 0;
            self.read(&mut size, paired)?;
            let size = u32::from_le_bytes(size) as usize;
            if !(1..=LIMIT + 1).contains(&size) || (!paired && size != 1) {
                return Err(ErrorKind::InvalidData.into());
            }
            let mut body = vec![0; size];
            self.read(&mut body, false)?;
            let mut tag = [0; 32];
            self.read(&mut tag, false)?;
            if self.mac(b'C', &body).verify_slice(&tag).is_err()
                || EPOCH.load(Acquire) != self.epoch
            {
                return Err(ErrorKind::PermissionDenied.into());
            }
            let reply = match (body[0], paired) {
                (0, false) => {
                    PAIRED.store(true, Release);
                    Ok(String::new())
                }
                (1, true) if size <= 65 => {
                    loaded = None;
                    let kind = PROFILES
                        .get()
                        .and_then(|profiles| {
                            profiles
                                .all_profiles()
                                .find(|p| p.name.as_bytes() == &body[1..])
                        })
                        .map(|p| p.fighter_kind);
                    kind.ok_or_else(|| "Unknown fighter".to_owned())
                        .and_then(|kind| {
                            let text = settings_menu::live_load(kind)?;
                            loaded = Some((kind, text.clone()));
                            Ok(text)
                        })
                }
                (2, true) if size > 1 => {
                    let text =
                        std::str::from_utf8(&body[1..]).map_err(|_| ErrorKind::InvalidData)?;
                    loaded
                        .as_mut()
                        .ok_or_else(|| "Load fighter first".to_owned())
                        .and_then(|(kind, original)| {
                            settings_menu::live_save(*kind, original, text)?;
                            *original = text.to_owned();
                            Ok(String::new())
                        })
                }
                _ => return Err(ErrorKind::InvalidData.into()),
            };
            let mut response = vec![u8::from(reply.is_err())];
            response.extend_from_slice(reply.unwrap_or_else(|e| e).as_bytes());
            if response.len() > LIMIT + 1 {
                return Err(ErrorKind::InvalidData.into());
            }
            let tag = self.mac(b'S', &response).finalize().into_bytes();
            self.send(&(response.len() as u32).to_le_bytes())?;
            self.send(&response)?;
            self.send(&tag)?;
            self.sequence += 1;
        }
    }
}

fn listen(epoch: u64) -> io::Result<()> {
    let listener = Socket::bind(PORT)?;
    let mut bytes = [0; 8];
    random(&mut bytes[..6])?;
    CODE.store(u64::from_le_bytes(bytes), Release);
    let mut attempts = 0;
    while EPOCH.load(Acquire) == epoch {
        match listener.accept() {
            Ok((socket, address)) if matches!(address.ip(), IpAddr::V4(ip) if ip.is_private()) => {
                let peer = Peer {
                    socket,
                    epoch,
                    key: bytes[..6].try_into().unwrap(),
                    nonce: [0; 32],
                    sequence: 0,
                };
                let _ = peer.serve();
                if PAIRED.swap(false, AcqRel) || attempts >= 4 {
                    random(&mut bytes[..6])?;
                    CODE.store(u64::from_le_bytes(bytes), Release);
                    attempts = 0;
                } else {
                    attempts += 1;
                }
            }
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::WouldBlock => (),
            Err(e) => return Err(e),
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

pub(crate) fn poll() {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    let epoch = EPOCH.load(Acquire);
    if epoch & 1 == 0 || RUNNING.swap(true, AcqRel) {
        return;
    }
    FAILED.store(false, Release);
    let fail = move || {
        if EPOCH
            .compare_exchange(epoch, epoch + 1, AcqRel, Acquire)
            .is_ok()
        {
            FAILED.store(true, Release);
        }
    };
    // Called by the menu worker, never the mapper or render callback.
    let worker = thread::Builder::new()
        .name("fighter-editor".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            if listen(epoch).is_err() {
                fail();
            }
            CODE.store(0, Release);
            PAIRED.store(false, Release);
            RUNNING.store(false, Release);
        });
    if worker.is_err() {
        fail();
        RUNNING.store(false, Release);
    }
}
