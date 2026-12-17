//! Technical: Stages mapper callback admission, temporary input overlays, and
//! post-map restoration around the native controller mapper.
//! Plain English: This module safely adds assistance to controller input, then
//! restores the player's physical input data.
use super::*;
mod admission;
mod delivery;
mod manual_tools;
mod overlay;
mod physical_menu;
mod proposals;

use admission::{pass_monitor_chord, MapperAdmission};
pub(super) use admission::prepare_standalone_menu;
use delivery::{finish_mapper_overlay, flush_delivery, plan_delivery_feedback, MapperDeliveryFeedback};
use manual_tools::{sample_tools, DamageStickSample, PostureSample, ToolSamples};
use overlay::{apply_manual_overlay, commit_overlay, compose_native_request};
use physical_menu::{
    local_route_current, sample_physical_controller, update_mapper_menu_and_input, OverlayFrame,
};
use proposals::{arbitrate_owner, poll_gate, Arbitration, PollGate};

use kirby_assist_core::manual_controls::ManualFrame;
use kirby_assist_core::shared::native_input::{ButtonTrace, MAPPER_A, MAPPER_B};

#[derive(Default)]
pub(super) struct MapperPreparation {
    /// Menu ownership from this physical poll, independent of fighter admission.
    menu_consumed: u32,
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
        return menu();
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
    // A fallback reuses the reservation from this poll's menu decision.
    let Some(mut prep) =
        prepare_mapper_overlay(admission, index, output, training_mode, training_test_mode)
    else {
        return Poll::Pass;
    };
    if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        if let Some(saved) = prep.restore.take() {
            restore_passthrough(saved, index);
        }
        return Poll::Pass;
    }
    if prep.restore.is_none() || !feature_activity_allowed() || !game::complete() {
        if let Some(saved) = prep.restore.take() {
            saved.restore();
        }
        let reserved = admission.config.control_layout.physical_buttons(prep.menu_consumed);
        return controller::consume_menu_input(admission.controller, reserved)
            .map_or(Poll::Pass, Poll::Menu);
    }
    Poll::Assist(ticket, prep, slot)
}

/// Pre-map stage: saves the physical controller, advances menu/route
/// bookkeeping, lets the winning tool overlay the controller, and returns what
/// the post-map stage must record and restore. `None` leaves the call a
/// plain passthrough.
/// # Safety
/// `admission.controller` must be the live native controller of this callback and `output` the mapper's result buffer.
unsafe fn prepare_mapper_overlay(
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
    let Some(menu_consumed) = update_mapper_menu_and_input(&frame, master_ready_go, training_mode) else {
        return Some(prep);
    };
    prep.menu_consumed = menu_consumed;
    // Revalidate identity on every refresh; never retain a pointer.
    super::refresh_selected_fighter(index);
    if !game::complete() {
        // Fighter automation needs a valid capture. Menu ownership is already
        // known from this poll's physical input.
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
    let samples = sample_tools(state, frame, &gate);
    let arbitration = arbitrate_owner(state, &gate, &samples);
    state.delivery.trace.set_enabled(frame.config.decision_trace_enabled);
    if let Some(snapshot) = prep.snapshot {
        let record = kirby_assist_core::shared::reliability::DecisionRecord {
            snapshot, input_tick: state.delivery.raw_tick, owner: arbitration.winner,
            target: arbitration.receipts.dodge_target
                .or(arbitration.receipts.dodge_punish_target)
                .or(arbitration.receipts.grab_target)
                .or(arbitration.receipts.up_special.map(|v| v.0)),
            phase: kirby_assist_core::shared::reliability::ActionPhase::Selected,
            clock: kirby_assist_core::shared::reliability::ClockDomain::DeliveryPoll,
            requested: arbitration.selected.requested, observed: 0,
            proposed: arbitration.proposed,
            blocked: arbitration.blocked,
            rejection: (arbitration.winner.is_none() && arbitration.blocked != 0)
                .then_some(kirby_assist_core::shared::reliability::Rejection::Ownership),
            tech_reason: state.survival.tech_input.as_ref()
                .map(|t| t.diagnostic().reason).unwrap_or_default(),
            tech_cooldown: state.survival.tech_input.as_ref()
                .map_or(0, |t| t.cooldown_remaining().ceil() as u16),
        };
        state.delivery.trace.push(record);
        prep.decision = Some(record);
    }

    state.cancel_non_owner(arbitration.winner);

    let request = compose_native_request(frame, &gate, &samples, &arbitration, prep);
    let manual = apply_manual_overlay(state, frame, &request);
    let modified = plan_delivery_feedback(state, frame, &arbitration, &samples, &manual, prep);

    commit_overlay(frame, &request, &manual, modified, prep);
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
