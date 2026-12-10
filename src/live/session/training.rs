//! Training Modpack handoff state shared by the mapper's passthrough paths.
//! Technical: Coordinates controller passthrough transitions and associated menu
//! state while the Training Modpack consumes input.
//! Plain English: This module lets Training Modpack shortcuts temporarily take over
//! the controller without losing Kirby Assist's session state.
use super::{settings_menu, STATE, TRAINING_MODAL_HANDOFF, TRAINING_PASSTHROUGH};
use kirby_assist_core::shared::native_input::ButtonTrace;
use kirby_assist_core::shared::native_input::ControlLayout;
use kirby_assist_core::runtime::training_test;
use std::{sync::atomic::{AtomicBool, Ordering}, time::Instant};

static CANCEL_PENDING: AtomicBool = AtomicBool::new(false);

/// Lets a recognized Training shortcut receive physical input unchanged.
///
/// The first handoff cancels pending assist input. Ordinary save/load shortcuts
/// resume on release; sticky menus/recording retain the modal handoff until the
/// separate fresh-Minus release path. Session timestamps remain alive here, so
/// a long legitimate Training handoff is not mistaken for a disconnected pad.
/// # Parameters
/// * `physical` - The current button trace.
/// * `index` - The mapping index of the controller.
/// * `layout` - The control layout of the controller.
pub(super) fn enter_passthrough(physical: ButtonTrace, index: i32, layout: ControlLayout) -> bool {
    if !training_test::passthrough(
        physical.held,
        physical.pressed,
        TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed),
    ) {
        return false;
    }
    settings_menu::observe_menu_controller(Instant::now());
    if training_test::sticky_shortcut(physical.held) {
        TRAINING_MODAL_HANDOFF.store(true, Ordering::Relaxed);
    }
    let entering_passthrough = !TRAINING_PASSTHROUGH.swap(true, Ordering::Relaxed);
    if entering_passthrough {
        CANCEL_PENDING.store(true, Ordering::Release);
    }
    if let Ok(mut state) = STATE.try_lock() {
        if CANCEL_PENDING.swap(false, Ordering::AcqRel) {
            state.cancel();
        }
        state
            .presentation
            .settings_menu
            .get_or_insert_with(settings_menu::SettingsMenu::default)
            .observe_passthrough(training_test::policy_buttons(physical.held), layout);
        if let Some(menu) = state.presentation.settings_menu.as_ref() {
            menu.display_battle(
                state.presentation.menu_battle_active
                    && !TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed),
            );
        }
        // Keep the controller session alive during a long Training handoff.
        state.session_route.mapping_index = Some(index);
        state.delivery.raw_tick = state.delivery.raw_tick.wrapping_add(1);
        state.delivery.raw_buttons = training_test::policy_buttons(physical.held);
        state.delivery.raw_seen = Some(Instant::now());
        state.delivery.request_seen = state.delivery.raw_seen;
        state.delivery.raw_connected = true;
    }
    if entering_passthrough {}
    true
}

/// Finishes the training passthrough mode, restoring the appropriate state based on the training test mode.
/// # Parameters
/// * `training_test_mode` - Indicates whether the training test mode is active.
/// Ends passthrough and either resumes saved state or requests the
/// settings menu according to the handoff mode.
pub(super) fn finish_passthrough(training_test_mode: bool) {
    if !TRAINING_PASSTHROUGH.load(Ordering::Relaxed) {
        return;
    }
    let Ok(mut state) = STATE.try_lock() else {
        return;
    };
    if !TRAINING_PASSTHROUGH.swap(false, Ordering::Relaxed) {
        return;
    }
    if CANCEL_PENDING.swap(false, Ordering::AcqRel) {
        state.cancel();
    }
    let was_modal = TRAINING_MODAL_HANDOFF.swap(false, Ordering::Relaxed);
    if training_test_mode {
        let menu = state
            .presentation
            .settings_menu
            .get_or_insert_with(settings_menu::SettingsMenu::default);
        if was_modal {
            menu.request_open();
        } else {
            menu.resume_saved_state();
        }
    }
}
