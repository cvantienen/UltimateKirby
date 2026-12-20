//! Spatial queries share the parent callback lease, cache and read budget.
use super::super::recording;
use super::*;

fn observe_geometry(mut detail: recording::GeometryObservation) {
    if !collecting_recording() {
        return;
    }
    if detail.floats.iter().any(|v| !v.is_finite()) {
        detail.availability = 3;
    }
    if detail.availability != 1 {
        detail.floats = [0.; 11];
        detail.ints = [0; 4];
        detail.node = 0;
    }
    OBSERVATIONS.with(|o| {
        let mut o = o.borrow_mut();
        if o.geometry[..o.geometry_len].iter().any(|g| {
            g.object == detail.object
                && g.kind == detail.kind
                && g.args == detail.args
                && g.node == detail.node
                && g.availability == detail.availability
                && g.floats.map(f32::to_bits) == detail.floats.map(f32::to_bits)
                && g.ints == detail.ints
        }) {
            o.geometry_coverage.deduplicated = o.geometry_coverage.deduplicated.saturating_add(1);
            return;
        }
        if detail.availability != 1 {
            o.geometry_coverage.unavailable = o.geometry_coverage.unavailable.saturating_add(1);
        }
        if o.geometry_len == recording::GEOMETRY_LIMIT {
            o.geometry_coverage.dropped = o.geometry_coverage.dropped.saturating_add(1);
            return;
        }
        let index = o.geometry_len;
        o.geometry[index] = detail;
        o.geometry_len += 1;
    });
}

fn geometry_detail(
    id: u32,
    update: u64,
    kind: u8,
    args: [u64; 2],
) -> recording::GeometryObservation {
    recording::GeometryObservation {
        object: id,
        update,
        captured: Instant::now(),
        kind,
        availability: 1,
        args,
        node: 0,
        floats: [0.; 11],
        ints: [0; 4],
    }
}

pub(super) fn record_unavailable_indexed_collision_details(id: u32, update: u64) {
    // Zero selectors do not establish an allocated grab/hurt slot. Preserve
    // format coverage without calling getters whose prerequisites are unknown.
    for kind in [4, 5] {
        let mut detail = geometry_detail(id, update, kind, [0; 2]);
        detail.availability = 4;
        observe_geometry(detail);
    }
}

#[cfg(not(test))]
pub(super) fn record_hurtboxes(snapshot: &super::super::hurtboxes::HurtboxSnapshot, update: u64) {
    for part in snapshot.parts[..snapshot.count].iter().flatten() {
        let mut detail = geometry_detail(snapshot.object, update, 6, [0, u64::from(part.part)]);
        detail.node = part.bone;
        detail.floats[..3].copy_from_slice(&part.start);
        detail.floats[3..6].copy_from_slice(&part.end);
        detail.floats[6] = part.radius;
        detail.ints = [part.raw_status, part.effective_status, 0, 0];
        observe_geometry(detail);
    }
}

#[cfg(not(test))]
pub(super) fn record_grabs(snapshot: &super::super::grabs::Snapshot, update: u64) {
    for grab in snapshot.slots[..snapshot.count].iter().flatten() {
        if let Some((start, end, radius)) = grab.geometry {
            let mut detail = geometry_detail(snapshot.object, update, 7, [grab.slot as u64, 0]);
            detail.node = grab.bone;
            detail.floats[..3].copy_from_slice(&start);
            detail.floats[3..6].copy_from_slice(&end);
            detail.floats[6] = radius;
            detail.ints = [i32::from(grab.target_status), i32::from(grab.situation_mask), 0, 0];
            observe_geometry(detail);
        }
    }
}

fn invalid_vector() -> native::Vector3 {
    native::Vector3 {
        x: f32::NAN,
        y: f32::NAN,
        z: f32::NAN,
    }
}

