//! Physical controller restoration and a shared receipt queue for mapped,
//! unknown-output, and abandoned reports. Reaction receipts settle against their
//! original route; other feedback additionally requires the current snapshot.
use super::*;
use kirby_assist_core::shared::reliability::ExpectedAction;

/// A submitted grab can wait for native Catch even after its raw pulse ends.
#[derive(Clone, Copy)]
struct GrabDelivery {
    tick: i64,
    owner: Option<Owner>,
    target: Option<u32>,
    submitted: bool,
    eligible: bool,
}

#[derive(Clone, Copy, Default)]
struct SubmittedInput {
    buttons: u32,
    left: Option<[f32; 2]>,
    right: Option<[f32; 2]>,
}

impl SubmittedInput {
    fn delivered(self, mapped: &MappedInputs) -> bool {
        use kirby_assist_core::shared::native_input::*;
        let gameplay = MAPPED_ATTACK_HOLD_BITS | MAPPED_SPECIAL | MAPPED_CATCH
            | MAPPED_JUMP | MAPPED_JUMP_MINI | MAPPED_GUARD | MAPPED_GUARD_HOLD
            | MAPPED_TAUNT_UP | MAPPED_TAUNT_DOWN | MAPPED_TAUNT_SIDES;
        let moved = |requested: Option<[f32; 2]>, actual: [i8; 2]| {
            requested.is_some_and(|r| r.into_iter().zip(actual).any(|(wanted, got)| {
                wanted.is_finite() && wanted != 0. && got != 0
                    && wanted.signum() == (got as f32).signum()
            }))
        };
        self.buttons != 0 && mapped.buttons & gameplay != 0
            || moved(self.left, [mapped.left_x, mapped.left_y])
            || moved(self.right, [mapped.right_x, mapped.right_y])
    }
}

/// Describes what the final controller report can acknowledge after mapping.
#[derive(Clone, Copy, Default)]
pub(super) struct MapperDeliveryFeedback {
    /// Unreserved physical jump in the submitted report.
    pub(super) manual_jump: bool,
    tick: i64,
    receipts: kirby_assist_core::shared::native_input::ReceiptRequirements,
    grab_handoff: Option<GrabDelivery>,
    reaction_generation: Option<u64>,
    owner: Option<Owner>,
    report: SubmittedInput,
    /// Whether the native mapper applied a tech action.
    pub(super) tech_applied: bool,
}

/// Acknowledge automatic Grab and update the shared Catch handoff.
fn record_mapped_grabs(
    state: &mut State,
    mapped: &MappedInputs,
    auto_grab: Option<(i64, u32)>,
    grab_handoff: Option<GrabDelivery>,
) -> Option<bool> {
    if let Some((tick, target)) = auto_grab {
        state.survival.oos.acknowledge_mapped_grab(tick, target, mapped.buttons);
    }
    let receipt = grab_handoff?;
    let delivered = mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_CATCH != 0;
    state.combat.grab_handoff.mapped_for(
        receipt.tick, receipt.owner, receipt.target, receipt.submitted, delivered, receipt.eligible,
    );
    (receipt.submitted && receipt.eligible).then_some(delivered)
}
/// Records mapped up special inputs for the given state and mapped inputs, handling out-of-shield, Auto React, and spot dodge scenarios.
fn record_mapped_up_special(
    state: &mut State,
    mapped: &MappedInputs,
    request: Option<(i64, u32, Owner)>,
) -> Option<bool> {
    let (tick, target, owner) = request?;
    // Rejected packets spend delivery attempts but cannot arm a delayed
    // receipt. Confirmation requires final Special + Up.
    let delivered =
        kirby_assist_core::shared::native_input::mapped_up_special_delivered(mapped.buttons, mapped.left_y);
    match owner {
        Owner::OutOfShield => state.survival.oos.acknowledge_up_special(tick, target, delivered),
        Owner::AutoReact => state.combat.reactions.acknowledge_up_special(tick, target, delivered),
        Owner::OptionRead => state.survival.spot_dodge.acknowledge_up_special(tick, target, delivered),
        _ => return None,
    }
    Some(delivered)
}

