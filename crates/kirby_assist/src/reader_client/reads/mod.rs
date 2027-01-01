//! Derive opponent and terrain observations from frame-bound facts.
use crate::game_reader as game;
use game::game_entry_id;
#[cfg(not(test))]
pub(super) use game::local_accessor;
use kirby_assist_core::fighters::kirby::{TripTarget, TripTargets};
use kirby_assist_core::assistance::ledge_trap::{CLIFF_CATCH_MOVE, CLIFF_JUMP3};
use kirby_assist_core::shared::observations::gameplay::{frames_until, MotionTiming, Opponent};
mod opponents;
mod threats;
pub(super) use opponents::{
    combat_targets, grab_targets, nearest_ledge_opponent, posture_opponent, rule_targets,
    spacing_opponent_ranked, tracked_ledge_clock, RuleTargetQuery,
};
pub(super) use threats::{incoming_counter_assessment, incoming_fighter_assessment};
/// Tests axis-aligned absolute X/Y deltas against the supplied bounds.
pub(super) fn within_observation_range(origin: [f32; 2], target: [f32; 2], limits: [f32; 2]) -> bool {
    (target[0] - origin[0]).abs() <= limits[0] && (target[1] - origin[1]).abs() <= limits[1]
}

// Sample support along each possible ground move. Probe a short swept
// lookahead, including current momentum, to stop walking across a visible edge.
// This is intentionally conservative on sloped/moving/passable platforms.
/// Sweeps the fighter's candidate ground movement using native floor probes.
/// # Safety
/// `object` must be live and valid for the duration of the native probes.
pub(super) unsafe fn ground_support(
    object: game::Handle,
    position: [f32; 2],
    vx: f32,
) -> [bool; 2] {
    // A partially initialized/reset pose must never reach native collision rays.
    if !vx.is_finite() || !position.into_iter().all(f32::is_finite) {
        return [false; 2];
    }
    let distance = (vx.abs() * 4.0 + 4.0).clamp(4.0, 16.0);
    [-1., 1.].map(|direction| supported_path(object, position, direction, distance))
}

/// Include the time a queued walk can keep moving before a neutral report
/// arrives. Never issue a walk beyond the bounded native ray budget.
pub(super) unsafe fn spacing_support(
    object: game::Handle, position: [f32; 2], vx: f32, delay: f32,
) -> [bool; 2] {
    if !(0.0..=12.).contains(&delay) || !vx.is_finite() { return [false; 2]; }
    let distance = 4. + vx.abs() * (delay + 1.).max(4.);
    [-1., 1.].map(|direction| supported_path(object, position, direction, distance))
}

/// Check intervening floor too. A second platform may support just the endpoint.
pub(super) unsafe fn supported_path(
    object: game::Handle,
    position: [f32; 2],
    direction: f32,
    distance: f32,
) -> bool {
    if !position.iter().all(|v| v.is_finite())
        || direction.abs() != 1.
        || !(4. ..=16.).contains(&distance)
    {
        return false;
    }
    let intervals = ((distance - 1.5) / 2.).ceil() as u32;
    (0..=intervals).all(|i| {
        let step = 1.5 + (distance - 1.5) * (i as f32 / intervals as f32);
        let origin = game::Vector2 { x: position[0] + direction * step, y: position[1] + 2.0 };
        let delta = game::Vector2 { x: 0.0, y: -6.0 };
        game::ray_check(object, &origin, &delta, true) != 0
    })
}
