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
    let manager = game::manager_pointer(slot);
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
pub(crate) unsafe fn battle_menu_ready_go() -> Option<bool> {
    let manager = active_fighter_manager()?;
    Some(game::is_ready_go(manager))
}

pub(crate) unsafe fn recording_result() -> Option<bool> {
    let manager = fighter_manager_instance()?;
    Some(game::is_result(manager))
}

pub(crate) unsafe fn recording_match_result() -> Option<game::recording::MatchResult> {
    let manager = fighter_manager_instance()?;
    if !game::is_result(manager) { return None; }
    let count = game::top_rank_count(manager);
    if !(1..=8).contains(&count) { return None; }
    let mut winners = 0u8;
    for ordinal in 0..count {
        let entry = game::top_rank_player(manager, ordinal);
        if entry >= 8 || winners & (1 << entry) != 0 { return None; }
        winners |= 1 << entry;
    }
    if fighter_manager_instance() != Some(manager) || !game::is_result(manager)
        || game::top_rank_count(manager) != count { return None; }
    Some(game::recording::MatchResult { winners })
}

pub(crate) unsafe fn recording_active() -> Option<bool> {
    let manager = fighter_manager_instance()?;
    if game::is_result(manager) {
        return Some(false);
    }
    let ready_go = game::is_ready_go(manager);
    if !ready_go {
        return Some(false);
    }
    if !(1..=8).contains(&game::entry_count(manager)) {
        return None;
    }
    Some(true)
}

/// Native entry count can include reserved entries without active fighters.
pub(crate) unsafe fn recording_total_fighter_count() -> Option<i32> {
    let manager = active_fighter_manager()?;
    let count = game::total_fighter_num(manager);
    ((0..=16).contains(&count) && fighter_manager_instance() == Some(manager)
        && game::is_ready_go(manager) && !game::is_result(manager))
        .then_some(count)
}

pub(crate) unsafe fn recording_entry_count() -> Option<i32> {
    let manager = active_fighter_manager()?;
    let count = game::entry_count(manager);
    ((1..=8).contains(&count) && fighter_manager_instance() == Some(manager)
        && game::is_ready_go(manager) && !game::is_result(manager))
        .then_some(count)
}

/// One manager lookup and identity check for all per-entry resources.
/// Invalid HP outside stamina mode must not hide stocks or control type.
#[derive(Clone, Copy, Default)]
pub(crate) struct FighterResources {
    #[cfg(not(test))]
    pub info: Option<game::sampling::FighterInfo>,
    pub stocks: Option<u64>,
    pub hp: Option<(f32, f32)>,
    pub cpu: Option<bool>,
}

pub(crate) unsafe fn fighter_resources(id: u32) -> FighterResources {
    read_fighter_information(id, |information| {
        let current = game::hit_point(information);
        let maximum = game::hit_point_max(information, false);
        let stocks = game::stock_count(information);
        FighterResources {
            #[cfg(not(test))]
            info: Some(game::sampling::FighterInfo {
                color: game::fighter_color(information),
                gravity: game::fighter_gravity(information),
                last_death_suicide: game::last_death_suicide(information),
                on_rebirth: game::on_rebirth(information),
                reflector: game::equipped_reflector(information),
                backshield: game::equipped_backshield(information),
            }),
            stocks: (stocks != u64::MAX && stocks != u64::from(u32::MAX)).then_some(stocks),
            cpu: Some(game::is_cpu(information)),
            hp: (current.is_finite() && maximum.is_finite() && current >= 0. && maximum > 0.)
                .then_some((current, maximum)),
        }
    }).unwrap_or_default()
}

unsafe fn read_fighter_information<T>(id: u32, read: impl FnOnce(*mut game::Object) -> T) -> Option<T> {
    let manager = active_fighter_manager()?;
    if !game::is_ready_go(manager) || !game::is_active(id) {
        return None;
    }
    let entry = game::game_entry_id(id);
    if !(0..8).contains(&entry) {
        return None;
    }
    let information = game::fighter_information(manager, entry);
    if !game::object_pointer_aligned(information) {
        return None;
    }
    let value = read(information);
    if fighter_manager_instance() != Some(manager) || !game::is_ready_go(manager)
        || game::is_result(manager) || !game::is_active(id)
        || game::game_entry_id(id) != entry
        || game::fighter_information(manager, entry) != information
    {
        return None;
    }
    Some(value)
}

/// Final Smash state can change between callbacks. Read the actor only during a Final.
#[cfg(not(test))]
pub(crate) unsafe fn final_state() -> Option<(bool, Option<u64>, bool)> {
    let manager = active_fighter_manager()?;
    let active = game::final_active(manager);
    let actor = active.then(|| game::final_actor_entry(manager)).filter(|entry| *entry < 8);
    let enabled = game::discretion_final_enabled(manager);
    (active_fighter_manager() == Some(manager) && game::final_active(manager) == active)
        .then_some((active, actor, enabled))
}

pub(super) use game::game_entry_id;
