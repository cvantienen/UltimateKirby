//! Freshness gates, mode intents, and final exclusive owner arbitration.
use super::*;
use kirby_assist_core::shared::controller::action_owner::MovementProposals;
use kirby_assist_core::shared::controller::mode_rules::ModeRules;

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
    use kirby_assist_core::policies::spot_dodge::ground_status;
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

fn mapper_action_intents(state: &mut State, gate: &PollGate, samples: &ToolSamples) -> [Intent; 15] {
    let dodge = dodge_owner(state, samples.manual_context);
    let ledge = state.combat.ledge.policy();
    let spacing = state.combat.spacing.output();
    let turbo_active = samples.turbo_stick.is_some();
    use kirby_assist_core::shared::native_input::{SEQUENCE_GUARD_INPUTS, SEQUENCE_JUMP_BUTTONS};
    let manual_action = samples.posture.manual_tilt
        || gate.policy_buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GUARD_INPUTS | SEQUENCE_JUMP_BUTTONS) != 0;
    let spacing_active = state.held_modes().spacing_active;
    let [ledge, spacing] = state.delivery.action_owner.movement_intents(MovementProposals {
        eligible: gate.fresh && gate.manual_scope,
        ledge_active: state.combat.ledge_active,
        ledge_pending: ledge.is_some_and(LedgeTrap::committed_input_pending),
        ledge_observing: ledge.map(LedgeTrap::needs_response_observation),
        ledge: state.combat.ledge.output(),
        spacing_held: spacing_active,
        spacing_committed: spacing.controller.owned & MAPPER_A != 0,
        spacing_requested: kirby_assist_core::shared::controller::action_owner::ActionOwnership::spacing_requested(false, spacing),
        auto_guarding: state.survival.autopilot_guarding,
        out_of_shield_owns_buttons: state.survival.oos.output().owned != 0,
        turbo_active,
    });
    [
        committed_intent(
            Owner::Reflect,
            state.combat.reflector.output().owned != 0 || state.combat.reflector.policy().active(),
        ),
        committed_intent(
            Owner::Counter,
            state.combat.counter.output().owned != 0 || state.combat.counter.policy().active(),
        ),
        // An outstanding receipt reserves the neutral wait between pulses.
        Intent {
            owner: Owner::OutOfShield,
            present: state.survival.oos.policy().reserves_input(state.survival.oos.output()),
            committed: !state.survival.oos.passive_guard(),
        },
        passive_intent(
            Owner::Safety,
            state.survival.tech_output.press
                || state.survival.tech_output.owns_guard
                || gate.mash_stick.is_some()
                || samples.damage.damage_stick.is_some(),
        ),
        committed_intent(Owner::Trip, state.combat.kirby.trip_output.owned != 0),
        committed_intent(Owner::Fair, state.combat.kirby.fair_output.owned != 0),
        committed_intent(Owner::Trump, state.combat.trump_output.owned != 0),
        spacing,
        ledge,
        committed_intent(Owner::RollRead, state.combat.reactions.reserves_input()),
        committed_intent(Owner::GrabDodge, dodge == Some(Owner::GrabDodge)),
        committed_intent(Owner::OptionRead, dodge == Some(Owner::OptionRead)),
        passive_intent(
            Owner::Defense,
            state.survival.autopilot_guarding && state.survival.guard_output.owned != 0,
        ),
        passive_intent(Owner::Turbo, turbo_active || !manual_action && samples.pivot_stick.is_some()),
        passive_intent(
            Owner::Posture,
            samples.posture.output.stick.is_some() || samples.posture.output.owned != 0,
        ),
    ]
}

