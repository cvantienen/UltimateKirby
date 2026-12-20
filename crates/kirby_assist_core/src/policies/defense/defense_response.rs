//! Shared defensive eligibility, geometry helpers and event-triggered responses. No native calls or scans.
use crate::shared::observations::gameplay::{ControllerOutput, GameplayContext, Opponent};
use crate::policies::ledge_trap::InputTimeline;
use crate::policies::move_input::{finite_positions, DeliveryBudget, UpBFlow};
use crate::policies::reaction_rules::{
    automatic_follow_target_available, automatic_plan, sample_automatic_plan, starts_direct_up_b, PlaybackStep,
};
use crate::sequence_config::Sequence;
use crate::config::settings::AssistSettings;

pub fn native_allowed(kind: i32, status: i32, situation: i32, captured: bool, allowed: bool) -> bool {
    allowed && !captured
        && matches!(situation, crate::fighters::native_states::situation::GROUND | crate::fighters::native_states::situation::AIR)
        && !crate::shared::controller::action_owner::native_grab_active(status)
        && !crate::fighters::native_states::fighter_sequence_interrupted(kind, status)
}

/// Only the verified countdown may relax ordinary damage interruption for a
/// fresh held defense; native captures and all other forced states stay excluded.
pub fn native_allowed_input(
    kind: i32,
    status: i32,
    situation: i32,
    captured: bool,
    allowed: bool,
    recovery_input: bool,
) -> bool {
    native_allowed(kind, status, situation, captured, allowed)
        || allowed
            && !captured
            && recovery_input
            && crate::fighters::native_states::airborne_damage(status, situation)
}

/// Shared bounded lookahead for the native scan and held policy.
pub fn defense_horizon(lead_frames: f32, input_delay: f32) -> Option<f32> {
    if !(0.0..=30.0).contains(&lead_frames) || !(0.0..=120.0).contains(&input_delay) {
        return None;
    }
    Some((lead_frames + input_delay).min(40.0))
}

/// Scale a root-relative body estimate without treating size changes as immunity.
pub fn scaled_body(
    mut body: crate::policies::counter::Config,
    scale: f32,
) -> Option<crate::policies::counter::Config> {
    [body.half_width, body.height, body.half_depth] =
        crate::shared::observations::projectile_geometry::scaled_body_dimensions(
            [body.half_width, body.height, body.half_depth], scale,
        )?;
    Some(body)
}

#[cfg(test)]
#[path = "../../../tests/unit/policy_defense_response.rs"]
mod defense_helper_tests;

#[derive(Default)]
pub struct Response {
    plan: Option<InputTimeline>,
    target: Option<u32>,
    up_b: UpBFlow,
    grab_delivery: DeliveryBudget,
}
impl Response {
    pub const fn new() -> Self {
        Self {
            plan: None,
            target: None,
            up_b: UpBFlow::new(),
            grab_delivery: DeliveryBudget::new(),
        }
    }
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    pub fn needs_ground(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::needs_ground)
    }
    pub fn attack_hold(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::attack_hold)
    }
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        self.plan.as_ref().map(InputTimeline::right_stick)
    }
    pub fn walking(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::walking)
    }
    pub fn automatic_up_b(&self) -> bool {
        self.up_b.armed() && self.plan.is_some()
    }
    pub fn up_b_delivery_started(&self) -> bool {
        self.automatic_up_b() && self.up_b.started()
    }
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        if self.automatic_up_b() && self.target == Some(target) {
            self.up_b.attempted(tick);
        }
    }
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        if self.automatic_up_b() && self.target == Some(target) {
            self.up_b.mapped(tick);
        }
    }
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
    pub fn up_b_receipt_pending(&self) -> bool {
        self.automatic_up_b() && self.up_b.receipt_pending()
    }
    pub fn awaiting_up_b(&self) -> bool {
        self.automatic_up_b() && self.up_b.awaiting()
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
    /// Common admission for an explicitly configured automatic response: native
    /// control now, an available target and no grab already in progress.
    fn can_begin(c: GameplayContext, enemy: Opponent) -> bool {
        c.gameplay
            && c.situation == crate::fighters::native_states::situation::GROUND
            && !c.stopped
            && c.can_act
            && (crate::policies::reaction_rules::automatic_start_status(c.status)
                || c.status == crate::fighters::native_states::ESCAPE)
            && crate::policies::reaction_rules::automatic_target_available(enemy.status)
            && !crate::shared::controller::action_owner::native_grab_active(c.status)
    }
    /// A direct special must be the first input and immediately available.
    pub fn start_up_b(&mut self, sequence: Sequence, c: GameplayContext, enemy: Opponent) -> bool {
        sequence.start_delay == 0 && starts_direct_up_b(&sequence)
            && self.begin(sequence, c, enemy, true)
    }

    pub fn start_sequence(&mut self, sequence: Sequence, c: GameplayContext, enemy: Opponent) -> bool {
        let direct = sequence.start_delay == 0 && starts_direct_up_b(&sequence);
        self.begin(sequence, c, enemy, direct)
    }

    fn begin(&mut self, mut sequence: Sequence, c: GameplayContext, enemy: Opponent, direct: bool) -> bool {
        if !Self::can_begin(c, enemy)
            || !direct && crate::policies::ledge_trap::sequence_interrupted(c.status)
        {
            return false;
        }
        self.cancel();
        if direct {
            // Ground is required for admission, but the move can leave the ground.
            sequence.ground_only = false;
            self.up_b.arm(c, true);
        }
        self.plan = Some(automatic_plan(sequence, enemy));
        self.target = Some(enemy.id);
        true
    }

    pub fn sample(
        &mut self,
        allowed: bool,
        settings: AssistSettings,
        c: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        if self.grab_delivery_pending() {
            if !c.gameplay
                || c.situation != crate::fighters::native_states::situation::GROUND
                || crate::shared::controller::action_owner::native_grab_active(c.status)
                || crate::policies::ledge_trap::sequence_interrupted(c.status)
                || self.grab_delivery.exhausted()
            {
                self.cancel();
                return ControllerOutput::default();
            }
            // The grab has left the tape but still awaits native confirmation.
            if self.plan.is_none() {
                return ControllerOutput::default();
            }
        }
        let locked = enemy.filter(|e| {
            Some(e.id) == self.target
                && finite_positions(e.position, c.position)
                && automatic_follow_target_available(e.status)
        });
        if !allowed || locked.is_none() {
            self.suspend();
            return ControllerOutput::NONE;
        }
        let Some(plan) = self.plan.as_mut() else { return ControllerOutput::NONE };
        let output = match sample_automatic_plan(plan, &mut self.up_b, settings, c, locked) {
            PlaybackStep::Output(output) => output,
            PlaybackStep::Waiting => return ControllerOutput::NONE,
            PlaybackStep::Cancelled | PlaybackStep::MissingTarget => {
                self.cancel();
                return ControllerOutput::NONE;
            }
        };
        if self.grab_delivery.started() && output.requested & crate::shared::native_input::SEQUENCE_GRAB_BUTTONS == 0 {
            self.suspend();
            return ControllerOutput::NONE;
        }
        if plan.finished() {
            self.cancel();
        }
        output
    }
}
