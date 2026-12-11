//! Kirby tilt-trip recognition and buffered forward-smash inputs.
use super::{hold, press_a, valid_facing};
use crate::fighters::native_states::status;
use crate::shared::native_input::MAPPER_A;
use crate::shared::observations::gameplay::ControllerOutput;

/// Nearby opponent identity and status used by Kirby's trip follow-up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TripTarget {
    /// Opponent battle-object ID.
    pub id: u32,
    /// Opponent's current native status.
    pub status: i32,
    /// Opponent's immediately preceding native status.
    pub previous_status: i32,
    /// Opponent position relative to Kirby.
    pub relative_position: [f32; 2],
    /// Whether the opponent is grounded.
    pub grounded: bool,
    /// Current Kirby hit corroborated by the victim's recorded attacker entry.
    /// This is not a collision-level hit-object ID.
    pub hit_confirmed: bool,
}
impl TripTarget {
    fn nearby(self, facing: f32) -> bool {
        let [dx, dy] = self.relative_position;
        self.grounded
            && dx.is_finite()
            && dy.is_finite()
            && (0.0..=18.0).contains(&(dx * facing.signum()))
            && dy.abs() <= 8.0
    }
}
/// Whether Kirby is performing a tilt capable of feeding the trip follow-up.
fn trip_tilt(status: i32) -> bool {
    matches!(status, status::ATTACK_S3 | status::ATTACK_LW3)
}
/// Whether an opponent is in one of Smash's trip states.
fn tripping(status: i32) -> bool {
    matches!(status, status::SLIP..=status::SLIP_WAIT)
}

/// Copied Kirby and opponent state used to recognize a down-tilt trip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TripContext {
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
    /// Whether Kirby is grounded.
    pub grounded: bool,
    /// Kirby's left/right facing sign.
    pub facing: f32,
    /// Whether Kirby's native animation is stopped.
    pub stopped: bool,
    /// Bounded snapshot of nearby opponents eligible for trip recognition.
    pub targets: [Option<TripTarget>; 8],
}
/// State machine for Kirby's confirmed down-tilt trip follow-up.
#[derive(Default)]
pub struct TripFollowup {
    /// Previous Kirby observation used to detect native progress.
    last: Option<TripContext>,
    /// Controller request retained across duplicate mapper polls.
    output: ControllerOutput,
    /// Whether a confirmed trip has armed the follow-up.
    queued: bool,
    /// Whether the current down tilt already consumed its follow-up.
    spent: bool,
    /// Facing captured when the trip armed the follow-up.
    facing: f32,
    target: Option<u32>,
    attempts: u8,
    progress: u8,
}
impl TripFollowup {
    /// Cancels the armed trip follow-up and releases its controller output.
    pub fn cancel_pending(&mut self) {
        self.finish();
        self.output = ControllerOutput::default();
    }
    /// Whether a confirmed trip is currently waiting for forward smash.
    pub fn watching(&self) -> bool {
        self.queued
    }
    /// Advances the trip follow-up from Kirby's current native observation.
    pub fn sample(&mut self, enabled: bool, ctx: TripContext) -> ControllerOutput {
        // Invalid/changed identity resets the tool. An identical observation
        // reuses output, so repeated mapper polls do not manufacture new pulses.
        if self.last.is_some_and(|last| last.object != ctx.object) {
            *self = Self::default();
        }
        if !enabled
            || !ctx.kirby
            || !ctx.frame.is_finite()
            || ctx.frame < 0.0
            || !valid_facing(ctx.facing)
        {
            self.finish();
            self.last = Some(ctx);
            self.output = ControllerOutput::default();
            return self.output;
        }
        if self.last == Some(ctx) {
            return self.output;
        }
        let native_progress = !ctx.stopped
            && self.last.is_none_or(|last| {
                ctx.status != last.status || ctx.motion != last.motion || ctx.frame != last.frame
            });
        if self.spent && !self.queued && !native_progress {
            self.last = Some(ctx);
            return self.output;
        }
        let recognized = self.recognize(ctx);
        let mut out = ControllerOutput::default();
        let was_queued = self.queued;
        if self.queued {
            let target_valid = ctx.targets.iter().flatten().any(|target| {
                Some(target.id) == self.target
                    && target.nearby(self.facing)
                    && tripping(target.status)
            });
            if ctx.tilt_ended() || ctx.facing.signum() != self.facing || !target_valid {
                self.finish();
            } else if !recognized && !native_progress {
                // Changed target facts are evidence, not another input frame.
                // Preserve the current press/release through duplicate polls.
                self.last = Some(ctx);
                return self.output;
            } else {
                out = self.tilt_lag_output(ctx, recognized);
            }
        }
        // Release immediately at smash startup so the macro does not charge it.
        if out.owned == 0 && was_queued {
            out = hold([0.0, 0.0]);
        }
        self.last = Some(ctx);
        self.output = out;
        out
    }
    /// Requires an observed non-trip to trip transition during this tilt.
    fn recognize(&mut self, ctx: TripContext) -> bool {
        let new_tilt = trip_tilt(ctx.status)
            && self.last.is_none_or(|last| {
                last.status != ctx.status || ctx.frame < last.frame || ctx.motion != last.motion
            });
        if new_tilt && !self.queued {
            self.spent = false;
        }
        if self.queued || self.spent || !ctx.grounded || !trip_tilt(ctx.status) {
            return false;
        }
        let target = ctx.targets.iter().flatten().find(|enemy| {
            enemy.hit_confirmed
                && enemy.nearby(ctx.facing)
                && tripping(enemy.status)
                && self.last.is_some_and(|last| {
                    last.status == ctx.status
                        && last.motion == ctx.motion
                        && last
                            .targets
                            .iter()
                            .flatten()
                            .any(|old| old.id == enemy.id && !tripping(old.status))
                })
        });
        if let Some(target) = target {
            self.queued = true;
            self.target = Some(target.id);
            self.facing = ctx.facing.signum();
            self.attempts = 0;
            self.progress = 0;
            true
        } else {
            false
        }
    }
    /// Releases between at most six smash flicks, counting native progress only.
    fn tilt_lag_output(&mut self, ctx: TripContext, recognized: bool) -> ControllerOutput {
        if !recognized && !ctx.stopped {
            self.progress += 1;
            if self.progress >= 18 || (self.attempts >= 6 && self.output.requested & MAPPER_A == 0)
            {
                self.finish();
                return hold([0.0, 0.0]);
            }
            if self.output.requested & MAPPER_A == 0 {
                self.attempts += 1;
                return press_a(crate::policies::move_input::smash_stick(
                    crate::policies::move_input::Smash::Forward,
                    self.facing,
                ));
            }
        }
        hold([0.0, 0.0])
    }
    /// Completes the active operation and records its final state.
    fn finish(&mut self) {
        self.queued = false;
        self.spent = true;
    }
}
impl TripContext {
    /// Smash startup was accepted, or Kirby left the grounded tilt/idle states.
    fn tilt_ended(&self) -> bool {
        let accepted = matches!(self.status, status::ATTACK_S4_START..=status::ATTACK_S4);
        let supported = self.grounded
            && matches!(self.status, status::WAIT..=status::TURN_RUN_BRAKE | status::SQUAT..=status::SQUAT_RV | status::ATTACK_S3 | status::ATTACK_LW3);
        accepted || !supported
    }
}

#[cfg(test)]
include!("../../../tests/unit/fighter_kirby_trip_followup.rs");
