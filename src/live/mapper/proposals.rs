//! Freshness gates, mode intents, and final exclusive owner arbitration.
use super::*;
use kirby_assist_core::shared::controller::action_owner::MovementProposals;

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

fn mapper_action_intents(state: &mut State, gate: &PollGate, samples: &ToolSamples) -> [Intent; 15] {
    let menu = state.presentation.settings_menu.as_ref();
    let ledge = state.combat.ledge.policy();
    let spacing = state.combat.spacing.output();
    let turbo_active = samples.turbo_stick.is_some();
    use kirby_assist_core::shared::native_input::{SEQUENCE_GUARD_INPUTS, SEQUENCE_JUMP_BUTTONS};
    let manual_action = samples.posture.manual_tilt
        || gate.policy_buttons & (MAPPER_A | MAPPER_B | SEQUENCE_GUARD_INPUTS | SEQUENCE_JUMP_BUTTONS) != 0;
    // A physical jump, C-stick or movement change can arrive between the
    // fighter observation and this poll. Never commit an outdated attack.
    let cancel_spacing = (spacing.attack || spacing.controller.stick.is_some()) && !samples.manual_context.is_some_and(|c| {
        state.delivery.action_owner.physical_inputs().spacing_attack_clear(c.status)
    });
    let [ledge, spacing] = state.delivery.action_owner.movement_intents(MovementProposals {
        eligible: gate.fresh && gate.manual_scope,
        ledge_active: state.combat.ledge_active,
        ledge_pending: ledge.is_some_and(LedgeTrap::committed_input_pending),
        ledge_observing: ledge.map(LedgeTrap::needs_response_observation),
        ledge: state.combat.ledge.output(),
        spacing_held: menu.is_some_and(|m| m.auto_spacing_held()),
        spacing_committed: spacing.controller.owned & MAPPER_A != 0,
        spacing_requested: !cancel_spacing
            && kirby_assist_core::shared::controller::action_owner::ActionOwnership::spacing_requested(manual_action, spacing)
            && !menu.and_then(|m| m.preview_slot()).is_some_and(|slot| slot.is_button()),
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
        Intent::sequence_receipt(
            Owner::RollRead,
            state.combat.reactions.output().owned,
            state
                .combat
                .reactions
                .policy()
                .is_some_and(|e| e.committed() || e.awaiting_up_b()),
        ),
        committed_intent(
            Owner::GrabDodge,
            state.survival.spot_dodge.output().owned != 0
                && samples.manual_context.is_some_and(|c| {
                    c.situation == kirby_assist_core::fighters::native_states::situation::GROUND
                        && kirby_assist_core::policies::spot_dodge::ground_status(c.status)
                        && (state.survival.spot_dodge.output().requested == 0 || !c.stopped)
                })
                && state
                    .survival
                    .spot_dodge
                    .policy()
                    .is_some_and(|s| s.target().is_some()),
        ),
        committed_intent(
            Owner::OptionRead,
            (state.survival.spot_dodge.output().owned != 0
                || state
                    .survival
                    .spot_dodge
                    .policy()
                    .is_some_and(|s| s.punish_pending()))
                && state
                    .survival
                    .spot_dodge
                    .policy()
                    .is_none_or(|s| s.target().is_none()),
        ),
        passive_intent(
            Owner::Defense,
            state.survival.autopilot_guarding && state.survival.guard_output.owned != 0,
        ),
        passive_intent(Owner::Turbo, !manual_action && (turbo_active || samples.pivot_stick.is_some())),
        passive_intent(
            Owner::Posture,
            samples.posture.output.stick.is_some() || samples.posture.output.owned != 0,
        ),
    ]
}

/// An intent whose owner keeps its reservation until its own script finishes.
pub(super) fn committed_intent(owner: Owner, present: bool) -> Intent {
    Intent {
        owner,
        present,
        committed: true,
    }
}
/// A non-reserving intent; native safety still preempts committed owners.
pub(super) fn passive_intent(owner: Owner, present: bool) -> Intent {
    Intent {
        owner,
        present,
        committed: false,
    }
}
/// Selects the appropriate controller output based on the winning owner, posture, and current situation, applying grab handoff and out-of-shield adjustments as needed.
pub(super) fn selected_owner_output(
    state: &mut State,
    winner: Option<Owner>,
    posture: ControllerOutput,
    situation: i32,
) -> ControllerOutput {
    let mut selected = match winner {
        Some(Owner::Reflect) => state.combat.reflector.output(),
        Some(Owner::Counter) => state.combat.counter.output(),
        Some(Owner::Trip) => state.combat.kirby.trip_output,
        Some(Owner::Fair) => state.combat.kirby.fair_output,
        Some(Owner::Trump) => state.combat.trump_output,
        Some(Owner::Spacing) => state.combat.spacing.output().controller,
        Some(Owner::OutOfShield) => state.survival.oos.output(),
        Some(Owner::Posture) => posture,
        Some(Owner::Ledge) => state.combat.ledge.output(),
        Some(Owner::Defense) => state.survival.guard_output,
        Some(Owner::RollRead) => state.combat.reactions.output(),
        Some(Owner::GrabDodge | Owner::OptionRead) => state.survival.spot_dodge.output(),
        _ => ControllerOutput::default(),
    };
    if situation == kirby_assist_core::fighters::native_states::situation::GROUND {
        selected = kirby_assist_core::policies::grab_handoff::GrabHandoff::grab_packet(selected);
    }
    selected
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

/// Resolves the selected policy's analog and timeline metadata once per poll.
pub(super) fn owner_metadata(
    state: &State,
    winner: Option<Owner>,
) -> kirby_assist_core::shared::native_input::ProposalMetadata {
    let right_stick = match winner {
        Some(Owner::Spacing) => (state.combat.spacing.output().controller.owned & MAPPER_A != 0)
            .then_some(state.combat.spacing.output().right_stick),
        Some(Owner::Defense) => Some([0.; 2]),
        Some(Owner::Ledge) => state
            .combat
            .ledge
            .policy()
            .and_then(LedgeTrap::requested_right_stick),
        Some(Owner::RollRead) => state
            .combat
            .reactions
            .policy()
            .and_then(|rule| rule.right_stick()),
        Some(Owner::OutOfShield) => state.survival.oos.policy().right_stick(),
        Some(Owner::OptionRead) => state
            .survival
            .spot_dodge
            .policy()
            .and_then(|dodge| dodge.right_stick()),
        _ => None,
    };
    let walking = match winner {
        Some(Owner::Spacing) => state.combat.spacing.output().controller.stick.is_some_and(|s| s[0] != 0.),
        Some(Owner::Ledge) => state.combat.ledge.policy()
            .and_then(LedgeTrap::requested_walk_stick).is_some(),
        Some(Owner::RollRead) => state.combat.reactions.policy().is_some_and(|r| r.walking()),
        Some(Owner::OutOfShield) => state.survival.oos.policy().walking(),
        Some(Owner::OptionRead) => state.survival.spot_dodge.policy().is_some_and(|s| s.walking()),
        _ => false,
    };
    kirby_assist_core::shared::native_input::ProposalMetadata {
        right_stick,
        right_stick_active: winner == Some(Owner::OutOfShield) && state.survival.oos.output().owned != 0,
        walking,
    }
}

/// Copies receipt targets before competing policy state is cancelled.
fn selected_receipts(
    state: &State,
    winner: Option<Owner>,
    selected: ControllerOutput,
) -> kirby_assist_core::shared::native_input::ReceiptRequirements {
    use kirby_assist_core::shared::native_input::{ReceiptRequirements, MAPPER_A, MAPPER_B};
    let mut receipts = ReceiptRequirements::default();
    match winner {
        Some(Owner::Reflect) => receipts.reflect = true,
        Some(Owner::Counter) => receipts.counter = selected.requested & MAPPER_B != 0,
        Some(Owner::Spacing) => receipts.spacing = selected.owned & MAPPER_A != 0,
        Some(Owner::OutOfShield) => {
            receipts.grab_target = state.survival.oos.policy().target();
            if state.survival.oos.policy().shield_up_b_pending() {
                receipts.up_special = state.survival.oos.policy().target().map(|id| (id, Owner::OutOfShield));
            }
        }
        Some(Owner::OptionRead) => {
            if let Some(spot) = state.survival.spot_dodge.policy() {
                receipts.dodge_punish_target = spot.follow_target();
                if spot.direct_up_b() {
                    receipts.up_special = spot.follow_target().map(|id| (id, Owner::OptionRead));
                }
            }
        }
        Some(Owner::GrabDodge) => {
            if selected.requested & MAPPER_ZR != 0 && selected.stick.is_some_and(|s| s[1] < -0.5) {
                receipts.dodge_target = state.survival.spot_dodge.policy().and_then(|s| s.target());
            }
        }
        Some(Owner::RollRead) => {
            receipts.up_special = state.combat.reactions.policy()
                .filter(|e| e.direct_up_b()).and_then(|e| e.target())
                .map(|id| (id, Owner::RollRead));
        }
        _ => {}
    }
    receipts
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
    let OverlayFrame {
        index,
        config,
        physical,
        tested_held,
        ..
    } = *frame;
    // Recreate the canonical policy view in this lock scope.
    // The earlier copy configures observation/menu state, but
    // is intentionally scoped to that mapper-state update.
    let policy_buttons = config.control_layout.policy_buttons(tested_held);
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
        game::with_current(|sample, _| sample.identity()) == Some(id)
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
    let auto_mash = state
        .presentation
        .settings_menu
        .as_ref()
        .map_or(config.controls.auto_mash, |menu| {
            menu.auto_mash(config.controls.auto_mash)
        });
    let mash_stick = if fresh && auto_mash {
        state.delivery.mash_stick
    } else {
        None
    };
    PollGate {
        policy_buttons,
        fresh,
        manual_scope,
        native_grab,
        mash_stick,
    }
}

/// Selects the owner and proposed input. Delivery feedback uses the final
/// report after manual input and layout rules have been applied.
pub(super) fn arbitrate_owner(
    state: &mut State,
    gate: &PollGate,
    samples: &ToolSamples,
) -> Arbitration {
    let PollGate {
        fresh,
        manual_scope,
        native_grab,
        mash_stick,
        ..
    } = *gate;
    let ToolSamples {
        manual_context,
        posture: PostureSample {
            output: posture, ..
        },
        damage:
            DamageStickSample {
                di_stick,
                sdi_stick,
                ..
            },
        ..
    } = *samples;
    // Single final authority for sticks/buttons. Preparation
    // keeps ledge/roll timing ahead of every optional tool.
    // A detected ledge visit reserves its response against
    // general reads. Before acquisition they run normally.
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
    let mut selected = selected_owner_output(state, winner, posture, handoff_situation);
    let mut metadata = owner_metadata(state, winner);
    let selected_right = selected_owner_right_stick(metadata, selected, handoff_situation);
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
        metadata = Default::default();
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
    selected = kirby_assist_core::shared::controller::action_owner::exclusive_output(
        winner,
        state.delivery.action_owner.current_owner() == winner && winner.is_some(),
        selected,
    );
    // Tech's partial guard ownership leaves the physical C-stick available.
    let neutralize_right_stick = if winner == Some(Owner::Safety) {
        mash_stick.is_some()
    } else {
        kirby_assist_core::policies::move_input::blocks_physical_c_stick(selected.owned)
    };
    let receipts = selected_receipts(state, winner, selected);
    let target = match winner {
        Some(Owner::Ledge) => state.combat.ledge.policy().and_then(LedgeTrap::target),
        Some(Owner::Counter) => state.combat.counter.policy().aim_target(),
        Some(Owner::RollRead) => state.combat.reactions.policy().and_then(|r| r.target()),
        Some(Owner::GrabDodge) => state.survival.spot_dodge.policy().and_then(|s| s.target()),
        _ => receipts.dodge_punish_target.or(receipts.grab_target),
    };
    Arbitration {
        winner,
        target,
        proposed,
        blocked: proposed & !eligible,
        rejection,
        selected,
        metadata,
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
    let Arbitration {
        winner, selected, ..
    } = *arbitration;
    let ToolSamples {
        turbo_stick,
        pivot_stick,
        manual_walk_stick,
        ..
    } = *samples;
    match winner {
        Some(Owner::Safety) => selected.stick,
        Some(Owner::Turbo) => turbo_stick.or(pivot_stick),
        _ if kirby_assist_core::shared::controller::mode_rules::ModeRules::permits_walk(winner, selected) => manual_walk_stick,
        _ => selected.stick,
    }
}
