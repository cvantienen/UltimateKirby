//! Wire format, record sizes and validation. No callback state or native reads.
use super::*;

pub(super) fn validate_details(batch: Details<'_>) -> Result<(), RecordingError> {
    let Details { queries, controllers, coverage, geometry, .. } = batch;
    if queries.len() > wire::COMPACT_QUERY.limit || geometry.len() > wire::GEOMETRY.limit
        || controllers.len() > CONTROLLER_LIMIT {
        return Err(RecordingError::InvalidLimit);
    }
    for q in queries {
        let valid_args = match q.query {
            id if id == Query::CollisionLayout as u16 => valid_layout(q),
            id if id == Query::DefenseTeam as u16 => q.object >> 28 == 0 && q.args[0] < 3 && q.args[1..] == [0; 4],
            id if id == Query::SearchActive as u16 || id == Query::SearchRadius as u16 =>
                volume_selector(q.object, 3, 0, q.args[0]) && q.args[1..] == [0; 4]
                    && (id != Query::SearchRadius as u16 || f32::from_bits(q.value as u32) > 0.),
            id if (Query::DefenseTurn as u16..=Query::DefenseAttackLimit as u16).contains(&id) =>
                q.object >> 28 == 0 && q.args[0] < 3 && q.args[1] < 5 && q.args[2..] == [0; 3],
            id if (Query::DefenseHopAngle as u16..=Query::DefenseLifeMultiplier as u16).contains(&id) =>
                q.args[0] < 3 && volume_selector(q.object, q.args[0], q.args[1], 0)
                    && q.args[2..] == [0; 3] && (id < Query::DefenseAttackMultiplier as u16 || q.args[0] != 0),
            id if id == Query::ContactLatched as u16 =>
                q.args[0].is_power_of_two() && q.args[0] <= 64 && q.args[1..] == [0; 4],
            id if id == Query::CollisionVolumeError as u16 => (1..=5).contains(&q.value)
                && volume_selector(q.object, q.args[0], q.args[1], q.args[2]) && q.args[3..] == [0; 2],
            id if id == Query::EffectiveButtonOn as u16 =>
                q.args[0] < super::super::sampling::BUTTON_COUNT as u64 && q.args[1..] == [0; 4],
            id if id == Query::EffectiveCommandFlags as u16 => q.args[0] < 4 && q.args[1..] == [0; 4],
            id if id == Query::EffectiveStickX as u16 || id == Query::EffectiveStickY as u16 =>
                q.args == [0; 5],
            _ => true,
        };
        if !valid_args || query_value_type(q.query) != Some(q.value_type)
            || (q.value_type == 1 && q.value > 1)
            || (q.value_type == 2 && (q.value as i32 as i64 as u64) != q.value)
            || (q.value_type == 4
                && (q.value > u32::MAX as u64 || !f32::from_bits(q.value as u32).is_finite()))
        {
            return Err(RecordingError::InvalidObservation);
        }
    }
    if coverage.scope & !7 != 0 {
        return Err(RecordingError::InvalidObservation);
    }
    for controller in controllers {
        if controller.index as usize >= CONTROLLER_LIMIT
            || (controller.detached && (controller.update != 0 || controller.object != 0 || controller.current || controller.physical.is_none()))
            || controller.mapped_captured
                .is_some_and(|time| controller.mapped.is_none() || time < controller.captured)
            || [controller.physical, controller.mapped].into_iter().flatten().any(|state| {
                state.sticks.into_iter().chain(state.triggers).any(|v| !v.is_finite())
            })
        {
            return Err(RecordingError::InvalidObservation);
        }
    }
    if geometry.iter().all(valid_geometry) { Ok(()) } else { Err(RecordingError::InvalidObservation) }
}

// Keep in sync with workbench_battle._collision_layout. Zero means the
// field was unavailable, except for valid zero offsets within an entry.
fn valid_layout(q: &QueryObservation) -> bool {
    let [module,stage,method,related,check] = q.args;
    if !volume_selector(q.object,module,0,0) {return false;}
    match stage {
        0 | 1 | 3 => method == 0 && related == 0 && check == 0 && q.value == 0,
        6 if module == 3 => method == 0x4c0310 && related == 0x4c0400 && check == 0xf94553533437460e
            && q.value == (0x328 | 96<<10 | 48<<20 | 16<<30 | 32<<40),
        6 => method == 0x4c6a80 && related == 0x51e460 && check == 0x3de6d7a25de0d813
            && q.value == (0x18 | 52<<10),
        _ => false,
    }
}

fn volume_selector(object: u32, module: u64, group: u64, part: u64) -> bool {
    match module {
        0..=2 => object >> 28 == 0 && group < 5 && part < 64,
        3 => group == 0 && matches!(object >> 28, 0 | 1 | 4) && part < 64,
        _ => false,
    }
}

