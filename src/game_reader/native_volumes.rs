//! SSBU 13.0.5 collision snapshots. No calls through discovered addresses.
//! Entry offsets and world objects come from separate native arrays. Only
//! publish a shape after rechecking both links under the same callback lease.
use super::memory::{bytes, pointer, ReadError};
#[cfg(not(test))]
use super::{memory, volume_layout as layout};

pub(crate) const GROUPS: usize = 5;
pub(crate) const PARTS: usize = 64;
const MODULES: [usize; 4] = [0x100, 0x108, 0x110, 0xe0];
const VTABLES: [usize; 4] = [0x4f72a90, 0x4f72fc0, 0x4f731f0, 0x4f726a0];

#[derive(Default)]
pub(crate) struct Evidence {
    pub stage: u64,
    pub method: u64,
    pub related: u64,
    pub check: u64,
    pub fields: u64,
}

pub(crate) struct Snapshot {
    pub local: [f32; 7],
    pub bone: u64,
    pub world: Result<World, ReadError>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct World {
    pub shape: [f32; 7],
    pub axes: Option<[f32; 9]>,
    pub scale: [f32; 3],
}

impl World {
    /// A held guard has coincident endpoints. Use the inscribed sphere
    /// during nonuniform scaling so empty corners never become contacts.
    pub(crate) fn bubble(&self) -> Option<kirby_assist_core::shared::observations::projectile_geometry::GuardBubble> {
        use kirby_assist_core::shared::observations::projectile_geometry::GuardBubble;
        let basis = self.axes?;
        let [x, y, z, x2, y2, z2, radius] = self.shape;
        if [x, y, z] != [x2, y2, z2] || !self.shape.iter().all(|v| v.is_finite()) || radius <= 0. {
            return None;
        }
        // The reader checks axis lengths. Reject shear before using the
        // shortest principal radius as a lower bound.
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            let dot: f32 = (0..3).map(|i| basis[a*3 + i] * basis[b*3 + i]).sum();
            if !dot.is_finite() || dot.abs() > 0.0001 * self.scale[a] * self.scale[b] { return None; }
        }
        let radius = radius * self.scale.into_iter().reduce(f32::min)?;
        (radius > 0. && radius <= 100.).then_some(GuardBubble { center: [x, y, z], radius })
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use std::sync::OnceLock;
    struct Guards {
        main: usize,
        enabled: [bool; 4],
        scalars: [bool; 3],
    }
    static GUARDS: OnceLock<Guards> = OnceLock::new();