fn record_mapped_delivery(
    state: &mut State,
    mapped: &MappedInputs,
    feedback: MapperDeliveryFeedback,
) -> Option<(ExpectedAction, bool)> {
    let guard = mapped.buttons
        & (kirby_assist_core::shared::native_input::MAPPED_GUARD
            | kirby_assist_core::shared::native_input::MAPPED_GUARD_HOLD)
        != 0;

    if feedback.owner == Some(Owner::Counter) && feedback.report.buttons & MAPPER_B != 0
        && mapped.buttons & kirby_assist_core::shared::native_input::MAPPED_SPECIAL != 0
        && mapped.left_y < -63
    {
        state.survival.counter_delivered = true;
    }
    if let Some(owner) = feedback.owner {
        if feedback.report.delivered(mapped) {
            state.delivery.action_owner.acknowledge_action(owner);
        }
    }
    let MapperDeliveryFeedback { tick, receipts, .. } = feedback;
    if receipts.spacing {
        state.combat.spacing.acknowledge(tick, mapped.buttons);
    }
    state.observe_manual_jump(feedback.manual_jump, mapped.buttons);
    let grab = record_mapped_grabs(
        state, mapped, receipts.grab_target.map(|target| (tick, target)), feedback.grab_handoff,
    );
    state.survival.oos.delivery_tick(tick);
    state.combat.reactions.delivery_tick(tick);
    let dodge_delivered = kirby_assist_core::shared::native_input::mapped_spot_dodge_delivered(
        mapped.buttons, mapped.left_x, mapped.left_y,
    );
    state.survival.spot_dodge.acknowledge_dodge(
        tick, dodge_delivered,
        receipts.dodge_punish_target.map(|target| (tick, target, mapped.buttons)),
        receipts.dodge_target.map(|target| (tick, target)),
    );
    let dodge = receipts.dodge_target.map(|_| dodge_delivered);
    let up_special = record_mapped_up_special(
        state, mapped, receipts.up_special.map(|(target, owner)| (tick, target, owner)),
    );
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
    state.delivery.last_mapped_stick = Some([mapped.left_x as f32 / 127., mapped.left_y as f32 / 127.]);
    // The trace consumes exactly the same delivery evidence as the policies.
    dodge.map(|ok| (ExpectedAction::SpotDodge, ok))
        .or_else(|| up_special.map(|ok| (ExpectedAction::UpSpecial, ok)))
        .or_else(|| grab.map(|ok| (ExpectedAction::Grab, ok)))
}

/// Records which automatic actions the final buttons must confirm, and
/// returns the button history after posture side-tilt aliasing.
pub(super) fn plan_delivery_feedback(
    state: &mut State,
    arbitration: &Arbitration,
    samples: &ToolSamples,
    manual: &ManualFrame,
    prep: &mut MapperPreparation,
) -> ButtonTrace {
    let Arbitration { winner, selected, receipts, grab_eligible, tech_press, .. } = *arbitration;
    let tilt_stick = samples.posture.right_stick.filter(|_| winner == Some(Owner::Posture));
    let feedback = &mut prep.feedback;
    let posture_side = tilt_stick.map(|right| right[0]).filter(|x| *x != 0.0);
    let vertical_tilt = tilt_stick.is_some_and(|right| right[1].abs() > right[0].abs());
    let modified = if vertical_tilt {
        state.combat.posture_side_aliases.apply_vertical(manual.buttons)
    } else if winner.is_none() || winner == Some(Owner::Posture) {
        state.combat.posture_side_aliases.apply(manual.buttons, posture_side)
    } else {
        state.combat.posture_side_aliases = Default::default();
        manual.buttons
    };
    let submitted = selected.requested & modified.held;
    let grab_delivered = submitted & kirby_assist_core::shared::native_input::SEQUENCE_GRAB_BUTTONS != 0;
    let b_delivered = submitted & kirby_assist_core::shared::native_input::MAPPER_B != 0;
    let tick = state.delivery.raw_tick;
    feedback.grab_handoff = Some(GrabDelivery {
        tick,
        owner: winner,
        target: arbitration.target,
        submitted: grab_delivered,
        eligible: grab_eligible,
    });
    feedback.manual_jump = manual.manual_jump();
    feedback.tech_applied = tech_press;
    feedback.tick = tick;
    feedback.receipts = receipts.with_raw_delivery(grab_delivered, b_delivered);
    feedback.owner = winner;
    feedback.report = SubmittedInput {
        buttons: submitted & kirby_assist_core::shared::native_input::GAMEPLAY_BUTTONS,
        left: selected.stick.map(|_| manual.stick),
        right: arbitration.metadata.right_stick,
    };
    if winner == Some(Owner::AutoReact) {
        feedback.reaction_generation = state.combat.reactions.policy_mut()
            .and_then(|engine| engine.prepare_delivery(tick));
    }
    modified
}
enum DeliveryOutcome {
    Abandoned,
    Unknown,
    Mapped(MappedInputs),
}

