//! Snapshot-only evaluation for the acquisition transaction. Capture completes
//! before this module runs; it consumes copied facts, never native accessors.
use super::{
    AutomaticFlags, CapturedFacts, LedgeFacts, NativeObservationBasics,
    ObservationPolicySnapshot, ObservationPublication, TechObservation,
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
pub(super) struct BattleSnapshot<'a> {
    pub(super) provenance: SnapshotProvenance,
    pub(super) facts: CapturedFacts,
    pub(super) config: &'a Config,
    pub(super) object_id: u32,
    pub(super) fighter_kind: i32,
    pub(super) policy: ObservationPolicySnapshot,
    pub(super) flags: AutomaticFlags,
    pub(super) own: NativeObservationBasics,
    pub(super) tech_obs: TechObservation,
    pub(super) known_statuses: [Option<(u32, i32)>; 16],
    pub(super) grab_clock_opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    pub(super) guard_clock: Option<(u32, kirby_assist_core::policies::autopilot_guard::GuardClock)>,
}

#[derive(Clone, Copy)]
pub(super) struct SnapshotProvenance {
    pub(super) id: kirby_assist_core::shared::observations::observation::SnapshotId,
    pub(super) baseline_captured: Instant,
    pub(super) completed: Instant,
    pub(super) input_tick: i64,
    pub(super) observation_sequence: u64,
}

pub(super) fn sample_spacing(state: &mut State, snapshot: &BattleSnapshot, tick: i64) {
    // Only this snapshot's guard decision may suppress a spacing report.
    let held = snapshot.policy.spacing_allowed
        && state.spacing_allowed()
        && !state.survival.autopilot_guarding;
    if let Some((config, context, target)) = snapshot.facts.spacing_observation.filter(|_| held) {
        state.combat.spacing.evaluate(tick, config, context, target);
    } else {
        state.suspend_spacing(snapshot.policy.spacing_held);
    }
}

