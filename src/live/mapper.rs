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

use admission::pass_monitor_chord;
use delivery::{finish_mapper_overlay, flush_delivery, plan_delivery_feedback, MapperDeliveryFeedback};
use manual_tools::*;
use overlay::*;
use physical_menu::*;
use proposals::*;

use kirby_assist_core::manual_controls::ManualFrame;
use kirby_assist_core::shared::native_input::ButtonTrace;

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
    /// Receipts to verify against the game’s original mapper result.
    feedback: MapperDeliveryFeedback,
    snapshot: Option<kirby_assist_core::shared::observations::observation::SnapshotId>,
    decision: Option<kirby_assist_core::shared::reliability::DecisionRecord>,
}

pub(super) enum Poll {
    Pass,
    Menu(ControllerRestore),
    Assist(SessionTicket, MapperPreparation, delivery::DeliverySlot),
}

impl Poll {
    #[cfg(feature = "training-trace")]
    pub(super) fn trace_decision(
        &self,
    ) -> Option<kirby_assist_core::shared::reliability::DecisionRecord> {
        match self {
            Self::Assist(_, preparation, _) => preparation.decision,
            Self::Pass | Self::Menu(_) => None,
        }
    }

    pub(super) unsafe fn finish(self, output: *const c_void, index: i32) {
        match self {
            Self::Pass => {}
            Self::Menu(saved) => restore_passthrough(saved, index),
            Self::Assist(ticket, prep, slot) => finish_mapper_overlay(output, index, ticket, prep, slot),
        }
    }
}

pub(super) unsafe fn prepare_standalone_menu(
    wrapper: *mut c_void,
    index: i32,
) -> Option<ControllerRestore> {
    admission::prepare_standalone_menu(wrapper, index)
}

/// Select a single route before the original mapper runs. A missing observation
/// may still permit the menu, whereas training passthrough must remain untouched.
pub(super) unsafe fn prepare_poll(
    wrapper: *mut c_void,
    index: i32,
    output: *const c_void,
    sampled: bool,
) -> Poll {
    let menu = || {
        if CONFIG.get().is_some_and(|config| startup_systems(config).1) {
            prepare_standalone_menu(wrapper, index).map_or(Poll::Pass, Poll::Menu)
        } else {
            Poll::Pass
        }
    };
    if passive_execution() {
        return menu();
    }
    // Apply the previous receipt before this poll changes any policy clocks.
    let Some(slot) = flush_delivery(false) else {
        return Poll::Pass;
    };
    if !sampled {
        return menu();
    }
    let Some(admission) = admission::admit_mapper_callback(wrapper, index) else {
        return menu();
    };
    let training_mode = game::is_training_mode();
    let training_test_mode = training_test::active(training_mode);
    if training_test_mode && admission::enter_training_passthrough(&admission, index) {
        return Poll::Pass;
    }
    training::finish_passthrough(training_test_mode);
    if TRAINING_PASSTHROUGH.load(Ordering::Acquire) {
        return Poll::Pass;
    }
    let ticket = admission.session_ticket;
    // This route has already processed (or declined) the menu. Never replay
    // a failed poll as a second menu input or consume a gameplay shortcut.
    let Some(mut prep) =
        prepare_mapper_overlay(admission, index, output, training_mode, training_test_mode)
    else {
        return Poll::Pass;
    };
    if prep.restore.is_none() {
        return Poll::Pass;
    }
    if !feature_activity_allowed() || !game::complete() {
        if let Some(saved) = prep.restore.take() {
            restore_passthrough(saved, index);
        }
        return Poll::Pass;
    }
    Poll::Assist(ticket, prep, slot)
}

