//! Technical: Stages mapper callback admission, temporary input overlays, and
//! post-map restoration around the native controller mapper.
//! Plain English: This module safely adds assistance to controller input, then
//! restores the player's physical input data.
use super::*;
#[path = "mapper/admission.rs"]
mod admission;
#[path = "mapper/delivery.rs"]
mod delivery;
#[path = "mapper/manual_tools.rs"]
mod manual_tools;
#[path = "mapper/overlay.rs"]
mod overlay;
#[path = "mapper/physical_menu.rs"]
mod physical_menu;
#[path = "mapper/proposals.rs"]
mod proposals;

// Keep extracted helpers reachable from path-included mapper tests.
use admission::*;
use delivery::*;
use manual_tools::*;
use overlay::*;
use physical_menu::*;
use proposals::*;

use kirby_assist_core::manual_controls::ManualFrame;
use kirby_assist_core::shared::native_input::ButtonTrace;
use kirby_assist_core::shared::native_input::MapperOutputAdjustments;

/// Left-stick side flick bits of the native button word.
/// Mask for the left-stick side-flick bits in the raw button word.
const LEFT_STICK_SIDE_FLICKS: u32 = (1 << 21) | (1 << 23);

/// Returns `mask` unchanged when its condition is true, otherwise zero.
fn mask_if(condition: bool, mask: u32) -> u32 {
    if condition {
        mask
    } else {
        0
    }
}

/// Whether `button` (canonical) is held in `trace` once translated to the physical layout.
/// Tests the physical trace using the configured canonical-to-physical mapping.
fn physical_held(config: &Config, trace: ButtonTrace, button: u32) -> bool {
    trace.held & config.control_layout.physical_buttons(button) != 0
}
/// Result of admitting a mapper callback: the immutable startup config, the
/// selected physical controller, and the match session this callback belongs to.
/// Carries validated callback context across the staged overlay pipeline.
#[derive(Clone, Copy)]
pub(super) struct MapperAdmission {
    /// Reference to the immutable published startup settings.
    pub(super) config: &'static Config,
    /// Native controller pointer validated against the mapper wrapper.
    controller: *mut controller::Controller,
    /// Ready-Go observation copied during callback admission.
    master_ready_go: Option<bool>,
    /// Ticket identifying the accepted match-session generation.
    pub(super) session_ticket: SessionTicket,
}

#[derive(Default)]
pub(super) struct MapperPreparation {
    /// Observation identity captured when this packet was composed.
    publication: Option<(u64, i64, u32)>,
    /// Original controller contents to restore after native mapping.
    pub(super) restore: Option<ControllerRestore>,
    /// Planned button and stick changes for the mapped result.
    adjustments: MapperOutputAdjustments,
    /// Delivery facts to record after native mapping.
    feedback: MapperDeliveryFeedback,
    /// D-pad bits reserved by helper logic and filtered from mapped output.
    reserved_dpad: u32,
}

/// Validates the selected controller and admits its live match session.
/// # Safety
/// `wrapper` must be a live mapper wrapper matching the pinned native layout.
pub(super) unsafe fn admit_mapper_callback(
    wrapper: *mut c_void,
    index: i32,
) -> Option<MapperAdmission> {
    admission::admit_mapper_callback(wrapper, index)
}

/// Runs the controller-only menu path without evaluating fighter assistance.
pub(super) unsafe fn prepare_standalone_menu(
    wrapper: *mut c_void,
    index: i32,
) -> Option<ControllerRestore> {
    admission::prepare_standalone_menu(wrapper, index)
}

/// Hands physical input to the Training passthrough policy.
/// # Safety
/// The admission must refer to the current native controller callback.
pub(super) unsafe fn enter_training_passthrough(admission: &MapperAdmission, index: i32) -> bool {
    admission::enter_training_passthrough(admission, index)
}

