//! Copied diagnostic observations using the shared verified collector, without Training state.
use super::game;
use super::telemetry;
use crate::diagnostics::continuous as transport;
use kirby_assist_core::battle_objects;
use kirby_assist_core::unified_udp::{
    FighterObservation, GameContextObservation, TimedFighterObservation,
};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

static LAST: Mutex<Option<Instant>> = Mutex::new(None);
/// Ensures network threads begin only after a real, validated battle callback exists.
static TRANSPORT_START_ATTEMPTED: AtomicBool = AtomicBool::new(false);
static SAMPLING: AtomicBool = AtomicBool::new(false);
static PROJECTILES: Mutex<ProjectileRoster> = Mutex::new(ProjectileRoster {
    session: 0,
    ids: [None; 32],
});
struct ProjectileRoster {
    session: u64,
    ids: [Option<u32>; 32],
}
impl ProjectileRoster {
    fn current(&mut self) -> &mut [Option<u32>; 32] {
        let session = transport::session();
        if self.session != session {
            self.session = session;
            self.ids = [None; 32];
        }
        &mut self.ids
    }
}
struct SamplingGuard;
impl Drop for SamplingGuard {
    fn drop(&mut self) {
        SAMPLING.store(false, Ordering::Release);
    }
}

/// Starts the independent network worker once a real fighter callback has been validated.
/// Beginner explanation: opening the game alone will not create a socket/thread until battle callbacks run.
pub(super) unsafe fn start_after_validated_callback(object: *mut game::Object) {
    if !super::RUNTIME_ENABLED.load(Ordering::Acquire)
        || !transport::enabled()
        || TRANSPORT_START_ATTEMPTED.load(Ordering::Acquire)
        || object.is_null()
    {
        return;
    }
    let identifier = game::battle_object_id(object);
    if identifier >> 28 != battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(identifier)
        || game::module_accessor(identifier) != object
    {
        return;
    }
    if TRANSPORT_START_ATTEMPTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if !transport::start() {
        TRANSPORT_START_ATTEMPTED.store(false, Ordering::Release);
    }
}

/// Read-only discovery after the existing ATTACK trampoline; no separate hook.
pub(super) unsafe fn remember_attack(object: *mut game::Object) {
    if !super::RUNTIME_ENABLED.load(Ordering::Acquire)
        || !transport::raw_enabled() || !transport::ready() || object.is_null() {
        return;
    }
    let id = game::battle_object_id(object);
    if !matches!(
        id >> 28,
        battle_objects::OBJECT_CATEGORY_WEAPON | battle_objects::OBJECT_CATEGORY_ITEM
    ) || !game::is_active(id)
        || game::module_accessor(id) != object
    {
        return;
    }
    if let Ok(mut roster) = PROJECTILES.try_lock() {
        let ids = roster.current();
        if !ids.contains(&Some(id)) {
            ids.rotate_right(1);
            ids[0] = Some(id);
        }
    }
}

pub(super) unsafe fn observe(object: *mut game::Object) {
    if !super::RUNTIME_ENABLED.load(Ordering::Acquire)
        || !transport::raw_enabled() || !transport::ready() {
        if let Ok(mut roster) = PROJECTILES.try_lock() {
            roster.ids = [None; 32];
        }
        return;
    }
    if object.is_null() {
        return;
    }
    let id = game::battle_object_id(object);
    if id >> 28 != battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
        || game::module_accessor(id) != object
    {
        return;
    }
    if SAMPLING.swap(true, Ordering::Acquire) {
        return;
    }
    let _guard = SamplingGuard;
    // Scalar reads are callback-local and independently capped per fighter.
    // A global roster throttle must not starve later callbacks in the frame.
    copy_basic_observations(object);
    let Ok(mut last) = LAST.try_lock() else {
        return;
    };
    if last.is_some_and(|t| t.elapsed() < Duration::from_millis(8)) {
        return;
    }
    *last = Some(Instant::now());
    drop(last);
    {
        let session = transport::session();
        let admit = || transport::ready() && transport::session() == session;
        let Some(ids) = super::fighter_ids() else {
            return;
        };
        for id in ids.into_iter().flatten() {
            telemetry::collect_object(id, admit, transport::publish);
        }
        let projectiles = PROJECTILES
            .try_lock()
            .map(|mut roster| *roster.current())
            .unwrap_or([None; 32]);
        for id in projectiles.into_iter().flatten() {
            if game::is_active(id) {
                telemetry::collect_object(id, admit, transport::publish);
            } else if let Ok(mut roster) = PROJECTILES.try_lock() {
                for entry in roster
                    .current()
                    .iter_mut()
                    .filter(|entry| **entry == Some(id))
                {
                    *entry = None;
                }
            }
        }
    }
}

