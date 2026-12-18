//! Input-only counter policy for explicitly configured fighters.
use crate::fighters::fighter_tuning as tuning;
use crate::fighters::fighter_tuning::Tuning;
use crate::policies::ledge_trap::SEQUENCE_BUTTONS;
use crate::shared::native_input::MAPPER_B;
use crate::shared::observations::gameplay::ControllerOutput;
use crate::shared::timing::AnimationClock;
use crate::shared::timing::AnimationSample;

/// Reports the currently verified down-special counter adapter: Lucina only.
///
/// This is narrower than universal held shield/air-dodge defense. Adding a
/// fighter requires verified native readiness/startup/confirmation behavior and
/// focused regression cases, not merely adding its name to this predicate.
pub fn supports(kind: i32) -> bool {
    crate::shared::controller::fighter_capabilities::supports(
        kind,
        crate::shared::controller::fighter_capabilities::Capability::MeleeCounter,
    )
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
        Some(Self {
            startup: values.get(tuning::COUNTER_STARTUP),
            input_delay: 0.0,
            margin: values.get(tuning::COUNTER_MARGIN),
            half_width: values.get(tuning::COUNTER_HALF_WIDTH),
            height: values.get(tuning::COUNTER_HEIGHT),
            half_depth: values.get(tuning::COUNTER_HALF_DEPTH),
        })
    }
    pub fn activation(self) -> f32 {
        self.startup + self.input_delay
    }
    pub fn horizon(self) -> f32 {
        self.activation() + self.margin
    }
    fn valid(self) -> bool {
        (1.0..=30.0).contains(&self.startup)
            && (0.0..=120.0).contains(&self.input_delay)
            && (0.0..=10.0).contains(&self.margin)
            && self.horizon() <= 40.0
            && [self.half_width, self.height, self.half_depth]
                .iter()
                .all(|n| n.is_finite() && *n > 0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    pub id: u32,
    pub motion: u64,
    pub status: i32,
    pub frame: f32,
    pub in_frames: f32,
}

mod prediction;
pub use prediction::{
    active_melee_contact, active_melee_threat, active_remaining, attacker_relevant,
    contact_horizon, forecast_horizon, incoming_contact, incoming_contact_with_air, melee_status, nearby_attacker,
    observed_active_window, observed_melee_horizon, predicted_attack, predicted_attack_with_air, prefer_incoming,
    projectile_threat,
};

/// Movement may submit an input before its transition term is enabled;
/// native input handling still decides whether the special starts.
pub fn can_request(status: i32, situation: i32, transition_enabled: bool) -> bool {
    ready(status, situation)
        && (transition_enabled
            || crate::fighters::native_states::moving_down_special_input(status, situation)
            || situation == crate::fighters::native_states::situation::AIR
                && matches!(
                    status,
                    crate::fighters::native_states::status::JUMP
                        | crate::fighters::native_states::status::JUMP_AERIAL
                        | crate::fighters::native_states::status::FALL
                        | crate::fighters::native_states::status::FALL_AERIAL
                ))
}

/// `recovery_input` is admitted by the native airborne damage countdown, not a
/// permission to request specials from arbitrary interrupted states.
pub fn input_ready(status: i32, situation: i32, recovery_input: bool) -> bool {
    ready(status, situation)
        || recovery_input
            && crate::fighters::native_states::airborne_damage_input(status, situation, Some(0.0))
}

/// Avoid a left/right reversal when the projected target is nearly centered.
pub fn aim_offset(distance: f32, relative_speed: f32, delay: f32) -> Option<f32> {
    if !(0.0..=120.0).contains(&delay) { return None; }
    let x = distance + relative_speed * delay.min(4.);
    (x.is_finite() && x.abs() > 0.5).then_some(x)
}

pub fn aim_confirmed(
    kind: i32,
    status: i32,
    motion: u64,
    enabled: bool,
    direction: f32,
) -> ControllerOutput {
    if !enabled
        || !supports(kind)
        || status != crate::fighters::native_states::status::SPECIAL_LW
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
    matches!(
        situation,
        crate::fighters::native_states::situation::GROUND
            | crate::fighters::native_states::situation::AIR
    ) && !crate::fighters::native_states::sequence_interrupted(status)
        && !crate::shared::controller::action_owner::native_grab_active(status)
        && status != crate::fighters::native_states::status::SPECIAL_LW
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
    receipt_polls: u8,
    poll_limit: u8,
    last_poll: Option<i64>,
    attempts: u8,
    history: [Option<AttackHistory>; 16],
    attacker_poses: [Option<(u32, i32, u64, f32)>; 16],
    pose_cursor: usize,
    recovery_input: bool,
    confirmed_target: Option<u32>,
}
/// Owns held-counter proposals and activation receipts without resetting attack history on preemption.
#[derive(Default)]
pub struct Runtime {
    policy: Counter,
    output: ControllerOutput,
}

impl Runtime {
    pub const fn new() -> Self {
        Self {
            policy: Counter::new(),
            output: ControllerOutput::NONE,
        }
    }

    pub fn policy(&self) -> &Counter {
        &self.policy
    }
    pub fn policy_mut(&mut self) -> &mut Counter {
        &mut self.policy
    }
    pub fn output(&self) -> ControllerOutput {
        self.output
    }
    pub fn clear_output(&mut self) {
        self.output = ControllerOutput::NONE;
    }

    pub fn evaluate(&mut self, sample: impl FnOnce(&mut Counter) -> ControllerOutput) {
        self.output = sample(&mut self.policy);
    }

    pub fn cancel(&mut self) {
        self.policy.cancel();
        self.clear_output();
    }
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Hitstop or a centered target may leave a confirmed counter with no aim input.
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
            receipt_polls: 0,
            poll_limit: 24,
            last_poll: None,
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
    pub fn cancel(&mut self) {
        self.target = None;
        self.receipt = false;
        self.release_pending = false;
        self.receipt_polls = 0;
        self.last_poll = None;
        self.recovery_input = false;
        self.confirmed_target = None;
    }
    pub fn confirmed_target(&self) -> Option<u32> {
        self.confirmed_target
    }
    pub fn aim_target(&self) -> Option<u32> {
        self.confirmed_target
            .or_else(|| self.target.map(|(id, _)| id))
    }
    /// Raw controller polls are a bounded delivery watchdog, not simulation time.
    pub fn poll_receipt(&mut self, tick: i64) {
        if self.active() && self.last_poll != Some(tick) {
            self.last_poll = Some(tick);
            self.receipt_polls = self.receipt_polls.saturating_add(1);
            if self.receipt_polls >= self.poll_limit {
                if self.receipt {
                    self.receipt = false;
                    self.release_pending = true;
                    self.receipt_polls = 0;
                } else {
                    // A stuck mapped Special must not reserve the controller
                    // forever or immediately retry the same attack without a release.
                    if self.release_pending && self.last == self.target {
                        self.attempts = u8::MAX;
                    }
                    self.cancel();
                }
            }
        }
    }
    pub fn mapped_release(&mut self) {
        if self.release_pending {
            self.cancel();
        }
    }
    fn release_output() -> ControllerOutput {
        ControllerOutput {
            owned: SEQUENCE_BUTTONS,
            stick: Some([0.0; 2]),
            ..Default::default()
        }
    }
    /// A completed special relinquishes ownership before the next mapper poll.
    pub fn finished(&mut self, status: i32, frame: f32) -> bool {
        if (self.receipt || self.release_pending)
            && status == crate::fighters::native_states::status::SPECIAL_LW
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
        let index = self
            .attacker_poses
            .iter()
            .position(|old| old.is_some_and(|(old_id, _, _, _)| old_id == id));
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
        let index = index
            .or_else(|| self.attacker_poses.iter().position(Option::is_none))
            .unwrap_or_else(|| {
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
            if let Some(slot) = self
                .history
                .iter_mut()
                .find(|entry| entry.is_some_and(|old| old.id == self.last_object))
            {
                *slot = Some(previous);
            } else if self.last_motion != 0 {
                if let Some(slot) = self.history.iter_mut().find(|entry| entry.is_none()) {
                    *slot = Some(previous);
                }
            }
            let old = self
                .history
                .iter()
                .flatten()
                .find(|old| old.id == threat.id);
            self.attempts = old.map_or_else(
                || {
                    if self.history.iter().all(Option::is_some) {
                        2
                    } else {
                        0
                    }
                },
                |old| {
                    if old.motion == threat.motion
                        && old.status == threat.status
                        && threat.frame >= old.frame
                    {
                        old.attempts
                    } else {
                        0
                    }
                },
            );
            self.last = (self.attempts > 0).then_some((threat.id, threat.motion));
        } else if self.last_motion != threat.motion
            || self.last_status != threat.status
            || threat.frame < self.last_frame
        {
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
                self.receipt_polls = 0;
                self.attempts = self.attempts.saturating_add(1).min(u8::MAX - 1);
            }
        }
    }
    pub fn sample(
        &mut self,
        allowed: bool,
        config: Option<Config>,
        c: Context,
        threat: Option<Threat>,
    ) -> ControllerOutput {
        let Some(config) = config.filter(|config| allowed && supports(c.kind) && config.valid())
        else {
            self.cancel();
            return ControllerOutput::default();
        };
        if self.finished(c.animation.status, c.animation.frame) {
            return ControllerOutput::default();
        }
        if self.confirmed_target.is_some()
            && c.animation.status == crate::fighters::native_states::status::SPECIAL_LW
        {
            return ControllerOutput::NONE;
        }
        self.confirmed_target = None;
        let recovery_input = c.recovery_input
            && crate::fighters::native_states::airborne_damage_input(
                c.animation.status,
                c.situation,
                Some(0.0),
            );
        if !input_ready(c.animation.status, c.situation, recovery_input)
            || !recovery_input
                && crate::fighters::native_states::fighter_sequence_interrupted(
                    c.kind,
                    c.animation.status,
                )
        {
            self.cancel();
            return ControllerOutput::default();
        }
        if c.stopped {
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
        let mut animation = c.animation;
        // Another source's progress is not elapsed time for a delivered pulse.
        if let Some(threat) =
            threat.filter(|t| !self.receipt || self.target == Some((t.id, t.motion)))
        {
            self.threat_progress = if threat.frame > 0.0 {
                threat.frame
            } else {
                threat.in_frames
            };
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
            if c.animation.status == crate::fighters::native_states::status::SPECIAL_LW {
                return ControllerOutput::default();
            }
            if self.receipt_polls >= 2
                && now.saturating_sub(self.began) >= config.input_delay.ceil() as i64 + 2
            {
                // The mapped pulse did not start the special. Release B before
                // another attempt against the still-observable attack.
                self.receipt = false;
                self.release_pending = true;
                self.receipt_polls = 0;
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
        self.recovery_input = recovery_input;
        if self.target.is_none() {
            if !input_ready(c.animation.status, c.situation, recovery_input)
                || !c.can_special
                || (self.last == Some(key) && self.attempts == u8::MAX)
                || threat.in_frames > config.horizon()
            {
                return ControllerOutput::default();
            }
            self.target = Some(key);
            self.began = now;
            self.poll_limit = 24 + config.input_delay.ceil() as u8;
        }
        if now.saturating_sub(self.began) > 12
            || !input_ready(c.animation.status, c.situation, recovery_input)
            || !c.can_special
        {
            self.cancel();
            return ControllerOutput::default();
        }
        ControllerOutput {
            requested: MAPPER_B,
            owned: SEQUENCE_BUTTONS,
            stick: Some([0.0, -1.0]),
            ..Default::default()
        }
    }
}
impl Default for Counter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/fighter_auto_counter.rs"]
mod tests;
