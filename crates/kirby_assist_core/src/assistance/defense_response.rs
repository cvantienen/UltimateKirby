//! Controller sequences shared by shield and spot-dodge responses.
use crate::fighters::native_states::{self, situation};
use crate::config::settings::AssistSettings;
use crate::assistance::ledge_trap::InputTimeline;
use crate::assistance::move_input::{finite_positions, DeliveryBudget, UpBFlow};
use crate::assistance::reaction_rules::{
    automatic_follow_target_available, automatic_plan, sample_automatic_plan, immediate_up_b,
    PlaybackStep,
};
use crate::sequence_config::Sequence;
use crate::assistance::controller::action_owner::native_grab_active;
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};

#[cfg(test)]
#[path = "../../tests/unit/policy_defense_response.rs"]
mod defense_helper_tests;

/// A mapped grab can wait through hitstop, but ends on native catch or interruption.
pub(super) fn can_wait_for_grab(context: GameplayContext, status: i32) -> bool {
    context.gameplay && crate::assistance::grab_handoff::GrabHandoff::can_queue(status, context.situation)
}

#[derive(Default)]
pub struct Response {
    plan: Option<InputTimeline>,
    target: Option<u32>,
    up_b: UpBFlow,
    grab_delivery: DeliveryBudget,
}
impl Response {
    pub const fn new() -> Self {
        Self { plan: None, target: None, up_b: UpBFlow::new(), grab_delivery: DeliveryBudget::new() }
    }
    crate::assistance::reaction_rules::playback_accessors!(automatic_up_b);

    pub fn configured_committed(&self) -> bool {
        self.target.is_some()
    }
    pub fn grab_delivery_pending(&self) -> bool {
        self.grab_delivery.started()
    }
    pub fn mapped_grab(&mut self, tick: i64, target: u32) {
        if self.target == Some(target) {
            self.grab_delivery.record_poll(tick);
        }
    }
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.grab_delivery_pending() {
            self.grab_delivery.record_poll(tick);
        }
        if self.automatic_up_b() {
            self.up_b.tick(tick);
        }
    }
    /// Stop playback without forgetting a controller Grab still in flight.
    pub fn suspend(&mut self) {
        if self.grab_delivery_pending() {
            self.plan = None;
            self.up_b.disarm();
        } else {
            self.cancel();
        }
    }
    pub fn cancel(&mut self) {
        *self = Self::new();
    }
    /// Admission and ongoing playback have different status rules, but both
    /// require the same actor and a usable position on each side.
    pub(super) fn locked_target(
        id: Option<u32>,
        context: GameplayContext,
        enemy: Option<Opponent>,
        available: impl FnOnce(i32) -> bool,
    ) -> Option<Opponent> {
        enemy.filter(|e| {
            Some(e.id) == id && finite_positions(e.position, context.position) && available(e.status)
        })
    }

    /// Common admission for an explicitly configured automatic response: native
    /// control now, an available target and no grab already in progress.
    fn can_begin(context: GameplayContext, enemy: Opponent) -> bool {
        context.gameplay
            && context.situation == situation::GROUND
            && !context.stopped
            && context.can_act
            && (crate::assistance::reaction_rules::automatic_start_status(context.status)
                || context.status == native_states::ESCAPE)
            && crate::assistance::reaction_rules::automatic_target_available(enemy.status)
            && !native_grab_active(context.status)
    }

    pub fn start_sequence(
        &mut self,
        mut sequence: Sequence,
        context: GameplayContext,
        enemy: Opponent,
    ) -> bool {
        let direct = immediate_up_b(&sequence, context.sequence_input_delay);
        if !Self::can_begin(context, enemy)
            || !direct && crate::assistance::ledge_trap::sequence_interrupted(context.status)
        {
            return false;
        }
        self.cancel();
        if direct {
            // Ground is required for admission, but the move can leave the ground.
            sequence.ground_only = false;
            self.up_b.arm(context, true);
        }
        self.plan = Some(automatic_plan(sequence, enemy));
        self.target = Some(enemy.id);
        true
    }

    pub(super) fn projected_elapsed(&self, context: GameplayContext, enemy: Option<Opponent>) -> Option<f32> {
        self.plan.as_ref()?.projected_elapsed(context, enemy)
    }

    pub fn sample(
        &mut self,
        allowed: bool,
        settings: AssistSettings,
        context: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        if self.grab_delivery_pending() {
            if !can_wait_for_grab(context, context.status) || self.grab_delivery.exhausted() {
                self.cancel();
                return ControllerOutput::NONE;
            }
            // The grab has left the tape but still awaits native confirmation.
            if self.plan.is_none() {
                return ControllerOutput::NONE;
            }
        }
        let locked = Self::locked_target(self.target, context, enemy, automatic_follow_target_available);
        // Literal follow-through does not depend on target visibility. The
        // timeline still enforces target-dependent steps and special receipts.
        if !allowed || !context.position.iter().all(|v| v.is_finite()) {
            self.suspend();
            return ControllerOutput::NONE;
        }
        let Some(plan) = self.plan.as_mut() else { return ControllerOutput::NONE };
        let output = match sample_automatic_plan(plan, &mut self.up_b, settings, context, locked) {
            PlaybackStep::Output(output) => output,
            PlaybackStep::Waiting => return ControllerOutput::NONE,
            PlaybackStep::Cancelled | PlaybackStep::MissingTarget => {
                self.cancel();
                return ControllerOutput::NONE;
            }
        };
        if self.grab_delivery.started()
            && output.requested & crate::shared::native_input::SEQUENCE_GRAB_BUTTONS == 0
        {
            self.suspend();
            return ControllerOutput::NONE;
        }
        if plan.finished() {
            self.cancel();
        }
        output
    }
}
