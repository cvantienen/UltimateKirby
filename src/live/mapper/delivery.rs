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
    if reflect
        && mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL != 0
        && mapped.left_y < -63
    {
        let tick = state.delivery.raw_tick;
        state.combat.reflector.mapped(tick);
    }
    if let Some(tick) = reflector_tick {
        state.combat.reflector.poll_receipt(tick);
        if !state.combat.reflector.active() {
            state.combat.reflect_output = ControllerOutput::default();
            state.delivery.action_owner.release(Owner::Reflect);
        }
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
        state.survival.oos.mapped_grab(tick, target);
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
    guard: bool,
    punish_grab: Option<(i64, u32)>,
    auto_dodge: Option<(i64, u32)>,
) {
    let delivery_tick = state.delivery.raw_tick;
    if let Some(spot) = state.survival.spot_dodge.as_mut() {
        if let Some((tick, target)) = punish_grab {
            spot.mapped_grab(tick, target);
        }
        spot.delivery_tick(delivery_tick);
        if let Some((tick, target)) = auto_dodge {
            spot.attempted_dodge(tick, target);
            // Stop pressing only after actual Guard + Down delivery; failed
            // packets retain their bounded retry budget.
            if guard && mapped.left_y < 0 {
                spot.mapped_dodge(tick, target);
            }
        }
    }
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
            state.survival.oos.attempted_up_special(tick, target);
            if delivered {
                state.survival.oos.mapped_up_special(tick, target);
            }
        }
        Owner::RollRead => {
            if let Some(engine) = state.combat.rule_engine.as_mut() {
                engine.attempted_up_special(tick, target);
                if delivered {
                    engine.mapped_up_special(tick, target);
                }
            }
        }
        Owner::OptionRead => {
            if let Some(spot) = state.survival.spot_dodge.as_mut() {
                spot.attempted_up_special(tick, target);
                if delivered {
                    spot.mapped_up_special(tick, target);
                }
            }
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
    let mapped = &*output.cast::<MappedInputs>();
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

    if let Some(tick) = feedback.spacing_tick {
        if !state.combat.spacing_output.attack
            || mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_ATTACK != 0
        {
            if let Some(spacing) = state.combat.spacing.as_mut() {
                spacing.mapped(tick);
            }
        }
    }
    record_mapped_manual_jump(&mut state, mapped, feedback.manual_jump);
    record_mapped_reflector(
        &mut state,
        mapped,
        feedback.reflect,
        feedback.reflector_tick,
    );
    if feedback.counter
        && mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL != 0
        && mapped.left_y < -63
    {
        state.combat.counter.mapped();
        state.combat.counter_output = ControllerOutput::default();
    }
    if state.delivery.action_owner.current_owner() == Some(Owner::Counter) {
        if mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL == 0 {
            state.combat.counter.mapped_release();
        }
        let tick = state.delivery.raw_tick;
        state.combat.counter.poll_receipt(tick);
        if !state.combat.counter.active()
            && !(state.combat.counter.confirmed_target().is_some()
                && state.combat.counter_output.owned != 0)
        {
            state.combat.counter_output = ControllerOutput::default();
            state.delivery.action_owner.release(Owner::Counter);
        }
    }
    record_mapped_grabs(
        &mut state,
        mapped,
        feedback.auto_grab,
        feedback.grab_handoff,
    );
    let delivery_tick = state.delivery.raw_tick;
    state.survival.oos.delivery_tick(delivery_tick);
    if let Some(engine) = state.combat.rule_engine.as_mut() {
        engine.delivery_tick(delivery_tick);
    }
    record_mapped_dodges(
        &mut state,
        mapped,
        guard,
        feedback.dodge_punish_grab,
        feedback.auto_dodge,
    );
    record_mapped_up_special(&mut state, mapped, feedback.auto_up_special);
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
        winner, selected, ..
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
    if winner == Some(Owner::Reflect) {
        feedback.reflector_tick = Some(state.delivery.raw_tick);
    }
    feedback.reflect = winner == Some(Owner::Reflect) && b_delivered;
    feedback.counter = winner == Some(Owner::Counter)
        && selected.requested & kirby_assist_core::shared::native_input::MAPPER_B != 0;
    feedback.spacing_tick = (winner == Some(Owner::Spacing)
        && selected.owned & kirby_assist_core::shared::native_input::MAPPER_A != 0)
        .then_some(state.delivery.raw_tick);
    if winner == Some(Owner::OutOfShield) && r_delivered {
        feedback.auto_grab = state
            .survival
            .oos
            .target()
            .map(|target| (state.delivery.raw_tick, target));
    }
    if winner == Some(Owner::OptionRead) && r_delivered {
        feedback.dodge_punish_grab = state
            .survival
            .spot_dodge
            .as_ref()
            .and_then(|s| s.follow_target())
            .map(|id| (state.delivery.raw_tick, id));
    }
    if winner == Some(Owner::GrabDodge)
        && selected.requested & MAPPER_ZR != 0
        && selected.stick.is_some_and(|s| s[1] < -0.5)
    {
        feedback.auto_dodge = state
            .survival
            .spot_dodge
            .as_ref()
            .and_then(|s| s.target())
            .map(|target| (state.delivery.raw_tick, target));
    }
    if winner == Some(Owner::OutOfShield) && state.survival.oos.shield_up_b_pending() && b_delivered
    {
        feedback.auto_up_special = state
            .survival
            .oos
            .target()
            .map(|target| (state.delivery.raw_tick, target, Owner::OutOfShield));
    } else if b_delivered {
        let target = match winner {
            Some(Owner::RollRead) => state
                .combat
                .rule_engine
                .as_ref()
                .filter(|e| e.direct_up_b())
                .and_then(|e| e.target()),
            Some(Owner::OptionRead) => state
                .survival
                .spot_dodge
                .as_ref()
                .filter(|s| s.direct_up_b())
                .and_then(|s| s.follow_target()),
            _ => None,
        };
        feedback.auto_up_special = target
            .zip(winner)
            .map(|(target, owner)| (state.delivery.raw_tick, target, owner));
    }
    modified
}
/// Finalizes the mapper overlay for the given output and preparation state, applying adjustments and recording delivery feedback.
pub(super) unsafe fn finish_mapper_overlay(
    output: *mut c_void,
    index: i32,
    session_ticket: SessionTicket,
    preparation: MapperPreparation,
) {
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
            saved.restore();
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
        let mapped = output.cast::<MappedInputs>();
        (*mapped).buttons = suppress_reserved_taunts((*mapped).buttons, reserved_dpad);
    }
    drop(state_guard);
    if restore.is_some() && !output.is_null() {
        record_mapped_delivery(output, index, session_ticket, publication, feedback);
    }
    if let Some(saved) = restore {
        saved.restore();
    }
}
