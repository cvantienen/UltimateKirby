//! Mapped-output finalization, delivery receipts, and physical controller restoration.
use super::*;
/// Feedback recorded after native mapping: which manual and automatic actions actually reached the final buttons.
/// Captures delivered actions for state-machine acknowledgment after mapping.
#[derive(Clone, Copy, Default)]
pub(super) struct MapperDeliveryFeedback {
    /// Whether a manual jump was delivered.
    pub(super) manual_jump: bool,
    pub(super) spacing_tick: Option<i64>,
    /// Whether a reflect action was delivered.
    pub(super) reflect: bool,
    /// Whether a counter special was delivered.
    pub(super) counter: bool,
    /// Raw input tick associated with a reflector receipt.
    pub(super) reflector_tick: Option<i64>,
    /// Automatic-grab target and delivery tick.
    pub(super) auto_grab: Option<(i64, u32)>,
    /// Grab-handoff delivery receipt with owner and eligibility flags.
    pub(super) grab_handoff: Option<(i64, Option<Owner>, bool, bool)>,
    /// Target id for a delivered dodge-punish grab.
    pub(super) dodge_punish_grab: Option<(i64, u32)>,
    /// Target id for a delivered automatic dodge.
    pub(super) auto_dodge: Option<(i64, u32)>,
    /// Target and owner for a delivered automatic up special.
    pub(super) auto_up_special: Option<(i64, u32, Owner)>,
    /// Whether the native mapper applied a tech action.
    pub(super) tech_applied: bool,
    pub(super) auto_guard: bool,
}

/// Records a manual jump input for the given state and mapped inputs, updating the manual jump fence if applicable.
/// Samples the manual-jump fence only after a manual jump is present in mapped output.
pub(super) fn record_mapped_manual_jump(
    state: &mut State,
    mapped: &MappedInputs,
    manual_jump: bool,
) {
    if manual_jump
        && mapped.buttons
            & (kirby_assist_core::shared::native_input::MAPPED_JUMP
                | kirby_assist_core::shared::native_input::MAPPED_JUMP_MINI)
            != 0
    {
        if let (Some(object), Some(kind), Some(context)) = (
            state.session_route.associated_object,
            state.session_route.fighter_kind,
            state.combat.manual_context,
        ) {
            state.combat.manual_jump_fence.sample(
                object,
                kind,
                true,
                GameplayContext {
                    gameplay: true,
                    status: context.status,
                    situation: context.situation,
                    motion_kind: context.motion,
                    motion_frame: context.frame,
                    motion_rate: context.rate,
                    stopped: context.stopped,
                    ..GameplayContext::default()
                },
            );
        }
    }
}
/// Records a mapped reflector input for the given state and mapped inputs, handling reflector delivery and receipt polling.
/// Acknowledges mapped reflector input and polls its bounded receipt state.
pub(super) fn record_mapped_reflector(
    state: &mut State,
    mapped: &MappedInputs,
    reflect: bool,
    reflector_tick: Option<i64>,
) {
    let delivered = reflect
        && mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL != 0
        && mapped.left_y < -63;
    if state
        .combat
        .reflector
        .acknowledge(state.delivery.raw_tick, delivered, reflector_tick)
    {
        state.delivery.action_owner.release(Owner::Reflect);
    }
}
/// Records mapped grab inputs for the given state and mapped inputs, handling automatic grabs and grab handoff events.
pub(super) fn record_mapped_grabs(
    state: &mut State,
    mapped: &MappedInputs,
    auto_grab: Option<(i64, u32)>,
    grab_handoff: Option<(i64, Option<Owner>, bool, bool)>,
) {
    if let Some((tick, target)) = auto_grab {
        state
            .survival
            .oos
            .acknowledge_mapped_grab(tick, target, mapped.buttons);
    }
    if let Some((tick, owner, grab, eligible)) = grab_handoff {
        state.combat.grab_handoff.mapped(
            tick,
            owner,
            grab,
            mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_CATCH != 0,
            eligible,
        );
    }
}
/// Records mapped dodge inputs for the given state and mapped inputs, handling guard, punish grabs, and automatic dodges.
pub(super) fn record_mapped_dodges(
    state: &mut State,
    mapped: &MappedInputs,
    punish_grab: Option<(i64, u32)>,
    auto_dodge: Option<(i64, u32)>,
) {
    state.survival.spot_dodge.acknowledge_dodge(
        state.delivery.raw_tick,
        kirby_assist_core::shared::native_input::mapped_spot_dodge_delivered(
            mapped.buttons,
            mapped.left_x,
            mapped.left_y,
        ),
        punish_grab,
        auto_dodge,
    );
}

