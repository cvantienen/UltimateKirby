//! Freshness gates, mode intents, and final exclusive owner arbitration.
use super::*;
use kirby_assist_core::assistance::controller::action_owner::MovementProposals;

/// Freshness and scope gates, computed once per poll.
/// Carries validated input freshness, action scope, and native grab state.
#[derive(Clone, Copy)]
pub(super) struct PollGate {
    /// Canonical policy button mask after menu consumption.
    pub(super) policy_buttons: u32,
    /// Whether this poll's action request passed freshness checks.
    pub(super) fresh: bool,
    /// Whether the local fighter and scene allow manual assistance.
    pub(super) manual_scope: bool,
    /// Whether the native status represents an active grab.
    pub(super) native_grab: bool,
    /// Fresh auto-mash stick proposal, if active.
    pub(super) mash_stick: Option<[f32; 2]>,
}

/// Outcome of owner arbitration for one poll.
/// Carries the arbitration winner, selected output, and input takeover facts.
pub(super) struct Arbitration {
    /// Owner selected for this poll, if any helper won.
    pub(super) winner: Option<Owner>,
    pub(super) target: Option<u32>,
    pub(super) proposed: u16,
    pub(super) rejection: Option<kirby_assist_core::shared::reliability::Rejection>,
    pub(super) blocked: u16,
    pub(super) grab_blocked: u16,
    /// Controller output selected for the winning owner.
    pub(super) selected: ControllerOutput,
    pub(super) metadata: kirby_assist_core::shared::native_input::ProposalMetadata,
    pub(super) receipts: kirby_assist_core::shared::native_input::ReceiptRequirements,
    /// Native situation used for owner and delivery decisions.
    pub(super) situation: i32,
    pub(super) grab_eligible: bool,
    /// Whether the current native-mapped tech press should be confirmed.
    pub(super) tech_press: bool,
    /// Neutralise a physical C-stick when the selected input owns it.
    pub(super) neutralize_right_stick: bool,
}

/// A dodge and its follow-up share a packet. A blocked dodge must never
/// fall through to the follow-up just because the mapper rejected its press.
fn dodge_owner(state: &State, context: Option<ManualContext>) -> Option<Owner> {
    use kirby_assist_core::fighters::native_states::{situation, GUARD_DAMAGE};
    use kirby_assist_core::assistance::spot_dodge::ground_status;
    let dodge = &state.survival.spot_dodge;
    let policy = dodge.policy()?;
    let output = dodge.output();
    if policy.target().is_none() {
        return (output.owned != 0 || policy.punish_pending()).then_some(Owner::OptionRead);
    }
    let context = context?;
    // GUARD_DAMAGE was checked for zero stun and CONT_ESCAPE on this snapshot.
    (output.owned != 0
        && context.situation == situation::GROUND
        && (ground_status(context.status) || context.status == GUARD_DAMAGE)
        && (output.requested == 0 || !context.stopped))
        .then_some(Owner::GrabDodge)
}

fn mapper_action_intents(state: &mut State, gate: &PollGate, samples: &ToolSamples) -> [Intent; 14] {
    let dodge = dodge_owner(state, samples.manual_context);
    let ledge = state.combat.ledge.policy();
    let spacing = state.combat.spacing.output();

    // Physical input pauses movement, never a ready reaction. A lingering
    // shield may hand back control once the incoming threat has passed.
    let manual_action = state.combat.manual_jump_fence.pending() || samples.posture.manual_tilt
        || state.delivery.action_owner.physical_inputs().movement_override(gate.policy_buttons);
    let guarding = state.survival.guard.guarding()
        && (!manual_action || state.delivery.action_owner.rules().guard_threat);
    let turbo_active = samples.turbo_stick.is_some() && !manual_action;
    let modes = state.held_modes();
    let spacing_active = modes.spacing_active;
    let counter = modes.counter_watch;
    state.delivery.action_owner.set_counter_watch(counter);
    let [ledge_intent, spacing_intent] = state.delivery.action_owner.movement_intents(MovementProposals {
        eligible: gate.fresh && gate.manual_scope,
        ledge_active: state.combat.ledge_active,
        ledge_pending: ledge.is_some_and(LedgeTrap::file_timeline_active),
        ledge_observing: ledge.map(LedgeTrap::needs_response_observation),
        ledge: state.combat.ledge.output(),
        spacing_held: spacing_active,
        spacing_committed: spacing.controller.owned & MAPPER_A != 0,
        spacing_requested: kirby_assist_core::assistance::controller::action_owner::ActionOwnership::spacing_requested(manual_action, spacing),
        auto_guarding: guarding,
        out_of_shield_owns_buttons: state.survival.oos.output().owned != 0,
        turbo_active,
    });
    [
        // An outstanding receipt reserves the neutral wait between pulses.
        Intent {
            owner: Owner::OutOfShield,
            present: state.survival.oos.policy().reserves_input(state.survival.oos.output()),
            committed: !state.survival.oos.passive_guard(),
        },
        Intent::passive(
            Owner::Safety,
            state.survival.tech_output.press
                || state.survival.tech_output.owns_guard
                || gate.mash_stick.is_some()
                || samples.damage.damage_stick.is_some(),
        ),
        Intent::input_sequence(Owner::Trip, state.combat.kirby.trip_output.owned),
        Intent::input_sequence(Owner::Fair, state.combat.kirby.fair_output.owned),
        Intent::input_sequence(Owner::Trump, state.combat.trump.output().owned),
        Intent::passive(Owner::Counter, counter && state.survival.counter_press
            && !state.survival.counter_delivered),
        spacing_intent,
        ledge_intent,
        Intent::committed(Owner::AutoReact, state.combat.reactions.reserves_input()),
        Intent::committed(Owner::GrabDodge, dodge == Some(Owner::GrabDodge)),
        Intent::committed(Owner::OptionRead, dodge == Some(Owner::OptionRead)),
        Intent::passive(Owner::Defense, guarding),
        Intent::passive(Owner::Turbo, turbo_active || (!manual_action && samples.pivot_stick.is_some())),
        Intent::passive(
            Owner::Posture,
            samples.posture.output.stick.is_some() || samples.posture.output.owned != 0,
        ),
    ]
}

