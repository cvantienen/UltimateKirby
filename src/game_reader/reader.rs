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
    pub unsafe fn read(&mut self, index: Option<i32>) -> Option<MatchSample> {
        if self.tick.is_some() && super::frame_clock::counter() != self.tick {
            #[cfg(feature = "diagnostic")]
            if index.is_some() { diagnostic::READ_TICK.fetch_add(1, Relaxed); }
            Self::clear();
            return None;
        }
        if observations::recording_active() != Some(true) {
            #[cfg(feature = "diagnostic")]
            if index.is_some() { diagnostic::READ_PHASE.fetch_add(1, Relaxed); }
            Self::clear();
            return None;
        }
        let now = Instant::now();
        let stage = game::stage_id();
        let stage_id = (stage >= 0).then_some(stage);
        let Some(roster) = observations::read_roster() else {
            #[cfg(feature = "diagnostic")]
            if index.is_some() { diagnostic::READ_ROSTER.fetch_add(1, Relaxed); }
            Self::clear();
            return None;
        };
        let ids = roster.ids;
        let missing = roster.missing;
        let training = game::is_training_mode();
        #[cfg(not(test))]
        let mode = super::scene::current();
        let local = if let Some(index) = index {
            let mut matches = ids.iter().flatten().copied().filter(|id| observations::valid_local_route(*id, index));
            match matches.next() {
                Some(id) if matches.next().is_none() => Some(id),
                _ => {
                    #[cfg(feature = "diagnostic")]
                    diagnostic::READ_ROUTE.fetch_add(1, Relaxed);
                    return None;
                }
            }
        } else { None };

        let previous = RECENT.with(|slot| {
            slot.borrow().as_ref().filter(|frame| {
                #[cfg(not(test))]
                if frame.sample.context.mode != mode { return false; }
                (frame.callback == self.callback || self.tick.is_some() && frame.tick == self.tick)
                    && stage_id.is_some() && frame.sample.stage_id == stage_id
                    && frame.sample.context.training == training
                    && frame.sample.context.entries == roster.entries
                    && frame.sample.context.unresolved_entries == missing && frame.sample.roster(now) == Some(ids)
            }).copied()
        });
        let mut cacheable = true;
        let reusable = previous.and_then(|mut frame| {
            for (id, fighter) in ids.iter().zip(&mut frame.sample.fighters) {
                if id.is_none() { continue; }
                if fighter.as_ref().is_none_or(|f| {
                    !timing_matches(f) || (frame.callback != self.callback && !can_reuse_pose(f))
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
                sample.context = super::sampling::MatchContext {
                    unresolved_entries: missing,
                    entries: roster.entries,
                    #[cfg(not(test))]
                    mode,
                    training,
                    slow_rate: game::slow_rate(),
                    #[cfg(not(test))]
                    remaining_frames: game::remaining_match_frames(),
                    #[cfg(not(test))]
                    frame_delta: game::frame_delta(),
                    #[cfg(not(test))]
                    stage_scroll_x: game::stage_scroll_x(),
                    #[cfg(not(test))]
                    stage_gimmick: game::stage_gimmick(),
                };
                sample.roster_ids = ids;
                // Check the local fighter before spending reads on opponents.
                let slots = (0..CAPACITY).filter(|&i| ids[i] == local)
                    .chain((0..CAPACITY).filter(|&i| ids[i] != local));
                for slot in slots {
                    let Some(id) = ids[slot] else { continue };
                    if observations::recording_active() != Some(true) {
                        #[cfg(feature = "diagnostic")]
                        if index.is_some() { diagnostic::READ_PHASE.fetch_add(1, Relaxed); }
                        return None;
                    }
                    sample.fighters[slot] = read_fighter(id);
                    if Some(id) == local && !sample.fighters[slot].is_some_and(|f| f.has_combat_state()) {
                        #[cfg(feature = "diagnostic")]
                        diagnostic::READ_LOCAL.fetch_add(1, Relaxed);
                        return None;
                    }
                }
                sample
            }
        };
        if index.is_none() {
            // DEAD, STANDBY and REBIRTH retain entry resources even when
            // pose modules are unavailable. Never carry the prior stock forward.
            for fighter in sample.fighters.iter_mut().flatten() {
                if is_lifecycle_status(fighter.status)
                    && fighter.additional.entry_id.is_some() && timing_matches(fighter)
                {
                    copy_entry_resources(fighter);
                }
            }
        }
        let active = observations::recording_active() == Some(true);
        #[cfg(not(test))]
        let active = active && super::scene::current() == mode;
        let active = active && game::is_training_mode() == training;
        let same_stage = active && game::stage_id() == stage;
        if !same_stage || self.tick.is_some() && super::frame_clock::counter() != self.tick {
            #[cfg(feature = "diagnostic")]
            if index.is_some() {
                let reason = if !active { &diagnostic::READ_PHASE } else if !same_stage {
                    &diagnostic::READ_STAGE
                } else { &diagnostic::READ_TICK };
                reason.fetch_add(1, Relaxed);
            }
            Self::clear();
            return None;
        }
        #[cfg(feature = "diagnostic")]
        {
            diagnostic::UNRESOLVED.fetch_add(missing, Relaxed);
            for (id, fighter) in sample.roster_ids.iter().zip(&sample.fighters) {
                if id.is_none() { continue; }
                match fighter {
                    Some(f) if f.has_combat_state() => &diagnostic::FIGHTER_SAMPLES,
                    Some(_) => &diagnostic::IDENTITY_ONLY,
                    None => &diagnostic::MISSING_FIGHTERS,
                }.fetch_add(1, Relaxed);
            }
        }
        if cacheable {
            RECENT.with(|slot| *slot.borrow_mut() = Some(Frame {
                callback: self.callback, tick: self.tick, sample,
            }));
        }
        if let Some(local) = local {
            if !sample.fighter_ref(local, now).is_some_and(|f| f.has_combat_state()) {
                #[cfg(feature = "diagnostic")]
                diagnostic::READ_LOCAL.fetch_add(1, Relaxed);
                return None;
            }
            sample.local = local;
            if stage_id.is_none() {
                #[cfg(feature = "diagnostic")]
                diagnostic::READ_STAGE.fetch_add(1, Relaxed);
                return None;
            }
            for slot in &mut sample.fighters {
                *slot = slot.filter(|f| f.has_combat_state() || matches!(f.status, status::DEAD | status::REBIRTH));
            }
        }
        Some(sample)
    }
}

/// Work IDs encode the storage type in the top nibble. Only use selectors
/// listed for the current object's kind and status in fields.rs.
pub(super) unsafe fn work_bits(object: *mut game::Object, key: i32) -> u32 {
    match key >> 28 {
        0 => read!(work_float, object, key).to_bits(),
        1 => read!(work_int, object, key) as u32,
        2 => u32::from(read!(is_flag, object, key)),
        _ => unreachable!(),
    }
}

unsafe fn copy_entry_resources(fighter: &mut FighterSample) {
    let resources = observations::fighter_resources(fighter.id);
    fighter.stocks = resources.stocks;
    fighter.additional.info = resources.info;
    fighter.additional.hit_points = resources.hp;
    fighter.additional.is_cpu = resources.cpu;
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
    if status < 0 {
        return None;
    }
    let kind = read!(fighter_kind, id);
    let entry_id = read!(game_entry_id, id);
    let valid_identity = || same_object() && read!(fighter_kind, id) == kind
        && read!(game_entry_id, id) == entry_id && read!(status_kind, object) == status;
    let mut identity = FighterSample::identity_only(id, kind, status);
    identity.additional.entry_id = (0..8).contains(&entry_id).then_some(entry_id);
    if is_lifecycle_status(status) {
        return valid_identity().then_some(identity);
    }
    use native_states::situation;
    let situation = read!(situation_kind, object);
    identity.additional.native_situation = (situation::GROUND..=situation::ODD)
        .contains(&situation).then_some(situation);
    let stable = || valid_identity() && read!(situation_kind, object) == situation;
    copy_entry_resources(&mut identity);
    if !stable() { return None; }
    // Outfield and odd situations have no verified pose/module contract.
    if !super::sampling::recordable_situation(situation) {
        return Some(identity);
    }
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
    let position = [read!(pos_x, object), read!(pos_y, object)];
    let position_z = read!(pos_z, object);
    let scale = read!(scale, object);
    let motion_end = read!(motion_end_frame, object);
    let active_attacks = (0..super::sampling::ATTACK_CAPACITY).fold(0u16, |mask, slot| {
        mask | (u16::from(read!(attack_active, object, slot, false)) << slot)
    });
    use super::sampling::{fields, TransitionWords, FIRST_TERM, TERM_COUNT};
    let mut words = TransitionWords::default();
    for index in 0..TERM_COUNT {
        if read!(transition_enabled, object, FIRST_TERM + index as i32) {
            words[index / 64] |= 1 << (index % 64);
        }
    }
    let mut character = [0; fields::WIDTH];
    for (index, &(_, key)) in fields::character(kind).iter().enumerate() {
        character[index] = work_bits(object, key);
    }
    let inputs = super::sampling::InputHistory {
        buttons: read!(input_buttons, object),
        previous_buttons: read!(input_previous_buttons, object),
        triggers: read!(input_triggers, object),
        releases: read!(input_releases, object),
        pad_flags: read!(input_pad_flags, object),
        stick: [read!(get_stick_x, object), read!(get_stick_y, object)],
        previous_stick: [read!(previous_stick_x, object), read!(previous_stick_y, object)],
        sub_stick: [read!(sub_stick_x, object), read!(sub_stick_y, object)],
        previous_sub_stick: [read!(previous_sub_stick_x, object), read!(previous_sub_stick_y, object)],
        flick: [read!(flick_x, object), read!(flick_y, object)],
        command_life_max: read!(command_life_max, object),
        aerial_attack_kind: read!(aerial_attack_kind, object),
        flick_jump_enabled: read!(flick_jump_enabled, object),
    };
    let mut additional = AdditionalFighterFacts {
        inputs: Some(inputs),
        position_z: position_z.is_finite().then_some(position_z),
        scale: (scale.is_finite() && scale > 0.).then_some(scale),
        motion_end: (motion_end.is_finite() && motion_end >= 0.).then_some(motion_end),
        active_attacks,
        // This instance field is also used for trip attribution outside damage states.
        attacker_entry: Some(read!(work_int, object, work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID)),
        bucket_gauge: (kind == kirby_assist_core::fighters::fighter_kinds::MR_GAME_AND_WATCH)
            .then(|| read!(work_float, object, work_ids::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE))
            .filter(|value| value.is_finite()),
        readiness: super::sampling::NativeReadiness {
            status_changing: Some(status_changing),
            next_status: next_status.filter(|value| *value >= 0),
            previous_situation: (situation::GROUND..=situation::ODD).contains(&previous_situation).then_some(previous_situation),
            motion_ended: Some(read!(motion_ended, object)),
        },
        shield: (shield_current.is_finite() && shield_maximum.is_finite()
            && shield_current >= 0. && shield_maximum > 0.)
            .then_some(ShieldHealth { current: shield_current, maximum: shield_maximum }),
        jumps: (jumps_used >= 0 && jumps_maximum > 0 && jumps_used <= jumps_maximum)
            .then_some(JumpCounts { used: jumps_used, maximum: jumps_maximum }),
        ground_contact,
        hit_status: (0..=3).contains(&hit_status).then_some(hit_status),
        transitions: OBSERVED_TRANSITIONS.map(|term| {
            let index = (term - FIRST_TERM) as usize;
            words[index / 64] & (1 << (index % 64)) != 0
        }),
        transition_words: Some(words),
        character: Some(character),
        ..identity.additional
    };
    if position_z.is_finite() && scale.is_finite() && scale > 0.
        && motion_end.is_finite() && motion_end >= 0. && (0..8).contains(&entry_id)
    {
        let capture_targets = [(0, capture_links[0]), (2, capture_links[1])].map(|(link, linked)| {
            if !linked { return None; }
            let target = read!(link_node_object_id, object, link);
            u32::try_from(target).ok().filter(|&target| {
                if target == id || target >> 28 != 0 || !game::is_active(target) { return false; }
                let other = game::module_accessor(target);
                game::object_pointer_aligned(other) && game::battle_object_id(other) == target
                    && read!(is_link, object, link)
                    && read!(link_node_object_id, object, link) == u64::from(target)
            })
        });
        additional.battle = Some(BattleContext {
            entry_id, position_z, scale, motion_end,
            cancel_enabled: read!(cancel_enabled, object),
            passable_ground: read!(passable_ground, object),
            infliction_hit: read!(attack_infliction_now, object, game::COLLISION_KIND_MASK_HIT),
            active_attacks, capture_targets,
            dead_area: {
                let point = game::Vector3 { x: position[0], y: position[1], z: position_z };
                if !point.x.is_finite() || !point.y.is_finite() {
                    return stable().then_some(identity);
                }
                read!(check_dead_area, &point)
            },
        });
    }
    additional_surfaces(&mut additional, object);
    let f = FighterSample {
        id,
        kind,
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
            read!(work_float, object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,)
        }),
        additional,
        stocks: identity.stocks,
        shield_stun: (status == native_states::GUARD_DAMAGE && !status_changing
            && stable() && !read!(status_changing, object)).then(|| {
            read!(
                work_int,
                object,
                work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
            )
        }),
    };
    if !stable()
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
        return Some(identity);
    }
    Some(FighterSample {
        reaction: f.reaction.filter(|&frames| native_states::valid_damage_reaction(frames)),
        ..f
    })
}