/// Records mapped up special inputs for the given state and mapped inputs, handling out-of-shield, roll read, and spot dodge scenarios.
pub(super) fn record_mapped_up_special(
    state: &mut State,
    mapped: &MappedInputs,
    request: Option<(i64, u32, Owner)>,
) {
    let Some((tick, target, owner)) = request else {
        return;
    };
    // Rejected packets spend delivery attempts but cannot arm a delayed
    // receipt. Confirmation requires final Special + Up.
    let delivered = kirby_assist_core::shared::native_input::mapped_up_special_delivered(
        mapped.buttons,
        mapped.left_y,
    );
    match owner {
        Owner::OutOfShield => {
            state
                .survival
                .oos
                .acknowledge_up_special(tick, target, delivered);
        }
        Owner::RollRead => {
            state
                .combat
                .reactions
                .acknowledge_up_special(tick, target, delivered);
        }
        Owner::OptionRead => {
            state
                .survival
                .spot_dodge
                .acknowledge_up_special(tick, target, delivered);
        }
        _ => {}
    }
}

fn record_mapped_delivery(
    state: &mut State,
    mapped: &MappedInputs,
    feedback: MapperDeliveryFeedback,
) {
    let guard = mapped.buttons
        & (kirby_assist_core::shared::native_input::MAPPED_GUARD
            | kirby_assist_core::shared::native_input::MAPPED_GUARD_HOLD)
        != 0;

    if let Some(tick) = feedback.spacing_tick {
        state.combat.spacing.acknowledge(tick, mapped.buttons);
    }
    record_mapped_manual_jump(state, mapped, feedback.manual_jump);
    record_mapped_reflector(state, mapped, feedback.reflect, feedback.reflector_tick);
    let counter_owns_poll = state.delivery.action_owner.current_owner() == Some(Owner::Counter);
    let tick = state.delivery.raw_tick;
    let special = mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL != 0;
    if state.combat.counter.acknowledge(
        tick,
        feedback.counter,
        special,
        mapped.left_y < -63,
        counter_owns_poll,
    ) {
        state.delivery.action_owner.release(Owner::Counter);
    }
    record_mapped_grabs(state, mapped, feedback.auto_grab, feedback.grab_handoff);
    let delivery_tick = state.delivery.raw_tick;
    state.survival.oos.delivery_tick(delivery_tick);
    state.combat.reactions.delivery_tick(delivery_tick);
    record_mapped_dodges(
        state,
        mapped,
        feedback.dodge_punish_grab,
        feedback.auto_dodge,
    );
    record_mapped_up_special(state, mapped, feedback.auto_up_special);
    if guard && !state.delivery.last_mapped_guard {
        if let Some(tech) = state.survival.tech_input.as_mut() {
            if feedback.tech_applied {
                tech.mapped_press();
            } else {
                tech.mapped_human_guard();
            }
        }
    }
    state.survival.mapped_auto_guard = guard && feedback.auto_guard;
    state.delivery.last_mapped_guard = guard;
    state.delivery.last_mapped_stick =
        Some([mapped.left_x as f32 / 127., mapped.left_y as f32 / 127.]);
}

/// Records which automatic actions the final buttons must confirm, and
/// returns the button history after posture side-tilt aliasing.
pub(super) fn plan_delivery_feedback(
    state: &mut State,
    frame: &OverlayFrame,
    arbitration: &Arbitration,
    samples: &ToolSamples,
    manual: &ManualFrame,
    prep: &mut MapperPreparation,
) -> ButtonTrace {
    let OverlayFrame { config, .. } = *frame;
    let Arbitration {
        winner,
        selected,
        receipts,
        ..
    } = *arbitration;
    let configured_c_stick = samples.posture.configured_c_stick;
    let feedback = &mut prep.feedback;
    let posture_side = if winner == Some(Owner::Posture) {
        configured_c_stick.and_then(|(_, right)| (right[0] != 0.0).then_some(right[0]))
    } else {
        None
    };
    let vertical_tilt = winner == Some(Owner::Posture)
        && configured_c_stick.is_some_and(|(_, right)| right[1].abs() > right[0].abs());
    let modified = if vertical_tilt {
        state
            .combat
            .posture_side_aliases
            .apply_vertical(manual.buttons)
    } else if winner.is_none() || winner == Some(Owner::Posture) {
        state
            .combat
            .posture_side_aliases
            .apply(manual.buttons, posture_side)
    } else {
        state.combat.posture_side_aliases = Default::default();
        manual.buttons
    };
    let r_delivered = selected.requested & kirby_assist_core::shared::native_input::MAPPER_R != 0
        && physical_held(
            config,
            modified,
            kirby_assist_core::shared::native_input::MAPPER_R,
        );
    let b_delivered = selected.requested & kirby_assist_core::shared::native_input::MAPPER_B != 0
        && physical_held(
            config,
            modified,
            kirby_assist_core::shared::native_input::MAPPER_B,
        );
    let tick = state.delivery.raw_tick;
    // Passive defense has no committed owner. Attribute the mapped shield
    // to the winning report only when the player supplied no guard alias.
    feedback.auto_guard = winner == Some(Owner::Defense)
        && selected.requested == MAPPER_ZR
        && physical_held(config, modified, MAPPER_ZR)
        && !physical_held(config, frame.physical, kirby_assist_core::shared::native_input::SEQUENCE_GUARD_INPUTS);
    feedback.reflector_tick = receipts.reflect.then_some(tick);
    let delivered = receipts.with_raw_delivery(r_delivered, b_delivered);
    feedback.reflect = delivered.reflect;
    feedback.counter = delivered.counter;
    feedback.spacing_tick = delivered.spacing.then_some(tick);
    feedback.auto_grab = delivered.grab_target.map(|target| (tick, target));
    feedback.dodge_punish_grab = delivered.dodge_punish_target.map(|target| (tick, target));
    feedback.auto_dodge = delivered.dodge_target.map(|target| (tick, target));
    feedback.auto_up_special = delivered
        .up_special
        .map(|(target, owner)| (tick, target, owner));
    modified
}
pub(in crate::live) struct DeliveryReceipt {
    index: i32,
    ticket: SessionTicket,
    publication: Option<(u64, i64, u32)>,
    snapshot: Option<kirby_assist_core::shared::observations::observation::SnapshotId>,
    mapped: MappedInputs,
    feedback: MapperDeliveryFeedback,
}

