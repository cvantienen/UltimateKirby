//! Non-battle updates: only version-checked mode globals and copied UI state.
//! A mode word is not evidence of a particular stock menu page.
use super::{scene, transport};
use std::sync::atomic::{
    AtomicU64,
    Ordering::{Acquire, Release},
};
use std::time::{Duration, Instant};

static OVERLAY: AtomicU64 = AtomicU64::new(0);
static PHASE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn overlay((visible, page, kind): (bool, u8, i32)) {
    if (page < 7 || page == 255) && kind >= -1 {
        OVERLAY.store(
            1 << 16 | u64::from(visible) | (u64::from(page) << 8) | ((kind as u32 as u64) << 32),
            Release,
        );
    }
}

pub(crate) fn observe(phase: u8, training: bool) {
    PHASE.store(
        u64::from(phase) | (u64::from(training) << 8) | (1 << 16),
        Release,
    );
}

#[derive(Default)]
pub(super) struct Screens {
    last: Option<Instant>,
    previous: Option<[u8; 16]>,
    menu: u64,
    phase: u64,
    observed: Option<Instant>,
}
impl Screens {
    pub(super) fn poll(&mut self, session: u64) {
        let now = Instant::now();
        if self
            .last
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(16))
        {
            return;
        }
        self.last = Some(now);
        let stamp = PHASE.swap(0, Acquire);
        if stamp != 0 {
            self.phase = stamp;
            self.observed = Some(now);
        }
        let mut data = [0u8; 16];
        data[1] = 255;
        data[2] = 255;
        if self
            .observed
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(150))
        {
            data[0] = self.phase as u8;
            data[1] = (self.phase >> 8) as u8;
        }
        if let Some(mode) = scene::current() {
            data[2] = mode.initialized.into();
            data[3] = mode.melee;
            data[4..8].copy_from_slice(&mode.mode.to_le_bytes());
            data[8] |= 1;
        }
        if data[0] != 2 {
            if let Some(hid) = unsafe { super::hid::selected_hid_buttons(crate::live::PLAYER.load(Acquire)) } {
                let buttons = kirby_assist_core::shared::native_input::menu_mapper_buttons(hid);
                data[8] |= 2;
                data[12..].copy_from_slice(&buttons.to_le_bytes());
            }
        }
        let menu = OVERLAY.load(Acquire);
        if menu != 0 {
            data[8] |= 4;
        }
        if self.previous != Some(data) && transport::publish(session, 5, 0, &data) {
            self.previous = Some(data);
        }
        if self.menu != menu {
            let payload = (menu & !(1 << 16)).to_le_bytes();
            if transport::publish(session, 6, 0, &payload) {
                self.menu = menu;
            }
        }
    }
}
