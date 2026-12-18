//! Callback admission, standalone passthrough, and immutable physical sampling.
use super::physical_menu::{local_route_current, track_menu_battle};
use super::super::{
    controller, game, live_match_ticket, observations, refresh_master_match_lock, runtime,
    selected_controller, settings_menu, trace, training, Config, ControllerRestore, SessionTicket, CONFIG,
    RUNTIME_ENABLED, STATE, TRAINING_PASSTHROUGH,
};
use kirby_assist_core::shared::native_input::ButtonTrace;
use std::{ffi::c_void, sync::atomic::Ordering, time::Instant};

/// The validated controller, startup settings, and session for an admitted poll.
#[derive(Clone, Copy)]
pub(super) struct MapperAdmission {
    pub(super) config: &'static Config,
    pub(super) controller: *mut controller::Controller,
    pub(super) master_ready_go: Option<bool>,
    pub(super) session_ticket: SessionTicket,
}
/// Admits the mapper callback for the specified controller, returning the admission state if successful.
/// Validates enabled configuration, controller identity, live session, and route.
/// # Safety
/// `wrapper` must be a live mapper wrapper matching the pinned native layout.
pub(super) unsafe fn admit_mapper_callback(
    wrapper: *mut c_void,
    index: i32,
) -> Option<MapperAdmission> {
    let config = CONFIG.get().map(Box::as_ref)?;
    if !config.controls.enabled {
        return None;
    }

    // Keep the read-only battle gate and bounded menu maintenance active in
    // vanilla passthrough, before any mapper state lock. Only the selected
    // controller refreshes the master match lock.
    let selected = selected_controller(wrapper, index, config.player_index).map(|controller| {
        let ready = observations::battle_menu_ready_go();
        settings_menu::observe_scene(ready, game::is_training_mode());
        refresh_master_match_lock(ready);
        (controller, ready)
    });
    // Only the configured physical controller may establish participation.
    let (controller, master_ready_go) = selected?;
    settings_menu::poll_maintenance();
    if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        return None;
    }
    if controller::connected(controller) == 0 {
        runtime::suspend_participation();
        return None;
    }
    let session_ticket = live_match_ticket()?;
    // The menu runs before policy evaluation. Bind it to this poll's
    // verified fighter, including the first poll after a respawn or swap.
    let (local, kind) = game::with_current(|sample, now| {
        let fighter = sample.fighter(sample.local, now)?;
        fighter.has_combat_state().then_some((fighter.id, fighter.kind))
    })??;
    {
        let mut state = STATE.try_lock().ok()?;
        if !state.publish_reader_route(index, session_ticket, local, kind, Instant::now()) {
            return None;
        }
    }
    if !runtime::admit_selected_route(index) {
        return None;
    }
    Some(MapperAdmission {
        config,
        controller,
        master_ready_go,
        session_ticket,
    })
}

/// Controller-only menu path: no fighter pointer lookup or assist evaluation.
pub(in crate::live) unsafe fn prepare_standalone_menu(
    wrapper: *mut c_void,
    index: i32,
) -> Option<ControllerRestore> {
    let config = CONFIG.get().map(Box::as_ref)?;
    let (_, menu_enabled, master_enabled, _, _) = super::startup_systems(config);
    if !menu_enabled && !master_enabled {
        return None;
    }
    let controller = selected_controller(wrapper, index, config.player_index)?;
    if controller::connected(controller) == 0 {
        return None;
    }
    // After match exit there may be no more fighter callbacks. The master
    // switch still needs scene updates when the menu or assistance is off.
    let menu_ready_go = observations::battle_menu_ready_go();
    refresh_master_match_lock(menu_ready_go);
    let training = game::is_training_mode();
    settings_menu::observe_scene(menu_ready_go, training);
    if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        return None;
    }
    let training_test_mode = kirby_assist_core::runtime::training_test::active(training);
    if training_test_mode && enter_training_passthrough(controller, config, index) {
        return None;
    }
    training::finish_passthrough(training_test_mode);
    if TRAINING_PASSTHROUGH.load(Ordering::Acquire) {
        return None;
    }
    if !menu_enabled {
        return None;
    }
    settings_menu::poll_maintenance();
    settings_menu::observe_menu_controller(Instant::now());
    let physical = trace(controller);
    if pass_monitor_chord(config, physical) {
        return None;
    }
    let consumed = {
        // No menu ownership was established on contention. Preserve every input.
        let mut state = STATE.try_lock().ok()?;
        if !RUNTIME_ENABLED.load(Ordering::Acquire) {
            return None;
        }
        track_menu_battle(&mut state, index, true, menu_ready_go);
        let battle_active = state.presentation.menu_battle_active;
        let local_fighter_current = local_route_current(&state, index);
        let fighter_kind = local_fighter_current
            .then_some(state.presentation.menu_fighter_kind)
            .flatten();
        // This fallback cannot deliver a sequence. Never arm a press using
        // the previous observation when the current poll was not admitted.
        let input = settings_menu::MenuInput {
            fighter_kind,
            ..settings_menu::MenuInput::from_controller(config, physical.held, training)
        };
        let local_fighter_available =
            local_fighter_current && state.session_route.fighter_kind.is_some();
        let menu = state
            .presentation
            .settings_menu
            .get_or_insert_with(settings_menu::SettingsMenu::default);
        let menu_consumed = if battle_active && !local_fighter_available {
            menu.input_retained_presentation(input)
        } else {
            menu.input(input);
            menu.consumed
        };
        menu.display_battle(battle_active);
        kirby_assist_core::shared::native_input::menu_button_reservation(
            battle_active,
            menu_consumed,
            menu.builtin_consumed,
        )
    };
    controller::consume_menu_input(controller, consumed)
}

/// Passes copied physical input to Training handoff policy without fighter admission.
/// # Safety
/// `controller` must be the validated, connected selected controller of this callback.
pub(super) unsafe fn enter_training_passthrough(
    controller: *mut controller::Controller,
    config: &Config,
    index: i32,
) -> bool {
    training::enter_passthrough(trace(controller), index, config.control_layout)
}

/// The classic monitor chord passes through untouched before D-pad Down can
/// start a trump. This applies to standalone builds as well as Training; OS
/// overlays remain responsible for their own focus.
pub(super) fn pass_monitor_chord(config: &Config, physical: ButtonTrace) -> bool {
    if !kirby_assist_core::settings_menu::monitor_chord(
        config.control_layout.policy_buttons(physical.held),
    ) {
        return false;
    }
    if let Ok(mut state) = STATE.try_lock() {
        state.cancel();
        state
            .presentation
            .settings_menu
            .get_or_insert_with(Default::default)
            .observe_passthrough(physical.held, config.control_layout);
    }
    true
}
