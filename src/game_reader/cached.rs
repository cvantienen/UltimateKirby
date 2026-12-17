//! Baseline query reuse is restricted to the current synchronous mapper callback.
use super::{native, sampling::{FighterSample, MatchSample}};
use std::cell::RefCell;
use std::time::Instant;

#[derive(Clone, Copy)]
pub struct ReadCount {
    pub name: &'static str,
    pub native: u64,
    pub reused: u64,
}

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
    static COUNTS: RefCell<[ReadCount; 20]> = const { RefCell::new(EMPTY_COUNTS) };
}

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

pub fn counts() -> [ReadCount; 20] {
    COUNTS.with(|c| *c.borrow())
}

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
pub(super) fn current_fighter(id: u32) -> Option<FighterSample> {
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
