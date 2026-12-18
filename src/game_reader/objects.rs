//! Independent, bounded attack-observed weapon/item identities; not full enumeration.
use super::{capture_profile::OBJECT_CAPACITY, native as game, sampling::ObjectSample};
#[cfg(test)]
use super::sampling::MatchSample;
#[cfg(test)]
use super::sampling::FRESHNESS;
#[cfg(test)]
use std::{sync::{atomic::{AtomicU64, Ordering}, Mutex}, time::Instant};

macro_rules! read {
    ($name:ident, $($args:expr),* $(,)?) => {{
        super::cached::count(stringify!($name), false);
        super::capture_profile::count_additional_read();
        game::$name($($args),*)
    }};
}

#[cfg(test)]
#[derive(Clone, Copy)]
struct Snapshot {
    revision: u64,
    generation: u64,
    update: u64,
    captured: Instant,
    objects: [Option<ObjectSample>; OBJECT_CAPACITY],
}
#[cfg(test)]
static LATEST: Mutex<Option<Snapshot>> = Mutex::new(None);
#[cfg(test)]
static REVISION: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
pub(super) fn publish(sample: &MatchSample, objects: [Option<ObjectSample>; OBJECT_CAPACITY]) {
    let revision = REVISION.load(Ordering::Acquire);
    if let Ok(mut latest) = LATEST.try_lock() {
        if REVISION.load(Ordering::Acquire) != revision { return; }
        *latest = Some(Snapshot {
            revision, generation: sample.generation, update: sample.update, captured: sample.captured, objects,
        });
    }
}

/// Copied observations only; a matching, fresh fighter packet is required.
#[cfg(test)]
pub(crate) fn latest(sample: &MatchSample) -> Option<[Option<ObjectSample>; OBJECT_CAPACITY]> {
    let revision = REVISION.load(Ordering::Acquire);
    let latest = (*LATEST.try_lock().ok()?)?;
    (latest.revision == revision && REVISION.load(Ordering::Acquire) == revision
        && latest.generation == sample.generation && latest.update == sample.update
        && latest.captured == sample.captured
        && Instant::now().checked_duration_since(latest.captured)? <= FRESHNESS)
        .then_some(latest.objects)
}
use kirby_assist_core::shared::observations::projectiles::Sources;

static SOURCES: Sources = Sources::new();

pub unsafe fn remember(object: *mut game::Object) {
    if !game::object_pointer_aligned(object) { return; }
    let id = game::battle_object_id(object);
    if matches!(id >> 28,
        kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_WEAPON
            | kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_ITEM)
        && game::is_active(id)
        && game::module_accessor(id) == object {
        SOURCES.remember(id);
    }
}

pub fn clear() {
    SOURCES.clear();
    #[cfg(test)]
    {
        REVISION.fetch_add(1, Ordering::AcqRel);
        if let Ok(mut latest) = LATEST.try_lock() { *latest = None; }
    }
}

#[cfg(test)]
pub(crate) fn while_snapshot_locked(action: impl FnOnce()) {
    let _guard = LATEST.try_lock().expect("uncontended test snapshot");
    action();
}

pub unsafe fn collect_if_requested(requested: bool) -> [Option<ObjectSample>; OBJECT_CAPACITY] {
    if !requested { return [None; OBJECT_CAPACITY]; }
    collect()
}

pub unsafe fn collect() -> [Option<ObjectSample>; OBJECT_CAPACITY] {
    SOURCES.snapshot().map(|key| {
        let id = key?.id;
        if !game::is_active(id) { SOURCES.forget(id); return None; }
        let object = game::module_accessor(id);
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id { return None; }
        let sample = ObjectSample {
            id, kind: read!(fighter_kind, id), owner: read!(team_owner_id, object),
            status: read!(status_kind, object),
            position: [read!(pos_x, object), read!(pos_y, object), read!(pos_z, object)],
            velocity: [read!(speed_x, object, game::ALL_KINETIC_ENERGY_RESERVES),
                read!(speed_y, object, game::ALL_KINETIC_ENERGY_RESERVES)],
            active_attacks: (0..super::capture_profile::ATTACK_CAPACITY).fold(0u16, |mask, slot| {
                mask | (u16::from(read!(attack_active, object, slot, false)) << slot)
            }),
        };
        if !game::is_active(id) || game::module_accessor(id) != object
            || game::battle_object_id(object) != id
            || game::status_kind(object) != sample.status
            || game::fighter_kind(id) != sample.kind
            || game::team_owner_id(object) != sample.owner
            || !sample.position.iter().chain(sample.velocity.iter()).all(|v| v.is_finite()) {
            return None;
        }
        Some(sample)
    })
}
