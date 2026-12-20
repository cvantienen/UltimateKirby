//! Skyline hook layer over the portable projectile source tracker.
//! Technical: Records copied weapon/item IDs from native attack callbacks into
//! `kirby_assist_core::shared::observations::projectiles::Sources` for later read-only
//! projectile validation.
//! Plain English: This module remembers which projectiles have attacked without
//! keeping pointers into the game.
use crate::game_reader as game;
use kirby_assist_core::shared::observations::projectiles::ProjectileKey;
use kirby_assist_core::shared::observations::projectiles::Sources;
use kirby_assist_core::shared::observations::projectiles::SOURCE_CAPACITY;
use std::sync::atomic::{AtomicBool, Ordering};

/// Projectile identities observed since the last clear.
static SOURCES: Sources = Sources::new();
/// Gate indicating whether attack callbacks should record projectile sources.
static ASSIST_TRACKING_ALLOWED: AtomicBool = AtomicBool::new(false);
static TRACKING: AtomicBool = AtomicBool::new(false);

/// Publishes whether the attack callback should record projectile IDs.
pub(super) fn tracking(enabled: bool) {
    TRACKING.store(enabled, Ordering::Relaxed);
}

/// Returns copied IDs with software ATTACK observation generations. This is
/// not an allocation token: unobserved reuse and ownership transfer remain unknown.
pub(super) fn projectiles() -> [Option<ProjectileKey>; SOURCE_CAPACITY] {
    let mut sources = SOURCES.snapshot();
    if TRACKING.load(Ordering::Relaxed) && ASSIST_TRACKING_ALLOWED.load(Ordering::Acquire) {
        // Called only during the synchronous acquisition lease.
        unsafe { game::queries::include_active_items(&mut sources); }
    }
    sources
}

/// Removes the matching projectile identity from the bounded tracker.
pub(super) fn forget(id: u32) {
    SOURCES.forget(id);
}

#[skyline::hook(replace = game::attack_command)]
/// Chains the native attack command, then records eligible active weapon/item IDs.
unsafe fn remember_attack(lua_state: u64) {
    original!()(lua_state);
    let record = game::queries::recording_enabled()
        && super::observations::recording_active() == Some(true);
    let track = TRACKING.load(Ordering::Relaxed) && ASSIST_TRACKING_ALLOWED.load(Ordering::Acquire)
        && super::feature_activity_allowed();
    if !record && !track {
        return;
    }
    let object = game::lua_object(lua_state);
    if record {
        game::remember_battle_object(object);
    }
    if !track {
        return;
    }
    if !game::object_pointer_aligned(object) {
        return;
    }
    let id = game::battle_object_id(object);
    if game::is_active(id) && game::module_accessor(id) == object {
        SOURCES.remember(id);
    }
}

/// Installs the hook that observes native attack-command callbacks.
pub(super) unsafe fn install(assist: bool) {
    ASSIST_TRACKING_ALLOWED.store(assist, Ordering::Release);
    skyline::install_hook!(remember_attack);
}

/// Disables tracking and clears all retained projectile identities.
pub(super) fn clear() {
    tracking(false);
    SOURCES.clear();
}
