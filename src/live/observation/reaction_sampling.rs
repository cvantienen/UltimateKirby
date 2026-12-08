//! Automatic policy admission and priority-ordered reaction sampling.
use super::*;

/// Intent and priority the automatic policies are admitted under for this observation.
/// Admission decisions controlling which automatic policy families may sample.
#[derive(Clone, Copy)]
pub(super) struct Admission {
    /// Whether automatic behavior is suspended by higher-priority ownership.
    pub(super) automatic_suspended: bool,
    /// Whether ledge priority preempts other automatic policies.
    pub(super) ledge_priority: bool,
}

/// Applies session, ownership, context, and configuration gates to automatic tools.
pub(super) fn admit_automatic(state: &mut State, p: &Pass, c: &Collected) -> Admission {
    let Pass {
        policy:
            ObservationPolicySnapshot {
                automatic_suspended,
                ..
            },
        needs: ObservationNeeds { observe_ledge, .. },
        tech_obs: TechObservation { .. },
        ..
    } = *p;
    let ledge_opponent = c.ledge.opponent;
    // Establish priority before sampling policies: a previously committed
    // general read must not prevent same-observation ledge acquisition.
    // Keep watches fresh so static guard can acknowledge elapsed native
    // frames, but do not acquire/consume another reaction behind a queued R.
    // Reconcile raw cancellation with current native/manual eligibility.
    // A cancelled unshielded response must not add a frame to a legal OOS grab.
    // Continuation uses the committed snapshot. Once a completed owner is
    // released above, new admission must see the current physical intent.
    let admission_suspended = automatic_suspended
        || state.combat.ledge_active
        || state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.reserves_automatic_modes());
    state
        .delivery
        .action_owner
        .set_automatic_suspended(admission_suspended);
    let receipt_blocked = state.combat.grab_handoff.pending()
        && state.delivery.action_owner.current_owner().is_none();
    let automatic_suspended = automatic_suspended || receipt_blocked;
    let ledge_priority = state.combat.ledge_active
        && observe_ledge
        && state
            .combat
            .ledge
            .as_ref()
            .map_or(ledge_opponent.is_some(), |trap| {
                trap.reserves_response(ledge_opponent)
            });
    state
        .delivery
        .action_owner
        .set_ledge_priority(ledge_priority);
    Admission {
        automatic_suspended,
        ledge_priority,
    }
}

/// The reaction policies in priority order: fair follow-up, incoming-grab
/// defense, its punish, then the OOS/roll-read arbitration.
pub(super) fn sample_reactions(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    sample_fair(state, p, c, a);
    sample_spot_dodge(state, p, c, a);
    sample_spot_punish(state, p, c, a);
    preempt_grab(state, p, c, a);
    // Sample remaining pending grabs once so accepted/failed attempts
    // release before fallback. New reactions precede NEW grabs.
    let shield_fallback_pending = state.survival.oos.shield_up_b_pending();
    let grab_pending = state.survival.oos.target().is_some();
    if grab_pending {
        sample_grab(state, p, c, a);
    }
    // A cancelled shield fallback may have selected a fresh front grab.
    // Apply the same roll priority before either new packet is emitted.
    if shield_fallback_pending
        && !state.survival.oos.shield_up_b_pending()
        && state.survival.oos.automatic_grab_pending()
    {
        // The old fallback ended; the replacement is a new proposal and
        // must compete under current admission priority, not inherit a lock.
        state.delivery.action_owner.release(Owner::OutOfShield);
        preempt_grab(state, p, c, a);
    }
    sample_roll_read(state, p, c, a);
    if !grab_pending {
        sample_grab(state, p, c, a);
    }
}

/// Advances Kirby's fair follow-up policy using admitted hit observations.
pub(super) fn sample_fair(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        fighter_kind,
        config,
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        combat: CombatFacts { fair_context, .. },
        combo_velocity_y,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ..
    } = *a;
    let fair_allowed = state.delivery.action_owner.allows(Owner::Fair);
    state.combat.fair_output = kirby_followups::fair(
        &mut state.combat.fair_followup,
        kirby_followups::is_kirby(fighter_kind) && config.kirby_fair1_smash,
        !automatic_suspended && !clatter && fair_allowed,
        fair_context,
        combo_velocity_y,
    );
}