/// An intent whose owner keeps its reservation until its own script finishes.
pub(super) fn committed_intent(owner: Owner, present: bool) -> Intent {
    Intent { owner, present, committed: true }
}
/// A non-reserving intent; native safety still preempts committed owners.
pub(super) fn passive_intent(owner: Owner, present: bool) -> Intent {
    Intent { owner, present, committed: false }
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
        Some(Owner::Reflect) => {
            receipts.reflect = true;
            state.combat.reflector.output()
        }
        Some(Owner::Counter) => {
            receipts.counter = true;
            proposal.target = state.combat.counter.policy().aim_target();
            state.combat.counter.output()
        }
        Some(Owner::Trip) => state.combat.kirby.trip_output,
        Some(Owner::Fair) => state.combat.kirby.fair_output,
        Some(Owner::Trump) => state.combat.trump_output,
        Some(Owner::Spacing) => {
            let spacing = state.combat.spacing.output();
            metadata.right_stick = (spacing.controller.owned & MAPPER_A != 0)
                .then_some(spacing.right_stick);
            metadata.walking = !spacing.dashing && spacing.controller.stick.is_some_and(|s| s[0] != 0.);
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
        Some(Owner::Defense) => {
            metadata.right_stick = Some([0.; 2]);
            state.survival.guard_output
        }
        Some(Owner::RollRead) => {
            if let Some(rule) = state.combat.reactions.policy() {
                metadata.right_stick = rule.right_stick();
                metadata.walking = rule.walking();
                proposal.target = rule.target();
                if rule.direct_up_b() {
                    receipts.up_special = proposal.target.map(|id| (id, Owner::RollRead));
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
            kirby_assist_core::policies::grab_handoff::GrabHandoff::grab_packet(self.output)
        } else {
            self.output
        }
    }

    /// Receipt predicates use the final exclusive packet, not the policy's partial mask.
    fn delivered_receipts(&self, selected: ControllerOutput)
        -> kirby_assist_core::shared::native_input::ReceiptRequirements
    {
        let mut receipts = self.receipts;
        receipts.counter &= selected.requested & MAPPER_B != 0;
        receipts.spacing &= selected.owned & MAPPER_A != 0;
        receipts.dodge_target = receipts.dodge_target.filter(|_| {
            selected.requested & MAPPER_ZR != 0 && selected.stick.is_some_and(|s| s[1] < -0.5)
        });
        receipts
    }
}

/// A grounded Grab packet neutralises the C-stick so the native mapper cannot read it as a smash.
pub(super) fn grab_release_right_stick(
    selected: ControllerOutput,
    situation: i32,
) -> Option<[f32; 2]> {
    (situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && selected.requested & kirby_assist_core::shared::native_input::SEQUENCE_GRAB_BUTTONS != 0)
        .then_some([0.; 2])
}

/// Determines the appropriate right stick input based on the winning owner, selected controller output, and current situation.
pub(super) fn selected_owner_right_stick(
    metadata: kirby_assist_core::shared::native_input::ProposalMetadata,
    selected: ControllerOutput,
    situation: i32,
) -> Option<[f32; 2]> {
    grab_release_right_stick(selected, situation).or(metadata.right_stick)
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
        game::with_current(|sample, now| {
            sample.identity() == id && sample.fighter(sample.local, now)
                .is_some_and(|fighter| fighter.additional.readiness.stable())
        }) == Some(true)
    }) && state
        .delivery
        .request_seen
        .is_some_and(|seen| now.checked_duration_since(seen).is_some_and(|age| age < REQUEST_LIFETIME));
    let manual_scope = local_route_current(state, index)
        && state.session_route.associated_object == state.session_route.observed_object
        && physical.held & MAPPER_PLUS == 0;
    let native_grab = state.combat.manual_context.is_some_and(|c| {
        kirby_assist_core::shared::controller::action_owner::native_grab_active(c.status)
    });
    let auto_mash = state.auto_mash_enabled(config.controls.auto_mash);
    let mash_stick = if fresh && auto_mash {
        state.delivery.mash_stick
    } else {
        None
    };
    PollGate { policy_buttons, fresh, manual_scope, native_grab, mash_stick }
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
    let handoff_status = manual_context.map_or(-1, |c| c.status);
    let handoff_situation = manual_context.map_or(
        kirby_assist_core::fighters::native_states::situation::UNAVAILABLE,
        |c| c.situation,
    );
    let proposed = intents.iter().filter(|i| i.present)
        .fold(0u16, |bits, i| bits | (1 << i.owner as u8));
    // Auto Grab checks shield at acquisition. Authored grabs share only
    // the delivery and pending-Catch protections here.
    state.combat.grab_handoff.restrict(&mut intents);
    let (mut winner, mut eligible) = state
        .delivery
        .action_owner
        .select_with_mask(fresh && manual_scope && !native_grab, &intents);
    use kirby_assist_core::shared::reliability::Rejection;
    let mut rejection = if winner.is_some() || proposed == 0 {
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
    let selected_right = selected_owner_right_stick(proposal.metadata, selected, handoff_situation);
    if !state
        .combat
        .grab_handoff
        .permits(winner, selected, selected_right)
    {
        // Stop the old script, not just this packet; otherwise its
        // delayed B/Up step could resume after receipt expiry.
        if let Some(owner) = winner {
            rejection = Some(Rejection::GrabWait);
            eligible &= !(1 << owner as u8);
            state.cancel_rejected_sequence(owner);
        }
        winner = None;
        selected = ControllerOutput::default();
        proposal = OwnerProposal::default();
    }
    // A held button needs a release before a fresh attack can reach the game.
    // Discard the undelivered proposal so even one-frame actions start in full.
    use kirby_assist_core::shared::native_input::{SEQUENCE_GRAB_BUTTONS, SEQUENCE_JUMP_BUTTONS};
    let overlay = state.delivery.manual_overlay.as_ref();
    let retry = overlay.is_some_and(|o| o.needs_release(winner, selected.requested));
    let pressed = selected.requested & (MAPPER_A | MAPPER_B | SEQUENCE_GRAB_BUTTONS | SEQUENCE_JUMP_BUTTONS);
    let defer = overlay.is_some_and(|o| o.previously_held(pressed))
        && match winner {
            Some(Owner::RollRead) => state.combat.reactions.defer_initial_press(),
            Some(Owner::OutOfShield) => state.survival.oos.defer_initial_press(),
            Some(Owner::OptionRead) => state.survival.spot_dodge.defer_initial_press(),
            _ => false,
        };
    if retry || defer {
        selected = selected.release_press();
        proposal.metadata = Default::default();
        proposal.receipts = Default::default();
    }
    let mut selected_tech = None;
    if winner == Some(Owner::Safety) {
        (selected, selected_tech) =
            kirby_assist_core::shared::controller::action_owner::safety_output_with_deadline(
                state.survival.tech_output,
                mash_stick,
                di_stick,
                sdi_stick,
                state
                    .survival
                    .tech_input
                    .as_ref()
                    .is_some_and(TechInput::urgent_press),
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
        selected = kirby_assist_core::shared::controller::action_owner::winning_output(
            winner, held_turbo, selected,
        );
    }
    let neutralize_right_stick = !additive_tech
        && kirby_assist_core::policies::move_input::blocks_physical_c_stick(selected.owned);
    let receipts = proposal.delivered_receipts(selected);
    Arbitration {
        winner,
        target: proposal.target,
        proposed,
        blocked: proposed & !eligible,
        rejection,
        selected,
        metadata: proposal.metadata,
        receipts,
        situation: handoff_situation,
        grab_eligible: fresh && manual_scope && !native_grab
            && kirby_assist_core::policies::grab_handoff::GrabHandoff::can_queue(
                handoff_status,
                handoff_situation,
            ),
        tech_press: selected_tech.is_some_and(|t| t.press),
        neutralize_right_stick,
    }
}

/// The left-stick packet the winning owner supplies.
pub(super) fn winner_left_stick(
    arbitration: &Arbitration,
    samples: &ToolSamples,
) -> Option<[f32; 2]> {
    let Arbitration { winner, selected, .. } = *arbitration;
    match winner {
        Some(Owner::Safety) => selected.stick,
        Some(Owner::Turbo) => samples.turbo_stick.or(samples.pivot_stick),
        _ if ModeRules::permits_walk(winner, selected) => samples.manual_walk_stick,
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
            manual_walk_stick: None,
            manual_context: Some(ManualContext {
                status: status::WAIT, situation: situation::GROUND,
                motion: 1, frame: 1., rate: 1., stopped: false, facing: 1.,
            }),
            posture: Default::default(),
            damage: DamageStickSample { di_stick: None, sdi_stick: None, damage_stick: None },
        }
    }

    fn gate() -> PollGate {
        PollGate { policy_buttons: 0, fresh: true, manual_scope: true,
            native_grab: false, mash_stick: None }
    }

    #[test]
    fn a_blocked_dodge_never_becomes_a_punish_packet() {
        use kirby_assist_core::policies::spot_dodge::{Context, Target};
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
            reach: 12., forecast: Default::default(),
        };
        state.survival.spot_dodge.evaluate(|policy| policy.sample(true, own, [Some(grab)]));
        assert_eq!(dodge_owner(&state, Some(context)), Some(Owner::GrabDodge));
        assert_eq!(dodge_owner(&state, None), None);
        context.stopped = true;
        assert_eq!(dodge_owner(&state, Some(context)), None);
        context.stopped = false;
        context.situation = situation::AIR;
        assert_eq!(dodge_owner(&state, Some(context)), None);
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
    fn held_turbo_overrides_physical_actions_but_yields_to_a_committed_tape() {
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
            assert_eq!(held.winner, Some(Owner::Turbo));
            assert_eq!(held.selected.requested, 0);
            assert!(kirby_assist_core::shared::native_input::fully_owned(held.selected.owned));
            assert_eq!(held.selected.stick, samples.turbo_stick);
            assert_eq!(held.metadata.right_stick, Some([0.; 2]));
        }
        state.combat.kirby.trip_output = ControllerOutput {
            requested: MAPPER_B, owned: MAPPER_B, ..Default::default()
        };
        let mut gate = gate();
        gate.policy_buttons = MAPPER_X;
        state.delivery.action_owner.observe_manual(MAPPER_X, [0.; 4]);
        let committed = arbitrate_owner(&mut state, &gate, &samples);
        assert_eq!(committed.winner, Some(Owner::Trip));
        assert_eq!(committed.selected.requested, MAPPER_B);
    }

    #[test]
    fn held_turbo_report_replaces_buttons_and_sticks_but_pivot_remains_manual() {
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
        assert_eq!(report.stick, [0.3, -1.]);
        assert_eq!(report.buttons.held & (MAPPER_A | MAPPER_B | MAPPER_R | MAPPER_X
            | MAPPER_LEFT_STICK_LEFT | MAPPER_RIGHT_STICK_UP), 0);
        assert_eq!(held.metadata.right_stick, Some([0.; 2]));
        samples.turbo_stick = None;
        samples.pivot_stick = Some([0.3, 0.]);
        assert_eq!(arbitrate_owner(&mut state, &gate, &samples).winner, None);
        gate.policy_buttons = 0;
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
            state.combat.kirby.trip_output = ControllerOutput {
                requested: MAPPER_B, owned: MAPPER_B, ..Default::default()
            };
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
        state.combat.kirby.trip_output = ControllerOutput {
            requested: MAPPER_B, owned: MAPPER_B, ..Default::default()
        };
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
    fn neutral_shield_receipt_keeps_owner_target_and_exclusive_release() {
        use kirby_assist_core::policies::out_of_shield::Context;
        use kirby_assist_core::shared::observations::gameplay::{GameplayContext, ObservedOpponent};
        let mut state = State::new();
        let context = Context {
            object: 7, kind: 6, status: status::GUARD, motion: 1, frame: 4., rate: 1.,
            stopped: false, grounded: true, position: [0.; 2], facing: 1., shield_ready: true,
            can_grab: true, can_jump: false, can_up_special: false, threatened: false,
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
        let first = arbitrate_owner(&mut state, &gate(), &samples());
        assert_eq!(first.winner, Some(Owner::OutOfShield));
        assert_ne!(first.selected.requested & MAPPER_R, 0);
        assert_eq!(first.target, Some(8));
        assert_eq!(first.receipts.grab_target, Some(8));
        state.survival.oos.acknowledge_grab(1, 8);
        state.survival.oos.clear_output();
        state.combat.kirby.trip_output = ControllerOutput {
            requested: MAPPER_B, owned: MAPPER_B, ..Default::default()
        };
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
            assert_eq!(kirby_assist_core::shared::native_input::fully_owned(poll.selected.owned), takeover);
            assert_eq!(state.delivery.action_owner.current_owner(), None);
        }
    }

    #[test]
    fn safety_preempts_a_committed_packet_without_inheriting_its_receipts() {
        let mut state = State::new();
        state.combat.kirby.trip_output = ControllerOutput {
            requested: MAPPER_R, owned: MAPPER_R, ..Default::default()
        };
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
