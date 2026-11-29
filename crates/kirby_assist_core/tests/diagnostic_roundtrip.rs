#![allow(dead_code)]

// Count calls to the shared startup API; this harness never opens a socket.
mod continuous {
    use std::sync::atomic::{AtomicUsize, Ordering};
    pub static START_CALLS: AtomicUsize = AtomicUsize::new(0);

    pub fn start() {
        START_CALLS.fetch_add(1, Ordering::SeqCst);
    }
}

#[path = "../../../src/diagnostics/roundtrip.rs"]
mod roundtrip;

#[test]
fn legacy_roundtrip_start_delegates_once_per_call_to_the_unified_worker() {
    use std::sync::atomic::Ordering;

    assert_eq!(continuous::START_CALLS.load(Ordering::SeqCst), 0);
    roundtrip::start();
    assert_eq!(continuous::START_CALLS.load(Ordering::SeqCst), 1);
    roundtrip::start();
    assert_eq!(continuous::START_CALLS.load(Ordering::SeqCst), 2);
}
