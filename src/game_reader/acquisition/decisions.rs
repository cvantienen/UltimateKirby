//! Snapshot-only evaluation for the acquisition transaction. Capture completes
//! before this module runs; it consumes copied facts, never native accessors.
use super::{
    AutoGrabLimits, AutomaticFlags, CapturedFacts, DamageFacts, DerivedTechFacts,
    LedgeFacts, NativeFighterPose, NativeObservationBasics, NativeTechFacts,
    ObservationPolicySnapshot, ObservationPublication, PostureFacts, TechConfig, TechObservation,
};
use crate::live::{State, CONTROLLER_SAMPLE_LIFETIME};
use kirby_assist_core::live_input::{LiveConfig as Config, RawAutoControls};
use kirby_assist_core::manual_controls::turbo_movement_allowed;
use kirby_assist_core::policies::ledge_trap::LedgeTrap;
use kirby_assist_core::policies::ledge_trump::LedgeTrump;
use kirby_assist_core::shared::controller::action_owner::Owner;
use kirby_assist_core::shared::native_input::{MAPPER_PLUS, MAPPER_ZR};
use kirby_assist_core::shared::observations::gameplay::{ControllerOutput, GameplayContext};
use kirby_assist_core::shared::survival::tech_input::{TechContext, TechInput};
use kirby_assist_core::shared::timing::{AnimationClock, AnimationSample};
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) struct EvaluationContext<'a> {
    pub(super) config: &'a Config,
    pub(super) object_id: u32,
    pub(super) fighter_kind: i32,
    pub(super) policy: ObservationPolicySnapshot,
    pub(super) flags: AutomaticFlags,
    pub(super) own: NativeObservationBasics,
    pub(super) tech_obs: TechObservation,
    pub(super) known_statuses: [Option<(u32, i32)>; 16],
    pub(super) grab_clock_opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    pub(super) guard_clock: Option<(
        u32,
        kirby_assist_core::policies::autopilot_guard::GuardClock,
    )>,
}



#[derive(Clone, Copy)]
pub(super) struct SnapshotProvenance {
    pub(super) id: kirby_assist_core::shared::observations::observation::SnapshotId,
    pub(super) baseline_captured: Instant,
    pub(super) completed: Instant,
    pub(super) input_tick: i64,
    pub(super) observation_sequence: u64,
}

#[derive(Clone, Copy)]
pub(super) struct BattleSnapshot<'a> {
    pub(super) provenance: SnapshotProvenance,
    pub(super) context: EvaluationContext<'a>,
    pub(super) facts: CapturedFacts,
}

pub(super) fn evaluate(
    state: &mut State,
    snapshot: &BattleSnapshot,
    publication: &ObservationPublication,
    observation_sequence: u64,
    now: Instant,
) {
    if snapshot.provenance.id != publication.snapshot
        || snapshot.provenance.id.local != snapshot.context.object_id
        || snapshot.provenance.input_tick != publication.tick
        || snapshot.provenance.observation_sequence != observation_sequence
        || snapshot.provenance.completed < snapshot.provenance.baseline_captured
        || now.checked_duration_since(snapshot.provenance.baseline_captured)
            .is_none_or(|age| age > kirby_assist_core::shared::observations::observation::SNAPSHOT_LIFETIME)
        || snapshot.provenance.completed > now
    {
        return;
    }
    publish_observation(
        state,
        &snapshot.context,
        &snapshot.facts,
        publication,
        observation_sequence,
        now,
    );
}


pub(super) fn sample_spacing(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts, tick: i64) {
    let held = context_snapshot.policy.spacing_allowed && state.spacing_allowed();
    if let Some((config, context, target)) = observations.spacing_observation.filter(|_| held) {
        state.combat.spacing.evaluate(tick, config, context, target);
    } else {
        state.suspend_spacing(context_snapshot.policy.spacing_held);
    }
}

