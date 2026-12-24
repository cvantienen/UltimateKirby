//! Guarded grab capsules. Local entry metadata and collision-object geometry
//! are copied separately; unavailable or changing geometry is never an empty grab.
//! Layout candidate: SSBUArena/ssbu-arena 4940d0ca68c19d0310c8b1bb75d75b5387e58454,
//! fighter_sdk/replay_state.c:321–355; getter instructions checked on live 13.0.5.
#[cfg(not(test))]
use std::sync::atomic::{AtomicUsize, Ordering};

pub const CAPACITY: usize = 16;
#[cfg(not(test))]
static VERIFIED_MAIN: AtomicUsize = AtomicUsize::new(0);
const GRAB_VTABLE: usize = 0x4f6d720;
const CAPSULE_VTABLE: usize = 0x4f76250;
const SPHERE_VTABLE: usize = 0x4f76288;

#[cfg(all(not(test), feature = "diagnostic"))]
pub(crate) fn verified() -> bool {
    VERIFIED_MAIN.load(Ordering::Acquire) != 0
}

pub use super::memory::ReadError;
use super::memory::{bytes, pointer};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    pub slot: usize,
    pub active: bool,
    pub suppressed: bool,
    pub bone: u64,
    pub target_status: u16,
    pub situation_mask: u8,
    pub geometry: Option<([f32; 3], [f32; 3], f32)>,
    pub source_collision: usize,
}

pub struct Snapshot {
    pub object: u32,
    pub count: usize,
    pub slots: [Option<Grab>; CAPACITY],
}

