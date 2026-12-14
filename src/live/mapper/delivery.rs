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
}

/// Applies the specified output adjustments to the mapper output, modifying stick input, automatic requests, and other control flags.
/// Mutates only the native mapped-output structure using the staged adjustments.
/// # Safety
/// `output` must point to a writable `MappedInputs` value using the pinned layout.
pub(super) unsafe fn apply_mapper_output_adjustments(
    output: *mut c_void,
    adjustments: &MapperOutputAdjustments,
) {
    controller::apply_output_adjustments(&mut *output.cast::<MappedInputs>(), adjustments);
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
    if state.combat.reflector.acknowledge(state.delivery.raw_tick, delivered, reflector_tick) {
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
        state.survival.oos.acknowledge_mapped_grab(tick, target, mapped.buttons);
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
            mapped.buttons, mapped.left_x, mapped.left_y,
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
    let delivered =
        kirby_assist_core::shared::native_input::mapped_up_special_delivered(mapped.buttons, mapped.left_y);
    match owner {
        Owner::OutOfShield => {
            state.survival.oos.acknowledge_up_special(tick, target, delivered);
        }
        Owner::RollRead => {
            state.combat.reactions.acknowledge_up_special(tick, target, delivered);
        }
        Owner::OptionRead => {
            state.survival.spot_dodge.acknowledge_up_special(tick, target, delivered);
        }
        _ => {}
    }
}

pub(super) unsafe fn record_mapped_delivery(
    output: *mut c_void,
    index: i32,
    session_ticket: SessionTicket,
    publication: Option<(u64, i64, u32)>,
    feedback: MapperDeliveryFeedback,
) {
    let mapped = controller::mapped_inputs(output);
    let guard = mapped.buttons
        & (kirby_assist_core::shared::native_input::MAPPED_GUARD
            | kirby_assist_core::shared::native_input::MAPPED_GUARD_HOLD)
        != 0;
    let Ok(mut state) = STATE.try_lock() else {
        return;
    };
    // The post-map output check released STATE before reaching this recorder.
    // A newer observation must not receive an older packet's delivery receipt.
    if !runtime::mapper_output_current(&state, index, session_ticket, publication) {
        return;
    }
    game::queries::controller(index, None, Some(game::recording::ControllerState {
        buttons: mapped.buttons as u64,
        sticks: [mapped.left_x as f32, mapped.left_y as f32, mapped.right_x as f32, mapped.right_y as f32],
        triggers: [0.0; 2],
    }), true);

    if let Some(tick) = feedback.spacing_tick {
        state.combat.spacing.acknowledge(tick, mapped.buttons);
    }
    record_mapped_manual_jump(&mut state, &mapped, feedback.manual_jump);
    record_mapped_reflector(
        &mut state,
        &mapped,
        feedback.reflect,
        feedback.reflector_tick,
    );
    let counter_owns_poll = state.delivery.action_owner.current_owner() == Some(Owner::Counter);
    let tick = state.delivery.raw_tick;
    let special = mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL != 0;
    if state.combat.counter.acknowledge(tick, feedback.counter, special, mapped.left_y < -63, counter_owns_poll) {
        state.delivery.action_owner.release(Owner::Counter);
    }
    record_mapped_grabs(
        &mut state,
        &mapped,
        feedback.auto_grab,
        feedback.grab_handoff,
    );
    let delivery_tick = state.delivery.raw_tick;
    state.survival.oos.delivery_tick(delivery_tick);
    state.combat.reactions.delivery_tick(delivery_tick);
    record_mapped_dodges(
        &mut state,
        &mapped,
        feedback.dodge_punish_grab,
        feedback.auto_dodge,
    );
    record_mapped_up_special(&mut state, &mapped, feedback.auto_up_special);
    if guard && !state.delivery.last_mapped_guard {
        if let Some(tech) = state.survival.tech_input.as_mut() {
            if feedback.tech_applied {
                tech.mapped_press();
            } else {
                tech.mapped_human_guard();
            }
        }
    }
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
        winner, selected, receipts, ..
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
        && physical_held(config, modified, kirby_assist_core::shared::native_input::MAPPER_R);
    let b_delivered = selected.requested & kirby_assist_core::shared::native_input::MAPPER_B != 0
        && physical_held(config, modified, kirby_assist_core::shared::native_input::MAPPER_B);
    let tick = state.delivery.raw_tick;
    feedback.reflector_tick = receipts.reflect.then_some(tick);
    let delivered = receipts.with_raw_delivery(r_delivered, b_delivered);
    feedback.reflect = delivered.reflect;
    feedback.counter = delivered.counter;
    feedback.spacing_tick = delivered.spacing.then_some(tick);
    feedback.auto_grab = delivered.grab_target.map(|target| (tick, target));
    feedback.dodge_punish_grab = delivered.dodge_punish_target.map(|target| (tick, target));
    feedback.auto_dodge = delivered.dodge_target.map(|target| (tick, target));
    feedback.auto_up_special = delivered.up_special.map(|(target, owner)| (tick, target, owner));
    modified
}
/// Finalizes the mapper overlay for the given output and preparation state, applying adjustments and recording delivery feedback.
pub(super) unsafe fn finish_mapper_overlay(
    output: *mut c_void,
    index: i32,
    session_ticket: SessionTicket,
    preparation: MapperPreparation,
) {
    if output.is_null() || !output.cast::<MappedInputs>().is_aligned() {
        if let Some(saved) = preparation.restore {
            saved.restore();
        }
        return;
    }
    let state_guard = STATE.try_lock().ok();
    let current = state_guard.as_ref().is_some_and(|state| {
        runtime::mapper_output_current(state, index, session_ticket, preparation.publication)
    });
    if !current {
        if let Some(saved) = preparation.restore {
            let (left, right) = kirby_assist_core::shared::native_input::stale_overlay_sticks(
                saved.stick,
                saved.right_stick,
            );
            let physical = game::recording::ControllerState {
                buttons: saved.physical.held as u64,
                sticks: [saved.stick[0], saved.stick[1], saved.right_stick[0], saved.right_stick[1]],
                triggers: saved.triggers,
            };
            saved.restore();
            game::queries::controller(index, Some(physical), if output.is_null() { None } else {
                Some(game::recording::ControllerState {
                    buttons: 0, sticks: [left[0] as f32, left[1] as f32, right[0] as f32, right[1] as f32],
                    triggers: [0.0; 2],
                })
            }, false);
            // Reject stale action buttons, but preserve physical walking/drift.
            // Remapping would process native history twice in one poll.
            if !output.is_null() {
                let mapped = output.cast::<MappedInputs>();
                (*mapped).buttons = 0;
                [(*mapped).left_x, (*mapped).left_y] = left;
                [(*mapped).right_x, (*mapped).right_y] = right;
            }
        }
        return;
    }
    let MapperPreparation {
        publication,
        restore,
        adjustments,
        feedback,
        reserved_dpad,
    } = preparation;
    if restore.is_some() && !output.is_null() {
        apply_mapper_output_adjustments(output, &adjustments);
    }
    if reserved_dpad != 0 && !output.is_null() {
        controller::suppress_mapped_taunts(output, reserved_dpad);
    }
    drop(state_guard);
    if restore.is_some() && !output.is_null() {
        record_mapped_delivery(output, index, session_ticket, publication, feedback);
    }
    if let Some(saved) = restore {
        saved.restore();
    }
}
