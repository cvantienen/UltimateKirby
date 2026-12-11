//! Kirby fast-fall fair hit 1 -> landing -> upward-angled forward smash.
//! A fresh hurtbox hit arms the follow-up. Shield/stale hit flags do not.
use super::{hold, press_a, valid_facing};
use crate::fighters::native_states::jump_or_fall;
use crate::fighters::native_states::status;
use crate::shared::native_input::MAPPER_A;
use crate::shared::observations::gameplay::ControllerOutput;
use std::ops::Range;
/// Native motion hash for Kirby's forward aerial.
const FAIR: u64 = crate::shared::timing::MOTION_ATTACK_AIR_F;
/// Upward stick angle used for the forward-smash follow-up.
const UP_ANGLE: f32 = 0.5;
/// Native-frame budget for starting the first-hit fair fast-fall.
const FAST_FALL_FRAMES: f32 = 16.0;
/// Maximum native age of an armed first-hit fair follow-up.
const MAX_LATCH_FRAMES: f32 = 180.0;
/// Fair frames before the second hit begins. The live observer can sample
/// a confirmed first hit slightly after its exact active frame, so keep the
/// first-hit boundary tolerant while still rejecting the later hit.
const FIRST_HIT_FRAMES: Range<f32> = 0.0..17.0;

