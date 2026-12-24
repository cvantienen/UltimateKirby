//! Request only the observations demanded by the current policy. Never hold
//! the state lock while calling into the reader.
use super::*;
use crate::api;
mod decisions;
mod snapshot;
use snapshot::*;

pub(super) fn refresh_selected_fighter(index: i32) {
    let Some(config) = CONFIG.get() else { return };
    let Some((base, captured)) = game::with_current(|s, t| (*s, t)) else {
        return;
    };
    if base.changing != 0
        || base.index != index
        || !RUNTIME_ENABLED.load(Ordering::Acquire)
        || (base.training != 0 && TRAINING_PASSTHROUGH.load(Ordering::Acquire))
    {
        return;
    }
    let Some((config, publication, needs, mut policy)) =
        resolve_observation_setup(index, base.identity(), base.kind, base.status, **config)
    else {
        return;
    };
    let Some(sequence) = publication.begin(base.kind) else {
        return;
    };
    let (tracked, preview) = {
        let Ok(state) = STATE.try_lock() else {
            game::invalidate();
            return;
        };
        (
            state
                .combat
                .ledge
                .policy()
                .and_then(LedgeTrap::observation_target),
            state
                .presentation
                .settings_menu
                .as_ref()
                .is_some_and(|m| m.preview_slot().is_some()),
        )
    };
    let request = api::Request {
        generation: base.generation,
        update: base.update,
        local: base.local,
        index,
        config,
        needs,
        policy,
        tracked,
        preview,
    };
    let result: Option<api::Response> = game::call(api::COLLECT, &request);
    let Some(response) = result.filter(|_| game::complete()) else {
        game::invalidate();
        if let Ok(mut state) = STATE.try_lock() {
            if publication.accepts_at(&state, sequence) {
                state.cancel();
            }
        }
        return;
    };
    policy.floor_history = response.floor_history;
    let snapshot = decisions::BattleSnapshot {
        config: &config,
        object_id: base.local,
        fighter_kind: base.kind,
        policy,
        flags: response.flags,
        own: response.own,
        tech_obs: response.tech_obs,
        known_statuses: response.known_statuses,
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
    };
    if let Ok(mut state) = STATE.try_lock() {
        decisions::evaluate(
            &mut state,
            &snapshot,
            &publication,
            sequence,
            Instant::now(),
        );
    }
}
