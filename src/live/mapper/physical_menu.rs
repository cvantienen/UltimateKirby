use super::*;

#[cfg(not(test))]
macro_rules! native_physical_menu {
    () => {
// Physical input history, menu bookkeeping, and selected-fighter refresh.
/// The selected controller's physical input, read before any assist is applied,
/// plus the static settings every overlay stage consults.
#[derive(Clone, Copy)]
pub(super) struct OverlayFrame {
    /// Live native controller pointer used by this callback.
    pub(super) controller: *mut controller::Controller,
    pub(super) index: i32,
    pub(super) config: &'static Config,
    /// Physical button trace captured before any helper mutation.
    pub(super) physical: ButtonTrace,
    /// Physical left-stick axes copied before mutation.
    pub(super) physical_stick: [f32; 2],
    /// Physical right-stick axes copied before mutation.
    pub(super) physical_right_stick: [f32; 2],
    /// Physical trigger axes copied before mutation.
    pub(super) physical_triggers: [f32; 2],
}

pub(super) fn local_route_current(state: &State, index: i32) -> bool {
    usize::try_from(index).ok()
        .and_then(|index| state.session_route.human_routes.get(index))
        .copied().flatten()
        .is_some_and(|(id, seen)| {
            Some(id) == state.session_route.associated_object
                && seen.elapsed() < SESSION_OBSERVATION_GAP
        })
}

/// Starts or ends the menu's battle session as the local fighter enters or leaves a live match.
pub(super) fn track_menu_battle(
    state: &mut State,
    index: i32,
    connected: bool,
    menu_ready_go: Option<bool>,
) {
    let local_fighter_current = connected && local_route_current(state, index);
    // A vanished local fighter is expected through death/respawn and does not
    // end presentation while the selected controller remains connected in an
    // already-established Ready-Go match.
    if menu_ready_go != Some(false) {
        state.presentation.menu_intro_object = None;
    }
    let menu_battle_active = kirby_assist_core::runtime::session::battle_scope_active(
        connected,
        menu_ready_go,
        state.presentation.menu_battle_active,
        local_fighter_current,
    );
    if state.presentation.menu_battle_active != menu_battle_active {
        state.presentation.menu_battle_active = menu_battle_active;
        if menu_battle_active {
            state
                .presentation
                .settings_menu
                .get_or_insert_with(settings_menu::SettingsMenu::default)
                .begin_match();
        } else {
            attack_sources::clear();
            state.presentation.menu_fighter_kind = None;
            state.session_route.fighter_kind = None;
            state.session_route.associated_object = None;
            if let Some(settings_menu) = state.presentation.settings_menu.as_mut() {
                settings_menu.end_match();
            }
        }
    }
}

pub(super) unsafe fn bind_mapper_index(state: &mut State, frame: &OverlayFrame) {
    if state.session_route.mapping_index != Some(frame.index) {
        state.cancel();
        state.session_route.associated_object = None;
        state.session_route.mapping_index = Some(frame.index);
    }
}

pub(super) unsafe fn update_mapper_menu_and_input(
    frame: &OverlayFrame,
    menu_ready_go: Option<bool>,
    menu_training_mode: bool,
) -> Option<u32> {
    let Ok(mut state) = STATE.try_lock() else {
        return None;
    };
    let connected = controller::connected(frame.controller) != 0;
    track_menu_battle(&mut state, frame.index, connected, menu_ready_go);
    if !connected {
        state.cancel();
        state.session_route.associated_object = None;
        state.session_route.fighter_kind = None;
        state.presentation.menu_fighter_kind = None;
        state.session_route.mapping_index = None;
        return None;
    }
    bind_mapper_index(&mut state, frame);
    let policy_buttons = observe_raw_input(&mut state, frame);
    let kind = state.presentation.menu_fighter_kind;
    run_settings_menu(&mut state, frame, policy_buttons, menu_training_mode, kind);
    let reserved = state.presentation.settings_menu.as_ref().map_or(0, |menu| {
        kirby_assist_core::shared::native_input::menu_button_reservation(
            state.presentation.menu_battle_active,
            menu.consumed,
            menu.builtin_consumed,
        )
    });
    let layout = frame.config.control_layout;
    let manual = layout.unreserved_buttons(frame.physical.held, reserved);
    let [x, y] = frame.physical_stick;
    let [cx, cy] = frame.physical_right_stick;
    state.delivery.action_owner.observe_manual(layout.policy_buttons(manual), [x, y, cx, cy]);
    if state.presentation.menu_battle_active
        && state.session_route.fighter_kind.is_some()
        && local_route_current(&state, frame.index)
    {
        apply_menu_modes(&mut state);
    }
    Some(reserved)
}

/// Records this poll's physical input, advances the local scheduling tick and
/// returns the canonical policy buttons.
pub(super) fn observe_raw_input(state: &mut State, frame: &OverlayFrame) -> u32 {
    let OverlayFrame {
        config,
        physical,
        ..
    } = *frame;
    // A new mapper call advances our local scheduling tick.
    // Other hooks can run several times within this tick;
    // evaluated_tick prevents them consuming extra pulses.
    let now = Instant::now();
    state.delivery.raw_tick = state.delivery.raw_tick.wrapping_add(1);
    state.session_route.ledge_roster = game::with_current(|sample, now| sample.combat_roster(now))
        .flatten().map(|ids| (ids, state.delivery.raw_tick));
    state.delivery.raw_seen = Some(now);
    state.delivery.raw_connected = true;
    let policy_buttons = config.control_layout.policy_buttons(physical.held);
    state.delivery.raw_buttons = policy_buttons;
    if physical.held & MAPPER_PLUS != 0 {
        state.cancel();
    }
    policy_buttons
}

pub(super) fn run_settings_menu(
    state: &mut State,
    frame: &OverlayFrame,
    policy_buttons: u32,
    menu_training_mode: bool,
    kind: Option<i32>,
) {
    let OverlayFrame {
        config,
        physical,
        ..
    } = *frame;
    settings_menu::observe_menu_controller(Instant::now());
    let has_fighter =
        local_route_current(state, frame.index) && state.session_route.fighter_kind.is_some();
    let gameplay =
        state.presentation.menu_battle_active && has_fighter && physical.held & MAPPER_PLUS == 0;
    // Raw button/menu observations still run, but a committed
    // input owner cannot be replaced by a queued button tape.
    // Policy evaluation runs after menu input. Use this poll's fighter, so a
    // damage transition cannot steal the first jump edge or block recovery.
    let current_status = game::with_current(|sample, now| {
        sample.fighter(sample.local, now)
            .filter(|fighter| Some(fighter.id) == state.session_route.associated_object
                && fighter.additional.readiness.stable())
            .map(|fighter| fighter.status)
    }).flatten();
    let damage_recovery = current_status
        .is_some_and(kirby_assist_core::policies::ledge_trap::sequence_interrupted);
    let committed_inputs = state
        .delivery
        .action_owner
        .current_owner()
        .is_some_and(|owner| !matches!(owner, Owner::Spacing | Owner::Counter))
        || state.survival.tech_output.press
        || state.survival.tech_output.owns_guard
        || state.delivery.mash_stick.is_some();
    let bindings_blocked = current_status.is_none() || committed_inputs || damage_recovery;
    let safety_jump = !committed_inputs && damage_recovery;
    let menu_input = settings_menu::MenuInput {
        gameplay,
        bindings_blocked,
        safety_jump,
        fighter_kind: kind,
        buttons: policy_buttons,
        ..settings_menu::MenuInput::from_controller(config, physical.held, menu_training_mode)
    };
    let menu = state
        .presentation
        .settings_menu
        .get_or_insert_with(settings_menu::SettingsMenu::default);
    let menu_enabled = startup_systems(config).1;
    let changed = if menu_enabled && state.presentation.menu_battle_active && !has_fighter {
        menu.input_retained_presentation(menu_input) != 0
    } else {
        menu.input_with_menu(menu_input, menu_enabled)
    };
    if changed && state.presentation.menu_battle_active && has_fighter && !bindings_blocked {
        state.cancel_manual_tools();
    }
    // L remains an assist trigger; Up remains available to bindings
    // diagonals. Menu-consumed sides/Down never reach tools.
    state.delivery.raw_buttons = match state.presentation.settings_menu.as_ref() {
        Some(menu) => {
            menu.display_battle(state.presentation.menu_battle_active);
            menu.gameplay_buttons()
        }
        None => policy_buttons,
    };
}

fn apply_menu_modes(state: &mut State) {
    let menu = state.presentation.settings_menu.as_ref();
    let spacing_held = menu.is_some_and(|m| m.auto_spacing_held());
    let modes = state.held_modes();
    let counter_watch = modes.counter_watch;
    let counter_active = counter_watch && (state.combat.counter.policy().active()
        || state.combat.counter.output().owned != 0);
    let ledge_held = modes.ledge_active;
    attack_sources::tracking(true);
    state.delivery.action_owner.set_counter_watch(counter_watch);
    state.delivery.action_owner.set_counter_hold(counter_active);
    if !counter_watch {
        state.combat.counter.cancel();
        state.delivery.action_owner.release(Owner::Counter);
    }
    let displaced = state.delivery.action_owner.set_l_mode_hold(modes.l_owner);
    // Discard displaced work, but leave simultaneous candidates for selection.
    if let Some(owner) = displaced {
        state.cancel_rejected_sequence(owner);
    }
    if !modes.spacing_active {
        state.suspend_spacing(spacing_held);
    }
    state.delivery.action_owner.set_automatic_suspended(modes.automatic_suspended);
    if modes.automatic_suspended {
        state.suspend_automatic_punishes();
    }
    if state.combat.ledge_active != ledge_held {
        if !ledge_held {
            state.delivery.action_owner.release(Owner::Ledge);
        }

        state.combat.ledge_active = ledge_held;
        state.combat.ledge_walk_motion = None;
        state.survival.clear_guard();
        state.combat.ledge.reset();
    }
    if state.combat.ledge_active && state.combat.ledge.policy().is_none() {
        if let Some(slot) = state
            .presentation
            .settings_menu
            .as_ref()
            .and_then(|m| m.preview_slot())
        {
            state.combat.ledge.preview(slot);
        }
    }
}

/// Copies physical axes and repeat state before any assist mutation.
/// # Safety
/// `controller` must be the admitted live native controller.
pub(super) unsafe fn sample_physical_controller(
    controller: *mut controller::Controller,
    index: i32,
    config: &'static Config,
    physical: ButtonTrace,
) -> OverlayFrame {
    OverlayFrame {
        controller,
        index,
        config,
        physical,
        physical_stick: controller::left_stick(controller),
        physical_right_stick: controller::right_stick(controller),
        physical_triggers: controller::triggers(controller),
    }
}

    };
}
#[cfg(not(test))]
native_physical_menu!();

/// Controller-only fallback shares menu bookkeeping without admitting assistance.
pub(super) mod standalone_menu {
    //! Controller-only menu fallback and Training handoff; never admits fighter assistance.
    use super::{local_route_current, track_menu_battle};
    use super::super::*;
    use kirby_assist_core::shared::native_input::ButtonTrace;
    use std::{ffi::c_void, sync::atomic::Ordering, time::Instant};

    /// Controller-only menu path: no fighter pointer lookup or assist evaluation.
    pub(in crate::live) unsafe fn prepare_standalone_menu(
        wrapper: *mut c_void,
        index: i32,
    ) -> Option<ControllerRestore> {
        let config = CONFIG.get().map(Box::as_ref)?;
        let (_, menu_enabled, master_enabled, _, _) = super::super::startup_systems(config);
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
    pub(in crate::live::mapper) unsafe fn enter_training_passthrough(
        controller: *mut controller::Controller,
        config: &Config,
        index: i32,
    ) -> bool {
        training::enter_passthrough(trace(controller), index, config.control_layout)
    }

    pub(in crate::live::mapper) fn pass_monitor_chord(config: &Config, physical: ButtonTrace) -> bool {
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
}
