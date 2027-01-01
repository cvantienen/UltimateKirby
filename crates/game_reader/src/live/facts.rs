//! Only the mapper's current lease may resolve a copied object ID. Nothing here is on TCP.
use super::{attack_sources, game, observations};
use game_reader_api::{
    codec::encode,
    facts::{native_params::*, AttackGeometry, Field::*, Grab, Probe, Snapshot},
    fighters::native_states::work_ids::*,
};

fn matches_frame(p: &Probe) -> bool {
    game::complete() && game::with_current(|s, _| p.matches(s.identity())) == Some(true)
}

unsafe fn active(id: u32) -> Option<*mut game::Object> {
    if !matches!(id >> 28, 0 | 1 | 4) || !game::is_active(id) {
        return None;
    }
    if id >> 28 == 0 && !game::current_fighter(id)?.stable_combat_pose() {
        return None;
    }
    let object = game::module_accessor(id);
    (game::object_pointer_aligned(object) && game::battle_object_id(object) == id).then_some(object)
}

pub(super) unsafe fn read(p: Probe, output: &mut [u8]) -> Option<usize> {
    if !matches_frame(&p) {
        return None;
    }
    let id = p.object;
    if matches!(p.field, NativeTick) && id == p.local {
        return encode(&game::with_current(|s, _| s.context.tick)?, output);
    }
    let fighter = id >> 28 == 0;
    if matches!(p.field, Active) {
        let found = active(id).is_some();
        return matches_frame(&p).then(|| encode(&found, output))?;
    }
    let object = active(id)?;
    macro_rules! reply {
        ($v:expr) => {
            encode(&$v, output)
        };
    }
    let size = match p.field {
        Route(index) if id == p.local => {
            reply!(observations::local_accessor(id, index) == Some(object) && game::mapper_scene_current())
        }
        Sources if id == p.local => {
            thread_local! {static KEYS:std::cell::RefCell<Vec<game_reader_api::objects::ProjectileKey>>=const{std::cell::RefCell::new(Vec::new())};}
            KEYS.with(|keys| {
                let mut keys = keys.try_borrow_mut().ok()?;
                keys.clear();
                attack_sources::projectiles(&mut keys);
                game_reader_api::facts::encode_sources(&keys, output)
            })
        }
        Kind => reply!(game::fighter_kind(id)),
        Status => reply!(game::status_kind(object)),
        Situation => reply!(game::situation_kind(object)),
        Motion => reply!(game::motion_kind(object)),
        Frame => reply!(game::motion_frame(object)),
        Rate => reply!(game::motion_rate(object)),
        PositionX => reply!(game::pos_x(object)),
        PositionY => reply!(game::pos_y(object)),
        PositionZ if fighter => reply!(game::current_fighter(id)?.additional.position_z.unwrap_or(f32::NAN)),
        PositionZ => reply!(game::pos_z(object)),
        Facing => reply!(game::facing(object)),
        VelocityX => reply!(game::speed_x(object, -1)),
        VelocityY => reply!(game::speed_y(object, -1)),
        Scale if fighter => reply!(game::current_fighter(id)?.additional.scale.unwrap_or(f32::NAN)),
        Scale => reply!(game::scale(object)),
        MotionEnd if fighter => reply!(game::current_fighter(id)?.additional.motion_end.unwrap_or(f32::NAN)),
        MotionEnd => reply!(game::motion_end_frame(object)),
        Team => reply!(game::team(object)),
        Stopped => reply!(game::is_stop(object)),
        DamageStop if fighter => reply!(game::is_damage_stop(object)),
        Hitstop if fighter => reply!(game::hitstop_remaining(object)),
        Damage if fighter => reply!(game::damage_percent(object, 0)),
        Link(slot @ (0 | 2)) if fighter => reply!(game::is_link(object, slot)),
        Previous if fighter => reply!(game::previous_status(object, 0)),
        Changing if fighter => reply!(game::status_changing(object)),
        Cancel if fighter => reply!(game::cancel_enabled(object)),
        Passable if fighter => reply!(game::passable_ground(object)),
        AttackActive(slot @ 0..=7) => reply!(game::attack_active(object, slot, false)),
        Attack(slot @ 0..=7) | ShapedAttack(slot @ 0..=7) => {
            let active = game::attack_active(object, slot, false);
            let attack = active.then(|| game::copied_attack_geometry(object, slot, false)).flatten();
            let geometry = attack.map(|a| AttackGeometry {
                x: a.x,
                y: a.y,
                z: a.z,
                x2: a.x2,
                y2: a.y2,
                z2: a.z2,
                node: a.node,
                power: a.power,
                size: a.size,
                situation: a.situation,
                shield: a.shield,
                properties_known: a.properties_known,
                no_scale: a.no_scale,
                targets: a.targets_fighter()
            });
            if matches!(p.field, ShapedAttack(_)) {
                reply!(geometry.zip(attack.map(|a| a.shape)))
            } else {
                reply!(geometry)
            }
        }
        ActiveSlots if fighter => reply!(game::fighter_attack_active(object)),
        Hit if fighter => reply!(game::attack_infliction_now(
            object,
            game::COLLISION_KIND_MASK_HIT
        )),
        Latched if fighter => reply!(game::contact_latched(object, game::COLLISION_KIND_MASK_HIT)),
        SearchCount if fighter => reply!(game::search_active_part_count(object)),
        Vulnerability if fighter => reply!(game::target_vulnerability(object)),
        Transition(term)
            if fighter
                && (game::sampling::FIRST_TERM
                    ..game::sampling::FIRST_TERM + game::sampling::TERM_COUNT as i32)
                    .contains(&term) =>
        {
            reply!(game::transition_enabled(object, term))
        }
        Button(button @ (3 | 16)) if fighter => reply!(game::check_button_on(object, button)),
        PassiveDisabled if fighter => reply!(game::is_flag(
            object,
            FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE
        )),
        Clatter if fighter => reply!(game::clatter_time(object, 0)),
        WorkInt(FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME) if fighter => {
            reply!(game::current_fighter(id)?.shield_stun.unwrap_or(-1))
        }
        WorkInt(key)
            if fighter
                && matches!(
                    key,
                    DODGE_XLU_FRAME
                        | DODGE_NORMAL_FRAME
                        | FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID
                        | FIGHTER_INSTANCE_WORK_ID_INT_INVALID_CATCH_FRAME
                ) =>
        {
            reply!(game::work_int(object, key))
        }
        WorkFloat(FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME) if fighter => {
            reply!(game::current_fighter(id)?.reaction.unwrap_or(f32::NAN))
        }
        WorkFloat(key)
            if fighter
                && matches!(
                    key,
                    FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X
                        | FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y
                        | FIGHTER_STATUS_CLIFF_WORK_FLOAT_HIT_NORMAL_FRAME
                ) =>
        {
            reply!(game::work_float(object, key))
        }
        Parameter(table, key)
            if fighter
                && matches!(
                    (table, key),
                    (
                        PARAM_GROUND_BRAKE
                            | PARAM_AIR_ACCEL_Y
                            | PARAM_AIR_SPEED_Y_STABLE
                            | PARAM_DAMAGE_FLY_TOP_GRAVITY
                            | PARAM_DAMAGE_FLY_TOP_TERMINAL_SPEED,
                        0
                    ) | (0x6e5ec7051, 0xcf44ba9e5 | 0xc60e57049)
                ) =>
        {
            reply!(game::param_float(object, table, key))
        }
        CancelFrame(m) if fighter && m == game::motion_kind(object) => {
            reply!(game::cancel_frame(object, m, false))
        }
        NormalFrame(m) if fighter && m == game::motion_kind(object) => {
            reply!(game::normal_hit_frame(object, m, false))
        }
        Cliff if fighter => {
            let v = game::cliff_position(object);
            reply!([v.x, v.y, v.z])
        }
        SurfaceContacts if fighter => reply!(game::current_fighter(id)?.additional.ground_contact),
        Body if fighter => reply!(game::current_fighter(id)?.additional.scale.map_or(
            game_reader_api::geometry::Body::Unknown, |scale| game::queries::fighter_body(object, scale),
        )),
        Grabs if fighter => reply!(game::queries::fighter_grabs(object).ok().map(|g| Snapshot {
            count: g.count,
            slots: g.slots.map(|slot| slot.map(|v| Grab {
                active: v.active,
                suppressed: v.suppressed,
                situation_mask: v.situation_mask,
                geometry: v.geometry
            }))
        })),
        Guard if fighter => reply!(game::queries::guard_bubble(object)),
        Joint(node, v) if node >> 40 == 0 && v.iter().all(|x| x.is_finite()) => {
            let mut out = game::Vector3 {
                x: f32::NAN,
                y: f32::NAN,
                z: f32::NAN,
            };
            game::joint_position(
                object,
                node,
                &game::Vector3 {
                    x: v[0],
                    y: v[1],
                    z: v[2],
                },
                &mut out,
                true,
            );
            reply!([out.x, out.y, out.z])
        }
        Ray(a, b) if fighter && a.iter().chain(&b).all(|x| x.is_finite()) => {
            reply!(game::ray_check(
                object,
                &game::Vector2 { x: a[0], y: a[1] },
                &game::Vector2 { x: b[0], y: b[1] },
                true
            ))
        }
        DeadArea(v) if id == p.local && v.iter().all(|x| x.is_finite()) => {
            reply!(game::check_dead_area(&game::Vector3 {
                x: v[0],
                y: v[1],
                z: v[2]
            }))
        }
        _ => None,
    }?;
    (matches_frame(&p) && active(id) == Some(object)).then_some(size)
}
