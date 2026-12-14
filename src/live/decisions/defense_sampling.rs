//! Spacing, reflection, and counter policy sampling from collected facts.
use super::*;

pub(super) fn sample_spacing(state: &mut State, p: &DecisionSnapshot, c: &Collected, tick: i64) {
    let held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.auto_spacing_held())
        && !state.survival.autopilot_guarding
        && state.survival.oos.output().owned == 0
        && state.delivery.action_owner.allows(Owner::Spacing);
    if let Some((context, target)) = c.spacing_observation.filter(|_| held) {
        let config = p.policy.analysis_settings.auto_spacing(p.fighter_kind);
        let physical = state.delivery.action_owner.physical_inputs();
        if !physical.stationary_assist(context.status) || physical.shield_held() {
            state.combat.spacing.evaluate_manual(
                tick, config, context, target, c.spacing_requires_guard, physical.stick(),
            );
        } else {
            state.combat.spacing.evaluate_emergency(
                tick, config, context, target, c.spacing_requires_guard,
            );
        }
    } else {
        let dodge_interrupt = state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_spacing_held())
            && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge);
        if !dodge_interrupt {
            state.combat.spacing.reset();
        } else {
            state.combat.spacing.suspend_for_dodge();
        }
        state.delivery.action_owner.release(Owner::Spacing);
    }
}

///

pub(super) fn sample_counter(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    if p.policy.counter_held
        && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge)
    {
        state.combat.counter.clear_output();
        return;
    }
    for pose in c.counter_attacker_poses.into_iter().flatten() {
        state
            .combat
            .counter
            .policy_mut()
            .observe_attacker_pose(pose);
    }
    let allowed = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.counter_held())
        && state.delivery.action_owner.allows(Owner::Counter)
        && !p.tech_obs.derived.clatter;
    if let Some((config, context, threat)) = c.counter_observation {
        state.combat.counter.evaluate(|counter| {
            let output = counter.sample(allowed, Some(config), context, threat);
            let aim = c
                .counter_aim_direction
                .map_or(ControllerOutput::NONE, |direction| {
                    kirby_assist_core::fighters::auto_counter::aim_confirmed(
                        p.fighter_kind,
                        context.animation.status,
                        context.animation.kind,
                        counter.confirmed_target().is_some(),
                        direction,
                    )
                });
            if aim.owned != 0 {
                aim
            } else {
                output
            }
        });
    } else {
        state.combat.counter.cancel();
    }
}

/// Advances the reflector policy from the copied projectile threat result.
pub(super) fn sample_reflect(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let reflect_observation = c.reflect_observation;
    if let Some((configured, context, threat)) = reflect_observation {
        // Preparation happens after existing modes. Never admit two new
        // punish inputs on the same observation, nor steal their receipt.
        let allowed = (!state.combat.ledge_active
            || state.delivery.action_owner.current_owner() == Some(Owner::Reflect))
            && state.delivery.action_owner.allows(Owner::Reflect)
            && !clatter
            && state.survival.oos.output().owned == 0
            && !state.survival.oos.policy().grab_delivery_pending()
            && state.combat.reactions.output().owned == 0
            && state.survival.spot_dodge.output().owned == 0
            && state.combat.trip_output.owned == 0
            && state.combat.fair_output.owned == 0
            && state.combat.trump_output.owned == 0
            && state.combat.counter.output().owned == 0;
        state
            .combat
            .reflector
            .evaluate(|reflector| reflector.sample(allowed, Some(configured), context, threat));
    } else {
        state.combat.reflector.missing_observation();
    }
}
