//! Read-only threat forecasting for the input-only counter.
use super::{Config, Threat};

/// Best-effort catalog startup estimate when no live hitbox exists yet.
/// Root positions cannot establish the exact reach of a future disjoint.
pub fn predicted_attack(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    enemy_position: [f32; 3],
    enemy_velocity: [f32; 2],
    kind: i32,
    id: u32,
    motion: u64,
    status: i32,
    frame: f32,
    rate: f32,
) -> Option<Threat> {
    if !origin
        .iter()
        .chain(enemy_position.iter())
        .chain(own_velocity.iter())
        .chain(enemy_velocity.iter())
        .all(|v| v.is_finite())
        || !frame.is_finite()
        || frame < 0.0
        || !rate.is_finite()
        || rate <= 0.0
        || !(melee_status(status)
            || status >= crate::fighters::native_states::status::SPECIAL_N
                && !crate::fighters::native_states::fighter_sequence_interrupted(kind, status))
        || !config.valid()
    {
        return None;
    }
    let move_data = crate::fighters::fighter_data::fighter(kind)?.move_for_motion(motion)?;
    if !move_data.has_damage_data()
        || move_data
            .active
            .iter()
            .any(|window| frame >= f32::from(window.first) && frame < f32::from(window.last) + 1.0)
    {
        return None;
    }
    // Missing live geometry during an active window is not startup evidence.
    // Only forecast a future window, screening contact throughout that window.
    let in_frames = move_data
        .active
        .iter()
        .filter(|window| frame < f32::from(window.first))
        .filter_map(|window| {
            let first = (f32::from(window.first) - frame) / rate;
            // Catalog startup has no observed collision yet. Reserve the
            // full early margin for measured hits, not a future root overlap.
            if first > config.activation() + config.margin.min(1.) {
                return None;
            }
            let last = ((f32::from(window.last) + 1.0 - frame) / rate).min(config.horizon());
            root_contact(
                config,
                origin,
                own_velocity,
                enemy_position,
                enemy_velocity,
                first,
                last,
                12.0,
                6.0,
            )
        })
        .min_by(|a, b| a.total_cmp(b))?;
    Some(Threat {
        id,
        motion,
        status,
        frame,
        in_frames,
    })
}

/// Select the earliest usable contact without letting unknown animation
/// metadata from an unrelated source erase a validated threat.
pub fn prefer_incoming(config: Config, best: Option<Threat>, candidate: Threat) -> Option<Threat> {
    if !config.valid()
        || candidate.motion == 0
        || !candidate.frame.is_finite()
        || candidate.frame < 0.0
        || !candidate.in_frames.is_finite()
        || !(0.0..=config.horizon()).contains(&candidate.in_frames)
    {
        return best;
    }
    if best.is_none_or(|old| candidate.in_frames < old.in_frames) {
        Some(candidate)
    } else {
        best
    }
}

/// Projectile attack generations, not optional native animations, identify a shot.
pub fn projectile_threat(
    source: crate::fighters::game_and_watch::ProjectileKey,
    in_frames: f32,
) -> Threat {
    Threat {
        id: source.id,
        motion: (1u64 << 63) | u64::from(source.generation),
        status: 0,
        frame: 0.0,
        in_frames,
    }
}

/// Root-space startup screening only. Live hitboxes must instead be checked
/// against their actual world-space geometry, including long disjoints.
pub fn nearby_attacker(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    enemy_position: [f32; 3],
    enemy_velocity: [f32; 2],
) -> bool {
    config.valid()
        && origin
            .iter()
            .chain(enemy_position.iter())
            .chain(own_velocity.iter())
            .chain(enemy_velocity.iter())
            .all(|v| v.is_finite())
        && root_contact(
            config,
            origin,
            own_velocity,
            enemy_position,
            enemy_velocity,
            0.0,
            config.horizon(),
            18.0,
            12.0,
        )
        .is_some()
}

