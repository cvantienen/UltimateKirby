//! Short-horizon fighter movement from one observation, in simulation frames.
use super::gameplay::{AirPhysics, GameplayContext, Opponent};
use crate::fighters::native_states::situation::{AIR, GROUND};

#[derive(Clone, Copy)]
pub struct Motion {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub air: Option<AirPhysics>,
}

impl Motion {
    pub(crate) fn player(c: &GameplayContext) -> Self {
        Self {
            position: c.position,
            velocity: c.velocity,
            air: if c.situation == AIR {
                c.air_physics
            } else {
                None
            },
        }
    }
    pub(crate) fn target(e: &Opponent) -> Self {
        Self {
            position: e.position,
            velocity: e.velocity,
            air: if e.situation == AIR {
                e.air_physics
            } else {
                None
            },
        }
    }

    /// Timed offensive contact cannot assume linear travel for unknown air kinetics.
    pub(crate) fn timed_player(c: &GameplayContext) -> Option<Self> {
        Self::timed(Self::player(c), c.situation)
    }

    pub(crate) fn timed_target(e: &Opponent) -> Option<Self> {
        Self::timed(Self::target(e), e.situation)
    }

    /// A timed action must have valid air kinetics on both sides. Roll
    /// velocity is only meaningful up to the observed end of recovery.
    pub(crate) fn contact_offset(c: &GameplayContext, enemy: &Opponent, frames: f32) -> Option<[f32; 2]> {
        use crate::fighters::native_states::{ESCAPE_B, ESCAPE_F};
        if !(0.0..=120.).contains(&frames)
            || matches!(enemy.status, ESCAPE_F | ESCAPE_B)
                && enemy.actionable_in.is_some_and(|end| !end.is_finite() || end <= frames)
        {
            return None;
        }
        Self::timed_player(c)?.offset_to(Self::timed_target(enemy)?, frames)
    }

    fn timed(motion: Self, situation: i32) -> Option<Self> {
        if !matches!(situation, GROUND | AIR) {
            return None;
        }
        if situation == AIR {
            let air = motion.air?;
            AirPhysics::new(air.gravity, air.terminal_speed)?;
        }
        Some(motion)
    }

    fn rise(self, frames: f32) -> Option<f32> {
        Some(match self.air {
            Some(a) => AirPhysics::new(a.gravity, a.terminal_speed)?
                .vertical_offset(self.velocity[1], frames),
            None => self.velocity[1] * frames,
        })
    }
    pub fn offset_to(self, enemy: Self, frames: f32) -> Option<[f32; 2]> {
        if !(0.0..=240.).contains(&frames) {
            return None;
        }
        let offset = [
            enemy.position[0] - self.position[0] + (enemy.velocity[0] - self.velocity[0]) * frames,
            enemy.position[1] - self.position[1] + enemy.rise(frames)? - self.rise(frames)?,
        ];
        offset.iter().all(|v| v.is_finite()).then_some(offset)
    }

    pub(crate) fn entry(
        self,
        enemy: Self,
        bounds: [[f32; 2]; 2],
        start: f32,
        stop: f32,
    ) -> Option<f32> {
        if !valid_window(bounds, start, stop) {
            return None;
        }
        if self.air.is_none() && enemy.air.is_none() {
            // Grounded motion only needs the intersection of two linear time intervals.
            let mut enter = f64::from(start);
            let mut leave = f64::from(stop);
            self.offset_to(enemy, start)?;
            for (axis, [low, high]) in bounds.into_iter().enumerate() {
                let p = f64::from(enemy.position[axis]) - f64::from(self.position[axis]);
                let v = f64::from(enemy.velocity[axis]) - f64::from(self.velocity[axis]);
                if v == 0. {
                    if !(f64::from(low)..=f64::from(high)).contains(&p) {
                        return None;
                    }
                } else {
                    let a = (f64::from(low) - p) / v;
                    let b = (f64::from(high) - p) / v;
                    enter = enter.max(a.min(b));
                    leave = leave.min(a.max(b));
                    if enter > leave {
                        return None;
                    }
                }
            }
            return Some(enter as f32);
        }
        self.search(enemy, bounds, start, stop, |time| {
            self.offset_to(enemy, time)?
                .into_iter()
                .zip(bounds)
                .all(|(value, [lo, hi])| (lo..=hi).contains(&value))
                .then_some(time)
        })
    }

