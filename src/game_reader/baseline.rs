//! Always-collected fighter facts; expensive geometry and readiness stay separate.
use super::{
    native as game,
    sampling::{FighterSample, Source},
};
use kirby_assist_core::fighters::native_states::{self, status, work_ids};

macro_rules! read {
    ($name:ident, $($args:expr),* $(,)?) => {{
        super::cached::count(stringify!($name), false);
        game::$name($($args),*)
    }};
}

pub struct NativeSource;
impl Source for NativeSource {
    fn fighter(&mut self, id: u32) -> Option<FighterSample> {
        unsafe { collect(id) }
    }
}

unsafe fn collect(id: u32) -> Option<FighterSample> {
    if id >> 28 != 0 || !game::is_active(id) {
        return None;
    }
    let object = game::module_accessor(id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
        return None;
    }
    let status = read!(status_kind, object);
    if matches!(status, status::DEAD | status::REBIRTH | status::STANDBY)
        || (status::ENTRY..=status::LOSE).contains(&status)
    {
        return None;
    }
    let stopped = read!(is_stop, object);
    let damage_stop = stopped && read!(is_damage_stop, object);
    let damage_status = (status::DAMAGE..=status::DAMAGE_FALL).contains(&status);
    let capture_links = [read!(is_link, object, 0), read!(is_link, object, 2)];
    let f = FighterSample {
        id,
        kind: read!(fighter_kind, id),
        team: read!(team, object),
        status,
        previous_status: read!(previous_status, object, 0),
        situation: read!(situation_kind, object),
        motion: read!(motion_kind, object),
        frame: read!(motion_frame, object),
        rate: read!(motion_rate, object),
        position: [read!(pos_x, object), read!(pos_y, object)],
        facing: read!(facing, object),
        velocity: [
            read!(speed_x, object, game::ALL_KINETIC_ENERGY_RESERVES),
            read!(speed_y, object, game::ALL_KINETIC_ENERGY_RESERVES),
        ],
        damage: read!(damage_percent, object, 0),
        stopped,
        damage_stop,
        capture: capture_links.iter().any(|v| *v),
        capture_links,
        hitstop: damage_stop.then(|| read!(hitstop_remaining, object)),
        reaction: damage_status.then(|| {
            read!(
                work_float,
                object,
                work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,
            )
        }),
        shield_stun: (status == native_states::GUARD_DAMAGE).then(|| {
            read!(
                work_int,
                object,
                work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
            )
        }),
    };
    if !game::is_active(id)
        || game::module_accessor(id) != object
        || game::battle_object_id(object) != id
    {
        return None;
    }
    if !f
        .position
        .iter()
        .chain(f.velocity.iter())
        .chain([&f.frame, &f.rate, &f.facing, &f.damage])
        .all(|v| v.is_finite())
    {
        return None;
    }
    Some(FighterSample {
        reaction: f.reaction.filter(|v| v.is_finite() && *v >= 0.0),
        ..f
    })
}
