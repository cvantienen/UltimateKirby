#![allow(dead_code)]

#[path = "../../../src/game_reader/capture.rs"]
mod capture;
#[path = "../../../src/game_reader/sampling.rs"]
mod sampling;

use kirby_assist_core::fighters::native_states::{situation, status, work_ids};
use sampling::{AdditionalFighterFacts, FighterSample, MatchSample, Sampler, Source, CAPACITY};
use std::cell::RefCell;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Read {
    actor: u32,
    name: &'static str,
    args: Vec<u64>,
}

#[derive(Default)]
struct State {
    sample: Option<MatchSample>,
    missing: bool,
    reads: Vec<Read>,
    rejected_actor: Option<u32>,
    invalidate_on: Option<&'static str>,
    buttons_held: bool,
    linked: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

mod cached {
    use super::*;

    pub fn complete() -> bool {
        STATE.with(|state| {
            let state = state.borrow();
            !state.missing
                && state
                    .sample
                    .is_some_and(|sample| sample.fighter(sample.local, Instant::now()).is_some())
        })
    }

    pub fn unavailable() {
        STATE.with(|state| state.borrow_mut().missing = true);
    }

    pub struct SampleLease;

    impl SampleLease {
        pub fn install(sample: Option<MatchSample>) -> Self {
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                state.sample = sample;
                state.missing = false;
            });
            Self
        }
    }

    impl Drop for SampleLease {
        fn drop(&mut self) {
            STATE.with(|state| state.borrow_mut().sample = None);
        }
    }
}

fn record(actor: u32, name: &'static str, args: &[u64]) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.reads.push(Read {
            actor,
            name,
            args: args.to_vec(),
        });
        if state.invalidate_on == Some(name) {
            state.missing = true;
        }
    });
}

mod native {
    pub struct Object;

    pub struct Vector2 {
        pub x: f32,
        pub y: f32,
    }

    pub unsafe fn module_accessor(id: u32) -> *mut Object {
        super::record(id, "module_accessor", &[]);
        id as usize as *mut Object
    }
}

mod queries {
    use super::*;

    pub unsafe fn admitted_object(object: *mut native::Object) -> Option<u32> {
        let id = object as usize as u32;
        if !cached::complete() || STATE.with(|state| state.borrow().rejected_actor == Some(id)) {
            None
        } else {
            Some(id)
        }
    }

    fn read(object: *mut native::Object, name: &'static str, args: &[u64]) -> bool {
        let admitted = unsafe { admitted_object(object) };
        if let Some(id) = admitted {
            record(id, name, args);
            true
        } else {
            cached::unavailable();
            false
        }
    }

    macro_rules! query {
        ($name:ident, $ret:ty, $value:expr $(, $arg:ident: $ty:ty)*) => {
            pub unsafe fn $name(object: *mut native::Object $(, $arg: $ty)*) -> $ret {
                read(object, stringify!($name), &[$($arg as u64),*]);
                $value
            }
        };
    }

    query!(clatter_time, f32, 0.0, kind: i32);
    query!(hit_status, u64, 0, index: i32);
    query!(cancel_enabled, bool, false);
    query!(cancel_frame, f32, 0.0, motion: u64, alternate: bool);
    query!(normal_hit_frame, f32, 0.0, motion: u64, alternate: bool);
    query!(param_float, f32, 0.0, table: u64, parameter: u64);
    query!(work_float, f32, 0.0, work_id: i32);
    query!(work_int, i32, 0, work_id: i32);
    query!(link_node_object_id, u64, 0, kind: i32);

    pub unsafe fn ray_check(
        object: *mut native::Object,
        origin: *const native::Vector2,
        delta: *const native::Vector2,
        passable: bool,
    ) -> u64 {
        read(
            object,
            "ray_check",
            &[
                (*origin).x.to_bits() as u64,
                (*origin).y.to_bits() as u64,
                (*delta).x.to_bits() as u64,
                (*delta).y.to_bits() as u64,
                passable as u64,
            ],
        ) as u64
    }

    pub unsafe fn check_button_on(object: *mut native::Object, button: i32) -> bool {
        read(object, "check_button_on", &[button as u64])
            && STATE.with(|state| state.borrow().buttons_held)
    }

    pub unsafe fn is_link(object: *mut native::Object, kind: i32) -> bool {
        read(object, "is_link", &[kind as u64]) && STATE.with(|state| state.borrow().linked)
    }
}

fn fighter(id: u32, status: i32, situation: i32, motion: u64) -> FighterSample {
    FighterSample {
        id,
        kind: 0,
        team: 0,
        status,
        previous_status: status,
        situation,
        motion,
        frame: 0.0,
        rate: 1.0,
        position: [0.0; 2],
        facing: 1.0,
        velocity: [0.0; 2],
        damage: 0.0,
        stopped: false,
        damage_stop: false,
        capture: false,
        capture_links: [false; 2],
        hitstop: None,
        reaction: None,
        shield_stun: None,
        additional: AdditionalFighterFacts::default(),
        stocks: None,
    }
}

