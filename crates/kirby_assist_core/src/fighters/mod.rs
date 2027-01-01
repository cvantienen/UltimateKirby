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
        DownSpecialCounter,
        FairFollowup,
        TripFollowup,
    }

    pub fn supports(kind: i32, capability: Capability) -> bool {
        match capability {
            Capability::DownSpecialCounter => super::fighter_data::fighter(kind)
                .is_some_and(|data| data.counter_startup.is_some()),
            Capability::FairFollowup | Capability::TripFollowup => kind == super::fighter_kinds::KIRBY,
        }
    }
}
