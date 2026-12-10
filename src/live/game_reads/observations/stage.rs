//! Native stage and movement parameter queries.
use super::*;

// Fighter instance parameters are read only while ledge assist is observing.
// Missing/invalid keys stay None; no character-wide gravity constants are invented.
/// Reads native vertical air parameters and validates them through `AirPhysics`.
/// # Safety
/// `object` must be a live native fighter object.
pub(in super::super) unsafe fn native_air_physics(
    object: *mut game::Object,
) -> Option<kirby_assist_core::shared::observations::gameplay::AirPhysics> {
    kirby_assist_core::shared::observations::gameplay::AirPhysics::new(
        game::param_float(object, super::super::native_params::PARAM_AIR_ACCEL_Y, 0),
        game::param_float(object, super::super::native_params::PARAM_AIR_SPEED_Y_STABLE, 0),
    )
}

// Sample support along each possible ground move. Probe a short swept
// lookahead, including current momentum, to stop walking across a visible edge.
// This is intentionally conservative on sloped/moving/passable platforms.
/// Sweeps the fighter's candidate ground movement using native floor probes.
/// # Safety
/// `object` must be live and valid for the duration of the native probes.
pub(in super::super) unsafe fn ground_support(
    object: *mut game::Object,
    position: [f32; 2],
    vx: f32,
) -> [bool; 2] {
    // A partially initialized/reset pose must never reach native collision rays.
    if !position
        .iter()
        .chain(std::iter::once(&vx))
        .all(|value| value.is_finite())
    {
        return [false; 2];
    }
    let distance = (vx.abs() * 4.0 + 4.0).clamp(4.0, 16.0);
    [-1.0, 1.0].map(|direction| {
        [1.5, distance].iter().all(|step| {
            let origin = game::Vector2 {
                x: position[0] + direction * step,
                y: position[1] + 2.0,
            };
            let delta = game::Vector2 { x: 0.0, y: -6.0 };
            game::ray_check(object, &origin, &delta, true) != 0
        })
    })
}

// Reuse callback-discovered IDs; never enumerate a roster from the mapper.