pub(super) fn sample_counter(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    if context_snapshot.policy.counter_held
        && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge)
    {
        state.combat.counter.clear_output();
        return;
    }
    for pose in observations.counter_attacker_poses.into_iter().flatten() {
        state
            .combat
            .counter
            .policy_mut()
            .observe_attacker_pose(pose);
    }
    let allowed = context_snapshot.policy.counter_held
        && state.delivery.action_owner.allows(Owner::Counter)
        && !context_snapshot.tech_obs.derived.clatter;
    if let Some((config, context, threat)) = observations.counter_observation {
        state.combat.counter.evaluate(|counter| {
            let output = counter.sample(allowed, Some(config), context, threat);
            let aim = observations
                .counter_aim_direction
                .map_or(ControllerOutput::NONE, |direction| {
                    kirby_assist_core::fighters::lucina::aim_confirmed(
                        context_snapshot.fighter_kind,
                        context.animation.status,
                        context.animation.kind,
                        counter.confirmed_target().is_some(),
                        direction,
                    )
                });
            if allowed && aim.owned != 0 {
                aim
            } else {
                output
            }
        });
    } else {
        state.combat.counter.cancel();
    }
    state.delivery.action_owner.set_counter_hold(context_snapshot.policy.counter_held
        && (state.combat.counter.policy().active() || state.combat.counter.output().owned != 0));
}

