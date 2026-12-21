//! 13.0.5 supplies allocation counts independently of active counts.
//! Only use group-local parts and search slots within the verified storage.
use super::{joint_position, native, observe_query, unavailable_observation, Key, Query};

#[derive(Clone, Copy)]
enum Defense {
    Shield = 0,
    Reflector = 1,
    Absorber = 2,
}

impl Defense {
    unsafe fn parts(self, object: *mut native::Object, group: i32) -> u64 {
        match self {
            Self::Shield => native::shield_parts(object, group),
            Self::Reflector => native::reflector_parts(object, group),
            Self::Absorber => native::absorber_parts(object, group),
        }
    }

    unsafe fn active(self, object: *mut native::Object, group: i32, part: i32) -> bool {
        // The native selector takes the part before the group.
        match self {
            Self::Shield => native::shield_active(object, part, group),
            Self::Reflector => native::reflector_active(object, part, group),
            Self::Absorber => native::absorber_active(object, part, group),
        }
    }
}

// Use only within collision_sample. A verified empty module is distinct
// from an unreadable count or a selector outside the inspected storage.
#[cfg(not(test))]
unsafe fn first_active(object: *mut native::Object, module: Defense)
    -> Result<Option<(i32, i32)>, ()>
{
    use crate::game_reader::native_volumes as volumes;
    let groups = volumes::capacity(object as usize, module as usize).ok_or(())?;
    let count = match module {
        Defense::Shield => super::shield_group_count(object),
        Defense::Reflector => super::reflector_group_count(object),
        Defense::Absorber => super::absorber_group_count(object),
    };
    if count != groups as u64 { return Err(()); }
    // Only group zero belongs to the held guard bubble.
    let limit = if matches!(module, Defense::Shield) { groups.min(1) } else { groups };
    for group in 0..limit as i32 {
        let parts = module.parts(object, group);
        if parts > volumes::PARTS as u64 { return Err(()); }
        for part in 0..parts as i32 {
            if module.active(object, group, part) { return Ok(Some((group, part))); }
        }
    }
    Ok(None)
}

#[cfg(not(test))]
pub(crate) unsafe fn guard_bubble(object: *mut native::Object)
    -> Option<kirby_assist_core::shared::observations::projectile_geometry::GuardBubble>
{
    use crate::game_reader::native_volumes as volumes;
    super::geometry::collision_sample(object, |id| {
        let (group, part) = first_active(object, Defense::Shield).ok()??;
        let snapshot = volumes::snapshot(object as usize, Defense::Shield as usize, group as usize,
            part as usize, &mut volumes::Evidence::default()).ok()?;
        if super::admitted_object(object) != Some(id) || !Defense::Shield.active(object, group, part) {
            return None;
        }
        snapshot.world.ok()?.bubble()
    })?
}

#[cfg(not(test))]
pub(crate) unsafe fn bucket_inactive(object: *mut native::Object) -> bool {
    // Both selectors must be clear on one pose. An active slot vetoes the
    // input even before its world transform is published.
    super::geometry::collision_sample(object, |_| {
        matches!(first_active(object, Defense::Reflector), Ok(None))
            && matches!(first_active(object, Defense::Absorber), Ok(None))
    }) == Some(true)
}

