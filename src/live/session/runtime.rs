//! Local teardown only: no game writes, scene hooks, HID changes or I/O.
//! Technical: Owns local runtime gating, participant suspension, and state reset
//! without modifying native game state.
//! Plain English: This module safely starts or pauses Kirby Assist for the local player.
use super::*;

/// Check if feature activity is allowed based on the runtime and local participant status.
/// Requires both the master runtime flag and local participant flag to be set.
pub(crate) fn feature_activity_allowed() -> bool {
    RUNTIME_ENABLED.load(Ordering::Acquire) && LOCAL_PARTICIPANT.load(Ordering::Acquire)
}

/// Bind the selected mapper without creating a menu or starting an assistance
/// policy. A later native fighter callback supplies ownership; the next mapper
/// poll revalidates its copied ID before allowing any feature work.
/// Selects a fresh callback-discovered route only when its mapper
/// index and associated fighter still match.
pub(super) fn mapper_candidate(index: i32) -> Option<u32> {
    if !RUNTIME_ENABLED.load(Ordering::Acquire) || !(0..8).contains(&index) {
        return None;
    }
    let mut state = STATE.try_lock().ok()?;
    if state.session_route.mapping_index != Some(index) {
        state.cancel();
        state.session_route.associated_object = None;
        state.session_route.mapping_index = Some(index);
    }
    state.session_route.human_routes[index as usize]
        .filter(|(id, seen)| {
            Some(*id) == state.session_route.associated_object
                && seen.elapsed() < SESSION_OBSERVATION_GAP
        })
        .map(|(id, _)| id)
}
/// Validate callback-discovered ownership after the wrapper has selected a
/// connected physical controller. Missing ownership must leave discovery open.
/// # Safety
/// Native objects referenced by a cached route must be valid for read-only validation.
pub(super) unsafe fn admit_selected_route(index: i32) -> bool {
    let candidate = mapper_candidate(index);
    if observations::battle_menu_ready_go() != Some(true)
        || !candidate.is_some_and(|id| observations::valid_local_route(id, index))
    {
        suspend_selected_route(index);
        return false;
    }
    LOCAL_PARTICIPANT.store(true, Ordering::Release);
    true
}

/// Reset runtime policy while retaining session identity, observation sequence,
/// and the settings menu's presentation/selection state.
pub(super) fn reset_state(state: &mut State, retain_battle_presentation: bool) {
    let mut session = state.session_route.session;
    session.update(false);
    let sequence = state.session_route.observation_sequence.wrapping_add(1);
    let settings_menu = state.presentation.settings_menu.take();
    let menu_fighter_kind = retain_battle_presentation
        .then_some(state.presentation.menu_fighter_kind)
        .flatten();
    let menu_battle_active = retain_battle_presentation && state.presentation.menu_battle_active;
    // Reset every policy, latch, handoff, pending input and discovered route.
    // Preserve monotonic fences so an in-flight old observation cannot publish
    // into a later enabled session with a coincidentally reused object ID.
    *state = State::new();
    state.session_route.session = session;
    state.session_route.observation_sequence = sequence;
    state.presentation.settings_menu = settings_menu;
    state.presentation.menu_fighter_kind = menu_fighter_kind;
    state.presentation.menu_battle_active = menu_battle_active;
    if !retain_battle_presentation {
        if let Some(menu) = state.presentation.settings_menu.as_mut() {
            menu.end_match();
        }
    }
}

/// Retain the queued receipt on contention. The next mapper poll retries before
/// advancing any input or policy state. The lock is held only by that callback.
pub(super) fn drain_delivery<'a, T>(
    pending: &'a std::sync::Mutex<Option<T>>,
    state: &std::sync::Mutex<State>,
    apply: impl FnOnce(&mut State, T),
) -> Option<std::sync::MutexGuard<'a, Option<T>>> {
    let mut slot = pending.try_lock().ok()?;
    if slot.is_some() {
        let mut state = state.try_lock().ok()?;
        apply(&mut state, slot.take()?);
    }
    // Reserve the empty slot before any physical report is overlaid.
    Some(slot)
}

/// Accept feedback only for the session and observation that submitted the report.
pub(super) fn mapper_output_current(
    state: &State,
    index: i32,
    ticket: SessionTicket,
    publication: Option<(u64, i64, u32)>,
) -> bool {
    publication.is_some_and(|(sequence, tick, object)| {
        feature_activity_allowed()
            && state.session_route.session.accepts(ticket)
            && state.session_route.mapping_index == Some(index)
            && state.session_route.observation_sequence == sequence
            && state.delivery.raw_tick == tick
            && state.session_route.associated_object == Some(object)
            && state.session_route.observed_object == Some(object)
    })
}
/// Suspend local participation in the runtime, clearing any active state and resetting relevant flags.
/// Atomically revokes local participation, clears projectile tracking,
/// and resets state only when local runtime state was active.
pub(super) fn suspend_participation() {
    suspend_route(None, false);
}

/// Revoke assistance while retaining only a connected, physically selected
/// mapper slot for the next human fighter callback to discover.
/// This slot alone never authorizes participation or reuses a fighter route.
pub(super) fn suspend_selected_route(index: i32) {
    suspend_route((0..8).contains(&index).then_some(index), true);
}

fn suspend_route(selected_index: Option<i32>, retain_battle_presentation: bool) {
    let was_active = LOCAL_PARTICIPANT.swap(false, Ordering::AcqRel);
    if let Ok(mut state) = STATE.try_lock() {
        if was_active
            || state.session_route.associated_object.is_some()
            || state.presentation.menu_battle_active
        {
            attack_sources::clear();
            reset_state(&mut state, retain_battle_presentation);
            TRAINING_PASSTHROUGH.store(false, Ordering::Relaxed);
            TRAINING_MODAL_HANDOFF.store(false, Ordering::Relaxed);
        }
        state.session_route.mapping_index = selected_index;
    }
}
/// Enable or disable the runtime, resetting state and clearing relevant flags as necessary.
/// Refuses activation during a match, disables activity during teardown,
/// clears shared state, then publishes the requested gate value.
pub(super) fn set_runtime_enabled(enabled: bool) -> bool {
    if enabled && MASTER_IN_MATCH.load(Ordering::Acquire) {
        return true;
    }
    // Finish native input transactions before teardown; never reset midway
    // through a mapper overlay or allow an old callback to republish state.
    let Some(_mapping) = controller::CallbackGuard::acquire(&MAPPING_CALLBACK) else {
        return false;
    };
    let Some(_command) = controller::CallbackGuard::acquire(&COMMAND_CALLBACK) else {
        return false;
    };
    RUNTIME_ENABLED.store(false, Ordering::Release);

    LOCAL_PARTICIPANT.store(false, Ordering::Release);
    attack_sources::clear();
    if let Ok(mut state) = STATE.lock() {
        reset_state(&mut state, false);
    } else {
        settings_menu::clear_master_presentation();
        settings_menu::show_master_status(false);
        return true;
    }
    TRAINING_PASSTHROUGH.store(false, Ordering::Relaxed);
    TRAINING_MODAL_HANDOFF.store(false, Ordering::Relaxed);
    RUNTIME_ENABLED.store(enabled, Ordering::Release);

    settings_menu::clear_master_presentation();
    settings_menu::show_master_status(enabled);
    true
}
