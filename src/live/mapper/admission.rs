//! Callback admission, standalone passthrough, and immutable physical sampling.
use super::*;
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
    if let Some(sample) = game::current() {
        if let Ok(mut state) = STATE.try_lock() {
            state.publish_reader_route(index, session_ticket, sample.local, Instant::now());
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
pub(super) unsafe fn prepare_standalone_menu(
    wrapper: *mut c_void,
    index: i32,
) -> Option<ControllerRestore> {
    let config = CONFIG.get().map(Box::as_ref)?;
    let controller = selected_controller(wrapper, index, config.player_index)?;
    if controller::connected(controller) == 0 {
        return None;
    }
    let menu_ready_go = observations::battle_menu_ready_go();
    let training = game::is_training_mode();
    settings_menu::observe_scene(menu_ready_go, training);
    refresh_master_match_lock(menu_ready_go);
    if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        return None;
    }
    settings_menu::poll_maintenance();
    settings_menu::observe_menu_controller(Instant::now());
    let physical = trace(controller);
    let consumed = {
        let Ok(mut state) = STATE.try_lock() else {
            return super::controller::consume_menu_input(
                controller,
                if menu_ready_go == Some(true) {
                    config.control_layout.physical_buttons(MAPPER_L)
                } else {
                    0
                },
            );
        };
        if !RUNTIME_ENABLED.load(Ordering::Acquire) {
            return None;
        }
        track_menu_battle(&mut state, index, true, menu_ready_go);
        let battle_active = state.presentation.menu_battle_active;
        let local_fighter_current = local_route_current(&state, index);
        let fighter_kind = local_fighter_current
            .then_some(state.presentation.menu_fighter_kind)
            .flatten();
        let gameplay = battle_active
            && local_fighter_current
            && state.session_route.fighter_kind.is_some()
            && state.session_route.observed_object == state.session_route.associated_object;
        let input = settings_menu::MenuInput {
            available: true,
            gameplay,
            bindings_blocked: !gameplay,
            safety_jump: false,
            fighter_kind: if local_fighter_current {
                fighter_kind
            } else {
                None
            },
            buttons: config.control_layout.policy_buttons(physical.held),
            physical: physical.held,
            layout: config.control_layout,
            base: config.assist,
            mash_default: config.controls.auto_mash,
            grab_default: config.auto_spot_dodge,
            tech_default: config.controls.auto_tech,
            damage_defaults: [config.auto_di.enabled, config.auto_sdi],
            training,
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
        kirby_assist_core::shared::native_input::fallback_menu_buttons(
            config.control_layout,
            battle_active,
            menu_consumed,
            menu.builtin_consumed,
        )
    };
    super::controller::consume_menu_input(controller, consumed)
}

/// Enters the training passthrough mode for the admitted controller, returning `true` when the callback should stay a passthrough.
/// Passes the copied physical input and configured layout to training handoff policy.
/// # Safety
/// The admission must still refer to the current native controller callback.
pub(super) unsafe fn enter_training_passthrough(admission: &MapperAdmission, index: i32) -> bool {
    training::enter_passthrough(
        trace(admission.controller),
        index,
        admission.config.control_layout,
    )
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
