//! Sample automatic proposals once per observation. The controller selects the winner.
use super::*;

/// Refresh reservations once per native snapshot. A final ledge release
/// still owns its packet. Idle watches alone never reserve an action.
pub(super) fn admit_automatic(state: &mut State, p: &DecisionSnapshot) {
    let ledge = &state.combat.ledge;
    let reserved = state.combat.ledge_active && (ledge.output().owned != 0
        || ledge.policy().is_some_and(LedgeTrap::committed_input_pending));
    let finished = state.combat.ledge_active && !reserved && !p.policy.counter_held
        && ledge.policy().is_some_and(LedgeTrap::manual_after_response)
        && ledge.output().requested == 0
        && ledge.output().stick.is_none_or(|stick| stick == [0.; 2]);
    let preview = state.presentation.settings_menu.as_ref()
        .is_some_and(|menu| menu.reserves_automatic_modes());
    let owner = &mut state.delivery.action_owner;
    owner.set_ledge_priority(reserved);
    owner.set_automatic_suspended(reserved || !finished && (p.policy.automatic_suspended || preview));
}

/// Each policy samples once. A confirmed dodge can start its follow-up,
/// and a failed shield fallback may produce a new, unsubmitted grab.
pub(super) fn sample_reactions(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    sample_spot_dodge(state, p, c);
    sample_grab_dodge_followup(state, p, c);
    let fallback = state.survival.oos.policy().shield_up_b_pending();
    sample_grab(state, p, c);
    if fallback && state.survival.oos.policy().automatic_grab_pending() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    preempt_grab(state, p, c);
    sample_roll_read(state, p, c);
    sample_fair(state, p, c);
}

/// Advances Kirby's fair follow-up policy using admitted hit observations.
pub(super) fn sample_fair(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        fighter_kind,
        config,
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let Collected {
        combat: CombatFacts { fair_context, .. },
        combo_velocity_y,
        ..
    } = *c;
    let fair_allowed = state.delivery.action_owner.allows(Owner::Fair);
    state.combat.fair_output = kirby_followups::fair(
        &mut state.combat.fair_followup,
        kirby_followups::is_kirby(fighter_kind) && config.kirby_fair1_smash
            && state.presentation.settings_menu.as_ref().is_none_or(|m| m.combo_assist()),
        !clatter && fair_allowed,
        fair_context,
        combo_velocity_y,
    );
}

/// An incoming-grab defense is sampled once before new offensive
/// choices. Existing committed owners remain protected by allows().
pub(super) fn sample_spot_dodge(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                counter_held,
                dodge_lookahead,
                ..
            },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, tech, .. }, .. },
        ..
    } = *p;
    let spot_observation = c.spot_observation;
    let automatic_suspended = state.delivery.action_owner.automatic_suspended();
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
            if automatic_suspended || counter_held {
                spot.suspend_response();
            }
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
            if !grab_dodge_enabled || automatic_suspended || clatter || tech {
                spot.suspend_response();
            }
        }
        state.survival.spot_dodge.clear_output();
    }
}

/// Advances the spot-dodge punish policy from current target and action facts.
pub(super) fn sample_grab_dodge_followup(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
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
    } = *p;
    let Collected {
        rule_observation,
        dodge_response_ready,
        ..
    } = *c;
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
    } else if let Some(spot) = state.survival.spot_dodge.policy_mut() {
        spot.suspend_response();
    }
}

/// The only attack-specific handoff happens before a grab is submitted.
/// After delivery the native receipt owns the decision until confirmation or expiry.
fn preempt_grab(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    if !p.policy.rules_on || p.tech_obs.derived.clatter || p.flags.capture_link
        || p.needs.file_ledge_timeline || !state.survival.oos.policy().automatic_grab_pending()
        || state.survival.oos.policy().grab_delivery_pending()
    {
        return;
    }
    let Some((context, targets, follow)) = c.rule_observation else { return };
    let Some(rules) = state.presentation.settings_menu.as_ref().and_then(|m| m.rule_config())
        else { return };
    if state.combat.reactions.acquire_policy().preempt_automatic_grab(
        true, rules, p.fighter_kind, context, c.simple_readiness, &targets, follow,
        state.survival.oos.policy_mut(), &mut state.delivery.action_owner,
    ) {
        state.survival.oos.clear_output();
    }
}