/// Other new proposals compete with reflection at the shared selector.
pub(super) fn sample_reflect(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    let EvaluationContext {
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *context_snapshot;
    let reflect_observation = observations.reflect_observation;
    if let Some((configured, context, threat)) = reflect_observation {
        let allowed = state.delivery.action_owner.allows(Owner::Reflect)
            && !clatter && !state.combat.grab_handoff.pending();
        state
            .combat
            .reflector
            .evaluate(|reflector| reflector.sample(allowed, Some(configured), context, threat));
    } else {
        state.combat.reflector.missing_observation();
    }
    if !state.combat.reflector.policy().active() && state.combat.reflector.output().owned == 0 {
        state.delivery.action_owner.release(Owner::Reflect);
    }
}


/// Mash and tech sampling. Returns the policy tick, absent during hitstop.
///
pub(super) fn sample_tech_and_mash(state: &mut State, context_snapshot: &EvaluationContext) -> Option<i64> {
    let EvaluationContext {
        config,
        object_id,
        own:
            NativeObservationBasics { native: NativeFighterPose { stopped, motion_frame: ledge_motion_frame, motion_kind: own_motion_kind, .. }, .. },
        tech_obs:
            TechObservation { native: NativeTechFacts { clatter_remaining, native_guard, reaction_remaining, .. }, configured: TechConfig { auto_tech_enabled, .. }, derived: DerivedTechFacts { clatter, assessment, tech, .. }, .. },
        ..
    } = *context_snapshot;
    // During hitstop, publish neutral mash input. Tech retains native delivery
    // receipts and advances cooldown only from native reaction/motion progress.
    let policy_tick = state
        .delivery
        .animation_clock
        .get_or_insert_with(AnimationClock::default)
        .observe(
            AnimationSample {
                object: object_id,
                status: assessment.status,
                kind: own_motion_kind,
                frame: ledge_motion_frame,
                auxiliary: if clatter { clatter_remaining } else { 0.0 },
            },
            stopped,
        );
    state.delivery.policy_tick = policy_tick;
    if policy_tick.is_none() {
        if let Some(policy) = state.delivery.policy.as_mut() {
            policy.pause_inputs();
        }
    }
    let auto_mash = state
        .presentation
        .settings_menu
        .as_ref()
        .map_or(config.controls.auto_mash, |menu| {
            menu.auto_mash(config.controls.auto_mash)
        });
    if !auto_mash || !config.controls.enabled || !stopped && !clatter {
        if let Some(policy) = state.delivery.policy.as_mut() {
            policy.reset();
        }
    } else if let Some(policy_tick) = policy_tick {
        state
            .delivery
            .policy
            .get_or_insert_with(RawAutoControls::default)
            .update(
                kirby_assist_core::live_input::LiveSettings {
                    auto_mash,
                    ..config.controls
                },
                policy_tick,
                object_id,
                clatter,
            )
    }
    state.survival.floor_history = context_snapshot.policy.floor_history;
    let guard_held = state.delivery.last_mapped_guard;
    let prepare_guard = !clatter && tech;
    state.survival.tech_output = state
        .survival
        .tech_input
        .get_or_insert_with(TechInput::default)
        .sample_with_native_delivery(
            config.controls.enabled && auto_tech_enabled,
            config.controls.takeover,
            config.controls.tech_cooldown,
            TechContext {
                object: object_id,
                status: assessment.status,
                motion: own_motion_kind,
                frame: ledge_motion_frame,
                rate: context_snapshot.own.native.motion_rate,
                stopped,
                remaining_stop: assessment.remaining_stop,
                contact_in: if prepare_guard {
                    assessment.contact_in
                } else {
                    None
                },
                input_delay: context_snapshot.own.configured.sequence_input_delay
                    .max(crate::live::tech::TECH_INPUT_DELAY_FRAMES),
                previous_guard: guard_held,
                prepare_guard,
            },
            reaction_remaining,
            kirby_assist_core::shared::survival::tech_input::DEFAULT_PASSIVE_TRIGGER_FRAME,
            native_guard,
        );

    policy_tick
}


// Policy/publication stage: the native reads above are finished. Check the
// session again before updating history, because those reads can re-enter
// hooks. No file loading or JSON parsing belongs in this per-update path.
// The caller holds STATE and the native-query seal. Only copied snapshot facts
// are available below; no native reader or accessor is part of the context.
/// Publishes collected facts only after validating session and observation fences.
pub(super) fn publish_observation(
    state: &mut State,
    context_snapshot: &EvaluationContext,
    observations: &CapturedFacts,
    publication: &ObservationPublication,
    observation_sequence: u64,
    now: Instant,
) {
    let EvaluationContext { object_id, .. } = *context_snapshot;
    let tick = publication.tick;
    // Queries belong to the controller sample captured before observation.
    // Never relabel a late result as a newer sample: buttons/ledge priority
    // and native eligibility may have changed while those reads ran.
    // The mapper also refreshes synchronously before selecting its packet.
    if !publication.accepts_at(state, observation_sequence)
        || state.session_route.associated_object != Some(object_id)
    {
        return;
    }
    // Capture counters wrap. A newer delivery poll cannot revive an older
    // observation, including one from a previous sampler generation.
    if state.delivery.evaluated_tick == Some(tick)
        || state.delivery.evaluated_snapshot.is_some_and(|last| {
            let next = publication.snapshot;
            let delta = if next.generation == last.generation {
                next.update.wrapping_sub(last.update)
            } else {
                next.generation.wrapping_sub(last.generation)
            };
            delta == 0 || delta > i64::MAX as u64
        })
    {
        return;
    }
    if !state.delivery.raw_connected
        || state
            .delivery
            .raw_seen
            .is_none_or(|seen| now.checked_duration_since(seen).is_none_or(|age| age >= CONTROLLER_SAMPLE_LIFETIME))
        || state.delivery.raw_buttons & MAPPER_PLUS != 0
    {
        state.cancel();
        return;
    }
    state.delivery.trace.observe_startup(publication.snapshot, context_snapshot.fighter_kind, context_snapshot.own.native.status);
    observe_known_statuses(state, context_snapshot);
    // Only new, current observations can expire a stalled shield tail.
    if let Some(guard) = state.survival.guard_hold.as_mut() {
        guard.begin_update();
    }
    state.survival.oos.begin_guard_update();
    // Expire interrupted grabs before admitting any new policy. The mapper
    // must see the same reservation that the policy sampler saw.
    let mut context = context_snapshot.own.gameplay_context();
    context.stopped |= context_snapshot.tech_obs.derived.clatter;
    let handoff = &mut state.combat.grab_handoff;
    handoff.observe_native(true, Some(context));
    handoff.observe_enemy_progress(context, context_snapshot.grab_clock_opponent);
    release_completed_owners(state, context_snapshot);
    state.delivery.action_owner.set_grab_wait(state.combat.grab_handoff.pending());
    publish_damage_contexts(state, context_snapshot, observations, tick);
    let policy_tick = sample_tech_and_mash(state, context_snapshot);
    publish_manual_context(state, context_snapshot, observations);
    sample_ledge(state, context_snapshot, observations, tick);
    admit_automatic(state, context_snapshot);
    sample_reactions(state, context_snapshot, observations);
    let combo_enabled = state.presentation.settings_menu.as_ref().is_none_or(|m| m.combo_assist());
    let clatter = context_snapshot.tech_obs.derived.clatter;
    state.combat.kirby.sample(
        context_snapshot.fighter_kind,
        combo_enabled,
        context_snapshot.config.kirby_fair1_smash,
        context_snapshot.flags.trip_kirby,
        [
            !clatter && state.delivery.action_owner.allows(Owner::Fair),
            !clatter && state.delivery.action_owner.allows(Owner::Trip),
        ],
        observations.combat.fair_context,
        observations.combo_velocity_y,
        observations.combat.trip_context,
    );
    if state.combat.kirby.fair_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Fair);
    }
    if state.combat.kirby.trip_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Trip);
    }
    if let Some(context) = observations.ledge.guard_context {
        let ledge_active = state.combat.ledge_active;
        sample_defensive_guard(state, context_snapshot, observations, &context, ledge_active);
    } else {
        state.delivery.action_owner.set_guard_threat(false);
        state.survival.clear_guard();
    }
    sample_spacing(state, context_snapshot, observations, tick);
    sample_reflect(state, context_snapshot, observations);
    sample_counter(state, context_snapshot, observations);
    state.delivery.mash_stick = if policy_tick.is_none() {
        None
    } else {
        state
            .delivery
            .policy
            .as_ref()
            .and_then(RawAutoControls::mash_stick)
    };
    state.delivery.evaluated_snapshot = Some(publication.snapshot);
    state.delivery.request_seen = Some(now);
}