pub(super) unsafe fn defense(object: *mut native::Object, id: u32, update: u64) {
    use Defense::*;
    let record = |query, args, value| observe_query(Key { id, query, args }, value, update);
    for (module, groups, parts, active) in [
        (
            Shield,
            super::shield_group_count(object),
            Query::ShieldParts,
            Query::ShieldActive,
        ),
        (
            Reflector,
            super::reflector_group_count(object),
            Query::ReflectorParts,
            Query::ReflectorActive,
        ),
        (
            Absorber,
            super::absorber_group_count(object),
            Query::AbsorberParts,
            Query::AbsorberActive,
        ),
    ] {
        if groups > 5 {
            unavailable_observation();
            continue;
        }
        if groups == 0 {
            continue;
        }
        #[cfg(not(test))]
        if crate::game_reader::native_volumes::capacity(object as usize, module as usize)
            != Some(groups as usize)
        {
            record_layout(
                id,
                update,
                module as u64,
                crate::game_reader::native_volumes::Evidence {
                    stage: 1,
                    ..Default::default()
                },
            );
            unavailable_observation();
            continue;
        }
        let team = match module {
            Shield => native::shield_team(object),
            Reflector => native::reflector_team(object) as i32,
            Absorber => native::absorber_team(object) as i32,
        };
        record(Query::DefenseTeam, [module as u64, 0, 0, 0, 0], team as u64);
        for group in 0..groups as i32 {
            let count = module.parts(object, group);
            if count > 64 {
                unavailable_observation();
                continue;
            }
            record(parts, [group as u64, 0, 0, 0, 0], count);
            let mut any = false;
            for part in 0..count as i32 {
                // Native selector order is part, group. Wire order is group, part.
                let enabled = module.active(object, group, part);
                #[cfg(not(test))]
                if enabled {
                    let mut evidence = crate::game_reader::native_volumes::Evidence::default();
                    let shape = crate::game_reader::native_volumes::snapshot(
                        object as usize,
                        module as usize,
                        group as usize,
                        part as usize,
                        &mut evidence,
                    );
                    if super::admitted_object(object) != Some(id) {
                        return;
                    }
                    let still_active = module.active(object, group, part);
                    if !any && still_active {
                        record_layout(id, update, module as u64, evidence);
                    }
                    volume(id, update, module as u8, group, part, still_active, shape);
                    if !still_active {
                        continue;
                    }
                }
                record(active, [group as u64, part as u64, 0, 0, 0], u64::from(enabled));
                any |= enabled;
            }
            if !any {
                continue;
            }
            let args = [module as u64, group as u64, 0, 0, 0];
            let (turn, front, hop, no_hop, no_ball, attack_limit) = match module {
                Shield => (
                    native::shield_is_turn(object, group),
                    native::shield_is_front(object, group),
                    native::shield_is_hop(object, group),
                    native::shield_is_no_hop(object, group),
                    native::shield_is_no_m_ball(object, group),
                    native::shield_get_attack_limit(object, group),
                ),
                Reflector => (
                    native::reflector_is_turn(object, group),
                    native::reflector_is_front(object, group),
                    native::reflector_is_hop(object, group),
                    native::reflector_is_no_hop(object, group),
                    native::reflector_is_no_m_ball(object, group),
                    native::reflector_get_attack_limit(object, group),
                ),
                Absorber => (
                    native::absorber_is_turn(object, group),
                    native::absorber_is_front(object, group),
                    native::absorber_is_hop(object, group),
                    native::absorber_is_no_hop(object, group),
                    native::absorber_is_no_m_ball(object, group),
                    native::absorber_get_attack_limit(object, group),
                ),
            };
            record(Query::DefenseTurn, args, u64::from(turn));
            record(Query::DefenseFront, args, u64::from(front));
            record(Query::DefenseHop, args, u64::from(hop));
            record(Query::DefenseNoHop, args, u64::from(no_hop));
            record(Query::DefenseNoMBall, args, u64::from(no_ball));
            record(Query::DefenseAttackLimit, args, u64::from(attack_limit.to_bits()));
            #[cfg(not(test))]
            {
                let values = crate::game_reader::native_volumes::group_values(
                    object as usize,
                    module as usize,
                    group as usize,
                    attack_limit,
                )
                .unwrap_or([None; 6]);
                if super::admitted_object(object) != Some(id) {
                    return;
                }
                let keys = [
                    Query::DefenseHopAngle,
                    Query::DefenseLr,
                    Query::DefensePosX,
                    Query::DefenseAttackMultiplier,
                    Query::DefenseSpeedMultiplier,
                    Query::DefenseLifeMultiplier,
                ];
                let count = if matches!(module, Shield) { 3 } else { 6 };
                for (key, value) in keys.into_iter().zip(values).take(count) {
                    if let Some(value) = value {
                        record(key, args, u64::from(value.to_bits()));
                    } else {
                        unavailable_observation();
                    }
                }
            }
            if let Shield = module {
                let args = [group as u64, 0, 0, 0, 0];
                for (query, value) in [
                    (
                        Query::ShieldAttackMultiplier,
                        native::shield_get_attack_mul(object, group),
                    ),
                    (
                        Query::ShieldLifeMultiplier,
                        native::shield_get_life_mul(object, group),
                    ),
                    (
                        Query::ShieldSpeedMultiplier,
                        native::shield_get_speed_mul(object, group),
                    ),
                ] {
                    record(query, args, u64::from(value.to_bits()));
                }
                if group == 0 {
                    guard_joint(object, id, update);
                }
            }
        }
    }
}

