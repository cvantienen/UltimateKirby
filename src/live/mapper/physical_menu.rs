//! Physical input history, menu bookkeeping, and selected-fighter refresh.
use super::*;
/// The selected controller's physical input, read before any assist is applied,
/// plus the static settings every overlay stage consults.
#[derive(Clone, Copy)]
pub(super) struct OverlayFrame {
    /// Live native controller pointer used by this callback.
    pub(super) controller: *mut controller::Controller,
    /// Selected controller-array index.
    pub(super) index: i32,
    /// Immutable configuration snapshot for this overlay poll.
    pub(super) config: &'static Config,
    /// Physical button trace captured before any helper mutation.
    pub(super) physical: ButtonTrace,
    /// `physical.held` as seen by the Training compatibility layer.
    /// Button mask translated by the active Training compatibility adapter.
    pub(super) tested_held: u32,
    /// Physical left-stick axes copied before mutation.
    pub(super) physical_stick: [f32; 2],
    /// Physical right-stick axes copied before mutation.
    pub(super) physical_right_stick: [f32; 2],
    /// Physical trigger axes copied before mutation.
    pub(super) physical_triggers: [f32; 2],
}

/// Whether this mapper slot's human fighter was observed recently and is the associated object.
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

/// Binds mapper state to this slot, discarding anything learned from a previously selected slot.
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
) -> bool {
    let Ok(mut state) = STATE.try_lock() else {
        return false;
    };
    let connected = controller::connected(frame.controller) != 0;
    track_menu_battle(&mut state, frame.index, connected, menu_ready_go);
    if !connected {
        state.cancel();
        state.session_route.associated_object = None;
        state.session_route.fighter_kind = None;
        state.presentation.menu_fighter_kind = None;
        state.session_route.mapping_index = None;
        return false;
    }
    bind_mapper_index(&mut state, frame);
    let policy_buttons = observe_raw_input(&mut state, frame);
    let kind = state.presentation.menu_fighter_kind;
    run_settings_menu(&mut state, frame, policy_buttons, menu_training_mode, kind);
    if state.presentation.menu_battle_active
        && state.session_route.fighter_kind.is_some()
        && local_route_current(&state, frame.index)
    {
        apply_menu_modes(&mut state, frame);
    }
    true
}

/// Records this poll's physical input, advances the local scheduling tick and
/// returns the canonical policy buttons.
pub(super) fn observe_raw_input(state: &mut State, frame: &OverlayFrame) -> u32 {
    let OverlayFrame {
        config,
        physical,
        tested_held,
        physical_stick,
        physical_right_stick,
        ..
    } = *frame;
    // A new mapper call advances our local scheduling tick.
    // Other hooks can run several times within this tick;
    // evaluated_tick prevents them consuming extra pulses.
    let now = Instant::now();
    state.delivery.raw_tick = state.delivery.raw_tick.wrapping_add(1);
    if let Some(sample) = game::current() {
        state.session_route.ledge_roster = Some((sample.fighters.map(|f| f.map(|f| f.id)), state.delivery.raw_tick));
    }
    state.delivery.raw_seen = Some(now);
    state.delivery.raw_connected = true;
    let takeover_buttons = config.control_layout.takeover_buttons(tested_held);
    let policy_buttons = config.control_layout.policy_buttons(tested_held);
    state.delivery.raw_buttons = policy_buttons;
    state.delivery.action_owner.observe_manual(
        takeover_buttons,
        [
            physical_stick[0],
            physical_stick[1],
            physical_right_stick[0],
            physical_right_stick[1],
        ],
    );
    state.combat.posture_down = kirby_assist_core::policies::posture::Posture::any_tilt_intent(
        policy_buttons,
        physical_stick,
        physical_right_stick,
    );
    if physical.held & MAPPER_PLUS != 0 {
        state.cancel();
    }
    policy_buttons
}

