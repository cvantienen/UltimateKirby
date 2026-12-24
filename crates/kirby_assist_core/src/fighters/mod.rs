//! Fighter-specific policies, profiles and read-only game data.

pub use crate::config::fighter as fighter_tuning;
pub mod fighter_data;
/// Native IDs, including non-playable forms and the random selection sentinel.
pub mod fighter_kinds {
    include!(concat!(env!("OUT_DIR"), "/fighter_kinds.rs"));
    pub const PLAYABLE_KIND_COUNT: i32 = SORA + 1;
}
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
