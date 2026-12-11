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
        Capability::MeleeCounter => &[crate::fighters::fighter_kinds::LUCINA],
        Capability::ProjectileReflector => &[crate::fighters::fighter_kinds::MR_GAME_AND_WATCH],
        Capability::FairFollowup | Capability::TripFollowup => {
            &[crate::fighters::fighter_kinds::KIRBY]
        }
    }
}

pub fn supports(kind: i32, capability: Capability) -> bool {
    supported_fighters(capability).contains(&kind)
}

#[cfg(test)]
#[path = "../../../tests/unit/controller_fighter_capabilities.rs"]
mod tests;
