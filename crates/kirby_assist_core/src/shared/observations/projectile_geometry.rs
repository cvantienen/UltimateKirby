//! Translating capsules against measured hurtbox bounds or a scaled fallback.
use super::gameplay::AirPhysics;

/// Scale root-relative body dimensions, leaving world-space limits unchanged.
pub(crate) fn scaled_body_dimensions(dimensions: [f32; 3], scale: f32) -> Option<[f32; 3]> {
    if !(0.01..=10.).contains(&scale) {
        return None;
    }
    let scaled = dimensions.map(|value| value * scale);
    scaled.into_iter().all(|value| value.is_finite() && value > 0.).then_some(scaled)
}

/// Bottom center and [half width, height, half depth] in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyBounds {
    pub origin: [f32; 3],
    pub dimensions: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Measured(BodyBounds),
    Unsupported,
    Inactive,
    Unknown,
}

impl Body {
    pub fn resolve(self, origin: [f32; 3], dimensions: [f32; 3]) -> Option<BodyBounds> {
        match self {
            Self::Measured(bounds) => Some(bounds),
            Self::Unsupported => Some(BodyBounds { origin, dimensions }),
            Self::Inactive | Self::Unknown => None,
        }
    }
}

/// World-space hitbox geometry shared by attack and projectile threat checks.
#[derive(Clone, Copy, Debug)]
pub struct Hitbox {
    /// First endpoint of the world-space hitbox segment.
    pub start: [f32; 3],
    /// Second endpoint of the world-space hitbox segment.
    pub end: [f32; 3],
    /// Hitbox radius in world units.
    pub radius: f32,
    /// Source world velocity in units/game frame; the sweep subtracts defender velocity.
    pub velocity: [f32; 2],
}


/// World coordinates supplied by native joint transforms; radius remains unscaled.
#[derive(Clone, Copy, Debug)]
pub struct NativeAttackWorldFacts {
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub unscaled_radius: f32,
    pub scale: f32,
    pub velocity: [f32; 2],
}

impl NativeAttackWorldFacts {
    /// Applies the existing radius scaling and validation; performs no game reads.
    pub fn derived_hitbox(self) -> Option<Hitbox> {
        let radius = self.unscaled_radius * self.scale;
        (self.start.iter().chain(self.end.iter()).chain(self.velocity.iter()).all(|v| v.is_finite())
            && self.unscaled_radius.is_finite() && self.unscaled_radius > 0.
            && self.scale.is_finite() && (0.01..=10.).contains(&self.scale)
            && radius.is_finite() && radius > 0. && radius <= 100.)
            .then_some(Hitbox { start: self.start, end: self.end, radius, velocity: self.velocity })
    }
}

/// Forecasts the copied capsule against the defender's body estimate, using
/// current air kinetics for either fighter when known. Each chord preserves a
/// continuous sweep for fast hits between polls.
pub fn body_contact(
    hit: Hitbox,
    origin: [f32; 3],
    velocity: [f32; 2],
    [half_width, height, half_depth]: [f32; 3],
    horizon: f32,
    air: [Option<AirPhysics>; 2],
) -> Option<f32> {
    if ![half_width, height, half_depth].iter().all(|v| v.is_finite() && *v > 0.)
        || !(0.0..=100.).contains(&hit.radius) || hit.radius == 0.
        || !(0.0..=120.).contains(&horizon)
    {
        return None;
    }
    let [x, y, z] = origin;
    swept_capsule_with_air(
        hit,
        [x - half_width, y, z - half_depth],
        [x + half_width, y + height, z + half_depth],
        velocity, horizon, air,
    )
}

/// The held guard is centered in world space. Expand the attack capsule
/// by the bubble radius, then sweep it against the moving center point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuardBubble {
    pub center: [f32; 3],
    pub radius: f32,
}

impl GuardBubble {
    pub fn contact(self, mut hit: Hitbox, velocity: [f32; 2], horizon: f32,
        air: [Option<AirPhysics>; 2]) -> Option<f32> {
        if !(self.radius > 0. && self.radius <= 100. && hit.radius > 0. && hit.radius <= 100.)
            || !(0.0..=120.).contains(&horizon)
        {
            return None;
        }
        hit.radius += self.radius;
        swept_capsule_with_air(hit, self.center, self.center, velocity, horizon, air)
    }
}

