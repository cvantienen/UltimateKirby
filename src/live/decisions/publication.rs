//! Freshness-fenced publication and copied context updates under the caller's STATE lock.
use super::*;

// Policy/publication stage: the native reads above are finished. Check the
// session again before updating history, because those reads can re-enter
// hooks. No file loading or JSON parsing belongs in this per-update path.
// The caller holds STATE and the native-query seal. Only copied snapshot facts
// are available below; no native reader or accessor is part of the context.
/// Publishes collected facts only after validating session and observation fences.
pub(super) fn publish_observation(
    state: &mut State,
    p: &DecisionSnapshot,
    c: &Collected,
    publication: &ObservationPublication,
    observation_sequence: u64,
    now: Instant,
) {
    let DecisionSnapshot { object_id, .. } = *p;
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
    observe_grab_handoff_clock(state, p, c);
    observe_known_statuses(state, p);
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
    release_completed_owners(state, p);
    publish_damage_contexts(state, p, c, tick);
    let policy_tick = sample_tech_and_mash(state, p);
    publish_manual_context(state, p, c);
    sample_ledge(state, p, c, tick);
    let admission = admit_automatic(state, p, c);
    sample_reactions(state, p, c, &admission);
    sample_trip(state, p, c);
    if let Some(context) = c.ledge.guard_context {
        let ledge_active = state.combat.ledge_active;
        sample_defensive_guard(state, p, c, &context, ledge_active);
    } else {
        state.survival.clear_guard();
    }
    sample_spacing(state, p, c, tick);
    sample_reflect(state, p, c);
    sample_counter(state, p, c);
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
pub(super) fn release_completed_owners(state: &mut State, p: &DecisionSnapshot) {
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
        .finished(p.tech_obs.derived.assessment.status, p.own.native.motion_frame)
    {
        state.combat.counter.clear_output();
        state.delivery.action_owner.release(Owner::Counter);
    }
}

/// A pending grab hand-off tracks the opponent's native clock for as long as it lasts.
pub(super) fn observe_grab_handoff_clock(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let rule_observation = c.rule_observation;
    if state.combat.grab_handoff.pending() {
        let clock_context =
            rule_observation.map_or(p.own.gameplay_context(), |(context, _, _)| context);
        let clock_enemy = rule_observation.and_then(|(_, targets, follow)| {
            follow.or_else(|| {
                targets
                    .iter()
                    .flatten()
                    .next()
                    .map(|t| kirby_assist_core::shared::observations::gameplay::Opponent {
                        id: t.id,
                        status: t.status,
                        motion: Some(kirby_assist_core::shared::observations::gameplay::MotionTiming {
                            kind: t.motion,
                            frame: t.frame,
                            rate: t.rate,
                            remaining: None,
                        }),
                        ..Default::default()
                    })
            })
        });
        state
            .combat
            .grab_handoff
            .observe_enemy_progress(clock_context, clock_enemy);
    }
}

// Reuse facts already read by active analyses. Missing targets are not
// evidence of a new event; a known native status change is. This adds
// no roster pass or native queries and prevents duplicate/stale reads.
/// Feeds cached status transitions into policies without repeating native reads.
pub(super) fn observe_known_statuses(state: &mut State, p: &DecisionSnapshot) {
    let DecisionSnapshot {
        known_statuses,
        policy: ObservationPolicySnapshot { oos_enabled, .. },
        ..
    } = *p;
    if state.survival.spot_dodge.policy().is_some() || state.combat.reactions.policy().is_some() || oos_enabled {
        if let Some(spot) = state.survival.spot_dodge.policy_mut() {
            spot.observe_statuses(&known_statuses);
        }
        if let Some(engine) = state.combat.reactions.policy_mut() {
            engine.observe_statuses(&known_statuses);
        }
    }
}

/// Publishes the hitstop SDI/DI contexts and marks this input update as evaluated.
pub(super) fn publish_damage_contexts(state: &mut State, p: &DecisionSnapshot, c: &Collected, tick: i64) {
    let DecisionSnapshot { object_id, .. } = *p;
    let DamageFacts {
        sdi_context,
        di_context,
        geometry: damage_geometry,
        safety: damage_safety,
        trajectory: damage_trajectory,
    } = c.damage;
    state.survival.sdi_context = Some(sdi_context);
    state.survival.di_context = di_context;
    state.survival.damage_geometry = damage_geometry;
    state.survival.damage_safety = damage_safety;
    state.survival.damage_trajectory = damage_trajectory;
    state.session_route.observed_object = Some(object_id);
    state.delivery.evaluated_tick = Some(tick);
}

/// Publishes the current manual-control context and input epoch.
pub(super) fn publish_manual_context(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *p;
    let Collected {
        manual_context,
        posture:
            PostureFacts {
                target: posture_target,
                floor_safe: posture_floor_safe,
            },
        ..
    } = *c;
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
