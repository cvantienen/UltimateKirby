//! Controller reports, mapper hooks and live stick-mash state.
//! HID masks here are hardware button names, separate from native mapper bits.
//! This module only produces requests; the live adapter applies them.
//! Collision-timed shield requests belong to `assistance::survival::tech_input`.
pub use crate::config::universal::{LiveConfig, LiveSettings};

pub use game_reader_api::input::{
    HID_A, HID_B, HID_L, HID_MINUS, HID_PLUS, HID_R, HID_X, HID_Y, HID_ZL, HID_ZR,
};
// Limit which bits the request utilities may affect; Plus/Minus are excluded.
pub const ASSIST_BUTTONS: u64 = HID_A | HID_B | HID_X | HID_Y | HID_L | HID_R | HID_ZL | HID_ZR;

// One full-strength cardinal direction per distinct mashable input update.
// A 90-degree turn gives a fresh direction without diagonal overlap or a
// button-mash request. These are normalized left-stick values, not C-stick.
const MASH_DIRECTIONS: [[f32; 2]; 4] = [
    [1.0, 0.0],  // Right
    [0.0, 1.0],  // Up
    [-1.0, 0.0], // Left
    [0.0, -1.0], // Down
];

/// One mash session per selected controller. Duplicate callbacks reuse the
/// cached direction; only distinct eligible native updates advance the cycle.
#[derive(Default)]
pub struct RawAutoControls {
    identity: Option<u32>,
    last_tick: Option<i64>,
    next_direction: usize,
    mash_stick: Option<[f32; 2]>,
}

impl RawAutoControls {
    /// Cached left-stick proposal. None returns ownership to fresh physical input.
    pub fn mash_stick(&self) -> Option<[f32; 2]> {
        self.mash_stick
    }

    /// Forget the current fighter and mash cadence.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Hitstop releases input without advancing or restarting the cycle.
    /// Resuming the same tick must not replay the released direction.
    pub fn pause_inputs(&mut self) {
        self.mash_stick = None;
    }

    /// Advance once per eligible native update. Cancellation outranks cached
    /// output and restarts the cycle on the next distinct active update.
    pub fn update(&mut self, settings: LiveSettings, input_tick: i64, object_id: u32, clatter_active: bool) {
        if self.identity != Some(object_id) || self.last_tick.is_some_and(|tick| input_tick < tick) {
            self.reset();
            self.identity = Some(object_id);
        }
        let duplicate = self.last_tick == Some(input_tick);
        self.last_tick = Some(input_tick);
        if !settings.enabled || !settings.auto_mash || !clatter_active {
            self.mash_stick = None;
            self.next_direction = 0;
            return;
        }
        if duplicate {
            return;
        }
        self.mash_stick = Some(MASH_DIRECTIONS[self.next_direction]);
        self.next_direction = (self.next_direction + 1) % MASH_DIRECTIONS.len();
    }
}

pub use game_reader_api::input::unique_instruction_offset;

pub mod mapper_hook {
    pub use game_reader_api::input::mapper_hook::*;

    #[cfg(test)]
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/live_input_mapper_hook.rs"));
}

#[cfg(test)]
#[path = "../../../tests/unit/live_input.rs"]
mod tests;
