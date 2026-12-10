//! Native manager identity and battle-phase queries.
use super::*;

// Read the roster from the manager instead of waiting for opponents to query
// command flags. IDs are resolved each call; no native pointer is retained.
// `Option<FightersInGame>` has two levels: None means no usable roster;
// Some(array) can still contain empty slots. Callers use flatten() to visit
// only present fighter IDs. IDs must be resolved to fresh accessors each time.
/// Resolves the cached fighter-manager slot into a current native instance.
/// # Safety
/// The cached slot must originate from the validated manager resolver and remain
/// live. Call only on the game's synchronous hook thread while manager teardown
/// is excluded; null/alignment checks do not establish allocation lifetime.
pub(super) unsafe fn fighter_manager_instance() -> Option<*mut game::Object> {
    let slot = MANAGER_SLOT.load(Ordering::Relaxed);
    let slot = slot as *const *mut game::Object;
    if slot.is_null() || !slot.is_aligned() {
        return None;
    }
    let manager = slot.read();
    game::object_pointer_aligned(manager).then_some(manager)
}

/// Returns a validated active fighter manager outside the results state.
/// # Safety
/// Native manager bindings must match the pinned game ABI.
pub(super) unsafe fn active_fighter_manager() -> Option<*mut game::Object> {
    let manager = fighter_manager_instance()?;
    // A bounded roster and non-result scene are the mode-independent checks.
    if game::is_result(manager) || !(1..=8).contains(&game::entry_count(manager)) {
        return None;
    }
    Some(manager)
}

/// Menu lifetime only. A retained roster is insufficient on character select:
/// require GO, or let the caller prove a fresh, local ENTRY callback for intro.
/// None rejects missing/result/invalid managers without querying fighter data.
/// # Safety
/// Only call in a synchronous game hook with a live manager; workers must use
/// copied hook-published scene state rather than dereference this singleton.
pub(in super::super) unsafe fn battle_menu_ready_go() -> Option<bool> {
    let manager = active_fighter_manager()?;
    Some(game::is_ready_go(manager))
}

extern "C" {
    #[link_name = "\u{1}_ZN3app7fighter20get_fighter_entry_idEj"]
    /// Resolves a battle-object ID to its owning native entry ID.
    pub(super) fn game_entry_id(object_id: u32) -> i32;
}

