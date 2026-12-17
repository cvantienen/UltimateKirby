//! Recorder pacing only. A global tick is not proof of a battle simulation step.
use std::time::{Duration, Instant};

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
    accepted: Option<u32>,
}

impl Clock {
    pub const fn new() -> Self {
        Self { previous: None, advances: 0, accepted: None }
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
                self.accepted = None;
            }
        }
        self.previous = Some((value, now));
        (self.advances >= 4).then_some(value)
    }

    pub fn duplicate(&self, tick: u32) -> bool { self.accepted == Some(tick) }
    pub fn commit(&mut self, tick: u32) { self.accepted = Some(tick); }
}
