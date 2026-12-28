//! Read-only, version-guarded native mode observation, not a menu-page classifier.
//! Layout provenance: UltimateTrainingModpack 875410e8448bad62a1e296ae3013bd889d0c3551,
//! src/common/game_mode.rs. Unknown images return no observation.
use std::sync::atomic::{AtomicUsize, Ordering};

static BASE: AtomicUsize = AtomicUsize::new(0);

// Module loads are transition evidence, not proof that a page is visible.
// Keep only menu-related ASCII identifiers, never arbitrary plugin paths.
static MENU_LOAD: std::sync::Mutex<(u32, [u8; 32])> = std::sync::Mutex::new((0, [0; 32]));

pub(crate) fn module_loaded(name: &str) {
    if name.len() > 32
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || !matches!(
            name,
            "menu"
                | "title"
                | "results"
                | "result"
                | "chara_select"
                | "stage_select"
                | "online"
                | "training"
        ) && !name.starts_with("menu_")
            && !name.starts_with("ui_")
    {
        return;
    }
    if let Ok(mut load) = MENU_LOAD.try_lock() {
        let mut bytes = [0; 32];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        *load = (load.0.wrapping_add(1).max(1), bytes);
    }
}

pub(super) fn menu_load() -> Option<(u32, [u8; 32])> {
    MENU_LOAD
        .try_lock()
        .ok()
        .map(|load| *load)
        .filter(|load| load.0 != 0)
}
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

impl ModeObservation {
    /// Mode context only. Never infer a cursor, active page or participant.
    pub fn context_id(self, phase: u8, training: u8) -> u8 {
        if !self.initialized {
            return 0;
        }
        let id = match self.mode {
            0x01000000 => 1,
            0x02010000 => 2,
            0x04010000 => 3,
            0x04020100 => 4,
            0x04020200 => 5,
            0x04020300 => 6,
            0x04030100 => 7,
            0x04030200 => 8,
            0x04030300 => 9,
            0x04040000 => 10,
            0x07010100..=0x07010102 => 11,
            0x07010200 => 12,
            0x07020000 => 13,
            _ => 0,
        };
        if matches!(phase, 2 | 3)
            && (matches!(id, 1 | 11) || training != 255 && (id == 10) != (training == 1))
        {
            return 0;
        }
        id
    }
}

#[test]
fn context_requires_consistent_native_evidence() {
    let mut mode = ModeObservation {
        initialized: true,
        melee: 0,
        mode: 0x04030200,
    };
    assert_eq!(mode.context_id(1, 255), 8);
    assert_eq!(mode.context_id(2, 1), 0);
    mode.mode = u32::from_le_bytes([2, 1, 1, 7]);
    assert_eq!(mode.context_id(1, 255), 11);
    assert_eq!(mode.context_id(2, 0), 0);
    mode.mode = 0x01000000;
    assert_eq!(mode.context_id(2, 0), 0);
    mode.initialized = false;
    assert_eq!(mode.context_id(1, 0), 0);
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
