//! Always-collected fighter facts; expensive geometry and readiness stay separate.
use super::{
    native as game,
    sampling::{is_lifecycle_status, AdditionalFighterFacts, BattleContext, FighterSample, JumpCounts, ShieldHealth, MatchSample, CAPACITY, OBSERVED_TRANSITIONS},
};
use kirby_assist_core::fighters::native_states::{self, status, work_ids};

use crate::live::observations;
use std::{cell::{Cell, RefCell}, time::Instant};
use super::native;

macro_rules! read {
    ($name:ident, $($args:expr),* $(,)?) => {{
        count(stringify!($name), false);
        game::$name($($args),*)
    }};
}

// Work identifiers and contact masks from pinned skyline-smash lua_const.rs.
const SHIELD_CURRENT: i32 = 0x6;
const SHIELD_MAXIMUM: i32 = 0x8;
const JUMPS_USED: i32 = 0x10000002;
const JUMPS_MAXIMUM: i32 = 0x10000003;
const CONTACT_MASKS: [u32; 4] = [0x8, 0x2, 0x4, 0x1];

#[derive(Clone, Copy)]
struct Frame {
    callback: u64,
    tick: Option<u32>,
    sample: MatchSample,
    missing: u64,
}

// The clock is observed on the callback thread. Only a verified tick allows
// copied fighter data to outlive the callback. No native pointer is retained.
thread_local! {
    static CLOCK: RefCell<super::frame_clock::Clock> = const { RefCell::new(super::frame_clock::Clock::new()) };
    static CALLBACK: Cell<u64> = const { Cell::new(0) };
    static RECENT: RefCell<Option<Frame>> = const { RefCell::new(None) };
}

pub(crate) struct Reader {
    pub tick: Option<u32>,
    callback: u64,
}

impl Reader {
    pub fn new() -> Self {
        let tick = CLOCK.with(|clock| clock.borrow_mut().poll(super::frame_clock::counter(), Instant::now()));
        let callback = CALLBACK.with(|id| {
            let next = id.get().wrapping_add(1);
            id.set(next);
            next
        });
        Self { tick, callback }
    }

    pub fn clear() {
        RECENT.with(|slot| *slot.borrow_mut() = None);
    }

