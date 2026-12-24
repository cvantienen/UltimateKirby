//! Shared attack forecasting and legacy bridge types.
use crate::fighters::fighter_data;
use crate::shared::timing::AnimationSample;

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Config {
    pub startup: f32,
    pub input_delay: f32,
    pub margin: f32,
    pub half_width: f32,
    pub height: f32,
    pub half_depth: f32,
}
impl Config {
    pub fn activation(self) -> f32 {
        self.startup + self.input_delay
    }
    pub fn horizon(self) -> f32 {
        self.activation() + self.margin
    }
    pub(crate) fn valid(self) -> bool {
        (1.0..=30.0).contains(&self.startup)
            && (0.0..=120.0).contains(&self.input_delay)
            && (0.0..=10.0).contains(&self.margin)
            && self.horizon() <= 40.0
            && [self.half_width, self.height, self.half_depth].iter().all(|n| n.is_finite() && *n > 0.0)
    }
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Context {
    pub kind: i32,
    pub situation: i32,
    /// Verified native airborne damage countdown eligibility, independent of stop.
    pub recovery_input: bool,
    /// Permission for a fresh press; false during native stop.
    pub can_special: bool,
    pub stopped: bool,
    pub animation: AnimationSample,
}

use crate::shared::observations::{gameplay::AirPhysics, projectile_geometry};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Threat {
    pub id: u32,
    pub motion: u64,
    pub status: i32,
    pub frame: f32,
    pub in_frames: f32,
}

/// Legacy callers cannot establish attack geometry from animation clocks and roots.
#[expect(clippy::too_many_arguments, reason = "contact prediction uses the sampled motion and both trajectories")]
pub fn predicted_attack_with_air(
    _config: Config,
    _origin: [f32; 3],
    _own_velocity: [f32; 2],
    _enemy_position: [f32; 3],
    _enemy_velocity: [f32; 2],
    _kind: i32,
    _id: u32,
    _motion: u64,
    _status: i32,
    _frame: f32,
    _rate: f32,
    _air: [Option<AirPhysics>; 2],
) -> Option<Threat> {
    None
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
    if best.is_none_or(|old| (candidate.in_frames, candidate.id) < (old.in_frames, old.id)) {
        Some(candidate)
    } else {
        best
    }
}

/// A live disjoint hitbox need not be near its owner's root.
pub fn attacker_relevant(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    _enemy_position: [f32; 3],
    enemy_velocity: [f32; 2],
    has_active_hitbox: bool,
) -> bool {
    has_active_hitbox && config.valid()
        && origin.iter().chain(&own_velocity).chain(&enemy_velocity).all(|v| v.is_finite())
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
    if !crate::shared::timing::clock_known(motion, frame, rate) {
        return None;
    }
    let data = fighter_data::fighter(kind)?.move_for_motion(motion)?;
    if !data.has_damage_data() {
        return None;
    }
    // Use the original frame for the lifetime even when native geometry
    // is already visible one frame before the catalog says it starts.
    let (window, earlier_than_catalog) = match super::active_span(data, frame) {
        Some(window) => (window, false),
        None => (super::active_span(data, frame + 1.)?, true),
    };
    Some(ActiveWindow {
        remaining: (f32::from(window.last) + 1. - frame) / rate,
        earlier_than_catalog,
    })
}

/// Forecast observed geometry even when the catalog lacks an active lifetime.
pub fn forecast_horizon(config: Config, remaining: Option<f32>) -> f32 {
    remaining.filter(|n| n.is_finite() && *n >= 0.).unwrap_or(config.horizon()).min(config.horizon())
}

/// Bound forecasts when a native hitbox appears one frame ahead of the catalog.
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
    if window.is_some_and(|window| window.earlier_than_catalog && window.remaining < config.activation()) {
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
        remaining.filter(|n| n.is_finite() && *n >= 0.0).unwrap_or(0.0)
    }
}

/// Check live melee geometry at the expected contact time, not just while it is starting.
pub fn active_melee_threat(
    config: Config,
    origin: [f32; 3],
    own_velocity: [f32; 2],
    hitbox: projectile_geometry::Hitbox,
) -> bool {
    incoming_contact_with_air(config, origin, own_velocity, hitbox, config.horizon(), [None; 2])
        .is_some_and(|contact| contact >= config.activation())
}

/// Estimates contact with a live capsule using both fighters' current air kinetics.
pub fn incoming_contact_with_air(
    config: Config,
    origin: [f32; 3],
    velocity: [f32; 2],
    hitbox: projectile_geometry::Hitbox,
    remaining: f32,
    air: [Option<AirPhysics>; 2],
) -> Option<f32> {
    if !config.valid() || !remaining.is_finite() || remaining < 0. {
        return None;
    }
    projectile_geometry::body_contact(
        hitbox,
        origin,
        velocity,
        [config.half_width, config.height, config.half_depth],
        remaining.min(config.horizon()),
        air,
    )
}

#[cfg(test)]
#[path = "../../tests/unit/attack_forecast.rs"]
mod tests;
