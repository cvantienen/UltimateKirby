//! Shared defensive eligibility, geometry helpers and event-triggered responses. No native calls or scans.
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::observations::gameplay::GameplayContext;
use crate::shared::observations::gameplay::Opponent;
use crate::policies::ledge_trap::InputTimeline;
use crate::policies::move_input::finite_positions;
use crate::policies::move_input::UpBFlow;
use crate::policies::move_input::UpBVerdict;
use crate::policies::reaction_rules::automatic_plan;
use crate::policies::reaction_rules::Resolved;
use crate::policies::reaction_rules::Trigger;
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
            && crate::fighters::native_states::airborne_damage_input(status, situation, Some(0.0))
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
    mut body: crate::fighters::auto_counter::Config,
    scale: f32,
) -> Option<crate::fighters::auto_counter::Config> {
    if !(0.01..=10.0).contains(&scale) {
        return None;
    }
    body.half_width *= scale;
    body.height *= scale;
    body.half_depth *= scale;
    [body.half_width, body.height, body.half_depth]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
        .then_some(body)
}

#[cfg(test)]
#[path = "../../../tests/unit/policy_defense_response.rs"]
mod defense_helper_tests;

/// Runtime Smash data carried by `Response`.
#[derive(Default)]
pub struct Response {
    /// Runtime plan value used by Response..
    plan: Option<InputTimeline>,
    /// selected opponent/projectile target.
    target: Option<u32>,
    /// Runtime up b value used by Response..
    up_b: UpBFlow,
    /// Runtime configured value used by Response..
    configured: bool,
    /// Runtime grab sent value used by Response..
    grab_sent: bool,
    /// Runtime grab settling value used by Response..
    grab_settling: bool,
    /// Runtime grab delivery value used by Response..
    grab_delivery: crate::policies::move_input::DeliveryBudget,
}
impl Response {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            plan: None,
            target: None,
            up_b: UpBFlow::new(),
            configured: false,
            grab_sent: false,
            grab_settling: false,
            grab_delivery: crate::policies::move_input::DeliveryBudget::new(),
        }
    }
    /// Returns the selected target observation.
    pub fn target(&self) -> Option<u32> {
        self.target
    }
    /// Determines whether ground.
    pub fn needs_ground(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::needs_ground)
    }
    /// Determines whether the `attack_hold` condition holds.
    pub fn attack_hold(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::attack_hold)
    }
    /// Returns an optional `right_stick` value.
    pub fn right_stick(&self) -> Option<[f32; 2]> {
        self.plan.as_ref().map(InputTimeline::right_stick)
    }
    /// Determines whether the `walking` condition holds.
    pub fn walking(&self) -> bool {
        self.plan.as_ref().is_some_and(InputTimeline::walking)
    }
    /// Determines whether the `automatic_up_b` condition holds.
    pub fn automatic_up_b(&self) -> bool {
        self.up_b.armed() && self.plan.is_some()
    }
    /// Determines whether the `up_b_delivery_started` condition holds.
    pub fn up_b_delivery_started(&self) -> bool {
        self.automatic_up_b() && self.up_b.started()
    }
    /// Updates the `attempted_up_special` state using the supplied inputs.
    pub fn attempted_up_special(&mut self, tick: i64, target: u32) {
        if self.automatic_up_b() && self.target == Some(target) {
            self.up_b.attempted(tick);
        }
    }
    /// Updates the `mapped_up_special` state using the supplied inputs.
    pub fn mapped_up_special(&mut self, tick: i64, target: u32) {
        if self.automatic_up_b() && self.target == Some(target) {
            self.up_b.mapped(tick);
        }
    }
    /// Determines whether the `configured_committed` condition holds.
    pub fn configured_committed(&self) -> bool {
        self.configured && self.target.is_some()
    }
    /// Determines whether the `grab_delivery_pending` condition holds.
    pub fn grab_delivery_pending(&self) -> bool {
        self.grab_sent && self.target.is_some()
    }
    /// Updates the `mapped_grab` state using the supplied inputs.
    pub fn mapped_grab(&mut self, tick: i64, target: u32) {
        if self.configured && self.target == Some(target) {
            self.grab_sent = true;
            self.grab_delivery.mapped(tick);
        }
    }
    /// Determines whether the `up_b_receipt_pending` condition holds.
    pub fn up_b_receipt_pending(&self) -> bool {
        self.automatic_up_b() && self.up_b.receipt_pending()
    }
    /// Determines whether the `awaiting_up_b` condition holds.
    pub fn awaiting_up_b(&self) -> bool {
        self.automatic_up_b() && self.up_b.awaiting()
    }
    /// Updates the `delivery_tick` state using the supplied inputs.
    pub fn delivery_tick(&mut self, tick: i64) {
        if self.grab_sent {
            self.grab_delivery.mapped(tick);
        }
        if self.automatic_up_b() {
            self.up_b.tick(tick);
        }
    }
    /// Stop playback without forgetting a controller Grab still in flight.
    pub fn suspend(&mut self) {
        if self.grab_sent {
            self.plan = None;
            self.grab_settling = true;
            self.up_b.disarm();
        } else {
            self.cancel();
        }
    }
    /// Cancels the pending operation and clears its state.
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
    /// Starts the up b.
    pub fn start_up_b(
        &mut self,
        mut sequence: Sequence,
        c: GameplayContext,
        enemy: Opponent,
    ) -> bool {
        if !Self::can_begin(c, enemy)
            || sequence.start_delay != 0
            || !crate::policies::reaction_rules::starts_direct_up_b(&sequence)
        {
            return false;
        }
        self.cancel();
        sequence.while_held = false;
        sequence.ground_only = false;
        self.plan = Some(automatic_plan(sequence, enemy));
        self.target = Some(enemy.id);
        self.up_b.arm(c, true);
        self.configured = true;
        true
    }
    /// Commit an explicitly configured automatic response. Native Up-B keeps
    /// its confirmation/air/manual safeguards; other recipes use the same tape.
    pub fn start_sequence(
        &mut self,
        mut sequence: Sequence,
        c: GameplayContext,
        enemy: Opponent,
    ) -> bool {
        if crate::policies::reaction_rules::starts_direct_up_b(&sequence) && sequence.start_delay == 0 {
            return self.start_up_b(sequence, c, enemy);
        }
        if !Self::can_begin(c, enemy) || crate::policies::ledge_trap::sequence_interrupted(c.status) {
            return false;
        }
        self.cancel();
        sequence.while_held = false;
        self.plan = Some(automatic_plan(sequence, enemy));
        self.target = Some(enemy.id);
        self.configured = true;
        true
    }
    /// Determines whether the `start` condition holds.
    pub fn start(
        &mut self,
        rules: &Resolved,
        trigger: Trigger,
        c: GameplayContext,
        enemy: Opponent,
    ) -> bool {
        let Some(sequence) = select(rules, trigger, c, enemy) else {
            return false;
        };
        self.cancel();
        let mut plan = InputTimeline::new(sequence, enemy);
        plan.guard_automatic_ground_actions();
        self.plan = Some(plan);
        self.target = Some(enemy.id);
        true
    }
    /// The locked target stays usable: same actor, measurable and either an
    /// ordinary target or, for an existing tape, a ledge-invulnerable one.
    fn follows(&self, e: Opponent, c: GameplayContext) -> bool {
        Some(e.id) == self.target
            && finite_positions(e.position, c.position)
            && (crate::policies::reaction_rules::automatic_target_available(e.status)
                || self.plan.is_some()
                    && crate::policies::reaction_rules::automatic_follow_target_available(e.status))
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        allowed: bool,
        settings: AssistSettings,
        mut c: GameplayContext,
        enemy: Option<Opponent>,
    ) -> ControllerOutput {
        if self.grab_sent {
            if !c.gameplay
                || c.situation != crate::fighters::native_states::situation::GROUND
                || crate::shared::controller::action_owner::native_grab_active(c.status)
                || crate::policies::ledge_trap::sequence_interrupted(c.status)
                || self.grab_delivery.exhausted()
            {
                self.cancel();
                return ControllerOutput::default();
            }
            if self.grab_settling {
                return ControllerOutput::default();
            }
        }
        if !allowed {
            self.suspend();
            return ControllerOutput::default();
        }
        if self.configured && enemy.is_none_or(|e| !self.follows(e, c)) {
            self.suspend();
            return ControllerOutput::default();
        }
        if self.automatic_up_b() {
            match self.up_b.advance(c, settings.fighter_kind) {
                UpBVerdict::Cancel => {
                    self.cancel();
                    return ControllerOutput::default();
                }
                UpBVerdict::Wait => return ControllerOutput::default(),
                UpBVerdict::Confirm => {
                    if let (Some(plan), Some(enemy)) = (
                        self.plan.as_mut(),
                        enemy.filter(|e| Some(e.id) == self.target),
                    ) {
                        plan.confirm_initial_up_b(c, enemy);
                    }
                }
                UpBVerdict::Continue => {}
            }
        }
        let Some(plan) = self.plan.as_mut() else {
            return ControllerOutput::default();
        };
        let enemy = enemy.filter(|e| Some(e.id) == self.target);
        if !plan.inputs_only() && enemy.is_none() {
            self.cancel();
            return ControllerOutput::default();
        }
        c.held = true;
        let output = plan.sample(settings, c, enemy, None, 0.0);
        let output = if self.up_b.armed() || self.configured {
            crate::policies::out_of_shield::direct_shield_input(c.status, output, plan.right_stick())
        } else {
            output
        };
        match self.up_b.after_sample(false, output.requested) {
            UpBVerdict::Wait => return ControllerOutput::default(),
            UpBVerdict::Cancel => {
                self.cancel();
                return ControllerOutput::default();
            }
            UpBVerdict::Continue | UpBVerdict::Confirm => {}
        }
        if self.grab_sent && output.requested & crate::shared::native_input::MAPPER_R == 0 {
            self.plan = None;
            self.grab_settling = true;
            return ControllerOutput::default();
        }
        if plan.finished() {
            self.cancel();
        }
        output
    }
}

/// Shared event/range selection; recipes are copied only when an event matches.
pub fn select(
    rules: &Resolved,
    trigger: Trigger,
    c: GameplayContext,
    enemy: Opponent,
) -> Option<Sequence> {
    if !trigger.defensive() || c.stopped || !c.gameplay
        // Retained text token is inert for compatibility with older files.
        || trigger == Trigger::LedgeRegrab
        || !finite_positions(c.position, enemy.position)
        || !c.facing.is_finite() || c.facing.abs() < 0.5
    {
        return None;
    }
    rules.rules.iter().flatten().find_map(|candidate| {
        let r = candidate.sequence.reaction;
        if !r.trigger.event_matches(trigger)
            || r.trigger.needs_vulnerable() && !enemy.vulnerable
            || r.rejects(c, enemy.position).is_some()
        {
            return None;
        }
        let mut sequence = candidate.sequence;
        sequence.while_held = false;
        Some(sequence)
    })
}
