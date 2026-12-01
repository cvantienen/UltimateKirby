//! Local teardown only: no game writes, scene hooks, HID changes or I/O.
//! Technical: Owns local runtime gating, participant suspension, and state reset
//! without modifying native game state.
//! Plain English: This module safely starts or pauses Kirby Assist for the local player.
use super::*;

static OBSERVED_TRAINING: AtomicBool = AtomicBool::new(false);
static CLEAR_PENDING: AtomicBool = AtomicBool::new(false);

/// Refreshes Training authorization under the master gate, independently of local-player routing.
pub(super) fn observe_training_tools(training: bool) {
    let training = training && RUNTIME_ENABLED.load(Ordering::Acquire);
    if OBSERVED_TRAINING.swap(training, Ordering::AcqRel) != training {
        CLEAR_PENDING.store(true, Ordering::Release);
    }
    if CLEAR_PENDING.load(Ordering::Acquire) {
        if let Ok(mut state) = STATE.try_lock() {
            if CLEAR_PENDING.swap(false, Ordering::AcqRel) {
                state.clear_diagnostics();
            }
        }
    }
    crate::logging::observe(training && !CLEAR_PENDING.load(Ordering::Acquire));
    if !training {
        crate::diagnostics::lan::revoke();
        crate::diagnostics::telemetry::revoke();
    }
}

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
    let mut state = STATE.lock().ok()?;
    if state.mapping_index != Some(index) {
        state.cancel();
        state.associated_object = None;
        state.mapping_index = Some(index);
    }
    state.human_routes[index as usize]
        .filter(|(id, seen)| {
            Some(*id) == state.associated_object && seen.elapsed() < SESSION_OBSERVATION_GAP
        })
        .map(|(id, _)| id)
}
/// Validate callback-discovered ownership after the wrapper has selected a
/// connected physical controller. Missing ownership must leave discovery open.
/// # Safety
/// Native objects referenced by a cached route must be valid for read-only validation.
pub(super) unsafe fn admit_selected_route(index: i32) -> bool {
    let diagnostic_session = crate::logging::session();
    if !mapper_candidate(index).is_some_and(|id| observations::valid_local_route(id, index)) {
        suspend_selected_route(index);
        return false;
    }
    if !LOCAL_PARTICIPANT.swap(true, Ordering::AcqRel) {
        crate::logging::write_for_session(
            diagnostic_session,
            "runtime route acquired: selected controller validated; assistance admitted",
        );
    }
    true
}

/// Reset runtime policy while retaining session identity, observation sequence,
/// and the settings menu's presentation/selection state.
pub(super) fn reset_state(state: &mut State, retain_battle_presentation: bool) {
    let mut session = state.session;
    session.update(false);
    let sequence = state.observation_sequence.wrapping_add(1);
    let settings_menu = state.settings_menu.take();
    let menu_fighter_kind = retain_battle_presentation
        .then_some(state.menu_fighter_kind)
        .flatten();
    let menu_battle_active = retain_battle_presentation && state.menu_battle_active;
    // Reset every policy, latch, handoff, pending input and discovered route.
    // Preserve monotonic fences so an in-flight old observation cannot publish
    // into a later enabled session with a coincidentally reused object ID.
    *state = State::new();
    state.session = session;
    state.observation_sequence = sequence;
    state.settings_menu = settings_menu;
    state.menu_fighter_kind = menu_fighter_kind;
    state.menu_battle_active = menu_battle_active;
    if !retain_battle_presentation {
        if let Some(menu) = state.settings_menu.as_mut() {
            menu.end_match();
        }
    }
}

/// Validates the packet again after native mapping, before any output mutation.
pub(super) fn mapper_output_current(
    state: &State,
    index: i32,
    ticket: SessionTicket,
    publication: Option<(u64, i64, u32)>,
) -> bool {
    publication.is_some_and(|(sequence, tick, object)| {
        feature_activity_allowed()
            && state.session.accepts(ticket)
            && state.mapping_index == Some(index)
            && state.observation_sequence == sequence
            && state.raw_tick == tick
            && state.associated_object == Some(object)
            && state.observed_object == Some(object)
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
    let diagnostic_session = crate::logging::session();
    let was_active = LOCAL_PARTICIPANT.swap(false, Ordering::AcqRel);
    if was_active {
        crate::logging::write_for_session(
            diagnostic_session,
            if selected_index.is_some() {
                "runtime route revoked: stale or unavailable fighter ownership; waiting for fresh discovery"
            } else {
                "runtime participation suspended: pending assistance revoked"
            },
        );
    }
    if let Ok(mut state) = STATE.lock() {
        if was_active || state.associated_object.is_some() || state.menu_battle_active {
            attack_sources::clear();
            reset_state(&mut state, retain_battle_presentation);
            TRAINING_PASSTHROUGH.store(false, Ordering::Relaxed);
            TRAINING_MODAL_HANDOFF.store(false, Ordering::Relaxed);
            {
                crate::performance::set_enabled(false);
                crate::performance::clear();
                crate::calibration::clear();
                crate::logging::clear_snapshot();
            }
        }
        state.mapping_index = selected_index;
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
    let diagnostic_session = crate::logging::session();
    let was_enabled = RUNTIME_ENABLED.swap(false, Ordering::AcqRel);
    observe_training_tools(false);
    crate::diagnostics::continuous::revoke();
    LOCAL_PARTICIPANT.store(false, Ordering::Release);
    attack_sources::clear();
    if let Ok(mut state) = STATE.lock() {
        reset_state(&mut state, false);
    } else {
        crate::logging::write_for_session(
            diagnostic_session,
            "runtime toggle failed: state lock poisoned; assistance remains disabled",
        );
        settings_menu::clear_master_presentation();
        settings_menu::show_master_status(false);
        return true;
    }
    TRAINING_PASSTHROUGH.store(false, Ordering::Relaxed);
    TRAINING_MODAL_HANDOFF.store(false, Ordering::Relaxed);
    {
        crate::performance::set_enabled(false);
        crate::performance::clear();
        crate::calibration::clear();
        crate::logging::clear_snapshot();
    }
    RUNTIME_ENABLED.store(enabled, Ordering::Release);
    if was_enabled != enabled {
        crate::logging::write_for_session(
            diagnostic_session,
            if enabled {
                "runtime enabled: waiting for validated local participation"
            } else {
                "runtime disabled: routes and pending inputs cleared"
            },
        );
    }
    settings_menu::clear_master_presentation();
    settings_menu::show_master_status(enabled);
    true
}
