//! Controller-only menu fallback and Training handoff; never admits fighter assistance.
use super::physical_menu::{local_route_current, track_menu_battle};
use super::super::{controller, game, observations, refresh_master_match_lock,
    selected_controller, settings_menu, trace, training, Config, ControllerRestore, CONFIG,
    RUNTIME_ENABLED, STATE, TRAINING_PASSTHROUGH};
use kirby_assist_core::shared::native_input::ButtonTrace;
use std::{ffi::c_void, sync::atomic::Ordering, time::Instant};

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
    if training && enter_training_passthrough(controller, config, index) {
        return None;
    }
    training::finish_passthrough(training);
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
