//! Checked native memory copies. Mapping checks do not protect against native teardown.

#[derive(Clone, Copy)]
pub(super) struct Mapping {
    pub base: u64,
    pub size: u64,
    pub permissions: u32,
}

impl Mapping {
    pub fn contains(self, address: usize, length: usize) -> bool {
        self.base <= address as u64
            && self.base.checked_add(self.size).is_some_and(|end| {
                address
                    .checked_add(length)
                    .is_some_and(|last| last as u64 <= end)
            })
    }
}

pub(super) const TRAINING_PREDICATE_OFFSET: usize = 0x1671650;

fn module_base(predicate: usize) -> Option<usize> {
    predicate
        .checked_sub(TRAINING_PREDICATE_OFFSET)
        .filter(|base| *base != 0 && *base % 4096 == 0)
}

/// Derives the main-module base; each reader still verifies its own instruction layout.
#[cfg(not(test))]
pub(super) fn main_base() -> Option<usize> {
    let mut predicate = 0usize;
    unsafe {
        skyline::nn::ro::LookupSymbol(
            &mut predicate,
            b"_ZN3app9smashball16is_training_modeEv\0".as_ptr(),
        );
    }
    module_base(predicate)
}

#[cfg(not(test))]
pub(super) fn query(address: usize) -> Option<Mapping> {
    let mut info = [0u64; 5];
    let result: usize;
    // Horizon clears caller-saved integer registers on SVC return.
    unsafe {
        core::arch::asm!("svc 0x6", inlateout("x0") info.as_mut_ptr() => result,
            lateout("x1") _, inlateout("x2") address => _,
            lateout("x3") _, lateout("x4") _, lateout("x5") _, lateout("x6") _,
            lateout("x7") _, lateout("x8") _, lateout("x9") _, lateout("x10") _,
            lateout("x11") _, lateout("x12") _, lateout("x13") _, lateout("x14") _,
            lateout("x15") _, lateout("x16") _, lateout("x17") _, lateout("x18") _,
            options(nostack));
    }
    (result as u32 == 0).then_some(Mapping {
        base: info[0],
        size: info[1],
        permissions: info[3] as u32,
    })
}

#[cfg(not(test))]
pub(super) fn readable(address: usize, length: usize) -> bool {
    query(address)
        .is_some_and(|mapping| mapping.permissions & 1 != 0 && mapping.contains(address, length))
}

/// # Safety
/// Caller must exclude native mutation and teardown throughout the copy.
#[cfg(not(test))]
pub(super) unsafe fn copy(address: usize, out: &mut [u8]) -> bool {
    if !readable(address, out.len()) {
        return false;
    }
    std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len());
    true
}

/// Reuse readable ranges only for the duration of a single stable snapshot.
/// The caller must exclude teardown and remapping until the snapshot is complete.
#[cfg(not(test))]
pub(super) unsafe fn snapshot_reader() -> impl FnMut(usize, &mut [u8]) -> bool {
    let mut ranges = [None::<Mapping>; 4];
    move |address, out| {
        if !ranges
            .iter()
            .flatten()
            .any(|m| m.contains(address, out.len()))
        {
            let Some(mapping) = query(address) else {
                return false;
            };
            if mapping.permissions & 1 == 0 || !mapping.contains(address, out.len()) {
                return false;
            }
            ranges.rotate_right(1);
            ranges[0] = Some(mapping);
        }
        std::ptr::copy_nonoverlapping(address as *const u8, out.as_mut_ptr(), out.len());
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    UnsupportedLayout,
    Unreadable,
    InvalidLayout,
    InvalidGeometry,
    Changed,
}

pub(super) fn bytes<const N: usize>(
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

pub(super) fn pointer(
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

/// Discard the entire snapshot if its owner or status changes during the read.
///
/// # Safety
/// Hold the native callback lease and exclude object teardown until collection completes.
#[cfg(not(test))]
pub(super) unsafe fn fighter_snapshot<T>(
    object: u32,
    verified: bool,
    collect: impl FnOnce(usize) -> Result<T, ReadError>,
) -> Result<T, ReadError> {
    if !verified {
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
    let result = collect(accessor as usize)?;
    if !super::native::is_active(object)
        || super::native::module_accessor(object) != accessor
        || super::native::battle_object_id(accessor) != object
        || super::native::status_kind(accessor) != status
    {
        return Err(ReadError::Changed);
    }
    Ok(result)
}