    pub(crate) fn init() {
        // init_counter checks the display version and data mapping first.
        if crate::game_reader::frame_clock::counter().is_none() {
            return;
        }
        let Some(main) = memory::main_base() else {
            return;
        };
        // Skyline may split the main executable mapping at a hook page.
        // Check permissions on each individual window rather than requiring
        // one uninterrupted region from the base to all the getter RVAs.
        let code = |offset: usize, data: &mut [u8]| {
            main.checked_add(offset).is_some_and(|pc| {
                memory::query(pc).is_some_and(|m| m.permissions == 5 && m.contains(pc, data.len()))
                    && unsafe { memory::copy(pc, data) }
            })
        };
        let matches = |checks: &[layout::Guard]| {
            checks.iter().all(|&(rva, n, expected)| {
                let mut buf = [0; 160];
                let Some(data) = buf.get_mut(..n * 4) else {
                    return false;
                };
                code(rva, data) && layout::checksum(data) == expected
            })
        };
        let dispatch = |pc, field, slot, register| {
            let mut words = [0; 16];
            code(pc, &mut words) && layout::dispatch(&words, field, slot, register)
        };
        let slots = |module: usize, entries: &[(usize, usize)]| {
            entries.iter().all(|&(slot, rva)| {
                let mut raw = [0; 8];
                (unsafe { memory::copy(main + VTABLES[module] + slot, &mut raw) })
                    && usize::from_le_bytes(raw) == main + rva
            })
        };
        let center_matches = |vt: usize, center: usize| {
            let mut raw = [0; 8];
            (unsafe { memory::copy(main + vt + 0x20, &mut raw) })
                && usize::from_le_bytes(raw) == main + center
        };
        let defense = matches(layout::DEFENSE) && center_matches(0x4f76250, 0x51e460);
        let scalar = matches(layout::SCALARS);
        let mut enabled = [false; 4];
        let mut scalars = [false; 3];
        for (module, pc) in [0x2075100, 0x207c8c0, 0x2078cf0].into_iter().enumerate() {
            let field = MODULES[module];
            enabled[module] = defense
                && dispatch(pc, field, 0x88, 3)
                && dispatch(pc + 0x180, field, 0x148, 2)
                && dispatch(pc + 0x1f0, field, 0x198, 3)
                && dispatch(pc + 0x210, field, 0x1a8, 1)
                && slots(
                    module,
                    &[
                        (0x88, 0x4c5de0),
                        (0x148, 0x4c6190),
                        (0x198, 0x4c6a80),
                        (0x1a8, 0x4c6af0),
                    ],
                );
            scalars[module] = scalar
                && slots(
                    module,
                    &[
                        (0x120, 0x4c6120),
                        (0xc0, 0x4c5fa0),
                        (0x1a0, 0x4c6ad0),
                        (0x1b0, 0x4c6b00),
                        (0xf0, 0x4c6060),
                        (0x100, 0x4c60a0),
                        (0x110, 0x4c60e0),
                    ],
                );
        }
        enabled[3] = matches(layout::SEARCH)
            && center_matches(0x4f76288, 0x51d6a0)
            && dispatch(0x20702f0, 0xe0, 0x78, 1)
            && dispatch(0x2070300, 0xe0, 0x80, 2)
            && dispatch(0x2070310, 0xe0, 0x88, 2)
            && slots(
                3,
                &[
                    (0x78, 0x4c02d0),
                    (0x80, 0x4c02e0),
                    (0x88, 0x4c0310),
                    (0xb0, 0x4c0400),
                ],
            );
        let _ = GUARDS.set(Guards {
            main,
            enabled,
            scalars,
        });
    }

    pub(crate) fn bucket_verified() -> bool {
        GUARDS.get().is_some_and(|guards| guards.enabled[1] && guards.enabled[2])
    }

    pub(crate) fn sphere_verified() -> bool {
        GUARDS.get().is_some_and(|guards| guards.enabled[3])
    }

    // Verify the module type before using native part selectors, even for
    // inactive slots. Empty/dummy implementations have different vtables.
    pub(crate) unsafe fn capacity(accessor: usize, module: usize) -> Option<usize> {
        let guards = GUARDS.get()?;
        if !*guards.enabled.get(module)? {
            return None;
        }
        let mut read = memory::snapshot_reader();
        let base = pointer(accessor, MODULES[module], &mut read).ok()?;
        if pointer(base, 0, &mut read).ok()? != guards.main + VTABLES[module] {
            return None;
        }
        let search = module == 3;
        let offset = if search { 0x320 } else { 0x10 };
        let count = usize::from_le_bytes(bytes(base, offset, &mut read).ok()?);
        let bound = if search { PARTS } else { GROUPS };
        if count > bound {
            return None;
        }
        if count != 0 {
            let table = pointer(base, offset + 8, &mut read).ok()?;
            if search {
                if !memory::readable(table, count * 96) {
                    return None;
                }
            } else {
                // is_shield indexes first + part without checking the allocation.
                // Validate every group before the caller enumerates any slot.
                let total = usize::from_le_bytes(bytes(base, 0x20, &mut read).ok()?);
                if total > PARTS {
                    return None;
                }
                if total > 0 && !memory::readable(pointer(base, 0x28, &mut read).ok()?, total * 80) {
                    return None;
                }
                for group in 0..count {
                    let g = bytes::<8>(table, group * 52, &mut read).ok()?;
                    let first = i16::from_le_bytes([g[4], g[5]]);
                    let size = i16::from_le_bytes([g[6], g[7]]);
                    if size < 0 || size > 0 && (first < 0 || first as usize + size as usize > total) {
                        return None;
                    }
                }
            }
        }
        (pointer(accessor, MODULES[module], &mut read).ok()? == base).then_some(count)
    }