/// Pre-map stage: saves the physical controller, advances menu/route
/// bookkeeping, lets the winning tool overlay the controller, and returns what
/// the post-map stage must apply, record and restore. `None` leaves the call a
/// plain passthrough.
/// # Safety
/// `admission.controller` must be the live native controller of this callback and `output` the mapper's result buffer.
pub(super) unsafe fn prepare_mapper_overlay(
    admission: MapperAdmission,
    index: i32,
    output: *mut c_void,
    training_mode: Option<bool>,
    training_test_mode: bool,
) -> Option<MapperPreparation> {
    let MapperAdmission {
        config,
        controller,
        master_ready_go,
        session_ticket,
    } = admission;
    let mut prep = MapperPreparation::default();
    if output.is_null() || !output.cast::<MappedInputs>().is_aligned() {
        return Some(prep);
    }
    // Read physical input before applying any assist. Reusing last
    // output as "human input" would keep automated buttons latched.
    let physical = trace(controller);
    if pass_monitor_chord(config, physical) {
        return None;
    }
    let frame = sample_physical_controller(controller, index, config, physical, training_test_mode);
    // Without Training Modpack, query only the selected controller;
    // with it, reuse the earlier shortcut-policy scene read.
    let menu_training_mode = training_mode.unwrap_or_else(|| game::is_training_mode());
    if !update_mapper_menu_and_input(&frame, master_ready_go, menu_training_mode) {
        return Some(prep);
    }
    // Restore 1.0.4's immediate pre-map refresh without its roster
    // scan: only resolve a recently observed human fighter ID.
    // Revalidate identity on every refresh; never retain a pointer.
    physical_menu::refresh_selected_fighter(index);
    if !game::complete() {
        // No overlay has been written yet: keep this poll's native physical
        // mapping intact rather than suppressing buttons from an invalid capture.
        return Some(prep);
    }
    if let Ok(mut state) = STATE.try_lock() {
        if state.session_route.session.accepts(session_ticket)
            && state.session_route.mapping_index == Some(index)
            && controller::connected(controller) != 0
        {
            compose_overlay(&mut state, &frame, &mut prep);
        }
    }
    Some(prep)
}

/// Copies an already-owned physical packet before restoring a passthrough overlay.
pub(super) unsafe fn restore_passthrough(saved: ControllerRestore, index: i32) {
    game::queries::controller(index, Some(game::recording::ControllerState {
        buttons: saved.physical.held as u64,
        sticks: [saved.stick[0], saved.stick[1], saved.right_stick[0], saved.right_stick[1]],
        triggers: saved.triggers,
    }), None, false);
    saved.restore();
}

/// Runs every overlay stage for one admitted poll while holding the state lock.
unsafe fn compose_overlay(state: &mut State, frame: &OverlayFrame, prep: &mut MapperPreparation) {
    let Some(object) = state
        .session_route
        .associated_object
        .filter(|object| state.session_route.observed_object == Some(*object))
    else {
        // Respawn cancels observation; do not stage an overlay that the
        // post-map fence would reject by erasing fresh physical input.
        return;
    };
    prep.publication = Some((
        state.session_route.observation_sequence,
        state.delivery.raw_tick,
        object,
    ));
    let gate = poll_gate(state, frame);
    let mut samples = sample_tools(state, frame, &gate, prep);
    let arbitration = arbitrate_owner(state, &gate, &samples, prep);

    samples.turbo_output.stick = winner_left_stick(&arbitration, &samples);
    state.cancel_non_owner(arbitration.winner);

    let request = compose_native_request(state, &gate, &samples, &arbitration, prep);
    let manual = apply_manual_overlay(state, frame, &samples, &arbitration, &request);
    plan_stick_overlay(
        frame,
        &gate,
        &samples,
        &arbitration,
        &request,
        &manual,
        prep,
    );
    let modified = plan_delivery_feedback(state, frame, &arbitration, &samples, &manual, prep);

    commit_overlay(
        state,
        frame,
        &samples,
        &arbitration,
        &request,
        &manual,
        modified,
        prep,
    );
}

/// Finalizes mapped output, records current delivery, and restores physical input.
pub(super) unsafe fn finish_mapper_overlay(
    output: *mut c_void,
    index: i32,
    session_ticket: SessionTicket,
    preparation: MapperPreparation,
) {
    delivery::finish_mapper_overlay(output, index, session_ticket, preparation);
}
