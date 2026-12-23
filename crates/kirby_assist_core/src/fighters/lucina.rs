//! Lucina-specific down-special admission, counter execution and confirmed aiming.
use crate::fighters::native_states::{self, situation, status};
use crate::config::fighter::{self as tuning, Tuning};
use crate::policies::counter::Threat;
use crate::policies::ledge_trap::SEQUENCE_BUTTONS;
use crate::policies::move_input::DeliveryBudget;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::timing::{AnimationClock, AnimationSample};

/// Reports the currently verified down-special counter adapter: Lucina only.
///
/// This is narrower than universal held shield/air-dodge defense. Adding a
/// fighter requires verified native readiness/startup/confirmation behavior and
/// focused regression cases, not merely adding its name to this predicate.
pub fn supports(kind: i32) -> bool {
    crate::fighters::capabilities::supports(
        kind,
        crate::fighters::capabilities::Capability::MeleeCounter,
    )
}

/// Movement may submit an input before its transition term is enabled;
/// native input handling still decides whether the special starts.
pub fn can_request(status: i32, situation: i32, transition_enabled: bool) -> bool {
    ready(status, situation)
        && (transition_enabled
            || native_states::moving_down_special_input(status, situation)
            || situation == situation::AIR && native_states::jump_or_fall(status))
}

/// `recovery_input` is admitted by the native airborne damage countdown, not a
/// permission to request specials from arbitrary interrupted states.
pub fn input_ready(status: i32, situation: i32, recovery_input: bool) -> bool {
    ready(status, situation) || recovery_input && native_states::airborne_damage(status, situation)
}

pub fn aim_confirmed(kind: i32, status: i32, motion: u64, enabled: bool, direction: f32) -> ControllerOutput {
    if !enabled
        || !supports(kind)
        || status != status::SPECIAL_LW
        || !["special_lw", "special_air_lw"]
            .into_iter()
            .any(|name| motion == crate::shared::timing::motion_hash(name))
        || !direction.is_finite()
        || direction.abs() < 0.001
    {
        return ControllerOutput::NONE;
    }
    ControllerOutput {
        owned: crate::shared::native_input::MAPPER_LEFT_STICK_HORIZONTAL,
        stick: Some([direction.signum(), 0.]),
        ..ControllerOutput::NONE
    }
}

pub fn ready(status: i32, situation: i32) -> bool {
    matches!(situation, situation::GROUND | situation::AIR)
        && !native_states::sequence_interrupted(status)
        && !crate::shared::controller::action_owner::native_grab_active(status)
        && status != status::SPECIAL_LW
}

#[derive(Clone, Copy)]
pub struct Config {
    pub startup: f32,
    pub input_delay: f32,
    pub margin: f32,
    pub half_width: f32,
    pub height: f32,
    pub half_depth: f32,
}
impl Config {
    pub fn for_fighter(kind: i32, values: Tuning) -> Option<Self> {
        if !supports(kind) {
            return None;
        }
        let body = values.defense_envelope(kind);
        Some(Self {
            startup: values.get(tuning::COUNTER_STARTUP),
            input_delay: 0.0,
            margin: values.get(tuning::COUNTER_MARGIN),
            half_width: body.half_width,
            height: body.height,
            half_depth: body.half_depth,
        })
    }
    pub fn activation(self) -> f32 {
        self.startup + self.input_delay
    }
    pub fn horizon(self) -> f32 {
        self.activation() + self.margin
    }
    pub(crate) fn valid(self) -> bool {
        (1.0..=30.0).contains(&self.startup)
            && (0.0..=120.0).contains(&self.input_delay)
            && (0.0..=10.0).contains(&self.margin)
            && self.horizon() <= 40.0
            && [self.half_width, self.height, self.half_depth].iter().all(|n| n.is_finite() && *n > 0.0)
    }
}

#[derive(Clone, Copy)]
pub struct Context {
    pub kind: i32,
    pub situation: i32,
    /// Verified native airborne damage countdown eligibility, independent of stop.
    pub recovery_input: bool,
    /// Permission for a fresh press; false during native stop.
    pub can_special: bool,
    pub stopped: bool,
    pub animation: AnimationSample,
}

#[derive(Clone, Copy)]
struct AttackHistory {
    id: u32,
    motion: u64,
    status: i32,
    frame: f32,
    attempts: u8,
}

