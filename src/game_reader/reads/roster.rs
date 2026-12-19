//! Eight entries plus independently validated Ice Climber partners. No scans
//! of battle-object memory, native writes, allocations or retained pointers.
//! Technical: Builds a bounded roster from validated fighter-manager entries
//! and checks that local fighters match callback-discovered controller routes.
//! Plain English: This module identifies the fighters in the match and confirms
//! which one belongs to a human-controlled player.
use super::{active_fighter_manager, fighter_manager_instance, game, game_entry_id};
// Roster discovery precedes installation of the mapper's sample lease.
#[cfg(not(test))]
use crate::game_reader::{roster_fighter_kind, roster_work_int};
#[cfg(test)]
use game::{fighter_kind as roster_fighter_kind, work_int as roster_work_int};
use kirby_assist_core::shared::observations::battle_objects::BITSHIFT_CATEGORY;
use kirby_assist_core::shared::observations::battle_objects::append_fighter;
use kirby_assist_core::shared::observations::battle_objects::FightersInGame;
use kirby_assist_core::shared::observations::battle_objects::FIGHTER_CAPACITY;

/// Copies the active fighter IDs from the manager and adds valid
/// Ice Climbers partners to the fixed-capacity roster. Reject incomplete
/// manager observations: surviving IDs cannot establish the match's size.
#[cfg(test)]
pub(crate) unsafe fn fighter_ids() -> Option<FightersInGame> {
    let (ids, missing) = roster_with_missing_entries()?;
    (missing == 0).then_some(ids)
}

pub(crate) unsafe fn roster_with_missing_entries() -> Option<(FightersInGame, u64)> {
    let manager = active_fighter_manager()?;
    let count = game::entry_count(manager);
    if !(0..=8).contains(&count) {
        return None;
    }
    let mut ids = [None; FIGHTER_CAPACITY];
    let mut observed_entries = 0u8;
    for ordinal in 0..count {
        let entry_id = game::entry_id(manager, ordinal);
        if !(0..8).contains(&entry_id) || observed_entries & (1 << entry_id) != 0 {
            continue;
        }
        let entry = game::fighter_entry(manager, entry_id) as *mut game::Object;
        if !game::object_pointer_aligned(entry) {
            continue;
        }
        let Ok(id) = u32::try_from(game::current_fighter_id(entry)) else {
            continue;
        };
        // BATTLE_OBJECT_ID_INVALID is returned by entries with no current fighter.
        // A null entry remains an unresolved read, never a sentinel observation.
        if matches!(id, u32::MAX | 0x50000000) || (id >> BITSHIFT_CATEGORY
            == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
            && !game::is_active(id))
        {
            observed_entries |= 1 << entry_id;
            continue;
        }
        if id >> BITSHIFT_CATEGORY != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER {
            continue;
        }
        let object = game::module_accessor(id);
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id
            || game_entry_id(id) != entry_id || ids.contains(&Some(id))
        {
            continue;
        }
        observed_entries |= 1 << entry_id;
        append_fighter(&mut ids, id);
        append_partner(&mut ids, id, object, entry_id);
    }
    if active_fighter_manager() != Some(manager) || game::entry_count(manager) != count {
        return None;
    }
    Some((ids, count as u64 - u64::from(observed_entries.count_ones())))
}

