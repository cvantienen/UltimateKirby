//! Copied data only. No game bindings or native fighter handles in this plugin.
use crate::api;
use kirby_assist_core::bridge::{self, serde};
use std::{
    cell::{Cell, RefCell},
    sync::OnceLock,
    time::{Duration, Instant},
};
#[path = "live/controller.rs"]
pub(crate) mod controller;
pub(crate) fn selected_hid_buttons(player: u32) -> Option<u64> {
    call(api::HID, &player).flatten()
}
pub(crate) static SERVICE: OnceLock<api::Exchange> = OnceLock::new();
thread_local! {
    static FRAME:Cell<Option<(api::Baseline,Instant)>>=const{Cell::new(None)};
    static VALID:Cell<bool>=const{Cell::new(false)};
    static BUFFERS:RefCell<([u8;bridge::MAX_BYTES],[u8;bridge::MAX_BYTES])>=const{RefCell::new(([0;bridge::MAX_BYTES],[0;bridge::MAX_BYTES]))};
}

pub(crate) fn call<T: serde::Serialize, R: serde::de::DeserializeOwned>(
    op: u32,
    value: &T,
) -> Option<R> {
    let invoke = *SERVICE.get()?;
    BUFFERS.with(|slot| {
        let mut buffers = slot.try_borrow_mut().ok()?;
        let (input, output) = &mut *buffers;
        let n = bridge::encode(value, input)?;
        let size = unsafe { invoke(op, input.as_ptr(), n, output.as_mut_ptr(), output.len()) };
        bridge::decode(output.get(..size)?)
    })
}
pub(crate) mod transport {
    use super::*;
    pub fn status() -> api::Status {
        call(api::STATUS, &()).unwrap_or_default()
    }
    pub fn reader_available() -> bool {
        SERVICE.get().is_some()
    }
    pub fn reader_enabled() -> bool {
        status().reader
    }
    pub fn set_enabled(on: bool) {
        let _: Option<()> = call(api::TCP, &on);
    }
    pub fn set_reader_enabled(on: bool) {
        invalidate();
        let _: Option<()> = call(api::READER, &on);
    }
}
pub(crate) mod hurtboxes {
    pub fn verified() -> bool {
        super::transport::status().body
    }
}
pub(crate) fn auto_reflect_available() -> bool {
    transport::status().reflect
}
pub(crate) mod attack_sources {
    use super::*;
    pub fn tracking(on: bool) {
        let _: Option<()> = call(api::TRACK, &on);
    }
    pub fn clear() {
        tracking(false);
    }
}
pub(crate) mod observations {
    use super::*;
    pub fn battle_menu_ready_go() -> Option<bool> {
        match FRAME.get()?.0.ready {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    pub fn valid_local_route(id: u32, index: i32) -> bool {
        complete()
            && FRAME
                .get()
                .is_some_and(|(b, _)| b.local == id && b.index == index)
    }
}
pub(crate) fn is_training_mode() -> bool {
    FRAME.get().is_some_and(|(b, _)| b.training == 1)
}
pub(crate) struct Lease;
impl Lease {
    pub fn enter(b: api::Baseline) -> Self {
        let now = Instant::now();
        FRAME.set(
            now.checked_sub(Duration::from_micros(b.age_us))
                .map(|time| (b, time)),
        );
        VALID.set(b.sampled == 1);
        Self
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        FRAME.set(None);
        invalidate();
    }
}
pub(crate) fn invalidate() {
    VALID.set(false);
}
pub(crate) fn complete() -> bool {
    VALID.get()
        && FRAME.get().is_some_and(|(_, t)| {
            t.elapsed() <= kirby_assist_core::shared::observations::observation::SNAPSHOT_LIFETIME
        })
}
pub(crate) fn with_current<T>(read: impl FnOnce(&api::Baseline, Instant) -> T) -> Option<T> {
    let (b, time) = FRAME.get()?;
    complete().then(|| read(&b, time))
}
