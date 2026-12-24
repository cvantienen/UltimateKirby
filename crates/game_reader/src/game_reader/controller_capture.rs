//! Read-only controller observations bracketing one native mapper call.
use super::controller::{self, MappedInputs};
use super::recording::ControllerObservation;
use std::{cell::RefCell, ffi::c_void, time::Instant};

thread_local! {
    static DECISIONS: RefCell<DecisionQueue> = const { RefCell::new(DecisionQueue::new()) };
}

#[derive(Clone, Copy)]
pub(super) struct MapperDecision {
    pub flags: u64,
    pub args: [u64; 5],
}

struct DecisionQueue {
    generation: u64,
    entries: [Option<MapperDecision>; 32],
    len: usize,
    dropped: u32,
}

impl DecisionQueue {
    const fn new() -> Self {
        Self { generation: 0, entries: [None; 32], len: 0, dropped: 0 }
    }

    fn push(&mut self, generation: u64, decision: MapperDecision) {
        if self.generation != generation {
            self.generation = generation;
            self.len = 0;
            self.dropped = 0;
        }
        if self.len == self.entries.len() {
            self.dropped = self.dropped.saturating_add(1);
        } else {
            self.entries[self.len] = Some(decision);
            self.len += 1;
        }
    }
}

/// Drain only occupied entries, without moving the entire queue onto the game stack.
pub(super) fn drain_decisions(generation: u64, mut record: impl FnMut(MapperDecision)) -> u32 {
    DECISIONS.with(|slot| {
        let mut queue = slot.borrow_mut();
        let len = std::mem::take(&mut queue.len);
        let dropped = std::mem::take(&mut queue.dropped);
        if queue.generation != generation { return 0; }
        for decision in queue.entries[..len].iter().flatten() {
            record(*decision);
        }
        dropped
    })
}

pub(crate) unsafe fn begin(
    wrapper: *mut c_void,
    index: i32,
    output: *const c_void,
) -> RecordingLease {
    let fence = super::recording_packet_fence();
    let counter = super::frame_clock::counter();
    let mut npad = None;
    let physical = fence.is_some()
        .then(|| controller::local_controller(wrapper, index)).flatten()
        .filter(|controller| controller::connected(*controller) != 0)
        .map(|controller| {
            npad = Some((*controller).npad);
            (
                Instant::now(),
                super::recording::ControllerState {
                    buttons: controller::trace(controller).held as u64,
                    sticks: [
                        (*controller).left_stick_x,
                        (*controller).left_stick_y,
                        (*controller).right_stick_x,
                        (*controller).right_stick_y,
                    ],
                    triggers: [(*controller).left_trigger, (*controller).right_trigger],
                },
            )
        });
    RecordingLease { index, output, physical, fence, counter, npad }
}

pub(crate) fn mapped_state(mapped: MappedInputs) -> super::recording::ControllerState {
    super::recording::ControllerState {
        buttons: mapped.buttons as u64,
        sticks: [mapped.left_x as f32, mapped.left_y as f32, mapped.right_x as f32, mapped.right_y as f32],
        triggers: [0.; 2],
    }
}

/// Copies final mapper output after the native mapper has returned.
pub(crate) struct RecordingLease {
    index: i32,
    output: *const c_void,
    physical: Option<(Instant, super::recording::ControllerState)>,
    fence: Option<(u64, u64)>,
    counter: Option<u32>,
    npad: Option<u32>,
}

impl RecordingLease {
    pub(crate) fn decision(&self, local: Option<u32>, flags: u64, owner_mask: u16) {
        let (Some((generation, _)), Some(tick), Some(npad)) = (self.fence, self.counter, self.npad) else {
            return;
        };
        let args = [u64::from(tick), self.index as u64, u64::from(npad),
            u64::from(local.unwrap_or(u32::MAX)), u64::from(owner_mask)];
        DECISIONS.with(|slot| {
            slot.borrow_mut().push(generation, MapperDecision { flags, args });
        });
    }
}

impl Drop for RecordingLease {
    fn drop(&mut self) {
        let Some((captured, physical)) = self.physical else {
            return;
        };
        if super::recording_packet_fence() != self.fence
            || !physical.sticks.into_iter().chain(physical.triggers).all(f32::is_finite)
        {
            if self.fence.is_some() { super::local_packet_dropped(); }
            return;
        }
        let mapped = (!std::thread::panicking()
            && !self.output.is_null()
            && self.output.cast::<MappedInputs>().is_aligned())
        .then(|| mapped_state(unsafe { controller::mapped_inputs(self.output) }));
        let mapped_captured = mapped.map(|_| Instant::now());
        let same_counter = self.counter.filter(|&tick| super::frame_clock::counter() == Some(tick));
        let observation = ControllerObservation {
            detached: true, mapped_captured, index: self.index, object: 0, update: 0,
            captured, current: false, physical: Some(physical), mapped,
        };
        if let Some(fence) = self.fence {
            super::local_packet(super::LocalPacket { fence, observation }, same_counter);
        }
    }
}

#[cfg(test)]
#[test]
fn repeated_mapper_decisions_keep_order_and_account_for_overflow() {
    let mut lease = RecordingLease { index: 0, output: std::ptr::null(), physical: None,
        fence: Some((1, 0)), counter: Some(12), npad: Some(0) };
    lease.decision(None, 99, 0);
    lease.fence = Some((2, 0));
    for flags in 0..35 { lease.decision(None, flags, 1); }
    let mut flags = Vec::new();
    let dropped = drain_decisions(2, |decision| flags.push(decision.flags));
    assert!(flags.into_iter().eq(0..32));
    assert_eq!(dropped, 3);
    assert_eq!(drain_decisions(2, |_| panic!("replayed decision")), 0);
}