    pub(crate) unsafe fn group_values(
        accessor: usize,
        module: usize,
        group: usize,
        limit: f32,
    ) -> Option<[Option<f32>; 6]> {
        let guards = GUARDS.get()?;
        if !*guards.scalars.get(module)? || !guards.enabled[module] || group >= GROUPS || !limit.is_finite() {
            return None;
        }
        let mut read = memory::snapshot_reader();
        let base = pointer(accessor, MODULES[module], &mut read).ok()?;
        if pointer(base, 0, &mut read).ok()? != guards.main + VTABLES[module]
            || group >= usize::from_le_bytes(bytes(base, 0x10, &mut read).ok()?)
        {
            return None;
        }
        let groups = pointer(base, 0x18, &mut read).ok()?;
        let data = bytes::<52>(groups, group * 52, &mut read).ok()?;
        let mul = f32::from_le_bytes(bytes(base, 0x80, &mut read).ok()?);
        if (float(&data, 32) * mul).to_bits() != limit.to_bits()
            || bytes::<52>(groups, group * 52, &mut read).ok()? != data
            || pointer(base, 0x18, &mut read).ok()? != groups
            || pointer(accessor, MODULES[module], &mut read).ok()? != base
        {
            return None;
        }
        Some([20, 16, 8, 24, 28, 36].map(|offset| {
            let v = float(&data, offset);
            v.is_finite().then_some(v)
        }))
    }

    pub(crate) unsafe fn snapshot(
        accessor: usize,
        module: usize,
        group: usize,
        part: usize,
        evidence: &mut Evidence,
    ) -> Result<Snapshot, ReadError> {
        let guards = GUARDS.get().ok_or(ReadError::UnsupportedLayout)?;
        evidence.stage = 1;
        if !guards.enabled.get(module).copied().unwrap_or(false) {
            return Err(ReadError::UnsupportedLayout);
        }
        let mut read = memory::snapshot_reader();
        evidence.stage = 3;
        let base = pointer(accessor, MODULES[module], &mut read)?;
        if pointer(base, 0, &mut read)? != guards.main + VTABLES[module] {
            return Err(ReadError::UnsupportedLayout);
        }
        let search = module == 3;
        let (rva, _, check) = if search {
            layout::SEARCH[0]
        } else {
            layout::DEFENSE[0]
        };
        evidence.stage = 6;
        evidence.method = rva as u64;
        evidence.related = if search { 0x4c0400 } else { 0x51e460 };
        evidence.check = check;
        evidence.fields = if search {
            0x328 | 96 << 10 | 48 << 20 | 16 << 30 | 32 << 40
        } else {
            0x18 | 52 << 10
        };
        let data = collect(guards.main, base, search, group, part, &mut read)?;
        if pointer(accessor, MODULES[module], &mut read)? != base
            || pointer(base, 0, &mut read)? != guards.main + VTABLES[module]
        {
            return Err(ReadError::Changed);
        }
        Ok(data)
    }
}
#[cfg(not(test))]
pub(super) use live::{bucket_verified, capacity, group_values, init, snapshot, sphere_verified};

fn float(buf: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
}
fn vector(buf: &[u8], offset: usize) -> [f32; 3] {
    [float(buf, offset), float(buf, offset + 4), float(buf, offset + 8)]
}
fn word(buf: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap())
}

