use crate::bridge::serde;

/// One mapper/controller frame accounts for the live callback and overlay
/// before the game consumes the Guard edge.
pub const TECH_INPUT_DELAY_FRAMES: f32 = 1.0;

/// Mixed assessment: copied native status/situation and stop duration, plus a
/// program-derived contact deadline. This is not a raw game-state snapshot.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct TechAssessment {
    /// Native fighter status at assessment time.
    pub status: i32,
    /// Native ground/air situation at assessment time.
    pub situation: i32,
    /// First predicted floor, wall, or ceiling contact, including remaining hitstop.
    pub contact_in: Option<f32>,
    /// Remaining native damage-stop frames.
    pub remaining_stop: u64,
}
