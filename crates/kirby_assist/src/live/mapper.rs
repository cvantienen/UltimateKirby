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
    publication: Option<MapperPublication>,
    /// Original controller contents to restore after native mapping.
    pub(super) restore: Option<ControllerRestore>,
    /// Receipts to verify against the game’s original mapper result.
    feedback: MapperDeliveryFeedback,
    snapshot: Option<kirby_assist_core::shared::observations::observation::SnapshotId>,
    decision: Option<DecisionRecord>,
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
        if CONFIG.get().is_some_and(|config| {
            config.controls.enabled && RUNTIME_ENABLED.load(Ordering::Acquire)
        }) {
            if runtime::suspend_unsampled_controller(
                wrapper, index, master_switch::player(), delivery::settle_before_miss,
            ) {
                return Poll::Pass;
            }
        }
        return menu();
    }
    // Apply the previous receipt before this poll changes any policy clocks.
    let Some(slot) = flush_delivery() else {
        INTERRUPT_PENDING.store(true, Ordering::Release);
        return menu();
    };
    let Some(admission) = admit_mapper_callback(wrapper, index) else {
        INTERRUPT_PENDING.store(true, Ordering::Release);
        return menu();
    };
    let training_mode = admission.training_mode;
    if training_mode && enter_training_passthrough(admission.controller, admission.config, index) {
        return Poll::Pass;
    }
    training::finish_passthrough(training_mode);
    if TRAINING_PASSTHROUGH.load(Ordering::Acquire) {
        return Poll::Pass;
    }
    let ticket = admission.session_ticket;
    // A fallback reuses the reservation from this poll's menu decision.
    let Some(mut prep) = prepare_mapper_overlay(admission, index, output) else {
        return Poll::Pass;
    };
    let enabled = RUNTIME_ENABLED.load(Ordering::Acquire);
    if prep.restore.is_some() {
        // The scene or local player may change during policy evaluation.
        // Probe the native route again before committing the copied report.
        if enabled && feature_activity_allowed() && prep.snapshot.is_some_and(|snapshot| {
            game::facts::local_accessor(snapshot.local, index) == Some(snapshot.local)
                && game::complete()
        }) {
            return Poll::Assist(ticket, prep, slot);
        }
        INTERRUPT_PENDING.store(true, Ordering::Release);
        prep.menu_consumed = 0;
    }
    prep.restore_physical();
    delivery::abandon_mapper_overlay(index, ticket, &prep, slot);
    if !enabled {
        return Poll::Pass;
    }
    controller::consume_menu_input(admission.controller, prep.menu_consumed).map_or(Poll::Pass, Poll::Menu)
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
) -> Option<MapperPreparation> {
    let MapperAdmission { config, controller, master_ready_go, training_mode, session_ticket } = admission;
    let mut prep = MapperPreparation::default();
    if output.is_null() || !output.cast::<MappedInputs>().is_aligned() {
        INTERRUPT_PENDING.store(true, Ordering::Release);
        return Some(prep);
    }
    // Read physical input before applying any assist. Reusing last
    // output as "human input" would keep automated buttons latched.
    let physical = trace(controller);
    if pass_monitor_chord(config, physical) {
        INTERRUPT_PENDING.store(true, Ordering::Release);
        return None;
    }
    let frame = sample_physical_controller(controller, index, config, physical);
    // Menu bindings and Training shortcuts must use the same scene sample.
    let Some((menu_consumed, navigation, assist)) = update_mapper_menu_and_input(&frame, master_ready_go, training_mode) else {
        INTERRUPT_PENDING.store(true, Ordering::Release);
        return Some(prep);
    };
    prep.menu_consumed = menu_consumed;
    if !assist {
        return Some(prep);
    }
    // Revalidate identity on every refresh; never retain a pointer.
    let rejection = super::refresh_selected_fighter(index).err();
    if let Ok(mut state) = STATE.try_lock() {
        if state.session_route.session.accepts(session_ticket)
            && state.session_route.mapping_index == Some(index)
            && controller::connected(controller) != 0
        {
            if game::complete() {
                compose_overlay(&mut state, &frame, &mut prep, rejection);
            } else {
                state.delivery.trace.skip(rejection.unwrap_or(Rejection::Stale));
                state.miss_snapshot();
            }
        } else {
            state.delivery.trace.skip(Rejection::SessionChanged);
            state.interrupt_report();
        }
    } else {
        INTERRUPT_PENDING.store(true, Ordering::Release);
    }
    // Without a gameplay report, reserve only the controls used to navigate.
    prep.menu_consumed = navigation;
    Some(prep)
}