struct Fighters(Vec<FighterSample>);

impl Source for Fighters {
    fn fighter(&mut self, id: u32) -> Option<FighterSample> {
        self.0.iter().find(|fighter| fighter.id == id).copied()
    }
}

fn sample(fighters: &[FighterSample], ids: &[u32]) -> MatchSample {
    let mut roster = [None; CAPACITY];
    for (slot, id) in roster.iter_mut().zip(ids) {
        *slot = Some(*id);
    }
    let mut sampler = Sampler::new();
    sampler.collect(
        ids[0],
        roster,
        &mut Fighters(fighters.to_vec()),
        Instant::now(),
    );
    sampler.latest.unwrap()
}

fn reset() {
    STATE.with(|state| *state.borrow_mut() = State::default());
}

fn reads() -> Vec<Read> {
    STATE.with(|state| state.borrow().reads.clone())
}

fn actor_reads(actor: u32, name: &'static str) -> Vec<Vec<u64>> {
    reads()
        .into_iter()
        .filter(|read| read.actor == actor && read.name == name)
        .map(|read| read.args)
        .collect()
}

#[test]
fn common_profile_is_input_independent_and_reads_each_sampled_actor_once() {
    let baseline = sample(
        &[
            fighter(1, status::WAIT, situation::GROUND, 11),
            fighter(2, status::DAMAGE, situation::AIR, 22),
        ],
        &[1, 2, 1, 99],
    );
    let mut unpressed_reads = None;
    for buttons_held in [false, true] {
        reset();
        STATE.with(|state| state.borrow_mut().buttons_held = buttons_held);
        let _lease = cached::SampleLease::install(Some(baseline));
        unsafe { capture::common(baseline) };
        assert!(cached::complete());
        for (actor, motion) in [(1, 11), (2, 22)] {
            assert_eq!(actor_reads(actor, "module_accessor"), [Vec::<u64>::new()]);
            assert_eq!(actor_reads(actor, "clatter_time"), [vec![0]]);
            assert_eq!(actor_reads(actor, "hit_status"), [vec![0]]);
            assert_eq!(actor_reads(actor, "cancel_enabled"), [Vec::<u64>::new()]);
            assert_eq!(actor_reads(actor, "cancel_frame"), [vec![motion, 0]]);
            assert_eq!(actor_reads(actor, "normal_hit_frame"), [vec![motion, 0]]);
            assert_eq!(actor_reads(actor, "check_button_on"), [vec![3], vec![16]]);
            assert_eq!(actor_reads(actor, "is_link"), [vec![0], vec![2]]);
            assert!(actor_reads(actor, "link_node_object_id").is_empty());
        }
        assert_eq!(actor_reads(1, "param_float"), [vec![0x0c8cc9db76, 0]]);
        assert_eq!(
            actor_reads(2, "param_float"),
            [vec![0xba18057d9, 0], vec![0x12ec5626fe, 0]]
        );
        assert!(actor_reads(1, "work_float").is_empty());
        assert_eq!(
            actor_reads(2, "work_float"),
            [
                vec![work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X as u64],
                vec![work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_Y as u64],
                vec![work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME as u64],
            ]
        );
        assert_eq!(
            actor_reads(2, "work_int"),
            [vec![
                work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID as u64
            ],]
        );
        assert!(reads().iter().all(|read| [1, 2].contains(&read.actor)));
        if let Some(expected) = &unpressed_reads {
            assert_eq!(&reads(), expected);
        } else {
            unpressed_reads = Some(reads());
        }
    }
}

#[test]
fn only_valid_motion_situation_and_links_expand_the_profile() {
    reset();
    STATE.with(|state| state.borrow_mut().linked = true);
    let baseline = sample(&[fighter(1, status::WAIT, -1, 0)], &[1]);
    let _lease = cached::SampleLease::install(Some(baseline));
    unsafe { capture::common(baseline) };
    assert!(actor_reads(1, "cancel_frame").is_empty());
    assert!(actor_reads(1, "normal_hit_frame").is_empty());
    assert!(actor_reads(1, "param_float").is_empty());
    assert_eq!(actor_reads(1, "link_node_object_id"), [vec![0], vec![2]]);
}