pub(in crate::live) struct DeliveryReceipt {
    index: i32,
    ticket: SessionTicket,
    publication: Option<MapperPublication>,
    snapshot: Option<kirby_assist_core::shared::observations::observation::SnapshotId>,
    outcome: DeliveryOutcome,
    feedback: MapperDeliveryFeedback,
    decision: Option<kirby_assist_core::shared::reliability::DecisionRecord>,
}

// Only the serialized mapper callback produces and drains receipts.
static PENDING: std::sync::Mutex<Option<DeliveryReceipt>> = std::sync::Mutex::new(None);

pub(super) type DeliverySlot = std::sync::MutexGuard<'static, Option<DeliveryReceipt>>;

pub(super) fn flush_delivery() -> Option<DeliverySlot> {
    State::drain_delivery(&PENDING, &STATE, |state, receipt| {
        // A frame callback can publish a newer snapshot while this receipt waits
        // for STATE. Its original report still consumed the matching acquisition.
        if receipt.publication.is_some_and(|published| {
            published.raw_tick == receipt.feedback.tick
                && published.matches_route(state, receipt.index, receipt.ticket)
        }) {
            if let Some(generation) = receipt.feedback.reaction_generation {
                if let Some(engine) = state.combat.reactions.policy_mut() {
                    let delivered = match &receipt.outcome {
                        DeliveryOutcome::Abandoned => None,
                        DeliveryOutcome::Unknown => Some(true),
                        DeliveryOutcome::Mapped(mapped) => Some(receipt.feedback.report.delivered(mapped)),
                    };
                    if let Some(delivered) = delivered {
                        engine.acknowledge_delivery(generation, receipt.feedback.tick, delivered);
                    } else {
                        engine.abandon_delivery(generation, receipt.feedback.tick);
                    }
                }
            }
        }
        if !runtime::mapper_output_current(state, receipt.index, receipt.ticket, receipt.publication)
            || state.delivery.evaluated_snapshot != receipt.snapshot
        {
            state.delivery.trace.skip(Rejection::SessionChanged);
            return;
        }
        let DeliveryOutcome::Mapped(mapped) = receipt.outcome else {
            state.delivery.trace.skip(match receipt.outcome {
                DeliveryOutcome::Abandoned => Rejection::ProposalsInvalidated,
                _ => Rejection::Unknown,
            });
            state.interrupt_report();
            return;
        };
        let expectation = record_mapped_delivery(state, &mapped, receipt.feedback);
        if let Some(mut record) = receipt.decision.filter(|r| {
            r.phase == ActionPhase::Submitted
                && state.delivery.trace.enabled()
        }) {
            state.delivery.trace.push(record);
            record.phase = ActionPhase::Mapped;
            record.observed = mapped.buttons;
            state.delivery.trace.push(record);
            if let Some((action, delivered)) = expectation {
                state.delivery.trace.expect(record, action, delivered);
            }
        }
    })
}

/// Queue a never-submitted report using the already reserved slot.
/// The next mapper poll drains it before evaluating any more proposals.
pub(super) fn abandon_mapper_overlay(
    index: i32,
    ticket: SessionTicket,
    preparation: &MapperPreparation,
    slot: DeliverySlot,
) {
    queue_delivery(index, ticket, preparation, DeliveryOutcome::Abandoned, slot);
}