    /// Both consumers run in synchronous game callbacks. A controller index
    /// requests the human player's view. A recorder requests the entire roster.
    pub unsafe fn read(&mut self, index: Option<i32>) -> Option<(MatchSample, u64)> {
        if (self.tick.is_some() && super::frame_clock::counter() != self.tick)
            || observations::recording_active() != Some(true) {
            Self::clear();
            return None;
        }
        let now = Instant::now();
        let stage = game::stage_id();
        let stage_id = (stage >= 0).then_some(stage);
        let Some((ids, missing)) = observations::roster_with_missing_entries() else {
            Self::clear();
            return None;
        };
        let local = if let Some(index) = index {
            let mut matches = ids.iter().flatten().copied().filter(|id| observations::valid_local_route(*id, index));
            let id = matches.next()?;
            if matches.next().is_some() { return None; }
            Some(id)
        } else { None };

        let previous = RECENT.with(|slot| {
            slot.borrow().as_ref().filter(|frame| {
                (frame.callback == self.callback || self.tick.is_some() && frame.tick == self.tick)
                    && stage_id.is_some() && frame.sample.stage_id == stage_id
                    && frame.missing == missing && frame.sample.roster(now) == Some(ids)
            }).copied()
        });
        let mut cacheable = local.is_none() || missing == 0;
        let reusable = previous.and_then(|mut frame| {
            for (id, fighter) in ids.iter().zip(&mut frame.sample.fighters) {
                if id.is_none() { continue; }
                if fighter.as_ref().is_none_or(|f| {
                    !timing_matches(f) || frame.callback != self.callback
                        && !f.has_combat_state() && !is_lifecycle_status(f.status)
                }) {
                    Self::clear();
                    // A later poll can read a fresh, coherent roster on this tick.
                    // Within a callback, never mix two observation times.
                    if frame.callback != self.callback {
                        return None;
                    }
                    cacheable = false;
                    *fighter = None;
                }
            }
            Some(frame.sample)
        });
        let mut sample = match reusable {
            Some(sample) => sample,
            None => {
                let mut sample = MatchSample::empty(now);
                sample.stage_id = stage_id;
                sample.roster_ids = ids;
                // Check the local fighter before spending reads on opponents.
                let slots = (0..CAPACITY).filter(|&i| ids[i] == local)
                    .chain((0..CAPACITY).filter(|&i| ids[i] != local));
                for slot in slots {
                    let Some(id) = ids[slot] else { continue };
                    if local.is_some() && missing != 0 && Some(id) != local { continue; }
                    if observations::recording_active() != Some(true) { return None; }
                    sample.fighters[slot] = read_fighter(id);
                    if Some(id) == local && !sample.fighters[slot].is_some_and(|f| f.has_combat_state()) {
                        return None;
                    }
                }
                sample
            }
        };
        if observations::recording_active() != Some(true) || game::stage_id() != stage
            || self.tick.is_some() && super::frame_clock::counter() != self.tick {
            Self::clear();
            return None;
        }
        // A partial local-only view cannot supply a later whole-roster request.
        if cacheable {
            RECENT.with(|slot| *slot.borrow_mut() = Some(Frame {
                callback: self.callback, tick: self.tick, sample, missing,
            }));
        }
        if let Some(local) = local {
            if !sample.fighter(local, now).is_some_and(|f| f.has_combat_state()) { return None; }
            sample.local = local;
            if stage_id.is_none() { return None; }
            if missing != 0 { sample.roster_ids.fill(None); }
            for slot in &mut sample.fighters {
                *slot = slot.filter(|f| (missing == 0 || f.id == local)
                    && (f.has_combat_state() || matches!(f.status, status::DEAD | status::REBIRTH)));
            }
        }
        Some((sample, missing))
    }
}