/// Feeds this poll to the settings menu and publishes its consumed/native buttons.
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
        tested_held,
        ..
    } = *frame;
    settings_menu::observe_menu_controller(Instant::now());
    let menu_available = true;
    let has_fighter =
        local_route_current(state, frame.index) && state.session_route.fighter_kind.is_some();
    let gameplay =
        state.presentation.menu_battle_active && has_fighter && physical.held & MAPPER_PLUS == 0;
    // Raw button/menu observations still run, but a committed
    // input owner cannot be replaced by a queued button tape.
    let damage_recovery = state
        .combat
        .manual_context
        .is_some_and(|c| kirby_assist_core::policies::ledge_trap::sequence_interrupted(c.status));
    let committed_inputs = state
        .delivery
        .action_owner
        .current_owner()
        .is_some_and(|owner| !matches!(owner, Owner::Spacing | Owner::Counter))
        || state.survival.tech_output.press
        || state.survival.tech_output.owns_guard
        || state.delivery.mash_stick.is_some();
    let bindings_blocked = committed_inputs || damage_recovery;
    let safety_jump = !committed_inputs && damage_recovery;
    let menu_input = settings_menu::MenuInput {
        available: menu_available,
        gameplay,
        bindings_blocked,
        safety_jump,
        fighter_kind: kind,
        buttons: policy_buttons,
        physical: tested_held,
        layout: config.control_layout,
        base: config.assist,
        mash_default: config.controls.auto_mash,
        grab_default: config.auto_spot_dodge,
        tech_default: config.controls.auto_tech,
        damage_defaults: [config.auto_di.enabled, config.auto_sdi],
        training: menu_training_mode,
    };
    let menu = state
        .presentation
        .settings_menu
        .get_or_insert_with(settings_menu::SettingsMenu::default);
    let changed = if state.presentation.menu_battle_active && !has_fighter {
        menu.input_retained_presentation(menu_input) != 0
    } else {
        menu.input(menu_input)
    };
    if changed && state.presentation.menu_battle_active && has_fighter && !bindings_blocked {
        state.cancel_manual_tools();
    }
    // L remains an assist trigger; Up remains available to bindings
    // diagonals. Menu-consumed sides/Down never reach tools.
    // Preserve Y for the first native-readiness check;
    // the overlay consumes the corresponding physical button before mapping.
    let (policy_buttons, helper_consumed) = match state.presentation.settings_menu.as_ref() {
        Some(menu) => {
            menu.display_battle(state.presentation.menu_battle_active);
            (menu.native_buttons, menu.consumed & !menu.builtin_consumed)
        }
        None => (policy_buttons, 0),
    };
    state.delivery.raw_buttons =
        kirby_assist_core::settings_menu::observation_buttons(policy_buttons, helper_consumed);
}

