//! Shared game-frame forecasts. These calculate timing, not collision certainty.
//! Callers supply measured deadlines and geometry; unknown protection never
//! silently becomes vulnerability. Animation end is only a recovery estimate.

/// `NO_MOTION_KIND` is a configuration value used by the Smash runtime.
pub const NO_MOTION_KIND: u64 = 0;
/// `MOTION_ATTACK_AIR_F` is a configuration value used by the Smash runtime.
pub const MOTION_ATTACK_AIR_F: u64 = 0xc3495ada5;
/// `HASH40_CRC32_POLYNOMIAL` is a configuration value used by the Smash runtime.
const HASH40_CRC32_POLYNOMIAL: u32 = 0xedb88320;

/// Hash40 motion identifier: CRC32 in the low word, byte length in the high word.
pub const fn motion_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut crc = !0u32;
    let mut index = 0;
    while index < bytes.len() {
        crc ^= bytes[index] as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (HASH40_CRC32_POLYNOMIAL & (0u32.wrapping_sub(crc & 1)));
            bit += 1;
        }
        index += 1;
    }
    ((bytes.len() as u64) << 32) | (!crc) as u64
}

/// Checks whether same motion event.
#[inline]
pub(crate) fn same_motion_event(
    previous: (u32, i32, u64, f32),
    current: (u32, i32, u64, f32),
) -> bool {
    previous.0 == current.0
        && previous.1 == current.1
        && previous.2 == current.2
        && current.3 >= previous.3
}

/// Common classification of observed motion progress, not an engine frame timer.
/// Callers retain their existing first-sample, transition and timeout policies.
/// No wall-clock delay, learned compensation or extra waiting is introduced.
#[derive(Clone, Copy, Debug)]
pub struct MotionStamp {
    /// native fighter status.
    pub status: i32,
    /// native animation/motion ID.
    pub motion: u64,
    /// current native animation frame.
    pub frame: f32,
    /// native animation playback rate.
    pub rate: f32,
}

impl MotionStamp {
    /// Constructs a new `MotionStamp` with the given status, motion, frame, and rate.
    /// # Parameters
    /// * `status` - The status code of the motion.
    /// * `motion` - The identifier of the motion.
    /// * `frame` - The current frame of the motion.
    /// * `rate` - The playback rate of the motion.
    pub fn new(status: i32, motion: u64, frame: f32, rate: f32) -> Self {
        Self {
            status,
            motion,
            frame,
            rate,
        }
    }

    /// Checks if the motion stamp represents a valid and positive playback state.
    pub fn valid(self) -> bool {
        playback_valid(self.frame, self.rate)
    }
}

/// Checks whether playback valid.
fn playback_valid(frame: f32, rate: f32) -> bool {
    frame.is_finite() && frame >= 0.0 && rate.is_finite() && rate > 0.0
}

/// A usable native animation clock: a known motion with a finite, non-negative
/// frame and a finite, positive rate.
pub fn clock_known(motion: u64, frame: f32, rate: f32) -> bool {
    motion != NO_MOTION_KIND && playback_valid(frame, rate)
}

/// Represents the progress of a motion relative to its previous state.
/// This enum helps track whether a motion has just started, repeated, advanced, transitioned, rewound, or become invalid.
/// # Variants
/// * `Initial` - The motion has just started.
/// * `Duplicate` - The motion has not advanced since the last observation.
/// * `Advanced(f32)` - The motion has progressed by the given number of frames.
/// * `Transition` - The motion has changed to a different status or motion.
/// * `Rewind` - The motion has moved backward in time.
/// * `Invalid` - The motion is in an invalid state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionProgress {
    /// `Initial` option in the `MotionProgress` Smash policy state.
    Initial,
    /// `Duplicate` option in the `MotionProgress` Smash policy state.
    Duplicate,
    /// `Advanced` option in the `MotionProgress` Smash policy state.
    Advanced(
        /// Carries the amount of animation progress in `MotionProgress`.
        f32,
    ),
    /// `Transition` option in the `MotionProgress` Smash policy state.
    Transition,
    /// `Rewind` option in the `MotionProgress` Smash policy state.
    Rewind,
    /// `Invalid` option in the `MotionProgress` Smash policy state.
    Invalid,
}

impl MotionProgress {
    /// Keep each caller's startup/transition policy explicit. Rewinds and invalid
    /// clocks require a caller decision; they never silently count as progress.
    pub fn elapsed(self, initial: f32, transition: f32) -> Option<f32> {
        match self {
            Self::Initial => Some(initial),
            Self::Duplicate => Some(0.0),
            Self::Advanced(n) => Some(n),
            Self::Transition => Some(transition),
            Self::Rewind | Self::Invalid => None,
        }
    }
}

