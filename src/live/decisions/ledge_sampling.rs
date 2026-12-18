//! Ledge, trump, positioning, and defensive-guard policy sampling.
use super::*;

/// Ledge, trump and defensive-guard sampling for the observation's own context.
pub(super) fn sample_ledge(state: &mut State, p: &DecisionSnapshot, c: &Collected, tick: i64) {
    let Some((mut context, opponent, edge)) = c.ledge.observation else {
        reset_ledge_outputs(state);
        return;
    };
    state.combat.ledge_walk_motion = state
        .combat
        .ledge_walk_ready
        .then_some((context.position, context.velocity));
    let previewing = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.preview_slot().is_some());
    context.can_act = state.combat.turbo_ready;
    sample_trump(state, p, context, edge, tick);
    sample_ledge_response(state, p, &mut context, opponent, previewing, tick);
}

/// Discard stale movement and trump input while preserving ledge visit history.
pub(super) fn reset_ledge_outputs(state: &mut State) {
    state.delivery.action_owner.release(Owner::Trump);
    if !state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending) {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    state.combat.ledge_walk_motion = None;
    state.combat.ledge.clear_output();
    state.combat.trump_output = ControllerOutput::default();
    state.combat.trump = None; // Clear released Down history without native reads.
}

/// Updates ledge-trump timing from the current ledge and edge observations.
pub(super) fn sample_trump(
    state: &mut State,
    p: &DecisionSnapshot,
    context: GameplayContext,
    edge: Option<[f32; 2]>,
    tick: i64,
) {
    let DecisionSnapshot {
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let trump_held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.ledge_trump_held());
    let trump_allowed = state.delivery.action_owner.allows(Owner::Trump);
    state.combat.trump_output = state
        .combat
        .trump
        .get_or_insert_with(LedgeTrump::default)
        .sample(
            trump_allowed,
            tick,
            trump_held,
            GameplayContext {
                gameplay: !clatter,
                ..context
            },
            edge,
        );
    if state.combat.trump_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Trump);
    }
}