fn valid_geometry(g: &GeometryObservation) -> bool {
    if !(1..=4).contains(&g.availability) || !g.floats.iter().all(|x| x.is_finite()) {
        return false;
    }
    let available = g.availability == 1;
    if !available && (g.floats != [0.; 11] || g.ints != [0; 4] || g.node != 0) {
        return false;
    }
    let [first, second] = g.args;
    let [a, b, _, _] = g.ints;
    match g.kind {
        1..=3 => true,
        8..=18 => {
            let module = match g.kind { 8..=10 => g.kind - 8, 11|12 => 3, 13..=15 => g.kind - 13, _ => g.kind - 16 };
            available && g.ints == [0;4] && volume_selector(g.object, u64::from(module), first, second)
                && match g.kind {
                    13..=15 => g.node == 0 && g.floats[9..] == [0.;2],
                    8..=10 => g.node == 0 && g.floats[6] > 0. && g.floats[10] == 0.
                        && (g.floats[7..10] == [0.;3] || g.floats[7..10].iter().all(|&v| v>0.)),
                    _ => (g.kind != 12 || g.node == 0) && g.floats[6] > 0. && g.floats[7..] == [0.;4],
                }
        },
        4 | 5 => g.args == [0; 2] && g.floats == [0.; 11] && g.ints[1..] == [0; 3]
            && if g.kind == 4 { a == 1 || a == 0 && g.node == 0 } else { g.node == 0 && (0..=3).contains(&a) },
        6 | 7 => g.floats[7..] == [0.; 4] && g.ints[2..] == [0; 2] && if g.kind == 6 {
            first == 0 && second < 64 && g.floats[6] >= 0. && (0..=3).contains(&a) && (a..=3).contains(&b)
        } else {
            first < 16 && second == 0 && (!available || g.floats[6] > 0.)
                && (0..=65535).contains(&a) && (0..=255).contains(&b)
        },
        _ => false,
    }
}

fn states_len(physical: bool, mapped: bool) -> usize {
    (usize::from(physical) + usize::from(mapped)) * 32
}

fn controller_extra(controller: &ControllerObservation) -> usize {
    usize::from(controller.mapped_captured.is_some()) * 8
        + states_len(controller.physical.is_some(), controller.mapped.is_some())
}

pub(super) fn controller_len(controller: &ControllerObservation) -> usize {
    wire::CONTROLLER.encoded_len() + controller_extra(controller)
}

pub(super) const COVERAGE_LEN: usize = wire::COVERAGE.encoded_len() + wire::GEOMETRY_COVERAGE.encoded_len();

pub(super) fn write_controllers(out: &mut Vec<u8>, origin: Instant, controllers: &[ControllerObservation], same_counter: bool, opening: bool) {
    let elapsed = |time: Instant| micros(time.duration_since(origin));
    for controller in controllers {
        let flags = bit_mask([controller.physical.is_some(), controller.mapped.is_some(), controller.current,
            controller.mapped.is_some(), controller.detached, controller.mapped_captured.is_some(), same_counter, opening]) as u8;
        wire::ControllerRow {
            index: controller.index, object: controller.object, update: controller.update,
            elapsed: elapsed(controller.captured), flags,
        }.write(out, controller_extra(controller));
        write_optional(out, controller.mapped_captured.map(|time| elapsed(time).to_le_bytes()));
        write_states(out, controller.physical, controller.mapped);
    }
}

// The update is validated against the enclosing record before encoding.
// Omit only trailing zero arguments, retaining positional zeroes and all bits.
pub(super) fn query_args(q: &QueryObservation) -> &[u64] {
    let count = q.args.iter().rposition(|&arg| arg != 0).map_or(0, |i| i + 1);
    &q.args[..count]
}

/// Return the scope byte so a final detached packet can extend this record.
pub(super) fn write_details(out: &mut Vec<u8>, origin: Instant, batch: Details<'_>, opening_count: usize) -> usize {
    let elapsed = |time: Instant| micros(time.duration_since(origin));
    for q in batch.queries {
        let args = query_args(q);
        wire::CompactQueryRow {
            object: q.object, elapsed: elapsed(q.captured), query: q.query,
            value_type: q.value_type, available: 1, value: q.value,
        }.write(out, std::mem::size_of_val(args));
        for arg in args { out.extend_from_slice(&arg.to_le_bytes()); }
    }
    let (opening, regular) = batch.controllers.split_at(opening_count);
    write_controllers(out, origin, opening, true, true);
    write_controllers(out, origin, regular, false, false);
    let coverage = batch.coverage;
    wire::CoverageRow {
        scope: coverage.scope, query_dropped: coverage.query_dropped,
        controller_dropped: coverage.controller_dropped, unavailable_queries: coverage.unavailable_queries,
    }.write(out);
    let scope = out.len() - wire::COVERAGE.payload;
    for g in batch.geometry {
        wire::GeometryRow {
            object: g.object, update: g.update, elapsed: elapsed(g.captured), kind: g.kind,
            availability: g.availability, version: 1, reserved: 0, args: g.args,
            node: g.node, floats: g.floats, ints: g.ints, padding: 0,
        }.write(out);
    }
    let geometry = batch.geometry_coverage;
    wire::GeometryCoverageRow {
        dropped: geometry.dropped, deduplicated: geometry.deduplicated, unavailable: geometry.unavailable,
    }.write(out);
    scope
}