/// A single snapshot of the selected policy, before competing scripts are cancelled.
#[derive(Default)]
struct OwnerProposal {
    output: ControllerOutput,
    metadata: kirby_assist_core::shared::native_input::ProposalMetadata,
    receipts: kirby_assist_core::shared::native_input::ReceiptRequirements,
    target: Option<u32>,
}

fn owner_proposal(state: &State, winner: Option<Owner>, posture: ControllerOutput) -> OwnerProposal {
    let mut proposal = OwnerProposal::default();
    let metadata = &mut proposal.metadata;
    let receipts = &mut proposal.receipts;
    proposal.output = match winner {
        Some(Owner::Trip) => state.combat.kirby.trip_output,
        Some(Owner::Fair) => state.combat.kirby.fair_output,
        Some(Owner::Trump) => state.combat.trump.output(),
        Some(Owner::Spacing) => {
            let spacing = state.combat.spacing.output();
            metadata.right_stick = (spacing.controller.owned & MAPPER_A != 0).then_some(spacing.right_stick);
            metadata.walking = !spacing.attack && spacing.controller.stick.is_some_and(|s| s[0] != 0.);
            receipts.spacing = true;
            spacing.controller
        }
        Some(Owner::OutOfShield) => {
            let shield = state.survival.oos.policy();
            let output = state.survival.oos.output();
            metadata.right_stick = shield.right_stick();
            metadata.right_stick_active = output.owned != 0;
            metadata.walking = shield.walking();
            receipts.grab_target = shield.target();
            if shield.shield_up_b_pending() {
                receipts.up_special = receipts.grab_target.map(|id| (id, Owner::OutOfShield));
            }
            proposal.target = receipts.grab_target;
            output
        }
        Some(Owner::Posture) => posture,
        Some(Owner::Ledge) => {
            if let Some(ledge) = state.combat.ledge.policy() {
                metadata.right_stick = ledge.requested_right_stick();
                metadata.walking = ledge.requested_walk_stick().is_some();
                proposal.target = ledge.target();
            }
            state.combat.ledge.output()
        }
        Some(Owner::Counter) => {
            proposal.target = state.survival.counter_source;
            ControllerOutput {
                requested: MAPPER_B, owned: MAPPER_B, stick: Some([0., -1.]), ..ControllerOutput::NONE
            }
        }
        Some(Owner::Defense) => {
            metadata.right_stick = Some([0.; 2]);
            state.survival.guard.output()
        }
        Some(Owner::AutoReact) => {
            if let Some(rule) = state.combat.reactions.policy() {
                metadata.right_stick = rule.right_stick();
                metadata.walking = rule.walking();
                proposal.target = rule.target();
                if rule.direct_up_b() {
                    receipts.up_special = proposal.target.map(|id| (id, Owner::AutoReact));
                }
            }
            state.combat.reactions.output()
        }
        Some(Owner::GrabDodge) => {
            proposal.target = state.survival.spot_dodge.policy().and_then(|s| s.target());
            receipts.dodge_target = proposal.target;
            state.survival.spot_dodge.output()
        }
        Some(Owner::OptionRead) => {
            if let Some(spot) = state.survival.spot_dodge.policy() {
                metadata.right_stick = spot.right_stick();
                metadata.walking = spot.walking();
                receipts.dodge_punish_target = spot.follow_target();
                if spot.direct_up_b() {
                    receipts.up_special = receipts.dodge_punish_target.map(|id| (id, Owner::OptionRead));
                }
                proposal.target = receipts.dodge_punish_target;
            }
            state.survival.spot_dodge.output()
        }
        None | Some(Owner::Safety | Owner::Turbo) => ControllerOutput::default(),
    };
    proposal
}

