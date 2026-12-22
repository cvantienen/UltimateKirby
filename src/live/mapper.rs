//! Stages mapper callback admission, temporary input overlays, and
//! post-map restoration around the native controller mapper.
use super::*;
mod delivery;
use physical_menu::standalone_menu;
mod manual_tools;
mod overlay;
mod physical_menu;
mod proposals;

use delivery::{finish_mapper_overlay, flush_delivery, plan_delivery_feedback, MapperDeliveryFeedback};
use manual_tools::{sample_tools, DamageStickSample, ToolSamples};
use overlay::{apply_manual_overlay, commit_overlay, compose_native_request};
use physical_menu::{
    local_route_current, sample_physical_controller, update_mapper_menu_and_input, OverlayFrame,
};
use proposals::{arbitrate_owner, poll_gate, Arbitration, PollGate};

use standalone_menu::{enter_training_passthrough, pass_monitor_chord};
pub(super) use standalone_menu::prepare_standalone_menu;
use kirby_assist_core::manual_controls::ManualFrame;
use kirby_assist_core::shared::reliability::{ActionPhase, ClockDomain, DecisionRecord, Rejection};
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
    decision: Option<DecisionRecord>,
    trace_flags: u64,
}

impl MapperPreparation {
    /// Roll back a prepared report before falling back to physical/menu input.
    unsafe fn restore_physical(&mut self) {
        if let Some(saved) = self.restore.take() {
            saved.restore();
        }
    }
}

pub(super) enum Poll {
    Pass,
    Menu(ControllerRestore),
    Assist(SessionTicket, MapperPreparation, delivery::DeliverySlot),
}

impl Poll {
    /// Stable flags for the recording. Owner bits use the decision trace IDs.
    pub(super) fn record_decision(&self, capture: &game::controller_capture::RecordingLease, local: Option<u32>) {
        let mut flags = u64::from(RUNTIME_ENABLED.load(Ordering::Acquire))
            | u64::from(local.is_some()) << 1
            | u64::from(LOCAL_PARTICIPANT.load(Ordering::Acquire)) << 2
            | u64::from(TRAINING_PASSTHROUGH.load(Ordering::Acquire)) << 3
            | u64::from(game::complete()) << 4;
        let mut owner = 0;
        if let Self::Assist(_, prep, _) = self {
            flags |= 1 << 5 | prep.trace_flags;
            owner = prep.decision.as_ref().and_then(|d| d.owner).map_or(0, |o| 1u16 << o as u8);
        }
        capture.decision(local, flags, owner);
    }

