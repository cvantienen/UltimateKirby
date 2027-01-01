//! Spatial queries share the parent callback lease and cache.
use super::super::recording;
use super::*;

// Observation time belongs to the lease. Within it, compare exact payloads,
// including signed zero, without scanning all previously captured shapes.
pub(super) type GeometryKey = (u32, u8, [u64; 2], u64, u8, [u32; 11], [i32; 4]);

pub(super) fn key(g: &recording::GeometryObservation) -> GeometryKey {
    (g.object, g.kind, g.args, g.node, g.availability, g.floats.map(f32::to_bits), g.ints)
}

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
        let key = key(&detail);
        let full = o.geometry.len() == o.geometry.capacity();
        let repeated = if full { o.geometry_seen.contains(&key) } else { !o.geometry_seen.insert(key) };
        if repeated {
            o.geometry_coverage.deduplicated = o.geometry_coverage.deduplicated.saturating_add(1);
            return;
        }
        if full {
            o.geometry_coverage.dropped = o.geometry_coverage.dropped.saturating_add(1);
            return;
        }
        if detail.availability != 1 {
            o.geometry_coverage.unavailable = o.geometry_coverage.unavailable.saturating_add(1);
        }
        o.geometry.push(detail);
    });
}

#[cfg(test)]
#[test]
fn geometry_capacity_preserves_duplicates_and_rolls_back_the_index() {
    let _capture = RecordingCapture::enter();
    clear();
    let checkpoint = DetailCheckpoint::begin();
    let append = |i| observe_geometry(geometry_detail(1, 1, 3, [i, 0]));
    append(0);
    assert!(!checkpoint.finish(false));
    let limit = OBSERVATIONS.with(|slot| slot.borrow().geometry.capacity());
    for i in 0..limit + 2 { append(i as u64); }
    append(0);
    OBSERVATIONS.with(|slot| {
        let batch = slot.borrow();
        assert_eq!((batch.geometry.len(), batch.geometry_seen.len()), (limit, limit));
        assert_eq!(batch.geometry[0].args[0], 0);
        assert_eq!(batch.geometry_coverage.deduplicated, 1);
        assert_eq!(batch.geometry_coverage.dropped, 2);
    });
    clear();
}

