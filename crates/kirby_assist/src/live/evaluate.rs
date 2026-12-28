//! Request only the observations demanded by the current policy. Never hold
//! the state lock while calling into the reader.
use super::*;
use crate::api;
mod decisions;
mod snapshot;
use snapshot::*;

use kirby_assist_core::shared::reliability::Rejection;

pub(super) fn refresh_selected_fighter(index: i32) -> Result<(), Rejection> {
    let config = CONFIG.get().ok_or(Rejection::Interrupted)?;
    let (base, captured) = game::with_current(|s, t| (*s, t)).ok_or(Rejection::Stale)?;
    if base.changing != 0 {
        return Err(if base.changing == 1 { Rejection::StatusChanging } else { Rejection::Unknown });
    }
    if base.index != index || !RUNTIME_ENABLED.load(Ordering::Acquire)
        || (base.training != 0 && TRAINING_PASSTHROUGH.load(Ordering::Acquire))
    {
        return Err(Rejection::Interrupted);
    }
    let (config, publication, needs, mut policy, sequence, tracked, preview) = {
        let mut state = STATE.try_lock().map_err(|_| Rejection::StateBusy)?;
        let (config, publication, needs, policy) = resolve_observation_setup(
            &mut state, index, base.identity(), base.kind, base.status, **config,
        )?;
        (
            config, publication, needs, policy, state.session_route.observation_sequence,
            state
                .combat
                .ledge
                .policy()
                .and_then(LedgeTrap::observation_target)
                .or_else(|| state.delivery.ledge_hint.filter(|&id| {
                    use kirby_assist_core::fighters::native_states::status;
                    needs.observe_ledge && !needs.file_ledge_timeline && base.actors.iter().any(|f| {
                        f.present == 1 && f.id == id && f.stable_combat_pose()
                            && (status::CLIFF_CATCH_MOVE..=status::CLIFF_JUMP3).contains(&f.status)
                    })
                })),
            state
                .presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.preview_slot().is_some()),
        )
    };
    let flags = derive_automatic_flags(&base, &policy);
    let observe_hit = kirby_followups::fair_hit_window(
        policy.automatic_suspended,
        kirby_followups::is_kirby(base.kind),
        policy.analysis_settings.get(kirby_assist_core::config::fighter::FAIR_FOLLOWUP) == 1.,
        base.status,
        base.motion,
    );
    let request = api::Request {
        generation: base.generation,
        update: base.update,
        local: base.local,
        index,
        config: api::CaptureOptions::from(&config),
        flags,
        observe_hit,
        needs,
        policy,
        tracked,
        preview,
    };
    let result = game::snapshot(request);
    let Some((response, counter)) = result.filter(|_| game::complete()) else {
        game::invalidate();
        return Err(Rejection::CaptureFailed);
    };
    policy.floor_history = response.floor_history;
    let snapshot = decisions::BattleSnapshot {
        config: &config,
        object_id: base.local,
        fighter_kind: base.kind,
        policy,
        flags,
        own: response.own,
        tech_obs: response.tech_obs,
        known_statuses: base.statuses(),
        grab_clock_opponent: response.grab_clock_opponent,
        guard_clock: response.guard_clock,
        provenance: decisions::SnapshotProvenance {
            id: base.identity(),
            baseline_captured: captured,
            completed: Instant::now(),
            input_tick: publication.tick,
            observation_sequence: sequence,
        },
        facts: response.facts,
        counter: Some(&counter),
    };
    let mut state = STATE.try_lock().map_err(|_| Rejection::StateBusy)?;
    match decisions::evaluate(&mut state, &snapshot, &publication, sequence, Instant::now()) {
        Some(reason) => Err(reason),
        None => Ok(()),
    }
}