impl AttackHistory {
    fn attempts_for(self, threat: Threat) -> u8 {
        if crate::shared::timing::same_motion_event(
            (self.id, self.status, self.motion, self.frame),
            (threat.id, threat.status, threat.motion, threat.frame),
        ) {
            self.attempts
        } else {
            0
        }
    }
}

/// Retry with a clean release while contact remains projected and native
/// down-special readiness permits it; acknowledge native startup before retrying.
pub struct Counter {
    clock: AnimationClock,
    target: Option<(u32, u64)>,
    began: i64,
    observed_tick: i64,
    threat_progress: f32,
    last: Option<(u32, u64)>,
    /// Final mapped counter delivery waits for native startup or a short deadline.
    receipt: bool,
    release_pending: bool,
    last_frame: f32,
    last_status: i32,
    last_motion: u64,
    last_object: u32,
    receipt_budget: DeliveryBudget,
    poll_limit: u8,
    attempts: u8,
    history: [Option<AttackHistory>; 16],
    attacker_poses: [Option<(u32, i32, u64, f32)>; 16],
    pose_cursor: usize,
    recovery_input: bool,
    confirmed_target: Option<u32>,
}
/// Owns held-counter proposals and activation receipts without resetting attack history on preemption.
pub type Runtime = super::FighterRuntime<Counter>;

impl Runtime {
    pub const fn new() -> Self {
        Self::with_policy(Counter::new())
    }

    pub fn reserves_input(&self) -> bool {
        self.policy.active() || self.output.owned != 0
    }

    pub fn sample_counter(
        &mut self,
        allowed: bool,
        observation: Option<(Config, Context, Option<Threat>)>,
        attacker_poses: &[Option<(u32, i32, u64, f32)>],
        aim_direction: Option<f32>,
    ) {
        for &pose in attacker_poses.iter().flatten() {
            self.policy.observe_attacker_pose(pose);
        }
        let Some((config, context, threat)) = observation else {
            self.cancel();
            return;
        };
        self.output = self.policy.sample(allowed, Some(config), context, threat);
        if let Some(direction) = aim_direction {
            let aim = aim_confirmed(
                context.kind, context.animation.status, context.animation.kind,
                allowed && self.policy.confirmed_target().is_some(), direction,
            );
            if aim.owned != 0 {
                self.output = aim;
            }
        }
    }

    pub fn policy_mut(&mut self) -> &mut Counter {
        &mut self.policy
    }

    pub fn cancel(&mut self) {
        self.policy.cancel();
        self.clear_output();
    }

    /// Preserve confirmed aiming during idle or spacing polls, but discard
    /// unconfirmed counter input that did not win ownership.
    pub fn idle_poll(&mut self, held: bool) {
        if held && self.policy.confirmed_target().is_some() {
            self.clear_output();
        } else {
            self.cancel();
        }
    }

    /// Returns whether the counter reservation can be released after this mapped poll.
    pub fn acknowledge(
        &mut self,
        tick: i64,
        requested: bool,
        special: bool,
        down: bool,
        owns_poll: bool,
    ) -> bool {
        if owns_poll && requested && special && down {
            self.policy.mapped();
            self.clear_output();
        }
        if !owns_poll {
            return false;
        }
        if !special {
            self.policy.mapped_release();
        }
        self.policy.poll_receipt(tick);
        let finished = !self.policy.active()
            && !(self.policy.confirmed_target().is_some() && self.output.owned != 0);
        if finished {
            self.clear_output();
        }
        finished
    }
}

impl Counter {
    pub const fn new() -> Self {
        Self {
            clock: AnimationClock::new(),
            target: None,
            began: 0,
            observed_tick: 0,
            threat_progress: 0.0,
            last: None,
            receipt: false,
            release_pending: false,
            last_frame: 0.0,
            last_status: -1,
            last_motion: 0,
            last_object: 0,
            receipt_budget: DeliveryBudget::new(),
            poll_limit: 24,
            attempts: 0,
            history: [None; 16],
            attacker_poses: [None; 16],
            pose_cursor: 0,
            recovery_input: false,
            confirmed_target: None,
        }
    }
    pub fn active(&self) -> bool {
        self.target.is_some()
    }
    pub fn awaiting_receipt(&self) -> bool {
        self.receipt
    }
    /// Losing input ownership cannot grant a second attempt in the same recovery window.
    pub fn cancel(&mut self) {
        self.target = None;
        self.receipt = false;
        self.release_pending = false;
        self.receipt_budget = DeliveryBudget::new();
        self.confirmed_target = None;
    }
    pub fn end_recovery(&mut self) {
        self.recovery_input = false;
    }
    pub fn confirmed_target(&self) -> Option<u32> {
        self.confirmed_target
    }
    pub fn aim_target(&self) -> Option<u32> {
        self.confirmed_target.or_else(|| self.target.map(|(id, _)| id))
    }
    /// Raw controller polls are a bounded delivery watchdog, not simulation time.
    pub fn poll_receipt(&mut self, tick: i64) {
        if !self.active()
            || !self.receipt_budget.record_poll(tick)
            || !self.receipt_budget.reached(self.poll_limit)
        {
            return;
        }
        if self.receipt {
            self.request_release();
        } else {
            // A stuck Special must not reserve the controller or retry the same attack.
            if self.release_pending && self.last == self.target {
                self.attempts = u8::MAX;
            }
            self.cancel();
        }
    }