/// Runs every overlay stage for one admitted poll while holding the state lock.
unsafe fn compose_overlay(state: &mut State, frame: &OverlayFrame, prep: &mut MapperPreparation, rejection: Option<Rejection>) {
    let Some(object) = state
        .session_route
        .associated_object
        .filter(|object| state.session_route.observed_object == Some(*object))
    else {
        state.miss_snapshot();
        state.delivery.trace.skip(rejection.unwrap_or(Rejection::Unknown));
        return;
    };
    let gate = poll_gate(state, frame);
    if !gate.fresh || !gate.manual_scope || rejection.is_some() {
        let transition = if gate.manual_scope
            && state.delivery.evaluated_tick == state.delivery.raw_tick.checked_sub(1)
        {
            let tilt = state.combat.tilt_turn.pending_down_tilt() && frame.physical.held == 0
                && frame.physical_stick.into_iter().chain(frame.physical_right_stick).all(|v| v.abs() <= 0.2);
            game::with_current(|sample, _| state.verified_transition(sample, object, tilt)).flatten()
        } else {
            None
        };
        state.interrupt_transition(transition);
        state.delivery.trace.skip(rejection.unwrap_or(if gate.manual_scope { Rejection::Stale } else { Rejection::Interrupted }));
        return;
    }
    prep.publication = Some(MapperPublication {
        observation_sequence: state.session_route.observation_sequence,
        raw_tick: state.delivery.raw_tick,
        object_id: object,
    });
    prep.snapshot = state.delivery.evaluated_snapshot;
    state.delivery.manual_overlay.get_or_insert_with(|| {
        kirby_assist_core::manual_controls::ManualOverlay::from_previous_buttons(
            frame.physical.previous & !prep.menu_consumed,
        )
    });
    let samples = sample_tools(state, frame, &gate);
    let arbitration = arbitrate_owner(state, &gate, &samples);
    let tracing = state.delivery.trace.enabled();
    let manual_tilt = samples.posture.manual_tilt;
    let tilt_blocked = manual_tilt && arbitration.winner != Some(Owner::Posture);
    if tracing {
        let output = samples.posture.output;
        if manual_tilt && output.owned != 0 && output.stick.is_some() {
            state.delivery.trace.training.turn = Some(if tilt_blocked {
                "Blocked by another assist"
            } else if output.requested != 0 {
                "Attack requested"
            } else {
                "Waiting for facing"
            });
        }
    }
    if tilt_blocked {
        state.combat.tilt_turn = Default::default();
    }
    if let Some(snapshot) = prep.snapshot.filter(|_| tracing) {
        let record = DecisionRecord {
            snapshot, input_tick: state.delivery.raw_tick, owner: arbitration.winner,
            target: arbitration.target,
            phase: ActionPhase::Selected,
            clock: ClockDomain::DeliveryPoll,
            requested: arbitration.selected.requested, observed: 0,
            proposed: arbitration.proposed,
            blocked: arbitration.blocked,
            grab_blocked: arbitration.grab_blocked,
            rejection: arbitration.rejection,
            tech_reason: state.survival.tech_input.as_ref()
                .map(|t| t.diagnostic().reason).unwrap_or_default(),
            tech_cooldown: state.survival.tech_input.as_ref()
                .map_or(0, |t| t.cooldown_remaining().ceil() as u16),
        };
        // A counter releases B while waiting for startup. Keep attribution
        // only while the same threat persists and no other owner takes over.
        if record.owner.is_none() && state.survival.counter_delivered && state.survival.counter_press {
            state.delivery.trace.retain_owner(Some(Owner::Counter), state.survival.counter_source);
        } else {
            state.delivery.trace.retain_owner(record.owner, record.target);
        }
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

// A selected poll that could not acquire STATE must break playback before
// sampling any more tools. Drain its predecessor's receipt first.
static INTERRUPT_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The validated controller, startup settings, and session for an admitted poll.
#[derive(Clone, Copy)]
pub(super) struct MapperAdmission {
    pub(super) config: &'static Config,
    pub(super) controller: *mut controller::Controller,
    pub(super) master_ready_go: Option<bool>,
    pub(super) training_mode: bool,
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
    let selected = selected_controller(wrapper, index, master_switch::player()).map(|controller| {
        let ready = observations::battle_menu_ready_go();
        let training_mode = game::with_current(|sample, _| sample.training!=0)
            .unwrap_or_else(|| game::is_training_mode());
        settings_menu::observe_scene(ready, training_mode);
        refresh_master_match_lock(ready);
        (controller, ready, training_mode)
    });
    // Only the configured physical controller may establish participation.
    let (controller, master_ready_go, training_mode) = selected?;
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
    let (snapshot, kind) = game::with_current(|s, _| (s.identity(), s.kind))?;
    {
        let mut state = STATE.try_lock().ok()?;
        state.delivery.trace.set_enabled(config.decision_trace_enabled);
        runtime::finish_deferred_miss(&mut state, index);
        state.interrupt_if_pending(&INTERRUPT_PENDING);
        if let Some(last) = state.delivery.evaluated_snapshot {
            // Reject stale updates before a reassignment can clear the previous ID.
            if !snapshot.newer_than(last) { return None; }
            if snapshot.generation != last.generation { state.cancel(); }
        }
        if !state.publish_reader_route(index, session_ticket, snapshot.local, kind, Instant::now()) {
            return None;
        }
    }
    if !runtime::admit_selected_route(index) {
        return None;
    }
    Some(MapperAdmission { config, controller, master_ready_go, training_mode, session_ticket })
}
