//! Assistance policies driven by copied observations.
pub mod controller;
pub mod survival;
pub mod auto_spacing;
pub mod autopilot_guard;
pub mod attack_forecast;
pub mod defense_response;
pub mod grab_handoff;
pub mod ledge_trap;
pub mod ledge_trump;
pub mod move_input;
pub(crate) mod opening;
pub mod out_of_shield;
pub mod posture;
pub mod reaction_rules;
pub mod spot_dodge;

use crate::fighters::fighter_data::{MoveData, Span};
use crate::shared::observations::gameplay::ControllerOutput;

/// The final catalog frame remains active until the next whole motion frame.
fn active_span(attack: &MoveData, frame: f32) -> Option<&Span> {
    attack.active.iter().find(|span| {
        (f32::from(span.first)..f32::from(span.last) + 1.).contains(&frame)
    })
}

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
