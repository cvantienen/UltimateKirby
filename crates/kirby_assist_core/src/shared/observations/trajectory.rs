//! Short-horizon fighter movement from one observation, in simulation frames.
use super::gameplay::{AirPhysics, GameplayContext, Opponent};
use crate::fighters::native_states::situation::{AIR, GROUND};

/// Integrate the observed ground brake only until rest, preserving direction.
pub fn braking_distance(speed: f32, brake: f32, time: f32) -> f32 {
    let moving = time.min(speed.abs() / brake);
    (speed - speed.signum() * 0.5 * brake * moving) * moving
}

/// Restrict the time window to overlap along one axis, with finite inputs.
#[inline]
pub(super) fn clip_axis(
    [enter, leave]: [f64; 2], [min, max]: [f64; 2], [low, high]: [f64; 2], speed: f64,
) -> Option<[f64; 2]> {
    if speed == 0. {
        return (max >= low && min <= high).then_some([enter, leave]);
    }
    let low_crossing = (low - max) / speed;
    let high_crossing = (high - min) / speed;
    let enter = enter.max(low_crossing.min(high_crossing));
    let leave = leave.min(low_crossing.max(high_crossing));
    (enter <= leave).then_some([enter, leave])
}

#[derive(Clone, Copy)]
pub struct Motion {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub air: Option<AirPhysics>,
}

impl Motion {
    pub(crate) fn player(context: &GameplayContext) -> Self {
        Self {
            position: context.position,
            velocity: context.velocity,
            air: if context.situation == AIR { context.air_physics } else { None },
        }
    }
    pub(crate) fn target(enemy: &Opponent) -> Self {
        Self {
            position: enemy.position,
            velocity: enemy.velocity,
            air: if enemy.situation == AIR { enemy.air_physics } else { None },
        }
    }

    /// Timed offensive contact cannot assume linear travel for unknown air kinetics.
    pub(crate) fn timed_player(context: &GameplayContext) -> Option<Self> {
        Self::timed(Self::player(context), context.situation)
    }

    pub(crate) fn timed_target(enemy: &Opponent) -> Option<Self> {
        Self::timed(Self::target(enemy), enemy.situation)
    }

