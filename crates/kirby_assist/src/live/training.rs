//! Training Modpack handoff state shared by the mapper's passthrough paths.
//! Coordinates controller passthrough transitions and associated menu
//! state while the Training Modpack consumes input.
use super::{settings_menu, STATE, TRAINING_MODAL_HANDOFF, TRAINING_PASSTHROUGH};
use kirby_assist_core::shared::native_input::{ButtonTrace, ControlLayout, MAPPER_PLUS};
use kirby_assist_core::runtime::training_test;
use std::{sync::atomic::{AtomicBool, Ordering}, time::Instant};

static CANCEL_PENDING: AtomicBool = AtomicBool::new(false);
// A second distinct Plus closes the ordinary Training menu. Other modal
// shortcuts (e.g. recording) must still wait for an explicit Minus handoff.
static PAUSE_OPEN: AtomicBool = AtomicBool::new(false);
static PLUS_HELD: AtomicBool = AtomicBool::new(false);

/// A menu navigation chord must not also open the monitor or start a recording.
/// Plus and an existing Training handoff always keep ownership.
pub(super) fn menu_owns_navigation(buttons: u32) -> bool {
    use kirby_assist_core::shared::native_input::MAPPER_L;
    buttons & (MAPPER_L | MAPPER_PLUS) == MAPPER_L
        && !TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed)
        && !TRAINING_PASSTHROUGH.load(Ordering::Relaxed)
        && STATE.try_lock().is_ok_and(|state| {
            state.presentation.settings_menu.as_ref().is_some_and(|menu| menu.visible())
        })
}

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
    let modal = TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed);
    let plus = physical.held & MAPPER_PLUS != 0;
    let was_held = PLUS_HELD.swap(plus, Ordering::Relaxed);
    if !training_test::passthrough(physical.held, physical.pressed, modal)
        || menu_owns_navigation(physical.held)
    {
        return false;
    }
    settings_menu::observe_menu_controller(Instant::now());
    if training_test::sticky_shortcut(physical.held & !MAPPER_PLUS) {
        PAUSE_OPEN.store(false, Ordering::Relaxed);
        TRAINING_MODAL_HANDOFF.store(true, Ordering::Relaxed);
    } else if plus && (!was_held || !TRAINING_PASSTHROUGH.load(Ordering::Relaxed)) {
        let closing = modal && PAUSE_OPEN.load(Ordering::Relaxed)
            && physical.pressed & MAPPER_PLUS != 0;
        PAUSE_OPEN.store(!modal, Ordering::Relaxed);
        TRAINING_MODAL_HANDOFF.store(!closing, Ordering::Relaxed);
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
            .observe_passthrough(physical.held, layout);
        if let Some(menu) = state.presentation.settings_menu.as_ref() {
            menu.display_battle(
                state.presentation.menu_battle_active && !TRAINING_MODAL_HANDOFF.load(Ordering::Relaxed),
            );
        }
        // Keep the controller session alive during a long Training handoff.
        state.session_route.mapping_index = Some(index);
        state.delivery.raw_tick = state.delivery.raw_tick.wrapping_add(1);
        state.delivery.raw_buttons = physical.held;
        state.delivery.raw_seen = Some(Instant::now());
        state.delivery.request_seen = state.delivery.raw_seen;
        state.delivery.raw_connected = true;
    }
    true
}

/// Ends passthrough and either resumes saved state or requests the
/// settings menu according to the handoff mode.
pub(super) fn finish_passthrough(training_mode: bool) {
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
    PAUSE_OPEN.store(false, Ordering::Relaxed);
    PLUS_HELD.store(false, Ordering::Relaxed);
    let was_modal = TRAINING_MODAL_HANDOFF.swap(false, Ordering::Relaxed);
    if training_mode {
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