/// An incoming-grab defense is sampled once before new offensive
/// choices. Existing committed owners remain protected by allows().
pub(super) fn sample_spot_dodge(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                spacing_held,
                counter_held,
                dodge_lookahead,
                analysis_settings,
                ..
            },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { clatter, tech, .. },
        ..
    } = *p;
    let spot_observation = c.spot_observation;
    let Admission {
        automatic_suspended,
        ..
    } = *a;
    state.survival.spot_output = if let Some((context, targets)) = spot_observation {
        let allowed = grab_dodge_enabled
            && (!automatic_suspended || spacing_held || counter_held)
            && !clatter
            && !own_capture_link
            && state.delivery.action_owner.allows(Owner::GrabDodge);
        let (_previous_target, output, _current_target) = {
            let spot_dodge = &mut state.survival.spot_dodge;
            let action_owner = &mut state.delivery.action_owner;
            let spot = spot_dodge.get_or_insert_with(Default::default);
            let _previous_target = spot.target();
            let dodge = spot.sample_with_shape(
                allowed,
                context,
                targets,
                dodge_lookahead,
                analysis_settings.value(kirby_assist_core::fighters::fighter_tuning::GRAB_DODGE_PADDING, 2.),
                analysis_settings.value(kirby_assist_core::fighters::fighter_tuning::GRAB_DODGE_HEIGHT, 8.),
            );

            // Native dodge startup or a cancelled warning releases its
            // defense-only lock before the ordinary follow-up is sampled.
            if spacing_held || counter_held {
                spot.suspend_response();
            }
            if spot.target().is_none() {
                if spot.punish_pending() {
                    action_owner.handoff(Owner::GrabDodge, Owner::OptionRead);
                } else {
                    action_owner.release(Owner::GrabDodge);
                }
            }
            let output = dodge;
            let target = spot.target();
            (_previous_target, output, target)
        };
        if output.requested != 0 && _previous_target.is_none() {
        } else if _previous_target.is_some()
            && context.status == kirby_assist_core::policies::spot_dodge::ESCAPE
        {
        } else if _previous_target.is_some() && output.owned == 0 {
        }
        output
    } else {
        if let Some(spot) = state.survival.spot_dodge.as_mut() {
            spot.cancel_pending();
            if !grab_dodge_enabled || automatic_suspended || clatter || tech {
                spot.suspend_response();
            }
        }
        ControllerOutput::default()
    };
}

/// Advances the spot-dodge punish policy from current target and action facts.
pub(super) fn sample_spot_punish(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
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
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        dodge_response_ready,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ..
    } = *a;
    // A confirmed own dodge releases Down/Guard before a single Up-B plan.
    // Native-confirmed dodge recovery retains the chained response owner;
    // its neutral wait cannot expose manual inputs or a competing punish.
    let punish_allowed = grab_dodge_enabled
        && !automatic_suspended
        && !own_capture_link
        && !clatter
        && !state.survival.oos.grab_delivery_pending()
        && state.delivery.action_owner.allows(Owner::OptionRead);
    if let Some((context, _, follow)) = rule_observation {
        let spot_dodge = &mut state.survival.spot_dodge;
        let spot_output = &mut state.survival.spot_output;
        let settings_menu = &state.presentation.settings_menu;
        let action_owner = &mut state.delivery.action_owner;
        if let Some(spot) = spot_dodge.as_mut() {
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
            if punish.owned != 0 {
                *spot_output = punish;
            }
            if !spot.punish_pending() && punish.owned == 0 {
                action_owner.release(Owner::OptionRead);
            }
        }
    } else if let Some(spot) = state.survival.spot_dodge.as_mut() {
        spot.suspend_response();
    }
}

// An immediately usable Up-B may replace an unaccepted automatic grab.
// Admission and this handoff share the core selector; cached Grab input
// is cleared before the winning reaction can reach the mapper.
/// Applies higher-priority ownership and safety gates before grab automation.
pub(super) fn preempt_grab(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        needs: ObservationNeeds {
            file_ledge_timeline,
            ..
        },
        policy: ObservationPolicySnapshot { rules_on, .. },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let rule_observation = c.rule_observation;
    let Admission {
        automatic_suspended,
        ledge_priority,
        ..
    } = *a;
    let prioritize_up_b = state.delivery.action_owner.allows(Owner::RollRead)
        && rules_on
        && !automatic_suspended
        && !clatter
        && !file_ledge_timeline
        && !ledge_priority
        && state.survival.spot_output.owned == 0;
    if prioritize_up_b
        && state.survival.oos.automatic_grab_pending()
        && !state.survival.oos.grab_delivery_pending()
    {
        if let Some((context, targets, follow)) = rule_observation {
            let yielded = {
                let rule_engine = &mut state.combat.rule_engine;
                let settings_menu = &state.presentation.settings_menu;
                let oos = &mut state.survival.oos;
                let action_owner = &mut state.delivery.action_owner;
                if let Some(rules) = settings_menu.as_ref().and_then(|m| m.rule_config()) {
                    let engine = rule_engine.get_or_insert_with(Box::default);
                    engine.preempt_automatic_grab(
                        true,
                        rules,
                        context,
                        &targets,
                        follow,
                        oos,
                        action_owner,
                    )
                } else {
                    false
                }
            };
            if yielded {
                state.survival.oos_output = ControllerOutput::default();
            }
        }
    }
}

