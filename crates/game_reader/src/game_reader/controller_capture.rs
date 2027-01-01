//! Read-only controller observations bracketing one native mapper call.
use super::controller::{self, MappedInputs};
use super::recording::{
    ControllerObservation, ControllerState, CONTROLLER_LIMIT, OBSERVATION_TIMEOUT,
};
use game_reader_api::input::AssistedInput;
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    time::Instant,
};

type Fence = (u64, u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Route {
    pub object: u32,
    pub entry: i32,
    pub flick_jump_enabled: Option<bool>,
}

#[derive(Clone, Copy)]
struct Accepted {
    fence: Fence,
    tick: u32,
    update: u64,
    captured: Instant,
    mode: Option<super::scene::ModeObservation>,
    routes: [Option<Route>; 8],
}

impl Accepted {
    fn current(&self, fence: Fence, counter: Option<u32>, now: Instant) -> bool {
        self.fence == fence
            && counter == Some(self.tick)
            && self.mode == super::scene::current()
            && now
                .checked_duration_since(self.captured)
                .is_some_and(|age| age <= game_reader_api::SNAPSHOT_LIFETIME)
    }

    fn unique_route(&self, mut matches: impl FnMut(Route) -> bool) -> Option<Route> {
        let mut routes = self.routes.into_iter().flatten().filter(|r| matches(*r));
        let route = routes.next()?;
        routes.next().is_none().then_some(route)
    }
}

/// Identifies the accepted sample that owns this mapper poll.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Poll {
    pub tick: u32,
    pub update: u64,
    pub npad: u32,
    pub style: u32,
    pub controller_id: u32,
    pub route: Option<Route>,
    pub assisted: Option<AssistedInput>,
    pub observation: ControllerObservation,
}

#[derive(Clone, Copy)]
struct Pending {
    index: i32,
    external: Option<AssistedInput>,
}

thread_local! {
    #[cfg(test)]
    static TEST_ROUTE: Cell<Option<(u32, i32)>> = const { Cell::new(None) };
    static ACCEPTED: Cell<Option<Accepted>> = const { Cell::new(None) };
    static PENDING: Cell<Option<Pending>> = const { Cell::new(None) };
    static POLLS: RefCell<Vec<(Fence, Poll)>> = const { RefCell::new(Vec::new()) };
}

/// Called only once the recorder has accepted the reader's validated tick.
pub(crate) fn accept(sample: &super::sampling::MatchSample, tick: u32, session: u64) {
    let complete = !sample.context.mode.is_some_and(|m| m.spectator_only())
        && sample.context.unresolved_entries == 0
        && sample
            .context
            .entries
            .iter()
            .filter(|row| row.reason == 8)
            .all(|row| {
                sample.fighters.iter().flatten().any(|f| {
                    u64::from(f.id) == row.body
                        && f.additional.entry_id == Some(row.entry)
                        && f.additional.is_cpu.is_some()
                })
            });
    let routes = sample.context.entries.map(|row| {
        if !complete || row.reason != 8 || !(0..8).contains(&row.entry) {
            return None;
        }
        let object = u32::try_from(row.body).ok()?;
        let fighter = sample.fighters.iter().flatten().find(|f| f.id == object)?;
        let facts = &fighter.additional;
        (facts.entry_id == Some(row.entry) && facts.is_cpu == Some(false)).then_some(Route {
            object,
            entry: row.entry,
            flick_jump_enabled: facts.inputs.map(|i| i.flick_jump_enabled),
        })
    });
    ACCEPTED.set(Some(Accepted {
        fence: (sample.generation, session),
        tick,
        update: sample.update,
        captured: sample.captured,
        mode: sample.context.mode,
        routes,
    }));
}

fn route(sample: Accepted, index: i32) -> Option<Route> {
    #[cfg(not(test))]
    return sample.unique_route(|route| unsafe {
        crate::live::observations::valid_local_route(route.object, index)
            && super::game_entry_id(route.object) == route.entry
    });
    #[cfg(test)]
    return sample.unique_route(|r| TEST_ROUTE.get() == Some((r.object, index)));
}

/// The generic reporting operation never writes a report to the controller.
pub(crate) fn report_assisted(input: AssistedInput) -> bool {
    let Some(mut pending) = PENDING.get() else {
        return false;
    };
    if pending.external.is_some() || !input.valid_for(pending.index) {
        return false;
    }
    let Some(fence) = super::recording_packet_fence() else {
        return false;
    };
    if !ACCEPTED
        .get()
        .is_some_and(|s| s.current(fence, super::frame_clock::counter(), Instant::now()))
    {
        return false;
    }
    pending.external = Some(input);
    PENDING.set(Some(pending));
    true
}