// Release completed reservations before sampling new candidates, so a finished
// tape cannot reject the next legal action or add an unnecessary release frame.
pub(super) fn release_completed_owners(state: &mut State, context_snapshot: &EvaluationContext) {
    if !state
        .combat
        .reactions
        .policy()
        .is_some_and(|e| e.committed())
    {
        state.delivery.action_owner.release(Owner::RollRead);
    }
    if state.survival.oos.policy().target().is_none() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    if state
        .combat
        .counter
        .policy_mut()
        .finished(context_snapshot.tech_obs.derived.assessment.status, context_snapshot.own.native.motion_frame)
    {
        state.combat.counter.clear_output();
        state.delivery.action_owner.release(Owner::Counter);
    }
}

// Reuse facts already read by active analyses. Missing targets are not
// evidence of a new event; a known native status change is. This adds
// no roster pass or native queries and prevents duplicate/stale reads.
/// Feeds cached status transitions into policies without repeating native reads.
pub(super) fn observe_known_statuses(state: &mut State, context_snapshot: &EvaluationContext) {
    let known_statuses = &context_snapshot.known_statuses;
    if let Some(spot) = state.survival.spot_dodge.policy_mut() {
        spot.observe_statuses(known_statuses);
    }
    if let Some(engine) = state.combat.reactions.policy_mut() {
        engine.observe_statuses(known_statuses);
    }
}

/// Publishes the hitstop SDI/DI contexts and marks this input update as evaluated.
pub(super) fn publish_damage_contexts(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts, tick: i64) {
    let EvaluationContext { object_id, .. } = *context_snapshot;
    let DamageFacts {
        sdi_context,
        di_context,
        geometry: damage_geometry,
        safety: damage_safety,
        trajectory: damage_trajectory,
    } = observations.damage;
    state.survival.sdi_context = Some(sdi_context);
    state.survival.di_context = di_context;
    state.survival.damage_geometry = damage_geometry;
    state.survival.damage_safety = damage_safety;
    state.survival.damage_trajectory = damage_trajectory;
    state.session_route.observed_object = Some(object_id);
    state.delivery.evaluated_tick = Some(tick);
}

