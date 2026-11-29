//! Copied diagnostic observations using the shared verified collector, without Training state.
use super::{game, telemetry};
use crate::diagnostics::continuous as transport;
use kirby_assist_core::battle_objects;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

static LAST: Mutex<Option<Instant>> = Mutex::new(None);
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

/// Read-only discovery after the existing ATTACK trampoline; no separate hook.
pub(super) unsafe fn remember_attack(object: *mut game::Object) {
    if !transport::ready() || object.is_null() {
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
    if !transport::ready() {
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
    let Ok(mut last) = LAST.try_lock() else {
        return;
    };
    if last.is_some_and(|t| t.elapsed() < Duration::from_millis(16)) {
        return;
    }
    *last = Some(Instant::now());
    drop(last);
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