/// Computes the progress of a motion given its previous and current stamps.
/// # Parameters
/// * `previous` - The previous motion stamp, if available.
/// * `current` - The current motion stamp.
pub fn motion_progress(previous: Option<MotionStamp>, current: MotionStamp) -> MotionProgress {
    if !current.valid() {
        return MotionProgress::Invalid;
    }
    let Some(previous) = previous else {
        return MotionProgress::Initial;
    };
    if !previous.valid() {
        return MotionProgress::Invalid;
    }
    if previous.status != current.status || previous.motion != current.motion {
        return MotionProgress::Transition;
    }
    let frames = (current.frame - previous.frame) / previous.rate;
    if !frames.is_finite() {
        MotionProgress::Invalid
    } else if frames < 0.0 {
        MotionProgress::Rewind
    } else if frames == 0.0 {
        MotionProgress::Duplicate
    } else {
        MotionProgress::Advanced(frames)
    }
}

/// Adapter for existing sequence histories. NaN makes an invalid/rewound clock
/// follow the caller's existing bounded-clock cancellation path.
pub fn motion_elapsed(
    previous: Option<(i32, u64, f32, f32)>,
    current: (i32, u64, f32, f32),
    initial: f32,
) -> f32 {
    let stamp = |(status, motion, frame, rate)| MotionStamp::new(status, motion, frame, rate);
    motion_progress(previous.map(stamp), stamp(current))
        .elapsed(initial, 1.0)
        .unwrap_or(f32::NAN)
}

/// Deduplicate native animation progress for input schedulers. This is NOT a
/// global simulation clock: missing/frozen animation data cannot prove a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimationSample {
    pub object: u32,
    /// native fighter status.
    pub status: i32,
    /// native fighter-kind ID.
    pub kind: u64,
    /// current native animation frame.
    pub frame: f32,
    /// A native advancing timer for frozen poses, e.g. remaining clatter time.
    pub auxiliary: f32,
}

/// Tracks the progression of animation samples and assigns a tick count to each unique state.
/// # Fields
/// * `previous` - The previous observed animation sample, if any.
/// * `tick` - The current tick count representing the number of unique states observed.
#[derive(Default)]
pub struct AnimationClock {
    previous: Option<AnimationSample>,
    tick: i64,
}

impl AnimationClock {
    /// Constructs a new `AnimationClock` with no previous sample and a tick count of zero.
    pub const fn new() -> Self {
        Self {
            previous: None,
            tick: 0,
        }
    }
    /// Observes a new animation sample and updates the tick count if the state has changed.
    /// # Parameters
    /// * `sample` - The current animation sample to observe.
    /// * `stopped` - Indicates whether the animation has stopped.
    pub fn observe(&mut self, sample: AnimationSample, stopped: bool) -> Option<i64> {
        if stopped || !clock_known(sample.kind, sample.frame, 1.0) || !sample.auxiliary.is_finite()
        {
            return None;
        }
        let stamp = |s: AnimationSample| MotionStamp::new(s.status, s.kind, s.frame, 1.0);
        let progress = motion_progress(self.previous.map(stamp), stamp(sample));
        let changed = progress != MotionProgress::Duplicate
            || self
                .previous
                .is_none_or(|old| old.object != sample.object || old.auxiliary != sample.auxiliary);
        if changed {
            self.tick = self.tick.wrapping_add(1);
            self.previous = Some(sample);
        }
        Some(self.tick)
    }
}

/// Static native poses may use the locked opponent's advancing motion clock.
pub fn needs_opponent_clock(status: i32, motion_rate: f32) -> bool {
    motion_rate == 0.0
        || matches!(status,
            crate::fighters::native_states::status::WAIT
                | crate::fighters::native_states::GUARD_ON
                | crate::fighters::native_states::GUARD
                | crate::fighters::native_states::status::OTTOTTO
                | crate::fighters::native_states::status::OTTOTTO_WAIT)
}

mod attempt {
    //! Read-only native-progress clock; no fighter timing, retries or wall-clock input scheduling.
    use crate::shared::observations::gameplay::{GameplayContext, Opponent};
    use super::needs_opponent_clock;
    /// Type alias for the `Stamp` data used by this policy.
    type Stamp = (i32, u64, f32, f32);
    /// Runtime Smash data carried by `NativeAttempt`.
    #[derive(Default)]
    pub(crate) struct NativeAttempt {
        previous: Option<Stamp>,
        previous_enemy: Option<(u32, Stamp)>,
        enemy_was_fresh: bool,
        age: f32,
        pub expired: bool,
    }
    impl NativeAttempt {
        /// Constructs a new value with the type’s initial state.
        pub const fn new() -> Self {
            Self {
                previous: None,
                previous_enemy: None,
                enemy_was_fresh: false,
                age: 0.,
                expired: false,
            }
        }

