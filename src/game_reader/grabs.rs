//! Guarded grab capsules. Local entry metadata and collision-object geometry
//! are copied separately; unavailable or changing geometry is never an empty grab.
//! Layout candidate: SSBUArena/ssbu-arena 4940d0ca68c19d0310c8b1bb75d75b5387e58454,
//! fighter_sdk/replay_state.c:321–355; getter instructions checked on live 13.0.5.
#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};

pub const CAPACITY: usize = 16;
#[cfg(not(test))]
static VERIFIED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    UnsupportedLayout,
    Unreadable,
    InvalidLayout,
    InvalidGeometry,
    Changed,
}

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

fn bytes<const N: usize>(
    base: usize,
    offset: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<[u8; N], ReadError> {
    let address = base.checked_add(offset).ok_or(ReadError::Unreadable)?;
    address.checked_add(N).ok_or(ReadError::Unreadable)?;
    let mut data = [0; N];
    if !read(address, &mut data) {
        return Err(ReadError::Unreadable);
    }
    Ok(data)
}

fn pointer(
    base: usize,
    offset: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<usize, ReadError> {
    let value = usize::from_le_bytes(bytes(base, offset, read)?);
    if value < 0x10000 || value % 8 != 0 {
        return Err(ReadError::InvalidLayout);
    }
    Ok(value)
}

fn collect(
    object: u32,
    accessor: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<Snapshot, ReadError> {
    let module = pointer(accessor, 0x158, read)?;
    let count_bytes = bytes::<8>(module, 0x10, read)?;
    let count = u64::from_le_bytes(count_bytes);
    if count > CAPACITY as u64 {
        return Err(ReadError::InvalidLayout);
    }
    let suppressed = bytes::<1>(module, 0x36f, read)?;
    let mut snapshot = Snapshot {
        object,
        count: count as usize,
        slots: [None; CAPACITY],
    };
    if count == 0 {
        if bytes::<8>(module, 0x10, read)? != count_bytes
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
            let collision = pointer(collision_part, 0x30 + slot * 8, read)?;
            let data = bytes::<0xbc>(collision, 0, read)?;
            let float = |offset| f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap());
            let start = [float(0x10), float(0x14), float(0x18)];
            let delta = [float(0xb0), float(0xb4), float(0xb8)];
            let end = std::array::from_fn(|i| start[i] + delta[i]);
            let radius = float(0xa0);
            if !start
                .iter()
                .chain(end.iter())
                .chain(std::iter::once(&radius))
                .all(|v| v.is_finite())
                || radius <= 0.
            {
                return Err(ReadError::InvalidGeometry);
            }
            if bytes::<0xbc>(collision, 0, read)? != data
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
        || pointer(module, 0x18, read)? != entries
        || bytes::<8>(module, 0x10, read)? != count_bytes
        || bytes::<1>(module, 0x36f, read)? != suppressed
    {
        return Err(ReadError::Changed);
    }
    Ok(snapshot)
}

#[cfg(not(test))]
pub(crate) fn init() {
    let Some(base) = super::memory::main_base() else {
        return;
    };
    let guards = [
        (0x2027bb0, 0xf940ac00u32),
        (0x45be20, 0xf9400c08),
        (0x45be24, 0x52800a09),
        (0x45be28, 0x9b292029),
        (0x45be2c, 0xb9404129),
        (0x45bec0, 0xf9400c08),
        (0x45becc, 0xb9404108),
        (0x45bee0, 0xf9400c08),
        (0x45beec, 0xbd402100),
        (0x45bf38, 0xf9403808),
        (0x45bf40, 0xf9401900),
    ];
    let verified = guards.into_iter().all(|(offset, word)| {
        let mut actual = [0; 4];
        base.checked_add(offset).is_some_and(|address|
            unsafe { super::memory::copy(address, &mut actual) } && u32::from_le_bytes(actual) == word)
    });
    VERIFIED.store(verified, Ordering::Release);
}

/// # Safety
/// Call only under the synchronous native callback lease, excluding teardown.
#[cfg(not(test))]
pub unsafe fn read(object: u32) -> Result<Snapshot, ReadError> {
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
    let result = collect(object, accessor as usize, &mut super::memory::snapshot_reader())?;
    if !super::native::is_active(object)
        || super::native::module_accessor(object) != accessor
        || super::native::battle_object_id(accessor) != object
        || super::native::status_kind(accessor) != status
    {
        return Err(ReadError::Changed);
    }
    Ok(result)
}

impl Snapshot {
    /// Grab collision endpoints and radius are already in world units.
    pub(crate) fn forecast(
        &self,
        startup: bool,
        velocity: [f32; 2],
        defender: impl FnOnce() -> Option<(
            kirby_assist_core::shared::observations::projectile_geometry::BodyBounds, [f32; 2]
        )>,
    ) -> kirby_assist_core::policies::spot_dodge::GrabForecast {
        use kirby_assist_core::policies::spot_dodge::GrabForecast::*;
        use kirby_assist_core::shared::observations::projectile_geometry::{body_contact, Hitbox};
        let slots = &self.slots[..self.count];
        if slots.iter().flatten().any(|g| g.suppressed) { return NoContact; }
        if !slots.iter().flatten().any(|g| g.active) {
            return if startup { Estimate } else { NoContact };
        }
        let Some((body, own_velocity)) = defender() else { return NoContact };
        let mut earliest: Option<f32> = None;
        for grab in slots.iter().flatten().filter(|g| g.active && g.situation_mask & 1 != 0) {
            let Some((start, end, radius)) = grab.geometry else { continue };
            let hit = Hitbox { start, end, radius, velocity };
            if let Some(time) = body_contact(hit, body.origin, own_velocity, body.dimensions,
                kirby_assist_core::fighters::fighter_tuning::MAX_GRAB_DODGE_LOOKAHEAD_FRAMES, [None; 2]) {
                earliest = Some(earliest.map_or(time, |old| old.min(time)));
            }
        }
        earliest.map_or(NoContact, Contact)
    }
}
