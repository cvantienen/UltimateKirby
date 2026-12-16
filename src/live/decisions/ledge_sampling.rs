//! Ledge, trump, positioning, and defensive-guard policy sampling.
use super::*;

/// Ledge, trump and defensive-guard sampling for the observation's own context.
///
pub(super) fn sample_ledge(state: &mut State, p: &DecisionSnapshot, c: &Collected, tick: i64) {
    let Some((mut context, opponent, edge, _spot)) = c.ledge.observation else {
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

/// Without a ledge observation the ledge/trump/guard policies release their history.
pub(super) fn reset_ledge_outputs(state: &mut State) {
    state.combat.ledge.clear_output();
    state.combat.trump_output = ControllerOutput::default();
    state.combat.trump = None; // Clear released Down history without native reads.
    state.combat.trump_seek_tick = None;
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
        needs: ObservationNeeds {
            find_trump_edge, ..
        },
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let trump_held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.ledge_trump_held());
    if !trump_held {
        state.combat.trump_seek_tick = None;
    } else if find_trump_edge
        && turbo_movement_allowed(context.status, context.situation, stopped)
        && !clatter
    {
        // A failed geometry search must not repeat hundreds of rays
        // on every held-button poll. A new press still searches now.
        state.combat.trump_seek_tick = Some(tick);
    }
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
}

/// Samples the ledge-trap policy and returns whether it holds the ledge input.
pub(super) fn sample_ledge_response(
    state: &mut State,
    p: &DecisionSnapshot,
    context: &mut GameplayContext,
    opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    previewing: bool,
    tick: i64,
) -> bool {
    let DecisionSnapshot {
        config,
        needs: ObservationNeeds { .. },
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
        return false;
    }
    if pending {
        if let Some(owner) = state.delivery.action_owner.current_owner()
            .filter(|owner| !matches!(owner, Owner::Ledge | Owner::Safety))
        {
            state.cancel_rejected_sequence(owner);
        }
    }
    if state.combat.ledge_active && !state.delivery.action_owner.allows(Owner::Ledge) {
        state.combat.ledge.clear_output();
        return false;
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
    state.delivery.action_owner.set_ledge_priority(reserve);
    if !reserve {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    if previewing
        && state
            .combat
            .ledge
            .policy()
            .is_some_and(LedgeTrap::manual_after_response)
    {
        if let Some(menu) = state.presentation.settings_menu.as_mut() {
            menu.finish_preview();
        }
    }
    held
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
    let parry_enabled = !held && !p.policy.spacing_held
        && state.presentation.settings_menu.as_ref().is_some_and(|menu| menu.auto_parry());
    // A shield-only OOS tail must not compete with the same automatic
    // guard. Never transfer a configured response or a delivery receipt.
    let shared_guard = parry_enabled && guard_ready && guard_threat && passive_plan
        && state.survival.oos.output().requested == MAPPER_ZR
        && !state.survival.oos.policy().configured_committed()
        && !state.survival.oos.policy().grab_delivery_pending()
        && !state.survival.oos.policy().up_b_receipt_pending();
    let defense_eligible = state
        .delivery
        .action_owner
        .allows_after_release(Owner::Defense, if shared_guard { Owner::OutOfShield } else { Owner::Ledge })
        && state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_shield_active(held, config.autopilot_shield))
        && passive_plan
        && context.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && !clatter
        && state.combat.ledge.output().requested == 0
        && state.combat.reactions.output().owned == 0
        && state.combat.trump_output.owned == 0;
    let spacing_held = p.policy.spacing_held;
    let guard_threat = if spacing_held { c.spacing_requires_guard } else { guard_threat };
    let guard_eligible = defense_eligible && guard_ready;
    let defensive_guard = state
        .survival
        .guard_hold
        .get_or_insert_with(kirby_assist_core::policies::autopilot_guard::GuardHold::default)
        .sample_when_ready(
            defense_eligible,
            guard_eligible,
            guard_threat,
            kirby_assist_core::policies::autopilot_guard::GuardClock {
                status: context.status,
                motion: context.motion_kind,
                frame: context.motion_frame,
                rate: context.motion_rate,
                stopped,
            },
            analysis_settings.value(kirby_assist_core::fighters::fighter_tuning::SHIELD_HOLD, 4.),
            if guard_eligible
                && matches!(
                    context.status,
                    kirby_assist_core::fighters::native_states::GUARD_ON
                        | kirby_assist_core::fighters::native_states::GUARD
                )
            {
                guard_clock
            } else {
                None
            },
        );
    if shared_guard && defensive_guard {
        state.survival.oos.clear_output();
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    let parry_ready = parry_enabled && defensive_guard && !stopped
        && context.status == kirby_assist_core::fighters::native_states::GUARD
        && !context.shield_stun_frames.is_some_and(|frames| frames > 0)
        && state.delivery.action_owner.physical_inputs().stationary_assist(context.status)
        && !state.delivery.action_owner.physical_inputs().shield_held()
        && !state.survival.oos.policy().configured_committed()
        && !state.survival.oos.policy().grab_delivery_pending()
        && !state.survival.oos.policy().up_b_receipt_pending()
        && state.survival.oos.output().requested & !MAPPER_ZR == 0;
    let owned = state.survival.autopilot_guarding && state.survival.mapped_auto_guard;
    let release = state.survival.guard_hold.as_mut().is_some_and(|hold| {
        hold.parry_release(
            parry_ready, owned, state.delivery.last_mapped_guard,
            c.ledge.guard_assessment, context.sequence_input_delay,
        )
    });
    if release {
        state.survival.oos.suspend_automatic();
        state.survival.mapped_auto_guard = false;
    }
    state.survival.autopilot_guarding = defensive_guard && !release;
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
