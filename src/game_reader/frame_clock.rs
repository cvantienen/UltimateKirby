//! Shared observation pacing. A global tick is not proof of a battle simulation step.
use std::time::{Duration, Instant};

use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[cfg(not(test))]
pub(crate) fn init_counter() {
    use skyline::hooks::{getRegionAddress, Region};
    let mut version = nnsdk::nn::oe::DisplayVersion { name: [0; 16] };
    unsafe { nnsdk::nn::oe::GetDisplayVersion(&mut version); }
    let Some(end) = version.name.iter().position(|&v| v == 0) else { return; };
    let text = unsafe { getRegionAddress(Region::Text) } as usize;
    let Some(addr) = address(&version.name[..end], text) else { return; };
    // Horizon QueryMemory (libnx svc.h MemoryInfo, svc.s svcQueryMemory).
    // Startup only. Require a readable, writable, non-executable data mapping.
    let mut info = [0u64; 5];
    let result: usize;
    unsafe {
        core::arch::asm!("svc 0x6", inlateout("x0") info.as_mut_ptr() => result,
            lateout("x1") _, in("x2") addr, options(nostack));
    }
    if result as u32 == 0 && info[3] as u32 == 3 && info[0] > text as u64
        && info[0] <= addr as u64
        && info[0].checked_add(info[1]).is_some_and(|end| end.saturating_sub(addr as u64) >= 4)
    {
        COUNTER.store(addr as u64, Ordering::Release);
    }
}

pub(super) fn counter() -> Option<u32> {
    let addr = COUNTER.load(Ordering::Acquire) as usize;
    // Main executable data stays mapped throughout the plugin lifetime.
    (addr != 0).then(|| unsafe { std::ptr::with_exposed_provenance::<u32>(addr).read_volatile() })
}

// HDR 13.0.5 offsets::global_frame_counter. Read only the aligned low word.
const OFFSET: usize = 0x52e8b44;
pub(crate) fn address(version: &[u8], text: usize) -> Option<usize> {
    if version != b"13.0.5" || text == 0 || text % 4096 != 0 { return None; }
    text.checked_add(OFFSET)
}

#[derive(Default)]
pub(crate) struct Clock {
    previous: Option<(u32, Instant)>,
    advances: u8,
}

impl Clock {
    pub const fn new() -> Self {
        Self { previous: None, advances: 0 }
    }

    // None means use the original time-based scheduler. Never infer a tick
    // from elapsed time, and do not count repeated callbacks toward validation.
    pub fn poll(&mut self, raw: Option<u32>, now: Instant) -> Option<u32> {
        let Some(value) = raw else { *self = Self::new(); return None; };
        if let Some((last, changed)) = self.previous {
            let elapsed = now.saturating_duration_since(changed);
            let delta = value.wrapping_sub(last);
            if delta == 0 && elapsed < Duration::from_millis(40) {
                return (self.advances >= 4).then_some(value);
            }
            if delta == 1 && (Duration::from_millis(5)..Duration::from_millis(40)).contains(&elapsed) {
                self.advances = self.advances.saturating_add(1);
            } else if !(self.advances >= 4 && (2..=8).contains(&delta)
                && elapsed >= Duration::from_millis(5 * u64::from(delta))
                && elapsed < Duration::from_millis(160)) {
                self.advances = 0;
            }
        }
        self.previous = Some((value, now));
        (self.advances >= 4).then_some(value)
    }

}
