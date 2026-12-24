//! Fighter-specific policies, profiles and read-only game data.

pub use crate::config::fighter as fighter_tuning;
pub mod fighter_data;
pub use game_reader_api::fighters::fighter_kinds;
pub mod fighter_profiles;
pub mod kirby;
pub mod native_states;

/// Native facing is ±1; anything else is an unreadable observation.
pub(crate) fn valid_facing(facing: f32) -> bool {
    facing.is_finite() && facing.abs() >= 0.5
}

pub mod capabilities {
    //! Verified fighter-specific input adapters, not a roster of native move abilities.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Capability {
        MeleeCounter,
        ProjectileReflector,
        FairFollowup,
        TripFollowup,
    }

    pub const fn supported_fighters(capability: Capability) -> &'static [i32] {
        match capability {
            Capability::MeleeCounter | Capability::ProjectileReflector => &[],
            Capability::FairFollowup | Capability::TripFollowup => {
                &[crate::fighters::fighter_kinds::KIRBY]
            }
        }
    }

    pub fn supports(kind: i32, capability: Capability) -> bool {
        supported_fighters(capability).contains(&kind)
    }
}
