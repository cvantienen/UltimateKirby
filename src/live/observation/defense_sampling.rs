//! Spacing, reflection, and counter policy sampling from collected facts.
use super::*;

pub(super) fn sample_spacing(state: &mut State, p: &Pass, c: &Collected, tick: i64) {
    let held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.auto_spacing_held())
        && !state.survival.autopilot_guarding
        && state.survival.oos_output.owned == 0
        && state.delivery.action_owner.allows(Owner::Spacing);
    if let Some((context, target)) = c.spacing_observation.filter(|_| held) {
        let config = p.policy.analysis_settings.auto_spacing(p.fighter_kind);
        state.combat.spacing_output = state
            .combat
            .spacing
            .get_or_insert_with(Default::default)
            .sample(tick, true, config, context, target);
    } else {
        let dodge_interrupt = state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_spacing_held())
            && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge);
        if !dodge_interrupt {
            state.combat.spacing = None;
        }
        state.combat.spacing_output = Default::default();
        state.delivery.action_owner.release(Owner::Spacing);
    }
}

///

pub(super) fn sample_counter(state: &mut State, p: &Pass, c: &Collected) {
    if p.policy.counter_held
        && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge)
    {
        state.combat.counter_output = ControllerOutput::default();
        return;
    }
    for pose in c.counter_attacker_poses.into_iter().flatten() {
        state.combat.counter.observe_attacker_pose(pose);
    }
    let allowed = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.counter_held())
        && state.delivery.action_owner.allows(Owner::Counter)
        && !p.tech_obs.clatter;
    state.combat.counter_output = if let Some((config, context, threat)) = c.counter_observation {
        let output = state
            .combat
            .counter
            .sample(allowed, Some(config), context, threat);
        let aim = c
            .counter_aim_direction
            .map_or(ControllerOutput::NONE, |direction| {
                kirby_assist_core::fighters::auto_counter::aim_confirmed(
                    p.fighter_kind,
                    context.animation.status,
                    context.animation.kind,
                    state.combat.counter.confirmed_target().is_some(),
                    direction,
                )
            });
        if aim.owned != 0 {
            aim
        } else {
            output
        }
    } else {
        state.combat.counter.cancel();
        ControllerOutput::default()
    };
}

/// Advances the reflector policy from the copied projectile threat result.
pub(super) fn sample_reflect(state: &mut State, p: &Pass, c: &Collected) {
    let Pass {
        tech_obs: TechObservation { clatter, .. },
        ..
    } = *p;
    let reflect_observation = c.reflect_observation;
    state.combat.reflect_output = if let Some((configured, context, threat)) = reflect_observation {
        // Preparation happens after existing modes. Never admit two new
        // punish inputs on the same observation, nor steal their receipt.
        let allowed = (!state.combat.ledge_active
            || state.delivery.action_owner.current_owner() == Some(Owner::Reflect))
            && state.delivery.action_owner.allows(Owner::Reflect)
            && !clatter
            && state.survival.oos_output.owned == 0
            && !state.survival.oos.grab_delivery_pending()
            && state.combat.roll_read_output.owned == 0
            && state.survival.spot_output.owned == 0
            && state.combat.trip_output.owned == 0
            && state.combat.fair_output.owned == 0
            && state.combat.trump_output.owned == 0
            && state.combat.counter_output.owned == 0;
        state
            .combat
            .reflector
            .sample(allowed, Some(configured), context, threat)
    } else {
        if !state.combat.reflector.awaiting_receipt() {
            state.combat.reflector.cancel();
        }
        ControllerOutput::default()
    };
}