#[test]
fn grounded_floor_rays_use_exact_support_geometry_and_skip_nonfinite_inputs() {
    for (vx, distance) in [(0.0, 4.0), (-2.0, 12.0), (100.0, 16.0)] {
        reset();
        let mut ground = fighter(1, status::WAIT, situation::GROUND, 1);
        ground.position = [10.0, 20.0];
        ground.velocity[0] = vx;
        let baseline = sample(&[ground], &[1]);
        let _lease = cached::SampleLease::install(Some(baseline));
        unsafe { capture::common(baseline) };
        let expected = [8.5_f32, 10.0 - distance, 11.5, 10.0 + distance].map(|x| {
            vec![
                x.to_bits() as u64,
                22.0_f32.to_bits() as u64,
                0.0_f32.to_bits() as u64,
                (-6.0_f32).to_bits() as u64,
                1,
            ]
        });
        assert_eq!(actor_reads(1, "ray_check"), expected);
    }
    for (position, vx, situation) in [
        ([f32::NAN, 0.0], 0.0, situation::GROUND),
        ([0.0, f32::INFINITY], 0.0, situation::GROUND),
        ([0.0, 0.0], f32::NAN, situation::GROUND),
        ([0.0, 0.0], 0.0, situation::AIR),
    ] {
        reset();
        let mut actor = fighter(1, status::WAIT, situation, 1);
        actor.position = position;
        actor.velocity[0] = vx;
        let baseline = sample(&[actor], &[1]);
        let _lease = cached::SampleLease::install(Some(baseline));
        unsafe { capture::common(baseline) };
        assert!(actor_reads(1, "ray_check").is_empty());
        assert_eq!(actor_reads(1, "check_button_on"), [vec![3], vec![16]]);
    }
}

#[test]
fn lifecycle_statuses_are_skipped_before_resolving_native_objects() {
    reset();
    let mut fighters = vec![fighter(1, status::WAIT, situation::GROUND, 1)];
    for (offset, state) in [
        status::DEAD,
        status::REBIRTH,
        status::STANDBY,
        status::ENTRY,
        status::LOSE,
    ]
    .into_iter()
    .enumerate()
    {
        fighters.push(fighter(offset as u32 + 2, state, situation::GROUND, 1));
    }
    fighters.push(fighter(7, status::WAIT, situation::GROUND, 1));
    let baseline = sample(&fighters, &[1, 2, 3, 4, 5, 6, 7]);
    let _lease = cached::SampleLease::install(Some(baseline));
    unsafe { capture::common(baseline) };
    assert!(reads().iter().all(|read| [1, 7].contains(&read.actor)));
    assert_eq!(actor_reads(7, "module_accessor"), [Vec::<u64>::new()]);
}

#[test]
fn invalid_actor_stops_the_profile_before_queries_or_later_actors() {
    reset();
    STATE.with(|state| state.borrow_mut().rejected_actor = Some(2));
    let baseline = sample(
        &[
            fighter(1, status::WAIT, situation::GROUND, 1),
            fighter(2, status::WAIT, situation::GROUND, 1),
            fighter(3, status::WAIT, situation::GROUND, 1),
        ],
        &[1, 2, 3],
    );
    let _lease = cached::SampleLease::install(Some(baseline));
    unsafe { capture::common(baseline) };
    assert!(!cached::complete());
    assert_eq!(
        reads()
            .iter()
            .filter(|read| read.actor == 2)
            .map(|read| read.name)
            .collect::<Vec<_>>(),
        ["module_accessor"]
    );
    assert!(!reads().iter().any(|read| read.actor == 3));
}

#[test]
fn invalidated_lease_blocks_remaining_native_reads_and_later_actors() {
    reset();
    STATE.with(|state| state.borrow_mut().invalidate_on = Some("clatter_time"));
    let baseline = sample(
        &[
            fighter(1, status::WAIT, situation::GROUND, 1),
            fighter(2, status::WAIT, situation::GROUND, 1),
        ],
        &[1, 2],
    );
    let _lease = cached::SampleLease::install(Some(baseline));
    unsafe { capture::common(baseline) };
    assert!(!cached::complete());
    assert_eq!(
        reads()
            .iter()
            .map(|read| (read.actor, read.name))
            .collect::<Vec<_>>(),
        [(1, "module_accessor"), (1, "clatter_time")]
    );
}

#[test]
fn no_current_fresh_local_lease_means_no_native_reads() {
    let baseline = sample(&[fighter(1, status::WAIT, situation::GROUND, 1)], &[1]);
    let mut expired = baseline;
    expired.captured = Instant::now() - Duration::from_secs(1);
    let mut missing_local = baseline;
    missing_local.local = 99;
    for installed in [None, Some(expired), Some(missing_local)] {
        reset();
        let _lease = cached::SampleLease::install(installed);
        unsafe { capture::common(baseline) };
        assert!(reads().is_empty());
    }
    reset();
    {
        let _lease = cached::SampleLease::install(Some(baseline));
    }
    unsafe { capture::common(baseline) };
    assert!(reads().is_empty());
}