impl OwnerProposal {
    fn grounded_output(&self, situation: i32) -> ControllerOutput {
        if situation == kirby_assist_core::fighters::native_states::situation::GROUND {
            kirby_assist_core::assistance::grab_handoff::GrabHandoff::grab_packet(self.output)
        } else {
            self.output
        }
    }

    /// Receipt predicates use the final exclusive packet, not the policy's partial mask.
    fn delivered_receipts(&self, selected: ControllerOutput)
        -> kirby_assist_core::shared::native_input::ReceiptRequirements
    {
        let mut receipts = self.receipts;
        receipts.spacing &= selected.owned & MAPPER_A != 0;
        receipts.dodge_target = receipts.dodge_target.filter(|_| {
            selected.requested & MAPPER_ZR != 0 && selected.stick.is_some_and(|s| s[1] < -0.5)
        });
        receipts
    }
}

pub(super) fn selected_owner_right_stick(
    metadata: kirby_assist_core::shared::native_input::ProposalMetadata,
    selected: ControllerOutput,
    situation: i32,
) -> Option<[f32; 2]> {
    kirby_assist_core::shared::native_input::grounded_grab_requested(selected.requested, situation)
        .then_some([0.; 2])
        .or(metadata.right_stick)
}

/// Computes canonical button state, request freshness, route scope, and grab gates.
pub(super) fn poll_gate(state: &State, frame: &OverlayFrame) -> PollGate {
    let OverlayFrame { index, config, physical, .. } = *frame;
    // Recreate the canonical policy view in this lock scope.
    // The earlier copy configures observation/menu state, but
    // is intentionally scoped to that mapper-state update.
    let policy_buttons = config.control_layout.policy_buttons(physical.held);
    let policy_buttons = state
        .presentation
        .settings_menu
        .as_ref()
        .map_or(policy_buttons, |m| m.gameplay_buttons());
    let now = Instant::now();
    let fresh = kirby_assist_core::shared::observations::observation::input_update_current(
        state.delivery.evaluated_tick,
        state.delivery.raw_tick,
    ) && state.delivery.evaluated_snapshot.is_some_and(|id| {
        game::with_current(|sample, _| {
            Some(id.local) == state.session_route.associated_object
                && sample.identity() == id && sample.changing==0
        }) == Some(true)
    }) && state
        .delivery
        .request_seen
        .is_some_and(|seen| now.checked_duration_since(seen).is_some_and(|age| age < REQUEST_LIFETIME));
    let manual_scope = state.combat.manual_context.is_some()
        && local_route_current(state, index)
        && state.session_route.associated_object == state.session_route.observed_object
        && physical.held & MAPPER_PLUS == 0;
    let native_grab = state.combat.manual_context.is_some_and(|c| {
        kirby_assist_core::assistance::controller::action_owner::native_grab_active(c.status)
    });
    let auto_mash = state.auto_mash_enabled(config.controls.auto_mash);
    let mash_stick = if fresh && auto_mash {
        state.delivery.mash_stick
    } else {
        None
    };
    PollGate { policy_buttons, fresh, manual_scope, native_grab, mash_stick }
}

fn release_before_press(state: &mut State, winner: Option<Owner>, requested: u32) -> bool {
    use kirby_assist_core::shared::native_input::{SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};
    let Some(overlay) = state.delivery.manual_overlay.as_ref() else { return false };
    let needs_release = overlay.needs_release(winner, requested);
    let requested_press_buttons = requested & (MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS | SEQUENCE_JUMP_BUTTONS);
    // Advance the owner's deferral state even when the overlay already needs a release.
    let deferred = overlay.held_before(winner, requested_press_buttons)
        && match winner {
            Some(Owner::AutoReact) => state.combat.reactions.defer_initial_press(),
            Some(Owner::OutOfShield) => state.survival.oos.defer_initial_press(),
            Some(Owner::OptionRead) => state.survival.spot_dodge.defer_initial_press(),
            _ => false,
        };
    needs_release || deferred
}