// HDR fighters/common/src/general_statuses/shield/fighter_status_guard/mod.rs
// identifies the "throw" joint and these parameters. Record the actual basis
// instead of substituting an estimated sphere for ShieldModule collision data.
unsafe fn guard_joint(object: *mut native::Object, id: u32, update: u64) {
    const THROW: u64 = 0x54f934137;
    const COMMON: u64 = 0x6e5ec7051;
    let record = |query, value| {
        observe_query(
            Key {
                id,
                query,
                args: [0; 5],
            },
            value,
            update,
        )
    };
    for (query, table, key) in [
        (Query::ShieldBaseRadius, 0xd8b96a1e1, 0),
        (Query::ShieldBaseScale, 0xcd611bcfe, 0),
        (Query::ShieldSizeParameter, COMMON, 0xb1508900b),
        (Query::ShieldMinimumScale, COMMON, 0x107a84363b),
    ] {
        record(
            query,
            u64::from(native::param_float(object, table, key).to_bits()),
        );
    }
    for [x, y, z] in [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] {
        let offset = native::Vector3 { x, y, z };
        let mut result = native::Vector3 {
            x: f32::NAN,
            y: f32::NAN,
            z: f32::NAN,
        };
        joint_position(object, THROW, &offset, &mut result, true);
        if ![result.x, result.y, result.z].iter().all(|v| v.is_finite()) {
            unavailable_observation();
            return;
        }
    }
    record(Query::GuardJoint, THROW);
}

#[cfg(not(test))]
fn record_layout(id: u32, update: u64, module: u64, evidence: crate::game_reader::native_volumes::Evidence) {
    let args = [
        module,
        evidence.stage,
        evidence.method,
        evidence.related,
        evidence.check,
    ];
    observe_query(
        Key {
            id,
            query: Query::CollisionLayout,
            args,
        },
        evidence.fields,
        update,
    );
}

#[cfg(not(test))]
fn volume(
    id: u32,
    update: u64,
    module: u8,
    group: i32,
    part: i32,
    stable: bool,
    shape: Result<crate::game_reader::native_volumes::Snapshot, crate::game_reader::memory::ReadError>,
) {
    let shape = if stable {
        shape
    } else {
        Err(crate::game_reader::memory::ReadError::Changed)
    };
    let world = shape.and_then(|data| {
        super::geometry::record_local_volume(id, update, module, group, part, &data);
        if module == 3 {
            let args = [part as u64, 0, 0, 0, 0];
            observe_query(
                Key {
                    id,
                    query: Query::SearchRadius,
                    args,
                },
                u64::from(data.local[6].to_bits()),
                update,
            );
        }
        data.world
    });
    match world {
        Ok(data) => super::geometry::record_volume(id, update, module, group, part, data),
        Err(error) => {
            let args = [u64::from(module), group as u64, part as u64, 0, 0];
            observe_query(
                Key {
                    id,
                    query: Query::CollisionVolumeError,
                    args,
                },
                super::collisions::error_code(error),
                update,
            );
            // The failure query was available. Charge the missing volume to geometry.
            super::OBSERVATIONS.with(|observations| {
                let mut observations = observations.borrow_mut();
                let coverage = &mut observations.geometry_coverage;
                coverage.unavailable = coverage.unavailable.saturating_add(1);
            });
        }
    }
}

