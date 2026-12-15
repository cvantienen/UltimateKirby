//! Shared survival responses, independent of fighter-specific follow-ups.

pub mod auto_di;
pub mod combat_assist {
    //! Input-only damage-hitstop SDI. No status/physics writes.
    //! Native detection and tool priority live in the Switch adapter.

    use super::{is_new_hit, stick_engaged, LAUNCH_DI_FRAMES, MAX_DAMAGE_STOP_DI_FRAMES};

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct SdiContext {
        pub object: u32,
        pub damage_stop: bool,
        /// Current victim damage percentage; automatic SDI stops above 60%.
        pub damage_percent: f32,
        pub remaining: u64,
        pub input_delay: f32,
        /// Away from the attributed attacker (or sole opponent); zero if unknown.
        pub outward: f32,
    }
    #[derive(Default)]
    pub struct SdiState {
        last: Option<(u32, u64)>,
        last_flick: Option<u64>,
        output: Option<[f32; 2]>,
        manual_control: bool,
    }
    impl SdiState {
        /// Re-arm a real controller flick when the previous game-visible stick was
        /// already held. Repeated mapper polls retain that neutral release until
        /// native hitstop advances; a same-side held sample is never a fresh SDI.
        pub fn sample_exclusive_with_previous(
            &mut self,
            enabled: bool,
            ctx: SdiContext,
            geometry: Option<([f32; 2], crate::shared::survival::auto_di::BlastZone)>,
            previous: [f32; 2],
        ) -> Option<[f32; 2]> {
            if !previous.iter().all(|v| v.is_finite())
                || !geometry.is_some_and(|(p, b)| b.contains(p))
            {
                *self = Self::default();
                return None;
            }
            let new_hit = is_new_hit(self.last, ctx.object, ctx.remaining);
            let advancing = self.last != Some((ctx.object, ctx.remaining));
            if advancing && stick_engaged(previous)
                && (new_hit || self.output == Some([0.; 2]))
            {
                let last_delivered = self.last_flick;
                self.sample_exclusive(enabled, ctx)?;
                self.last_flick = if new_hit { None } else { last_delivered };
                self.output = Some([0.; 2]);
                return self.output;
            }
            self.sample_exclusive_with_geometry(enabled, ctx, geometry)
        }
        /// Neutral flick gaps are owned too; physical movement cannot cancel an
        /// already selected damage response or leak into its later DI phase.
        pub fn sample_exclusive(&mut self, enabled: bool, ctx: SdiContext) -> Option<[f32; 2]> {
            self.manual_control = false;
            self.sample(enabled, ctx, [0.; 2])
        }
        pub fn sample_exclusive_with_geometry(
            &mut self,
            enabled: bool,
            ctx: SdiContext,
            geometry: Option<([f32; 2], crate::shared::survival::auto_di::BlastZone)>,
        ) -> Option<[f32; 2]> {
            let Some((position, blast)) = geometry.filter(|(p, b)| b.contains(*p)) else {
                *self = Self::default();
                return None;
            };
            let output = self.sample_exclusive(enabled, ctx)?;
            if output == [0.; 2] {
                return Some(output);
            }
            // Maximize separation while preserving room for an SDI step. Near an
            // edge, bend inward/upward instead of repeatedly SDIing into death.
            let mut best = [0.; 2];
            let mut score = f32::NEG_INFINITY;
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                let (y, x) = angle.sin_cos();
                let clearance = blast.margin([position[0] + x * 8., position[1] + y * 8.]);
                if clearance <= 0. {
                    continue;
                }
                let candidate = x * ctx.outward.signum() + clearance.min(8.) * 0.25;
                if candidate > score {
                    score = candidate;
                    best = [x, y];
                }
            }
            if score.is_finite() {
                Some(best)
            } else {
                *self = Self::default();
                None
            }
        }
        /// Updates the toggle state from the current button sample and match state.
        pub fn sample(
            &mut self,
            enabled: bool,
            ctx: SdiContext,
            physical: [f32; 2],
        ) -> Option<[f32; 2]> {
            // None means leave the player's stick alone. Some([0, 0]) deliberately
            // owns a neutral sample between flicks; those outputs are different.
            if !crate::config::AUTO_DAMAGE_STICK_ENABLED
                || !enabled
                || !(0.0..=60.0).contains(&ctx.damage_percent)
                || !ctx.damage_stop
                || ctx.remaining <= LAUNCH_DI_FRAMES
                || ctx.remaining > MAX_DAMAGE_STOP_DI_FRAMES
                || !(0.0..=crate::shared::survival::tech_input::MAX_INPUT_DELAY_FRAMES)
                    .contains(&ctx.input_delay)
                || ctx.remaining as f32 <= ctx.input_delay.ceil()
                || !physical.iter().all(|axis| axis.is_finite())
            {
                *self = Self::default();
                return None;
            }
            if is_new_hit(self.last, ctx.object, ctx.remaining) {
                self.manual_control = false;
                self.last_flick = None;
                self.output = None;
            }
            self.manual_control |= stick_engaged(physical);
            let key = (ctx.object, ctx.remaining);
            if !ctx.outward.is_finite() || ctx.outward.abs() <= 0.5 {
                self.last = Some(key);
                self.last_flick = None;
                self.output = None;
                return None;
            }
            if self.last != Some(key) {
                // Ultimate's hit_stop_delay_flick_frame is four frames. Count the
                // native countdown, never mapper polls; missed observations cannot
                // compress the interval or manufacture additional flicks.
                let due = self
                    .last_flick
                    .is_none_or(|remaining| remaining.saturating_sub(ctx.remaining) >= 4);
                // A neutral observation must actually precede another same-side
                // flick, even if several native frames were skipped.
                let rearmed = self.output != Some([ctx.outward.signum(), 0.]);
                self.output = Some(if due && rearmed {
                    self.last_flick = Some(ctx.remaining);
                    [ctx.outward.signum(), 0.]
                } else {
                    [0.; 2]
                });
                self.last = Some(key);
            }
            if self.manual_control {
                return None;
            }
            self.output
        }
    }

    #[cfg(test)]
    mod tests {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/unit/combat_assist.rs"
        ));
    }
}
pub mod tech_input;
pub mod tech_prediction;

/// Last hitstop frames, counted down to the native release, in which launch DI
/// owns the stick; earlier frames belong to SDI.
pub(crate) const LAUNCH_DI_FRAMES: u64 = 3;
/// Longest damage hitstop either DI response will track.
pub(crate) const MAX_DAMAGE_STOP_DI_FRAMES: u64 = 120;
/// Physical stick magnitude at which the player's own DI input takes priority.
const PHYSICAL_STICK_DEFLECTION: f32 = 0.2;

/// A new hit begins when the victim changes or its hitstop counter restarts upward.
pub(crate) fn is_new_hit(last: Option<(u32, u64)>, object: u32, remaining: u64) -> bool {
    last.is_none_or(|(id, left)| id != object || remaining > left)
}

pub(crate) fn stick_engaged(stick: [f32; 2]) -> bool {
    stick[0].hypot(stick[1]) >= PHYSICAL_STICK_DEFLECTION
}