fn swept_capsule_with_air(
    mut hit: Hitbox,
    mut body_lo: [f32; 3],
    mut body_hi: [f32; 3],
    velocity: [f32; 2],
    horizon: f32,
    air: [Option<AirPhysics>; 2],
) -> Option<f32> {
    for air in air.into_iter().flatten() {
        AirPhysics::new(air.gravity, air.terminal_speed)?;
    }
    let [defender, source] = air;
    if (defender.is_none() && source.is_none()) || horizon == 0.
        || defender == source && velocity[1] == hit.velocity[1]
    {
        return swept_capsule_aabb(hit, body_lo, body_hi, velocity, horizon);
    }
    if !(0.0..=120.0).contains(&horizon) {
        return None;
    }
    // Horizontal speed and depth remain fixed. Reject distant capsules before
    // subdividing the vertical path.
    let dx = (hit.velocity[0] - velocity[0]) * horizon;
    if hit.start[0].min(hit.end[0]) + dx.min(0.) - hit.radius > body_hi[0]
        || hit.start[0].max(hit.end[0]) + dx.max(0.) + hit.radius < body_lo[0]
        || hit.start[2].min(hit.end[2]) - hit.radius > body_hi[2]
        || hit.start[2].max(hit.end[2]) + hit.radius < body_lo[2]
    {
        return None;
    }
    let vertical = |kinetics: Option<AirPhysics>, speed, time| {
        kinetics.map_or(speed * time, |a| a.vertical_offset(speed, time))
    };
    let source_velocity = hit.velocity;
    let mut elapsed = 0.;
    while elapsed < horizon {
        let end = (elapsed + 0.5_f32).min(horizon);
        let dt = end - elapsed;
        let defender_y = vertical(defender, velocity[1], end) - vertical(defender, velocity[1], elapsed);
        let source_y = vertical(source, source_velocity[1], end) - vertical(source, source_velocity[1], elapsed);
        hit.velocity[1] = source_y / dt;
        if let Some(contact) = swept_capsule_aabb(hit, body_lo, body_hi, [velocity[0], defender_y / dt], dt) {
            return Some(elapsed + contact);
        }
        for (axis, (defender_delta, source_delta)) in
            [(velocity[0] * dt, source_velocity[0] * dt), (defender_y, source_y)].into_iter().enumerate()
        {
            body_lo[axis] += defender_delta;
            body_hi[axis] += defender_delta;
            hit.start[axis] += source_delta;
            hit.end[axis] += source_delta;
        }
        elapsed = end;
    }
    None
}