    fn request_release(&mut self) {
        self.receipt = false;
        self.release_pending = true;
        self.receipt_budget.restart_phase();
    }

    pub fn mapped_release(&mut self) {
        if self.release_pending {
            self.cancel();
        }
    }
    fn release_output() -> ControllerOutput {
        ControllerOutput { owned: SEQUENCE_BUTTONS, stick: Some([0.0; 2]), ..Default::default() }
    }
    /// A completed special relinquishes ownership before the next mapper poll.
    pub fn finished(&mut self, status: i32, frame: f32) -> bool {
        if (self.receipt || self.release_pending)
            && status == status::SPECIAL_LW
            && frame.is_finite()
            && frame >= 0.0
        {
            // A confirmed counter consumes this attack; failed deliveries do not.
            self.attempts = u8::MAX;
            let target = self.target.map(|(id, _)| id);
            self.cancel();
            self.confirmed_target = target;
            return true;
        }
        false
    }
    /// Observe even non-threatening poses so repeated identical attacks rearm.
    /// Missing geometry must not itself erase the budget for a lingering attack.
    pub fn observe_attacker_pose(&mut self, pose: (u32, i32, u64, f32)) {
        let (id, status, motion, frame) = pose;
        if motion == 0 || !frame.is_finite() || frame < 0. {
            return;
        }
        let index =
            self.attacker_poses.iter().position(|old| old.is_some_and(|(old_id, _, _, _)| old_id == id));
        if let Some(old) = index.and_then(|i| self.attacker_poses[i]) {
            if !crate::shared::timing::same_motion_event(old, pose) {
                if self.last_object == id {
                    self.last = None;
                    self.attempts = 0;
                    self.last_status = status;
                    self.last_motion = motion;
                    self.last_frame = frame;
                }
                for entry in &mut self.history {
                    if entry.is_some_and(|old| old.id == id) {
                        *entry = None;
                    }
                }
            }
        }
        let index =
            index.or_else(|| self.attacker_poses.iter().position(Option::is_none)).unwrap_or_else(|| {
                let index = self.pose_cursor;
                self.pose_cursor = (index + 1) % self.attacker_poses.len();
                index
            });
        self.attacker_poses[index] = Some(pose);
    }

