//! Always-collected fighter facts; expensive geometry and readiness stay separate.
use super::{
    native as game,
    sampling::{is_lifecycle_status, AdditionalFighterFacts, BattleContext, FighterSample, JumpCounts, ShieldHealth, Source, OBSERVED_TRANSITIONS},
};
use kirby_assist_core::fighters::native_states::{self, status, work_ids};

macro_rules! read {
    ($name:ident, $($args:expr),* $(,)?) => {{
        super::cached::count(stringify!($name), false);
        if matches!(stringify!($name), "ground_touch_position" | "ground_touch_normal" | "ground_touch_material") {
            super::capture_profile::count_additional_read();
        }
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
pub struct CaptureSource {
    capture_surfaces: bool,
    preserve_identity: bool,
}
impl NativeSource {
    pub fn with_surfaces(capture_surfaces: bool) -> CaptureSource {
        CaptureSource { capture_surfaces, preserve_identity: false }
    }

    pub fn for_recording() -> CaptureSource {
        CaptureSource {
            capture_surfaces: super::capture_profile::BATTLE_LOG.surfaces,
            preserve_identity: true,
        }
    }
}
impl Source for NativeSource {
    fn fighter(&mut self, id: u32) -> Option<FighterSample> {
        unsafe { collect(id, super::capture_profile::INDEPENDENT.surfaces, false) }
    }
}
impl Source for CaptureSource {
    fn fighter(&mut self, id: u32) -> Option<FighterSample> {
        unsafe { collect(id, self.capture_surfaces, self.preserve_identity) }
    }
}

unsafe fn collect(id: u32, capture_surfaces: bool, preserve_identity: bool) -> Option<FighterSample> {
    if id >> 28 != 0 || !game::is_active(id) {
        return None;
    }
    let object = game::module_accessor(id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
        return None;
    }
    let status = read!(status_kind, object);
    let same_object = || game::is_active(id) && game::module_accessor(id) == object
        && game::battle_object_id(object) == id;
    let identity_only = || {
        let kind = read!(fighter_kind, id);
        (same_object() && read!(status_kind, object) == status)
            .then(|| FighterSample::identity_only(id, kind, status))
    };
    if status < 0 {
        return None;
    }
    if is_lifecycle_status(status) {
        return if preserve_identity || matches!(status, status::DEAD | status::REBIRTH) {
            identity_only()
        } else {
            None
        };
    }
    let situation = read!(situation_kind, object);
    if situation < 0 {
        return if preserve_identity { identity_only() } else { None };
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
    let ground_contact = CONTACT_MASKS.map(|mask| read!(ground_touch, object, mask));
    let mut additional = AdditionalFighterFacts {
        shield: (shield_current.is_finite() && shield_maximum.is_finite()
            && shield_current >= 0. && shield_maximum > 0.)
            .then_some(ShieldHealth { current: shield_current, maximum: shield_maximum }),
        jumps: (jumps_used >= 0 && jumps_maximum > 0 && jumps_used <= jumps_maximum)
            .then_some(JumpCounts { used: jumps_used, maximum: jumps_maximum }),
        ground_contact,
        hit_status: (0..=3).contains(&hit_status).then_some(hit_status),
        transitions: OBSERVED_TRANSITIONS.map(|term| read!(transition_enabled, object, term)),
        battle: None,
        surfaces: std::array::from_fn(|index| {
            if !capture_surfaces || !ground_contact[index] { return None; }
            let mask = CONTACT_MASKS[index];
            let position = read!(ground_touch_position, object, mask);
            let normal = read!(ground_touch_normal, object, mask);
            let values = [position.x, position.y, normal.x, normal.y];
            values.iter().all(|value| value.is_finite()).then(|| super::sampling::SurfaceContact {
                position: [position.x, position.y], normal: [normal.x, normal.y],
                material: read!(ground_touch_material, object, mask),
            })
        }),
    };
    let position_z = read!(pos_z, object);
    let position = [read!(pos_x, object), read!(pos_y, object)];
    let scale = read!(scale, object);
    let motion_end = read!(motion_end_frame, object);
    let entry_id = read!(game_entry_id, id);
    if position_z.is_finite() && scale.is_finite() && scale > 0.
        && motion_end.is_finite() && motion_end >= 0. && (0..8).contains(&entry_id)
    {
        let capture_targets = [(0, capture_links[0]), (2, capture_links[1])].map(|(link, linked)| {
            if !linked { return None; }
            let target = read!(link_node_object_id, object, link);
            u32::try_from(target).ok().filter(|target| *target >> 28 == 0 && game::is_active(*target))
        });
        let active_attacks = (0..super::capture_profile::ATTACK_CAPACITY).fold(0u16, |mask, slot| {
            mask | (u16::from(read!(attack_active, object, slot, false)) << slot)
        });
        additional.battle = Some(BattleContext {
            entry_id, position_z, scale, motion_end,
            cancel_enabled: read!(cancel_enabled, object),
            passable_ground: read!(passable_ground, object),
            infliction_hit: read!(attack_infliction_now, object, game::COLLISION_KIND_MASK_HIT),
            active_attacks, capture_targets,
            dead_area: {
                let point = game::Vector3 {
                    x: position[0], y: position[1], z: position_z,
                };
                if !point.x.is_finite() || !point.y.is_finite() {
                    return if preserve_identity { identity_only() } else { None };
                }
                read!(check_dead_area, &point)
            },
        });
    }
    let f = FighterSample {
        id,
        kind: read!(fighter_kind, id),
        team: read!(team, object),
        status,
        previous_status: read!(previous_status, object, 0),
        situation,
        motion: read!(motion_kind, object),
        frame: read!(motion_frame, object),
        rate: read!(motion_rate, object),
        position,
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
        hitstop: (damage_stop || (preserve_identity && stopped)).then(|| read!(hitstop_remaining, object)),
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
    if !same_object() || read!(status_kind, object) != status {
        return None;
    }
    if !f
        .position
        .iter()
        .chain(f.velocity.iter())
        .chain([&f.frame, &f.rate, &f.facing, &f.damage])
        .all(|v| v.is_finite())
    {
        return if preserve_identity {
            Some(FighterSample::identity_only(f.id, f.kind, f.status))
        } else {
            None
        };
    }
    Some(FighterSample {
        reaction: f.reaction.filter(|v| v.is_finite() && *v >= 0.0),
        ..f
    })
}

/// Recorder only. Equal motion frames alone cannot establish simulation identity.
pub(crate) unsafe fn recording_timing_matches(f: &FighterSample) -> bool {
    if !game::is_active(f.id) { return false; }
    let object = game::module_accessor(f.id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != f.id
        || game::status_kind(object) != f.status || game::fighter_kind(f.id) != f.kind {
        return false;
    }
    if !f.has_combat_state() { return true; }
    game::motion_kind(object) == f.motion
        && game::motion_frame(object) == f.frame
        && game::situation_kind(object) == f.situation
        && game::is_stop(object) == f.stopped
        && (!f.stopped || game::is_damage_stop(object) == f.damage_stop)
        && f.hitstop.is_none_or(|remaining| game::hitstop_remaining(object) == remaining)
}
