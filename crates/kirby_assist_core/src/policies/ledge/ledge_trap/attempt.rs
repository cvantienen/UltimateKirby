//! Read-only native-progress clock; no fighter timing, retries or wall-clock input scheduling.
use super::{GameplayContext, Opponent};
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
    pub fn advance_pause(&mut self, ctx: GameplayContext, enemy: Option<Opponent>, timeout: u16) {
        if ctx.stopped {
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
        // Shield/edge balancing may hold a pose at a positive reported rate;
        // only these known static states opt into opponent-clock fallback.
        let delta = if own > 0.0 {
            own
        } else if super::needs_opponent_clock(ctx.status, ctx.motion_rate) && self.enemy_was_fresh {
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
        && !super::sequence_interrupted(current.0)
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
include!("../../../../tests/unit/policy_ledge_trap_attempt.rs");