    /// A timed action must have valid air kinetics on both sides. Roll
    /// velocity is only meaningful up to the observed end of recovery.
    pub(crate) fn contact_offset(context: &GameplayContext, enemy: &Opponent, frames: f32) -> Option<[f32; 2]> {
        use crate::fighters::native_states::{ESCAPE_B, ESCAPE_F};
        if !(0.0..=120.).contains(&frames)
            || matches!(enemy.status, ESCAPE_F | ESCAPE_B)
                && enemy.actionable_in.is_some_and(|end| !end.is_finite() || end <= frames)
        {
            return None;
        }
        Self::timed_player(context)?.offset_to(Self::timed_target(enemy)?, frames)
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
    /// Preserve the measured bottom center, including horizontal lean away
    /// from the defender's root, relative to the projected attacker's pose.
    pub(crate) fn body_origin_at(
        self, depth: f32, target: Self, body: super::projectile_geometry::BodyBounds, frames: f32,
    ) -> Option<[f32; 3]> {
        let [x, y] = self.offset_to(target, frames)?;
        let origin = [
            x + (body.origin[0] - target.position[0]),
            y + (body.origin[1] - target.position[1]),
            body.origin[2] - depth,
        ];
        origin.iter().all(|v| v.is_finite()).then_some(origin)
    }

    /// Sweep one copied, root-relative capsule only through the interval
    /// represented by its sample. Preserve both air speeds at activation.
    pub(crate) fn strike_contact(
        self, depth: f32, enemy: Self, body: super::projectile_geometry::BodyBounds,
        mut hit: super::projectile_geometry::Hitbox, start: f32, duration: f32,
    ) -> Option<f32> {
        let origin = self.body_origin_at(depth, enemy, body, start)?;
        let velocity_at = |motion: Self| {
            let [x, y] = motion.velocity;
            let y = motion.air.map_or(y, |a| (y - a.gravity * start).max(y.min(-a.terminal_speed)));
            [x, y]
        };
        hit.velocity = velocity_at(self);
        let offset = super::projectile_geometry::body_contact(
            hit, origin, velocity_at(enemy), body.dimensions, duration, [enemy.air, self.air],
        )?;
        // The first inactive instant belongs to the next sample.
        (duration == 0. || offset < duration).then_some(start + offset)
    }

    /// Signed center offset, horizontal separation and vertical overlap
    /// of two measured bodies at the same simulation time.
    pub(crate) fn body_gap(
        self, own: super::projectile_geometry::BodyBounds, depth: f32,
        enemy: Self, body: super::projectile_geometry::BodyBounds, time: f32,
    ) -> Option<[f32; 3]> {
        if !depth.is_finite()
            || !own.dimensions.into_iter().chain(body.dimensions).all(|n| n.is_finite() && n > 0.)
            || !own.origin.into_iter().chain(body.origin).all(f32::is_finite)
            || (own.origin[2] - body.origin[2]).abs() > own.dimensions[2] + body.dimensions[2]
            || (depth - own.origin[2]).abs() > own.dimensions[2]
        { return None; }
        let [x, y] = self.offset_to(enemy, time)?;
        let dx = x + (body.origin[0] - enemy.position[0]) - (own.origin[0] - self.position[0]);
        let dy = y + (body.origin[1] - enemy.position[1]) - (own.origin[1] - self.position[1]);
        let gap = dx.abs() - own.dimensions[0] - body.dimensions[0];
        let overlap = (dy + body.dimensions[1]).min(own.dimensions[1]) - dy.max(0.);
        Some([dx, gap, overlap])
    }

    /// Before a move has live geometry, project the measured bodies through
    /// its active interval. A known grab reach starts at the root. Otherwise
    /// allow one extra attacker half-width beyond touching on the aimed side.
    pub(crate) fn startup_contact(
        self,
        (own, depth): (super::projectile_geometry::BodyBounds, f32),
        (enemy, body): (Self, super::projectile_geometry::BodyBounds),
        direction: f32,
        reach: Option<f32>,
        [start, stop]: [f32; 2],
    ) -> Option<f32> {
        // Reuse the measured dimension, depth and motion validation.
        self.body_gap(own, depth, enemy, body, start)?;
        let (anchor, limit) = match reach {
            Some(range) if range.is_finite() && range > 0. => (self.position[0], range),
            Some(_) => return None,
            None => (own.origin[0], 2. * own.dimensions[0] + body.dimensions[0]),
        };
        let horizontal = match direction {
            1. => [0., limit],
            -1. => [-limit, 0.],
            0. => [-limit, limit],
            _ => return None,
        };
        let vertical = [(-body.dimensions[1]).next_up(), own.dimensions[1].next_down()];
        let attacker = Self { position: [anchor, own.origin[1]], ..self };
        let defender = Self { position: [body.origin[0], body.origin[1]], ..enemy };
        attacker.entry(defender, [horizontal, vertical], start, stop)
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

    pub(crate) fn entry(self, enemy: Self, bounds: [[f32; 2]; 2], start: f32, stop: f32) -> Option<f32> {
        if self.air.is_none() && enemy.air.is_none() {
            if !valid_window(bounds, start, stop) {
                return None;
            }
            // Grounded motion only needs the intersection of two linear time intervals.
            let mut window = [f64::from(start), f64::from(stop)];
            self.offset_to(enemy, start)?;
            for (axis, limits) in bounds.into_iter().enumerate() {
                let position = f64::from(enemy.position[axis]) - f64::from(self.position[axis]);
                let speed = f64::from(enemy.velocity[axis]) - f64::from(self.velocity[axis]);
                window = clip_axis(window, [position; 2], limits.map(f64::from), speed)?;
            }
            return Some(window[0] as f32);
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
        let mut phases = [f64::from(start), f64::from(stop), 0., 0.];
        let mut phase_count = 2;
        let mut vertical_curve = |motion: Self| {
            let speed = f64::from(motion.velocity[1]);
            let fall = motion.air.map(|air| {
                let gravity = f64::from(air.gravity);
                let terminal = f64::from(air.terminal_speed).max(-speed);
                let time = ((speed + terminal) / gravity).max(0.);
                if time > f64::from(start) && time < f64::from(stop) {
                    phases[phase_count] = time;
                    phase_count += 1;
                }
                (gravity, terminal, time)
            });
            move |frame: f64| match fall {
                Some((gravity, terminal, time)) if frame >= time => {
                    [speed * time - 0.5 * gravity * time * time + terminal * time, -terminal, 0.]
                }
                Some((gravity, ..)) => [0., speed, -0.5 * gravity],
                None => [0., speed, 0.],
            }
        };
        let own_curve = vertical_curve(self);
        let target_curve = vertical_curve(enemy);
        phases[..phase_count].sort_unstable_by(f64::total_cmp);
        for phase in phases[..phase_count].windows(2) {
            let middle = (phase[0] + phase[1]) * 0.5;
            let own = own_curve(middle);
            let target = target_curve(middle);
            let curves = [
                [
                    f64::from(enemy.position[0]) - f64::from(self.position[0]),
                    f64::from(enemy.velocity[0]) - f64::from(self.velocity[0]),
                    0.,
                ],
                [
                    f64::from(enemy.position[1]) - f64::from(self.position[1]) + target[0] - own[0],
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
        && bounds.iter().all(|[low, high]| low.is_finite() && high.is_finite() && low <= high)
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
            assert!(Motion::timed_target(&target).is_none());
        }
    }

    #[test]
    fn contact_tracks_both_terminal_speeds_and_measured_fast_fall() {
        let player = Motion { position: [0., 0.], velocity: [1., 0.], air: AirPhysics::new(0.5, 1.) };
        let mut target = Motion { position: [0., 6.], velocity: [1., 0.], air: AirPhysics::new(1., 3.) };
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
        let player = Motion { position: [0.; 2], velocity: [2., 0.], air: None };
        let mut target = Motion { position: [2., 0.], velocity: [-2., 0.], air: None };
        let bounds = [[-0.5, 0.5]; 2];
        assert_eq!(player.entry(target, bounds, 0., 1.), Some(0.375));
        target.velocity[0] = f32::NAN;
        assert_eq!(player.entry(target, bounds, 0., 1.), None);
    }
}