/// Copies the pinned current attack prefix once per validated callback lease.
/// No native address is retained; misses are reusable only in the same lease.
/// # Safety
/// `object` must have readable native-object provenance and the selected attack
/// slot must satisfy the same prerequisites as `attack_geometry`.
pub unsafe fn copied_attack_geometry(
    object: *mut native::Object,
    attack_slot: i32,
    use_secondary_slot: bool,
) -> Option<native::AttackGeometry> {
    let Some(before) = permit() else {
        reader::unavailable();
        return None;
    };
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let Some(id) = admitted_object(object) else {
        reader::unavailable();
        return None;
    };
    if permit() != Some(before) || CACHE.with(|cache| cache.borrow().epoch) != epoch {
        reader::unavailable();
        return None;
    }
    let found = COPIED_ATTACKS.with(|entries| {
        entries
            .borrow()
            .iter()
            .flatten()
            .find(|entry| {
                entry.id == id && entry.slot == attack_slot && entry.secondary == use_secondary_slot
            })
            .map(|entry| entry.value)
    });
    if let Some(value) = found {
        return value;
    }
    if !acquire_geometry(false) {
        if !OPTIONAL_PROBE.with(std::cell::Cell::get) {
            reader::unavailable();
        }
        return None;
    }
    let pointer = native::attack_geometry(object, attack_slot, use_secondary_slot);
    // Copy before even an identity getter: native calls may invalidate the address.
    let copied = if !pointer.is_null() && pointer.is_aligned() {
        Some(native::copy_attack_geometry_prefix(pointer))
    } else {
        None
    };
    let valid = admitted_object(object) == Some(id)
        && permit() == Some(before)
        && CACHE.with(|cache| cache.borrow().epoch) == epoch;
    let mut detail = geometry_detail(
        id,
        before.1,
        1,
        [attack_slot as i64 as u64, u64::from(use_secondary_slot)],
    );
    detail.availability = if !valid {
        4
    } else if copied.is_none() {
        2
    } else {
        1
    };
    if let Some(g) = copied {
        detail.node = g.node;
        detail.floats = [
            g.x, g.y, g.z, g.x2, g.y2, g.z2, g.size, g.power, g.slip, g.hitlag, g.sdi,
        ];
        detail.ints = [g.angle, g.kbg, g.fkb, g.bkb];
    }
    observe_geometry(detail);
    if !valid {
        reader::unavailable();
        return None;
    }
    COPIED_ATTACKS.with(|entries| {
        if let Some(entry) = entries
            .borrow_mut()
            .iter_mut()
            .find(|entry| entry.is_none())
        {
            *entry = Some(CopiedAttackEntry {
                id,
                slot: attack_slot,
                secondary: use_secondary_slot,
                value: copied,
            });
        }
    });
    copied
}

/// # Safety
/// Object and input vector require readable provenance; output must be writable
/// caller-owned scratch, not game-owned state.
pub unsafe fn joint_position(
    object: *mut native::Object,
    joint_hash: u64,
    local_offset: *const native::Vector3,
    world_position: *mut native::Vector3,
    apply_transform: bool,
) {
    transform_joint(object, joint_hash, local_offset, world_position, apply_transform, false);
}