/// Samples grab eligibility and handoff state using the current admitted facts.
pub(super) fn sample_grab(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        config,
        needs: ObservationNeeds {
            file_ledge_timeline,
            ..
        },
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
                        legacy_close: legacy_grab_close,
                        ..
                    },
                ..
            },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        oos_context,
        oos_follow,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ledge_priority,
        ..
    } = *a;
    let oos_reserved = automatic_suspended && !p.policy.spacing_held
        || state.delivery.action_owner.current_owner() != Some(Owner::OutOfShield)
            && (ledge_priority || file_ledge_timeline);
    let oos_allowed = oos_enabled
        && !own_capture_link
        && (automatic_scope.acquire
            || automatic_scope.follow
            || state.survival.oos.configured_committed()
            || self_shielded
                && matches!(
                    p.tech_obs.assessment.status,
                    kirby_assist_core::fighters::native_states::GUARD_ON
                        | kirby_assist_core::fighters::native_states::GUARD
                        | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
                ))
        && !oos_reserved
        && state.survival.spot_output.owned == 0
        && state.combat.roll_read_output.owned == 0
        && !clatter
        && state.delivery.action_owner.allows(Owner::OutOfShield)
        && !state
            .combat
            .rule_engine
            .as_ref()
            .is_some_and(|r| r.committed());
    state.survival.oos_output = if let Some(context) = oos_context {
        let (lc, targets) = rule_observation
            .map(|(c, t, _)| (c, t))
            .unwrap_or((GameplayContext::default(), [None; 8]));
        let oos = &mut state.survival.oos;
        let settings_menu = &state.presentation.settings_menu;
        let sequences = if p.policy.spacing_held {
            Default::default()
        } else {
            settings_menu.as_ref().map_or(Default::default(), |m| m.automatic_sequences())
        };
        oos.sample_automatic_configured(
            oos_allowed,
            context,
            lc,
            targets,
            oos_follow,
            self_shielded,
            legacy_grab_close,
            Some(f32::from(if self_shielded {
                config.assist.fighter.grab.shield_startup
            } else {
                config.assist.fighter.grab.dash_startup
            })),
            config.assist,
            sequences,
        )
    } else {
        state.survival.oos = Default::default();
        ControllerOutput::default()
    };
    if state.survival.oos.target().is_none() && state.survival.oos_output.owned == 0 {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
}

/// Advances the roll-read policy from target escape and follow-up observations.
pub(super) fn sample_roll_read(state: &mut State, p: &Pass, c: &Collected, a: &Admission) {
    let Pass {
        config,
        needs: ObservationNeeds {
            file_ledge_timeline,
            ..
        },
        policy: ObservationPolicySnapshot { rules_on, .. },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        simple_readiness,
        ..
    } = *c;
    let Admission {
        automatic_suspended,
        ledge_priority,
        ..
    } = *a;
    if !rules_on {
        if automatic_suspended {
            if let Some(e) = state.combat.rule_engine.as_mut() {
                e.cancel();
            }
        } else {
            state.combat.rule_engine = None;
        }
    }
    state.combat.roll_read_output = if let Some((context, targets, follow)) = rule_observation {
        let allowed = rules_on
            && !automatic_suspended
            && !own_capture_link
            && !clatter
            && (state.delivery.action_owner.current_owner() == Some(Owner::RollRead)
                || !file_ledge_timeline && !ledge_priority)
            && state.survival.spot_output.owned == 0
            && !state.survival.oos.grab_delivery_pending()
            && state.delivery.action_owner.allows(Owner::RollRead);
        let state = &mut *state;
        let rules = rules_on
            .then(|| {
                state
                    .presentation
                    .settings_menu
                    .as_ref()
                    .and_then(|m| m.rule_config())
            })
            .flatten();
        kirby_assist_core::policies::reaction_rules::sample_optional_simple(
            &mut state.combat.rule_engine,
            allowed,
            rules,
            config.assist,
            context,
            targets,
            follow,
            simple_readiness,
        )
    } else {
        if let Some(e) = state.combat.rule_engine.as_mut() {
            e.cancel();
        }
        ControllerOutput::default()
    };
}

/// Advances Kirby trip-follow-up state using current target snapshots.
pub(super) fn sample_trip(state: &mut State, p: &Pass, c: &Collected) {
    let Pass {
        flags: AutomaticFlags { trip_kirby, .. },
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let Collected {
        combat: CombatFacts { trip_context, .. },
        ..
    } = *c;
    let trip_allowed = state.delivery.action_owner.allows(Owner::Trip);
    state.combat.trip_output = kirby_followups::trip(
        &mut state.combat.trip_followup,
        trip_kirby,
        !clatter && trip_allowed,
        trip_context,
    );
}