pub(super) unsafe fn environment(object: *mut native::Object, id: u32, update: u64) {
    let record = |query, value| {
        observe_query(
            Key {
                id,
                query,
                args: [0; 5],
            },
            value,
            update,
        )
    };
    // COLLISION_KIND_MASK_* bits 0..6. Include the native status latch
    // even on a frame where the corresponding volume has just disappeared.
    for mask in [1, 2, 4, 8, 16, 32, 64] {
        super::attack_infliction_now(object, mask);
        let args = [mask as u64, 0, 0, 0, 0];
        observe_query(
            Key {
                id,
                query: Query::ContactLatched,
                args,
            },
            u64::from(native::contact_latched(object, mask)),
            update,
        );
    }
    let searches = super::search_active_part_count(object);
    record(Query::SearchInflict, u64::from(native::search_inflict(object)));
    if searches != 0 && searches != u64::MAX {
        record(
            Query::SearchInvalidAttackMask,
            native::search_invalid_attack_mask(object),
        );
        record(Query::SearchSituation, native::search_situation(object));
        #[cfg(not(test))]
        let limit = crate::game_reader::native_volumes::capacity(object as usize, 3).unwrap_or(0) as i32;
        #[cfg(test)]
        let limit = 3i32;
        #[cfg(not(test))]
        if limit == 0 {
            record_layout(
                id,
                update,
                3,
                crate::game_reader::native_volumes::Evidence {
                    stage: 1,
                    ..Default::default()
                },
            );
        }
        let mut observed = 0;
        for part in 0..limit {
            let active = native::search_active(object, part);
            let args = [part as u64, 0, 0, 0, 0];
            #[cfg(not(test))]
            if active {
                let mut evidence = crate::game_reader::native_volumes::Evidence::default();
                let shape = crate::game_reader::native_volumes::snapshot(
                    object as usize,
                    3,
                    0,
                    part as usize,
                    &mut evidence,
                );
                if super::admitted_object(object) != Some(id) {
                    return;
                }
                let stable = native::search_active(object, part);
                if stable && observed == 0 {
                    record_layout(id, update, 3, evidence);
                }
                volume(id, update, 3, 0, part, stable, shape);
                if !stable {
                    continue;
                }
            }
            observe_query(
                Key {
                    id,
                    query: Query::SearchActive,
                    args,
                },
                u64::from(active),
                update,
            );
            observed += u64::from(active);
        }
        if observed != searches {
            unavailable_observation();
        }
    }
    let velocity = native::sum_speed_vector(object, native::ALL_KINETIC_ENERGY_RESERVES);
    record(Query::VelocityZ, u64::from(velocity.z.to_bits()));
    let shape = native::ground_shape_kind(object) as i32;
    record(Query::GroundShapeKind, shape as u64);
    if !(0..=4).contains(&shape) {
        return;
    }
    record(
        Query::GroundOffsetX,
        u64::from(native::ground_offset_x(object).to_bits()),
    );
    record(
        Query::GroundOffsetY,
        u64::from(native::ground_offset_y(object).to_bits()),
    );
    // GRCORRECT_SHAPE_CIRCLE and CIRCLE_FOLLOW_NODE.
    if matches!(shape, 3 | 4) {
        let radius = native::ground_circle_radius(object);
        if radius >= 0. {
            record(Query::GroundCircleRadius, u64::from(radius.to_bits()));
        } else {
            unavailable_observation();
        }
        return;
    }
    // GRCORRECT_SHAPE_RHOMBUS_MODIFY, RHOMBUS and RHOMBUS_FOLLOW_NODE.
    // Preserve the raw vector ordering and selector without guessing axes.
    for alternate in [false, true] {
        let ptr = native::ground_rhombus(object, alternate);
        if ptr.is_null() || !ptr.is_aligned() {
            unavailable_observation();
            continue;
        }
        #[cfg(not(test))]
        if !crate::game_reader::memory::readable(ptr as usize, std::mem::size_of::<native::Vector4>()) {
            unavailable_observation();
            continue;
        }
        let v = ptr.read();
        let components = [v.x, v.y, v.z, v.w];
        if !components.iter().all(|v| v.is_finite()) {
            unavailable_observation();
            continue;
        }
        for (index, component) in components.into_iter().enumerate() {
            let args = [u64::from(alternate), index as u64, 0, 0, 0];
            observe_query(
                Key {
                    id,
                    query: Query::GroundRhombusComponent,
                    args,
                },
                u64::from(component.to_bits()),
                update,
            );
        }
    }
}
