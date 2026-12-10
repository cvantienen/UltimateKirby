//! Native projectile-reflection and melee-counter facts.
use super::*;

/// Reads native action activity used to distinguish neutral from committed states.
/// # Safety
/// The supplied pass must contain a live validated fighter accessor.

/// Reflector observation: the configured mode, the tracked projectile and its threat.
pub(super) unsafe fn collect_reflect(p: &Pass) -> Option<ReflectObservation> {
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        policy:
            ObservationPolicySnapshot {
                automatic_suspended,
                ..
            },
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let (configured, target, allowed) = STATE.lock().ok().map_or((None, None, false), |s| {
        (
            s.presentation
                .settings_menu
                .as_ref()
                .and_then(|m| m.reflect_config(fighter_kind)),
            s.combat.reflector.policy().target_key(),
            !automatic_suspended && !clatter && s.delivery.action_owner.allows(Owner::Reflect),
        )
    });
    reflect::observe(
        reads,
        object,
        object_id,
        fighter_kind,
        configured,
        target,
        allowed,
    )
}

pub(super) unsafe fn collect_counter_aim(p: &Pass) -> Option<f32> {
    if p.own.native.stopped
        || p.own.native.status != kirby_assist_core::fighters::native_states::status::SPECIAL_LW
        || p.fighter_kind != kirby_assist_core::fighters::fighter_kinds::LUCINA
    {
        return None;
    }
    let mut id = {
        let state = STATE.lock().ok()?;
        let menu = state.presentation.settings_menu.as_ref()?;
        if !menu.counter_held()
            || menu
                .fighter_tuning(p.fighter_kind)
                .get(kirby_assist_core::fighters::fighter_tuning::COUNTER_AIM_AFTER_ACTIVATION)
                != 1.
        {
            return None;
        }
        state.combat.counter.policy().aim_target()?
    };
    if !game::is_active(id) {
        return None;
    }
    let mut enemy = game::module_accessor(id);
    if !game::object_pointer_aligned(enemy) || game::battle_object_id(enemy) != id {
        return None;
    }
    if id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER {
        id = u32::try_from(game::team_owner_id(enemy)).ok()?;
        if id >> 28 != kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER
            || !game::is_active(id)
        {
            return None;
        }
        enemy = game::module_accessor(id);
        if !game::object_pointer_aligned(enemy) || game::battle_object_id(enemy) != id {
            return None;
        }
    }
    if p.reads.team(enemy) == p.reads.team(p.object) {
        return None;
    }
    Some(p.reads.pos_x(enemy) - p.reads.pos_x(p.object))
}

pub(super) unsafe fn collect_counter(p: &Pass) -> Option<CounterObservation> {
    let (configured, allowed) = STATE.lock().ok().map_or((None, false), |s| {
        (
            p.policy.counter_config,
            s.presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.counter_held())
                && !p.tech_obs.derived.clatter
                && s.delivery.action_owner.allows(Owner::Counter),
        )
    });
    counter::observe(
        p.reads,
        p.object,
        p.object_id,
        p.fighter_kind,
        configured,
        allowed,
    )
}