pub(crate) unsafe fn read_fighter(id: u32) -> Option<FighterSample> {
    if id >> 28 != 0 || !game::is_active(id) {
        return None;
    }
    let object = game::module_accessor(id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id {
        return None;
    }
    let status = read!(status_kind, object);
    let same_object = || game::is_active(id) && game::module_accessor(id) == object
        && game::battle_object_id(object) == id;
    let identity_only = || {
        let kind = read!(fighter_kind, id);
        (same_object() && read!(status_kind, object) == status)
            .then(|| FighterSample::identity_only(id, kind, status))
    };
    if status < 0 {
        return None;
    }
    if is_lifecycle_status(status) {
        return identity_only();
    }
    let situation = read!(situation_kind, object);
    if !matches!(situation, native_states::situation::GROUND | native_states::situation::AIR | native_states::situation::CLIFF) { return identity_only(); }
    let stopped = read!(is_stop, object);
    let damage_stop = stopped && read!(is_damage_stop, object);
    let damage_status = (status::DAMAGE..=status::DAMAGE_FALL).contains(&status);
    let capture_links = [read!(is_link, object, 0), read!(is_link, object, 2)];
    let shield_current = read!(work_float, object, SHIELD_CURRENT);
    let shield_maximum = read!(work_float, object, SHIELD_MAXIMUM);
    let jumps_used = read!(work_int, object, JUMPS_USED);
    let jumps_maximum = read!(work_int, object, JUMPS_MAXIMUM);
    let hit_status = read!(whole_hit_status, object, 0);
    let ground_contact = CONTACT_MASKS.map(|mask| read!(ground_touch, object, mask));
    let status_changing = read!(status_changing, object);
    let next_status = status_changing.then(|| read!(next_status_kind, object));
    let previous_situation = read!(previous_situation_kind, object);
    let mut additional = AdditionalFighterFacts {
        readiness: super::sampling::NativeReadiness {
            status_changing: Some(status_changing),
            next_status: next_status.filter(|value| *value >= 0),
            previous_situation: (0..=2).contains(&previous_situation).then_some(previous_situation),
            motion_ended: Some(read!(motion_ended, object)),
        },
        shield: (shield_current.is_finite() && shield_maximum.is_finite()
            && shield_current >= 0. && shield_maximum > 0.)
            .then_some(ShieldHealth { current: shield_current, maximum: shield_maximum }),
        jumps: (jumps_used >= 0 && jumps_maximum > 0 && jumps_used <= jumps_maximum)
            .then_some(JumpCounts { used: jumps_used, maximum: jumps_maximum }),
        ground_contact,
        hit_status: (0..=3).contains(&hit_status).then_some(hit_status),
        transitions: OBSERVED_TRANSITIONS.map(|term| read!(transition_enabled, object, term)),
        battle: None,
        surfaces: [None; 4],
    };
    let position_z = read!(pos_z, object);
    let position = [read!(pos_x, object), read!(pos_y, object)];
    let scale = read!(scale, object);
    let motion_end = read!(motion_end_frame, object);
    let entry_id = read!(game_entry_id, id);
    if position_z.is_finite() && scale.is_finite() && scale > 0.
        && motion_end.is_finite() && motion_end >= 0. && (0..8).contains(&entry_id)
    {
        let capture_targets = [(0, capture_links[0]), (2, capture_links[1])].map(|(link, linked)| {
            if !linked { return None; }
            let target = read!(link_node_object_id, object, link);
            u32::try_from(target).ok().filter(|target| *target >> 28 == 0 && game::is_active(*target))
        });
        let active_attacks = (0..super::sampling::ATTACK_CAPACITY).fold(0u16, |mask, slot| {
            mask | (u16::from(read!(attack_active, object, slot, false)) << slot)
        });
        additional.battle = Some(BattleContext {
            entry_id, position_z, scale, motion_end,
            cancel_enabled: read!(cancel_enabled, object),
            passable_ground: read!(passable_ground, object),
            infliction_hit: read!(attack_infliction_now, object, game::COLLISION_KIND_MASK_HIT),
            active_attacks, capture_targets,
            dead_area: {
                let point = game::Vector3 {
                    x: position[0], y: position[1], z: position_z,
                };
                if !point.x.is_finite() || !point.y.is_finite() {
                    return identity_only();
                }
                read!(check_dead_area, &point)
            },
        });
    }
    let f = FighterSample {
        id,
        kind: read!(fighter_kind, id),
        team: read!(team, object),
        status,
        previous_status: read!(previous_status, object, 0),
        situation,
        motion: read!(motion_kind, object),
        frame: read!(motion_frame, object),
        rate: read!(motion_rate, object),
        position,
        facing: read!(facing, object),
        velocity: [
            read!(speed_x, object, game::ALL_KINETIC_ENERGY_RESERVES),
            read!(speed_y, object, game::ALL_KINETIC_ENERGY_RESERVES),
        ],
        damage: read!(damage_percent, object, 0),
        stopped,
        damage_stop,
        capture: capture_links.iter().any(|v| *v),
        capture_links,
        hitstop: stopped.then(|| read!(hitstop_remaining, object)),
        reaction: damage_status.then(|| {
            read!(
                work_float,
                object,
                work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,
            )
        }),
        additional,
        stocks: None,
        shield_stun: (status == native_states::GUARD_DAMAGE).then(|| {
            read!(
                work_int,
                object,
                work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
            )
        }),
    };
    if !same_object() || read!(status_kind, object) != status
        || read!(status_changing, object) != status_changing
        || next_status.is_some_and(|next| read!(next_status_kind, object) != next)
    {
        return None;
    }
    if !f
        .position
        .iter()
        .chain(f.velocity.iter())
        .chain([&f.frame, &f.rate, &f.facing, &f.damage])
        .all(|v| v.is_finite())
    {
        return Some(FighterSample::identity_only(f.id, f.kind, f.status));
    }
    Some(FighterSample {
        reaction: f.reaction.filter(|&frames| native_states::valid_damage_reaction(frames)),
        ..f
    })
}

/// Additional recording fields are read only when a base record is due.
pub(crate) unsafe fn recording_fields(fighter: &mut FighterSample) {
    if !fighter.has_combat_state() || !timing_matches(fighter) { return; }
    let object = game::module_accessor(fighter.id);
    fighter.stocks = observations::fighter_stock_count(fighter.id);
    fighter.additional.surfaces = std::array::from_fn(|index| {
        if !fighter.additional.ground_contact[index] { return None; }
        let mask = CONTACT_MASKS[index];
        let position = read!(ground_touch_position, object, mask);
        let normal = read!(ground_touch_normal, object, mask);
        [position.x, position.y, normal.x, normal.y].iter().all(|v| v.is_finite())
            .then(|| super::sampling::SurfaceContact {
                position: [position.x, position.y], normal: [normal.x, normal.y],
                material: read!(ground_touch_material, object, mask),
            })
    });
}

/// Equal motion frames alone cannot establish simulation identity.
pub(crate) unsafe fn timing_matches(f: &FighterSample) -> bool {
    if !game::is_active(f.id) { return false; }
    let object = game::module_accessor(f.id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != f.id
        || game::status_kind(object) != f.status || game::fighter_kind(f.id) != f.kind {
        return false;
    }
    if !f.has_combat_state() { return true; }
    game::motion_kind(object) == f.motion
        && game::motion_frame(object) == f.frame
        && game::motion_rate(object) == f.rate
        && game::situation_kind(object) == f.situation
        && game::is_stop(object) == f.stopped
        && (!f.stopped || game::is_damage_stop(object) == f.damage_stop)
        && f.hitstop.is_none_or(|remaining| game::hitstop_remaining(object) == remaining)
        && f.reaction.is_none_or(|remaining| {
            game::work_float(object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)
                == remaining
        })
        && f.shield_stun.is_none_or(|remaining| {
            game::work_int(object, work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME) == remaining
        })
        && f.additional.readiness.status_changing
            == Some(game::status_changing(object))
        && f.additional.readiness.next_status.is_none_or(|next| game::next_status_kind(object) == next)
}

#[cfg(test)]
#[derive(Clone, Copy)]
pub struct ReadCount {
    pub name: &'static str,
    pub native: u64,
    pub reused: u64,
}

#[cfg(test)]
const TRACKED: [&str; 20] = [
    "status_kind",
    "situation_kind",
    "motion_kind",
    "motion_frame",
    "motion_rate",
    "facing",
    "team",
    "is_stop",
    "is_damage_stop",
    "pos_x",
    "pos_y",
    "previous_status",
    "damage_percent",
    "speed_x",
    "speed_y",
    "work_float",
    "work_int",
    "hitstop_remaining",
    "is_link",
    "fighter_kind",
];
#[cfg(test)]
const EMPTY_COUNTS: [ReadCount; 20] = {
    let mut counts = [ReadCount {
        name: "",
        native: 0,
        reused: 0,
    }; 20];
    let mut i = 0;
    while i < 20 {
        counts[i].name = TRACKED[i];
        i += 1;
    }
    counts
};
thread_local! {
    static SAMPLE: RefCell<Option<MatchSample>> = const { RefCell::new(None) };
    static MISSING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    #[cfg(test)]
    static COUNTS: RefCell<[ReadCount; 20]> = const { RefCell::new(EMPTY_COUNTS) };
}

#[cfg(test)]
pub(super) fn count(name: &'static str, reused: bool) {
    COUNTS.with(|counts| {
        let mut counts = counts.borrow_mut();
        if let Some(c) = counts.iter_mut().find(|c| c.name == name) {
            if reused {
                c.reused = c.reused.saturating_add(1);
            } else {
                c.native = c.native.saturating_add(1);
            }
        }
    });
}

#[cfg(test)]
pub fn counts() -> [ReadCount; 20] {
    COUNTS.with(|c| *c.borrow())
}

#[cfg(not(test))]
#[inline]
pub(super) fn count(_: &str, _: bool) {}

pub fn complete() -> bool {
    query_stamp().is_some()
}

pub(super) fn unavailable() {
    MISSING.with(|m| m.set(true));
}

pub fn current() -> Option<MatchSample> {
    with_current(|sample, _| *sample)
}

// Copy only the requested facts. Never call native code while borrowing the lease.
pub(crate) fn with_current<T>(read: impl FnOnce(&MatchSample, Instant) -> T) -> Option<T> {
    let now = Instant::now();
    SAMPLE.with(|slot| {
        let sample = slot.borrow();
        let sample = sample.as_ref()?;
        sample.fighter_ref(sample.local, now)?;
        Some(read(sample, now))
    })
}

/// Copy one fighter or the lease identity without copying the full roster.
pub(crate) fn current_fighter(id: u32) -> Option<FighterSample> {
    with_current(|sample, now| sample.fighter(id, now)).flatten()
}

pub(super) fn query_stamp() -> Option<(u64, u64, Instant, u32)> {
    if MISSING.with(|missing| missing.get()) {
        return None;
    }
    with_current(|sample, _| (sample.generation, sample.update, sample.captured, sample.local))
}

pub struct SampleLease {
    previous: Option<MatchSample>,
    missing: bool,
}
impl SampleLease {
    pub fn install(sample: Option<MatchSample>) -> Self {
        let previous = SAMPLE.with(|s| s.replace(sample));
        let missing = MISSING.with(|m| m.replace(false));
        super::queries::clear();
        Self { previous, missing }
    }
}
impl Drop for SampleLease {
    fn drop(&mut self) {
        SAMPLE.with(|s| *s.borrow_mut() = self.previous);
        MISSING.with(|m| m.set(self.missing));
        super::queries::clear();
    }
}

macro_rules! query {
    ($($name:ident -> $ty:ty = $field:ident, $missing:expr;)*) => {$ (
        pub unsafe fn $name(object: *mut native::Object) -> $ty {
            let id = super::queries::admitted_object(object);
            let found = id.and_then(current_fighter);
            if let Some(f) = found {
                count(stringify!($name), true);
                return f.$field;
            }
            if id.is_some_and(|id| id >> 28 != 0) {
                count(stringify!($name), false);
                return super::queries::$name(object);
            }
            unavailable();
            $missing
        }
    )*};
}
query! {
    status_kind -> i32 = status, -1;
    situation_kind -> i32 = situation, -1;
    motion_kind -> u64 = motion, 0;
    motion_frame -> f32 = frame, f32::NAN;
    motion_rate -> f32 = rate, f32::NAN;
    facing -> f32 = facing, f32::NAN;
    team -> u64 = team, u64::MAX;
    is_stop -> bool = stopped, true;
    is_damage_stop -> bool = damage_stop, false;
}

macro_rules! axis {
    ($name:ident, $field:ident, $axis:expr) => {
        pub unsafe fn $name(object: *mut native::Object) -> f32 {
            let id = super::queries::admitted_object(object);
            let found = id.and_then(current_fighter);
            if let Some(f) = found {
                count(stringify!($name), true);
                return f.$field[$axis];
            }
            if id.is_some_and(|id| id >> 28 != 0) {
                count(stringify!($name), false);
                return super::queries::$name(object);
            }
            unavailable();
            f32::NAN
        }
    };
}
axis!(pos_x, position, 0);
axis!(pos_y, position, 1);

macro_rules! keyed {
    ($name:ident($arg:ident: $argty:ty), $ty:ty, $condition:expr, $value:expr, $missing:expr) => {
        pub unsafe fn $name(object: *mut native::Object, $arg: $argty) -> $ty {
            let Some(id) = super::queries::admitted_object(object) else {
                unavailable();
                return ($missing);
            };
            let found = current_fighter(id);
            if let Some(f) = found {
                if $condition {
                    if let Some(value) = ($value)(f) {
                        count(stringify!($name), true);
                        return value;
                    }
                }
            }
            if $condition && id >> 28 == 0 {
                unavailable();
                return ($missing);
            }
            count(stringify!($name), false);
            super::queries::$name(object, $arg)
        }
    };
}
keyed!(
    previous_status(history: u32),
    i32,
    history == 0,
    |f: super::sampling::FighterSample| Some(f.previous_status),
    -1
);
keyed!(
    damage_percent(slot: i32),
    f32,
    slot == 0,
    |f: super::sampling::FighterSample| Some(f.damage),
    f32::NAN
);
keyed!(
    speed_x(reserve: i32),
    f32,
    reserve == native::ALL_KINETIC_ENERGY_RESERVES,
    |f: super::sampling::FighterSample| Some(f.velocity[0]),
    f32::NAN
);
keyed!(
    speed_y(reserve: i32),
    f32,
    reserve == native::ALL_KINETIC_ENERGY_RESERVES,
    |f: super::sampling::FighterSample| Some(f.velocity[1]),
    f32::NAN
);
keyed!(work_float(key: i32), f32,
    matches!(key, 0x6 | 0x8) || key == kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,
    |f: super::sampling::FighterSample| match key {
        0x8 => f.additional.shield.map(|shield| shield.maximum),
        0x6 => f.additional.shield.map(|shield| shield.current),
        _ => f.reaction,
    }, f32::NAN);
keyed!(work_int(key: i32), i32,
    matches!(key, 0x10000002 | 0x10000003) || key == kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
    |f: super::sampling::FighterSample| match key {
        0x10000002 => f.additional.jumps.map(|jumps| jumps.used),
        0x10000003 => f.additional.jumps.map(|jumps| jumps.maximum),
        _ => f.shield_stun,
    }, i32::MAX);

macro_rules! battle_float {
    ($name:ident, $field:ident) => {
        pub unsafe fn $name(object: *mut native::Object) -> f32 {
            let Some(id) = super::queries::admitted_object(object) else {
                unavailable();
                return f32::NAN;
            };
            if id >> 28 == 0 {
                let value = current_fighter(id)
                    .and_then(|fighter| fighter.additional.battle)
                    .map(|battle| battle.$field);
                if let Some(value) = value {
                    count(stringify!($name), true);
                    return value;
                }
                unavailable();
                return f32::NAN;
            }
            super::queries::$name(object)
        }
    };
}
battle_float!(pos_z, position_z);
battle_float!(scale, scale);
battle_float!(motion_end_frame, motion_end);

pub unsafe fn hitstop_remaining(object: *mut native::Object) -> u64 {
    let found = super::queries::admitted_object(object)
        .and_then(current_fighter)
        .and_then(|f| f.hitstop);
    if let Some(value) = found {
        count("hitstop_remaining", true);
        value
    } else {
        unavailable();
        0
    }
}

keyed!(
    is_link(slot: i32),
    bool,
    slot == 0 || slot == 2,
    |f: super::sampling::FighterSample| Some(f.capture_links[usize::from(slot == 2)]),
    true
);

pub unsafe fn fighter_kind(id: u32) -> i32 {
    let found = current_fighter(id);
    count("fighter_kind", found.is_some());
    if let Some(f) = found {
        return f.kind;
    }
    if id >> 28 != 0 && query_stamp().is_some()
        && native::is_active(id)
    {
        let object = native::module_accessor(id);
        if super::queries::admitted_object(object) == Some(id) {
            return native::fighter_kind(id);
        }
    }
    unavailable();
    -1
}


struct Publication {
    generation: u64,
    update: u64,
    latest: Option<MatchSample>,
}

impl Publication {
    const fn new() -> Self {
        Self { generation: 0, update: 0, latest: None }
    }

    fn suspend(&mut self) { self.latest = None; }

    fn invalidate(&mut self) {
        self.suspend();
        self.generation = self.generation.wrapping_add(1);
    }

    fn publish(&mut self, mut sample: MatchSample) -> MatchSample {
        self.update = self.update.wrapping_add(1);
        sample.generation = self.generation;
        sample.update = self.update;
        self.latest = Some(sample);
        sample
    }
}

use crate::live::{controller, CONFIG};
thread_local! {
    static SAMPLER: RefCell<Publication> = const { RefCell::new(Publication::new()) };
    static REVISION: Cell<u64> = const { Cell::new(0) };
    static PUBLISHED_REVISION: Cell<u64> = const { Cell::new(0) };
}
pub(crate) unsafe fn sample_mapper(
    wrapper: *mut std::ffi::c_void, index: i32, reader: &mut Reader,
) -> Option<MatchSample> {
    let controller = controller::selected_controller(wrapper, index, CONFIG.get()?.player_index)?;
    let connected = || controller::connected(controller) != 0
        && observations::battle_menu_ready_go() == Some(true);
    if !connected() {
        invalidate();
        return None;
    }
    let revision = REVISION.with(Cell::get);
    let Some((sample, _)) = reader.read(Some(index)) else {
        suspend();
        return None;
    };
    if !connected() {
        invalidate();
        return None;
    }
    if !observations::valid_local_route(sample.local, index)
        || sample.fighter(sample.local, Instant::now()).is_none()
    {
        suspend();
        return None;
    }
    if REVISION.with(Cell::get) != revision { return None; }
    let sample = SAMPLER.with(|sampler| sampler.borrow_mut().publish(sample));
    PUBLISHED_REVISION.with(|value| value.set(revision));
    (REVISION.with(Cell::get) == revision).then_some(sample)
}

/// Re-establishes capture admission after the native mapper has returned.
/// # Safety
/// Call only from the synchronous mapper hook; never from the save worker.
pub(crate) unsafe fn capture_current(sample: &MatchSample, index: i32) -> bool {
    let revision = REVISION.with(Cell::get);
    if sample.fighter(sample.local, Instant::now()).is_none()
        || packet_fence() != Some((sample.generation, revision, sample.captured))
        || observations::battle_menu_ready_go() != Some(true)
        || !observations::valid_local_route(sample.local, index)
    {
        return false;
    }
    sample.stage_id.is_some_and(|stage| super::native::stage_id() == stage)
        && observations::battle_menu_ready_go() == Some(true)
        && packet_fence() == Some((sample.generation, revision, sample.captured))
}

/// Copied lifecycle fence only: this never samples additional fighters.
pub(crate) fn packet_fence() -> Option<(u64, u64, Instant)> {
    let revision = REVISION.with(Cell::get);
    let latest = SAMPLER.with(|sampler| sampler.borrow().latest)?;
    (PUBLISHED_REVISION.with(Cell::get) == revision
        && REVISION.with(Cell::get) == revision)
        .then_some((latest.generation, revision, latest.captured))
}

fn suspend() {
    REVISION.with(|revision| revision.set(revision.get().wrapping_add(1)));
    SAMPLER.with(|sampler| sampler.borrow_mut().suspend());
}

pub fn invalidate() {
    Reader::clear();
    REVISION.with(|revision| revision.set(revision.get().wrapping_add(1)));
    SAMPLER.with(|sampler| sampler.borrow_mut().invalidate());
}

pub fn latest() -> Option<MatchSample> {
    let revision = PUBLISHED_REVISION.with(Cell::get);
    if REVISION.with(Cell::get) != revision { return None; }
    let sample = SAMPLER.with(|sampler| sampler.borrow().latest)?;
    let fighter = sample.fighter(sample.local, Instant::now())?;
    if matches!(fighter.status, kirby_assist_core::fighters::native_states::status::DEAD
        | kirby_assist_core::fighters::native_states::status::REBIRTH) {
        return None;
    }
    (REVISION.with(Cell::get) == revision).then_some(sample)
}