fn queue_delivery(
    index: i32,
    ticket: SessionTicket,
    preparation: &MapperPreparation,
    outcome: DeliveryOutcome,
    mut slot: DeliverySlot,
) {
    if matches!(&outcome, DeliveryOutcome::Mapped(_)) || preparation.feedback.owner.is_some() {
        *slot = Some(DeliveryReceipt {
            index,
            ticket,
            publication: preparation.publication,
            snapshot: preparation.snapshot,
            outcome,
            feedback: preparation.feedback,
            decision: preparation.decision,
        });
    }
    drop(slot);
    drop(flush_delivery());
}

/// Restore physical memory before submitting a read-only copy for acknowledgment.
pub(super) unsafe fn finish_mapper_overlay(
    output: *const c_void,
    index: i32,
    session_ticket: SessionTicket,
    mut preparation: MapperPreparation,
    slot: DeliverySlot,
) {
    let Some(saved) = preparation.restore.take() else {
        return;
    };
    saved.restore();
    // The original mapper ran: missing output is not proof of non-delivery.
    // Resolve the receipt conservatively instead of retaining a pending fence.
    let outcome = if output.is_null() || !output.cast::<MappedInputs>().is_aligned() {
        DeliveryOutcome::Unknown
    } else {
        DeliveryOutcome::Mapped(controller::mapped_inputs(output))
    };
    queue_delivery(index, session_ticket, &preparation, outcome, slot);
}

#[cfg(test)]
mod tests {
    use super::*;
    use kirby_assist_core::shared::native_input::*;

    #[test]
    fn counter_receipt_requires_mapped_down_special() {
        let mut state = State::new();
        let feedback = MapperDeliveryFeedback {
            owner: Some(Owner::Counter),
            report: SubmittedInput { buttons: MAPPER_B, ..Default::default() },
            ..Default::default()
        };
        for (buttons, left_y, delivered) in [(MAPPED_SPECIAL, 100, false), (0, -100, false), (MAPPED_SPECIAL, -100, true)] {
            let mapped = MappedInputs { buttons, left_x: 0, left_y, right_x: 0, right_y: 0 };
            record_mapped_delivery(&mut state, &mapped, feedback);
            assert_eq!(state.survival.counter_delivered, delivered);
        }
    }

    #[test]
    fn reaction_delivery_counts_partial_movement_and_remapped_buttons_not_neutral_ownership() {
        let mut mapped = MappedInputs { buttons: 0, left_x: 0, left_y: 0, right_x: 0, right_y: 0 };
        let neutral =
            SubmittedInput { buttons: 0, left: Some([0.; 2]), right: Some([0.; 2]) };
        assert!(!neutral.delivered(&mapped));
        mapped.buttons = MAPPED_GUARD;
        assert!(!neutral.delivered(&mapped));
        assert!(SubmittedInput { buttons: MAPPER_A, ..neutral }.delivered(&mapped));
        mapped.buttons = 0;
        mapped.left_x = 1;
        let walk = SubmittedInput { left: Some([0.8, 0.]), ..neutral };
        assert!(walk.delivered(&mapped));
        mapped.left_x = -1;
        assert!(!walk.delivered(&mapped));
        mapped.right_y = -1;
        assert!(SubmittedInput { right: Some([0., -0.8]), ..neutral }.delivered(&mapped));
    }

    #[test]
    fn only_mapped_gameplay_protects_the_current_sequence() {
        use kirby_assist_core::assistance::controller::action_owner::Intent;
        let mut state = State::new();
        let tape = Intent::input_sequence(Owner::Ledge, MAPPER_A);
        state.delivery.action_owner.select(true, &[tape]);
        let mut feedback = MapperDeliveryFeedback { owner: Some(Owner::Ledge), ..Default::default() };
        let mut mapped = MappedInputs { buttons: MAPPED_ATTACK, left_x: 0, left_y: 0, right_x: 0, right_y: 0 };
        record_mapped_delivery(&mut state, &mapped, feedback);
        assert!(!state.delivery.action_owner.protected(Owner::Ledge));
        feedback.report.buttons = MAPPER_A;
        mapped.buttons = 0;
        record_mapped_delivery(&mut state, &mapped, feedback);
        assert!(!state.delivery.action_owner.protected(Owner::Ledge));
        mapped.buttons = MAPPED_ATTACK;
        record_mapped_delivery(&mut state, &mapped, feedback);
        assert!(state.delivery.action_owner.protected(Owner::Ledge));
        state.delivery.action_owner.release(Owner::Ledge);
        state.delivery.action_owner.select(true, &[Intent::input_sequence(Owner::Trip, MAPPER_A)]);
        record_mapped_delivery(&mut state, &mapped, feedback);
        assert!(!state.delivery.action_owner.protected(Owner::Trip));
    }

