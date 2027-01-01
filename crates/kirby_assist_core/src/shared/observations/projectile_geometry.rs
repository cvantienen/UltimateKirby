//! Swept capsules against measured body bounds and shield geometry.
use super::gameplay::AirPhysics;

pub use game_reader_api::geometry::{Body, BodyBounds, GuardBubble, Hitbox, NativeAttackWorldFacts};

/// Forecasts the copied capsule against the defender's body estimate, using
/// current air kinetics for either fighter when known. Each chord preserves a
/// continuous sweep for fast hits between polls.
pub fn body_contact(
    hit: Hitbox,
    origin: [f32; 3],
    velocity: [f32; 2],
    dimensions: [f32; 3],
    horizon: f32,
    air: [Option<AirPhysics>; 2],
) -> Option<f32> {
    moving_body_contact(hit, BodyBounds { origin, dimensions }, velocity, horizon, air, None)
}

pub fn moving_body_contact(
    hit: Hitbox, body: BodyBounds, velocity: [f32; 2], horizon: f32,
    air: [Option<AirPhysics>; 2], brake: Option<f32>,
) -> Option<f32> {
    let [half_width, height, half_depth] = body.dimensions;
    if ![half_width, height, half_depth].iter().all(|v| v.is_finite() && *v > 0.)
        || !(0.0..=100.).contains(&hit.radius) || hit.radius == 0.
        || !(0.0..=120.).contains(&horizon)
    {
        return None;
    }
    let [x, y, z] = body.origin;
    swept_capsule_with_motion(
        hit,
        [x - half_width, y, z - half_depth],
        [x + half_width, y + height, z + half_depth],
        velocity, horizon, air, brake,
    )
}

pub trait GuardContact {
    fn contact(self, hit: Hitbox, velocity: [f32; 2], horizon: f32,
        air: [Option<AirPhysics>; 2]) -> Option<f32>;
}

impl GuardContact for GuardBubble {
    fn contact(self, mut hit: Hitbox, velocity: [f32; 2], horizon: f32,
        air: [Option<AirPhysics>; 2]) -> Option<f32> {
        if !(self.radius > 0. && self.radius <= 100. && hit.radius > 0. && hit.radius <= 100.)
            || !(0.0..=120.).contains(&horizon)
        {
            return None;
        }
        hit.radius += self.radius;
        swept_capsule_with_motion(hit, self.center, self.center, velocity, horizon, air, None)
    }
}

fn swept_capsule_with_motion(
    mut hit: Hitbox,
    mut body_lo: [f32; 3],
    mut body_hi: [f32; 3],
    velocity: [f32; 2],
    horizon: f32,
    air: [Option<AirPhysics>; 2],
    brake: Option<f32>,
) -> Option<f32> {
    if brake.is_some_and(|b| !(0.001..=3.).contains(&b) || air[0].is_some()) {
        return None;
    }
    for air in air.into_iter().flatten() {
        AirPhysics::new(air.gravity, air.terminal_speed)?;
    }
    let [defender, source] = air;
    if horizon == 0. || brake.is_none() && (defender.is_none() && source.is_none()
        || defender == source && velocity[1] == hit.velocity[1])
    {
        return swept_capsule_aabb(hit, body_lo, body_hi, velocity, horizon);
    }
    // Braking travel lies between continued motion and an immediate stop.
    let dx = (hit.velocity[0] - velocity[0]) * horizon;
    let stopped = if brake.is_some() { hit.velocity[0] * horizon } else { dx };
    if hit.start[0].min(hit.end[0]) + dx.min(stopped).min(0.) - hit.radius > body_hi[0]
        || hit.start[0].max(hit.end[0]) + dx.max(stopped).max(0.) + hit.radius < body_lo[0]
        || hit.start[2].min(hit.end[2]) - hit.radius > body_hi[2]
        || hit.start[2].max(hit.end[2]) + hit.radius < body_lo[2]
    {
        return None;
    }
    let source_velocity = hit.velocity;
    let mut elapsed = 0.;
    while elapsed < horizon {
        let end = (elapsed + 0.5_f32).min(horizon);
        let dt = end - elapsed;
        let vertical_delta = |kinetics: Option<AirPhysics>, speed: f32| {
            let offset = |time| kinetics.map_or(speed * time, |air| air.vertical_offset(speed, time));
            offset(end) - offset(elapsed)
        };
        let defender_x = brake.map_or(velocity[0] * dt, |brake| {
            let offset = |t| super::trajectory::braking_distance(velocity[0], brake, t);
            offset(end) - offset(elapsed)
        });
        let defender_y = vertical_delta(defender, velocity[1]);
        let source_y = vertical_delta(source, source_velocity[1]);
        hit.velocity[1] = source_y / dt;
        if let Some(contact) = swept_capsule_aabb(hit, body_lo, body_hi, [defender_x / dt, defender_y / dt], dt) {
            return Some(elapsed + contact);
        }
        for (axis, (defender_delta, source_delta)) in
            [(defender_x, source_velocity[0] * dt), (defender_y, source_y)].into_iter().enumerate()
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
    let mut window = [0., f64::from(horizon)];
    for axis in 0..3 {
        let min = start[axis].min(end[axis]) - radius;
        let max = start[axis].max(end[axis]) + radius;
        window = super::trajectory::clip_axis(window, [min, max], [low[axis], high[axis]], relative[axis])?;
    }
    let [mut enter, leave] = window;
    let distance = |time: f64| {
        let translate = |point: [f64; 3]| std::array::from_fn(|i| point[i] + relative[i] * time);
        segment_box_distance_squared(translate(start), translate(end), low, high)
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
    let sample = |time| (time, distance(time));
    let mut earlier = sample(right - GOLDEN * (right - left));
    let mut later = sample(left + GOLDEN * (right - left));
    // Forty golden-section steps preserve tangency precision while reusing
    // one distance per step; 24 bisections then suffice for f32 frame times.
    for _ in 0..40 {
        if earlier.1 <= later.1 {
            right = later.0;
            later = earlier;
            earlier = sample(right - GOLDEN * (right - left));
        } else {
            left = earlier.0;
            earlier = later;
            later = sample(left + GOLDEN * (right - left));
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