fn geometry_detail(id: u32, update: u64, kind: u8, args: [u64; 2]) -> recording::GeometryObservation {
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

#[cfg(test)]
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
unsafe fn record_hurtboxes(
    object: *mut native::Object,
    snapshot: &super::super::hurtboxes::HurtboxSnapshot,
    update: u64,
) {
    for part in snapshot.parts[..snapshot.count].iter().flatten() {
        if part.part == 0 {
            let mut status = geometry_detail(snapshot.object, update, 5, [0; 2]);
            status.ints[0] = part.raw_status;
            observe_geometry(status);
        }
        if part.part >= super::super::hurtboxes::CAPACITY as u32 {
            unavailable_observation();
            continue;
        }
        let mut detail = geometry_detail(snapshot.object, update, 6, [0, u64::from(part.part)]);
        detail.node = part.bone;
        detail.floats[..3].copy_from_slice(&part.start);
        detail.floats[3..6].copy_from_slice(&part.end);
        detail.floats[6] = part.radius;
        detail.ints = [part.raw_status, part.effective_status, 0, 0];
        observe_geometry(detail);
        // Preserve invincible and intangible geometry too. The measured
        // body calculation intentionally considers only vulnerable parts.
        if part.radius == 0. { continue; }
        if part.bone == 0 || part.bone >> 40 != 0 {
            unavailable_observation();
            continue;
        }
        for [x, y, z] in [part.start, part.end] {
            let mut world = invalid_vector();
            transform_joint(object, part.bone, &native::Vector3 { x, y, z }, &mut world, true, true);
            if part.start == part.end { break; }
        }
    }
}

#[cfg(not(test))]
fn record_grabs(
    snapshot: &super::super::grabs::Snapshot, update: u64,
    record_fighter: impl Fn(Query, [u64; 5], u64),
) {
    for grab in snapshot.slots[..snapshot.count].iter().flatten() {
        if grab.slot == 0 {
            let mut slot = geometry_detail(snapshot.object, update, 4, [0; 2]);
            if grab.active && !grab.suppressed {
                slot.ints[0] = 1;
                slot.node = grab.bone;
            }
            observe_geometry(slot);
        }
        if let Some((start, end, radius)) = grab.geometry {
            let mut detail = geometry_detail(snapshot.object, update, 7, [grab.slot as u64, 0]);
            detail.node = grab.bone;
            detail.floats[..3].copy_from_slice(&start);
            detail.floats[3..6].copy_from_slice(&end);
            detail.floats[6] = radius;
            detail.ints = [i32::from(grab.target_status), i32::from(grab.situation_mask), 0, 0];
            observe_geometry(detail);
        }
        let slot = grab.slot as u64;
        let args = [slot, u64::from(grab.target_status), u64::from(grab.situation_mask), grab.bone, 0];
        let flags = u64::from(grab.active) | (u64::from(grab.suppressed) << 1);
        record_fighter(Query::GrabSlotState, args, flags);
        if grab.source_collision != 0 {
            record_fighter(Query::GrabSourceCollision, [slot, 0, 0, 0, 0], grab.source_collision as u64);
        }
    }
}

fn invalid_vector() -> native::Vector3 {
    native::Vector3 { x: f32::NAN, y: f32::NAN, z: f32::NAN }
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
    let Some((lease, id)) = QueryLease::for_object(object) else {
        reader::unavailable();
        return None;
    };
    let found = COPIED_ATTACKS.with(|entries| {
        entries
            .borrow()
            .iter()
            .find(|entry| {
                entry.id == id && entry.slot == attack_slot && entry.secondary == use_secondary_slot
            })
            .map(|entry| entry.value)
    });
    if let Some(value) = found {
        return value;
    }
    #[cfg(not(test))]
    let recording = collecting_recording();
    let pointer = native::attack_geometry(object, attack_slot, use_secondary_slot);
    // Copy before even an identity getter: native calls may invalidate the address.
    let readable = !pointer.is_null() && pointer.is_aligned();
    #[cfg(not(test))]
    let readable = readable && super::super::verified_layout()
        && super::super::memory::readable(pointer as usize, 0x62);
    let copied = if readable {
        Some(native::copy_attack_geometry_prefix(pointer))
    } else {
        None
    };
    #[cfg(not(test))]
    let properties = if copied.as_ref().is_some_and(|geometry|
        geometry.valid_masks() || recording && geometry.recording_mask_variant())
    {
        super::attack_properties::copy(pointer)
    } else {
        None
    };
    let valid = lease.still_admitted(object, id);
    #[cfg(not(test))]
    let copied = copied.map(|mut geometry| {
        if let Some(data) = properties.as_ref().filter(|_| geometry.valid_masks()) {
            super::attack_properties::apply(&mut geometry, data);
        }
        geometry
    });
    #[cfg(not(test))]
    if valid && recording && copied.is_some() {
        super::attack_properties::record(id, attack_slot, use_secondary_slot, lease.stamp.1, properties);
    }
    let mut detail =
        geometry_detail(id, lease.stamp.1, 1, [attack_slot as i64 as u64, u64::from(use_secondary_slot)]);
    detail.availability = if !valid {
        4
    } else if copied.is_none() {
        2
    } else {
        1
    };
    if let Some(g) = copied {
        detail.node = g.node;
        detail.floats = [g.x, g.y, g.z, g.x2, g.y2, g.z2, g.size, g.power, g.slip, g.hitlag, g.sdi];
        detail.ints = [g.angle, g.kbg, g.fkb, g.bkb];
    }
    observe_geometry(detail);
    if !valid {
        reader::unavailable();
        return None;
    }
    COPIED_ATTACKS.with(|entries| {
        entries.borrow_mut().push(CopiedAttackEntry {
            id, slot: attack_slot, secondary: use_secondary_slot, value: copied,
        });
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
    let Some((lease, id)) = QueryLease::for_object(object) else {
        reader::unavailable();
        world_position.write(invalid_vector());
        return;
    };
    let offset = native::Vector3 { x: (*local_offset).x, y: (*local_offset).y, z: (*local_offset).z };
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
            .find(|entry| entry.id == id && entry.args == args)
            .map(|entry| entry.value)
    });
    if let Some([x, y, z]) = found {
        world_position.write(native::Vector3 { x, y, z });
        return;
    }
    let mut result = invalid_vector();
    native::joint_position(object, joint_hash, &offset, &mut result, apply_transform);
    if !lease.still_admitted(object, id) {
        reader::unavailable();
        result = invalid_vector();
    } else if ![result.x, result.y, result.z].iter().all(|v| v.is_finite()) {
        // An unavailable transform rejects that shape, not unrelated observations.
        if !hurtbox { unavailable_observation(); }
        result = invalid_vector();
    }
    let mut detail = geometry_detail(id, lease.stamp.1, 2, [joint_hash, u64::from(apply_transform)]);
    detail.node = joint_hash;
    detail.floats[..6].copy_from_slice(&[offset.x, offset.y, offset.z, result.x, result.y, result.z]);
    observe_geometry(detail);
    if result.x.is_finite() && lease.unchanged() {
        JOINTS.with(|entries| {
            entries.borrow_mut().push(JointEntry { id, args, value: [result.x, result.y, result.z] });
        });
    }
    world_position.write(result);
}

/// # Safety
/// `object` must have readable native-object provenance.
pub unsafe fn cliff_position(object: *mut native::Object) -> native::Vector3 {
    let Some((lease, id)) = QueryLease::for_object(object) else {
        reader::unavailable();
        return invalid_vector();
    };
    let result = native::cliff_position(object);
    let valid = lease.still_admitted(object, id);
    let mut detail = geometry_detail(id, lease.stamp.1, 3, [0; 2]);
    detail.availability = if valid { 1 } else { 4 };
    detail.floats[..3].copy_from_slice(&[result.x, result.y, result.z]);
    observe_geometry(detail);
    if !valid {
        reader::unavailable();
        return invalid_vector();
    }
    if ![result.x, result.y, result.z].iter().all(|v| v.is_finite()) {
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
    let origin = native::Vector2 { x: (*origin).x, y: (*origin).y };
    let displacement = native::Vector2 { x: (*displacement).x, y: (*displacement).y };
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
    let point = native::Vector3 { x: (*point).x, y: (*point).y, z: (*point).z };
    if ![point.x, point.y, point.z].iter().all(|v| v.is_finite()) {
        reader::unavailable();
        return -1;
    }
    let args = [point.x.to_bits() as u64, point.y.to_bits() as u64, point.z.to_bits() as u64, 0, 0];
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
) -> game_reader_api::geometry::Body {
    snapshot.body(scale, |bone, [x, y, z]| {
        let mut result = invalid_vector();
        transform_joint(object, bone, &native::Vector3 { x, y, z }, &mut result, true, true);
        [result.x, result.y, result.z]
    })
}

/// Do not mix a new pose with the captured motion clock or publish a partial read.
#[cfg(not(test))]
pub(super) unsafe fn collision_sample<T>(object: *mut native::Object, read: impl FnOnce(u32) -> T) -> Option<T> {
    let (lease, id) = QueryLease::for_object(object)?;
    let fighter = reader::current_fighter(id)?;
    if !fighter.stable_combat_pose() { return None; }
    let result = read(id);
    (reader::timing_matches(&fighter) && lease.still_admitted(object, id)).then_some(result)
}

#[cfg(not(test))]
pub(crate) unsafe fn fighter_body(object: *mut native::Object, scale: f32)
    -> game_reader_api::geometry::Body
{
    use crate::game_reader::hurtboxes;
    use game_reader_api::geometry::Body;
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

#[cfg(not(test))]
pub(super) fn record_local_volume(id: u32, update: u64, module: u8, group: i32, part: i32,
    data: &crate::game_reader::native_volumes::Snapshot) {
    let kind = if module == 3 { 11 } else { 16 + module };
    let mut detail = geometry_detail(id, update, kind, [group as u64, part as u64]);
    detail.node = data.bone;
    detail.floats[..7].copy_from_slice(&data.local);
    observe_geometry(detail);
}

#[cfg(not(test))]
pub(super) fn record_volume(id: u32, update: u64, module: u8, group: i32, part: i32,
    data: crate::game_reader::native_volumes::World) {
    let args = [group as u64, part as u64];
    let mut detail = geometry_detail(id, update, if module == 3 { 12 } else { 8 + module }, args);
    detail.floats[..7].copy_from_slice(&data.shape);
    if module != 3 { detail.floats[7..10].copy_from_slice(&data.scale); }
    observe_geometry(detail);
    if let Some(axes) = data.axes {
        let mut basis = geometry_detail(id, update, 13 + module, args);
        basis.floats[..9].copy_from_slice(&axes);
        observe_geometry(basis);
    }
}

#[cfg(not(test))]
pub(super) fn error_code(error: crate::game_reader::memory::ReadError) -> u64 {
    use crate::game_reader::memory::ReadError::*;
    match error {
        UnsupportedLayout => 1,
        Unreadable => 2,
        InvalidLayout => 3,
        InvalidGeometry => 4,
        Changed => 5,
    }
}

/// Capture collision details independently of the scalar sweep.
#[cfg(not(test))]
pub(crate) unsafe fn capture_collision_details(sample: &super::super::sampling::MatchSample) {
    use crate::game_reader::battle_capture;
    if !collecting_recording()
        || !super::recording_lease_matches(sample)
        || !battle_capture::current(sample)
    {
        return;
    }
    let record = |id, query, args, value| observe_query(Key { id, query, args }, value, sample.update);
    record(u32::MAX, Query::DiagnosticCollisionStride, [0; 5], 1);
    for fighter in sample.fighters.iter().flatten().filter(|f| f.has_recording_pose()) {
        if !native::is_active(fighter.id) {
            unavailable_observation();
            continue;
        }
        let object = native::module_accessor(fighter.id);
        if !capture_admitted(sample, fighter, Some(object)) {
            if !reader::complete() || !battle_capture::current(sample) { return; }
            unavailable_observation();
            continue;
        }
        let checkpoint = DetailCheckpoint::begin();
        let record_fighter = |query, args, value| record(fighter.id, query, args, value);
        record_fighter(Query::CollisionSourceAccessor, [0; 5], object as usize as u64);
        for (module, address) in [
            (1, native::reflector_group_count as *const () as usize),
            (2, native::absorber_group_count as *const () as usize),
        ] {
            record_fighter(Query::CollisionGetterAddress, [module, 0, 0, 0, 0], address as u64);
        }
        match crate::game_reader::hurtboxes::read(fighter.id) {
            Ok(snapshot) => {
                record_fighter(Query::HurtboxGroupWholeStatus, [0; 5], snapshot.whole_status as u64);
                record_fighter(Query::HurtboxGroupGlobalStatus, [0; 5], snapshot.global_status as u64);
                record_hurtboxes(object, &snapshot, sample.update);
                record(snapshot.object, Query::HurtboxSourceParts, [0; 5], snapshot.source_parts as u64);
                record(snapshot.object, Query::HurtboxGroupZeroCount, [0; 5], snapshot.count as u64);
            }
            Err(error) => {
                record_fighter(Query::HurtboxReadError, [0; 5], error_code(error));
                record_fighter(Query::HurtboxGuardFailure, [0; 5], crate::game_reader::hurtboxes::guard_failure());
                unavailable_observation();
            }
        }
        match crate::game_reader::grabs::read(fighter.id) {
            Ok(snapshot) => record_grabs(&snapshot, sample.update, record_fighter),
            Err(error) => {
                record_fighter(Query::GrabReadError, [0; 5], error_code(error));
                unavailable_observation();
            }
        }
        if !checkpoint.finish_fighter(sample, fighter, object) { return; }
    }
}