/// Consume synchronized observations alongside the recorder's detached packets.
pub(crate) fn drain(generation: u64, session: u64, completed: Instant, mut consume: impl FnMut(Poll)) {
    POLLS.with(|polls| {
        for (fence, poll) in polls.borrow_mut().drain(..) {
            if fence == (generation, session)
                && completed
                    .checked_duration_since(poll.observation.captured)
                    .is_some_and(|age| age <= OBSERVATION_TIMEOUT)
            {
                consume(poll);
            }
        }
    });
}

pub(crate) unsafe fn begin(
    wrapper: *mut c_void,
    index: i32,
    output: *const c_void,
) -> RecordingLease {
    let fence = super::recording_packet_fence();
    let physical = fence.and_then(|fence| {
        let (pad, _) = controller::local_controller(wrapper, index)?;
        if controller::connected(pad) == 0 {
            return None;
        }
        let captured = Instant::now();
        let sample = ACCEPTED
            .get()
            .filter(|s| s.current(fence, super::frame_clock::counter(), captured));
        let state = ControllerState {
            buttons: (*pad).current_buttons.into(),
            sticks: [
                (*pad).left_stick_x,
                (*pad).left_stick_y,
                (*pad).right_stick_x,
                (*pad).right_stick_y,
            ],
            triggers: [(*pad).left_trigger, (*pad).right_trigger],
        };
        let config = ((*pad).npad, (*pad).style, (*pad).controller_id);
        let owner = sample.and_then(|s| route(s, index));
        PENDING.set(sample.map(|_| Pending {
            index,
            external: None,
        }));
        Some(Physical {
            captured,
            config,
            sample,
            owner,
            state,
        })
    });
    RecordingLease {
        index,
        output,
        physical,
        fence,
    }
}

pub(crate) fn mapped_state(mapped: MappedInputs) -> super::recording::ControllerState {
    super::recording::ControllerState {
        buttons: mapped.buttons as u64,
        sticks: [
            mapped.left_x as f32,
            mapped.left_y as f32,
            mapped.right_x as f32,
            mapped.right_y as f32,
        ],
        triggers: [0.; 2],
    }
}

#[derive(Clone, Copy)]
struct Physical {
    captured: Instant,
    config: (u32, u32, u32),
    sample: Option<Accepted>,
    owner: Option<Route>,
    state: ControllerState,
}

/// Copies final mapper output after the native mapper has returned.
pub(crate) struct RecordingLease {
    index: i32,
    output: *const c_void,
    physical: Option<Physical>,
    fence: Option<Fence>,
}

