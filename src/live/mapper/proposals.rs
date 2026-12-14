//! Freshness gates, mode intents, and final exclusive owner arbitration.
use super::*;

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

/// Represents the input flags for the mapper, indicating the current conditions of the controller and game state.
/// # Fields
/// * `fresh` - Indicates if the input is fresh.
/// * `manual_scope` - Indicates if manual scope is active.
/// * `mash_active` - Indicates if mash input is active.
/// * `damage_active` - Indicates if damage input is active.
/// * `turbo_active` - Indicates if turbo input is active.
/// * `pivot_active` - Indicates if pivot input is active.
/// * `posture_active` - Indicates if posture input is active.
pub(super) struct MapperIntentInputs {
    /// Whether the controller sample passed freshness validation.
    pub(super) fresh: bool,
    /// Whether manual policy actions are in scope.
    pub(super) manual_scope: bool,
    /// Whether mash input currently owns an action.
    pub(super) mash_active: bool,
    /// Whether damage-state assistance is active.
    pub(super) damage_active: bool,
    /// Whether turbo input is active.
    pub(super) turbo_active: bool,
    /// Whether dash-pivot input is active.
    pub(super) pivot_active: bool,
    /// Whether posture input is active.
    pub(super) posture_active: bool,
}

/// Outcome of owner arbitration for one poll.
/// Carries the arbitration winner, selected output, and input takeover facts.
pub(super) struct Arbitration {
    /// Owner selected for this poll, if any helper won.
    pub(super) winner: Option<Owner>,
    /// Controller output selected for the winning owner.
    pub(super) selected: ControllerOutput,
    pub(super) metadata: kirby_assist_core::shared::native_input::ProposalMetadata,
    pub(super) receipts: kirby_assist_core::shared::native_input::ReceiptRequirements,
    /// Native situation used for owner and delivery decisions.
    pub(super) situation: i32,
    /// Whether the current native-mapped tech press should be confirmed.
    pub(super) tech_press: bool,
    /// Whether tech currently owns or takes over guard input.
    pub(super) tech_takeover: bool,
    /// Whether mash currently takes over another button owner.
    pub(super) mash_takeover: bool,
}

/// Computes the action intents for the mapper based on the current state and input flags. Returns an array of `Intent` for each possible action.
pub(super) fn mapper_action_intents(state: &mut State, inputs: MapperIntentInputs) -> [Intent; 15] {
    let ledge_priority = state.delivery.action_owner.ledge_priority()
        && (state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending)
            || !state.presentation.settings_menu.as_ref().is_some_and(|m| m.auto_spacing_held()))
        && state.combat.ledge_active
        && inputs.fresh
        && inputs.manual_scope
        && state.combat.ledge.policy().is_some_and(|trap| {
            trap.needs_response_observation() || state.combat.ledge.output().owned != 0
        });
    state
        .delivery
        .action_owner
        .set_ledge_priority(ledge_priority);
    let ledge_committed = state
        .combat
        .ledge
        .policy()
        .is_some_and(LedgeTrap::committed_input_pending)
        || state.combat.ledge.output().owned != 0 && !state.survival.autopilot_guarding;
    let ledge_acquired = ledge_priority || ledge_committed;
    // An idle always-on watch must not swallow Turbo movement. Acquired ledge
    // visits/tapes keep priority.
    let ledge_present = state.combat.ledge_active
        && (ledge_committed
            || state.delivery.action_owner.current_owner() == Some(Owner::Ledge)
            || !state.survival.autopilot_guarding
                && (!inputs.turbo_active || ledge_acquired)
                && (state.survival.oos.output().owned == 0 || ledge_acquired))
        && (state.combat.ledge.output().owned != 0
            || state.combat.ledge.output().stick.is_some()
            || state
                .combat
                .ledge
                .policy()
                .is_none_or(|trap| !trap.manual_after_response()));
    [
        committed_intent(
            Owner::Reflect,
            state.combat.reflector.output().owned != 0 || state.combat.reflector.policy().active(),
        ),
        committed_intent(
            Owner::Counter,
            state.combat.counter.output().owned != 0 || state.combat.counter.policy().active(),
        ),
        // Preserve the automation reservation while R may be queued; a
        // neutral output still leaves movement manual.
        committed_intent(
            Owner::OutOfShield,
            state.survival.oos.output().owned != 0
                || state.survival.oos.policy().grab_delivery_pending()
                || state.survival.oos.policy().awaiting_up_b(),
        ),
        passive_intent(
            Owner::Safety,
            state.survival.tech_output.press
                || state.survival.tech_output.owns_guard
                || inputs.mash_active
                || inputs.damage_active,
        ),
        committed_intent(Owner::Trip, state.combat.trip_output.owned != 0),
        committed_intent(Owner::Fair, state.combat.fair_output.owned != 0),
        committed_intent(Owner::Trump, state.combat.trump_output.owned != 0),
        committed_intent(
            Owner::Spacing,
            state.presentation.settings_menu.as_ref().is_some_and(|m| {
                m.auto_spacing_held()
                    && (state.combat.spacing.output().controller.owned != 0
                        || state.combat.spacing.output().controller.stick.is_some())
                    && !state.survival.autopilot_guarding
                    && state.survival.oos.output().owned == 0
                    && !m.preview_slot().is_some_and(|slot| slot.is_button())
            }),
        ),
        Intent {
            owner: Owner::Ledge,
            present: ledge_present,
            committed: ledge_committed,
        },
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
        passive_intent(Owner::Turbo, inputs.turbo_active || inputs.pivot_active),
        passive_intent(Owner::Posture, inputs.posture_active),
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
        Some(Owner::Trip) => state.combat.trip_output,
        Some(Owner::Fair) => state.combat.fair_output,
        Some(Owner::Trump) => state.combat.trump_output,
        Some(Owner::Spacing) => state.combat.spacing.output().controller,
        Some(Owner::OutOfShield) => state.survival.oos.output(),
        Some(Owner::Posture) => posture,
        Some(Owner::Ledge) if state.survival.autopilot_guarding => state.survival.guard_output,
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
        && selected.requested & kirby_assist_core::shared::native_input::MAPPER_R != 0)
        .then_some([0.; 2])
}

