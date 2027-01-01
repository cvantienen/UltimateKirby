//! Local planning types. They are never sent to the reader.
pub use super::facts::*;
use crate::{bridge::serde, live_input::LiveConfig};
pub use game_reader_api::*;

/// Bounded acquisition hints. Recipes, bindings and controller settings never cross the ABI.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct CaptureOptions {
    pub sequence_input_delay_frames: u8,
    pub tilt_stick: bool,
    pub auto_di: bool,
    pub auto_sdi: bool,
    pub ledge: LedgeFilter,
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
#[serde(crate = "crate::bridge::serde")]
pub struct LedgeFilter {
    pub drop_defense: bool,
    pub slots: [bool; crate::fighters::fighter_profiles::presets::PresetSlot::COUNT],
}

impl From<&LiveConfig> for CaptureOptions {
    fn from(config: &LiveConfig) -> Self {
        Self {
            sequence_input_delay_frames: config.sequence_input_delay_frames,
            tilt_stick: config.auto_turn_tilts_c_stick_tilt_mapping,
            auto_di: config.auto_di.enabled,
            auto_sdi: config.auto_sdi,
            ledge: LedgeFilter {
                drop_defense: config.assist.drop_defense,
                slots: config.assist.sequence_overrides.each_ref().map(Option::is_some),
            },
        }
    }
}

pub struct Request {
    pub snapshot: SnapshotId,
    pub index: i32,
    pub config: CaptureOptions,
    pub flags: AutomaticFlags,
    pub observe_hit: bool,
    pub needs: ObservationNeeds,
    pub policy: ObservationPolicySnapshot,
    pub tracked: Option<u32>,
    pub preview: bool,
}
pub struct Response {
    pub facts: CapturedFacts,
    pub own: NativeObservationBasics,
    pub tech_obs: TechObservation,
    pub grab_clock_opponent: Option<crate::shared::observations::gameplay::Opponent>,
    pub guard_clock: Option<(u32, crate::assistance::autopilot_guard::GuardClock)>,
}