// Root-space screening is only a broad phase, never verified hitbox reach.
fn root_contact(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    enemy_position: [f32; 3],
    enemy_velocity: [f32; 2],
    first: f32,
    last: f32,
    horizontal_margin: f32,
    vertical_margin: f32,
) -> Option<f32> {
    if first > last || (enemy_position[2] - origin[2]).abs() > config.half_depth + 4.0 {
        return None;
    }
    let mut enter = f64::from(first);
    let mut leave = f64::from(last);
    for (axis, low, high) in [
        (
            0,
            -config.half_width - horizontal_margin,
            config.half_width + horizontal_margin,
        ),
        (1, -vertical_margin, config.height + vertical_margin),
    ] {
        let position = f64::from(enemy_position[axis]) - f64::from(origin[axis]);
        let speed = f64::from(enemy_velocity[axis]) - f64::from(own_velocity[axis]);
        if speed == 0.0 {
            if position < f64::from(low) || position > f64::from(high) {
                return None;
            }
        } else {
            let first = (f64::from(low) - position) / speed;
            let last = (f64::from(high) - position) / speed;
            enter = enter.max(first.min(last));
            leave = leave.min(first.max(last));
            if enter > leave {
                return None;
            }
        }
    }
    Some(enter as f32)
}

/// A disjoint hitbox can reach the defender even if the attacking fighter's
/// root is too far away for startup-only prediction.
pub fn attacker_relevant(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    enemy_position: [f32; 3],
    enemy_velocity: [f32; 2],
    has_active_hitbox: bool,
) -> bool {
    config.valid()
        && origin
        .iter()
        .chain(own_velocity.iter())
        .chain(enemy_position.iter())
        .chain(enemy_velocity.iter())
        .all(|v| v.is_finite())
        && (has_active_hitbox
            || nearby_attacker(config, origin, own_velocity, enemy_position, enemy_velocity))
}

/// Estimated lifetime within the current catalog window, never the next hit.
/// This bounds a live-geometry forecast; it is not native per-slot expiry.
pub fn active_remaining(kind: i32, motion: u64, frame: f32, rate: f32) -> Option<f32> {
    active_window(kind, motion, frame, rate, false).map(|window| window.remaining)
}

/// An estimate for geometry that is already active in the native observation.
/// Some catalog windows are one-based, so a slot can activate one motion
/// frame before the listed start. Prefer an exact window when both are valid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveWindow {
    pub remaining: f32,
    pub earlier_than_catalog: bool,
}

pub fn observed_active_window(kind: i32, motion: u64, frame: f32, rate: f32) -> Option<ActiveWindow> {
    active_window(kind, motion, frame, rate, true)
}

fn active_window(
    kind: i32,
    motion: u64,
    frame: f32,
    rate: f32,
    observed_active: bool,
) -> Option<ActiveWindow> {
    if !crate::shared::timing::clock_known(motion, frame, rate) {
        return None;
    }
    let data = crate::fighters::fighter_data::fighter(kind)?.move_for_motion(motion)?;
    if !data.has_damage_data() {
        return None;
    }
    let window_at = |frame, earlier_than_catalog| {
        data.active
            .iter()
            .find(|window| frame >= f32::from(window.first) && frame < f32::from(window.last) + 1.0)
            .map(|window| ActiveWindow {
                remaining: (f32::from(window.last) + 1.0 - frame) / rate,
                earlier_than_catalog,
            })
    };
    window_at(frame, false).or_else(|| {
        if observed_active { window_at(frame + 1.0, true) } else { None }
    })
}

/// Forecast observed geometry even when the catalog lacks an active lifetime.
pub fn forecast_horizon(config: Config, remaining: Option<f32>) -> f32 {
    remaining
        .filter(|n| n.is_finite() && *n >= 0.)
        .unwrap_or(config.horizon())
        .min(config.horizon())
}

/// Bound forecasts when a native hitbox appears one frame ahead of the catalog.
/// Ganondorf's down tilt starts at native motion frame 9, catalog frame 10.
/// A short window inferred this way can still prove current overlap.
pub fn observed_melee_horizon(
    config: Config,
    kind: i32,
    motion: u64,
    frame: f32,
    rate: f32,
    stopped: bool,
) -> f32 {
    if stopped {
        return config.horizon();
    }
    let window = observed_active_window(kind, motion, frame, rate);
    if window.is_some_and(|window| {
        window.earlier_than_catalog && window.remaining < config.activation()
    }) {
        return 0.0;
    }
    forecast_horizon(config, window.map(|window| window.remaining))
}

/// Fighter-owned normal and recovery attacks establish a melee source without
/// unverified capability bytes. Specials/articles need separate ownership evidence.
pub fn melee_status(status: i32) -> bool {
    use crate::fighters::native_states::status;
    (status::ATTACK..=status::ATTACK_AIR).contains(&status)
        || matches!(status, status::DOWN_STAND_ATTACK | status::CLIFF_ATTACK)
}

