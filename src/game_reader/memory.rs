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
        if !ranges.iter().flatten().any(|m| m.contains(address, out.len())) {
            let Some(mapping) = query(address) else { return false };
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