/// Resolves the selected policy's analog and timeline metadata once per poll.
pub(super) fn owner_metadata(
    state: &State,
    winner: Option<Owner>,
) -> kirby_assist_core::shared::native_input::ProposalMetadata {
    let right_stick = match winner {
        Some(Owner::Spacing) => (state.combat.spacing.output().controller.owned != 0)
            .then_some(state.combat.spacing.output().right_stick),
        Some(Owner::Ledge | Owner::Defense) if state.survival.autopilot_guarding => Some([0.; 2]),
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
        Some(Owner::Ledge) => state.combat.ledge.policy()
            .and_then(LedgeTrap::requested_walk_stick).is_some(),
        Some(Owner::RollRead) => state.combat.reactions.policy().is_some_and(|r| r.walking()),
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
        .map_or(policy_buttons, |m| m.native_buttons);
    let now = Instant::now();
    let fresh = kirby_assist_core::shared::observations::observation::input_update_current(
        state.delivery.evaluated_tick,
        state.delivery.raw_tick,
    ) && state
        .delivery
        .request_seen
        .is_some_and(|seen| now.duration_since(seen) < REQUEST_LIFETIME);
    let manual_scope = local_route_current(state, index)
        && state.session_route.associated_object == state.session_route.observed_object
        && physical.held & MAPPER_PLUS == 0;
    // Expired requests become neutral. The overlay still
    // knows the previous assisted output, allowing a release.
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

/// Resolves the owner of this poll's left stick and buttons, then records what the mapper hook must deliver for it.
pub(super) fn arbitrate_owner(
    state: &mut State,
    gate: &PollGate,
    samples: &ToolSamples,
    prep: &mut MapperPreparation,
) -> Arbitration {
    let PollGate {
        fresh,
        manual_scope,
        native_grab,
        mash_stick,
        ..
    } = *gate;
    let ToolSamples {
        turbo_stick,
        pivot_stick,
        manual_context,
        posture: PostureSample {
            output: posture, ..
        },
        damage:
            DamageStickSample {
                di_stick,
                sdi_stick,
                damage_stick,
            },
        ..
    } = *samples;
    // Single final authority for sticks/buttons. Preparation
    // keeps ledge/roll timing ahead of every optional tool.
    // A detected ledge visit reserves its response against
    // general reads. Before acquisition they run normally.
    let mut intents = mapper_action_intents(
        state,
        MapperIntentInputs {
            fresh,
            manual_scope,
            mash_active: mash_stick.is_some(),
            damage_active: damage_stick.is_some(),
            turbo_active: turbo_stick.is_some(),
            pivot_active: pivot_stick.is_some(),
            posture_active: posture.stick.is_some() || posture.owned != 0,
        },
    );
    let handoff_status = manual_context.map_or(-1, |c| c.status);
    let handoff_situation = manual_context.map_or(
        kirby_assist_core::fighters::native_states::situation::UNAVAILABLE,
        |c| c.situation,
    );
    let handoff_context = manual_context.filter(|_| fresh).map(|c| GameplayContext {
        gameplay: manual_scope,
        status: c.status,
        situation: c.situation,
        motion_kind: c.motion,
        motion_frame: c.frame,
        motion_rate: c.rate,
        stopped: c.stopped,
        ..GameplayContext::default()
    });
    state
        .combat
        .grab_handoff
        .observe_native(manual_scope, handoff_context);
    state.combat.grab_handoff.restrict(&mut intents);
    let mut winner = state
        .delivery
        .action_owner
        .select(fresh && manual_scope && !native_grab, &intents);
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
            state.cancel_rejected_sequence(owner);
        }
        winner = None;
        selected = ControllerOutput::default();
        metadata = Default::default();
    }
    prep.adjustments.short_hop = selected.native_short_hop;
    let mut mapped_tech_output = None;
    if winner == Some(Owner::Safety) {
        (selected, mapped_tech_output) =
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
    let tech_takeover = winner == Some(Owner::Safety) && mapped_tech_output.is_some();
    let mash_takeover = winner == Some(Owner::Safety) && mash_stick.is_some();
    prep.feedback.grab_handoff = Some((
        state.delivery.raw_tick,
        winner,
        selected.requested & kirby_assist_core::shared::native_input::MAPPER_R != 0,
        fresh
            && manual_scope
            && !native_grab
            && handoff_situation == kirby_assist_core::fighters::native_states::situation::GROUND
            && !kirby_assist_core::policies::ledge_trap::sequence_interrupted(handoff_status),
    ));
    prep.adjustments.tech_output = mapped_tech_output;
    let tech_press = mapped_tech_output.is_some_and(|t| t.press);
    prep.feedback.tech_applied = tech_press;
    Arbitration {
        winner,
        selected,
        metadata,
        receipts: selected_receipts(state, winner, selected),
        situation: handoff_situation,
        tech_press,
        tech_takeover,
        mash_takeover,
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
        // An armed ledge wait reserves priority without an
        // attack stick. Keep its shared physical walk cap;
        // owned releases and active recipes must never fall through.
        Some(Owner::Ledge) if selected.owned == 0 && selected.requested == 0 => {
            selected.stick.or(manual_walk_stick)
        }
        None | Some(Owner::Spacing) => selected.stick.or(manual_walk_stick),
        _ => selected.stick,
    }
}
