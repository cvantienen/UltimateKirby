//! Bounded latest-slot copies, not a claim that every controller poll was retained.
use super::recording::ControllerObservation;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub(crate) struct Packet {
    pub fence: (u64, u64),
    pub observation: ControllerObservation,
}

pub(crate) struct Packets {
    slots: [Option<Packet>; 8],
    dropped: u32,
}

impl Packets {
    pub(crate) const fn new() -> Self { Self { slots: [None; 8], dropped: 0 } }

    pub(crate) fn push(&mut self, packet: Packet) {
        let index = packet.observation.index;
        if !(0..8).contains(&index) { self.drop_one(); return; }
        let slot = &mut self.slots[index as usize];
        if slot.replace(packet).is_some() { self.drop_one(); }
    }

    pub(crate) fn drop_one(&mut self) { self.dropped = self.dropped.saturating_add(1); }

    pub(crate) fn discard(&mut self) {
        self.slots = [None; 8];
        self.dropped = 0;
    }

    pub(crate) fn drain(&mut self, fence: Option<(u64, u64)>, now: Instant)
        -> ([Option<ControllerObservation>; 8], u32) {
        let mut copied = [None; 8];
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if let Some(packet) = slot.take() {
                if Some(packet.fence) == fence && now.checked_duration_since(packet.observation.captured)
                    .is_some_and(|age| age <= Duration::from_millis(250)) {
                    copied[index] = Some(packet.observation);
                } else { self.dropped = self.dropped.saturating_add(1); }
            }
        }
        (copied, std::mem::take(&mut self.dropped))
    }
}
