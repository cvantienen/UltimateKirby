//! Assistance evaluation consumes copied capture facts, never native accessors.
use super::{
    AutoGrabLimits, AutomaticFlags, Collected, DamageFacts, DerivedTechFacts,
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
pub(super) struct DecisionSnapshot<'a> {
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

#[path = "decisions/ledge_sampling.rs"]
mod ledge_sampling;
#[path = "decisions/publication.rs"]
mod publication;
#[path = "decisions/reaction_sampling.rs"]
mod reaction_sampling;

use ledge_sampling::*;
use publication::*;
use reaction_sampling::*;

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


pub(super) fn sample_spacing(state: &mut State, p: &DecisionSnapshot, c: &Collected, tick: i64) {
    let held = p.policy.spacing_allowed && state.spacing_allowed();
    let physical = state.delivery.action_owner.physical_inputs();
    if let Some((config, context, target)) = c.spacing_observation.filter(|(_, context, _)| {
        held && physical.spacing_attack_clear(context.status)
            && !(context.situation == kirby_assist_core::fighters::native_states::situation::GROUND
                && state.combat.manual_jump_fence.pending())
    }) {
        state.combat.spacing.evaluate(tick, config, context, target);
    } else {
        state.suspend_spacing(p.policy.spacing_held);
    }
}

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
    let allowed = p.policy.counter_held
        && state.delivery.action_owner.allows(Owner::Counter)
        && !p.tech_obs.derived.clatter;
    if let Some((config, context, threat)) = c.counter_observation {
        state.combat.counter.evaluate(|counter| {
            let output = counter.sample(allowed, Some(config), context, threat);
            let aim = c
                .counter_aim_direction
                .map_or(ControllerOutput::NONE, |direction| {
                    kirby_assist_core::fighters::lucina::aim_confirmed(
                        p.fighter_kind,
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
    state.delivery.action_owner.set_counter_hold(p.policy.counter_held
        && (state.combat.counter.policy().active() || state.combat.counter.output().owned != 0));
}

/// Other new proposals compete with reflection at the shared selector.
pub(super) fn sample_reflect(state: &mut State, p: &DecisionSnapshot, c: &Collected) {
    let DecisionSnapshot {
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        ..
    } = *p;
    let reflect_observation = c.reflect_observation;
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
pub(super) fn sample_tech_and_mash(state: &mut State, p: &DecisionSnapshot) -> Option<i64> {
    let DecisionSnapshot {
        config,
        object_id,
        own:
            NativeObservationBasics { native: NativeFighterPose { stopped, motion_frame: ledge_motion_frame, motion_kind: own_motion_kind, .. }, .. },
        tech_obs:
            TechObservation { native: NativeTechFacts { clatter_remaining, native_guard, reaction_remaining, .. }, configured: TechConfig { auto_tech_enabled, .. }, derived: DerivedTechFacts { clatter, assessment, tech, .. }, .. },
        ..
    } = *p;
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
    state.survival.floor_history = p.policy.floor_history;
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
                rate: p.own.native.motion_rate,
                stopped,
                remaining_stop: assessment.remaining_stop,
                contact_in: if prepare_guard {
                    assessment.contact_in
                } else {
                    None
                },
                input_delay: p.own.configured.sequence_input_delay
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