/// Copies the AutoSmash scalar schema from the validated manager on the existing hook.
/// No worker thread dereferences game pointers and no gameplay state is modified.
unsafe fn copy_basic_observations(callback_accessor: *mut game::Object) {
    let slot = super::MANAGER_SLOT.load(Ordering::Acquire);
    if slot == 0 {
        return;
    }
    let manager = (slot as *const *mut game::Object).read();
    if manager.is_null() {
        return;
    }
    let count = game::entry_count(manager);
    if !(1..=8).contains(&count) {
        if let Ok(mut context) = transport::GAME_CONTEXT.try_lock() {
            *context = None;
        }
        if let Ok(mut observations) = transport::FIGHTER_OBSERVATIONS.try_lock() {
            observations.fill(None);
        }
        return;
    }
    let result_mode = game::is_result(manager);
    let now = Instant::now();
    if let Ok(mut context) = transport::GAME_CONTEXT.try_lock() {
        *context = Some(GameContextObservation {
            ready_go: game::is_ready_go(manager),
            result_mode,
            fighter_entry_count: count as u32,
            stage_identifier: game::stage_id(),
            sampled_instant: now,
        });
    }
    let Ok(mut observations) = transport::FIGHTER_OBSERVATIONS.try_lock() else {
        return;
    };
    if result_mode {
        observations.fill(None);
        return;
    }
    let mut present = [false; 8];
    for ordinal in 0..count {
        let entry_identifier = game::entry_id(manager, ordinal);
        if !(0..8).contains(&entry_identifier) {
            continue;
        }
        let entry = entry_identifier as usize;
        present[entry] = true;
        let fighter_entry = game::fighter_entry(manager, entry_identifier) as *mut game::Object;
        if fighter_entry.is_null() {
            continue;
        }
        let identifier = game::current_fighter_id(fighter_entry);
        if identifier > u32::MAX as u64 {
            continue;
        }
        let identifier = identifier as u32;
        if identifier >> 28 != battle_objects::OBJECT_CATEGORY_FIGHTER
            || !game::is_active(identifier)
        {
            continue;
        }
        let accessor = game::module_accessor(identifier);
        // Borrow fighter scalar data only from the accessor supplied by this native callback.
        // An active ID alone does not establish another fighter's pointer lifetime here.
        if accessor.is_null() || accessor != callback_accessor {
            continue;
        }
        if observations[entry].is_some_and(|sample| {
            sample.observation.fighter_object_identifier == identifier
                && sample.sampled_instant.elapsed() < Duration::from_millis(50)
        }) {
            continue;
        }
        observations[entry] = None;
        let information = game::fighter_information(manager, entry_identifier);
        let remaining_stocks = if information.is_null() {
            None
        } else {
            u32::try_from(game::stock_count(information)).ok()
        };
        let observation = FighterObservation {
            player_entry_identifier: entry_identifier as u32,
            fighter_object_identifier: identifier,
            fighter_kind: game::fighter_kind(identifier),
            status_kind: game::status_kind(accessor),
            situation_kind: game::situation_kind(accessor),
            position_x: game::pos_x(accessor),
            position_y: game::pos_y(accessor),
            facing_direction: game::facing(accessor),
            damage_percent: game::damage_percent(accessor, 0),
            animation_frame: game::motion_frame(accessor),
            motion_identifier: game::motion_kind(accessor),
            remaining_stocks,
            velocity_x: game::speed_x(accessor, game::ALL_KINETIC_ENERGY_RESERVES),
            velocity_y: game::speed_y(accessor, game::ALL_KINETIC_ENERGY_RESERVES),
        };
        if observation.is_valid() {
            observations[entry] = Some(TimedFighterObservation {
                observation,
                sampled_instant: now,
            });
        }
    }
    for (entry, present) in present.into_iter().enumerate() {
        if !present {
            observations[entry] = None;
        }
    }
}
