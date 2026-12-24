//! Read-only controller observations bracketing one native mapper call.
use super::controller::{self, MappedInputs};
use super::recording::ControllerObservation;
use std::{cell::{Cell, RefCell}, ffi::c_void, time::{Duration, Instant}};

// The mapper can run on counter zero before a fighter roster is readable.
// Hold only one mapper pass, without pointers or a fighter association.
// A later battle may claim it only on its first sample at the same raw zero.
pub(super) type Opening = [Option<ControllerObservation>; 8];
const OPENING_MAX_AGE: Duration = Duration::from_millis(16);

#[derive(Default)]
struct Pending {
    reports: Opening,
    last: Option<(Instant, u32, i32)>,
}

impl Pending {
    fn begin(&mut self, now: Instant, counter: u32, index: i32) {
        if counter != 0 || self.last.is_none_or(|(time, raw, previous)| {
            raw != counter || previous >= index || now.saturating_duration_since(time) > OPENING_MAX_AGE
        }) {
            self.reports.fill(None);
        }
        self.last = Some((now, counter, index));
    }

    fn finish(self, observed: Option<u32>, first: Instant) -> Option<Opening> {
        if observed != Some(0) || self.last?.1 != 0 { return None; }
        let reports = self.reports.map(|report| report.filter(|r| {
            r.mapped_captured.is_some_and(|t| t >= r.captured && t <= first)
                && first.checked_duration_since(r.captured).is_some_and(|age| age <= OPENING_MAX_AGE)
        }));
        reports.iter().any(Option::is_some).then_some(reports)
    }
}

thread_local! {
    static DECISIONS: RefCell<DecisionQueue> = const { RefCell::new(DecisionQueue::new()) };
    static PENDING: RefCell<Pending> = RefCell::new(Pending::default());
    static OPENING_FACTS: Cell<Option<(u64, [u64; 5])>> = const { Cell::new(None) };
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

pub(super) fn opening_facts() -> Option<(u64, [u64; 5])> {
    OPENING_FACTS.with(Cell::take)
}

pub(super) fn take_opening(observed: Option<u32>, first: Instant) -> (Option<Opening>, u64) {
    let pending = PENDING.with(RefCell::take);
    let last = pending.last;
    let count = pending.reports.iter().flatten().count();
    let opening = pending.finish(observed, first);
    let expired = count - opening.iter().flatten().flatten().count();
    OPENING_FACTS.set(last.map(|(time, raw, index)| {
        let age = first.saturating_duration_since(time).as_micros() as u64;
        let mask = opening.iter().flatten().flatten().fold(0, |mask, p| mask | (1u64 << p.index));
        (u64::from(raw), [age, index as u64, mask, 0, 0])
    }));
    (opening, expired as u64)
}

pub(crate) unsafe fn begin(
    wrapper: *mut c_void,
    index: i32,
    output: *const c_void,
) -> RecordingLease {
    let fence = super::recording_packet_fence();
    let counter = super::frame_clock::counter();
    let opening = fence.is_none() && super::recorder::enabled() && (0..8).contains(&index);
    if opening {
        PENDING.with(|slot| {
            let mut pending = slot.borrow_mut();
            if let Some(raw) = counter {
                pending.begin(Instant::now(), raw, index);
            } else {
                *pending = Pending::default();
            }
        });
    }
    let mut npad = None;
    let physical = (fence.is_some() || (opening && counter == Some(0)))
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
        } else if same_counter == Some(0) && mapped.is_some() {
            PENDING.with(|slot| slot.borrow_mut().reports[self.index as usize] = Some(observation));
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

#[cfg(test)]
#[test]
fn opening_reports_require_one_fresh_counter_zero_pass() {
    let now = Instant::now();
    let poll = |index, age| {
        let captured = now - Duration::from_millis(age);
        ControllerObservation {
            index, captured, mapped_captured: Some(captured), detached: true,
            current: false, object: 0, update: 0,
            physical: Some(Default::default()), mapped: Some(Default::default()),
        }
    };
    let pass = || {
        let mut pending = Pending::default();
        for i in 0..2 {
            pending.begin(now - Duration::from_millis(4), 0, i);
            pending.reports[i as usize] = Some(poll(i, 3));
        }
        pending
    };
    assert!(pass().finish(Some(0), now).unwrap()[1].is_some());
    let mut pending = pass();
    pending.begin(now, 0, 0);
    pending.reports[0] = Some(poll(0, 0));
    let reports = pending.finish(Some(0), now).unwrap();
    assert!(reports[0].is_some() && reports[1].is_none());
    assert!(pass().finish(Some(0), now + Duration::from_millis(17)).is_none());
    assert!(pass().finish(Some(1), now).is_none());
    assert!(pass().finish(None, now).is_none());
    PENDING.with(|slot| *slot.borrow_mut() = pass());
    assert_eq!(take_opening(Some(0), now + Duration::from_millis(17)).1, 2);
    assert_eq!(take_opening(Some(0), now).1, 0);
    let mut crossed = pass();
    crossed.begin(now, 1, 0);
    assert!(crossed.finish(Some(0), now).is_none());
}
