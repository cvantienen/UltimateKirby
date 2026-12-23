//! Fighter-specific policies, profiles and read-only game data.
use crate::shared::observations::gameplay::ControllerOutput;

pub use crate::config::fighter as fighter_tuning;
pub mod fighter_data;
/// Native IDs, including non-playable forms and the random selection sentinel.
pub mod fighter_kinds {
    include!(concat!(env!("OUT_DIR"), "/fighter_kinds.rs"));
    pub const PLAYABLE_KIND_COUNT: i32 = SORA + 1;
}
pub mod fighter_profiles;
pub mod game_and_watch;
pub mod kirby;
pub mod lucina;
pub mod native_states;

/// A policy and its last proposed controller report. Clearing a proposal leaves
/// the fighter's attempt history intact until the policy itself is reset.
#[derive(Default)]
pub struct FighterRuntime<P> {
    policy: P,
    output: ControllerOutput,
}

impl<P> FighterRuntime<P> {
    const fn with_policy(policy: P) -> Self {
        Self { policy, output: ControllerOutput::NONE }
    }

    pub fn policy(&self) -> &P {
        &self.policy
    }

    pub fn output(&self) -> ControllerOutput {
        self.output
    }

    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut P) -> ControllerOutput) {
        self.output = sample(&mut self.policy);
    }

    pub fn reset(&mut self)
    where
        P: Default,
    {
        *self = Self::default();
    }
}

fn down_special_output() -> ControllerOutput {
    ControllerOutput {
        requested: crate::shared::native_input::MAPPER_B,
        owned: crate::policies::ledge_trap::SEQUENCE_BUTTONS,
        stick: Some([0., -1.]),
        ..Default::default()
    }
}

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
        IdleCrouch,
    }

    pub const fn supported_fighters(capability: Capability) -> &'static [i32] {
        match capability {
            Capability::MeleeCounter => &[crate::fighters::fighter_kinds::LUCINA],
            Capability::ProjectileReflector => &[crate::fighters::fighter_kinds::MR_GAME_AND_WATCH],
            Capability::FairFollowup | Capability::TripFollowup | Capability::IdleCrouch => {
                &[crate::fighters::fighter_kinds::KIRBY]
            }
        }
    }

    pub fn supports(kind: i32, capability: Capability) -> bool {
        supported_fighters(capability).contains(&kind)
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/controller_fighter_capabilities.rs"));
    }
}