/// Pre-map stage: saves the physical controller, advances menu/route
/// bookkeeping, lets the winning tool overlay the controller, and returns what
/// the post-map stage must record and restore. `None` leaves the call a
/// plain passthrough.
/// # Safety
/// `admission.controller` must be the live native controller of this callback and `output` the mapper's result buffer.
pub(super) unsafe fn prepare_mapper_overlay(
    admission: MapperAdmission,
    index: i32,
    output: *const c_void,
    training_mode: bool,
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
    if !update_mapper_menu_and_input(&frame, master_ready_go, training_mode) {
        return Some(prep);
    }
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
    game::queries::controller(
        index,
        Some(game::recording::ControllerState {
            buttons: saved.physical.held as u64,
            sticks: [
                saved.stick[0],
                saved.stick[1],
                saved.right_stick[0],
                saved.right_stick[1],
            ],
            triggers: saved.triggers,
        }),
        None,
        false,
    );
    saved.restore();
}

/// Runs every overlay stage for one admitted poll while holding the state lock.
unsafe fn compose_overlay(state: &mut State, frame: &OverlayFrame, prep: &mut MapperPreparation) {
    let Some(object) = state
        .session_route
        .associated_object
        .filter(|object| state.session_route.observed_object == Some(*object))
    else {
        return;
    };
    let gate = poll_gate(state, frame);
    if !gate.fresh || !gate.manual_scope {
        state.delivery.manual_overlay = None;
        return;
    }
    prep.publication = Some((
        state.session_route.observation_sequence,
        state.delivery.raw_tick,
        object,
    ));
    prep.snapshot = state.delivery.evaluated_snapshot;
    let mut samples = sample_tools(state, frame, &gate);
    let arbitration = arbitrate_owner(state, &gate, &samples, prep);
    state.delivery.trace.set_enabled(frame.config.decision_trace_enabled);
    if let Some(snapshot) = prep.snapshot {
        let record = kirby_assist_core::shared::reliability::DecisionRecord {
            snapshot, input_tick: state.delivery.raw_tick, owner: arbitration.winner,
            target: arbitration.receipts.grab_target.or(arbitration.receipts.up_special.map(|v| v.0)),
            phase: kirby_assist_core::shared::reliability::ActionPhase::Selected,
            clock: kirby_assist_core::shared::reliability::ClockDomain::DeliveryPoll,
            requested: arbitration.selected.requested, observed: 0, rejection: None,
        };
        state.delivery.trace.push(record);
        prep.decision = Some(record);
    }

    samples.turbo_output.stick = winner_left_stick(&arbitration, &samples);
    if samples.turbo_output.stick.is_none()
        && (arbitration.winner == Some(Owner::Counter)
            || kirby_assist_core::shared::native_input::fully_owned(arbitration.selected.owned))
    {
        samples.turbo_output.stick = Some([0.; 2]);
    }
    state.cancel_non_owner(arbitration.winner);

    let mut request = compose_native_request(state, &gate, &samples, &arbitration, prep);
    if arbitration.winner == Some(Owner::Spacing)
        && request.owned & kirby_assist_core::shared::native_input::MAPPER_A != 0
    {
        let spacing_controls = if arbitration.situation
            == kirby_assist_core::fighters::native_states::situation::AIR
        {
            kirby_assist_core::shared::native_input::spacing_air_controls
        } else {
            kirby_assist_core::shared::native_input::spacing_controls
        };
        let (buttons, left, right) = spacing_controls(
            frame.config.control_layout,
            frame.physical.held,
            request.requested,
            samples.turbo_output.stick.unwrap_or([0.; 2]),
            request.cancel_stick.unwrap_or([0.; 2]),
        );
        request.requested = buttons;
        samples.turbo_output.stick = Some(left);
        request.cancel_stick = Some(right);
    }
    let manual = apply_manual_overlay(state, frame, &samples, &request);
    let modified = plan_delivery_feedback(state, frame, &arbitration, &samples, &manual, prep);

    commit_overlay(
        frame,
        &samples,
        &arbitration,
        &request,
        &manual,
        modified,
        prep,
    );
    if let Some(mut record) = prep.decision {
        record.phase = if prep.restore.is_some() {
            kirby_assist_core::shared::reliability::ActionPhase::Submitted
        } else { kirby_assist_core::shared::reliability::ActionPhase::Rejected };
        record.requested = request.requested;
        state.delivery.trace.push(record);
        prep.decision = Some(record);
    }
    if prep.restore.is_none() {
        state.cancel();
    }
}