pub(super) fn sample_counter(state: &mut State, snapshot: &BattleSnapshot) {
    if snapshot.policy.counter_held
        && state.delivery.action_owner.current_owner() == Some(Owner::GrabDodge)
    {
        state.combat.counter.clear_output();
        return;
    }
    for pose in snapshot.facts.counter_attacker_poses.into_iter().flatten() {
        state.combat.counter.policy_mut().observe_attacker_pose(pose);
    }
    let allowed = snapshot.policy.counter_held
        && snapshot.allows_response(state, Owner::Counter);
    if let Some((config, context, threat)) = snapshot.facts.counter_observation {
        state.combat.counter.evaluate(|counter| {
            let output = counter.sample(allowed, Some(config), context, threat);
            let aim = snapshot.facts.counter_aim_direction.map_or(ControllerOutput::NONE, |direction| {
                kirby_assist_core::fighters::lucina::aim_confirmed(
                    snapshot.fighter_kind,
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
    let reserved = snapshot.policy.counter_held
        && (state.combat.counter.policy().active() || state.combat.counter.output().owned != 0);
    state.delivery.action_owner.set_counter_hold(reserved);
    if !reserved {
        state.delivery.action_owner.release(Owner::Counter);
    }
}

/// Other new proposals compete with reflection at the shared selector.
pub(super) fn sample_reflect(state: &mut State, snapshot: &BattleSnapshot) {
    if let Some((configured, context, threat)) = snapshot.facts.reflect_observation {
        let allowed = snapshot.allows_response(state, Owner::Reflect)
            && !state.combat.grab_handoff.pending();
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
pub(super) fn sample_tech_and_mash(state: &mut State, snapshot: &BattleSnapshot) -> Option<i64> {
    let config = snapshot.config;
    let object_id = snapshot.object_id;
    let pose = snapshot.own.native;
    let stopped = pose.stopped;
    let TechObservation {
        clatter, assessment, tech, clatter_remaining, native_guard, reaction_remaining, auto_tech_enabled,
    } = snapshot.tech_obs;
    // During hitstop, publish neutral mash input. Tech retains native delivery
    // receipts and advances cooldown only from native reaction/motion progress.
    let policy_tick = state.delivery.animation_clock.get_or_insert_with(AnimationClock::default).observe(
        AnimationSample {
            object: object_id,
            status: assessment.status,
            kind: pose.motion_kind,
            frame: pose.motion_frame,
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
    let auto_mash = state.auto_mash_enabled(config.controls.auto_mash);
    if !auto_mash || !config.controls.enabled || (!stopped && !clatter) {
        if let Some(policy) = state.delivery.policy.as_mut() {
            policy.reset();
        }
    } else if let Some(policy_tick) = policy_tick {
        state.delivery.policy.get_or_insert_with(RawAutoControls::default).update(
            kirby_assist_core::live_input::LiveSettings { auto_mash, ..config.controls },
            policy_tick,
            object_id,
            clatter,
        )
    }
    state.survival.floor_history = snapshot.policy.floor_history;
    let guard_held = state.delivery.last_mapped_guard;
    let prepare_guard = !clatter && tech;
    state.survival.tech_output =
        state.survival.tech_input.get_or_insert_with(TechInput::default).sample_with_native_delivery(
            config.controls.enabled && auto_tech_enabled,
            config.controls.takeover,
            config.controls.tech_cooldown,
            TechContext {
                object: object_id,
                status: assessment.status,
                motion: pose.motion_kind,
                frame: pose.motion_frame,
                rate: pose.motion_rate,
                stopped,
                remaining_stop: assessment.remaining_stop,
                contact_in: if prepare_guard { assessment.contact_in } else { None },
                input_delay: snapshot
                    .own.sequence_input_delay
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

// Policy/publication stage: the native reads above are finished. Check the
// session again before updating history, because those reads can re-enter
// hooks. No file loading or JSON parsing belongs in this per-update path.
// The caller holds STATE and the native-query seal. Only copied snapshot facts
// are available below; no native reader or accessor is part of the context.
/// Publishes collected facts only after validating session and observation fences.
pub(super) fn evaluate(
    state: &mut State,
    snapshot: &BattleSnapshot,
    publication: &ObservationPublication,
    observation_sequence: u64,
    now: Instant,
) {
    let stamp = snapshot.provenance;
    if stamp.id != publication.snapshot
        || stamp.id.local != snapshot.object_id
        || stamp.input_tick != publication.tick
        || stamp.observation_sequence != observation_sequence
        || stamp.completed < stamp.baseline_captured
        || now.checked_duration_since(stamp.baseline_captured)
            .is_none_or(|age| age > kirby_assist_core::shared::observations::observation::SNAPSHOT_LIFETIME)
        || stamp.completed > now
    {
        return;
    }
    let object_id = snapshot.object_id;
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
    state.delivery.trace.observe_startup(publication.snapshot, snapshot.fighter_kind, snapshot.own.native.status);
    observe_known_statuses(state, snapshot);
    // Only new, current observations can expire a stalled shield tail.
    if let Some(guard) = state.survival.guard_hold.as_mut() {
        guard.begin_update();
    }
    // Expire interrupted grabs before admitting any new policy. The mapper
    // must see the same reservation that the policy sampler saw.
    let mut context = snapshot.own.gameplay_context();
    context.stopped |= snapshot.tech_obs.clatter;
    let handoff = &mut state.combat.grab_handoff;
    handoff.observe_native(true, Some(context));
    handoff.observe_enemy_progress(context, snapshot.grab_clock_opponent);
    release_completed_owners(state, snapshot);
    state.delivery.action_owner.set_grab_wait(state.combat.grab_handoff.pending());
    publish_damage_contexts(state, snapshot, tick);
    let policy_tick = sample_tech_and_mash(state, snapshot);
    publish_manual_context(state, snapshot);
    sample_ledge(state, snapshot, tick);
    admit_automatic(state, snapshot);
    sample_reactions(state, snapshot);
    let combo_enabled = state.presentation.settings_menu.as_ref()
        .and_then(|m| m.for_fighter(snapshot.fighter_kind))
        .is_some_and(|m| m.combo_assist());
    state.combat.kirby.sample(
        snapshot.fighter_kind,
        combo_enabled,
        snapshot.policy.analysis_settings.get(kirby_assist_core::config::fighter::FAIR_FOLLOWUP) == 1.,
        snapshot.flags.trip_kirby,
        [
            snapshot.allows_response(state, Owner::Fair),
            snapshot.allows_response(state, Owner::Trip),
        ],
        snapshot.facts.combat.fair_context,
        snapshot.facts.combo_velocity_y,
        snapshot.facts.combat.trip_context,
    );
    if state.delivery.trace.enabled() {
        use kirby_assist_core::fighters::native_states::status;
        let c = &snapshot.facts.combat.trip_context;
        let d = &mut state.delivery.trace.training;
        if matches!(c.status, status::ATTACK_LW3 | status::ATTACK_S3 | status::ATTACK_HI3) {
            d.tilt = Some(match c.status {
                status::ATTACK_LW3 => "Down tilt",
                status::ATTACK_S3 => "Forward tilt",
                _ => "Up tilt",
            });
            if c.frame < 1. {
                d.trip = Some(if !c.kirby || c.status == status::ATTACK_HI3 { "Inactive" }
                    else if !combo_enabled { "Combos off" } else { "No trip" });
                d.trip_contact = None;
                d.buffer_frame = None;
                d.smash = None;
            }
            if c.kirby && c.smash_buffer_open && c.status != status::ATTACK_HI3 {
                d.buffer_frame.get_or_insert(c.frame as u16);
            }
            if let Some(t) = c.targets.iter().flatten().find(|t| matches!(t.status, status::SLIP..=status::SLIP_WAIT)) {
                if t.hit_confirmed || d.trip_contact.is_none() {
                    d.trip_contact = Some(if !t.hit_confirmed { "No matching hit" }
                        else if !t.grounded { "Target airborne" }
                        else if !t.nearby(c.facing) { "Outside reach" }
                        else { "Grounded hit" });
                }
                if state.combat.kirby.trip_followup.as_ref().is_some_and(|t| t.watching()) {
                    d.trip = Some("Confirmed");
                } else if d.trip != Some("Confirmed") && combo_enabled {
                    d.trip = Some("Slip unconfirmed");
                }
            } else if c.targets.iter().flatten().any(|t| t.hit_confirmed) {
                d.trip = Some("Hit without slip");
            }
        }
        if state.combat.kirby.trip_output.requested != 0 {
            d.smash = Some("Input requested");
        } else if d.smash.is_some() && matches!(c.status, status::ATTACK_S4_START..=status::ATTACK_S4) {
            d.smash = Some("Startup observed");
        }
    }
    if state.combat.kirby.fair_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Fair);
    }
    if state.combat.kirby.trip_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Trip);
    }
    if let Some(context) = snapshot.facts.ledge.guard_context {
        sample_defensive_guard(state, snapshot, &context);
    } else {
        state.delivery.action_owner.set_guard_threat(false);
        state.survival.clear_guard();
    }
    if state.survival.oos.passive_guard()
        && snapshot.facts.oos_context.is_some_and(|shield| shield.threatened || !shield.shield_ready)
    {
        state.delivery.action_owner.set_guard_threat(true);
    }
    sample_spacing(state, snapshot, tick);
    sample_reflect(state, snapshot);
    sample_counter(state, snapshot);
    state.delivery.mash_stick = if policy_tick.is_none() {
        None
    } else {
        state.delivery.policy.as_ref().and_then(RawAutoControls::mash_stick)
    };
    state.delivery.evaluated_snapshot = Some(publication.snapshot);
    state.delivery.request_seen = Some(now);
}

// Release completed reservations before sampling new candidates, so a finished
// tape cannot reject the next legal action or add an unnecessary release frame.
pub(super) fn release_completed_owners(state: &mut State, snapshot: &BattleSnapshot) {
    // A skipped projectile scan must not hide confirmation or a forced interruption.
    if state.combat.reflector.policy().active() {
        use kirby_assist_core::fighters::{game_and_watch, native_states};
        let pose = snapshot.own.native;
        let recovery = native_states::airborne_damage_input(
            pose.status, pose.situation, snapshot.tech_obs.reaction_remaining,
        );
        if snapshot.flags.capture_link || snapshot.tech_obs.clatter
            || game_and_watch::bucket(pose.status)
            || !game_and_watch::input_ready(pose.status, pose.situation, recovery)
        {
            state.combat.reflector.cancel();
            state.delivery.action_owner.release(Owner::Reflect);
        }
    }
    if !state.combat.reactions.policy().is_some_and(|engine| engine.committed()) {
        state.delivery.action_owner.release(Owner::RollRead);
    }
    if state.survival.oos.policy().target().is_none() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    if state.combat.counter.policy_mut().finished(
        snapshot.tech_obs.assessment.status,
        snapshot.own.native.motion_frame,
    ) {
        state.combat.counter.clear_output();
        state.delivery.action_owner.release(Owner::Counter);
    }
}

// Reuse facts already read by active analyses. Missing targets are not
// evidence of a new event; a known native status change is. This adds
// no roster pass or native queries and prevents duplicate/stale reads.
/// Feeds cached status transitions into policies without repeating native reads.
pub(super) fn observe_known_statuses(state: &mut State, snapshot: &BattleSnapshot) {
    use kirby_assist_core::fighters::native_states::{airborne_damage, DAMAGE_INPUT_BUFFER_FRAMES};
    // A missing threat or lost arbitration can cancel a proposal in the same
    // recovery. Only observed fighter progress can rearm the next recovery.
    let pose = snapshot.own.native;
    if !airborne_damage(pose.status, pose.situation)
        || snapshot.tech_obs.reaction_remaining.is_some_and(|frames| {
            frames.is_finite() && frames > DAMAGE_INPUT_BUFFER_FRAMES
        })
    {
        state.combat.reflector.end_recovery();
        state.combat.counter.policy_mut().end_recovery();
    }
    let known_statuses = &snapshot.known_statuses;
    if let Some(engine) = state.combat.reactions.policy_mut() {
        engine.observe_statuses(known_statuses);
    }
}

/// Publishes the hitstop SDI/DI contexts and marks this input update as evaluated.
pub(super) fn publish_damage_contexts(state: &mut State, snapshot: &BattleSnapshot, tick: i64) {
    let object_id = snapshot.object_id;
    let damage = &snapshot.facts.damage;
    state.survival.sdi_context = Some(damage.sdi_context);
    state.survival.di_context = damage.di_context;
    state.survival.damage_geometry = damage.geometry;
    state.survival.damage_safety = damage.safety;
    state.survival.damage_trajectory = damage.trajectory;
    state.session_route.observed_object = Some(object_id);
    state.delivery.evaluated_tick = Some(tick);
}

/// Publishes the current manual-control context and input epoch.
pub(super) fn publish_manual_context(state: &mut State, snapshot: &BattleSnapshot) {
    let stopped = snapshot.own.native.stopped;
    let TechObservation { clatter, assessment, .. } = snapshot.tech_obs;
    state.combat.manual_context = Some(snapshot.facts.manual_context);
    state.combat.posture_target = snapshot.facts.posture.target;
    state.combat.posture_floor_safe = snapshot.facts.posture.floor_safe;
    state.combat.turbo_ready =
        !clatter && turbo_movement_allowed(assessment.status, assessment.situation, stopped);
}

/// Ledge, trump and defensive-guard sampling for the observation's own context.
pub(super) fn sample_ledge(state: &mut State, snapshot: &BattleSnapshot, tick: i64) {
    let Some((mut context, opponent, edge)) = snapshot.facts.ledge.observation else {
        reset_ledge_outputs(state);
        return;
    };
    let previewing = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|m| m.preview_slot().is_some());
    context.can_act = state.combat.turbo_ready;
    sample_trump(state, snapshot, context, edge, tick);
    sample_ledge_response(state, snapshot, &mut context, opponent, previewing, tick);
}

/// Discard stale movement and trump input while preserving ledge visit history.
pub(super) fn reset_ledge_outputs(state: &mut State) {
    state.delivery.action_owner.release(Owner::Trump);
    if !state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending) {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    state.combat.ledge.clear_output();
    state.combat.trump_output = ControllerOutput::default();
    state.combat.trump = None; // Clear released Down history without native reads.
}

/// Updates ledge-trump timing from the current ledge and edge snapshot.facts.
pub(super) fn sample_trump(
    state: &mut State,
    snapshot: &BattleSnapshot,
    context: GameplayContext,
    edge: Option<[f32; 2]>,
    tick: i64,
) {
    let clatter = snapshot.tech_obs.clatter;
    let trump_held = state
        .presentation
        .settings_menu
        .as_ref()
        .is_some_and(|menu| menu.ledge_trump_held());
    let trump_allowed = state.delivery.action_owner.allows(Owner::Trump);
    state.combat.trump_output = state.combat.trump.get_or_insert_with(LedgeTrump::default).sample(
        trump_allowed,
        tick,
        trump_held,
        GameplayContext { gameplay: !clatter, ..context },
        edge,
    );
    if state.combat.trump_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Trump);
    }
}

/// Samples ledge responses after checking outstanding delivery receipts.
pub(super) fn sample_ledge_response(
    state: &mut State,
    snapshot: &BattleSnapshot,
    context: &mut GameplayContext,
    opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    previewing: bool,
    tick: i64,
) {
    let stopped = snapshot.own.native.stopped;
    let TechObservation { clatter, assessment, .. } = snapshot.tech_obs;
    let config = snapshot.config;
    let receipt_pending = state.combat.grab_handoff.pending()
        || state.survival.oos.policy().grab_delivery_pending()
        || state.survival.oos.policy().up_b_receipt_pending()
        || state.combat.reactions.policy().is_some_and(|rule| rule.up_b_receipt_pending())
        || state.survival.spot_dodge.policy().is_some_and(|dodge| {
            dodge.grab_delivery_pending() || dodge.up_b_receipt_pending()
        });
    let pending = state.combat.ledge_active && !receipt_pending
        && opponent.is_some_and(|enemy| state.combat.ledge_visits.pending_response(
            config.assist, GameplayContext { held: true, ..*context }, enemy,
        ));
    if receipt_pending && !state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending) {
        state.combat.ledge.clear_output();
        return;
    }
    if pending {
        if let Some(owner) = state.delivery.action_owner.current_owner()
            .filter(|owner| !state.delivery.action_owner.protected(*owner)
                && kirby_assist_core::shared::controller::mode_rules::ModeRules::ledge_displaces(*owner))
        {
            state.cancel_rejected_sequence(owner);
        }
    }
    if state.combat.ledge_active && !state.delivery.action_owner.allows(Owner::Ledge) {
        state.combat.ledge.clear_output();
        return;
    }
    let held = state.combat.ledge_active;
    // Preparation stays grounded. Continue only a policy-started hop and
    // keep ownership through attack/shield/grab animations; mash/tech keep their existing priority.
    // The policy can preserve ZR during native guard hitstop.
    let grounded = assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (state.combat.turbo_ready
            || matches!(assessment.status, kirby_assist_core::fighters::native_states::status::GUARD_ON..=kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE | kirby_assist_core::fighters::native_states::status::ATTACK_DASH..=kirby_assist_core::fighters::native_states::status::ATTACK_LW4 | kirby_assist_core::fighters::native_states::status::CATCH..=kirby_assist_core::fighters::native_states::status::CATCH_ATTACK));
    let owned_jump = state.combat.ledge.policy().is_some_and(|trap| trap.owns_jump_state(assessment.status));
    let can_control = !stopped && !clatter && (grounded || owned_jump);
    // can_act permits a new grounded action. can_control also covers
    // our ongoing shield/tilt/dash attack/grab, allowing ownership without repeatedly
    // launching actions during recovery. Do not collapse these flags.
    context.held = held;
    context.can_control = can_control;
    {
        let state = &mut *state;
        let before = state.combat.ledge_visits.visit_epoch();
        let visits = &mut state.combat.ledge_visits;
        state.combat.ledge.evaluate(|trap| trap.sample_with_visits(
            visits, config.assist, tick, *context, opponent,
        ));
        if state.combat.ledge_visits.visit_epoch() != before {
            // A new ledge visit invalidates the previous approach shield
            // tail, even when our stationary guard clock cannot advance.
            state.survival.guard_hold = None;
            state.survival.autopilot_guarding = false;
        }
    }
    // Completion hands ownership back before the general reaction pass.
    // Keep the final emitted input protected until its frame is delivered.
    let reserve = state.combat.ledge_active
        && state.combat.ledge.policy().is_some_and(|trap| {
            trap.committed_input_pending() || state.combat.ledge.output().owned != 0
        });
    if !reserve {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    if previewing {
        if let Some(trap) = state.combat.ledge.policy().filter(|trap| trap.manual_after_response()) {
            if let Some(menu) = state.presentation.settings_menu.as_mut() {
                menu.record_preview_result(trap.preview_result());
            }
        }
    }
}

/// Advances defensive guard state using admitted threat and action facts.
pub(super) fn sample_defensive_guard(
    state: &mut State,
    snapshot: &BattleSnapshot,
    context: &GameplayContext,
) {
    let stopped = snapshot.own.native.stopped;
    let clatter = snapshot.tech_obs.clatter;
    let LedgeFacts { guard_ready, guard_threat, .. } = snapshot.facts.ledge;
    // Guard all incoming options while watching/after a response.
    // Committed authored timelines keep their literal controls.
    // Never replace a requested punish input, committed move, capture
    // handback, trump, or a higher-priority mash/tech response.
    let passive_plan = state.combat.ledge.policy().is_none_or(|trap| !trap.committed_input_pending());
    let defense_eligible = state.delivery.action_owner.allows_after_release(Owner::Defense, Owner::Ledge)
        && state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_shield_active())
        && passive_plan
        && context.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && !clatter
        && state.combat.ledge.output().owned == 0
        && state.combat.ledge.output().requested == 0;
    // One shared ground assessment and one guard clock for every mode.
    // A missing optional spacing sample must never erase a live threat.
    let guard_status = kirby_assist_core::policies::out_of_shield::shield_action_status(
        context.status, context.shield_stun_frames,
    );
    let hand_back = !guard_threat && !stopped
        && guard_status != kirby_assist_core::fighters::native_states::GUARD_DAMAGE
        && state.delivery.action_owner.physical_inputs().manual_shield_action();
    let defense_eligible = defense_eligible && !hand_back;
    let guard_eligible = defense_eligible && guard_ready;
    state.delivery.action_owner.set_guard_threat(guard_eligible && guard_threat);
    state.survival.autopilot_guarding = state
        .survival
        .guard_hold
        .get_or_insert_with(kirby_assist_core::policies::autopilot_guard::GuardHold::default)
        .sample_when_ready(
            defense_eligible,
            guard_eligible,
            guard_threat,
            kirby_assist_core::policies::autopilot_guard::GuardClock {
                status: guard_status,
                motion: context.motion_kind,
                frame: context.motion_frame,
                rate: context.motion_rate,
                stopped,
            },
            snapshot.policy.analysis_settings.get(kirby_assist_core::config::fighter::SHIELD_HOLD),
            if guard_eligible
                && matches!(
                    guard_status,
                    kirby_assist_core::fighters::native_states::GUARD_ON
                        | kirby_assist_core::fighters::native_states::GUARD
                )
            {
                snapshot.guard_clock
            } else {
                None
            },
        );
    state.survival.guard_output = if state.survival.autopilot_guarding {
        ControllerOutput {
            consume_trigger: true,
            requested: MAPPER_ZR,
            owned: kirby_assist_core::shared::native_input::ASSIST_BUTTONS
                | kirby_assist_core::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS
                | kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_DIRECTIONS,
            stick: Some([0.0, 0.0]),
            native_short_hop: false,
        }
    } else {
        ControllerOutput::default()
    };
}

/// Refresh reservations once per native snapshot. A final ledge release
/// still owns its packet. Idle watches alone never reserve an action.
pub(super) fn admit_automatic(state: &mut State, snapshot: &BattleSnapshot) {
    let ledge = &state.combat.ledge;
    let reserved = state.combat.ledge_active && (ledge.output().owned != 0
        || ledge.policy().is_some_and(LedgeTrap::committed_input_pending));
    let finished = state.combat.ledge_active && !reserved && !snapshot.policy.counter_held
        && ledge.policy().is_some_and(LedgeTrap::manual_after_response)
        && ledge.output().requested == 0
        && ledge.output().stick.is_none_or(|stick| stick == [0.; 2]);
    let preview = state.presentation.settings_menu.as_ref()
        .is_some_and(|menu| menu.reserves_automatic_modes());
    let owner = &mut state.delivery.action_owner;
    owner.set_ledge_priority(reserved);
    owner.set_automatic_suspended(reserved || !finished && (snapshot.policy.automatic_suspended || preview));
}

impl BattleSnapshot<'_> {
    /// Capture and mash take precedence over all automatic reactions.
    fn allows_response(&self, state: &State, owner: Owner) -> bool {
        !self.flags.capture_link
            && !self.tech_obs.clatter
            && state.delivery.action_owner.allows(owner)
    }
}

/// Each policy samples once. A confirmed dodge can start its follow-up,
/// and a failed shield fallback may produce a new, unsubmitted grab.
pub(super) fn sample_reactions(state: &mut State, snapshot: &BattleSnapshot) {
    sample_spot_dodge(state, snapshot);
    sample_grab_dodge_followup(state, snapshot);
    let fallback = state.survival.oos.policy().shield_up_b_pending();
    sample_grab(state, snapshot);
    if fallback && state.survival.oos.policy().automatic_grab_pending() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
    sample_roll_read(state, snapshot);
}

/// An incoming-grab defense is sampled once before new offensive
/// choices. Existing committed owners remain protected by allows().
pub(super) fn sample_spot_dodge(state: &mut State, snapshot: &BattleSnapshot) {
    let enabled = snapshot.policy.grab_dodge_enabled;
    let tech = snapshot.tech_obs.tech;
    if let Some(([padding, height], context, targets)) = snapshot.facts.spot_observation {
        let allowed = enabled && !tech && snapshot.allows_response(state, Owner::GrabDodge);
        let action_owner = &mut state.delivery.action_owner;
        state.survival.spot_dodge.evaluate(|spot| {
            // Catch can end on the same update that confirms our dodge.
            let confirming = context.status == kirby_assist_core::fighters::native_states::ESCAPE;
            if !confirming {
                spot.observe_statuses(&snapshot.known_statuses);
            }
            let output = spot.sample_with_shape(
                allowed,
                context,
                targets,
                snapshot.policy.dodge_lookahead,
                padding,
                height,
            );
            if confirming {
                spot.observe_statuses(&snapshot.known_statuses);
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
            spot.observe_statuses(&snapshot.known_statuses);
            if !enabled || snapshot.tech_obs.clatter || tech {
                spot.suspend_response();
            }
        }
        state.survival.spot_dodge.clear_output();
        state.delivery.action_owner.release(Owner::GrabDodge);
    }
}

/// Advances the spot-dodge punish policy from current target and action facts.
pub(super) fn sample_grab_dodge_followup(state: &mut State, snapshot: &BattleSnapshot) {
    let punish_allowed = snapshot.policy.grab_dodge_enabled
        && snapshot.allows_response(state, Owner::OptionRead)
        && !state.survival.oos.policy().grab_delivery_pending();
    if let Some((mut context, _, follow)) = snapshot.facts.rule_observation {
        if !snapshot.policy.dodge_direct_up_b {
            context.can_act = snapshot.facts.dodge_response_ready;
        }
        let spot_dodge = &mut state.survival.spot_dodge;
        let settings_menu = &state.presentation.settings_menu;
        let action_owner = &mut state.delivery.action_owner;
        spot_dodge.evaluate_punish(|spot| {
            let sequence = settings_menu.as_ref().and_then(|m| m.grab_dodge_sequence());
            let punish = spot.punish_automatic(
                punish_allowed, sequence, snapshot.config.assist, context, follow,
            );
            if !spot.punish_pending() && punish.owned == 0 {
                action_owner.release(Owner::OptionRead);
            }
            punish
        });
    } else {
        if let Some(spot) = state.survival.spot_dodge.policy_mut() {
            spot.suspend_response();
        }
        state.delivery.action_owner.release(Owner::OptionRead);
    }
}

/// Samples grab eligibility and handoff state using the current admitted facts.
pub(super) fn sample_grab(state: &mut State, snapshot: &BattleSnapshot) {
    let policy = &snapshot.policy;
    let status = snapshot.own.native.status;
    let assist = snapshot.config.assist;
    let watching_shield = policy.self_shielded
        && kirby_assist_core::policies::out_of_shield::shielding(status);
    // A ledge tape that is holding shield owns the block and its cancel.
    // Otherwise passive OOS wins during hitstop, discards the tape and
    // then has no eligible grab when the ledge attacker crosses behind us.
    if watching_shield && state.combat.ledge_active
        && state.combat.ledge.policy().is_some_and(LedgeTrap::committed_input_pending)
        && !state.survival.oos.policy().configured_committed()
        && !state.survival.oos.policy().grab_delivery_pending()
        && !state.survival.oos.policy().up_b_receipt_pending()
    {
        state.survival.oos.reset();
        state.delivery.action_owner.release(Owner::OutOfShield);
        return;
    }
    let eligible = policy.oos_enabled
        && snapshot.allows_response(state, Owner::OutOfShield)
        && (snapshot.flags.scope.observe_targets()
            || state.survival.oos.policy().configured_committed()
            || watching_shield);
    if let Some(context) = snapshot.facts.oos_context {
        // Target scans pause during shieldstun. The local pose still carries
        // the hitstop and stun clocks needed to keep an existing shield up.
        let (mut gameplay_context, targets, oos_follow) = snapshot.facts.rule_observation
            .unwrap_or_else(|| (snapshot.own.gameplay_context(), [None; 8], None));
        let settings_menu = &state.presentation.settings_menu;
        let oos_allowed = state.survival.oos.admit_response(eligible, status, context, &mut gameplay_context);
        let sequences = settings_menu.as_ref()
            .map_or(Default::default(), |m| m.automatic_sequences());
        state.survival.oos.evaluate(|oos| oos.sample_automatic_configured(
            oos_allowed,
            context,
            gameplay_context,
            targets,
            oos_follow,
            policy.self_shielded,
            snapshot.flags.fallback_grab_range,
            Some(f32::from(assist.fighter.grab.shield_startup)),
            assist,
            sequences,
        ));
    } else {
        state.survival.oos.reset();
    }
    if state.survival.oos.policy().target().is_none() && state.survival.oos.output().owned == 0 {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
}

/// Advances the roll-read policy from target escape and follow-up snapshot.facts.
pub(super) fn sample_roll_read(state: &mut State, snapshot: &BattleSnapshot) {
    if !snapshot.policy.rules_on {
        state.combat.reactions.reset();
    } else if let Some((context, targets, follow)) = snapshot.facts.rule_observation {
        let shield = &state.survival.oos;
        let allowed = snapshot.allows_response(state, Owner::RollRead)
            && (!shield.policy().reserves_input(shield.output()) || shield.passive_guard());
        let rules = state.presentation.settings_menu.as_ref().and_then(|m| m.rule_config());
        // Finishing a protected tape must not start another event during a held mode.
        let readiness = if state.delivery.action_owner.rules().admits(Owner::RollRead) {
            snapshot.facts.simple_readiness
        } else {
            [false; 3]
        };
        let previous = state.combat.reactions.policy().map(|engine| engine.generation());
        state.combat.reactions.evaluate(|engine| kirby_assist_core::policies::reaction_rules::sample_optional_simple(
            engine,
            allowed,
            rules,
            snapshot.config.assist,
            context,
            targets,
            follow,
            readiness,
        ));
        if previous != state.combat.reactions.policy().map(|engine| engine.generation()) {
            state.delivery.action_owner.release(Owner::RollRead);
        }
    } else {
        state.combat.reactions.cancel();
    }
    if !state.combat.reactions.reserves_input() {
        state.delivery.action_owner.release(Owner::RollRead);
    }
}
