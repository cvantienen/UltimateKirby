//! Assistance evaluation consumes copied capture facts, never native accessors.
use super::{
    AutoGrabLimits, AutomaticFlags, Collected, CombatFacts, DamageFacts, DerivedTechFacts,
    LedgeFacts, NativeFighterPose, NativeObservationBasics, NativeTechFacts, ObservationNeeds,
    ObservationPolicySnapshot, ObservationPublication, PostureFacts, TechConfig, TechObservation,
};
use crate::live::{kirby_followups, State, CONTROLLER_SAMPLE_LIFETIME};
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
pub(super) struct DecisionSnapshot<'a> {
    pub(super) config: &'a Config,
    pub(super) object_id: u32,
    pub(super) fighter_kind: i32,
    pub(super) needs: ObservationNeeds,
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

#[path = "decisions/defense_sampling.rs"]
mod defense_sampling;
#[path = "decisions/ledge_sampling.rs"]
mod ledge_sampling;
#[path = "decisions/publication.rs"]
mod publication;
#[path = "decisions/reaction_sampling.rs"]
mod reaction_sampling;
#[path = "decisions/survival_sampling.rs"]
mod survival_sampling;

use defense_sampling::*;
use ledge_sampling::*;
use publication::*;
use reaction_sampling::*;
use survival_sampling::*;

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
    pub(super) context: DecisionSnapshot<'a>,
    pub(super) facts: Collected,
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
            .is_none_or(|age| age > std::time::Duration::from_millis(35))
        || snapshot.provenance.completed > now
    {
        return;
    }
    let timing = snapshot.context.config.decision_trace_enabled.then(Instant::now);
    publish_observation(
        state,
        &snapshot.context,
        &snapshot.facts,
        publication,
        observation_sequence,
        now,
    );
    if let Some(start) = timing {
        state.delivery.latency.observe(start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64);
    }
}