/// Selects the owner and proposed input. Delivery feedback uses the final
/// report after manual input and layout rules have been applied.
pub(super) fn arbitrate_owner(
    state: &mut State,
    gate: &PollGate,
    samples: &ToolSamples,
) -> Arbitration {
    let PollGate { fresh, manual_scope, native_grab, mash_stick, .. } = *gate;
    let manual_context = samples.manual_context;
    let DamageStickSample { di_stick, sdi_stick, .. } = samples.damage;
    let mut intents = mapper_action_intents(state, gate, samples);
    let eligible = fresh && manual_scope && !native_grab;
    let handoff_status = manual_context.map_or(-1, |c| c.status);
    let handoff_situation = manual_context
        .map_or(kirby_assist_core::fighters::native_states::situation::UNAVAILABLE, |c| c.situation);
    let proposed_mask = intents.iter().filter(|intent| intent.present)
        .fold(0u16, |mask, intent| mask | (1 << intent.owner as u8));
    // Auto Grab checks shield at acquisition. Authored grabs share only
    // the delivery and pending-Catch protections here.
    // Reject a forbidden throw-producing step before ranking. A safe guard
    // can still win this report instead of losing to a discarded packet.
    let mut grab_blocked = 0;
    if eligible && state.combat.grab_handoff.pending() {
        grab_blocked = state.combat.grab_handoff.restrict(&mut intents);
        for intent in intents.iter_mut().filter(|i| i.present && i.owner != Owner::Safety) {
            let owner = Some(intent.owner);
            let proposal = owner_proposal(state, owner, samples.posture.output);
            let output = proposal.grounded_output(handoff_situation);
            let right = selected_owner_right_stick(proposal.metadata, output, handoff_situation);
            if !state.combat.grab_handoff.permits(owner, output, right) {
                grab_blocked |= 1 << intent.owner as u8;
                intent.present = false;
                state.cancel_rejected_sequence(intent.owner);
            }
        }
    }
    let (winner, eligible_mask) =
        state.delivery.action_owner.select_with_mask(eligible, &intents);
    use kirby_assist_core::shared::reliability::Rejection;
    let rejection = if winner.is_some() || proposed_mask == 0 {
        None
    } else if native_grab {
        Some(Rejection::Interrupted)
    } else if state.combat.grab_handoff.pending() {
        Some(Rejection::GrabWait)
    } else {
        Some(Rejection::Ownership)
    };
    let mut proposal = owner_proposal(state, winner, samples.posture.output);
    let mut selected = proposal.grounded_output(handoff_situation);
    // A mapped cancel can still be queued online. An exclusive neutral
    // receipt would release the player's shield before native startup.
    if winner == Some(Owner::OutOfShield) && selected == ControllerOutput::NONE
        && handoff_situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::assistance::out_of_shield::shielding(handoff_status)
        && (state.survival.oos.policy().grab_delivery_pending()
            || state.survival.oos.policy().up_b_receipt_pending())
    {
        selected.requested = MAPPER_ZR;
        proposal.metadata = Default::default();
    }
    // Discard the undelivered proposal so even one-frame actions start in full.
    if release_before_press(state, winner, selected.requested) {
        if let Some(owner) = winner {
            state.delivery.trace.note_wait(owner, "releasing held button");
        }
        selected = selected.release_press();
        proposal.metadata = Default::default();
        proposal.receipts = Default::default();
    }
    let mut selected_tech = None;
    if winner == Some(Owner::Safety) {
        (selected, selected_tech) =
            kirby_assist_core::assistance::controller::action_owner::safety_output_with_deadline(
                state.survival.tech_output,
                mash_stick,
                di_stick,
                sdi_stick,
                state.survival.tech_input.as_ref().is_some_and(TechInput::urgent_press),
            );
    }
    // A winning response owns this report even when it has no multi-poll
    // reservation. Only posture and manual pivot deliberately blend inputs.
    let held_turbo = winner == Some(Owner::Turbo) && samples.turbo_stick.is_some();
    if winner == Some(Owner::Safety) && selected_tech.is_none() && mash_stick.is_none()
        && state.presentation.settings_menu.as_ref().is_some_and(|m| m.safety_jump_pressed())
    {
        selected.requested |= kirby_assist_core::shared::native_input::MAPPER_X;
    }
    if held_turbo || winner == Some(Owner::Spacing) {
        proposal.metadata.right_stick.get_or_insert([0.; 2]);
    }
    if held_turbo {
        selected.stick = samples.turbo_stick;
        proposal.metadata.walking = true;
    }
    // Respect the explicit additive tech setting. The policy requests a
    // shield press but has no permission to suppress the player's buttons.
    let additive_tech = selected_tech.is_some_and(|tech| !tech.owns_guard);
    if !additive_tech {
        selected =
            kirby_assist_core::assistance::controller::action_owner::winning_output(winner, held_turbo, selected);
    }
    let neutralize_right_stick = !additive_tech
        && kirby_assist_core::assistance::move_input::blocks_physical_c_stick(selected.owned);
    let receipts = proposal.delivered_receipts(selected);
    Arbitration {
        winner,
        target: proposal.target,
        proposed: proposed_mask,
        grab_blocked,
        blocked: proposed_mask & !eligible_mask,
        rejection,
        selected,
        metadata: proposal.metadata,
        receipts,
        situation: handoff_situation,
        grab_eligible: eligible
            && kirby_assist_core::assistance::grab_handoff::GrabHandoff::can_queue(
                handoff_status,
                handoff_situation,
            ),
        tech_press: selected_tech.is_some_and(|t| t.press),
        neutralize_right_stick,
    }
}

