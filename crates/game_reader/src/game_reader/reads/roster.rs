//! Eight entries plus independently validated Ice Climber partners. No scans
//! of battle-object memory, native writes, allocations or retained pointers.
//! Builds a bounded roster from validated fighter-manager entries
//! and checks that local fighters match callback-discovered controller routes.
use super::{active_fighter_manager, fighter_manager_instance, game, game_entry_id};
// Roster discovery precedes installation of the mapper's sample lease.
#[cfg(not(test))]
use crate::game_reader::{roster_fighter_kind, roster_work_int};
#[cfg(test)]
use game::{fighter_kind as roster_fighter_kind, work_int as roster_work_int};
use kirby_assist_core::shared::observations::battle_objects::{
    append_fighter, FightersInGame, ManagerRoster, BITSHIFT_CATEGORY, OBJECT_CATEGORY_FIGHTER,
};

/// Copies the active fighter IDs from the manager and adds valid
/// Ice Climbers partners to the fixed-capacity roster. Reject incomplete
/// manager observations: surviving IDs cannot establish the match's size.
#[cfg(test)]
pub(crate) unsafe fn fighter_ids() -> Option<FightersInGame> {
    let roster = read_roster()?;
    (roster.missing == 0).then_some(roster.ids)
}

pub(crate) unsafe fn read_roster() -> Option<ManagerRoster> {
    let manager = active_fighter_manager()?;
    let count = game::entry_count(manager);
    if !(1..=8).contains(&count) { return None; }
    let mut roster = ManagerRoster::default();
    let mut seen = 0u8;
    for ordinal in 0..count {
        let row = &mut roster.entries[ordinal as usize];
        let entry_id = game::entry_id(manager, ordinal);
        row.entry = entry_id;
        row.reason = 1;
        if !(0..8).contains(&entry_id) { continue; }
        row.reason = 2;
        if seen & (1 << entry_id) != 0 { continue; }
        seen |= 1 << entry_id;
        let entry = game::fighter_entry(manager, entry_id) as *mut game::Object;
        row.reason = 3;
        if !game::object_pointer_aligned(entry) { continue; }
        row.body = game::current_fighter_id(entry);
        row.reason = 4;
        let Ok(id) = u32::try_from(row.body) else { continue };
        row.reason = 5;
        let fighter = id >> BITSHIFT_CATEGORY == OBJECT_CATEGORY_FIGHTER;
        if matches!(id, u32::MAX | 0x50000000) || (fighter && !game::is_active(id)) {
            row.reason = 6;
            continue;
        }
        if !fighter { continue; }
        let object = game::module_accessor(id);
        row.reason = 7;
        if !game::object_pointer_aligned(object) || game::battle_object_id(object) != id
            || game_entry_id(id) != entry_id || roster.ids.contains(&Some(id)) { continue; }
        row.reason = 8;
        append_fighter(&mut roster.ids, id);
        append_partner(&mut roster.ids, id, object, entry_id);
    }
    if active_fighter_manager() != Some(manager) || game::entry_count(manager) != count {
        return None;
    }
    // Only inactive allocations and validated current actors resolve an entry.
    roster.missing = roster.entries[..count as usize].iter()
        .filter(|row| !matches!(row.reason, 6 | 8)).count() as u64;
    Some(roster)
}

/// Append only a live, complementary Ice Climber sharing the same entry.
/// # Safety
/// The supplied object pointer must remain valid for the native reads in this call.
unsafe fn append_partner(ids: &mut FightersInGame, id: u32, object: *mut game::Object, entry_id: i32) {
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
        || partner >> 28 != OBJECT_CATEGORY_FIGHTER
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
    if id >> BITSHIFT_CATEGORY != OBJECT_CATEGORY_FIGHTER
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
    local_accessor(id, index).is_some()
}

/// The returned accessor is valid only for this synchronous capture.
pub(crate) unsafe fn local_accessor(id: u32, index: i32) -> Option<*mut game::Object> {
    if !(0..8).contains(&index) || id >> BITSHIFT_CATEGORY != OBJECT_CATEGORY_FIGHTER
        || !game::is_active(id)
    {
        return None;
    }
    let object = game::module_accessor(id);
    (game::object_pointer_aligned(object)
        && game::battle_object_id(object) == id
        && game::controller_index(object.cast()) == Some(index)
        && human_fighter(object))
        .then_some(object)
}