/// Applies the menu's mode switches: attack-source tracking, automatic-mode
/// suspension and the ledge-assist lifecycle.
pub(super) fn apply_menu_modes(state: &mut State, frame: &OverlayFrame) {
    let OverlayFrame { config, .. } = *frame;
    let menu = state.presentation.settings_menu.as_ref();
    let committed_ledge = state.combat.ledge.policy()
        .is_some_and(LedgeTrap::committed_input_pending);
    let spacing_held = menu.is_some_and(|m| m.auto_spacing_held());
    let custom_button = menu.and_then(|m| m.preview_slot())
        .is_some_and(|slot| slot.is_button());
    let defensive_owner = menu.and_then(|m| m.defensive_owner());
    let modes = kirby_assist_core::shared::controller::mode_rules::HeldModes::resolve_committed_ledge(
        committed_ledge,
        defensive_owner.filter(|owner| *owner != Owner::Counter
            || state.combat.counter.policy().active() || state.combat.counter.output().owned != 0),
        spacing_held,
        committed_ledge || menu.is_some_and(|p| p.sequence_enabled(config.assist.enabled) && p.ledge_held),
        custom_button,
        menu.is_some_and(|m| m.reserves_automatic_modes()),
    );
    let defensive_owner = defensive_owner.filter(|_| !committed_ledge);
    let ledge_held = modes.ledge_active;
    attack_sources::tracking(game::capture_profile::INDEPENDENT.attack_sources);
    let counter_held = defensive_owner == Some(Owner::Counter);
    let counter_acquired = counter_held && (state.combat.counter.policy().active()
        || state.combat.counter.output().owned != 0);
    let ledge_inputs_reserved = committed_ledge || counter_acquired
        || spacing_held || custom_button
        || defensive_owner.is_some_and(|owner| owner != Owner::Counter);
    state.delivery.action_owner.set_counter_watch(counter_held);
    state.delivery.action_owner.set_counter_hold(counter_acquired);
    if defensive_owner.is_some() && (!counter_held || counter_acquired) {
        state.cancel_non_owner(defensive_owner);
    }
    if defensive_owner != Some(Owner::Counter) {
        state.combat.counter.cancel();
        state.delivery.action_owner.release(Owner::Counter);
    }
    let l_mode_owner = modes.l_owner.filter(|owner| {
        !counter_acquired && (*owner != Owner::Ledge || committed_ledge)
    });
    state.delivery.action_owner.set_l_mode_hold(l_mode_owner);
    if let Some(owner) = l_mode_owner {
        state.cancel_non_owner(Some(owner));
    }
    if !modes.spacing_active {
        state.combat.spacing.reset();
        state.delivery.action_owner.release(Owner::Spacing);
    }
    // Other mode buttons block acquisition; spacing explicitly takes over above.
    let suspend_auto = ledge_inputs_reserved;
    state
        .delivery
        .action_owner
        .set_automatic_suspended(suspend_auto);
    if suspend_auto {
        state.suspend_automatic_punishes();
    }
    if ledge_inputs_reserved
        && state.delivery.action_owner.current_owner().is_none()
        && state.combat.grab_handoff.reserve_ledge_inputs()
    {
        // A queued Grab must settle before unrelated playback;
        // only native confirmation/expiry can release its receipt.
        state.survival.oos.policy_mut().cancel_pending();
        if let Some(spot) = state.survival.spot_dodge.policy_mut() {
            spot.cancel_response();
        }
    }
    if state.combat.ledge_active != ledge_held {
        if !ledge_held {
            state.delivery.action_owner.release(Owner::Ledge);
        }

        state.combat.ledge_active = ledge_held;
        state.combat.ledge_walk_motion = None;
        state.survival.clear_guard();
        state.combat.ledge.discard_policy();
        state.combat.ledge.clear_output();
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

/// Refreshes the selected fighter for the specified controller index, observing the fighter if valid or clearing the state if not.
pub(super) unsafe fn refresh_selected_fighter(index: i32) {
    super::super::refresh_selected_fighter(index);
}

/// Copies physical axes and repeat state before any assist mutation.
/// # Safety
/// `controller` must be the admitted live native controller.
pub(super) unsafe fn sample_physical_controller(
    controller: *mut controller::Controller,
    index: i32,
    config: &'static Config,
    physical: ButtonTrace,
    training_test_mode: bool,
) -> OverlayFrame {
    let frame = OverlayFrame {
        controller,
        index,
        config,
        physical,
        tested_held: if training_test_mode {
            training_test::policy_buttons(physical.held)
        } else {
            physical.held
        },
        physical_stick: controller::left_stick(controller),
        physical_right_stick: controller::right_stick(controller),
        physical_triggers: controller::triggers(controller),
    };
    game::queries::controller(index, Some(game::recording::ControllerState {
        buttons: physical.held as u64,
        sticks: [frame.physical_stick[0], frame.physical_stick[1], frame.physical_right_stick[0], frame.physical_right_stick[1]],
        triggers: frame.physical_triggers,
    }), None, false);
    frame
}