unsafe fn additional_surfaces(facts: &mut AdditionalFighterFacts, object: *mut game::Object) {
    facts.surfaces = std::array::from_fn(|index| {
        if !facts.ground_contact[index] { return None; }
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

/// A later callback may observe a new attack or input during the same tick.
/// Retain same-callback sharing without rescanning all slots on every query.
unsafe fn can_reuse_pose(f: &FighterSample) -> bool {
    if !f.has_recording_pose() || !game::is_active(f.id) { return false; }
    let object = game::module_accessor(f.id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != f.id {
        return false;
    }
    let Some(input) = f.additional.inputs else { return false };
    game::facing(object) == f.facing
        && game::input_triggers(object) == input.triggers
        && game::input_releases(object) == input.releases
        && game::sub_stick_x(object).to_bits() == input.sub_stick[0].to_bits()
        && game::sub_stick_y(object).to_bits() == input.sub_stick[1].to_bits()
        && f.additional.shield.is_some_and(|s| game::work_float(object, SHIELD_CURRENT) == s.current)
        && f.additional.jumps.is_some_and(|j| game::work_int(object, JUMPS_USED) == j.used)
        && (0..super::sampling::ATTACK_CAPACITY).all(|slot| {
            game::attack_active(object, slot, false) == (f.additional.active_attacks & (1 << slot) != 0)
        })
}

/// Equal motion frames alone cannot establish simulation identity.
pub(crate) unsafe fn timing_matches(f: &FighterSample) -> bool {
    if !game::is_active(f.id) { return false; }
    let object = game::module_accessor(f.id);
    if !game::object_pointer_aligned(object) || game::battle_object_id(object) != f.id
        || game::status_kind(object) != f.status || game::fighter_kind(f.id) != f.kind {
        return false;
    }
    if f.additional.entry_id.is_some_and(|entry| game::game_entry_id(f.id) != entry) {
        return false;
    }
    if !f.has_recording_pose() {
        return f.additional.native_situation.is_none_or(|s| game::situation_kind(object) == s);
    }
    game::motion_kind(object) == f.motion
        && game::motion_frame(object) == f.frame
        && game::motion_rate(object) == f.rate
        && game::situation_kind(object) == f.situation
        && game::pos_x(object) == f.position[0] && game::pos_y(object) == f.position[1]
        && game::damage_percent(object, 0) == f.damage
        && f.additional.readiness.motion_ended == Some(game::motion_ended(object))
        && f.additional.inputs.is_none_or(|input| {
            game::input_buttons(object) == input.buttons
                && game::get_stick_x(object).to_bits() == input.stick[0].to_bits()
                && game::get_stick_y(object).to_bits() == input.stick[1].to_bits()
        })
        && game::is_stop(object) == f.stopped
        && (!f.stopped || game::is_damage_stop(object) == f.damage_stop)
        && f.hitstop.is_none_or(|remaining| game::hitstop_remaining(object) == remaining)
        && f.reaction.is_none_or(|remaining| {
            game::work_float(object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)
                == remaining
        })
        && f.additional.readiness.status_changing == Some(game::status_changing(object))
        && game::status_kind(object) == f.status
        && f.shield_stun.is_none_or(|remaining| {
            game::work_int(object, work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME) == remaining
        })
        && (f.additional.readiness.status_changing != Some(true) || {
            let next = game::next_status_kind(object);
            f.additional.readiness.next_status == (next >= 0).then_some(next)
        })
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
    let mut counts = [ReadCount { name: "", native: 0, reused: 0 }; 20];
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

// A baseline field missing from a fighter stays unavailable. Only other
// object categories and keys outside the baseline may fall back to a live read.
macro_rules! baseline_queries {
    ($(
        $name:ident $(($arg:ident: $argty:ty, $covered:expr))? -> $ty:ty,
        $missing:expr, |$fighter:ident| $value:expr;
    )*) => {$(
        pub unsafe fn $name(object: *mut native::Object $(, $arg: $argty)?) -> $ty {
            let Some(id) = super::queries::admitted_object(object) else {
                unavailable();
                return $missing;
            };
            if id >> 28 != 0 $(|| !($covered))? {
                count(stringify!($name), false);
                return super::queries::$name(object $(, $arg)?);
            }
            match current_fighter(id).and_then(|$fighter| $value) {
                Some(value) => {
                    count(stringify!($name), true);
                    value
                }
                None => {
                    unavailable();
                    $missing
                }
            }
        }
    )*};
}

baseline_queries! {
    status_kind -> i32, -1, |fighter| Some(fighter.status);
    situation_kind -> i32, -1, |fighter| Some(fighter.situation);
    motion_kind -> u64, 0, |fighter| Some(fighter.motion);
    motion_frame -> f32, f32::NAN, |fighter| Some(fighter.frame);
    motion_rate -> f32, f32::NAN, |fighter| Some(fighter.rate);
    facing -> f32, f32::NAN, |fighter| Some(fighter.facing);
    team -> u64, u64::MAX, |fighter| Some(fighter.team);
    is_stop -> bool, true, |fighter| Some(fighter.stopped);
    is_damage_stop -> bool, false, |fighter| Some(fighter.damage_stop);
    pos_x -> f32, f32::NAN, |fighter| Some(fighter.position[0]);
    pos_y -> f32, f32::NAN, |fighter| Some(fighter.position[1]);
    previous_status(history: u32, history == 0) -> i32, -1, |fighter| Some(fighter.previous_status);
    damage_percent(slot: i32, slot == 0) -> f32, f32::NAN, |fighter| Some(fighter.damage);
    speed_x(reserve: i32, reserve == native::ALL_KINETIC_ENERGY_RESERVES) -> f32, f32::NAN,
        |fighter| Some(fighter.velocity[0]);
    speed_y(reserve: i32, reserve == native::ALL_KINETIC_ENERGY_RESERVES) -> f32, f32::NAN,
        |fighter| Some(fighter.velocity[1]);
    is_link(slot: i32, matches!(slot, 0 | 2)) -> bool, true,
        |fighter| Some(fighter.capture_links[usize::from(slot == 2)]);
    work_float(key: i32,
        matches!(key, work_ids::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE | SHIELD_CURRENT | SHIELD_MAXIMUM | work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)) -> f32,
        f32::NAN, |fighter| match key {
            work_ids::FIGHTER_GAMEWATCH_INSTANCE_WORK_ID_FLOAT_SPECIAL_LW_GAUGE => fighter.additional.bucket_gauge,
            SHIELD_CURRENT => fighter.additional.shield.map(|shield| shield.current),
            SHIELD_MAXIMUM => fighter.additional.shield.map(|shield| shield.maximum),
            _ => fighter.reaction,
        };
    work_int(key: i32,
        matches!(key, work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID | JUMPS_USED | JUMPS_MAXIMUM | work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME)) -> i32,
        i32::MAX, |fighter| match key {
            work_ids::FIGHTER_INSTANCE_WORK_ID_INT_SUCCEED_ATTACKER_ENTRY_ID => fighter.additional.attacker_entry,
            JUMPS_USED => fighter.additional.jumps.map(|jumps| jumps.used),
            JUMPS_MAXIMUM => fighter.additional.jumps.map(|jumps| jumps.maximum),
            _ => fighter.shield_stun,
        };
}

baseline_queries! {
    pos_z -> f32, f32::NAN, |fighter| fighter.additional.position_z;
    scale -> f32, f32::NAN, |fighter| fighter.additional.scale;
    motion_end_frame -> f32, f32::NAN, |fighter| fighter.additional.motion_end;
}

pub unsafe fn hitstop_remaining(object: *mut native::Object) -> u64 {
    let found = super::queries::admitted_object(object).and_then(current_fighter).and_then(|f| f.hitstop);
    if let Some(value) = found {
        count("hitstop_remaining", true);
        value
    } else {
        unavailable();
        0
    }
}

pub unsafe fn fighter_kind(id: u32) -> i32 {
    let found = current_fighter(id);
    count("fighter_kind", found.is_some());
    if let Some(f) = found {
        return f.kind;
    }
    if id >> 28 != 0 && query_stamp().is_some() && native::is_active(id) {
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
#[cfg(feature = "diagnostic")]
use crate::live::diagnostic;
#[cfg(feature = "diagnostic")]
use std::sync::atomic::Ordering::Relaxed;

thread_local! {
    static SAMPLER: RefCell<Publication> = const { RefCell::new(Publication::new()) };
    static REVISION: Cell<u64> = const { Cell::new(0) };
    static PUBLISHED_REVISION: Cell<u64> = const { Cell::new(0) };
}
pub(crate) unsafe fn sample_mapper(
    wrapper: *mut std::ffi::c_void, index: i32, reader: &mut Reader,
) -> Option<MatchSample> {
    let Some(controller) = controller::selected_controller(wrapper, index, CONFIG.get()?.player_index) else {
        #[cfg(feature = "diagnostic")]
        diagnostic::UNSELECTED.fetch_add(1, Relaxed);
        return None;
    };
    let connected = || {
        if controller::connected(controller) == 0 {
            #[cfg(feature = "diagnostic")]
            diagnostic::DISCONNECTED.fetch_add(1, Relaxed);
            return false;
        }
        let ready = observations::battle_menu_ready_go() == Some(true);
        #[cfg(feature = "diagnostic")]
        if !ready {
            diagnostic::NOT_READY.fetch_add(1, Relaxed);
        }
        ready
    };
    if !connected() {
        invalidate();
        return None;
    }
    let revision = REVISION.with(Cell::get);
    let Some(sample) = reader.read(Some(index)) else {
        #[cfg(feature = "diagnostic")]
        diagnostic::READ_FAILED.fetch_add(1, Relaxed);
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
        #[cfg(feature = "diagnostic")]
        diagnostic::STALE.fetch_add(1, Relaxed);
        suspend();
        return None;
    }
    if REVISION.with(Cell::get) != revision {
        #[cfg(feature = "diagnostic")]
        diagnostic::STALE.fetch_add(1, Relaxed);
        return None;
    }
    let sample = SAMPLER.with(|sampler| sampler.borrow_mut().publish(sample));
    PUBLISHED_REVISION.with(|value| value.set(revision));
    let current = REVISION.with(Cell::get) == revision;
    #[cfg(feature = "diagnostic")]
    if current {
        diagnostic::SAMPLED.fetch_add(1, Relaxed);
    } else {
        diagnostic::STALE.fetch_add(1, Relaxed);
    }
    current.then_some(sample)
}

/// Re-establishes capture admission after the native mapper has returned.
/// # Safety
/// Call only from the synchronous mapper hook; never from the save worker.
#[cfg(test)]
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
        && super::native::is_training_mode() == sample.context.training
        && observations::battle_menu_ready_go() == Some(true)
        && packet_fence() == Some((sample.generation, revision, sample.captured))
}

/// Copied lifecycle fence only: this never samples additional fighters.
#[cfg(test)]
pub(crate) fn packet_fence() -> Option<(u64, u64, Instant)> {
    let revision = REVISION.with(Cell::get);
    let fence = SAMPLER.with(|sampler| {
        sampler.borrow().latest.as_ref().map(|latest| (latest.generation, revision, latest.captured))
    })?;
    (PUBLISHED_REVISION.with(Cell::get) == revision
        && REVISION.with(Cell::get) == revision).then_some(fence)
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

