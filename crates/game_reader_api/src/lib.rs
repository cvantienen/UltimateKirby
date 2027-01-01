//! Portable frame contract and recording schema. No native hooks or policy dependencies.
//!
//! Passive consumers resolve [`OBSERVER_SYMBOL`] at common-module load, then call
//! the resulting [`Observe`] function with [`VERSION`] and a permanent callback.
//! Do not retain callback pointers. A repeated tick is not a new simulation step.
//!
//! ```
//! use game_reader_api::{Baseline, Observe, Report, VERSION};
//! unsafe extern "C" fn observe(tick: u32, frame: *const Baseline, input: *const Report) {
//!     let (frame, input) = unsafe { (&*frame, &*input) };
//!     let current = (tick, frame.local, input.current_buttons);
//!     // Copy only what the consumer needs; never block the game thread.
//! }
//! # unsafe fn register(subscribe: Observe) -> bool {
//! unsafe { subscribe(VERSION, observe) }
//! # }
//! ```
use std::ffi::c_void;

/// Wire identifiers shared with the offline recording decoder.
pub mod recording_schema {
    /// Fixed payload length excludes the six-byte header and optional controller data.
    #[derive(Clone, Copy)]
    pub struct Section {
        pub id: u16,
        pub payload: usize,
        pub limit: usize,
    }

    impl Section {
        pub const fn encoded_len(self) -> usize {
            6 + self.payload
        }

        fn write_header(self, out: &mut Vec<u8>, extra: usize) {
            out.extend_from_slice(&self.id.to_le_bytes());
            out.extend_from_slice(&((self.payload + extra) as u32).to_le_bytes());
        }
    }

    include!(concat!(env!("OUT_DIR"), "/recording_schema.rs"));

    impl Query {
        pub fn value_type(self) -> u8 {
            TYPES[self as usize]
        }
    }

    pub fn query_value_type(id: u16) -> Option<u8> {
        TYPES
            .get(usize::from(id))
            .copied()
            .filter(|&kind| kind != 0)
    }
}

pub const SNAPSHOT_LIFETIME: std::time::Duration = std::time::Duration::from_millis(35);

/// Identity of one copied battle capture, independent of controller polls and motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotId {
    pub generation: u64,
    pub update: u64,
    pub local: u32,
}

impl SnapshotId {
    /// Reader counters wrap and are shared by all local routes. A different
    /// fighter ID alone cannot make a repeated or older publication fresh.
    pub fn newer_than(self, last: Self) -> bool {
        let delta = if self.generation == last.generation {
            self.update.wrapping_sub(last.update)
        } else {
            self.generation.wrapping_sub(last.generation)
        };
        (1..=i64::MAX as u64).contains(&delta)
    }


    pub fn same_session(self, other: Self) -> bool {
        self.local == other.local && self.generation == other.generation
    }
}

/// Identity and wall-clock limit of copied live information. Freshness alone
/// does not establish controller-update or native-object validity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotStamp {
    pub id: SnapshotId,
    pub captured: std::time::Instant,
}
impl SnapshotStamp {
    pub fn fresh_at(self, now: std::time::Instant) -> bool {
        now.checked_duration_since(self.captured)
            .is_some_and(|age| age <= SNAPSHOT_LIFETIME)
    }
}

pub const OBSERVER_SYMBOL: &std::ffi::CStr = c"game_reader_observe_v7";
pub const MAPPER_SYMBOL: &std::ffi::CStr = c"game_reader_subscribe_v7";
pub const VERSION: u32 = 7;

/// Synchronous, copied observations only. Neither pointer may be retained.
pub type Observer = unsafe extern "C" fn(u32, *const Baseline, *const Report);
pub type Observe = unsafe extern "C" fn(u32, Observer) -> bool;
pub type Exchange = unsafe extern "C" fn(u32, *const u8, usize, *mut u8, usize) -> usize;
/// Exclusive input integration. Read-only clients should use [`Observe`] instead.
pub type Subscribe = unsafe extern "C" fn(u32, Mapper) -> Option<Exchange>;
pub type Original = unsafe extern "C" fn(*mut c_void);
pub type Mapper =
    unsafe extern "C" fn(i32, *mut c_void, *mut c_void, *const Baseline, Original, *mut c_void, *mut c_void);
pub const FACT: u32 = 1;
pub const STATUS: u32 = 2;
/// Enable or suspend sampling for the exclusive mapper only, not observers or TCP.
pub const READER: u32 = 3;
pub const TCP: u32 = 4;
pub const TRACK: u32 = 5;
pub const HID: u32 = 6;
pub const CONTROLLERS: u32 = 8;
pub const SELECT_PLAYER: u32 = 9;

pub const FIGHTER_CAPACITY: usize = 16;

/// A valid identity may outlive its combat pose during death or respawn.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Actor {
    pub team: u64,
    pub previous_status: i32,
    pub stopped: u8,
    pub links: [u8; 2],
    pub scale: f32,
    pub motion_end: f32,
    pub shield: [f32; 2],
    pub entry: i32,
    pub present: u8,
    pub pose_valid: u8,
    pub id: u32,
    pub kind: i32,
    pub status: i32,
    pub situation: i32,
    pub motion: u64,
    pub frame: f32,
    pub rate: f32,
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub facing: f32,
    pub damage: f32,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Baseline {
    pub actors: [Actor; FIGHTER_CAPACITY],
    pub roster: [u32; FIGHTER_CAPACITY],
    pub unresolved: u64,
    pub verified_layout: u8,
    pub stage: i32,
    pub generation: u64,
    pub update: u64,
    pub age_us: u64,
    pub local: u32,
    pub scale: f32,
    pub motion: u64,
    pub capture_link: u8,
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
    pub fn statuses(&self) -> [Option<(u32, i32)>; FIGHTER_CAPACITY] {
        self.actors
            .each_ref()
            .map(|actor| (actor.present == 1).then_some((actor.id, actor.status)))
    }

    pub fn identity(&self) -> SnapshotId {
        SnapshotId {
            generation: self.generation,
            update: self.update,
            local: self.local,
        }
    }
}

pub mod fighters;
pub mod geometry;
pub mod input;
pub mod controller_layout;
#[cfg(target_os = "switch")]
pub mod hid;
pub mod objects;

pub mod codec;
pub mod facts;
#[derive(Default, serde::Serialize, serde::Deserialize)]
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
}

impl Actor {
    pub fn scale_value(&self) -> f32 {
        self.scale
    }
    pub fn end_value(&self) -> f32 {
        self.motion_end
    }
    pub fn linked(&self) -> bool {
        self.links.contains(&1)
    }
    pub fn stopped_value(&self) -> bool {
        self.stopped != 0
    }
    pub fn stable_combat_pose(&self) -> bool {
        self.pose_valid == 1
    }
}