    pub(super) unsafe fn finish(self, output: *const c_void, index: i32) {
        match self {
            Self::Pass => {}
            Self::Menu(saved) => saved.restore(),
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
    let menu = || prepare_standalone_menu(wrapper, index).map_or(Poll::Pass, Poll::Menu);
    // The sampler rejects a disconnected pad or absent local fighter before
    // normal admission. Other controllers must never revoke the selected route.
    if !sampled {
        if let Some(config) = CONFIG.get().filter(|config| {
            config.controls.enabled && RUNTIME_ENABLED.load(Ordering::Acquire)
        }) {
            runtime::suspend_unsampled_controller(wrapper, index, config.player_index);
        }
        return menu();
    }
    // Apply the previous receipt before this poll changes any policy clocks.
    let Some(slot) = flush_delivery() else {
        #[cfg(feature = "diagnostic")]
        diagnostic::DELIVERY_BUSY.fetch_add(1, Ordering::Relaxed);
        return menu();
    };
    let Some(admission) = admit_mapper_callback(wrapper, index) else {
        #[cfg(feature = "diagnostic")]
        diagnostic::ADMISSION_FAILED.fetch_add(1, Ordering::Relaxed);
        return menu();
    };
    let training_mode = game::is_training_mode();
    if training_mode && enter_training_passthrough(admission.controller, admission.config, index) {
        return Poll::Pass;
    }
    training::finish_passthrough(training_mode);
    if TRAINING_PASSTHROUGH.load(Ordering::Acquire) {
        return Poll::Pass;
    }
    let ticket = admission.session_ticket;
    // A fallback reuses the reservation from this poll's menu decision.
    let Some(mut prep) = prepare_mapper_overlay(admission, index, output, training_mode) else {
        #[cfg(feature = "diagnostic")]
        diagnostic::MONITOR_CHORD.fetch_add(1, Ordering::Relaxed);
        return Poll::Pass;
    };
    if !RUNTIME_ENABLED.load(Ordering::Acquire) {
        prep.restore_physical();
        delivery::abandon_mapper_overlay(index, ticket, &prep, slot);
        return Poll::Pass;
    }
    if prep.restore.is_none() || !feature_activity_allowed() || !game::complete() {
        #[cfg(feature = "diagnostic")]
        diagnostic::ABANDONED.fetch_add(1, Ordering::Relaxed);
        prep.restore_physical();
        let reserved = prep.menu_consumed;
        delivery::abandon_mapper_overlay(index, ticket, &prep, slot);
        return controller::consume_menu_input(admission.controller, reserved).map_or(Poll::Pass, Poll::Menu);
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
) -> Option<MapperPreparation> {
    let MapperAdmission { config, controller, master_ready_go, session_ticket } = admission;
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
    let frame = sample_physical_controller(controller, index, config, physical);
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

/// Runs every overlay stage for one admitted poll while holding the state lock.
unsafe fn compose_overlay(state: &mut State, frame: &OverlayFrame, prep: &mut MapperPreparation) {
    state.delivery.trace.set_enabled(frame.config.decision_trace_enabled);
    let Some(object) = state
        .session_route
        .associated_object
        .filter(|object| state.session_route.observed_object == Some(*object))
    else {
        state.delivery.trace.skip(Rejection::Unknown);
        return;
    };
    let gate = poll_gate(state, frame);
    if !gate.fresh || !gate.manual_scope {
        state.combat.tilt_turn = Default::default();
        state.delivery.trace.skip(if gate.manual_scope { Rejection::Stale } else { Rejection::Interrupted });
        state.delivery.manual_overlay = None;
        return;
    }
    prep.publication = Some((
        state.session_route.observation_sequence,
        state.delivery.raw_tick,
        object,
    ));
    prep.snapshot = state.delivery.evaluated_snapshot;
    state.delivery.manual_overlay.get_or_insert_with(|| {
        kirby_assist_core::manual_controls::ManualOverlay::from_previous_buttons(
            frame.physical.previous & !prep.menu_consumed,
        )
    });
    let samples = sample_tools(state, frame, &gate);
    let arbitration = arbitrate_owner(state, &gate, &samples);
    if state.delivery.trace.enabled() {
        prep.trace_flags = u64::from(state.combat.posture_target.is_some()) << 6
            | u64::from(samples.posture.manual_tilt) << 7;
    }
    if state.delivery.trace.enabled() && samples.posture.manual_tilt
        && samples.posture.output.owned != 0 && samples.posture.output.stick.is_some()
    {
        let output = samples.posture.output;
        if arbitration.winner != Some(Owner::Posture) {
            state.delivery.trace.training.turn = Some("Blocked by another assist");
        } else if output.requested != 0 {
            state.delivery.trace.training.turn = Some("Attack requested");
        } else {
            state.delivery.trace.training.turn = Some("Waiting for facing");
        }
    }
    if samples.posture.manual_tilt && arbitration.winner != Some(Owner::Posture) {
        state.combat.tilt_turn = Default::default();
    }
    if let Some(snapshot) = prep.snapshot.filter(|_| state.delivery.trace.enabled()) {
        let record = DecisionRecord {
            snapshot, input_tick: state.delivery.raw_tick, owner: arbitration.winner,
            target: arbitration.target,
            phase: ActionPhase::Selected,
            clock: ClockDomain::DeliveryPoll,
            requested: arbitration.selected.requested, observed: 0,
            proposed: arbitration.proposed,
            blocked: arbitration.blocked,
            rejection: arbitration.rejection,
            tech_reason: state.survival.tech_input.as_ref()
                .map(|t| t.diagnostic().reason).unwrap_or_default(),
            tech_cooldown: state.survival.tech_input.as_ref()
                .map_or(0, |t| t.cooldown_remaining().ceil() as u16),
        };
        state.delivery.trace.retain_owner(record.owner, record.target);
        if record.owner.is_some() || record.proposed != 0 {
            state.delivery.trace.push(record);
            prep.decision = Some(record);
        }
    }

    state.cancel_non_owner(arbitration.winner);

    let request = compose_native_request(&gate, &samples, &arbitration, prep);
    let manual = apply_manual_overlay(state, frame, &request);
    let modified = plan_delivery_feedback(state, &arbitration, &samples, &manual, prep);

    commit_overlay(frame, &request, &manual, modified, prep);
    if let Some(mut record) = prep.decision {
        record.phase = if record.owner.is_none() && record.rejection.is_some() {
            ActionPhase::Rejected
        } else if prep.restore.is_some() {
            ActionPhase::Submitted
        } else {
            record.rejection = Some(Rejection::InvalidReport);
            ActionPhase::Rejected
        };
        // A final scene check can still roll back the overlay. Record a
        // submission only when the original mapper has actually received it.
        if record.phase == ActionPhase::Rejected {
            state.delivery.trace.push(record);
        }
        prep.decision = Some(record);
    }
    if prep.restore.is_none() {
        state.cancel();
    }
}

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
pub(super) unsafe fn admit_mapper_callback(wrapper: *mut c_void, index: i32) -> Option<MapperAdmission> {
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
    Some(MapperAdmission { config, controller, master_ready_go, session_ticket })
}