fn collect(
    main: usize,
    base: usize,
    search: bool,
    group: usize,
    part: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<Snapshot, ReadError> {
    use ReadError::*;
    if group >= GROUPS || part >= PARTS || (search && group != 0) {
        return Err(InvalidLayout);
    }
    let (header, sleep, stride) = if search {
        (0x320, 0x39a, 96)
    } else {
        (0x20, 0x7f, 80)
    };
    let capacity = usize::from_le_bytes(bytes(base, header, read)?);
    if capacity > PARTS || bytes::<1>(base, sleep, read)? != [0] {
        return Err(InvalidLayout);
    }
    let groups = if search {
        None
    } else {
        let n = usize::from_le_bytes(bytes(base, 0x10, read)?);
        if n > GROUPS || group >= n {
            return Err(InvalidLayout);
        }
        let groups = pointer(base, 0x18, read)?;
        Some((groups, n, bytes::<8>(groups, group * 52, read)?))
    };
    let mut index = part;
    if let Some((_, _, g)) = groups {
        let first = i16::from_le_bytes([g[4], g[5]]);
        let count = i16::from_le_bytes([g[6], g[7]]);
        if first < 0 || count <= 0 || part >= count as usize || first as usize + count as usize > capacity {
            return Err(InvalidLayout);
        }
        index += first as usize;
    }
    if index >= capacity {
        return Err(InvalidLayout);
    }
    let entries = pointer(base, header + 8, read)?;
    let at = entries.checked_add(index * stride).ok_or(InvalidLayout)?;
    let mut entry = [0; 96];
    if !read(at, &mut entry[..stride]) {
        return Err(Unreadable);
    }
    if word(&entry, if search { 0 } else { 64 }) == 0 {
        return Err(Changed);
    }
    let row = groups.map_or_else(|| word(&entry, 80), |(_, _, g)| word(&g, 0));
    let offset = if search { 16 } else { 0 };
    let [x, y, z] = vector(&entry, offset);
    let [a, b, c] = vector(&entry, offset + 16);
    let local = [x, y, z, a, b, c, float(&entry, offset + 32)];
    let bone = u64::from_le_bytes(entry[offset + 40..offset + 48].try_into().unwrap());
    if !local.iter().all(|v| v.is_finite()) || local[6] <= 0. {
        return Err(InvalidGeometry);
    }
    let world = match world(main, base, search, row, part, at, read) {
        Ok(Some(shape)) => Ok(shape),
        // During startup an entry can be enabled before the collision object
        // is active. Retain only the independently rechecked local entry.
        Ok(None) => Err(Changed),
        Err(Changed) => return Err(Changed),
        Err(error) => Err(error),
    };
    let mut after = [0; 96];
    if !read(at, &mut after[..stride])
        || after != entry
        || pointer(base, header + 8, read)? != entries
        || usize::from_le_bytes(bytes(base, header, read)?) != capacity
        || bytes::<1>(base, sleep, read)? != [0]
    {
        return Err(Changed);
    }
    if let Some((groups, n, g)) = groups {
        if bytes::<8>(groups, group * 52, read)? != g
            || pointer(base, 0x18, read)? != groups
            || usize::from_le_bytes(bytes(base, 0x10, read)?) != n
        {
            return Err(Changed);
        }
    }
    Ok(Snapshot { local, bone, world })
}

fn world(
    main: usize,
    base: usize,
    search: bool,
    row: i32,
    part: usize,
    entry: usize,
    read: &mut impl FnMut(usize, &mut [u8]) -> bool,
) -> Result<Option<World>, ReadError> {
    use ReadError::*;
    let header = if search { 0x20 } else { 0x48 };
    let rows = usize::from_le_bytes(bytes(base, header, read)?);
    if rows > PARTS || row < 0 || row as usize >= rows {
        return Err(InvalidLayout);
    }
    let table = pointer(base, header + 8, read)?;
    let offset = row as usize * 0x2d0;
    let bounds = bytes::<8>(table, offset + 8, read)?;
    let (first, count) = (word(&bounds, 0), word(&bounds, 4));
    if first < 0
        || count <= 0
        || first as usize + count as usize > PARTS
        || !(first as usize..first as usize + count as usize).contains(&part)
    {
        return Err(InvalidLayout);
    }
    let slot = offset + 0x30 + part * 8;
    let ptr = pointer(table, slot, read)?;
    let vt = pointer(ptr, 0, read)?;
    let capsule = vt == main + 0x4f76250;
    if !capsule && !(search && vt == main + 0x4f76288) {
        return Err(UnsupportedLayout);
    }
    // Only the defensive transform has been verified to populate the full
    // axis matrix. The smaller search sphere needs no matrix read.
    let size = if search { 0xc0 } else { 0x110 };
    let mut raw = [0; 0x110];
    let mut after = [0; 0x110];
    if !read(ptr, &mut raw[..size]) || !read(ptr, &mut after[..size]) {
        return Err(Unreadable);
    }
    if raw != after
        || raw[132] > 1
        || pointer(ptr, 0, read)? != vt
        || pointer(table, slot, read)? != ptr
        || bytes::<8>(table, offset + 8, read)? != bounds
        || pointer(base, header + 8, read)? != table
        || usize::from_le_bytes(bytes(base, header, read)?) != rows
    {
        return Err(Changed);
    }
    if raw[132] == 0 {
        return Ok(None);
    }
    // 0x4c3938 stores the exact defensive entry owning this collision.
    if !search && usize::from_le_bytes(raw[32..40].try_into().unwrap()) != entry {
        return Err(Changed);
    }
    // The sphere center getter returns shape + 0x10. Only the capsule
    // center getter reads the 0x90 origin and 0xb0 delta.
    let [x, y, z] = vector(&raw, if capsule { 0x90 } else { 0x10 });
    let [dx, dy, dz] = if capsule { vector(&raw, 0xb0) } else { [0.; 3] };
    let shape = [x, y, z, x + dx, y + dy, z + dz, float(&raw, 0xa0)];
    if !shape.iter().all(|v| v.is_finite()) || shape[6] <= 0. {
        return Err(InvalidGeometry);
    }
    let mut axes = None;
    let mut scale = [1.; 3];
    if !search {
        let basis: [f32; 9] = std::array::from_fn(|i| float(&raw, 0xc0 + (i / 3) * 16 + (i % 3) * 4));
        let lengths = vector(&raw, 0x100);
        if !basis.iter().all(|v| v.is_finite()) || !lengths.iter().all(|v| v.is_finite()) {
            return Err(InvalidGeometry);
        }
        if lengths.iter().all(|&v| v > 0.) {
            for (axis, &length) in basis.chunks_exact(3).zip(&lengths) {
                let norm = axis.iter().map(|v| v * v).sum::<f32>();
                let square = length * length;
                if !norm.is_finite() || !square.is_finite() || (norm - square).abs() > 0.0001 * square.max(1.)
                {
                    return Err(InvalidGeometry);
                }
            }
            axes = Some(basis);
            scale = lengths;
        } else {
            return Err(InvalidGeometry);
        }
    }
    Ok(Some(World { shape, axes, scale }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASE: usize = 0x10000;
    const GROUP: usize = 0x11000;
    const DATA: usize = 0x12000;
    const TABLE: usize = 0x13000;
    const SHAPE: usize = 0x14000;

    fn put<const N: usize>(m: &mut [u8], at: usize, data: [u8; N]) {
        m[at..at + N].copy_from_slice(&data);
    }
    fn read(m: &[u8], at: usize, bytes: &mut [u8]) -> bool {
        let Some(source) = m.get(at..at + bytes.len()) else {
            return false;
        };
        bytes.copy_from_slice(source);
        true
    }

    #[test]
    fn shield_uses_the_live_axis_scale_and_checks_the_owner() {
        let mut m = vec![0u8; SHAPE + 0x110];
        for (offset, value) in [
            (0x10, 5),
            (0x18, GROUP),
            (0x20, 5),
            (0x28, DATA),
            (0x48, 5),
            (0x50, TABLE),
        ] {
            put(&mut m, BASE + offset, value.to_le_bytes());
        }
        put(&mut m, GROUP + 6, 1i16.to_le_bytes());
        put(&mut m, DATA + 32, 1f32.to_le_bytes());
        put(&mut m, DATA + 40, 0x54f934137u64.to_le_bytes());
        m[DATA + 64] = 1;
        m[TABLE + 12] = 1;
        put(&mut m, TABLE + 48, SHAPE.to_le_bytes());
        put(&mut m, SHAPE, 0x4f76250usize.to_le_bytes());
        put(&mut m, SHAPE + 32, DATA.to_le_bytes());
        m[SHAPE + 132] = 1;
        put(&mut m, SHAPE + 0x90, 6.1613f32.to_le_bytes());
        put(&mut m, SHAPE + 0xa0, 1f32.to_le_bytes());
        for scale in [6.1432f32, 2.7246] {
            for offset in [0xc8, 0xd4, 0xe0, 0x100, 0x104, 0x108] {
                put(&mut m, SHAPE + offset, scale.to_le_bytes());
            }
            let snapshot = collect(0, BASE, false, 0, 0, &mut |a, b| read(&m, a, b)).unwrap();
            assert_eq!(snapshot.bone, 0x54f934137);
            let world = snapshot.world.unwrap();
            assert_eq!(world.shape[0], 6.1613);
            assert_eq!(world.shape[6], 1.);
            assert_eq!(world.scale, [scale; 3]);
            let bubble = world.bubble().unwrap();
            assert_eq!(bubble.center, [6.1613, 0., 0.]);
            assert_eq!(bubble.radius, scale);
        }
        // Activation can precede publication of a new world transform.
        // Never reuse the last active shield scale in this interval.
        m[SHAPE + 132] = 0;
        let pending = collect(0, BASE, false, 0, 0, &mut |a, b| read(&m, a, b)).unwrap();
        assert_eq!(pending.local[6], 1.);
        assert_eq!(pending.world, Err(ReadError::Changed));
        m[SHAPE + 132] = 1;
        put(&mut m, SHAPE + 32, (DATA + 80).to_le_bytes());
        assert_eq!(
            collect(0, BASE, false, 0, 0, &mut |a, b| read(&m, a, b)).err(),
            Some(ReadError::Changed)
        );
    }

    #[test]
    fn sparse_search_slot_and_separate_collision_row_are_bounded() {
        let mut m = vec![0u8; SHAPE + 0xc0];
        for (offset, value) in [(0x320, 3), (0x328, DATA), (0x330, 1), (0x20, 2), (0x28, TABLE)] {
            put(&mut m, BASE + offset, value.to_le_bytes());
        }
        let entry = DATA + 96 * 2;
        let row = TABLE + 0x2d0;
        m[entry] = 2;
        m[entry + 80] = 1;
        put(&mut m, entry + 20, 7f32.to_le_bytes());
        put(&mut m, entry + 24, 8f32.to_le_bytes());
        put(&mut m, entry + 48, 3f32.to_le_bytes());
        put(&mut m, entry + 56, 0x31ed91fcau64.to_le_bytes());
        m[row + 8] = 2;
        m[row + 12] = 1;
        put(&mut m, row + 48 + 16, SHAPE.to_le_bytes());
        put(&mut m, SHAPE, 0x4f76288usize.to_le_bytes());
        m[SHAPE + 132] = 1;
        put(&mut m, SHAPE + 16, 15.6435f32.to_le_bytes());
        put(&mut m, SHAPE + 0xa0, 3f32.to_le_bytes());
        put(&mut m, SHAPE + 0xb0, f32::NAN.to_le_bytes()); // unused in sphere
        let capture = |m: &[u8], slot| collect(0, BASE, true, 0, slot, &mut |a, b| read(m, a, b));
        let s = capture(&m, 2).unwrap();
        assert_eq!(s.local, [0., 7., 8., 0., 0., 0., 3.]);
        let shape = s.world.unwrap().shape;
        assert_eq!(shape[0], 15.6435);
        assert_eq!(shape[..3], shape[3..6]);
        assert_eq!(capture(&m, 3).err(), Some(ReadError::InvalidLayout));
        m[entry + 80] = 2;
        assert_eq!(capture(&m, 2).unwrap().world, Err(ReadError::InvalidLayout));
        m[BASE + 0x39a] = 1;
        assert!(capture(&m, 2).is_err());
    }
}