unsafe fn transform_joint(
    object: *mut native::Object,
    joint_hash: u64,
    local_offset: *const native::Vector3,
    world_position: *mut native::Vector3,
    apply_transform: bool,
    hurtbox: bool,
) {
    if world_position.is_null() || !world_position.is_aligned() {
        reader::unavailable();
        return;
    }
    if local_offset.is_null() || !local_offset.is_aligned() {
        reader::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let before = permit();
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let id = admitted_object(object);
    if before.is_none()
        || id.is_none()
        || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        reader::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let offset = native::Vector3 {
        x: (*local_offset).x,
        y: (*local_offset).y,
        z: (*local_offset).z,
    };
    if ![offset.x, offset.y, offset.z].iter().all(|v| v.is_finite()) {
        reader::unavailable();
        world_position.write(invalid_vector());
        return;
    }
    let args = [
        joint_hash,
        u64::from(offset.x.to_bits()),
        u64::from(offset.y.to_bits()),
        u64::from(offset.z.to_bits()),
        u64::from(apply_transform),
    ];
    let found = JOINTS.with(|entries| {
        entries
            .borrow()
            .iter()
            .flatten()
            .find(|entry| Some(entry.id) == id && entry.args == args)
            .map(|entry| entry.value)
    });
    if let Some([x, y, z]) = found {
        world_position.write(native::Vector3 { x, y, z });
        return;
    }
    // Body transforms have their own per-fighter cap. Preserve attack slots.
    let admitted = if hurtbox { super::acquire_read(None) } else { acquire_geometry(true) };
    if !admitted {
        if !OPTIONAL_PROBE.with(std::cell::Cell::get) {
            reader::unavailable();
        }
        world_position.write(invalid_vector());
        return;
    }
    let mut result = invalid_vector();
    native::joint_position(object, joint_hash, &offset, &mut result, apply_transform);
    if admitted_object(object) != id
        || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        reader::unavailable();
        result = invalid_vector();
    } else if ![result.x, result.y, result.z].iter().all(|v| v.is_finite()) {
        if !hurtbox { reader::unavailable(); }
        result = invalid_vector();
    }
    if let (Some(id), Some((_, update, _, _))) = (id, before) {
        let mut detail = geometry_detail(id, update, 2, [joint_hash, u64::from(apply_transform)]);
        detail.node = joint_hash;
        detail.floats[..6]
            .copy_from_slice(&[offset.x, offset.y, offset.z, result.x, result.y, result.z]);
        observe_geometry(detail);
        if result.x.is_finite() && permit() == before && CACHE.with(|cache| cache.borrow().epoch) == epoch {
            JOINTS.with(|entries| {
                if let Some(entry) = entries
                    .borrow_mut()
                    .iter_mut()
                    .find(|entry| entry.is_none())
                {
                    *entry = Some(JointEntry {
                        id,
                        args,
                        value: [result.x, result.y, result.z],
                    });
                }
            });
        }
    }
    world_position.write(result);
}

/// # Safety
/// `object` must have readable native-object provenance.
pub unsafe fn cliff_position(object: *mut native::Object) -> native::Vector3 {
    let before = permit();
    let epoch = CACHE.with(|cache| cache.borrow().epoch);
    let id = admitted_object(object);
    if before.is_none()
        || id.is_none()
        || permit() != before
        || CACHE.with(|cache| cache.borrow().epoch) != epoch
    {
        reader::unavailable();
        return invalid_vector();
    }
    if !acquire_read(None) {
        reader::unavailable();
        return invalid_vector();
    }
    let result = native::cliff_position(object);
    let valid = admitted_object(object) == id
        && permit() == before
        && CACHE.with(|cache| cache.borrow().epoch) == epoch;
    if let (Some(id), Some((_, update, _, _))) = (id, before) {
        let mut detail = geometry_detail(id, update, 3, [0; 2]);
        detail.availability = if valid { 1 } else { 4 };
        detail.floats[..3].copy_from_slice(&[result.x, result.y, result.z]);
        observe_geometry(detail);
    }
    if !valid || ![result.x, result.y, result.z].iter().all(|v| v.is_finite()) {
        reader::unavailable();
        return invalid_vector();
    }
    result
}

/// # Safety
/// Object and vector pointers must have readable native provenance for this call.
pub unsafe fn ray_check(
    object: *mut native::Object,
    origin: *const native::Vector2,
    displacement: *const native::Vector2,
    passable: bool,
) -> u64 {
    if permit().is_none()
        || origin.is_null()
        || !origin.is_aligned()
        || displacement.is_null()
        || !displacement.is_aligned()
    {
        reader::unavailable();
        return 0;
    }
    let origin = native::Vector2 {
        x: (*origin).x,
        y: (*origin).y,
    };
    let displacement = native::Vector2 {
        x: (*displacement).x,
        y: (*displacement).y,
    };
    let coordinates = [origin.x, origin.y, displacement.x, displacement.y];
    if !coordinates.iter().all(|v| v.is_finite()) {
        reader::unavailable();
        return 0;
    }
    let args = [
        origin.x.to_bits() as u64,
        origin.y.to_bits() as u64,
        displacement.x.to_bits() as u64,
        displacement.y.to_bits() as u64,
        passable as u64,
    ];
    scalar(object, Query::RayCheck, args, 0, || {
        native::ray_check(object, &origin, &displacement, passable)
    })
}

