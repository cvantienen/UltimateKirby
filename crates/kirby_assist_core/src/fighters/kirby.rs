//! Kirby-specific input-only follow-ups.
use crate::shared::native_input::MAPPER_A;
use crate::shared::observations::gameplay::ControllerOutput;

pub fn supports_fair_followup(kind: i32) -> bool {
    crate::shared::controller::fighter_capabilities::supports(
        kind,
        crate::shared::controller::fighter_capabilities::Capability::FairFollowup,
    )
}

pub fn supports_trip_followup(kind: i32) -> bool {
    crate::shared::controller::fighter_capabilities::supports(
        kind,
        crate::shared::controller::fighter_capabilities::Capability::TripFollowup,
    )
}

mod fair_followup;
mod trip_followup;

pub use fair_followup::{FairContext, FairFollowup};
pub use trip_followup::{TripContext, TripFollowup, TripTarget};

// Follow-ups also suppress taunts; Plus/Minus remain available.
/// Controller buttons owned while a Kirby follow-up is active.
const FOLLOWUP_BUTTONS: u32 =
    crate::shared::native_input::ASSIST_BUTTONS | crate::shared::native_input::MAPPER_DPAD_BUTTONS;

use super::valid_facing;

/// Own every competing gameplay button and the left stick, holding `stick`.
fn hold(stick: [f32; 2]) -> ControllerOutput {
    ControllerOutput {
        owned: FOLLOWUP_BUTTONS,
        stick: Some(stick),
        ..ControllerOutput::default()
    }
}

/// `hold`, plus one fresh A press.
fn press_a(stick: [f32; 2]) -> ControllerOutput {
    ControllerOutput {
        requested: MAPPER_A,
        ..hold(stick)
    }
}
