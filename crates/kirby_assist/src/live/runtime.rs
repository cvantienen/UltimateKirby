//! Local teardown only: no game writes, scene hooks, HID changes or I/O.
//! Owns local runtime gating, participant suspension, and state reset
//! without modifying native game state.
use super::*;

// A contended mapper must revoke permission immediately and finish cleanup
// before accepting another route. A disconnect takes precedence over a respawn.
const MISSED_SAMPLE: u8 = 1;
const LOST_FIGHTER: u8 = 2;
const DISCONNECTED: u8 = 3;
static PENDING_RESET: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Check if feature activity is allowed based on the runtime and local participant status.
/// Requires both the master runtime flag and local participant flag to be set.
pub(crate) fn feature_activity_allowed() -> bool {
    RUNTIME_ENABLED.load(Ordering::Acquire) && LOCAL_PARTICIPANT.load(Ordering::Acquire)
}

/// Revalidate the route published by this mapper sample before allowing assistance.
pub(super) fn mapper_candidate(index: i32) -> Option<u32> {
    if !RUNTIME_ENABLED.load(Ordering::Acquire) || !(0..8).contains(&index) {
        return None;
    }
    let mut state = STATE.try_lock().ok()?;
    if PENDING_RESET.load(Ordering::Acquire) != 0 {
        finish_suspension(&mut state, Some(index), false);
        return None;
    }
    if state.session_route.mapping_index != Some(index) {
        state.cancel();
        state.session_route.associated_object = None;
        state.session_route.mapping_index = Some(index);
    }
    state.session_route.current_human(index, Instant::now(), SESSION_OBSERVATION_GAP)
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
    state.session_route.session.update(false);
    // Fence in-flight work even if the next session reuses the same object ID.
    let sequence = state.session_route.observation_sequence.wrapping_add(1);
    state.reset_reusing_reactions();
    state.session_route.observation_sequence = sequence;
    if !retain_battle_presentation {
        state.presentation.menu_fighter_kind = None;
        state.presentation.menu_battle_active = false;
    }
    if let Some(menu) = state.presentation.settings_menu.as_mut() {
        if retain_battle_presentation {
            menu.invalidate();
        } else {
            menu.end_match();
        }
    }
}

/// Accept feedback only for the session and observation that submitted the report.
pub(super) fn mapper_output_current(
    state: &State,
    index: i32,
    ticket: SessionTicket,
    publication: Option<MapperPublication>,
) -> bool {
    publication.is_some_and(|published| published.is_current(state, index, ticket))
        && mapper_feedback_allowed(state, index)
}

/// A deferred miss may acknowledge its predecessor, never authorize new input.
pub(super) fn mapper_feedback_allowed(state: &State, index: i32) -> bool {
    RUNTIME_ENABLED.load(Ordering::Acquire) && match PENDING_RESET.load(Ordering::Acquire) {
        0 => LOCAL_PARTICIPANT.load(Ordering::Acquire),
        MISSED_SAMPLE => can_bridge_miss(state, index),
        _ => false,
    }
}

fn can_bridge_miss(state: &State, index: i32) -> bool {
    state.delivery.missed_at.is_none() && state.delivery.evaluated_snapshot.is_some()
        && state.session_route.current_human(index, Instant::now(), SESSION_OBSERVATION_GAP).is_some()
}

/// Called after the previous receipt drains and before republishing the route.
/// A second miss or disconnect supersedes this one-poll interruption.
pub(super) fn finish_deferred_miss(state: &mut State, index: i32) {
    if PENDING_RESET.load(Ordering::Acquire) == MISSED_SAMPLE
        && can_bridge_miss(state, index)
        && PENDING_RESET.compare_exchange(MISSED_SAMPLE, 0, Ordering::AcqRel, Ordering::Acquire).is_ok()
    {
        state.miss_snapshot();
        state.session_route.human_routes[index as usize] = None;
    }
}

/// A missing sample can also mean that another controller is being mapped.
/// # Safety
/// The wrapper must belong to this live mapper callback.
pub(super) unsafe fn suspend_unsampled_controller(
    wrapper: *mut std::ffi::c_void, index: i32, player: u32, settle: impl FnOnce(&mut State),
) -> bool {
    let Some(pad) = controller::selected_controller(wrapper, index, player) else {
        return false;
    };
    if controller::connected(pad) == 0 || observations::battle_menu_ready_go() == Some(false) {
        suspend_participation();
        return false;
    }
    if feature_activity_allowed() && PENDING_RESET.load(Ordering::Acquire) == 0 {
        let Ok(mut state) = STATE.try_lock() else {
            // Revoke input immediately. Preserve the receipt until the next
            // selected poll can validate its original publication under STATE.
            LOCAL_PARTICIPANT.store(false, Ordering::Release);
            PENDING_RESET.fetch_max(MISSED_SAMPLE, Ordering::AcqRel);
            return true;
        };
        if can_bridge_miss(&state, index) {
            // The preceding report still belongs to this route. Settle it under
            // the same lock before revoking participation and invalidating proposals.
            settle(&mut state);
            LOCAL_PARTICIPANT.store(false, Ordering::Release);
            state.miss_snapshot();
            state.session_route.human_routes[index as usize] = None;
            return true;
        }
    }
    suspend_selected_route(index);
    false
}

/// Suspend local participation in the runtime, clearing any active state and resetting relevant flags.
/// Atomically revokes local participation, clears projectile tracking,
/// and resets state only when local runtime state was active.
pub(super) fn suspend_participation() {
    suspend_route(None);
}

/// Revoke assistance while retaining only a connected, physically selected
/// mapper slot for the next human fighter callback to discover.
/// This slot alone never authorizes participation or reuses a fighter route.
pub(super) fn suspend_selected_route(index: i32) {
    suspend_route((0..8).contains(&index).then_some(index));
}

