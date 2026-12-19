//! Wire format, record sizes and validation. No callback state or native reads.
use super::*;

pub(super) fn validate_details(
    queries: &[QueryObservation],
    controllers: &[ControllerObservation],
    coverage: Coverage,
    geometry: &[GeometryObservation],
) -> Result<(), RecordingError> {
    for q in queries {
        let valid_args = match q.query {
            id if id == Query::EffectiveButtonOn as u16 =>
                matches!(q.args[0], 0..=3 | 5..=9) && q.args[1..] == [0; 4],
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
    for c in controllers {
        if !(0..8).contains(&c.index)
            || (c.detached && (c.update != 0 || c.object != 0 || c.current || c.physical.is_none()))
            || c.mapped_captured
                .is_some_and(|time| c.mapped.is_none() || time < c.captured)
            || [c.physical, c.mapped].into_iter().flatten().any(|state| {
                state
                    .sticks
                    .into_iter()
                    .chain(state.triggers)
                    .any(|v| !v.is_finite())
            })
        {
            return Err(RecordingError::InvalidObservation);
        }
    }
    for g in geometry {
        if !(1..=7).contains(&g.kind)
            || !(1..=4).contains(&g.availability)
            || g.floats.iter().any(|v| !v.is_finite())
            || (g.kind == 7 && (g.args[0] >= 16 || g.args[1] != 0 || (g.availability == 1 && g.floats[6] <= 0.)
                || g.floats[7..].iter().any(|v| *v != 0.) || !(0..=65535).contains(&g.ints[0])
                || !(0..=255).contains(&g.ints[1]) || g.ints[2..] != [0; 2]))
            || (g.kind == 6 && (g.args[0] != 0 || g.args[1] >= 64
                || g.floats[6] < 0. || g.floats[7..].iter().any(|v| *v != 0.)
                || !(0..=3).contains(&g.ints[0]) || !(g.ints[0]..=3).contains(&g.ints[1])
                || g.ints[2..] != [0; 2]))
            || ((4..=5).contains(&g.kind)
                && (g.args != [0; 2]
                    || g.floats.iter().any(|v| *v != 0.)
                    || g.ints[1..].iter().any(|v| *v != 0)
                    || (g.kind == 4 && !(0..=1).contains(&g.ints[0]))
                    || (g.kind == 4 && g.ints[0] == 0 && g.node != 0)
                    || (g.kind == 5 && (g.node != 0 || !(0..=3).contains(&g.ints[0])))))
            || (g.availability != 1
                && (g.floats.iter().any(|v| *v != 0.)
                    || g.ints.iter().any(|v| *v != 0)
                    || g.node != 0))
        {
            return Err(RecordingError::InvalidObservation);
        }
    }
    Ok(())
}

pub(super) fn controller_len(c: &ControllerObservation) -> usize {
    25 + usize::from(c.mapped_captured.is_some()) * 8
        + usize::from(c.physical.is_some()) * 32
        + usize::from(c.mapped.is_some()) * 32
}

pub(super) fn write_details(
    out: &mut Vec<u8>,
    origin: Instant,
    queries: &[QueryObservation],
    controllers: &[ControllerObservation],
    coverage: Coverage,
    geometry: &[GeometryObservation],
    geometry_coverage: GeometryCoverage,
) {
    for q in queries {
        write_tlv(out, 1, 72);
        write_le!(
            out,
            q.object,
            q.update,
            micros(q.captured.duration_since(origin)),
            q.query
        );
        out.extend_from_slice(&[q.value_type, 1]);
        for arg in q.args {
            out.extend_from_slice(&arg.to_le_bytes());
        }
        out.extend_from_slice(&q.value.to_le_bytes());
    }
    for c in controllers {
        let len = controller_len(c);
        write_tlv(out, 2, len as u32);
        write_le!(
            out,
            c.index,
            c.object,
            c.update,
            micros(c.captured.duration_since(origin))
        );
        out.push(
            u8::from(c.physical.is_some())
                | (u8::from(c.mapped.is_some()) << 1)
                | (u8::from(c.current) << 2)
                | (u8::from(c.mapped.is_some()) << 3)
                | (u8::from(c.detached) << 4)
                | (u8::from(c.mapped_captured.is_some()) << 5),
        );
        if let Some(time) = c.mapped_captured {
            out.extend_from_slice(&micros(time.duration_since(origin)).to_le_bytes());
        }
        for state in [c.physical, c.mapped].into_iter().flatten() {
            write_controller(out, state);
        }
    }
    write_tlv(out, 3, 16);
    for value in [
        coverage.scope,
        coverage.query_dropped,
        coverage.controller_dropped,
        coverage.unavailable_queries,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    for g in geometry {
        write_tlv(out, 5, 112);
        write_le!(
            out,
            g.object,
            g.update,
            micros(g.captured.duration_since(origin))
        );
        out.extend_from_slice(&[g.kind, g.availability, 1, 0]);
        for arg in g.args {
            out.extend_from_slice(&arg.to_le_bytes());
        }
        out.extend_from_slice(&g.node.to_le_bytes());
        for value in g.floats {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in g.ints {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    write_tlv(out, 6, 12);
    for value in [
        geometry_coverage.dropped,
        geometry_coverage.deduplicated,
        geometry_coverage.unavailable,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

pub(super) fn micros(duration: Duration) -> u64 {
    duration.as_micros().min(u64::MAX as u128) as u64
}
pub(super) fn slot_mask<T, const N: usize>(slots: &[Option<T>; N]) -> u16 {
    slots
        .iter()
        .enumerate()
        .fold(0, |mask, (i, slot)| mask | (u16::from(slot.is_some()) << i))
}
fn bool_mask<const N: usize>(values: &[bool; N]) -> u16 {
    values
        .iter()
        .enumerate()
        .fold(0, |mask, (i, value)| mask | (u16::from(*value) << i))
}
fn fighter_options(f: &FighterSample) -> u16 {
    u16::from(f.hitstop.is_some())
        | (u16::from(f.reaction.is_some()) << 1)
        | (u16::from(f.shield_stun.is_some()) << 2)
        | (u16::from(f.additional.shield.is_some()) << 3)
        | (u16::from(f.additional.jumps.is_some()) << 4)
        | (u16::from(f.additional.hit_status.is_some()) << 5)
        | (u16::from(f.stocks.is_some()) << 6)
        | (u16::from(f.additional.battle.is_some()) << 7)
        | (u16::from(f.additional.surfaces.iter().any(Option::is_some)) << 8)
}
pub(super) fn fighter_len(f: &FighterSample) -> usize {
    FIGHTER_BASE_LEN
        + usize::from(f.hitstop.is_some()) * 8
        + usize::from(f.reaction.is_some()) * 4
        + usize::from(f.shield_stun.is_some()) * 4
        + usize::from(f.additional.shield.is_some()) * 8
        + usize::from(f.additional.jumps.is_some()) * 8
        + usize::from(f.additional.hit_status.is_some()) * 4
        + usize::from(f.stocks.is_some()) * 8
        + f.additional.battle.map_or(0, |battle| {
            24 + battle.capture_targets.iter().flatten().count() * 4
        })
        + if f.additional.surfaces.iter().any(Option::is_some) {
            1 + f.additional.surfaces.iter().flatten().count() * 24
        } else {
            0
        }
}
pub(super) fn write_fighter(out: &mut Vec<u8>, f: &FighterSample) {
    write_le!(out, f.id, f.kind, f.team);
    for value in [f.status, f.previous_status, f.situation] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&f.motion.to_le_bytes());
    for value in [
        f.frame,
        f.rate,
        f.position[0],
        f.position[1],
        f.facing,
        f.velocity[0],
        f.velocity[1],
        f.damage,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.push(bool_mask(&[
        f.stopped,
        f.damage_stop,
        f.capture,
        f.capture_links[0],
        f.capture_links[1],
    ]) as u8);
    out.push(bool_mask(&f.additional.ground_contact) as u8);
    write_le!(
        out,
        bool_mask(&f.additional.transitions),
        fighter_options(f)
    );
    write_optional(out, f.hitstop.map(u64::to_le_bytes));
    write_optional(out, f.reaction.map(f32::to_le_bytes));
    write_optional(out, f.shield_stun.map(i32::to_le_bytes));
    if let Some(value) = f.additional.shield {
        write_le!(out, value.current, value.maximum);
    }
    if let Some(value) = f.additional.jumps {
        write_le!(out, value.used, value.maximum);
    }
    write_optional(out, f.additional.hit_status.map(i32::to_le_bytes));
    write_optional(out, f.stocks.map(u64::to_le_bytes));
    if let Some(battle) = f.additional.battle {
        out.extend_from_slice(&battle.entry_id.to_le_bytes());
        for value in [battle.position_z, battle.scale, battle.motion_end] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.push(bool_mask(&[
            battle.cancel_enabled,
            battle.passable_ground,
            battle.infliction_hit,
        ]) as u8);
        out.extend_from_slice(&battle.active_attacks.to_le_bytes());
        out.push(slot_mask(&battle.capture_targets) as u8);
        for target in battle.capture_targets.into_iter().flatten() {
            out.extend_from_slice(&target.to_le_bytes());
        }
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
    5 + usize::from(input.physical.is_some()) * 32 + usize::from(input.mapped.is_some()) * 32
}
pub(super) fn write_input(out: &mut Vec<u8>, input: &InputMetadata) {
    out.extend_from_slice(&input.controller_id.to_le_bytes());
    out.push(u8::from(input.physical.is_some()) | (u8::from(input.mapped.is_some()) << 1));
    for state in [input.physical, input.mapped].into_iter().flatten() {
        write_controller(out, state);
    }
}

fn write_optional<const N: usize>(out: &mut Vec<u8>, bytes: Option<[u8; N]>) {
    if let Some(bytes) = bytes {
        out.extend_from_slice(&bytes);
    }
}

pub(super) fn write_tlv(out: &mut Vec<u8>, kind: u16, length: u32) {
    write_le!(out, kind, length);
}
fn write_controller(out: &mut Vec<u8>, state: ControllerState) {
    out.extend_from_slice(&state.buttons.to_le_bytes());
    for value in state.sticks.into_iter().chain(state.triggers) {
        out.extend_from_slice(&value.to_le_bytes());
    }
}