#[cfg(all(not(test), feature = "diagnostic"))]
pub(crate) unsafe fn roster_diagnostics() -> Option<[(i32, u64, u8); 8]> {
    let manager = active_fighter_manager()?;
    let count = game::entry_count(manager);
    if !(0..=8).contains(&count) { return None; }
    let mut rows = [(-1, 0, 0); 8];
    let mut seen = 0u8;
    for ordinal in 0..count {
        let entry_id = game::entry_id(manager, ordinal);
        let row = &mut rows[ordinal as usize];
        row.0 = entry_id;
        row.2 = 1;
        if !(0..8).contains(&entry_id) { continue; }
        row.2 = 2;
        if seen & (1 << entry_id) != 0 { continue; }
        seen |= 1 << entry_id;
        let entry = game::fighter_entry(manager, entry_id) as *mut game::Object;
        row.2 = 3;
        if !game::object_pointer_aligned(entry) { continue; }
        row.1 = game::current_fighter_id(entry);
        row.2 = 4;
        let Ok(id) = u32::try_from(row.1) else { continue; };
        row.2 = 5;
        if matches!(id, u32::MAX | 0x50000000) || (id >> BITSHIFT_CATEGORY == 0 && !game::is_active(id)) {
            row.2 = 6;
            continue;
        }
        if id >> BITSHIFT_CATEGORY != 0 { continue; }
        let object = game::module_accessor(id);
        row.2 = 7;
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id
            || game_entry_id(id) != entry_id { continue; }
        row.2 = 8;
    }
    (active_fighter_manager() == Some(manager) && game::entry_count(manager) == count).then_some(rows)
}

/// appends fighters and their Ice Climber partners to the list of fighters in the game.
/// Validates the partner's category, active object identity, entry,
/// and complementary Popo/Nana kind before appending it.
/// to the same pair.
/// # Safety
/// The supplied object pointer must remain valid for the native reads in this call.
unsafe fn append_partner(
    ids: &mut FightersInGame,
    id: u32,
    object: *mut game::Object,
    entry_id: i32,
) {
    let kind = roster_fighter_kind(id);
    if !matches!(
        kind,
        kirby_assist_core::fighters::fighter_kinds::ICE_CLIMBERS_POPO
            | kirby_assist_core::fighters::fighter_kinds::ICE_CLIMBERS_NANA
    ) {
        return;
    }
    let partner = roster_work_int(
            object,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_POPO_INSTANCE_WORK_ID_INT_PARTNER_OBJECT_ID,
        ) as u32;
    if partner == id
        || partner >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(partner)
    {
        return;
    }
    let other = game::module_accessor(partner);
    if !game::object_pointer_aligned(other)
        || game::battle_object_id(other) != partner
        || game_entry_id(partner) != entry_id
        || roster_fighter_kind(partner)
            != if kind == kirby_assist_core::fighters::fighter_kinds::ICE_CLIMBERS_POPO {
                kirby_assist_core::fighters::fighter_kinds::ICE_CLIMBERS_NANA
            } else {
                kirby_assist_core::fighters::fighter_kinds::ICE_CLIMBERS_POPO
            }
    {
        return;
    }
    append_fighter(ids, partner);
}

/// Validate local fighter identity and its callback-discovered controller route.
/// Rejects invalid objects, non-current Ice Climbers actors, and CPU entries.
/// # Safety
/// The object pointer must be valid for the native reads in this call.
pub(crate) unsafe fn human_fighter(object: *mut game::Object) -> bool {
    if !game::object_pointer_aligned(object) {
        return false;
    }
    let Some(manager) = fighter_manager_instance() else {
        return false;
    };
    let id = game::battle_object_id(object);
    if id >> BITSHIFT_CATEGORY != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
    {
        return false;
    }
    let entry_id = game_entry_id(id);
    if !(0..8).contains(&entry_id) {
        return false;
    }
    let entry = game::fighter_entry(manager, entry_id) as *mut game::Object;
    // An Ice Climber partner shares the leader's human entry and can share a
    // mapper index. Only the entry's current actor may drive local assistance.
    if !game::object_pointer_aligned(entry) || game::current_fighter_id(entry) != u64::from(id) {
        return false;
    }
    let information = game::fighter_information(manager, entry_id);
    game::object_pointer_aligned(information) && !game::is_cpu(information)
}

/// Confirms a fighter ID and controller index against the active native
/// object and human-entry checks.
/// # Safety
/// Native game state referenced by the ID must remain valid during this call.
pub(crate) unsafe fn valid_local_route(id: u32, index: i32) -> bool {
    if !(0..8).contains(&index)
        || id >> BITSHIFT_CATEGORY != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
    {
        return false;
    }
    let object = game::module_accessor(id);
    game::object_pointer_aligned(object)
        && game::battle_object_id(object) == id
        && game::controller_index(object.cast()) == Some(index)
        && human_fighter(object)
}