fn suspend_route(selected_index: Option<i32>) {
    let was_active = LOCAL_PARTICIPANT.swap(false, Ordering::AcqRel);
    let reason = if selected_index.is_some() { LOST_FIGHTER } else { DISCONNECTED };
    PENDING_RESET.fetch_max(reason, Ordering::AcqRel);
    if let Ok(mut state) = STATE.try_lock() {
        finish_suspension(&mut state, selected_index, was_active);
    }
}

fn finish_suspension(state: &mut State, selected_index: Option<i32>, was_active: bool) {
    let disconnected = PENDING_RESET.swap(0, Ordering::AcqRel) == DISCONNECTED;
    if was_active || state.session_route.associated_object.is_some()
        || disconnected && state.presentation.menu_battle_active
    {
        attack_sources::clear();
        reset_state(state, !disconnected);
    }
    if disconnected {
        TRAINING_PASSTHROUGH.store(false, Ordering::Relaxed);
        TRAINING_MODAL_HANDOFF.store(false, Ordering::Relaxed);
    }
    state.session_route.mapping_index = if disconnected { None } else { selected_index };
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

    // A callback may have published GO between the gesture and guard acquisition.
    if enabled && MASTER_IN_MATCH.load(Ordering::Acquire) {
        return true;
    }
    RUNTIME_ENABLED.store(false, Ordering::Release);

    LOCAL_PARTICIPANT.store(false, Ordering::Release);
    attack_sources::clear();
    if let Ok(mut state) = STATE.lock() {
        PENDING_RESET.store(0, Ordering::Release);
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

/// Independent HID worker; native scene ownership still comes from callbacks.
#[cfg(not(test))]
pub(super) mod master_switch {
    use super::*;
    use kirby_assist_core::runtime::runtime_toggle::RuntimeToggle;

    use std::sync::atomic::AtomicU8;
    static PLAYER: AtomicU8 = AtomicU8::new(0);
    static REQUEST: AtomicU8 = AtomicU8::new(8);
    pub(in crate::live) static CONNECTED: AtomicU8 = AtomicU8::new(0);

    pub(in crate::live) fn player() -> u32 {
        PLAYER.load(Ordering::Acquire).into()
    }

    pub(in crate::live) fn request(player: u8) {
        REQUEST.store(player, Ordering::Release);
    }

    pub(in crate::live) fn selected_hid_buttons() -> Option<u64> {
        crate::api::hid::selected_hid_buttons(player())
    }

    fn can_switch() -> bool {
        RUNTIME_ENABLED.load(Ordering::Acquire) && !TRAINING_MODAL_HANDOFF.load(Ordering::Acquire)
            && !TRAINING_PASSTHROUGH.load(Ordering::Acquire)
    }

    fn switch_player(next: u8) -> bool {
        let Some(_guard) = controller::CallbackGuard::acquire(&MAPPING_CALLBACK) else { return false };
        if !can_switch() { return false; }
        let Ok(mut state) = STATE.try_lock() else { return false };
        if game::SERVICE.get().is_some()
            && game::call::<_, ()>(crate::api::SELECT_PLAYER, &u32::from(next)).is_none()
        {
            return false;
        }
        LOCAL_PARTICIPANT.store(false, Ordering::Release);
        PENDING_RESET.store(0, Ordering::Release);
        attack_sources::clear();
        reset_state(&mut state, false);
        PLAYER.store(next, Ordering::Release);
        state.presentation.settings_menu.get_or_insert_with(settings_menu::SettingsMenu::default).request_open();
        true
    }

    pub(in crate::live) fn install() {
        let result = std::thread::Builder::new()
            .name("kirby-master-input".into())
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let clock = Instant::now();
                let mut gesture = RuntimeToggle::new();
                let mut pending = None;
                let mut minus = kirby_assist_core::shared::native_input::ControllerSelector::default();
                loop {
                    std::thread::sleep(Duration::from_millis(16));
                    MASTER_PULSE_REQUESTED.store(true, Ordering::Relaxed);
                    let elapsed = clock.elapsed();
                    // Scene ownership is published by native callbacks, never
                    // read through the fighter manager on this HID worker.
                    let pads = std::array::from_fn(|i| crate::api::hid::selected_hid_buttons(i as u32));
                    let active = player() as usize;
                    let (connected, claim) = minus.sample(&pads, active);
                    CONNECTED.store(connected, Ordering::Release);
                    if let Some(next) = claim.filter(|_| can_switch()) {
                        request(next);
                    }
                    let next = REQUEST.swap(8, Ordering::AcqRel);
                    if next < 8 && next as usize != active && pads[next as usize].is_some() {
                        if switch_player(next) {
                            gesture.disarm();
                            pending = None;
                            continue;
                        }
                        if can_switch() {
                            let _ = REQUEST.compare_exchange(8, next, Ordering::AcqRel, Ordering::Relaxed);
                        }
                    }
                    let buttons = pads[active];
                    if let Some(buttons) = buttons {
                        let enabled = RUNTIME_ENABLED.load(Ordering::Acquire);
                        let blocked = kirby_assist_core::runtime::runtime_toggle::toggle_blocked(
                            enabled,
                            MASTER_IN_MATCH.load(Ordering::Acquire),
                        );
                        if gesture.sample(buttons, blocked, elapsed) {
                            pending = Some(!enabled);
                        }
                    } else {
                        gesture.disarm();
                        pending = None;
                    }
                    if let Some(enabled) = pending {
                        if super::set_runtime_enabled(enabled) {
                            pending = None;
                        }
                    }
                }
            });
        if let Err(error) = result {
            skyline_log!("[kirby_assist] master switch: input worker failed: {error}");
        }
    }
}
