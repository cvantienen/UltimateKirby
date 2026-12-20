//! Read-only damage environment observations. Cache copied bounds per hit;
//! refresh at launch-input handoff after SDI, and never retain game pointers.
//! Technical: Converts short-lived native damage-state reads into copied blast
//! zone geometry and optional trajectory estimates.
//! Plain English: This module estimates where a launched fighter may travel without
//! storing game-owned pointers.
use crate::game_reader as game;
use kirby_assist_core::shared::survival::auto_di::BlastZone;
use kirby_assist_core::shared::survival::auto_di::Trajectory;
use kirby_assist_core::shared::survival::{combat_assist::SdiContext, launch_di_window};
/// Cache key containing the object id, damage-stop countdown, and copied blast-zone geometry.
pub(super) type GeometryCache = (u32, u64, Option<BlastZone>);
/// Copied position and blast bounds for SDI safety, independent of launch physics.
pub(super) type SafetyContext = ([f32; 2], BlastZone);
/// Reuses per-hit blast bounds and optionally computes DI trajectory data
/// during the bounded damage-stop observation window.
/// # Safety
/// The object pointer must be valid for the duration of the native reads.
pub(super) unsafe fn observe(
    reads: &super::frame::FrameReads,
    object: *mut game::Object,
    hit: SdiContext,
    cached: Option<GeometryCache>,
    with_trajectory: bool,
) -> (Option<GeometryCache>, Option<SafetyContext>, Option<Trajectory>) {
    let SdiContext { object: object_id, damage_stop, remaining, input_delay, .. } = hit;
    let Some(window) = launch_di_window(input_delay) else {
        return (None, None, None);
    };
    if !damage_stop || remaining > 120 {
        return (None, None, None);
    }
    let position = [reads.pos_x(object), reads.pos_y(object)];
    let previous = cached.filter(|(id, last, blast)| {
        *id == object_id && remaining <= *last && blast.is_some()
            && !(remaining <= window && *last > window)
    });
    let blast = if let Some((_, _, blast)) = previous {
        blast
    } else {
        let z = game::pos_z(object);
        if z.is_finite() {
            BlastZone::observe(position, |p| {
                game::check_dead_area(&game::Vector3 {
                    x: p[0],
                    y: p[1],
                    z,
                })
            })
        } else {
            None
        }
    };
    let geometry = Some((object_id, remaining, blast));
    let safety = blast.filter(|blast| blast.contains(position)).map(|blast| (position, blast));
    if !with_trajectory {
        return (geometry, safety, None);
    }
    let trajectory = blast.and_then(|blast| {
        let launch = reads.damage_launch(object);
        let angle = launch[1].atan2(launch[0]).to_degrees();
        // Native damage-fly-top uses its own gravity/fall-speed parameters.
        // The original upward launch sector selects this mode, before DI.
        let top = launch.iter().all(|v| v.is_finite()) && (70.0..=110.0).contains(&angle);
        let physics = reads.air_physics(object, top)?;
        Some(Trajectory {
            position,
            blast,
            hitstun: game::work_float(
                object,
                kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,
            ),
            gravity: physics.gravity,
            fall_speed: physics.terminal_speed,
        }).filter(|t| t.valid())
    });
    (geometry, safety, trajectory)
}