        /// Rebase a completed loop without discarding native actor stamps.
        pub fn consume(&mut self, frames: f32) {
            self.age -= frames;
        }
        pub fn elapsed(&self) -> f32 {
            self.age
        }
        /// Advances the pause.
        pub fn advance_pause(
            &mut self,
            ctx: GameplayContext,
            enemy: Option<Opponent>,
            timeout: u16,
        ) {
            if ctx.stopped {
                self.previous = Some((ctx.status, ctx.motion_kind, ctx.motion_frame, ctx.motion_rate));
                self.previous_enemy = None;
                self.enemy_was_fresh = false;
                return;
            }
            if ctx.motion_kind == crate::shared::timing::NO_MOTION_KIND
                || !ctx.motion_frame.is_finite()
                || ctx.motion_frame < 0.0
                || !ctx.motion_rate.is_finite()
                || ctx.motion_rate < 0.0
            {
                self.expired = true;
                return;
            }
            let current = (
                ctx.status,
                ctx.motion_kind,
                ctx.motion_frame,
                ctx.motion_rate,
            );
            let own = progress(self.previous, current);
            let fresh = enemy
                .and_then(|e| {
                    e.motion
                        .map(|m| (e.id, (e.status, m.kind, m.frame, m.rate)))
                })
                .filter(|(_, m)| {
                    m.1 != 0 && m.2.is_finite() && m.2 >= 0.0 && m.3.is_finite() && m.3 > 0.0
                });
            let other = fresh
                .and_then(|(id, m)| {
                    self.previous_enemy
                        .filter(|(before, _)| *before == id)
                        .map(|(_, before)| progress(Some(before), m))
                })
                .unwrap_or(0.0);
            // Prefer our clock; never add the two actors' elapsed times. After a
            // missing opponent sample or hitstop, rebase instead of charging a gap.
            // Idle wait/shield/edge balancing may hold a pose at a positive rate;
            // only these known static states opt into opponent-clock fallback.
            let delta = if own > 0.0 {
                own
            } else if needs_opponent_clock(ctx.status, ctx.motion_rate)
                && self.enemy_was_fresh
            {
                other
            } else {
                0.0
            };
            self.previous = Some(current);
            if let Some(stamp) = fresh {
                self.previous_enemy = Some(stamp);
            }
            self.enemy_was_fresh = fresh.is_some();
            if !delta.is_finite() || !(0.0..=8.0).contains(&delta) {
                self.expired = true;
                return;
            }
            // Motion frames are f32; tiny division error must not turn an exact
            // one-frame wait into two. This is precision normalization, not delay.
            let nearest = delta.round();
            let delta = if (delta - nearest).abs() < 0.001 {
                nearest
            } else {
                delta
            };
            self.age += delta;
            let nearest = self.age.round();
            if (self.age - nearest).abs() < 0.001 {
                self.age = nearest;
            }
            self.expired |= self.age > f32::from(timeout);
        }
    }
    fn progress(previous: Option<Stamp>, current: Stamp) -> f32 {
        let Some(p) = previous else {
            return 0.0;
        };
        if p.3 == 0.0 && current.3 == 0.0 {
            return 0.0;
        }
        if p.0 != current.0 || p.1 != current.1 {
            return 1.0;
        }
        if current.2 < p.2 {
            return 1.0;
        } // One observed animation wrap.
        if current.2 == p.2 {
            return 0.0;
        }
        // Locomotion and special phases can change rate within one motion.
        // Dividing a new-rate update by the old rate can invent a missed frame.
        // Normalize only an exact single update; real gaps still abort.
        let advance = current.2 - p.2;
        if ((1..=8).contains(&current.0)
            || current.0 >= crate::fighters::native_states::status::SPECIAL_N)
            && !crate::fighters::native_states::sequence_interrupted(current.0)
            && p.3 > 0.0
            && current.3 > 0.0
            && (p.3 - current.3).abs() > 0.0001
            && (advance - current.3).abs() <= 0.001 * current.3.max(1.0)
        {
            return 1.0;
        }
        let rate = if p.3 > 0.0 {
            p.3
        } else if current.3 > 0.0 {
            current.3
        } else {
            return 0.0;
        };
        (current.2 - p.2) / rate
    }

    #[cfg(test)]
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/unit/policy_ledge_trap_attempt.rs"
    ));
}
pub(crate) use attempt::NativeAttempt;

#[cfg(test)]
#[path = "../../tests/unit/timing.rs"]
mod tests;