/// Earliest contact in [0, horizon], including initial overlap. Uses relative
/// XY translation with fixed depth/orientation; does not predict attack expiry.
/// A bounded numerical narrow phase rejects empty corners of capsule bounds.
pub(crate) fn swept_capsule_aabb(
    hit: Hitbox,
    body_lo: [f32; 3],
    body_hi: [f32; 3],
    velocity: [f32; 2],
    horizon: f32,
) -> Option<f32> {
    if !hit.start.iter().chain(hit.end.iter()).chain(hit.velocity.iter())
        .chain(body_lo.iter()).chain(body_hi.iter()).chain(velocity.iter())
        .chain([&hit.radius, &horizon]).all(|v| v.is_finite())
        || hit.radius <= 0. || horizon < 0.
        || (0..3).any(|i| body_lo[i] > body_hi[i])
    {
        return None;
    }
    let start = hit.start.map(f64::from);
    let end = hit.end.map(f64::from);
    let low = body_lo.map(f64::from);
    let high = body_hi.map(f64::from);
    let radius = f64::from(hit.radius);
    let relative = [
        f64::from(hit.velocity[0]) - f64::from(velocity[0]),
        f64::from(hit.velocity[1]) - f64::from(velocity[1]),
        0.,
    ];
    let mut enter = 0.0_f64;
    let mut leave = f64::from(horizon);
    for axis in 0..3 {
        let lo = start[axis].min(end[axis]) - radius;
        let hi = start[axis].max(end[axis]) + radius;
        let speed = relative[axis];
        if speed == 0. {
            if hi < low[axis] || lo > high[axis] {
                return None;
            }
        } else {
            let a = (low[axis] - hi) / speed;
            let b = (high[axis] - lo) / speed;
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
            if enter > leave {
                return None;
            }
        }
    }
    let distance = |time: f64| {
        let a = std::array::from_fn(|i| start[i] + relative[i] * time);
        let b = std::array::from_fn(|i| end[i] + relative[i] * time);
        segment_box_distance_squared(a, b, low, high)
    };
    // Roundoff tolerance for tangency, not a configurable collision padding.
    let contact = radius * radius * (1. + 1e-12);
    if distance(enter) <= contact {
        return Some(enter as f32);
    }
    if enter == leave || relative == [0.; 3] {
        return None;
    }
    // Squared distance between convex sets under translation is convex.
    // Locate its minimum before bisecting the decreasing side; unlike time
    // sampling, this also finds fast crossings and single-instant tangency.
    let (mut left, mut right) = (enter, leave);
    const GOLDEN: f64 = 0.6180339887498949;
    let mut a = right - GOLDEN * (right - left);
    let mut b = left + GOLDEN * (right - left);
    let (mut da, mut db) = (distance(a), distance(b));
    // Forty golden-section steps preserve tangency precision while reusing
    // one distance per step; 24 bisections then suffice for f32 frame times.
    for _ in 0..40 {
        if da <= db {
            right = b;
            b = a;
            db = da;
            a = right - GOLDEN * (right - left);
            da = distance(a);
        } else {
            left = a;
            a = b;
            da = db;
            b = left + GOLDEN * (right - left);
            db = distance(b);
        }
    }
    let mut first = (left + right) * 0.5;
    if distance(leave) < distance(first) {
        first = leave;
    }
    if distance(first) > contact {
        return None;
    }
    for _ in 0..24 {
        let middle = (enter + first) * 0.5;
        if distance(middle) <= contact {
            first = middle;
        } else {
            enter = middle;
        }
    }
    Some(first as f32)
}

fn segment_box_distance_squared(start: [f64; 3], end: [f64; 3], low: [f64; 3], high: [f64; 3]) -> f64 {
    let delta: [f64; 3] = std::array::from_fn(|i| end[i] - start[i]);
    if low == high {
        let mut dot = 0.;
        let mut length = 0.;
        for i in 0..3 {
            dot += (low[i] - start[i]) * delta[i];
            length += delta[i] * delta[i];
        }
        let t = if length > 0. { (dot / length).clamp(0., 1.) } else { 0. };
        return (0..3).map(|i| (start[i] + t * delta[i] - low[i]).powi(2)).sum();
    }
    let mut cuts = [0.; 8];
    cuts[1] = 1.;
    let mut count = 2;
    for axis in 0..3 {
        if delta[axis] != 0. {
            for bound in [low[axis], high[axis]] {
                let u = (bound - start[axis]) / delta[axis];
                if u > 0. && u < 1. {
                    cuts[count] = u;
                    count += 1;
                }
            }
        }
    }
    cuts[..count].sort_unstable_by(f64::total_cmp);
    let mut best = f64::INFINITY;
    // Between slab crossings the squared point/box distance is quadratic
    // in the segment parameter; minimize it exactly on each interval.
    for interval in cuts[..count].windows(2) {
        let midpoint = (interval[0] + interval[1]) * 0.5;
        let (mut quadratic, mut linear) = (0., 0.);
        for axis in 0..3 {
            let p = start[axis] + delta[axis] * midpoint;
            let bound = p.clamp(low[axis], high[axis]);
            if p != bound {
                quadratic += delta[axis] * delta[axis];
                linear += delta[axis] * (start[axis] - bound);
            }
        }
        let u = if quadratic > 0. { (-linear / quadratic).clamp(interval[0], interval[1]) } else { midpoint };
        let mut squared = 0.;
        for axis in 0..3 {
            let p = start[axis] + delta[axis] * u;
            let d = p - p.clamp(low[axis], high[axis]);
            squared += d * d;
        }
        best = best.min(squared);
    }
    best
}

#[cfg(test)]
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/unit/observations_projectile_geometry.rs"));