/// The left-stick packet the winning owner supplies.
pub(super) fn winner_left_stick(arbitration: &Arbitration, samples: &ToolSamples) -> Option<[f32; 2]> {
    let Arbitration { winner, selected, .. } = *arbitration;
    match winner {
        Some(Owner::Turbo) => samples.turbo_stick.or(samples.pivot_stick),
        _ => selected.stick,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::shared::native_input::{ReceiptRequirements, MAPPER_R};

    fn samples() -> ToolSamples {
        ToolSamples {
            turbo_stick: None,
            pivot_stick: None,
            manual_context: Some(ManualContext {
                status: status::WAIT, situation: situation::GROUND,
                motion: 1, frame: 1., rate: 1., stopped: false, facing: 1.,
            }),
            posture: Default::default(),
            damage: DamageStickSample { di_stick: None, sdi_stick: None, damage_stick: None },
        }
    }

    fn gate() -> PollGate {
        PollGate { policy_buttons: 0, fresh: true, manual_scope: true, native_grab: false, mash_stick: None }
    }

    #[test]
    fn a_blocked_dodge_never_becomes_a_punish_packet() {
        use kirby_assist_core::assistance::spot_dodge::{Context, Target};
        let mut state = State::new();
        let mut context = samples().manual_context.unwrap();
        let own = Context {
            object: 7, status: context.status, situation: context.situation, motion: 1,
            frame: 4., rate: 1., stopped: false, can_spot_dodge: true,
            position: [0.; 2], velocity: [0.; 2],
        };
        let grab = Target {
            id: 2, status: status::CATCH, motion: 2, frame: 2., rate: 1.,
            position: [10., 0.], velocity: [0.; 2], facing: -1., first: 6, last: 7,
            forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(4.),
        };
        state.survival.spot_dodge.evaluate(|policy| policy.sample(true, own, [Some(grab)]));
        assert_eq!(dodge_owner(&state, Some(context)), Some(Owner::GrabDodge));
        let manual = PollGate { policy_buttons: MAPPER_A | MAPPER_R |
            kirby_assist_core::shared::native_input::MAPPER_X, ..gate() };
        let dodge = arbitrate_owner(&mut state, &manual, &samples());
        assert_eq!(dodge.winner, Some(Owner::GrabDodge));
        assert_eq!(dodge.selected.requested, MAPPER_ZR);
        assert!(dodge.neutralize_right_stick);
        assert_eq!(dodge_owner(&state, None), None);
        context.stopped = true;
        assert_eq!(dodge_owner(&state, Some(context)), None);
        context.stopped = false;
        context.situation = situation::AIR;
        assert_eq!(dodge_owner(&state, Some(context)), None);
    }

    #[test]
    fn manual_grab_during_confirmed_dodge_cannot_cancel_the_followup() {
        use kirby_assist_core::assistance::spot_dodge::{Context, Target, GrabForecast};
        let mut state = State::new();
        let own = Context { object: 7, status: status::WAIT, situation: situation::GROUND,
            motion: 1, frame: 1., rate: 1., stopped: false, can_spot_dodge: true,
            position: [0.; 2], velocity: [0.; 2] };
        let grab = Target { id: 2, status: status::CATCH, motion: 2, frame: 3., rate: 1.,
            position: [8., 0.], velocity: [0.; 2], facing: -1., first: 6, last: 7,
            forecast: GrabForecast::Contact(3.) };
        state.survival.spot_dodge.evaluate(|spot| {
            spot.sample(true, own, [Some(grab)]);
            spot.mapped_dodge(1, grab.id);
            spot.sample(true, Context { status: status::ESCAPE, ..own }, [None])
        });
        assert!(state.survival.spot_dodge.policy().unwrap().punish_pending());
        let mut controls = samples();
        controls.manual_context.as_mut().unwrap().status = status::ESCAPE;
        let physical = PollGate { policy_buttons: MAPPER_R, ..gate() };
        let result = arbitrate_owner(&mut state, &physical, &controls);
        assert_eq!(result.winner, Some(Owner::OptionRead));
        assert_ne!(result.selected.owned & MAPPER_R, 0);
        assert_eq!(result.selected.requested & MAPPER_R, 0);
        state.cancel_non_owner(result.winner);
        assert!(state.survival.spot_dodge.policy().unwrap().punish_pending());
    }

    #[test]
    fn immediate_guard_takes_the_whole_report_but_an_idle_tail_yields() {
        use kirby_assist_core::shared::native_input::{MAPPER_X, MAPPER_ZL, fully_owned};
        for button in [MAPPER_X, MAPPER_ZL, MAPPER_A, MAPPER_B, MAPPER_R] {
            let mut state = State::new();
            state.survival.guard.evaluate(|_| ControllerOutput {
                requested: MAPPER_ZR, owned: MAPPER_ZR, ..ControllerOutput::NONE
            });
            state.delivery.action_owner.set_guard_threat(true);
            let gate = PollGate { policy_buttons: button, ..gate() };
            let result = arbitrate_owner(&mut state, &gate, &samples());
            assert_eq!(result.winner, Some(Owner::Defense));
            assert!(fully_owned(result.selected.owned));
            assert_eq!(result.selected.requested, MAPPER_ZR);
            assert_eq!(result.selected.stick, Some([0.; 2]));
            assert!(result.neutralize_right_stick);
            state.delivery.action_owner.set_guard_threat(false);
            let result = arbitrate_owner(&mut state, &gate, &samples());
            assert_eq!(result.winner, None);
            assert_eq!(result.selected.owned, 0);
        }
    }

    #[test]
    fn grounded_grab_sanitizes_only_the_selected_packet() {
        let mut state = State::new();
        state.combat.kirby.trip_output = ControllerOutput {
            requested: MAPPER_R | MAPPER_B, owned: MAPPER_R | MAPPER_B,
            stick: Some([0.7, 1.]), native_short_hop: true, ..Default::default()
        };
        let original = state.combat.kirby.trip_output;
        let ground = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(ground.winner, Some(Owner::Trip));
        assert_eq!(ground.selected.requested, MAPPER_R);
        assert_eq!(ground.selected.stick, Some([0.7, 0.]));
        assert!(!ground.selected.native_short_hop);
        assert_eq!(selected_owner_right_stick(ground.metadata, ground.selected, situation::GROUND), Some([0.; 2]));
        assert_eq!(state.combat.kirby.trip_output, original);
        let mut air = samples();
        air.manual_context.as_mut().unwrap().situation = situation::AIR;
        let air = arbitrate_owner(&mut state, &gate(), &air);
        assert_eq!(air.selected.requested, original.requested);
        assert_eq!(air.selected.stick, original.stick);
        assert!(air.selected.native_short_hop);
    }

    #[test]
    fn held_turbo_pauses_for_physical_actions_and_yields_to_a_committed_tape() {
        use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_X};
        let mut state = State::new();
        let mut samples = samples();
        samples.turbo_stick = Some([1., 0.]);
        assert_eq!(arbitrate_owner(&mut state, &gate(), &samples).winner, Some(Owner::Turbo));
        for physical in [MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_R, MAPPER_ZR] {
            let mut gate = gate();
            gate.policy_buttons = physical;
            state.delivery.action_owner.observe_manual(physical, [-1., 1., 1., -1.]);
            let held = arbitrate_owner(&mut state, &gate, &samples);
            assert_eq!(held.winner, None);
            assert_eq!(held.selected.owned, 0);
        }
        state.delivery.action_owner.observe_manual(0, [0.; 4]);
        assert_eq!(arbitrate_owner(&mut state, &gate(), &samples).winner, Some(Owner::Turbo));
        state.combat.kirby.trip_output =
            ControllerOutput { requested: MAPPER_B, owned: MAPPER_B, ..Default::default() };
        let mut gate = gate();
        gate.policy_buttons = MAPPER_X;
        state.delivery.action_owner.observe_manual(MAPPER_X, [0.; 4]);
        let committed = arbitrate_owner(&mut state, &gate, &samples);
        assert_eq!(committed.winner, Some(Owner::Trip));
        assert_eq!(committed.selected.requested, MAPPER_B);
    }

    #[test]
    fn held_turbo_yields_the_report_to_manual_buttons_and_pivot_remains_partial() {
        use kirby_assist_core::manual_controls::ManualOverlay;
        use kirby_assist_core::shared::native_input::{MAPPER_X, MAPPER_LEFT_STICK_LEFT, MAPPER_RIGHT_STICK_UP};
        let mut state = State::new();
        let mut samples = samples();
        samples.turbo_stick = Some([0.3, -1.]);
        let physical = MAPPER_A | MAPPER_B | MAPPER_R | MAPPER_X
            | MAPPER_LEFT_STICK_LEFT | MAPPER_RIGHT_STICK_UP;
        let mut gate = gate();
        gate.policy_buttons = physical;
        state.delivery.action_owner.observe_manual(physical, [-1., 1., 0., 1.]);
        let held = arbitrate_owner(&mut state, &gate, &samples);
        let request = super::super::overlay::compose_native_request(
            &gate, &samples, &held, &MapperPreparation::default(),
        );
        let report = ManualOverlay::default().apply_for_owner(
            held.winner, ButtonTrace { held: physical, ..Default::default() },
            [-1., 1.], 0, request.output,
        );
        assert_eq!(report.stick, [-1., 1.]);
        assert_eq!(report.buttons.held, physical);
        assert_eq!(held.metadata.right_stick, None);
        samples.turbo_stick = None;
        samples.pivot_stick = Some([0.3, 0.]);
        assert_eq!(arbitrate_owner(&mut state, &gate, &samples).winner, None);
        gate.policy_buttons = 0;
        state.delivery.action_owner.observe_manual(0, [0.; 4]);
        let pivot = arbitrate_owner(&mut state, &gate, &samples);
        assert_eq!(pivot.winner, Some(Owner::Turbo));
        assert!(!kirby_assist_core::shared::native_input::fully_owned(pivot.selected.owned));
    }

    #[test]
    fn held_turbo_yields_to_safety_and_invalid_native_scope() {
        let mut state = State::new();
        let mut samples = samples();
        samples.turbo_stick = Some([0., -1.]);
        let mut gate = gate();
        gate.mash_stick = Some([-1., 0.]);
        let safety = arbitrate_owner(&mut state, &gate, &samples);
        assert_eq!(safety.winner, Some(Owner::Safety));
        assert_eq!(safety.selected.stick, gate.mash_stick);
        gate.mash_stick = None;
        for (fresh, manual_scope, native_grab) in [(false, true, false), (true, false, false), (true, true, true)] {
            gate.fresh = fresh;
            gate.manual_scope = manual_scope;
            gate.native_grab = native_grab;
            let rejected = arbitrate_owner(&mut state, &gate, &samples);
            assert_eq!(rejected.winner, None);
            assert_eq!(rejected.selected, ControllerOutput::default());
        }
    }

    #[test]
    fn invalid_scope_and_native_grab_clear_the_entire_selected_proposal() {
        for (fresh, manual_scope, native_grab) in [(false, true, false), (true, false, false), (true, true, true)] {
            let mut state = State::new();
            state.combat.kirby.trip_output =
                ControllerOutput { requested: MAPPER_B, owned: MAPPER_B, ..Default::default() };
            let mut gate = gate();
            assert_eq!(arbitrate_owner(&mut state, &gate, &samples()).winner, Some(Owner::Trip));
            gate.fresh = fresh;
            gate.manual_scope = manual_scope;
            gate.native_grab = native_grab;
            let rejected = arbitrate_owner(&mut state, &gate, &samples());
            assert_eq!(rejected.winner, None);
            assert_eq!(rejected.selected, ControllerOutput::default());
            assert_eq!(rejected.metadata, Default::default());
            assert_eq!(rejected.receipts, ReceiptRequirements::default());
            assert_eq!(rejected.target, None);
            assert_eq!(state.delivery.action_owner.current_owner(), None);
            assert_ne!(rejected.blocked & (1 << Owner::Trip as u8), 0);
        }
    }

    #[test]
    fn pending_grab_rejects_the_same_scripts_special_and_clears_its_snapshot() {
        let mut state = State::new();
        state.combat.kirby.trip_output =
            ControllerOutput { requested: MAPPER_B, owned: MAPPER_B, ..Default::default() };
        state.combat.grab_handoff.mapped(1, Some(Owner::Trip), true, true, true);
        let rejected = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(rejected.winner, None);
        assert_eq!(rejected.rejection, Some(kirby_assist_core::shared::reliability::Rejection::GrabWait));
        assert_eq!(rejected.selected, ControllerOutput::default());
        assert_eq!(rejected.metadata, Default::default());
        assert_eq!(rejected.receipts, ReceiptRequirements::default());
        assert_eq!(rejected.target, None);
        assert_eq!(state.combat.kirby.trip_output, ControllerOutput::default());
        assert!(state.combat.grab_handoff.pending());
    }

    #[test]
    fn pending_catch_filters_unsafe_followup_before_ranking_safe_guard() {
        let mut state = State::new();
        state.combat.kirby.trip_output =
            ControllerOutput { requested: MAPPER_B, owned: MAPPER_B, ..Default::default() };
        state.delivery.action_owner.select(true, &[Intent::committed(Owner::Trip, true)]);
        state.delivery.action_owner.acknowledge_action(Owner::Trip);
        state.combat.grab_handoff.mapped(1, Some(Owner::Trip), true, true, true);
        state.delivery.action_owner.set_grab_wait(true);
        state.survival.guard.evaluate(|_| ControllerOutput {
            requested: MAPPER_ZR, owned: MAPPER_ZR, stick: Some([0.; 2]), ..Default::default()
        });
        let result = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(result.winner, Some(Owner::Defense));
        assert_eq!(result.selected.requested, MAPPER_ZR);
        assert_eq!(result.blocked, 1 << Owner::Trip as u8);
        assert_eq!(result.grab_blocked, result.blocked);
        assert_eq!(result.rejection, None);
        assert!(state.combat.grab_handoff.pending());
        assert_eq!(state.combat.kirby.trip_output, ControllerOutput::NONE);
    }

    #[test]
    fn neutral_shield_receipt_keeps_owner_target_and_exclusive_release() {
        use kirby_assist_core::assistance::out_of_shield::Context;
        use kirby_assist_core::shared::observations::gameplay::{GameplayContext, ObservedOpponent};
        let mut state = State::new();
        let context = Context {
            object: 7, kind: 6, status: status::GUARD, motion: 1, frame: 4., rate: 1.,
            stopped: false, grounded: true, position: [0.; 2], facing: 1., shield_ready: true,
            can_grab: true, can_jump: false, can_up_smash: false, can_up_special: false, threatened: false,
        };
        let own = GameplayContext { gameplay: true, held: true, status: status::GUARD,
            situation: situation::GROUND, motion_kind: 1, motion_frame: 4., motion_rate: 1.,
            facing: 1., can_grab: true, shield_hit: true, ..Default::default() };
        let mut targets = [None; 8];
        targets[0] = Some(ObservedOpponent { id: 8, status: status::GUARD, situation: situation::GROUND,
            motion: 2, frame: 1., rate: 1., position: [6., 0.], velocity: [0.; 2],
            air_physics: None, vulnerable_in: Some(0.), actionable_in: Some(120.) });
        assert!(state.survival.oos.admit_hit(true, status::GUARD_DAMAGE, context));
        state.survival.oos.evaluate(|shield| {
            shield.sample_standing_grab_timed(true, context, own, targets, None, 20., Some(6.))
        });
        let human = ButtonTrace { held: MAPPER_R, previous: MAPPER_R, ..Default::default() };
        state.delivery.manual_overlay.get_or_insert_with(Default::default)
            .apply_for_owner(None, human, [1., 0.], 0, ControllerOutput::NONE);
        let release = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(release.winner, Some(Owner::OutOfShield));
        assert_eq!(release.selected.requested, MAPPER_ZR);
        assert_eq!(release.receipts.grab_target, None);
        state.delivery.manual_overlay.as_mut().unwrap()
            .apply_for_owner(release.winner, human, [1., 0.], 0, release.selected);
        let duplicate = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(duplicate.selected.requested, MAPPER_ZR);
        assert!(state.survival.oos.admit_hit(true, status::GUARD, context));
        state.survival.oos.evaluate(|shield| {
            shield.sample_standing_grab_timed(true, context, own, targets, None, 20., Some(6.))
        });
        let manual = PollGate { policy_buttons: MAPPER_A | kirby_assist_core::shared::native_input::MAPPER_X, ..gate() };
        let first = arbitrate_owner(&mut state, &manual, &samples());
        assert_eq!(first.winner, Some(Owner::OutOfShield));
        assert_ne!(first.selected.requested & MAPPER_R, 0);
        assert_eq!(first.target, Some(8));
        assert_eq!(first.receipts.grab_target, Some(8));
        state.survival.oos.acknowledge_grab(1, 8);
        state.survival.oos.clear_output();
        let mut guarded = samples();
        for status in [status::GUARD, status::GUARD_DAMAGE, status::GUARD] {
            guarded.manual_context.as_mut().unwrap().status = status;
            let queued = arbitrate_owner(&mut state, &gate(), &guarded);
            assert_eq!(queued.winner, Some(Owner::OutOfShield));
            assert_eq!(queued.selected.requested, MAPPER_ZR);
            assert_eq!(queued.selected.stick, Some([0.; 2]));
        }
        state.combat.kirby.trip_output =
            ControllerOutput { requested: MAPPER_B, owned: MAPPER_B, ..Default::default() };
        let wait = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(wait.winner, first.winner);
        assert_eq!(wait.target, first.target);
        assert_eq!(wait.receipts.grab_target, first.receipts.grab_target);
        assert_eq!(wait.selected.requested, 0);
        assert_eq!(wait.selected.stick, Some([0.; 2]));
        assert!(kirby_assist_core::shared::native_input::fully_owned(wait.selected.owned));
        assert!(!wait.metadata.right_stick_active);
        assert_eq!(wait.blocked & (1 << Owner::Trip as u8), 1 << Owner::Trip as u8);
    }

    #[test]
    fn tech_masks_competing_controls_only_with_takeover_enabled() {
        for takeover in [false, true] {
            let mut state = State::new();
            state.survival.tech_output = TechOutput { press: true, owns_guard: takeover };
            let mut input = samples();
            input.turbo_stick = Some([1., 0.]);
            let poll = arbitrate_owner(&mut state, &gate(), &input);
            assert_eq!(poll.winner, Some(Owner::Safety));
            assert_eq!(poll.selected.requested, MAPPER_ZR);
            assert_eq!(poll.neutralize_right_stick, takeover);
            assert_eq!(winner_left_stick(&poll, &input), takeover.then_some([0.; 2]));
            assert_eq!(kirby_assist_core::shared::native_input::fully_owned(poll.selected.owned), takeover);
            assert_eq!(state.delivery.action_owner.current_owner(), None);
        }
    }

    #[test]
    fn safety_preempts_a_committed_packet_without_inheriting_its_receipts() {
        let mut state = State::new();
        state.combat.kirby.trip_output =
            ControllerOutput { requested: MAPPER_R, owned: MAPPER_R, ..Default::default() };
        assert_eq!(arbitrate_owner(&mut state, &gate(), &samples()).winner, Some(Owner::Trip));
        state.combat.grab_handoff.mapped(1, Some(Owner::Trip), true, true, true);
        state.survival.tech_output = TechOutput { press: true, owns_guard: true };
        let safety = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(safety.winner, Some(Owner::Safety));
        assert_eq!(safety.selected.requested, MAPPER_ZR);
        assert!(safety.tech_press);
        assert!(safety.neutralize_right_stick);
        assert_eq!(safety.receipts, ReceiptRequirements::default());
        assert_eq!(safety.target, None);
        assert!(state.combat.grab_handoff.pending());
    }
}