// Only the serialized mapper callback produces and drains receipts.
static PENDING: std::sync::Mutex<Option<DeliveryReceipt>> = std::sync::Mutex::new(None);

pub(super) type DeliverySlot = std::sync::MutexGuard<'static, Option<DeliveryReceipt>>;

pub(super) fn flush_delivery(in_original_poll: bool) -> Option<DeliverySlot> {
    runtime::drain_delivery(&PENDING, &STATE, |state, receipt| {
        if !runtime::mapper_output_current(state, receipt.index, receipt.ticket, receipt.publication)
            || state.delivery.evaluated_snapshot != receipt.snapshot
        {
            return;
        }
        if in_original_poll {
            game::queries::controller(receipt.index, None, Some(mapped_state(receipt.mapped)), true);
        }
        record_mapped_delivery(state, &receipt.mapped, receipt.feedback);
    })
}

/// Restore physical memory before submitting a read-only copy for acknowledgment.
pub(super) unsafe fn finish_mapper_overlay(
    output: *const c_void,
    index: i32,
    session_ticket: SessionTicket,
    preparation: MapperPreparation,
    mut slot: DeliverySlot,
) {
    let Some(saved) = preparation.restore else {
        return;
    };
    saved.restore();
    if output.is_null() || !output.cast::<MappedInputs>().is_aligned() {
        return;
    }
    *slot = Some(DeliveryReceipt {
        index,
        ticket: session_ticket,
        publication: preparation.publication,
        snapshot: preparation.snapshot,
        mapped: controller::mapped_inputs(output),
        feedback: preparation.feedback,
    });
    drop(slot);
    drop(flush_delivery(true));
}

fn mapped_state(mapped: MappedInputs) -> game::recording::ControllerState {
    game::recording::ControllerState {
        buttons: mapped.buttons as u64,
        sticks: [
            mapped.left_x as f32,
            mapped.left_y as f32,
            mapped.right_x as f32,
            mapped.right_y as f32,
        ],
        triggers: [0.; 2],
    }
}

/// Lives inside the sample and capture leases until the original mapper returns.
pub(in crate::live) struct RecordingLease {
    pub(in crate::live) sample: Option<game::sampling::MatchSample>,
    pub(in crate::live) index: i32,
    pub(in crate::live) output: *const c_void,
    pub(in crate::live) physical: Option<(Instant, game::recording::ControllerState)>,
    pub(in crate::live) fence: Option<(u64, u64)>,
}

impl Drop for RecordingLease {
    fn drop(&mut self) {
        if game::queries::recording_enabled() {
            let local = self
                .physical
                .zip(self.fence)
                .filter(|((_, physical), fence)| {
                    let current = game::packet_fence()
                        .map(|(generation, revision, _)| (generation, revision));
                    let valid = current == Some(*fence)
                        && physical
                            .sticks
                            .into_iter()
                            .chain(physical.triggers)
                            .all(f32::is_finite);
                    if !valid {
                        game::local_packet_dropped();
                    }
                    valid
                });
            let mapped = ((local.is_some() || self.sample.is_some())
                && !self.output.is_null()
                && self.output.cast::<MappedInputs>().is_aligned())
            .then(|| mapped_state(unsafe { controller::mapped_inputs(self.output) }));
            if let Some(((captured, physical), fence)) = local {
                game::local_packet(game::LocalPacket {
                    fence,
                    observation: game::recording::ControllerObservation {
                        detached: true,
                        mapped_captured: mapped.map(|_| Instant::now()),
                        index: self.index,
                        object: 0,
                        update: 0,
                        captured,
                        current: false,
                        physical: Some(physical),
                        mapped,
                    },
                });
            }
            if let (Some(_), Some(mapped)) = (self.sample, mapped) {
                game::queries::final_mapped(self.index, mapped);
            }
        }
        if let Some(sample) = self.sample {
            // Timestamp mapped output before optional reads. This lease ends
            // inside the synchronous mapper while the sample is still installed.
            if game::queries::recording_enabled() && !std::thread::panicking() {
                unsafe { game::queries::capture_recording_details(self.index); }
            }
            game::queries::finish(sample);
        }
    }
}