/// Copied Kirby state used by the first-hit forward-air follow-up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FairContext {
    /// Kirby's native battle-object ID.
    pub object: u32,
    /// Whether the observed object is Kirby.
    pub kirby: bool,
    /// Kirby's current native status.
    pub status: i32,
    /// Kirby's current native motion hash.
    pub motion: u64,
    /// Kirby's current motion frame.
    pub frame: f32,
    /// Kirby's current motion playback rate.
    pub rate: f32,
    /// Whether Kirby is touching the ground.
    pub grounded: bool,
    /// Whether Kirby's native animation is stopped.
    pub stopped: bool,
    /// Kirby's left/right facing sign.
    pub facing: f32,
    /// AttackModule::is_infliction(HIT), not the persistent status flag.
    pub hit_now: bool,
}
/// State machine for Kirby's first-hit forward-air fast-fall into forward smash.
#[derive(Default)]
pub struct FairFollowup {
    /// Previous Kirby observation used to detect native progress.
    last: Option<FairContext>,
    /// Controller request retained across duplicate mapper polls.
    output: ControllerOutput,
    /// Whether first-hit fair has armed the landing follow-up.
    queued: bool,
    /// Whether the current fair has already consumed its follow-up.
    spent: bool,
    /// Native animation frames elapsed since the first-hit confirmation.
    age: f32,
    /// Facing captured when first-hit fair armed the follow-up.
    facing: f32,
    /// Whether fast-fall down input has begun.
    down_held: bool,
}
impl FairFollowup {
    /// Whether first-hit fair has armed Kirby's landing follow-up.
    pub fn active(&self) -> bool {
        self.queued
    }
    /// Cancels the armed fair follow-up and releases its controller output.
    pub fn cancel_pending(&mut self) {
        self.finish();
        self.output = ControllerOutput::default();
    }
    /// Advances the fair follow-up using Kirby's current native observation.
    pub fn sample(&mut self, enabled: bool, ctx: FairContext) -> ControllerOutput {
        self.sample_with_velocity(enabled, ctx, 0.0)
    }
    /// Advances the fair follow-up with Kirby's vertical speed for fast-fall confirmation.
    pub fn sample_with_velocity(
        &mut self,
        enabled: bool,
        ctx: FairContext,
        velocity_y: f32,
    ) -> ControllerOutput {
        if !enabled || !ctx.usable() {
            *self = Self::default();
            return self.output;
        }
        if self.last.is_some_and(|last| last.object != ctx.object) {
            *self = Self::default();
        }
        if self.last == Some(ctx) {
            return self.output;
        }
        let native_progress = !ctx.stopped
            && self.last.is_none_or(|last| {
                ctx.status != last.status || ctx.motion != last.motion || ctx.frame != last.frame
            });
        let was_queued = self.queued;
        // Native aerial status can overlap a grounded situation flag on the
        // landing update. Do not discard its hit or issue another aerial A.
        let landed = ctx.grounded && !ctx.is_fair() && !jump_or_fall(ctx.status);
        let recognized = self.recognize(ctx, landed);
        if !recognized && self.queued && !ctx.stopped {
            self.advance_age(ctx);
        }
        let mut out = if self.queued {
            self.queued_output(ctx, landed, recognized, native_progress, velocity_y)
        } else {
            ControllerOutput::default()
        };
        // One explicit release when acceptance/interruption ends ownership.
        // Hand back physical movement immediately when an aerial times out.
        if out.owned == 0 && was_queued && landed {
            out = hold([0.0, 0.0]);
        }
        self.last = Some(ctx);
        self.output = out;
        out
    }
    /// Rearm on a new fair, drop the latch on a later hit, and latch the first hit.
    fn recognize(&mut self, ctx: FairContext, landed: bool) -> bool {
        let fair = ctx.is_fair();
        let new_fair = fair
            && self
                .last
                .is_none_or(|last| !last.is_fair() || ctx.frame < last.frame);
        if new_fair && !self.queued {
            self.spent = false;
            self.down_held = false;
        }
        // A later connecting hit invalidates the first-hit-only landing route.
        // Check before duplicate/stop handling: contact can arrive in hitstop.
        if self.queued && fair && ctx.frame >= FIRST_HIT_FRAMES.end && ctx.hit_now {
            self.finish();
        }
        let first_hit = fair && FIRST_HIT_FRAMES.contains(&ctx.frame);
        let landing_hit = landed
            && ctx.status == status::LANDING_ATTACK_AIR
            && ctx.motion == crate::shared::timing::motion_hash("landing_air_f")
            && self
                .last
                .is_some_and(|last| last.is_fair() && FIRST_HIT_FRAMES.contains(&last.frame));
        let recognized = !self.queued && !self.spent && (first_hit || landing_hit) && ctx.hit_now;
        if recognized {
            self.queued = true;
            self.age = 0.0;
            self.facing = ctx.facing.signum();
        }
        recognized
    }
    /// Ages the armed fair follow-up using native animation progress.
    fn advance_age(&mut self, ctx: FairContext) {
        let mut delta = crate::shared::timing::motion_elapsed(
            self.last
                .map(|last| (last.status, last.motion, last.frame, last.rate)),
            (ctx.status, ctx.motion, ctx.frame, ctx.rate),
            0.0,
        );
        // A falling animation may loop before landing. This is a confirmed
        // hit latch, not an exact-frame aerial sequence; skipped advancing
        // snapshots must not erase the pending grounded smash either.
        if delta.is_nan()
            && matches!(ctx.status, status::FALL | status::FALL_AERIAL)
            && self.last.is_some_and(|last| {
                ctx.status == last.status && ctx.motion == last.motion && ctx.frame < last.frame
            })
        {
            delta = 1.0;
        }
        if !delta.is_finite() || delta < 0.0 {
            self.finish();
        } else {
            self.age += delta;
        }
    }
    /// Returns the output currently queued for delivery.
    fn queued_output(
        &mut self,
        ctx: FairContext,
        landed: bool,
        recognized: bool,
        native_progress: bool,
        velocity_y: f32,
    ) -> ControllerOutput {
        // Later animation frames without contact retain hit 1. A later
        // connecting hit, damage, grab, dodge or special cancels the latch.
        let supported = if landed {
            matches!(ctx.status, status::WAIT..=status::TURN_RUN_BRAKE | status::SQUAT..=status::LANDING_ATTACK_AIR | status::ATTACK_S4_START..=status::ATTACK_S4)
        } else {
            ctx.is_fair() || jump_or_fall(ctx.status)
        };
        if !supported
            || self.age > MAX_LATCH_FRAMES
            || !landed && self.age >= FAST_FALL_FRAMES
            || matches!(ctx.status, status::ATTACK_S4_HOLD | status::ATTACK_S4)
        {
            self.finish();
            return ControllerOutput::default();
        }
        if ctx.status == status::ATTACK_S4_START {
            // Release A to avoid charge, but preserve the angle through
            // startup until native forward-smash attack selection.
            return hold([self.facing, UP_ANGLE]);
        }
        if landed && !recognized {
            if !native_progress {
                return self.output;
            }
            if self.output.requested & MAPPER_A == 0 {
                // Ordinary smash-buffer input during landing lag; no range,
                // DI, percent or opponent-state gates after confirmation.
                return press_a([self.facing, UP_ANGLE]);
            }
        }
        if !landed {
            self.down_held |= !ctx.stopped && velocity_y.is_finite() && velocity_y < -0.05;
            if self.down_held {
                return hold([0.0, -1.0]);
            }
        }
        hold([0.0, 0.0])
    }
    /// Completes the active operation and records its final state.
    fn finish(&mut self) {
        self.queued = false;
        self.down_held = false;
        self.spent = true;
    }
}
impl FairContext {
    /// Whether this is a finite, forward-facing Kirby observation.
    fn usable(&self) -> bool {
        self.kirby
            && self.frame.is_finite()
            && self.frame >= 0.0
            && self.rate.is_finite()
            && self.rate > 0.0
            && valid_facing(self.facing)
    }
    /// Whether Kirby is currently performing forward aerial.
    fn is_fair(&self) -> bool {
        self.status == status::ATTACK_AIR && self.motion == FAIR
    }
}

#[cfg(test)]
include!("../../../tests/unit/fighter_kirby_fair_followup.rs");