/// # Safety
/// `point` must point to a readable native-layout vector for this call.
pub unsafe fn check_dead_area(point: *const native::Vector3) -> i32 {
    if permit().is_none() || point.is_null() || !point.is_aligned() {
        reader::unavailable();
        return -1;
    }
    let point = native::Vector3 {
        x: (*point).x,
        y: (*point).y,
        z: (*point).z,
    };
    if ![point.x, point.y, point.z].iter().all(|v| v.is_finite()) {
        reader::unavailable();
        return -1;
    }
    let args = [
        point.x.to_bits() as u64,
        point.y.to_bits() as u64,
        point.z.to_bits() as u64,
        0,
        0,
    ];
    spatial_or_scalar(None, Query::CheckDeadArea, args, (-1_i32) as u64, || {
        native::check_dead_area(&point) as u64
    }) as i32
}

/// Recording uses the same joint queries, which also emit local/world point pairs.
#[cfg(not(test))]
pub(super) unsafe fn transform_body(
    object: *mut native::Object,
    snapshot: &crate::game_reader::hurtboxes::HurtboxSnapshot,
    scale: f32,
) -> kirby_assist_core::shared::observations::projectile_geometry::Body {
    let mut remaining = 40;
    snapshot.body(scale, |bone, [x, y, z]| {
        if remaining == 0 { return [f32::NAN; 3]; }
        remaining -= 1;
        let mut result = invalid_vector();
        transform_joint(object, bone, &native::Vector3 { x, y, z }, &mut result, true, true);
        [result.x, result.y, result.z]
    })
}

/// Do not mix a new pose with the captured motion clock or publish a partial read.
#[cfg(not(test))]
unsafe fn collision_sample<T>(object: *mut native::Object, read: impl FnOnce(u32) -> T) -> Option<T> {
    super::optional_feature(|| {
        let before = permit()?;
        let epoch = CACHE.with(|cache| cache.borrow().epoch);
        let id = admitted_object(object)?;
        let fighter = reader::current_fighter(id)?;
        if !fighter.has_combat_state() || !super::acquire_read(None) { return None; }
        let result = read(id);
        (reader::timing_matches(&fighter) && admitted_object(object) == Some(id)
            && permit() == Some(before) && CACHE.with(|cache| cache.borrow().epoch) == epoch)
            .then_some(result)
    })
}

#[cfg(not(test))]
pub(crate) unsafe fn fighter_body(object: *mut native::Object, scale: f32)
    -> kirby_assist_core::shared::observations::projectile_geometry::Body
{
    use crate::game_reader::hurtboxes;
    use kirby_assist_core::shared::observations::projectile_geometry::Body;
    collision_sample(object, |id| match hurtboxes::read(id) {
        Ok(snapshot) => transform_body(object, &snapshot, scale),
        Err(hurtboxes::ReadError::UnsupportedLayout) => Body::Unsupported,
        Err(_) => Body::Unknown,
    }).unwrap_or(Body::Unknown)
}

#[cfg(not(test))]
pub(crate) unsafe fn fighter_grabs(object: *mut native::Object)
    -> Result<crate::game_reader::grabs::Snapshot, crate::game_reader::grabs::ReadError>
{
    use crate::game_reader::grabs;
    collision_sample(object, |id| grabs::read(id)).unwrap_or(Err(grabs::ReadError::Changed))
}
