//! Process-local ABI. Both modules live until title exit. Only the controller
//! report copies are shared during the synchronous mapper call.
pub use super::facts::*;
use crate::{bridge::serde, live_input::LiveConfig};
use std::ffi::c_void;

pub const VERSION: u32 = 4;
pub type Exchange = unsafe extern "C" fn(u32, *const u8, usize, *mut u8, usize) -> usize;
pub type Attach = unsafe extern "C" fn(
    u32,
    Exchange,
    *mut Option<crate::fighters::fighter_data::Provider>,
) -> Option<Mapper>;
pub type Original = unsafe extern "C" fn(*mut c_void);
pub type Mapper = unsafe extern "C" fn(
    i32,
    *mut c_void,
    *mut c_void,
    *const Baseline,
    *mut Decision,
    Original,
    *mut c_void,
);
pub const COLLECT: u32 = 1;
pub const STATUS: u32 = 2;
pub const READER: u32 = 3;
pub const TCP: u32 = 4;
pub const TRACK: u32 = 5;
pub const HID: u32 = 6;
pub const OVERLAY: u32 = 7;
pub const CONTROLLERS: u32 = 8;
pub const SELECT_PLAYER: u32 = 9;

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Decision {
    pub flags: u64,
    pub owner: u16,
    pub valid: u8,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Baseline {
    pub generation: u64,
    pub update: u64,
    pub age_us: u64,
    pub local: u32,
    pub kind: i32,
    pub status: i32,
    pub situation: i32,
    pub next_status: i32,
    pub index: i32,
    pub ready: i8,
    pub training: u8,
    pub sampled: u8,
    pub stopped: u8,
    pub captured: u8,
    pub changing: i8,
    pub has_next: u8,
    pub intro: u8,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct Status {
    pub enabled: bool,
    pub connected: bool,
    pub error: bool,
    pub frames: u64,
    pub dropped: u64,
    pub read_failures: u64,
    pub queued: usize,
    pub bytes: u64,
    pub fps: u64,
    pub bytes_per_sec: u64,
    pub reader: bool,
    pub body: bool,
    pub reflect: bool,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct Request {
    pub generation: u64,
    pub update: u64,
    pub local: u32,
    pub index: i32,
    pub config: LiveConfig,
    pub needs: ObservationNeeds,
    pub policy: ObservationPolicySnapshot,
    pub tracked: Option<u32>,
    pub preview: bool,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct Response {
    pub facts: CapturedFacts,
    pub flags: AutomaticFlags,
    pub own: NativeObservationBasics,
    pub tech_obs: TechObservation,
    pub floor_history: crate::assistance::survival::tech_prediction::FloorMotionHistory,
    pub known_statuses: [Option<(u32, i32)>; 16],
    pub grab_clock_opponent: Option<crate::shared::observations::gameplay::Opponent>,
    pub guard_clock: Option<(u32, crate::assistance::autopilot_guard::GuardClock)>,
}

/// Only the physical controls are copied. No native object or vtable addresses.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Report {
    pub current_buttons: u32,
    pub previous_buttons: u32,
    pub just_down: u32,
    pub just_release: u32,
    pub left_stick_x: f32,
    pub left_stick_y: f32,
    pub right_stick_x: f32,
    pub right_stick_y: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub connected: u8,
    pub npad: u32,
    pub autorepeat: [u32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MappedInputs {
    pub buttons: u32,
    pub left_x: i8,
    pub left_y: i8,
    pub right_x: i8,
    pub right_y: i8,
}

impl Baseline {
    pub fn identity(self) -> crate::shared::observations::observation::SnapshotId {
        crate::shared::observations::observation::SnapshotId {
            generation: self.generation,
            update: self.update,
            local: self.local,
        }
    }
}
