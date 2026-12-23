//! Kirby-specific input-only follow-ups.
use crate::shared::native_input::MAPPER_A;
use crate::shared::observations::gameplay::ControllerOutput;

/// 13.0.5 standing grab slot 1 (air only) has a root-relative Y of
/// 5.5 and a radius of 1.55. The wider ground capsule cannot catch aerials.
pub fn standing_air_grab_height(scale: Option<f32>) -> Option<f32> {
    scale.filter(|s| (0.01..=10.).contains(s)).map(|s| (5.5 + 1.55) * s)
}

pub(crate) fn standing_grab_reaches(kind: i32, situation: i32, scale: Option<f32>, dy: f32) -> bool {
    kind != crate::fighters::fighter_kinds::KIRBY
        || situation != crate::fighters::native_states::situation::AIR
        || standing_air_grab_height(scale).is_some_and(|limit| dy.abs() <= limit)
}

/// Kirby prefers a contacting down tilt over a forward tilt in grounded spacing.
pub fn prefers_low_spacing(kind: i32) -> bool {
    kind == crate::fighters::fighter_kinds::KIRBY
}

pub fn supports_fair_followup(kind: i32) -> bool {
    crate::fighters::capabilities::supports(
        kind,
        crate::fighters::capabilities::Capability::FairFollowup,
    )
}

/// Victim-side attacker attribution corroborates a fresh hit, not its exact recipient.
pub fn trip_hit_confirmed(hit_now: bool, own_entry: i32, attacker_entry: impl FnOnce() -> i32) -> bool {
    hit_now && (0..8).contains(&own_entry) && attacker_entry() == own_entry
}

pub fn supports_trip_followup(kind: i32) -> bool {
    crate::fighters::capabilities::supports(
        kind,
        crate::fighters::capabilities::Capability::TripFollowup,
    )
}