    /// Partition at terminal-speed changes and range crossings. The caller can
    /// also reject a contact outside a known vulnerability or active window.
    pub(crate) fn search<T>(
        self,
        enemy: Self,
        bounds: [[f32; 2]; 2],
        start: f32,
        stop: f32,
        eligible: impl Fn(f32) -> Option<T>,
    ) -> Option<T> {
        if !valid_window(bounds, start, stop) {
            return None;
        }
        self.offset_to(enemy, start)?;
        if let Some(contact) = eligible(start) {
            return Some(contact);
        }
        let c = self;
        let own_air = self.air;
        let target_air = enemy.air;
        let terminal_time = |v: f32, air: AirPhysics| {
            ((f64::from(v) + f64::from(air.terminal_speed).max(-f64::from(v)))
                / f64::from(air.gravity))
            .max(0.)
        };
        let mut phases = [f64::from(start), f64::from(stop), 0., 0.];
        let mut phase_count = 2;
        for (v, air) in [(c.velocity[1], own_air), (enemy.velocity[1], target_air)] {
            if let Some(air) = air {
                let time = terminal_time(v, air);
                if time > f64::from(start) && time < f64::from(stop) {
                    phases[phase_count] = time;
                    phase_count += 1;
                }
            }
        }
        phases[..phase_count].sort_unstable_by(f64::total_cmp);
        let displacement = |v: f32, air: Option<AirPhysics>, time: f64| {
            let v = f64::from(v);
            match air {
                Some(air) if time >= terminal_time(v as f32, air) => {
                    let terminal = f64::from(air.terminal_speed).max(-v);
                    let t = terminal_time(v as f32, air);
                    [
                        v * t - 0.5 * f64::from(air.gravity) * t * t + terminal * t,
                        -terminal,
                        0.,
                    ]
                }
                Some(air) => [0., v, -0.5 * f64::from(air.gravity)],
                None => [0., v, 0.],
            }
        };
        for phase in phases[..phase_count].windows(2) {
            let middle = (phase[0] + phase[1]) * 0.5;
            let own = displacement(c.velocity[1], own_air, middle);
            let target = displacement(enemy.velocity[1], target_air, middle);
            let curves = [
                [
                    f64::from(enemy.position[0]) - f64::from(c.position[0]),
                    f64::from(enemy.velocity[0]) - f64::from(c.velocity[0]),
                    0.,
                ],
                [
                    f64::from(enemy.position[1]) - f64::from(c.position[1]) + target[0] - own[0],
                    target[1] - own[1],
                    target[2] - own[2],
                ],
            ];
            // Two endpoints plus at most two roots for each of four slab boundaries.
            let mut cuts = [0.; 10];
            cuts[..2].copy_from_slice(phase);
            let mut count = 2;
            for axis in 0..2 {
                for bound in bounds[axis] {
                    let [constant, linear, quadratic] = curves[axis];
                    let constant = constant - f64::from(bound);
                    let mut roots = [f64::NAN; 2];
                    if quadratic == 0. {
                        if linear != 0. {
                            roots[0] = -constant / linear;
                        }
                    } else {
                        let discriminant = linear * linear - 4. * quadratic * constant;
                        if discriminant >= 0. {
                            let q = -0.5 * (linear + discriminant.sqrt().copysign(linear));
                            if q == 0. {
                                roots[0] = -linear / (2. * quadratic);
                            } else {
                                roots = [q / quadratic, constant / q];
                            }
                        }
                    }
                    for root in roots {
                        if root.is_finite() && root > phase[0] && root < phase[1] {
                            cuts[count] = root;
                            count += 1;
                        }
                    }
                }
            }
            cuts[..count].sort_unstable_by(f64::total_cmp);
            for interval in cuts[..count].windows(2) {
                // Round entry inward. A midpoint is a fallback for f32 projection
                // cancellation at a boundary, not a sub-frame sampling grid.
                let mut entry = interval[0] as f32;
                if f64::from(entry) < interval[0] {
                    entry = entry.next_up();
                }
                for time in [entry, ((interval[0] + interval[1]) * 0.5) as f32] {
                    if f64::from(time) >= interval[0] && f64::from(time) <= interval[1] {
                        if let Some(contact) = eligible(time) {
                            return Some(contact);
                        }
                    }
                }
            }
        }
        eligible(stop)
    }
}

fn valid_window(bounds: [[f32; 2]; 2], start: f32, stop: f32) -> bool {
    (0.0..=240.).contains(&stop)
        && (0.0..=stop).contains(&start)
        && bounds
            .iter()
            .all(|[low, high]| low.is_finite() && high.is_finite() && low <= high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_predictions_require_a_known_movement_model() {
        let player = GameplayContext { situation: GROUND, ..Default::default() };
        for situation in [AIR, crate::fighters::native_states::situation::CLIFF, -1] {
            let target = Opponent { situation, ..Default::default() };
            assert_eq!(Motion::contact_offset(&player, &target, 1.), None);
            assert_eq!(
                crate::policies::auto_spacing::proximity_entry(player, target, 1., [5., 5.]),
                None
            );
        }
    }

    #[test]
    fn contact_tracks_both_terminal_speeds_and_measured_fast_fall() {
        let player = Motion {
            position: [0., 0.],
            velocity: [1., 0.],
            air: AirPhysics::new(0.5, 1.),
        };
        let mut target = Motion {
            position: [0., 6.],
            velocity: [1., 0.],
            air: AirPhysics::new(1., 3.),
        };
        let bounds = [[-1., 1.], [-0.5, 0.5]];
        // After frames 2 and 3 both speeds are capped. The gap is 9.5 - 2t.
        assert_eq!(player.entry(target, bounds, 0., 4.49), None);
        assert_eq!(player.entry(target, bounds, 0., 6.), Some(4.5));
        target.velocity[1] = -4.;
        assert_eq!(player.offset_to(target, 2.), Some([0., -1.]));
        assert_eq!(player.entry(target, bounds, 2., 6.), None);
    }

    #[test]
    fn detects_between_frame_passes_and_rejects_invalid_observations() {
        let player = Motion {
            position: [0.; 2],
            velocity: [2., 0.],
            air: None,
        };
        let mut target = Motion {
            position: [2., 0.],
            velocity: [-2., 0.],
            air: None,
        };
        let bounds = [[-0.5, 0.5]; 2];
        assert_eq!(player.entry(target, bounds, 0., 1.), Some(0.375));
        target.velocity[0] = f32::NAN;
        assert_eq!(player.entry(target, bounds, 0., 1.), None);
    }
}