fn collect(
    object: u32,
    accessor: usize,
    main: usize,
    allow_spheres: bool,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<Snapshot, ReadError> {
    let module = pointer(accessor, 0x158, read)?;
    let vtable = main.checked_add(GRAB_VTABLE).ok_or(ReadError::InvalidLayout)?;
    if pointer(module, 0, read)? != vtable {
        return Err(ReadError::UnsupportedLayout);
    }
    let count_bytes = bytes::<8>(module, 0x10, read)?;
    let count = u64::from_le_bytes(count_bytes);
    if count > CAPACITY as u64 {
        return Err(ReadError::InvalidLayout);
    }
    let suppressed = bytes::<1>(module, 0x36f, read)?;
    let mut snapshot = Snapshot { object, count: count as usize, slots: [None; CAPACITY] };
    if count == 0 {
        if bytes::<8>(module, 0x10, read)? != count_bytes
            || pointer(module, 0, read)? != vtable
            || pointer(accessor, 0x158, read)? != module
            || bytes::<1>(module, 0x36f, read)? != suppressed
        {
            return Err(ReadError::Changed);
        }
        return Ok(snapshot);
    }
    let entries = pointer(module, 0x18, read)?;
    for slot in 0..count as usize {
        let offset = slot * 0x50;
        let entry = bytes::<0x50>(entries, offset, read)?;
        let active = u32::from_le_bytes(entry[0x40..0x44].try_into().unwrap()) != 0;
        let mut grab = Grab {
            slot,
            active,
            suppressed: suppressed[0] != 0,
            bone: u64::from_le_bytes(entry[0x28..0x30].try_into().unwrap()),
            target_status: u16::from_le_bytes(entry[0x30..0x32].try_into().unwrap()),
            situation_mask: entry[0x34],
            geometry: None,
            source_collision: 0,
        };
        if active && !grab.suppressed {
            let collision_part = pointer(module, 0x70, read)?;
            // The row may expose fewer shapes than the module has entries.
            // Kirby has four entries but only two shapes for standing grab.
            let bounds = bytes::<8>(collision_part, 8, read)?;
            let first = u32::from_le_bytes(bounds[..4].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(bounds[4..].try_into().unwrap()) as usize;
            if first > slot || len > snapshot.count || slot - first >= len || first + len > snapshot.count {
                return Err(ReadError::InvalidLayout);
            }
            let collision = pointer(collision_part, 0x30 + slot * 8, read)?;
            let capsule = main.checked_add(CAPSULE_VTABLE).ok_or(ReadError::InvalidLayout)?;
            let shape = pointer(collision, 0, read)?;
            let sphere = allow_spheres && main.checked_add(SPHERE_VTABLE) == Some(shape);
            if shape != capsule && !sphere {
                return Err(ReadError::UnsupportedLayout);
            }
            let data = bytes::<0xbc>(collision, 0, read)?;
            if data[132] != 1 || usize::from_le_bytes(data[..8].try_into().unwrap()) != shape {
                return Err(ReadError::Changed);
            }
            let float = |offset| f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
            // The sphere getter returns +0x10. Its capsule fields are unused.
            let origin = if sphere { 0x10 } else { 0x90 };
            let start: [f32; 3] = std::array::from_fn(|i| float(origin + 4 * i));
            let end = if sphere { start } else { std::array::from_fn(|i| start[i] + float(0xb0 + 4 * i)) };
            let radius = float(0xa0);
            if !start.iter().chain(end.iter()).chain(std::iter::once(&radius)).all(|v| v.is_finite())
                || radius <= 0.
            {
                return Err(ReadError::InvalidGeometry);
            }
            if bytes::<0xbc>(collision, 0, read)? != data
                || bytes::<8>(collision_part, 8, read)? != bounds
                || pointer(module, 0x70, read)? != collision_part
                || pointer(collision_part, 0x30 + slot * 8, read)? != collision
            {
                return Err(ReadError::Changed);
            }
            grab.geometry = Some((start, end, radius));
            grab.source_collision = collision;
        }
        if bytes::<0x50>(entries, offset, read)? != entry {
            return Err(ReadError::Changed);
        }
        snapshot.slots[slot] = Some(grab);
    }
    if pointer(accessor, 0x158, read)? != module
        || pointer(module, 0, read)? != vtable
        || pointer(module, 0x18, read)? != entries
        || bytes::<8>(module, 0x10, read)? != count_bytes
        || bytes::<1>(module, 0x36f, read)? != suppressed
    {
        return Err(ReadError::Changed);
    }
    Ok(snapshot)
}

// The unrelated 0x2027bb0 wrapper can be redirected by a loaded mod.
// Check the active, radius and center dispatchers and their actual targets.
// These are data comparisons only. Never follow or invoke redirected code.
fn supported(main: usize, mut read: impl FnMut(usize, &mut [u8]) -> bool) -> bool {
    let guards: &[(usize, &[u32])] = &[
        (0x2027ad0, &[0xf940ac00, 0xf9400008, 0xf9403d02, 0xd61f0040]),
        (0x2027ae0, &[0xf940ac00, 0xf9400008, 0xf9404102, 0xd61f0040]),
        (0x2027b10, &[0xf940ac00, 0xf9400008, 0xf9404d02, 0xd61f0040]),
        (0x45b940, &[0xf9400808]),
        (0x45b950, &[0x52800a0a, 0xf9400c0b, 0x9b0a2d29, 0xb900413f]),
        (0x45beb0, &[0x394dbc08, 0x34000068, 0x2a1f03e0, 0xd65f03c0,
                     0xf9400c08, 0x52800a09, 0x9b292028, 0xb9404108, 0x7100011f, 0x1a9f07e0, 0xd65f03c0]),
        (0x45bee0, &[0xf9400c08, 0x52800a09, 0x9b292028, 0xbd402100, 0xd65f03c0]),
        (0x45bf38, &[0xf9403808, 0x8b21cd08, 0xf9401900, 0xf9400008, 0xf9401108, 0xd63f0100]),
        (0x45bf70, &[0xf9400c08, 0x52800a09, 0x9b292028, 0xf9401500]),
        (0x51e480, &[0x3dc02c00, 0x3dc0a502, 0x3dc02401]),
    ];
    for &(offset, words) in guards {
        let Some(address) = main.checked_add(offset) else { return false };
        let mut buf = [0u8; 64];
        let data = &mut buf[..words.len() * 4];
        if !read(address, data) || data.as_chunks::<4>().0.iter().zip(words).any(|(b, w)| *b != w.to_le_bytes()) {
            return false;
        }
    }
    for (slot, method) in [
        (GRAB_VTABLE + 0x50, 0x45b940), (GRAB_VTABLE + 0x78, 0x45beb0),
        (GRAB_VTABLE + 0x80, 0x45bee0), (GRAB_VTABLE + 0x98, 0x45bf30),
        (GRAB_VTABLE + 0xa8, 0x45bf70), (CAPSULE_VTABLE + 0x20, 0x51e460),
    ] {
        let Some(expected) = main.checked_add(method) else { return false };
        if pointer(main, slot, &mut read) != Ok(expected) { return false; }
    }
    true
}

#[cfg(not(test))]
pub(crate) fn init() {
    if super::frame_clock::counter().is_none() { return; }
    let Some(base) = super::memory::main_base() else { return };
    if supported(base, |addr, out| unsafe { super::memory::copy(addr, out) }) {
        VERIFIED_MAIN.store(base, Ordering::Release);
    }
}

/// # Safety
/// Call only under the synchronous native callback lease, excluding teardown.
#[cfg(not(test))]
pub unsafe fn read(object: u32) -> Result<Snapshot, ReadError> {
    let allow_spheres = super::native_volumes::sphere_verified();
    let main = VERIFIED_MAIN.load(Ordering::Acquire);
    super::memory::fighter_snapshot(object, main != 0, |accessor| {
        collect(object, accessor, main, allow_spheres, &mut super::memory::snapshot_reader())
    })
}

impl Snapshot {
    /// Grab collision endpoints and radius are already in world units.
    pub(crate) fn forecast(
        &self,
        startup: bool,
        velocity: [f32; 2],
        defender: impl FnOnce() -> Option<(
            kirby_assist_core::shared::observations::projectile_geometry::BodyBounds,
            [f32; 2],
        )>,
    ) -> kirby_assist_core::assistance::spot_dodge::GrabForecast {
        use kirby_assist_core::assistance::spot_dodge::GrabForecast::*;
        use kirby_assist_core::shared::observations::projectile_geometry::{body_contact, Hitbox};
        let slots = &self.slots[..self.count];
        if slots.iter().flatten().any(|g| g.suppressed) {
            return NoContact;
        }
        if !slots.iter().flatten().any(|g| g.active) {
            return if startup { Estimate } else { NoContact };
        }
        let Some((body, own_velocity)) = defender() else {
            return NoContact;
        };
        let mut earliest: Option<f32> = None;
        for grab in slots.iter().flatten().filter(|g| g.active && g.situation_mask & 1 != 0) {
            let Some((start, end, radius)) = grab.geometry else {
                continue;
            };
            let hit = Hitbox { start, end, radius, velocity };
            if let Some(time) = body_contact(
                hit,
                body.origin,
                own_velocity,
                body.dimensions,
                kirby_assist_core::config::fighter::MAX_GRAB_DODGE_LOOKAHEAD_FRAMES,
                [None; 2],
            ) {
                earliest = Some(earliest.map_or(time, |old| old.min(time)));
            }
        }
        earliest.map_or(NoContact, Contact)
    }
}