mod fair_followup {
    //! Kirby fast-fall fair hit 1 -> landing -> upward-angled forward smash.
    //! A fresh hurtbox hit arms the follow-up. Shield/stale hit flags do not.
    use super::{hold, press_a, valid_facing};
    use crate::fighters::native_states::{jump_or_fall, status};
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
        last_velocity_y: Option<f32>,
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
        /// The first grounded report can be deferred by a frozen landing.
        smash_started: bool,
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
            if self.last == Some(ctx) && self.last_velocity_y == Some(velocity_y) {
                return self.output;
            }
            self.last_velocity_y = Some(velocity_y);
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
            let new_fair = fair && self.last.is_none_or(|last| !last.is_fair() || ctx.frame < last.frame);
            if new_fair && self.queued {
                self.finish();
            }
            if new_fair {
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
                && self.last.is_some_and(|last| last.is_fair() && FIRST_HIT_FRAMES.contains(&last.frame));
            let recognized = !self.queued && !self.spent && (first_hit || landing_hit) && ctx.hit_now;
            if recognized {
                self.queued = true;
                self.age = 0.0;
                self.smash_started = false;
                self.facing = ctx.facing.signum();
            }
            recognized
        }
        /// Ages the armed fair follow-up using native animation progress.
        fn advance_age(&mut self, ctx: FairContext) {
            let mut delta = crate::shared::timing::motion_elapsed(
                self.last.map(|last| {
                    // A stopped hit can report zero playback. On resumption,
                    // measure only actual frame progress at the resumed rate.
                    let rate = if last.stopped { ctx.rate } else { last.rate };
                    (last.status, last.motion, last.frame, rate)
                }),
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
            if landed && ctx.stopped {
                return hold([0., 0.]);
            }
            if landed && !recognized {
                // A landing captured in hitstop has never had a chance to
                // press A. A later stop on that pose cannot create a retry.
                let thawed = self.last.is_some_and(|last| last.stopped);
                if !native_progress && (self.smash_started || !thawed) {
                    return self.output;
                }
                if self.output.requested & MAPPER_A == 0 {
                    self.smash_started = true;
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
                && (self.rate > 0.0 || self.stopped && self.rate == 0.0)
                && valid_facing(self.facing)
        }
        /// Whether Kirby is currently performing forward aerial.
        fn is_fair(&self) -> bool {
            self.status == status::ATTACK_AIR && self.motion == FAIR
        }
    }

    #[cfg(test)]
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/fighter_kirby_fair_followup.rs"));
}
mod trip_followup {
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
        /// Opponent position relative to Kirby.
        pub relative_position: [f32; 2],
        /// Half-width of the current vulnerable hurtboxes, zero without a measurement.
        pub body_half_width: f32,
        /// Whether the opponent is grounded.
        pub grounded: bool,
        /// Kirby hit corroborated by attacker attribution or a verified duel slip.
        /// This is not a collision-level hit-object ID.
        pub hit_confirmed: bool,
    }
    impl TripTarget {
        fn in_front(self, facing: f32) -> bool {
            let [dx, dy] = self.relative_position;
            self.grounded && valid_facing(facing) && dx.is_finite()
                && dx * facing.signum() >= 0. && dy.abs() <= 8.
        }

        pub fn nearby(self, facing: f32) -> bool {
            if !self.in_front(facing) { return false; }
            let distance = self.relative_position[0].abs();
            // A wide victim's center moves away as it tumbles. Extend the
            // active slip check only when a measured edge is within normal
            // reach. Prone waits retain their shorter center-based limit.
            distance <= 18. || self.status == status::SLIP_DAMAGE && (
                distance <= 24. || self.body_half_width.is_finite()
                    && self.body_half_width > 0. && distance - self.body_half_width <= 18.
            )
        }
    }
    /// One candidate per fighter object, including partners in eight-player matches.
    pub type TripTargets =
        [Option<TripTarget>; crate::shared::observations::battle_objects::FIGHTER_CAPACITY];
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
        pub targets: TripTargets,
        /// The tilt is within the input buffer window or has already ended.
        pub smash_buffer_open: bool,
    }
    /// State machine for Kirby's confirmed side- or down-tilt trip follow-up.
    #[derive(Default)]
    pub struct TripFollowup {
        /// Previous Kirby observation used to detect native progress.
        last: Option<TripContext>,
        /// Controller request retained across duplicate mapper polls.
        output: ControllerOutput,
        /// Whether a confirmed trip has armed the follow-up.
        queued: bool,
        /// Whether the current tilt already consumed its follow-up.
        spent: bool,
        // The native reader omits a changing opponent. Preserve only the
        // pre-slip identity, never an old position, grounding or hit.
        baseline: Option<(u32, f32)>,
        missing_frame: Option<f32>,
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
            // A new tilt needs its own non-trip baseline. Neither a queued smash
            // nor a target transition can cross a restart, even during hitstop.
            if self.last.is_some_and(|last| {
                last.object != ctx.object
                    || trip_tilt(ctx.status)
                        && (last.status != ctx.status || last.motion != ctx.motion || ctx.frame < last.frame)
            }) {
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
            if !self.queued && !self.spent && trip_tilt(ctx.status) {
                let mut targets = ctx.targets.iter().flatten();
                if let Some(t) = targets.next() {
                    if targets.next().is_some() || t.status < status::WAIT {
                        self.baseline = None;
                    } else if !tripping(t.status) {
                        self.baseline = Some((t.id, ctx.frame));
                    } else if self.baseline.is_some_and(|(id, _)| id != t.id) {
                        self.baseline = None;
                    }
                }
            }
            let was_queued = self.queued;
            let mut out = if was_queued {
                self.queued_output(ctx, recognized, native_progress)
            } else {
                ControllerOutput::default()
            };
            // Release immediately at smash startup so the macro does not charge it.
            if out.owned == 0 && was_queued {
                out = hold([0.0, 0.0]);
            }
            self.last = Some(ctx);
            self.output = out;
            out
        }
        /// Keeps target validation and controller delivery separate from observation bookkeeping.
        fn queued_output(
            &mut self,
            ctx: TripContext,
            recognized: bool,
            native_progress: bool,
        ) -> ControllerOutput {
            // A status-changing victim is omitted from the combat roster. Never
            // flick on that gap, or bridge it once delivery could have started.
            if !ctx.smash_buffer_open && trip_tilt(ctx.status) && ctx.grounded
                && ctx.facing.signum() == self.facing && self.attempts == 0
                && ctx.targets.iter().all(Option::is_none)
                && self.missing_frame.is_none_or(|frame| frame == ctx.frame)
            {
                self.missing_frame = Some(ctx.frame);
                return hold([0., 0.]);
            }
            let target_valid = ctx.targets.iter().flatten().any(|target| {
                // During early slip invulnerability the reader only has the
                // root. Keep tracking this victim until the first legal buffer
                // poll, then recheck actual reach before every smash request.
                Some(target.id) == self.target && tripping(target.status)
                    && (target.nearby(self.facing)
                        || !ctx.smash_buffer_open && trip_tilt(ctx.status)
                            && target.status == status::SLIP_DAMAGE && target.in_front(self.facing))
            });
            let expired = self.missing_frame.take().is_some_and(|frame| {
                !trip_tilt(ctx.status) || !(0.0..=2.0).contains(&(ctx.frame - frame))
            });
            if expired || ctx.tilt_ended() || ctx.facing.signum() != self.facing || !target_valid {
                self.finish();
                return ControllerOutput::default();
            }
            if ctx.stopped || trip_tilt(ctx.status) && !ctx.smash_buffer_open {
                // A cached smash flick must not keep A held through hitstop.
                return hold([0., 0.]);
            }
            if !recognized && !native_progress {
                // Changed target facts are evidence, not another input frame.
                return self.output;
            }
            // Release between at most six smash flicks, counting native progress only.
            if !recognized {
                self.progress += 1;
                if self.progress >= 18 || (self.attempts >= 6 && self.output.requested & MAPPER_A == 0) {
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
        /// Requires an observed non-trip to trip transition during this tilt.
        fn recognize(&mut self, ctx: TripContext) -> bool {
            if self.queued || self.spent || !ctx.grounded || !trip_tilt(ctx.status) {
                return false;
            }
            let Some(last) = self.last.as_ref() else {
                return false;
            };
            let target = ctx.targets.iter().flatten()
                .filter(|enemy| {
                    enemy.hit_confirmed
                        && enemy.nearby(ctx.facing)
                        && tripping(enemy.status)
                        && (last.targets.iter().flatten().any(|old| {
                            old.id == enemy.id && old.status >= status::WAIT && !tripping(old.status)
                        }) || matches!(enemy.status, status::SLIP | status::SLIP_DAMAGE)
                            && self.baseline.is_some_and(|(id, frame)| {
                                id == enemy.id && (0.0..=2.0).contains(&(ctx.frame - frame))
                            }))
                })
                .min_by(|a, b| {
                    let distance = |target: &TripTarget| {
                        let [x, y] = target.relative_position;
                        x * x + y * y
                    };
                    distance(a).total_cmp(&distance(b)).then_with(|| a.id.cmp(&b.id))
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
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/fighter_kirby_trip_followup.rs"));
}

pub use fair_followup::{FairContext, FairFollowup};
pub use trip_followup::{TripContext, TripFollowup, TripTarget, TripTargets};

// Follow-ups also suppress taunts; Plus/Minus remain available.
/// Controller buttons owned while a Kirby follow-up is active.
const FOLLOWUP_BUTTONS: u32 =
    crate::shared::native_input::ASSIST_BUTTONS | crate::shared::native_input::MAPPER_DPAD_BUTTONS;

use super::valid_facing;

/// Own every competing gameplay button and the left stick, holding `stick`.
fn hold(stick: [f32; 2]) -> ControllerOutput {
    ControllerOutput { owned: FOLLOWUP_BUTTONS, stick: Some(stick), ..ControllerOutput::default() }
}

/// `hold`, plus one fresh A press.
fn press_a(stick: [f32; 2]) -> ControllerOutput {
    ControllerOutput { requested: MAPPER_A, ..hold(stick) }
}
