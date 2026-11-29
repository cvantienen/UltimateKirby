//! Small copied fighter samples; networking never owns or reads native game pointers.
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// Limits observation work and traffic to at most twenty samples per player per second.
/// Beginner explanation: this starter watches the game without streaming every native query.
pub const OBSERVATION_INTERVAL: Duration = Duration::from_millis(50);
/// A missing callback must not leave an old fighter looking like a current observation.
pub const OBSERVATION_MAXIMUM_AGE: Duration = Duration::from_millis(250);

/// Read-only facts for one primary fighter entry, not a controller command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FighterObservation {
    /// Zero-based native player entry; this does not establish controller ownership.
    pub player_entry_identifier: u32,
    /// Native battle-object identity, not an address into game memory.
    pub fighter_object_identifier: u32,
    /// Native character-kind identifier; the computer can translate it into a name.
    pub fighter_kind: i32,
    /// Native fighter status identifier, such as an attack or hitstun state.
    pub status_kind: i32,
    /// Native situation identifier; 0 is ground and 2 is air, with other situations possible.
    pub situation_kind: i32,
    /// Horizontal and vertical world coordinates, not screen pixels.
    pub position_x: f32,
    pub position_y: f32,
    /// Native facing sign: normally -1 for left or +1 for right.
    pub facing_direction: f32,
    /// Current damage percentage, not a count of hits.
    pub damage_percent: f32,
    /// Fractional frame within the current animation, NOT a global game-frame counter.
    pub animation_frame: f32,
    /// Native Hash40 animation identity; preserved exactly as an integer on the wire.
    pub motion_identifier: u64,
    /// Remaining stocks from fighter information; None means the information was unavailable.
    pub remaining_stocks: Option<u32>,
    /// Sum of native kinetic energies, in world units per engine update (not pixels/second).
    pub velocity_x: f32,
    pub velocity_y: f32,
}

impl FighterObservation {
    /// Rejects invalid entries and non-finite native values before publication or decoding.
    pub fn is_valid(self) -> bool {
        self.player_entry_identifier < 8
            && [
                self.position_x,
                self.position_y,
                self.facing_direction,
                self.damage_percent,
                self.animation_frame,
                self.velocity_x,
                self.velocity_y,
            ]
            .into_iter()
            .all(f32::is_finite)
            && self.damage_percent >= 0.0
            && self.animation_frame >= 0.0
    }
}

/// A copied sample plus a local clock and ordering tag; no native pointers survive the callback.
#[derive(Clone, Copy)]
pub struct TimedFighterObservation {
    pub observation: FighterObservation,
    pub sample_sequence_number: u64,
    pub sampled_instant: Instant,
}

/// Battle facts copied only within a native callback; absence is never treated as a specific menu.
#[derive(Clone, Copy)]
pub struct GameContextObservation {
    pub ready_go: bool,
    pub result_mode: bool,
    pub fighter_entry_count: u32,
    /// Numeric stage identity; stage names/variants require a verified separate mapping.
    pub stage_identifier: i32,
    pub sampled_instant: Instant,
}

/// The transport publishes unavailable context when this callback sample expires.
pub static GAME_CONTEXT_OBSERVATION: Mutex<Option<GameContextObservation>> = Mutex::new(None);

/// Fixed capacity keeps this starter bounded even if a match runs for hours.
pub static FIGHTER_OBSERVATIONS: Mutex<[Option<TimedFighterObservation>; 8]> =
    Mutex::new([None; 8]);
