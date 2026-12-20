//! On-demand group-zero hurtbox capsules for the guarded 13.0.5 layout.
//! Native instruction evidence: TrainingRoomsForUltimate 23d59018e85e3f92a9571eb062ae1e2c41776e13,
//! tests/core06_hitbox.rs, core06_hurtbox_layout_matches_the_owned_elf.
//! Other groups and world-space transforms are not inferred from this layout.
use std::sync::atomic::{AtomicBool, Ordering};

pub const CAPACITY: usize = 64;
static VERIFIED: AtomicBool = AtomicBool::new(false);
static GUARD_FAILURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn guard_failure() -> u64 {
    GUARD_FAILURE.load(Ordering::Acquire)
}
const GUARDS: [(usize, u32); 14] = [
    (0x203db10, 0xf9405800),
    (0x469af0, 0xf9403009),
    (0x469af4, 0x321e0fea),
    (0x469b00, 0x78c06d4b),
    (0x469b18, 0x52800a0d),
    (0x469b1c, 0x9100118c),
    (0x469b28, 0xf940380f),
    (0x468494, 0x71000d7f),
    (0x4684c0, 0xbd400b00),
    (0x4684e0, 0xf9401703),
    (0x4684e8, 0xbd401700),
    (0x46851c, 0xbd402300),
    (0x469540, 0xb9807818),
    (0x46a8bc, 0x79c00d00),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hurtbox {
    pub part: u32,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub radius: f32,
    pub bone: u64,
    pub raw_status: i32,
    /// Whole, global and part status combined; status 3 disables the part.
    pub effective_status: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    UnsupportedLayout,
    Unreadable,
    InvalidLayout,
    InvalidGeometry,
    Changed,
}

pub struct HurtboxSnapshot {
    pub object: u32,
    /// Disabled parts remain present with their status, never omitted as missing.
    pub parts: [Option<Hurtbox>; CAPACITY],
    pub count: usize,
    /// Diagnostic provenance only; never dereference this after the callback.
    pub source_parts: usize,
}

fn bytes<const N: usize>(
    address: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<[u8; N], ReadError> {
    address.checked_add(N).ok_or(ReadError::Unreadable)?;
    let mut out = [0; N];
    if !read(address, &mut out) {
        return Err(ReadError::Unreadable);
    }
    Ok(out)
}
fn pointer(
    address: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<usize, ReadError> {
    let value = usize::from_le_bytes(bytes(address, read)?);
    if value < 0x10000 || value % 8 != 0 {
        return Err(ReadError::InvalidLayout);
    }
    Ok(value)
}
fn at(base: usize, offset: usize) -> Result<usize, ReadError> {
    base.checked_add(offset).ok_or(ReadError::Unreadable)
}

#[cfg(test)]
fn verify(base: usize, read: &mut impl FnMut(usize, &mut [u8]) -> bool) -> bool {
    base != 0
        && GUARDS.iter().all(|&(offset, word)| {
            at(base, offset)
                .ok()
                .and_then(|address| bytes::<4>(address, read).ok())
                .is_some_and(|actual| u32::from_le_bytes(actual) == word)
        })
}

fn collect(
    object: u32,
    accessor: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<HurtboxSnapshot, ReadError> {
    let module_slot = at(accessor, 0xb0)?;
    let module = pointer(module_slot, read)?;
    let groups = pointer(at(module, 0x60)?, read)?;
    let parts = pointer(at(module, 0x70)?, read)?;
    let total = i32::from_le_bytes(bytes(at(module, 0x78)?, read)?);
    let group = bytes::<0x3c>(groups, read)?;
    let first = i16::from_le_bytes(group[4..6].try_into().unwrap());
    let count = i16::from_le_bytes(group[6..8].try_into().unwrap());
    if first < 0
        || count < 0
        || count as usize > CAPACITY
        || total < 0
        || i32::from(first) + i32::from(count) > total
    {
        return Err(ReadError::InvalidLayout);
    }
    let whole = i32::from_le_bytes(group[0x1c..0x20].try_into().unwrap()).max(0);
    let global = i32::from_le_bytes(group[0x20..0x24].try_into().unwrap());
    if !(0..=3).contains(&whole) || !(0..=3).contains(&global) {
        return Err(ReadError::InvalidLayout);
    }
    let mut snapshot = HurtboxSnapshot {
        object,
        parts: [None; CAPACITY],
        count: count as usize,
        source_parts: parts,
    };
    for index in 0..count as usize {
        let part = first as usize + index;
        let address = at(
            parts,
            part.checked_mul(0x50).ok_or(ReadError::InvalidLayout)?,
        )?;
        let data = bytes::<0x50>(address, read)?;
        let float = |offset| f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
        let start = [float(8), float(12), float(16)];
        let end = [float(20), float(24), float(28)];
        let radius = float(32);
        let raw_status = i32::from_le_bytes(data[..4].try_into().unwrap());
        if !start
            .iter()
            .chain(end.iter())
            .chain(std::iter::once(&radius))
            .all(|v| v.is_finite())
            || radius < 0.
            || !(0..=3).contains(&raw_status)
        {
            return Err(ReadError::InvalidGeometry);
        }
        snapshot.parts[index] = Some(Hurtbox {
            part: part as u32,
            start,
            end,
            radius,
            bone: u64::from_le_bytes(data[0x28..0x30].try_into().unwrap()),
            raw_status,
            effective_status: raw_status.max(whole).max(global),
        });
        if bytes::<0x50>(address, read)? != data {
            return Err(ReadError::Changed);
        }
    }
    if pointer(module_slot, read)? != module
        || pointer(at(module, 0x60)?, read)? != groups
        || pointer(at(module, 0x70)?, read)? != parts
        || i32::from_le_bytes(bytes(at(module, 0x78)?, read)?) != total
        || bytes::<0x3c>(groups, read)? != group
    {
        return Err(ReadError::Changed);
    }
    Ok(snapshot)
}

#[cfg(not(test))]
pub(crate) fn init() {
    let Some(base) = super::memory::main_base() else {
        GUARD_FAILURE.store(GUARDS.len() as u64 + 1, Ordering::Release);
        return;
    };
    let mut failure = 0;
    for (index, &(offset, expected)) in GUARDS.iter().enumerate() {
        let actual = at(base, offset)
            .ok()
            .and_then(|address| bytes::<4>(address, &mut native_read).ok());
        if actual.is_none_or(|actual| u32::from_le_bytes(actual) != expected) {
            failure = index as u64 + 1;
            break;
        }
    }
    GUARD_FAILURE.store(failure, Ordering::Release);
    VERIFIED.store(base != 0 && failure == 0, Ordering::Release);
}

#[cfg(not(test))]
fn native_read(address: usize, out: &mut [u8]) -> bool {
    unsafe { super::memory::copy(address, out) }
}

/// Copy group zero once per requested fighter during a synchronous callback.
/// # Safety
/// Caller must exclude native teardown throughout the read, as for other game queries.
#[cfg(not(test))]
pub unsafe fn read(object: u32) -> Result<HurtboxSnapshot, ReadError> {
    if !VERIFIED.load(Ordering::Acquire) {
        return Err(ReadError::UnsupportedLayout);
    }
    if object >> 28 != 0 || !super::native::is_active(object) {
        return Err(ReadError::Changed);
    }
    let accessor = super::native::module_accessor(object);
    if !super::native::object_pointer_aligned(accessor)
        || super::native::battle_object_id(accessor) != object
    {
        return Err(ReadError::Changed);
    }
    let status = super::native::status_kind(accessor);
    let snapshot = collect(object, accessor as usize, &mut super::memory::snapshot_reader())?;
    if !super::native::is_active(object)
        || super::native::module_accessor(object) != accessor
        || super::native::battle_object_id(accessor) != object
        || super::native::status_kind(accessor) != status
    {
        return Err(ReadError::Changed);
    }
    Ok(snapshot)
}

use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};

impl HurtboxSnapshot {
    /// A partially transformed group would underestimate the fighter's extent.
    pub(crate) fn body(&self, scale: f32, mut world: impl FnMut(u64, [f32; 3]) -> [f32; 3]) -> Body {
        if !(0.01..=10.).contains(&scale) || self.count == 0 || self.count > CAPACITY {
            return Body::Unknown;
        }
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for part in &self.parts[..self.count] {
            let Some(part) = part else { return Body::Unknown };
            if part.effective_status != 0 || part.radius == 0. { continue; }
            let r = part.radius * scale;
            if part.bone == 0 || part.bone >> 40 != 0 || !(0.0 < r && r <= 100.) {
                return Body::Unknown;
            }
            let start = world(part.bone, part.start);
            let end = if part.start == part.end { start } else { world(part.bone, part.end) };
            for axis in 0..3 {
                if !start[axis].is_finite() || !end[axis].is_finite() { return Body::Unknown; }
                lo[axis] = lo[axis].min(start[axis].min(end[axis]) - r);
                hi[axis] = hi[axis].max(start[axis].max(end[axis]) + r);
            }
        }
        if lo[0] == f32::INFINITY { return Body::Inactive; }
        let dimensions = [(hi[0]-lo[0])*0.5, hi[1]-lo[1], (hi[2]-lo[2])*0.5];
        if !dimensions.iter().all(|&v| v > 0. && v <= 500.) { return Body::Unknown; }
        Body::Measured(BodyBounds {
            origin: [lo[0] + dimensions[0], lo[1], lo[2] + dimensions[2]],
            dimensions,
        })
    }
}
