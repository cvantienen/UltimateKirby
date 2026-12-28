//! Copied data only. No game bindings or native fighter handles in this plugin.
use crate::{api, game_reader as game};
use kirby_assist_core::{
    assistance::{ledge_trump::nearest_floor_edge, survival::combat_assist::SdiContext},
    bridge::tech_types,
    manual_controls::ManualContext,
    shared::observations::gameplay::GameplayContext,
};
#[path = "reader_client/adapters/damage.rs"]
mod damage;
pub(crate) mod facts;
#[path = "reader_client/reads/frame.rs"]
mod frame;
#[path = "reader_client/adapters/hitboxes.rs"]
mod hitboxes;
#[path = "reader_client/acquisition/mod.rs"]
mod observation;
#[path = "reader_client/reads/mod.rs"]
mod targets;
#[path = "reader_client/adapters/tech.rs"]
mod tech;
use api::facts::native_params;
use kirby_assist_core::bridge::{self, serde};
use std::{
    cell::{Cell, RefCell},
    sync::OnceLock,
    time::{Duration, Instant},
};
use targets::{combat_targets, nearest_ledge_opponent};
use tech::assess_tech;
#[path = "live/controller.rs"]
pub(crate) mod controller;
pub(crate) fn selected_hid_buttons(player: u32) -> Option<u64> {
    call(api::HID, &player).flatten()
}
pub(crate) static SERVICE: OnceLock<api::Exchange> = OnceLock::new();
type ExchangeBuffer = [u8; bridge::MAX_BYTES];
type CaptureResult = (
    api::Response,
    kirby_assist_core::assistance::autopilot_guard::CounterFrame,
);

thread_local! {
    static FRAME: RefCell<Option<(api::Baseline, Instant)>> = const { RefCell::new(None) };
    static VALID: Cell<bool> = const { Cell::new(false) };
    static BUFFERS: RefCell<(ExchangeBuffer, ExchangeBuffer)> = const {
        RefCell::new(([0; bridge::MAX_BYTES], [0; bridge::MAX_BYTES]))
    };
}

pub(crate) fn call<T: serde::Serialize, R: serde::de::DeserializeOwned>(
    op: u32,
    value: &T,
) -> Option<R> {
    exchange(op, value, bridge::decode)
}

fn exchange<T: serde::Serialize, R>(
    op: u32,
    value: &T,
    decode: impl FnOnce(&[u8]) -> Option<R>,
) -> Option<R> {
    let invoke = *SERVICE.get()?;
    BUFFERS.with(|slot| {
        let mut buffers = slot.try_borrow_mut().ok()?;
        let (input, output) = &mut *buffers;
        let n = bridge::encode(value, input)?;
        let size = unsafe { invoke(op, input.as_ptr(), n, output.as_mut_ptr(), output.len()) };
        decode(output.get(..size)?)
    })
}
/// Single acquisition boundary for all battle policies, tied to the current mapper lease.
pub(crate) fn snapshot(request: api::Request) -> Option<CaptureResult> {
    let matches = with_current(|base, _| {
        base.generation == request.generation
            && base.update == request.update
            && base.local == request.local
            && base.index == request.index
    })?;
    if !matches {
        return None;
    }
    let response = unsafe { observation::collect(request) }?;
    complete().then_some(response)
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
pub(crate) mod attack_sources {
    pub use super::facts::projectiles;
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
        match FRAME.with_borrow(|frame| frame.as_ref().map(|(b, _)| b.ready))? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
    pub fn valid_local_route(id: u32, index: i32) -> bool {
        with_current(|b, _| b.local == id && b.index == index) == Some(true)
    }
}
pub(crate) fn is_training_mode() -> bool {
    FRAME.with_borrow(|frame| frame.as_ref().is_some_and(|(b, _)| b.training == 1))
}
pub(crate) struct Lease;
impl Lease {
    pub fn enter(b: api::Baseline) -> Self {
        let now = Instant::now();
        FRAME.replace(
            now.checked_sub(Duration::from_micros(b.age_us))
                .map(|time| (b, time)),
        );
        VALID.set(b.sampled == 1);
        Self
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        FRAME.replace(None);
        invalidate();
    }
}
pub(crate) fn invalidate() {
    VALID.set(false);
}
pub(crate) fn complete() -> bool {
    with_current(|_, _| ()).is_some()
}

pub(crate) fn with_current<T>(read: impl FnOnce(&api::Baseline, Instant) -> T) -> Option<T> {
    if !VALID.get() {
        return None;
    }
    FRAME.with_borrow(|slot| {
        let (base, captured) = slot.as_ref()?;
        (captured.elapsed() <= api::SNAPSHOT_LIFETIME).then(|| read(base, *captured))
    })
}