/// Unknown active lifetimes prove current contact only, not future contact.
pub fn contact_horizon(remaining: Option<f32>, stopped: bool) -> f32 {
    if stopped {
        0.0
    } else {
        remaining
            .filter(|n| n.is_finite() && *n >= 0.0)
            .unwrap_or(0.0)
    }
}

/// Check live melee geometry when the counter becomes active, not just while it is starting.
pub fn active_melee_threat(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    hitbox: crate::policies::autopilot_guard::Hitbox,
) -> bool {
    active_melee_contact(config, origin, own_velocity, hitbox, config.horizon())
        .is_some_and(|contact| contact >= config.activation())
}

/// Earliest estimated contact with the configured body envelope. The current
/// active window bounds translation; future pose changes remain unknown.
pub fn active_melee_contact(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    hitbox: crate::policies::autopilot_guard::Hitbox,
    remaining: f32,
) -> Option<f32> {
    if !config.valid() || !remaining.is_finite() || remaining < 0.0 {
        return None;
    }
    crate::shared::observations::projectile_geometry::swept_capsule_aabb(
        hitbox,
        [
            origin[0] - config.half_width,
            origin[1],
            origin[2] - config.half_depth,
        ],
        [
            origin[0] + config.half_width,
            origin[1] + config.height,
            origin[2] + config.half_depth,
        ],
        own_velocity,
        remaining.min(config.horizon()),
    )
}

/// Sweeps each half-frame of the defender's falling path against the translated
/// live capsule. This estimates current motion, not future attack poses or landings.
/// Observed fast-fall speed is never slowed to the ordinary terminal speed.
pub fn incoming_contact(
    config: Config,
    mut origin: [f32; 3],
    mut velocity: [f32; 2],
    mut hitbox: crate::policies::autopilot_guard::Hitbox,
    remaining: f32,
    air: Option<crate::shared::observations::gameplay::AirPhysics>,
) -> Option<f32> {
    let Some(air) = air else {
        return active_melee_contact(config, origin, velocity, hitbox, remaining);
    };
    let air =
        crate::shared::observations::gameplay::AirPhysics::new(air.gravity, air.terminal_speed)?;
    if !config.valid()
        || !remaining.is_finite()
        || remaining < 0.0
        || !origin.iter().chain(velocity.iter()).all(|v| v.is_finite())
    {
        return None;
    }
    let horizon = remaining.min(config.horizon());
    let terminal = air.terminal_speed.max(-velocity[1]);
    let mut elapsed = 0.0;
    // Config::valid caps the horizon at 40 frames: at most 80 swept segments.
    loop {
        let dt = (horizon - elapsed).min(0.5);
        let accelerating = dt.min(((velocity[1] + terminal) / air.gravity).max(0.0));
        let next_y = (velocity[1] - air.gravity * dt).max(-terminal);
        let displacement_y = velocity[1] * accelerating
            - 0.5 * air.gravity * accelerating * accelerating
            - terminal * (dt - accelerating);
        let segment_velocity = [
            velocity[0],
            if dt > 0.0 {
                displacement_y / dt
            } else {
                velocity[1]
            },
        ];
        if let Some(contact) = active_melee_contact(config, origin, segment_velocity, hitbox, dt) {
            return Some(elapsed + contact);
        }
        if elapsed + dt >= horizon {
            return None;
        }
        for axis in 0..2 {
            origin[axis] += segment_velocity[axis] * dt;
            hitbox.start[axis] += hitbox.velocity[axis] * dt;
            hitbox.end[axis] += hitbox.velocity[axis] * dt;
        }
        velocity[1] = next_y;
        elapsed += dt;
    }
}

/// Projectiles must have a positively identified nearby owner, independently of
/// their own contact geometry. Melee disjoints do not use this distance gate.
pub fn projectile_owner_near(origin: [f32; 3], owner: [f32; 3], half_depth: f32) -> bool {
    origin.iter().chain(owner.iter()).all(|v| v.is_finite())
        && half_depth.is_finite()
        && half_depth > 0.0
        && (owner[0] - origin[0]).abs() <= 40.0
        && (owner[1] - origin[1]).abs() <= 40.0
        && (owner[2] - origin[2]).abs() <= half_depth + 4.0
}