    #[test]
    fn held_mapped_guard_does_not_restart_the_human_tech_lockout() {
        use kirby_assist_core::assistance::survival::tech_input::{TechContext, TechInput};
        let mut state = State::new();
        let mut tech = TechInput::default();
        let mut context = TechContext {
            object: 7, status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
            motion: 1, frame: 0., rate: 1., stopped: false, remaining_stop: 0,
            contact_in: None, input_delay: 0., previous_guard: false, prepare_guard: false,
        };
        tech.sample(true, true, 28, context);
        state.survival.tech_input = Some(tech);
        let mut mapped = MappedInputs { buttons: MAPPED_GUARD, left_x: 0, left_y: 0, right_x: 0, right_y: 0 };
        record_mapped_delivery(&mut state, &mapped, Default::default());
        let first = state.survival.tech_input.as_ref().unwrap().cooldown_remaining();
        assert!(first > 0.);
        context.frame = 1.;
        state.survival.tech_input.as_mut().unwrap().sample(true, true, 28, context);
        let advanced = state.survival.tech_input.as_ref().unwrap().cooldown_remaining();
        assert!(advanced < first);
        mapped.buttons = MAPPED_GUARD_HOLD;
        record_mapped_delivery(&mut state, &mapped, Default::default());
        assert_eq!(state.survival.tech_input.as_ref().unwrap().cooldown_remaining(), advanced);
        mapped.buttons = 0;
        record_mapped_delivery(&mut state, &mapped, Default::default());
        mapped.buttons = MAPPED_GUARD;
        record_mapped_delivery(&mut state, &mapped, Default::default());
        assert_eq!(state.survival.tech_input.as_ref().unwrap().cooldown_remaining(), first);
    }

    #[test]
    fn mapped_receipts_require_the_distinct_native_action() {
        let mut state = State::new();
        let mut mapped = MappedInputs { buttons: MAPPED_SPECIAL, left_x: 0, left_y: -127,
            right_x: 0, right_y: 0 };
        let feedback = MapperDeliveryFeedback {
            tick: 5,
            receipts: ReceiptRequirements { up_special: Some((7, Owner::OutOfShield)), ..Default::default() },
            ..Default::default()
        };
        assert_eq!(record_mapped_delivery(&mut state, &mapped, feedback),
            Some((ExpectedAction::UpSpecial, false)));
        mapped.left_y = 127;
        assert_eq!(record_mapped_delivery(&mut state, &mapped, feedback),
            Some((ExpectedAction::UpSpecial, true)));
        for owner in [Owner::AutoReact, Owner::OptionRead] {
            assert_eq!(record_mapped_up_special(&mut state, &mapped, Some((5, 7, owner))), Some(true));
        }
        assert_eq!(record_mapped_up_special(&mut state, &mapped, Some((5, 7, Owner::Spacing))), None);
        let grab = MapperDeliveryFeedback {
            grab_handoff: Some(GrabDelivery { tick: 5, owner: Some(Owner::OutOfShield),
                target: Some(7), submitted: true, eligible: true }),
            ..Default::default()
        };
        assert_eq!(record_mapped_delivery(&mut state, &mapped, grab), Some((ExpectedAction::Grab, false)));
        mapped.buttons = MAPPED_CATCH;
        assert_eq!(record_mapped_delivery(&mut state, &mapped, grab), Some((ExpectedAction::Grab, true)));
    }
}
