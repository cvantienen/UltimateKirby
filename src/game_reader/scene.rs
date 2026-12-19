//! Read-only, version-guarded native mode observation, not a menu-page classifier.
//! Layout provenance: UltimateTrainingModpack 875410e8448bad62a1e296ae3013bd889d0c3551,
//! src/common/game_mode.rs. Unknown images return no observation.
use std::sync::atomic::{AtomicUsize, Ordering};

static BASE: AtomicUsize = AtomicUsize::new(0);
const INITIALIZED: usize = 0x53144d8;
const MELEE: usize = 0x52c51b0;
const MODE: usize = 0x53050f0;
const TRAINING_PREDICATE: usize = 0x1671650;
const PREDICATE_BYTES: [u8; 32] = [
    0xfd, 0x7b, 0xbf, 0xa9, 0xfd, 0x03, 0x00, 0x91, 0x08, 0xe5, 0x01, 0xf0, 0x08, 0x61, 0x13, 0x91,
    0x08, 0xfd, 0xdf, 0x08, 0x48, 0x01, 0x00, 0x36, 0xa8, 0xe2, 0x01, 0x90, 0x08, 0xc1, 0x46, 0x39,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeObservation {
    pub initialized: bool,
    /// Raw native melee flag; not a battle-liveness assertion.
    pub melee: u8,
    /// Raw native mode word; does not identify a particular menu page.
    pub mode: u32,
}

#[cfg(not(test))]
pub(crate) fn init() {
    let Some(base) = super::memory::main_base() else {
        return;
    };
    if ![
        (TRAINING_PREDICATE, 32),
        (INITIALIZED, 1),
        (MELEE, 1),
        (MODE, 4),
    ]
    .into_iter()
    .all(|(offset, size)| {
        base.checked_add(offset)
            .is_some_and(|address| readable(address, size))
    }) {
        return;
    }
    let code = unsafe { std::slice::from_raw_parts((base + TRAINING_PREDICATE) as *const u8, 32) };
    if code == PREDICATE_BYTES {
        BASE.store(base, Ordering::Release);
    }
}

#[cfg(not(test))]
fn readable(address: usize, size: usize) -> bool {
    super::memory::readable(address, size)
}

/// Fixed main-module data remains mapped after startup verification. No native
/// object pointer is retained. Reads are not an atomic scene-transition snapshot.
pub fn current() -> Option<ModeObservation> {
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return None;
    }
    unsafe {
        let initialized = ((base + INITIALIZED) as *const u8).read_volatile();
        let melee = ((base + MELEE) as *const u8).read_volatile();
        let mode = ((base + MODE) as *const u32).read_volatile();
        if ((base + INITIALIZED) as *const u8).read_volatile() != initialized
            || ((base + MELEE) as *const u8).read_volatile() != melee
            || ((base + MODE) as *const u32).read_volatile() != mode
        {
            return None;
        }
        Some(ModeObservation {
            initialized: initialized & 1 != 0,
            melee,
            mode,
        })
    }
}
