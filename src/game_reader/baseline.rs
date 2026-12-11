//! Always-collected fighter facts; expensive geometry and readiness stay separate.
use super::{
    native as game,
    sampling::{AdditionalFighterFacts, FighterSample, JumpCounts, ShieldHealth, Source, OBSERVED_TRANSITIONS},
};
use kirby_assist_core::fighters::native_states::{self, status, work_ids};

macro_rules! read {
    ($name:ident, $($args:expr),* $(,)?) => {{
        super::cached::count(stringify!($name), false);
        game::$name($($args),*)
    }};
}

// Work identifiers and contact masks from pinned skyline-smash lua_const.rs.
const SHIELD_CURRENT: i32 = 0x6;
const SHIELD_MAXIMUM: i32 = 0x8;
const JUMPS_USED: i32 = 0x10000002;
const JUMPS_MAXIMUM: i32 = 0x10000003;
const CONTACT_MASKS: [u32; 4] = [0x8, 0x2, 0x4, 0x1];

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
    // Lifecycle packets carry identity/status only. Unavailable combat scalars
    // are zero, situation is UNAVAILABLE, and optional resource facts are absent.
    if matches!(status, status::DEAD | status::REBIRTH) {
        let kind = read!(fighter_kind, id);
        if !game::is_active(id) || game::module_accessor(id) != object
            || game::battle_object_id(object) != id {
            return None;
        }
        return Some(FighterSample {
            id, kind, status, previous_status: status,
            situation: native_states::situation::UNAVAILABLE,
            team: 0, motion: 0, frame: 0., rate: 0., position: [0.; 2],
            facing: 0., velocity: [0.; 2], damage: 0., stopped: false,
            damage_stop: false, capture: false, capture_links: [false; 2],
            hitstop: None, reaction: None, shield_stun: None,
            additional: AdditionalFighterFacts::default(), stocks: None,
        });
    }
    if status == status::STANDBY || (status::ENTRY..=status::LOSE).contains(&status) {
        return None;
    }
    let stopped = read!(is_stop, object);
    let damage_stop = stopped && read!(is_damage_stop, object);
    let damage_status = (status::DAMAGE..=status::DAMAGE_FALL).contains(&status);
    let capture_links = [read!(is_link, object, 0), read!(is_link, object, 2)];
    let shield_current = read!(work_float, object, SHIELD_CURRENT);
    let shield_maximum = read!(work_float, object, SHIELD_MAXIMUM);
    let jumps_used = read!(work_int, object, JUMPS_USED);
    let jumps_maximum = read!(work_int, object, JUMPS_MAXIMUM);
    let hit_status = read!(whole_hit_status, object, 0);
    let additional = AdditionalFighterFacts {
        shield: (shield_current.is_finite() && shield_maximum.is_finite()
            && shield_current >= 0. && shield_maximum > 0.)
            .then_some(ShieldHealth { current: shield_current, maximum: shield_maximum }),
        jumps: (jumps_used >= 0 && jumps_maximum > 0 && jumps_used <= jumps_maximum)
            .then_some(JumpCounts { used: jumps_used, maximum: jumps_maximum }),
        ground_contact: CONTACT_MASKS.map(|mask| read!(ground_touch, object, mask)),
        hit_status: (0..=3).contains(&hit_status).then_some(hit_status),
        transitions: OBSERVED_TRANSITIONS.map(|term| read!(transition_enabled, object, term)),
    };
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
        additional,
        stocks: None,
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