/// Samples ledge responses after checking outstanding delivery receipts.
pub(super) fn sample_ledge_response(
    state: &mut State,
    p: &DecisionSnapshot,
    context: &mut GameplayContext,
    opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    previewing: bool,
    tick: i64,
) {
    let DecisionSnapshot {
        config,
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *p;
    let receipt_pending = state.combat.grab_handoff.pending()
        || state.survival.oos.policy().grab_delivery_pending()
        || state.survival.oos.policy().up_b_receipt_pending()
        || state.combat.reactions.policy().is_some_and(|rule| rule.up_b_receipt_pending())
        || state.survival.spot_dodge.policy().is_some_and(|dodge| {
            dodge.grab_delivery_pending() || dodge.up_b_receipt_pending()
        });
    let pending = state.combat.ledge_active && !receipt_pending
        && opponent.is_some_and(|enemy| state.combat.ledge_visits.pending_response(
            config.assist, GameplayContext { held: true, ..*context }, enemy,
        ));
    if receipt_pending && !state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending) {
        state.combat.ledge.clear_output();
        return;
    }
    if pending {
        if let Some(owner) = state.delivery.action_owner.current_owner()
            .filter(|owner| kirby_assist_core::shared::controller::mode_rules::ModeRules::ledge_displaces(*owner))
        {
            state.cancel_rejected_sequence(owner);
        }
    }
    if state.combat.ledge_active && !state.delivery.action_owner.allows(Owner::Ledge) {
        state.combat.ledge.clear_output();
        return;
    }
    let held = state.combat.ledge_active;
    // Preparation stays grounded. Continue only a policy-started hop and
    // keep ownership through attack/shield/grab animations; mash/tech keep their existing priority.
    // The policy can preserve ZR during native guard hitstop.
    let grounded = assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (state.combat.turbo_ready
            || matches!(assessment.status, kirby_assist_core::fighters::native_states::status::GUARD_ON..=kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE | kirby_assist_core::fighters::native_states::status::ATTACK_DASH..=kirby_assist_core::fighters::native_states::status::ATTACK_LW4 | kirby_assist_core::fighters::native_states::status::CATCH..=kirby_assist_core::fighters::native_states::status::CATCH_ATTACK));
    let owned_jump = state
        .combat
        .ledge
        .policy()
        .is_some_and(|trap| trap.owns_jump_state(assessment.status));
    let can_control = !stopped && !clatter && (grounded || owned_jump);
    // can_act permits a new grounded action. can_control also covers
    // our ongoing shield/tilt/dash attack/grab, allowing ownership without repeatedly
    // launching actions during recovery. Do not collapse these flags.
    context.held = held;
    context.can_control = can_control;
    {
        let state = &mut *state;
        let before = state.combat.ledge_visits.visit_epoch();
        let visits = &mut state.combat.ledge_visits;
        state.combat.ledge.evaluate(|trap| trap.sample_with_visits(
            visits, config.assist, tick, *context, opponent,
        ));
        if state.combat.ledge_visits.visit_epoch() != before {
            // A new ledge visit invalidates the previous approach shield
            // tail, even when our stationary guard clock cannot advance.
            state.survival.guard_hold = None;
            state.survival.autopilot_guarding = false;
        }
    }
    // Completion hands ownership back before the general reaction pass.
    // Keep the final emitted input protected until its frame is delivered.
    let reserve = state.combat.ledge_active
        && state.combat.ledge.policy().is_some_and(|trap| {
            trap.committed_input_pending() || state.combat.ledge.output().owned != 0
        });
    if !reserve {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    if previewing {
        if let Some(trap) = state.combat.ledge.policy().filter(|trap| trap.manual_after_response()) {
            if let Some(menu) = state.presentation.settings_menu.as_mut() {
                menu.record_preview_result(trap.preview_result());
            }
        }
    }
}

/// Advances defensive guard state using admitted threat and action facts.
pub(super) fn sample_defensive_guard(
    state: &mut State,
    p: &DecisionSnapshot,
    c: &Collected,
    context: &GameplayContext,
    held: bool,
) {
    let DecisionSnapshot {
        guard_clock,
        config,
        policy: ObservationPolicySnapshot {
            analysis_settings, ..
        },
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let LedgeFacts {
        guard_ready,
        guard_threat,
        ..
    } = c.ledge;
    // Guard all incoming options while watching/after a response.
    // Committed authored timelines keep their literal controls.
    // Never replace a requested punish input, committed move, capture
    // handback, trump, or a higher-priority mash/tech response.
    let passive_plan = state
        .combat
        .ledge
        .policy()
        .is_none_or(|trap| !trap.committed_input_pending());
    let defense_eligible = state
        .delivery
        .action_owner
        .allows_after_release(Owner::Defense, Owner::Ledge)
        && state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_shield_active(held, config.autopilot_shield))
        && passive_plan
        && context.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && !clatter
        && state.combat.ledge.output().owned == 0
        && state.combat.ledge.output().requested == 0;
    // One shared ground assessment and one guard clock for every mode.
    // A missing optional spacing sample must never erase a live threat.
    let guard_status = kirby_assist_core::policies::out_of_shield::shield_action_status(
        context.status, context.shield_stun_frames,
    );
    let hand_back = !guard_threat && !stopped
        && guard_status != kirby_assist_core::fighters::native_states::GUARD_DAMAGE
        && state.delivery.action_owner.physical_inputs().manual_shield_action();
    let defense_eligible = defense_eligible && !hand_back;
    let guard_eligible = defense_eligible && guard_ready;
    state.delivery.action_owner.set_guard_threat(guard_eligible && guard_threat);
    state.survival.autopilot_guarding = state
        .survival
        .guard_hold
        .get_or_insert_with(kirby_assist_core::policies::autopilot_guard::GuardHold::default)
        .sample_when_ready(
            defense_eligible,
            guard_eligible,
            guard_threat,
            kirby_assist_core::policies::autopilot_guard::GuardClock {
                status: guard_status,
                motion: context.motion_kind,
                frame: context.motion_frame,
                rate: context.motion_rate,
                stopped,
            },
            analysis_settings.get(kirby_assist_core::fighters::fighter_tuning::SHIELD_HOLD),
            if guard_eligible
                && matches!(
                    guard_status,
                    kirby_assist_core::fighters::native_states::GUARD_ON
                        | kirby_assist_core::fighters::native_states::GUARD
                )
            {
                guard_clock
            } else {
                None
            },
        );
    state.survival.guard_output = if state.survival.autopilot_guarding {
        ControllerOutput {
            consume_trigger: true,
            requested: MAPPER_ZR,
            owned: kirby_assist_core::shared::native_input::ASSIST_BUTTONS
                | kirby_assist_core::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                | kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS,
            stick: Some([0.0, 0.0]),
            native_short_hop: false,
        }
    } else {
        ControllerOutput::default()
    };
}
