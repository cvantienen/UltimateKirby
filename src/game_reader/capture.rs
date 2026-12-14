//! Fixed game-thread acquisition profile, independent of assistance enablement.
//! Parameterized forecasts remain in the bounded capture transaction; evaluation
//! cannot initiate native reads.
use super::{cached, native, queries, sampling::MatchSample};

unsafe fn capture_floor(object: *mut native::Object, position: [f32; 2], vx: f32) {
    if !position
        .iter()
        .chain(std::iter::once(&vx))
        .all(|v| v.is_finite())
    {
        return;
    }
    let distance = (vx.abs() * 4. + 4.).clamp(4., 16.);
    for direction in [-1., 1.] {
        for step in [1.5, distance] {
            let origin = native::Vector2 {
                x: position[0] + direction * step,
                y: position[1] + 2.,
            };
            let delta = native::Vector2 { x: 0., y: -6. };
            queries::ray_check(object, &origin, &delta, true);
            if !cached::complete() {
                return;
            }
        }
    }
}

/// Captures supported common auxiliary facts once per selected-controller lease.
/// Missing or invalid fighter data never expands into an unvalidated native read.
/// # Safety
/// Must run inside the synchronous mapper's current sample lease.
pub(crate) unsafe fn common(sample: MatchSample) {
    use kirby_assist_core::fighters::native_states::{status, work_ids};
    for fighter in sample.fighters.into_iter().flatten() {
        if !cached::complete() {
            return;
        }
        if matches!(
            fighter.status,
            status::DEAD | status::REBIRTH | status::STANDBY
        ) || (status::ENTRY..=status::LOSE).contains(&fighter.status)
        {
            continue;
        }
        let object = native::module_accessor(fighter.id);
        if queries::admitted_object(object) != Some(fighter.id) {
            cached::unavailable();
            return;
        }
        queries::clatter_time(object, 0);
        queries::hit_status(object, 0);
        queries::cancel_enabled(object);
        if fighter.motion != 0 {
            queries::cancel_frame(object, fighter.motion, false);
            queries::normal_hit_frame(object, fighter.motion, false);
        }
        // Parameters are captured only where the native movement model uses them.
        if fighter.situation == kirby_assist_core::fighters::native_states::situation::GROUND {
            queries::param_float(object, 0x0c8cc9db76, 0);
        } else if fighter.situation == kirby_assist_core::fighters::native_states::situation::AIR {
            for parameter in [0xba18057d9, 0x12ec5626fe] {
                queries::param_float(object, parameter, 0);
            }
        }
        if fighter.situation == kirby_assist_core::fighters::native_states::situation::GROUND {
            capture_floor(object, fighter.position, fighter.velocity[0]);
        }
        for button in [0x3, 0x10] {
            queries::check_button_on(object, button);
        }
        if (status::DAMAGE..=status::DAMAGE_FALL).contains(&fighter.status) {
            queries::work_float(
                object,
                work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X,
            );
            queries::work_float(
                object,
                work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y,
            );
            queries::work_float(
                object,
                work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,
            );
            queries::work_int(
                object,
                work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID,
            );
        }
        for link in [0, 2] {
            if queries::is_link(object, link) {
                queries::link_node_object_id(object, link);
            }
        }
        if !cached::complete() {
            return;
        }
    }
}
