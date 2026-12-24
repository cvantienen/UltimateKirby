//! Deterministic transport boundary for game-thread capture transactions.
use std::cell::{Cell, RefCell};

thread_local! {
    pub static SESSION: Cell<u64> = const { Cell::new(1) };
    pub static FAILURES: Cell<u64> = const { Cell::new(0) };
    pub static DROPS: Cell<u64> = const { Cell::new(0) };
    pub static FULL: Cell<bool> = const { Cell::new(false) };
    pub static FRAMES: RefCell<Vec<(u64, u64, u64, u32)>> = const { RefCell::new(Vec::new()) };
    pub static ENDS: RefCell<Vec<(u64, u64, Option<u8>)>> = const { RefCell::new(Vec::new()) };
}

pub fn session() -> u64 { SESSION.get() }
pub fn read_failures(n: u64) { FAILURES.set(FAILURES.get() + n); }
pub fn dropped() { DROPS.set(DROPS.get() + 1); }

pub fn publish(session: u64, kind: u8, generation: u64, payload: &[u8]) -> bool {
    if FULL.get() || session != SESSION.get() { return false; }
    match kind {
        2 => {
            assert_eq!(&payload[..8], b"KBRYREC\0");
            assert_eq!(payload[14], 6);
            let word = |offset| u64::from_le_bytes(payload[offset..offset+8].try_into().unwrap());
            assert_eq!(word(32), generation);
            assert_eq!(word(40), 1);
            assert_eq!(word(48), payload.len() as u64);
            assert_eq!(word(260), generation);
            assert_eq!(payload[288] & 48, 16);
            let tick = u32::from_le_bytes(payload[293..297].try_into().unwrap());
            FRAMES.with(|frames| frames.borrow_mut().push((session, generation, word(268), tick)));
        }
        3 => {
            assert!(payload.len() <= 1);
            ENDS.with(|ends| ends.borrow_mut().push((session, generation, payload.first().copied())));
        }
        _ => panic!("unexpected kind {kind}"),
    }
    true
}