/// Samples grab eligibility and handoff state using the current admitted facts.
pub(super) fn sample_grab(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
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
                        fallback_grab_range,
                    },
                ..
            },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        oos_context,
        oos_follow,
        ..
    } = *c;
    let oos_reserved = file_ledge_timeline
        && state.delivery.action_owner.current_owner() != Some(Owner::OutOfShield);
    let oos_allowed = oos_enabled
        && !own_capture_link
        && (automatic_scope.acquire
            || automatic_scope.follow
            || state.survival.oos.policy().configured_committed()
            || self_shielded
                && matches!(
                    p.tech_obs.derived.assessment.status,
                    kirby_assist_core::fighters::native_states::GUARD_ON
                        | kirby_assist_core::fighters::native_states::GUARD
                        | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
                ))
        && !oos_reserved
        && !clatter
        && state.delivery.action_owner.allows(Owner::OutOfShield);
    if let Some(mut context) = oos_context {
        let (lc, targets) = rule_observation
            .map(|(c, t, _)| (c, t))
            .unwrap_or((GameplayContext::default(), [None; 8]));
        // Don't reacquire a guard or start an automatic response over an
        // explicit shield cancel. Already delivered actions keep their receipts.
        let hand_back = !context.threatened && !context.stopped && !lc.stopped
            && kirby_assist_core::policies::out_of_shield::ground_grab_state(
                kirby_assist_core::policies::out_of_shield::shield_action_status(
                    context.status, lc.shield_stun_frames,
                ),
            )
            && state.survival.oos.policy().target().is_none()
            && state.delivery.action_owner.physical_inputs().manual_shield_action();
        let oos_allowed = oos_allowed && !hand_back;
        let settings_menu = &state.presentation.settings_menu;
        if settings_menu.as_ref().is_some_and(|m| !m.auto_grab_enabled()) {
            context.can_grab = false;
            if state.survival.oos.policy().automatic_grab_pending() {
                state.survival.oos.suspend_automatic();
            }
        }
        let sequences = settings_menu.as_ref()
            .map_or(Default::default(), |m| m.automatic_sequences());
        state.survival.oos.evaluate(|oos| oos.sample_automatic_configured(
            oos_allowed,
            context,
            lc,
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
pub(super) fn sample_roll_read(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        config,
        policy: ObservationPolicySnapshot { rules_on, .. },
        flags: AutomaticFlags {
            capture_link: own_capture_link,
            ..
        },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let Collected {
        rule_observation,
        simple_readiness,
        ..
    } = *c;
    if !rules_on {
        if state.delivery.action_owner.automatic_suspended() {
            if let Some(e) = state.combat.reactions.policy_mut() {
                e.suspend();
            }
        } else {
            state.combat.reactions.reset();
        }
    }
    if let Some((context, targets, follow)) = rule_observation {
        let allowed = rules_on
            && !own_capture_link
            && !clatter
            && (state.delivery.action_owner.current_owner() == Some(Owner::RollRead)
                || !state.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active))
            && !state.survival.oos.policy().grab_delivery_pending()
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
    }
}

/// Advances Kirby trip-follow-up state using current target snapshots.
pub(super) fn sample_trip(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        flags: AutomaticFlags { trip_kirby, .. },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let Collected {
        combat: CombatFacts { trip_context, .. },
        ..
    } = *c;
    let trip_allowed = state.delivery.action_owner.allows(Owner::Trip);
    state.combat.trip_output = kirby_followups::trip(
        &mut state.combat.trip_followup,
        trip_kirby && state.presentation.settings_menu.as_ref().is_none_or(|m| m.combo_assist()),
        !clatter && trip_allowed,
        trip_context,
    );
}