    /// Reset the attack key when the observed attacker starts a new animation.
    pub fn observe_attacker(&mut self, threat: Threat) {
        self.observe_attacker_pose((threat.id, threat.status, threat.motion, threat.frame));
        if self.last_object != threat.id {
            let previous = AttackHistory {
                id: self.last_object,
                motion: self.last_motion,
                status: self.last_status,
                frame: self.last_frame,
                attempts: self.attempts,
            };
            if let Some(slot) =
                self.history.iter_mut().find(|entry| entry.is_some_and(|old| old.id == self.last_object))
            {
                *slot = Some(previous);
            } else if self.last_motion != 0 {
                if let Some(slot) = self.history.iter_mut().find(|entry| entry.is_none()) {
                    *slot = Some(previous);
                }
            }
            let old = self.history.iter().flatten().find(|old| old.id == threat.id);
            self.attempts = old.map_or_else(
                || {
                    if self.history.iter().all(Option::is_some) {
                        2
                    } else {
                        0
                    }
                },
                |old| old.attempts_for(threat),
            );
            self.last = (self.attempts > 0).then_some((threat.id, threat.motion));
        } else if !crate::shared::timing::same_motion_event(
            (self.last_object, self.last_status, self.last_motion, self.last_frame),
            (threat.id, threat.status, threat.motion, threat.frame),
        ) {
            self.last = None;
            self.attempts = 0;
        }
        self.last_object = threat.id;
        self.last_motion = threat.motion;
        self.last_status = threat.status;
        self.last_frame = threat.frame;
    }
    pub fn mapped(&mut self) {
        if !self.receipt && !self.release_pending {
            if let Some(target) = self.target {
                self.last = Some(target);
                self.receipt = true;
                self.began = self.observed_tick;
                self.receipt_budget.restart_phase();
                self.attempts = self.attempts.saturating_add(1).min(u8::MAX - 1);
            }
        }
    }
    pub fn sample(
        &mut self,
        allowed: bool,
        config: Option<Config>,
        context: Context,
        threat: Option<Threat>,
    ) -> ControllerOutput {
        let Some(config) = config.filter(|config| allowed && supports(context.kind) && config.valid()) else {
            self.cancel();
            return ControllerOutput::default();
        };
        if self.finished(context.animation.status, context.animation.frame) {
            return ControllerOutput::default();
        }
        if self.confirmed_target.is_some() && context.animation.status == status::SPECIAL_LW {
            return ControllerOutput::NONE;
        }
        self.confirmed_target = None;
        let recovery_input = context.recovery_input
            && native_states::airborne_damage(context.animation.status, context.situation);
        if !input_ready(context.animation.status, context.situation, recovery_input)
            || !recovery_input && native_states::fighter_sequence_interrupted(context.kind, context.animation.status)
        {
            self.cancel();
            return ControllerOutput::default();
        }
        if context.stopped {
            // Stop pauses a mapped receipt or its clean release, not ownership
            // of an undelivered proposal.
            if !self.receipt && !self.release_pending {
                self.cancel();
            }
            return ControllerOutput::NONE;
        }
        if recovery_input && !self.recovery_input && !self.receipt && !self.release_pending {
            self.cancel();
            // Getting hit starts a fresh recovery opportunity, even when the
            // attacker is still in the motion consumed by our previous counter.
            self.last = None;
            self.attempts = 0;
            self.history.fill(None);
        }
        self.recovery_input = recovery_input;
        let threat = threat.filter(|t| {
            t.in_frames.is_finite()
                && (0.0..=config.horizon()).contains(&t.in_frames)
                && t.frame.is_finite()
                && t.frame >= 0.0
                && t.motion != 0
        });
        let mut animation = context.animation;
        // Another source's progress is not elapsed time for a delivered pulse.
        if let Some(threat) = threat.filter(|t| !self.receipt || self.target == Some((t.id, t.motion))) {
            self.threat_progress = if threat.frame > 0.0 { threat.frame } else { threat.in_frames };
        }
        animation.auxiliary = self.threat_progress;
        let Some(now) = self.clock.observe(animation, false) else {
            self.cancel();
            return ControllerOutput::default();
        };
        self.observed_tick = now;
        if self.release_pending {
            return Self::release_output();
        }
        if self.receipt {
            if context.animation.status == status::SPECIAL_LW {
                return ControllerOutput::default();
            }
            if self.receipt_budget.reached(2)
                && now.saturating_sub(self.began) >= config.input_delay.ceil() as i64 + 2
            {
                // The mapped pulse did not start the special. Release B before
                // another attempt against the still-observable attack.
                self.request_release();
                return Self::release_output();
            } else {
                if now.saturating_sub(self.began) > 12 + config.input_delay.ceil() as i64 {
                    self.cancel();
                }
                return ControllerOutput::default();
            }
        }
        let Some(threat) = threat else {
            self.cancel();
            return ControllerOutput::default();
        };
        self.observe_attacker(threat);
        let key = (threat.id, threat.motion);
        if self.target.is_some() && self.target != Some(key) {
            self.cancel();
        }
        if self.target.is_none() {
            if !context.can_special || (self.last == Some(key) && self.attempts == u8::MAX) {
                return ControllerOutput::default();
            }
            self.target = Some(key);
            self.began = now;
            self.poll_limit = 24 + config.input_delay.ceil() as u8;
        }
        if now.saturating_sub(self.began) > 12 || !context.can_special {
            self.cancel();
            return ControllerOutput::default();
        }
        super::down_special_output()
    }
}
impl Default for Counter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use crate::policies::counter::*;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/policy_counter.rs"));
}