pub(super) fn write_counters<const N: usize>(bytes: &mut [u8], counters: [u64; N]) {
    debug_assert_eq!(bytes.len(), N * 8);
    for (field, value) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(counters) {
        field.copy_from_slice(&value.to_le_bytes());
    }
}

pub(super) fn micros(duration: Duration) -> u64 {
    duration.as_micros().min(u64::MAX as u128) as u64
}
pub(super) fn slot_mask<T, const N: usize>(slots: &[Option<T>; N]) -> u16 {
    bit_mask(slots.iter().map(Option::is_some))
}
pub(super) fn bit_mask(bits: impl IntoIterator<Item = bool>) -> u16 {
    bits.into_iter().enumerate().fold(0, |mask, (i, set)| mask | (u16::from(set) << i))
}
/// Each optional field contributes both its presence bit and its byte count.
pub(super) fn fighter_layout(f: &FighterSample) -> (u16, usize) {
    let extra = &f.additional;
    let surfaces = extra.surfaces.iter().flatten().count();
    let sizes = [
        f.hitstop.map_or(0, |_| 8),
        f.reaction.map_or(0, |_| 4),
        f.shield_stun.map_or(0, |_| 4),
        extra.shield.map_or(0, |_| 8),
        extra.jumps.map_or(0, |_| 8),
        extra.hit_status.map_or(0, |_| 4),
        f.stocks.map_or(0, |_| 8),
        extra.battle.map_or(0, |b| 24 + b.capture_targets.iter().flatten().count() * 4),
        if surfaces == 0 { 0 } else { 1 + surfaces * 24 },
    ];
    (bit_mask(sizes.iter().map(|&size| size != 0)), FIGHTER_BASE_LEN + sizes.iter().sum::<usize>())
}

pub(super) fn write_fighter(out: &mut Vec<u8>, f: &FighterSample, options: u16) {
    write_le!(out, f.id, f.kind, f.team, f.status, f.previous_status, f.situation, f.motion);
    write_le!(out, f.frame, f.rate, f.position[0], f.position[1], f.facing, f.velocity[0], f.velocity[1], f.damage);
    out.push(bit_mask([f.stopped, f.damage_stop, f.capture, f.capture_links[0], f.capture_links[1]]) as u8);
    out.push(bit_mask(f.additional.ground_contact) as u8);
    write_le!(out, bit_mask(f.additional.transitions), options);
    write_optional(out, f.hitstop.map(u64::to_le_bytes));
    write_optional(out, f.reaction.map(f32::to_le_bytes));
    write_optional(out, f.shield_stun.map(i32::to_le_bytes));
    if let Some(shield) = f.additional.shield { write_le!(out, shield.current, shield.maximum); }
    if let Some(jumps) = f.additional.jumps { write_le!(out, jumps.used, jumps.maximum); }
    write_optional(out, f.additional.hit_status.map(i32::to_le_bytes));
    write_optional(out, f.stocks.map(u64::to_le_bytes));
    if let Some(battle) = f.additional.battle {
        write_le!(out, battle.entry_id, battle.position_z, battle.scale, battle.motion_end);
        out.push(bit_mask([battle.cancel_enabled, battle.passable_ground, battle.infliction_hit]) as u8);
        write_le!(out, battle.active_attacks, (slot_mask(&battle.capture_targets) as u8));
        for target in battle.capture_targets.into_iter().flatten() { write_le!(out, target); }
        out.extend_from_slice(&battle.dead_area.to_le_bytes());
    }
    if f.additional.surfaces.iter().any(Option::is_some) {
        out.push(slot_mask(&f.additional.surfaces) as u8);
        for surface in f.additional.surfaces.iter().flatten() {
            for value in surface.position.into_iter().chain(surface.normal) {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(&surface.material.to_le_bytes());
        }
    }
}
pub(super) fn input_len(input: &InputMetadata) -> usize {
    5 + states_len(input.physical.is_some(), input.mapped.is_some())
}
pub(super) fn write_input(out: &mut Vec<u8>, input: &InputMetadata) {
    let flags = bit_mask([input.physical.is_some(), input.mapped.is_some()]) as u8;
    write_le!(out, input.controller_id, flags);
    write_states(out, input.physical, input.mapped);
}

pub(super) fn write_optional<const N: usize>(out: &mut Vec<u8>, bytes: Option<[u8; N]>) {
    if let Some(bytes) = bytes {
        out.extend_from_slice(&bytes);
    }
}

fn write_states(out: &mut Vec<u8>, physical: Option<ControllerState>, mapped: Option<ControllerState>) {
    for state in [physical, mapped].into_iter().flatten() {
        write_le!(out, state.buttons);
        for value in state.sticks.into_iter().chain(state.triggers) {
            write_le!(out, value);
        }
    }
}