/// Publishes the current manual-control context and input epoch.
pub(super) fn publish_manual_context(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    let EvaluationContext {
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *context_snapshot;
    let CapturedFacts {
        manual_context,
        posture:
            PostureFacts {
                target: posture_target,
                floor_safe: posture_floor_safe,
            },
        ..
    } = *observations;
    // Cap grounded physical inputs during recovery too, preventing a held
    // full stick from buffering a dash as the attack finishes. Damage/air
    // movement and higher-priority mash/tech keep their physical inputs.
    state.combat.ledge_walk_ready = !clatter
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (0..=kirby_assist_core::fighters::native_states::THROW).contains(&assessment.status);

    state.combat.manual_context = Some(manual_context);
    state.combat.posture_target = posture_target;
    state.combat.posture_floor_safe = posture_floor_safe;
    state.combat.turbo_ready =
        !clatter && turbo_movement_allowed(assessment.status, assessment.situation, stopped);
}


/// Ledge, trump and defensive-guard sampling for the observation's own context.
pub(super) fn sample_ledge(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts, tick: i64) {
    let Some((mut context, opponent, edge)) = observations.ledge.observation else {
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
    sample_trump(state, context_snapshot, context, edge, tick);
    sample_ledge_response(state, context_snapshot, &mut context, opponent, previewing, tick);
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
    context_snapshot: &EvaluationContext,
    context: GameplayContext,
    edge: Option<[f32; 2]>,
    tick: i64,
) {
    let EvaluationContext {
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *context_snapshot;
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
    context_snapshot: &EvaluationContext,
    context: &mut GameplayContext,
    opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    previewing: bool,
    tick: i64,
) {
    let EvaluationContext {
        config,
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *context_snapshot;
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
    context_snapshot: &EvaluationContext,
    observations: &CapturedFacts,
    context: &GameplayContext,
    held: bool,
) {
    let EvaluationContext {
        guard_clock,
        config,
        policy: ObservationPolicySnapshot {
            analysis_settings, ..
        },
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *context_snapshot;
    let LedgeFacts {
        guard_ready,
        guard_threat,
        ..
    } = observations.ledge;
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


/// Refresh reservations once per native snapshot. A final ledge release
/// still owns its packet. Idle watches alone never reserve an action.
pub(super) fn admit_automatic(state: &mut State, context_snapshot: &EvaluationContext) {
    let ledge = &state.combat.ledge;
    let reserved = state.combat.ledge_active && (ledge.output().owned != 0
        || ledge.policy().is_some_and(LedgeTrap::committed_input_pending));
    let finished = state.combat.ledge_active && !reserved && !context_snapshot.policy.counter_held
        && ledge.policy().is_some_and(LedgeTrap::manual_after_response)
        && ledge.output().requested == 0
        && ledge.output().stick.is_none_or(|stick| stick == [0.; 2]);
    let preview = state.presentation.settings_menu.as_ref()
        .is_some_and(|menu| menu.reserves_automatic_modes());
    let owner = &mut state.delivery.action_owner;
    owner.set_ledge_priority(reserved);
    owner.set_automatic_suspended(reserved || !finished && (context_snapshot.policy.automatic_suspended || preview));
}

/// Each policy samples once. A confirmed dodge can start its follow-up,
/// and a failed shield fallback may produce a new, unsubmitted grab.
pub(super) fn sample_reactions(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    sample_spot_dodge(state, context_snapshot, observations);
    sample_grab_dodge_followup(state, context_snapshot, observations);
    let fallback = state.survival.oos.policy().shield_up_b_pending();
    sample_grab(state, context_snapshot, observations);
    if fallback && state.survival.oos.policy().automatic_grab_pending() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    sample_roll_read(state, context_snapshot, observations);
}

/// An incoming-grab defense is sampled once before new offensive
/// choices. Existing committed owners remain protected by allows().
pub(super) fn sample_spot_dodge(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    let EvaluationContext {
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                dodge_lookahead,
                ..
            },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, tech, .. }, .. },
        ..
    } = *context_snapshot;
    let spot_observation = observations.spot_observation;
    if let Some(([padding, height], context, targets)) = spot_observation {
        let allowed = grab_dodge_enabled
            && !clatter
            && !tech
            && !own_capture_link
            && state.delivery.action_owner.allows(Owner::GrabDodge);
        let action_owner = &mut state.delivery.action_owner;
        state.survival.spot_dodge.evaluate(|spot| {
            let output = spot.sample_with_shape(
                allowed,
                context,
                targets,
                dodge_lookahead,
                padding,
                height,
            );
            if spot.target().is_none() {
                if spot.punish_pending() {
                    action_owner.handoff(Owner::GrabDodge, Owner::OptionRead);
                } else {
                    action_owner.release(Owner::GrabDodge);
                }
            }
            output
        });
    } else {
        if let Some(spot) = state.survival.spot_dodge.policy_mut() {
            spot.cancel_pending();
            if !grab_dodge_enabled || clatter || tech {
                spot.suspend_response();
            }
        }
        state.survival.spot_dodge.clear_output();
        state.delivery.action_owner.release(Owner::GrabDodge);
    }
}

/// Advances the spot-dodge punish policy from current target and action facts.
pub(super) fn sample_grab_dodge_followup(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    let EvaluationContext {
        config,
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                dodge_direct_up_b,
                ..
            },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *context_snapshot;
    let CapturedFacts {
        rule_observation,
        dodge_response_ready,
        ..
    } = *observations;
    // A confirmed own dodge releases Down/Guard before a single Up-B plan.
    // Native-confirmed dodge recovery retains the chained response owner;
    // its neutral wait cannot expose manual inputs or a competing punish.
    let punish_allowed = grab_dodge_enabled
        && !own_capture_link
        && !clatter
        && !state.survival.oos.policy().grab_delivery_pending()
        && state.delivery.action_owner.allows(Owner::OptionRead);
    if let Some((context, _, follow)) = rule_observation {
        let spot_dodge = &mut state.survival.spot_dodge;
        let settings_menu = &state.presentation.settings_menu;
        let action_owner = &mut state.delivery.action_owner;
        spot_dodge.evaluate_punish(|spot| {
            let sequence = settings_menu.as_ref().and_then(|m| m.grab_dodge_sequence());
            let context = if dodge_direct_up_b {
                context
            } else {
                GameplayContext {
                    can_act: dodge_response_ready,
                    ..context
                }
            };
            let punish =
                spot.punish_automatic(punish_allowed, sequence, config.assist, context, follow);
            if !spot.punish_pending() && punish.owned == 0 {
                action_owner.release(Owner::OptionRead);
            }
            punish
        });
    } else {
        if let Some(spot) = state.survival.spot_dodge.policy_mut() {
            spot.suspend_response();
        }
        state.delivery.action_owner.release(Owner::OptionRead);
    }
}

/// Samples grab eligibility and handoff state using the current admitted facts.
pub(super) fn sample_grab(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    let EvaluationContext {
        config,
        policy:
            ObservationPolicySnapshot {
                oos_enabled,
                self_shielded,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                limits:
                    AutoGrabLimits {
                        fallback_grab_range,
                    },
                ..
            },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *context_snapshot;
    let CapturedFacts {
        rule_observation,
        oos_context,
        ..
    } = *observations;
    let oos_allowed = oos_enabled
        && !own_capture_link
        && (automatic_scope.acquire
            || automatic_scope.follow
            || state.survival.oos.policy().configured_committed()
            || self_shielded
                && matches!(
                    context_snapshot.tech_obs.derived.assessment.status,
                    kirby_assist_core::fighters::native_states::GUARD_ON
                        | kirby_assist_core::fighters::native_states::GUARD
                        | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
                ))
        && !clatter
        && state.delivery.action_owner.allows(Owner::OutOfShield);
    if let Some(context) = oos_context {
        let (gameplay_context, targets, oos_follow) =
            rule_observation.unwrap_or((GameplayContext::default(), [None; 8], None));
        // Only a real shield hit arms this response. Movement or a manual
        // button on the first actionable frame must not spend that hit.
        let settings_menu = &state.presentation.settings_menu;
        let oos_allowed = state.survival.oos.admit_hit(
            oos_allowed, context_snapshot.own.native.status, context,
        );
        let sequences = settings_menu.as_ref()
            .map_or(Default::default(), |m| m.automatic_sequences());
        state.survival.oos.evaluate(|oos| oos.sample_automatic_configured(
            oos_allowed,
            context,
            GameplayContext { shield_hit: oos_allowed, ..gameplay_context },
            targets,
            oos_follow,
            self_shielded,
            fallback_grab_range,
            Some(f32::from(config.assist.fighter.grab.shield_startup)),
            config.assist,
            sequences,
        ));
    } else {
        state.survival.oos.reset();
    }
    if state.survival.oos.policy().target().is_none() && state.survival.oos.output().owned == 0 {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
}

/// Advances the roll-read policy from target escape and follow-up observations.
pub(super) fn sample_roll_read(state: &mut State, context_snapshot: &EvaluationContext, observations: &CapturedFacts) {
    let EvaluationContext {
        config,
        policy: ObservationPolicySnapshot { rules_on, .. },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *context_snapshot;
    let CapturedFacts {
        rule_observation,
        simple_readiness,
        ..
    } = *observations;
    if !rules_on {
        state.combat.reactions.reset();
        state.delivery.action_owner.release(Owner::RollRead);
        return;
    }
    if let Some((context, targets, follow)) = rule_observation {
        let allowed = !own_capture_link
            && !clatter
            && !state.survival.oos.policy().reserves_input(state.survival.oos.output())
            && state.delivery.action_owner.allows(Owner::RollRead);
        let state = &mut *state;
        let rules = state.presentation.settings_menu.as_ref().and_then(|m| m.rule_config());
        state.combat.reactions.evaluate(|engine| kirby_assist_core::policies::reaction_rules::sample_optional_simple(
            engine,
            allowed,
            rules,
            config.assist,
            context,
            targets,
            follow,
            simple_readiness,
        ));
    } else {
        state.combat.reactions.cancel();
        state.delivery.action_owner.release(Owner::RollRead);
    }
}
