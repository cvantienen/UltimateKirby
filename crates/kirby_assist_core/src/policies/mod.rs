//! Policies are grouped by responsibility. Re-exports keep caller paths stable.
mod defense {
    pub mod autopilot_guard;
    pub mod counter;
    pub mod defense_response;
    pub mod out_of_shield;
    pub mod spot_dodge;
}

mod execution {
    pub mod grab_handoff;
    pub mod move_input;
    pub(crate) mod opening;
}

mod ledge {
    pub mod ledge_trap;
    pub mod ledge_trump;
}

mod movement {
    pub mod auto_spacing;
    pub mod posture;
}

pub mod reaction_rules;

pub use defense::{autopilot_guard, counter, defense_response, out_of_shield, spot_dodge};
pub(crate) use execution::opening;
pub use execution::{grab_handoff, move_input};
pub use ledge::{ledge_trap, ledge_trump};
pub use movement::{auto_spacing, posture};

use crate::shared::observations::gameplay::ControllerOutput;

/// A lazily initialized policy and its last proposal. An empty report need
/// not end the policy, for example while waiting for native confirmation.
#[derive(Default)]
pub struct OptionalRuntime<P> {
    policy: Option<P>,
    output: ControllerOutput,
}

impl<P: Default> OptionalRuntime<P> {
    pub const fn new() -> Self {
        Self { policy: None, output: ControllerOutput::NONE }
    }

    pub fn policy(&self) -> Option<&P> {
        self.policy.as_ref()
    }

    pub fn policy_mut(&mut self) -> Option<&mut P> {
        self.policy.as_mut()
    }

    pub fn acquire_policy(&mut self) -> &mut P {
        self.policy.get_or_insert_with(P::default)
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut P) -> ControllerOutput) {
        self.output = sample(self.acquire_policy());
    }

    pub fn output(&self) -> ControllerOutput {
        self.output
    }

    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}