impl Drop for RecordingLease {
    fn drop(&mut self) {
        let Some(Physical {
            captured,
            config,
            sample,
            owner,
            state: physical,
        }) = self.physical
        else {
            return;
        };
        let pending = PENDING.take();
        if super::recording_packet_fence() != self.fence
            || !physical
                .sticks
                .into_iter()
                .chain(physical.triggers)
                .all(f32::is_finite)
        {
            if self.fence.is_some() {
                super::local_packet_dropped();
            }
            return;
        }
        let mapped = (!std::thread::panicking()
            && controller::valid_output(self.output))
        .then(|| mapped_state(unsafe { controller::mapped_inputs(self.output) }));
        let mapped_captured = mapped.map(|_| Instant::now());
        let observation = ControllerObservation {
            detached: true,
            mapped_captured,
            index: self.index,
            object: 0,
            update: 0,
            captured,
            current: false,
            physical: Some(physical),
            mapped,
        };
        let Some(fence) = self.fence else { return };
        super::local_packet(super::LocalPacket { fence, observation });
        let (Some(sample), Some(pending)) = (sample, pending) else {
            return;
        };
        if !sample.current(fence, super::frame_clock::counter(), Instant::now()) {
            return;
        }
        let route = owner.filter(|r| route(sample, self.index) == Some(*r));
        if !sample.current(fence, super::frame_clock::counter(), Instant::now()) {
            return;
        }
        let (npad, style, controller_id) = config;
        let poll = Poll {
            tick: sample.tick,
            update: sample.update,
            npad,
            style,
            controller_id,
            route,
            assisted: pending.external,
            observation,
        };
        POLLS.with(|polls| {
            let mut polls = polls.borrow_mut();
            if polls.first().is_some_and(|p| p.0 != fence) {
                polls.clear();
            }
            if polls.len() < CONTROLLER_LIMIT {
                polls.push((fence, poll));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        frame_clock::TEST_COUNTER,
        sampling::{FighterSample, MatchSample},
    };
    use super::*;
    use game_reader_api::input::{AssistedState, HANDHELD_NPAD_ID};

    fn sample() -> MatchSample {
        let mut sample = MatchSample::empty(Instant::now());
        sample.generation = 7;
        sample.update = 42;
        sample.context.entries[0] = game_reader_api::objects::RosterEntry {
            entry: 6,
            body: 101,
            reason: 8,
        };
        let mut fighter = FighterSample::identity_only(101, 0, 0);
        fighter.additional.entry_id = Some(6);
        fighter.additional.is_cpu = Some(false);
        sample.fighters[0] = Some(fighter);
        sample
    }

    #[test]
    fn spectate_never_attributes_the_viewers_pad_to_a_remote_player() {
        let mut s = sample();
        for (mode, routed) in [(0x07010200, true), (0x07020000, false), (0x07010101, true)] {
            s.context.mode = Some(crate::scene::ModeObservation { initialized: true, melee: 0, mode });
            accept(&s, 99, 1);
            let accepted = ACCEPTED.get().unwrap();
            assert_eq!(accepted.unique_route(|_| true).is_some(), routed);
            // The host has no current native mode. A mode lost mid-poll revokes synchronization.
            assert!(!accepted.current((7, 1), Some(99), Instant::now()));
        }
    }

    #[test]
    fn ambiguous_cpu_or_incomplete_rosters_never_establish_ownership() {
        let mut s = sample();
        s.context.entries[1] = game_reader_api::objects::RosterEntry {
            entry: 3,
            body: 102,
            reason: 8,
        };
        accept(&s, 99, 1);
        assert!(ACCEPTED.get().unwrap().unique_route(|_| true).is_none());
        let mut other = s.fighters[0].unwrap();
        other.id = 102;
        other.additional.entry_id = Some(3);
        s.fighters[1] = Some(other);
        accept(&s, 99, 1);
        assert!(ACCEPTED.get().unwrap().unique_route(|_| true).is_none());
        s.fighters[1].as_mut().unwrap().additional.is_cpu = Some(true);
        accept(&s, 99, 1);
        assert_eq!(
            ACCEPTED
                .get()
                .unwrap()
                .unique_route(|_| true)
                .unwrap()
                .object,
            101
        );
    }

    #[test]
    fn reports_belong_only_to_the_same_mapper_lease_and_validated_tick() {
        crate::CAPTURE_GENERATION.set(Some((7, 1)));
        TEST_COUNTER.set(Some(99));
        TEST_ROUTE.set(Some((101, 3)));
        accept(&sample(), 99, 1);
        let mut pad: controller::Controller = unsafe { std::mem::zeroed() };
        pad.connected = 1;
        pad.npad = HANDHELD_NPAD_ID;
        pad.style = 77;
        pad.controller_id = 8;
        let mut wrapper: [*mut controller::Controller; 3] = [
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut pad as *mut _,
        ];
        let ptr = wrapper.as_mut_ptr().cast();
        let start = || unsafe { begin(ptr, 3, std::ptr::null()) };
        let report = AssistedInput {
            index: 3,
            state: None,
            flags: Some(0),
        };
        assert!(!report_assisted(report));
        let lease = start();
        assert!(!report_assisted(AssistedInput { index: 0, ..report }));
        assert!(!report_assisted(AssistedInput {
            flags: None,
            ..report
        }));
        assert!(!report_assisted(AssistedInput {
            state: Some(AssistedState {
                sticks: [f32::NAN; 4],
                ..Default::default()
            }),
            ..report
        }));
        assert!(report_assisted(report));
        assert!(!report_assisted(report));
        drop(lease);
        let lease = start();
        TEST_ROUTE.set(None);
        drop(lease);
        let lease = start();
        TEST_COUNTER.set(Some(100));
        assert!(!report_assisted(report));
        drop(lease);
        let mut polls = Vec::new();
        let completed = Instant::now();
        drain(7, 1, completed, |poll| polls.push(poll));
        POLLS.with_borrow_mut(|queue| queue.push(((7, 1), polls[0])));
        let mut metadata = super::super::metadata::Metadata::default();
        metadata.capture(7, 1, completed);
        let mut bytes = Vec::new();
        metadata.encode(&sample(), &mut bytes);
        let poll = &bytes[58..];
        assert_eq!(poll.len(), 6 + 142);
        assert_eq!(u32::from_le_bytes(poll[6..10].try_into().unwrap()), 99);
        assert_eq!(u64::from_le_bytes(poll[10..18].try_into().unwrap()), 42);
        assert_eq!(poll[43], 2); // reported zero flags, no assisted or mapped state
        assert_eq!(polls.len(), 2);
        assert_eq!(polls[0].assisted, Some(report));
        assert_eq!(polls[1].assisted, None);
        assert_eq!(polls[1].route, None);
        assert_eq!((polls[0].tick, polls[0].update), (99, 42));
        assert_eq!(
            (polls[0].npad, polls[0].style, polls[0].controller_id),
            (HANDHELD_NPAD_ID, 77, 8)
        );
        assert_eq!(
            polls[0].route,
            Some(Route {
                object: 101,
                entry: 6,
                flick_jump_enabled: None
            })
        );
    }
}
