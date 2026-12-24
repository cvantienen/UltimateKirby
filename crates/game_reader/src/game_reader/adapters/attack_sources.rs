//! Skyline hook layer over the portable projectile source tracker.
//! Records copied weapon/item IDs from native attack callbacks into
//! `game_reader_api::objects::Sources` for later read-only
//! projectile validation.
use crate::game_reader as game;
use game_reader_api::objects::{ProjectileKey, Sources};
use std::sync::atomic::{AtomicBool, Ordering};

/// Projectile identities observed since the last clear.
static SOURCES: Sources = Sources::new();
/// Gate indicating whether attack callbacks should record projectile sources.
static TRACKING: AtomicBool = AtomicBool::new(false);

/// Publishes whether the attack callback should record projectile IDs.
pub(super) fn tracking(enabled: bool) {
    TRACKING.store(enabled, Ordering::Relaxed);
}

/// Returns copied IDs with software ATTACK observation generations. This is
/// not an allocation token: unobserved reuse and ownership transfer remain unknown.
pub(super) fn projectiles(sources: &mut Vec<ProjectileKey>) {
    if TRACKING.load(Ordering::Relaxed) {
        for key in SOURCES.iter() {
            if unsafe { game::is_active(key.id) } {
                sources.push(key);
            } else {
                SOURCES.forget(key.id);
            }
        }
        unsafe { game::queries::include_active_sources(sources); }
    }
}

#[skyline::hook(replace = game::attack_command)]
/// Chains the native attack command, then records eligible active weapon/item IDs.
unsafe fn remember_attack(lua_state: u64) {
    original!()(lua_state);
    let record = game::queries::recording_enabled()
        && super::observations::recording_active() == Some(true);
    let track = TRACKING.load(Ordering::Relaxed)
        && super::subscriber_active();
    if !record && !track {
        return;
    }
    let object = game::lua_object(lua_state);
    if record {
        game::remember_attack(object, lua_state);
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
pub(super) unsafe fn install() {
    skyline::install_hook!(remember_attack);
}

/// Disables tracking and clears all retained projectile identities.
pub(super) fn clear() {
    tracking(false);
    SOURCES.clear();
}
