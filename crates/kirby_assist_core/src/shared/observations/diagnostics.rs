//! Passive program diagnostics: accepts copied values only, never game pointers.
//! No native queries, allocation, formatting, I/O, or blocking producer locks.
use super::observation::{Fact, Field};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Mutex,
};

pub const CAPACITY: usize = 128;

#[derive(Clone, Copy)]
pub enum Key {
    Native(Field),
    Transition(i32),
    AttackPower(i32),
    AttackAngle(i32),
}

#[derive(Clone, Copy)]
pub struct Entry {
    /// Present only when the existing read path already has an object ID.
    pub object: Option<u32>,
    pub key: Key,
    pub value: Fact,
}

struct Buffer {
    entries: [Option<Entry>; CAPACITY],
    len: usize,
}

static ENABLED: AtomicBool = AtomicBool::new(false);
static DROPPED: AtomicU64 = AtomicU64::new(0);
static BUFFER: Mutex<Buffer> = Mutex::new(Buffer {
    entries: [None; CAPACITY],
    len: 0,
});

/// Enabling starts a fresh diagnostic batch; contention leaves configuration unchanged.
/// No runtime/menu setting enables this automatically. A future sink must opt in.
pub fn set_enabled(enabled: bool) -> bool {
    let Ok(mut buffer) = BUFFER.try_lock() else {
        return false;
    };
    buffer.len = 0;
    buffer.entries.fill(None);
    DROPPED.store(0, Ordering::Relaxed);
    ENABLED.store(enabled, Ordering::Relaxed);
    true
}

/// Best effort only: full/contended buffers drop entries, never delay assistance.
/// This function cannot fetch missing metadata; callers supply existing values.
pub fn record(object: Option<u32>, key: Key, value: Fact) {
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut buffer) = BUFFER.try_lock() else {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        return;
    };
    if !ENABLED.load(Ordering::Relaxed) {
        return;
    }
    if buffer.len == CAPACITY {
        DROPPED.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let index = buffer.len;
    buffer.entries[index] = Some(Entry { object, key, value });
    buffer.len += 1;
}

/// Drains into caller-owned storage without I/O. A future worker may encode/write
/// these values outside callbacks. Smaller outputs leave remaining entries queued.
/// Returns copied-entry count and drops since the last successful drain/configuration.
pub fn drain(output: &mut [Option<Entry>]) -> Option<(usize, u64)> {
    let Ok(mut buffer) = BUFFER.try_lock() else {
        return None;
    };
    let count = output.len().min(buffer.len);
    output[..count].copy_from_slice(&buffer.entries[..count]);
    let old_len = buffer.len;
    buffer.entries.copy_within(count..old_len, 0);
    buffer.len -= count;
    let remaining = buffer.len;
    buffer.entries[remaining..old_len].fill(None);
    Some((count, DROPPED.swap(0, Ordering::Relaxed)))
}
