//! Snapshot-only evaluation for the acquisition transaction. Capture completes
//! before this module runs; it consumes copied facts, never native accessors.
use super::{
    AutomaticFlags, CapturedFacts, LedgeFacts, NativeObservationBasics,
    ObservationPolicySnapshot, ObservationPublication, TechObservation,
};
use crate::live::{State, CONTROLLER_SAMPLE_LIFETIME};
use kirby_assist_core::live_input::{LiveConfig as Config, RawAutoControls};
use kirby_assist_core::manual_controls::turbo_movement_allowed;
use kirby_assist_core::fighters::kirby::{self, FollowupSample};
use kirby_assist_core::assistance::autopilot_guard::GuardSample;
use kirby_assist_core::assistance::ledge_trap::LedgeTrap;
use kirby_assist_core::assistance::controller::action_owner::Owner;
use kirby_assist_core::shared::native_input::MAPPER_PLUS;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::assistance::survival::tech_input::{TechContext, TechInput};
use kirby_assist_core::shared::timing::{AnimationClock, AnimationSample};
use kirby_assist_core::shared::reliability::Rejection;
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) struct BattleSnapshot<'a> {
    pub(super) provenance: SnapshotProvenance,
    pub(super) facts: CapturedFacts,
    pub(super) counter: Option<&'a kirby_assist_core::assistance::autopilot_guard::CounterFrame>,
    pub(super) config: &'a Config,
    pub(super) object_id: u32,
    pub(super) fighter_kind: i32,
    pub(super) policy: ObservationPolicySnapshot,
    pub(super) flags: AutomaticFlags,
    pub(super) own: NativeObservationBasics,
    pub(super) tech_obs: TechObservation,
    pub(super) known_statuses: [Option<(u32, i32)>; 16],
    pub(super) grab_clock_opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    pub(super) guard_clock: Option<(u32, kirby_assist_core::assistance::autopilot_guard::GuardClock)>,
}

#[derive(Clone, Copy)]
pub(super) struct SnapshotProvenance {
    pub(super) id: kirby_assist_core::shared::observations::observation::SnapshotId,
    pub(super) native_tick: Option<u32>,
    pub(super) baseline_captured: Instant,
    pub(super) completed: Instant,
    pub(super) input_tick: i64,
    pub(super) observation_sequence: u64,
}

pub(super) fn sample_spacing(state: &mut State, snapshot: &BattleSnapshot, tick: i64) {
    state.combat.spacing.observe(snapshot.provenance.id.generation, snapshot.object_id,
        snapshot.fighter_kind, &snapshot.facts.combat.strikes);
    // Only this snapshot's guard decision may suppress a spacing report.
    let held = snapshot.policy.spacing_allowed
        && state.spacing_allowed()
        && !state.survival.guard.guarding();
    if let Some((config, context, target)) = snapshot.facts.spacing_observation.filter(|_| held) {
        state.combat.spacing.evaluate(tick, config, context, target);
    } else {
        state.suspend_spacing(snapshot.policy.spacing_held);
    }
}

fn sample_kirby(state: &mut State, snapshot: &BattleSnapshot) {
    let combo_enabled = state.presentation.settings_menu.as_ref()
        .and_then(|m| m.for_fighter(snapshot.fighter_kind))
        .is_some_and(|m| m.combo_assist());
    let combat = &snapshot.facts.combat;
    let pose = &snapshot.own.native;
    let observation = kirby::Observation {
        object: snapshot.object_id,
        kind: snapshot.fighter_kind,
        status: snapshot.tech_obs.assessment.status,
        situation: snapshot.tech_obs.assessment.situation,
        motion: pose.motion_kind,
        frame: pose.motion_frame,
        rate: pose.motion_rate,
        stopped: pose.stopped,
        facing: combat.facing,
    };
    let mut trip = kirby::trip_context(&observation, snapshot.flags.trip_kirby, combat.targets);
    trip.smash_buffer_open |= combat.recovery_frames.is_some_and(|remaining| remaining <= 6.);
    let fair = kirby::fair_context(&observation, combat.hit_now.is_some(), || combat.hit_now == Some(true));
    state.combat.kirby.sample(FollowupSample {
        kind: snapshot.fighter_kind,
        combo_enabled,
        fair_enabled: snapshot.policy.analysis_settings.get(kirby_assist_core::config::fighter::FAIR_FOLLOWUP) == 1.,
        trip_enabled: snapshot.flags.trip_kirby,
        allow_fair: snapshot.allows_response(state, Owner::Fair),
        allow_trip: snapshot.allows_response(state, Owner::Trip),
        fair,
        velocity_y: snapshot.facts.combo_velocity_y,
        trip,
    });
    if state.delivery.trace.enabled() {
        state.combat.kirby.record_training(
            &mut state.delivery.trace.training, &trip, combo_enabled,
        );
    }
    if state.combat.kirby.fair_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Fair);
    }
    if state.combat.kirby.trip_output.owned == 0 {
        state.delivery.action_owner.release(Owner::Trip);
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
            kirby_assist_core::assistance::survival::tech_input::DEFAULT_PASSIVE_TRIGGER_FRAME,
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
    mut captured: BattleSnapshot,
    publication: &ObservationPublication,
    observation_sequence: u64,
    now: Instant,
) -> Option<Rejection> {
    let snapshot = &mut captured;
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
        return Some(Rejection::Stale);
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
        return Some(Rejection::SessionChanged);
    }
    // Capture counters wrap. A newer delivery poll cannot revive an older
    // observation, including one from a previous sampler generation.
    if state.delivery.evaluated_tick == Some(tick)
        || state.delivery.evaluated_snapshot.is_some_and(|last| !publication.snapshot.newer_than(last))
    {
        return Some(Rejection::DuplicateObservation);
    }
    if !state.delivery.raw_connected || state.delivery.raw_buttons & MAPPER_PLUS != 0 {
        state.cancel();
        return Some(Rejection::Interrupted);
    }
    if state.delivery.raw_seen
        .is_none_or(|seen| now.checked_duration_since(seen).is_none_or(|age| age >= CONTROLLER_SAMPLE_LIFETIME))
    {
        state.cancel();
        return Some(Rejection::Stale);
    }
    state.delivery.trace.observe_startup(publication.snapshot, snapshot.fighter_kind, snapshot.own.native.status);
    observe_known_statuses(state, snapshot);
    // Expire interrupted grabs before admitting any new policy. The mapper
    // must see the same reservation that the policy sampler saw.
    let mut context = snapshot.own.gameplay_context();
    context.stopped |= snapshot.tech_obs.clatter;
    let handoff = &mut state.combat.grab_handoff;
    handoff.observe_native(true, Some(context));
    handoff.observe_enemy_progress(context, snapshot.grab_clock_opponent);
    release_completed_owners(state);
    state.delivery.action_owner.set_grab_wait(state.combat.grab_handoff.pending());
    publish_damage_contexts(state, snapshot, tick);
    let policy_tick = sample_tech_and_mash(state, snapshot);
    publish_manual_context(state, snapshot);
    // Resolve learned first-active geometry once. Every policy sees the same
    // impending contact, including guard release and the shield punish gate.
    let defense = sample_counter(state, snapshot);
    let followup = state.survival.counter_history.guard_followup(
        snapshot.counter, snapshot.facts.ledge.guard_assessment,
        kirby_assist_core::assistance::out_of_shield::shielding(snapshot.own.native.status),
        snapshot.own.native.stopped,
        snapshot.policy.analysis_settings.defense_envelope()
            .contact_window(snapshot.own.native.situation, snapshot.own.sequence_input_delay).forecast,
    );
    if let Some(source) = defense.or(followup) {
        let facts = &mut snapshot.facts;
        facts.ledge.guard_threat = true;
        if let Some(ctx) = facts.ledge.guard_context.as_mut() { ctx.shield_threat = true; }
        if let Some((ctx, _, _)) = facts.ledge.observation.as_mut() { ctx.shield_threat = true; }
        if let Some((ctx, _, _)) = facts.rule_observation.as_mut() { ctx.shield_threat = true; }
        if let Some(ctx) = facts.oos_context.as_mut() { ctx.threatened = true; }
        if let Some((_, ctx, target)) = facts.spacing_observation.as_mut() {
            ctx.shield_threat = true;
            // A predicted swing can come from behind the nearest opponent.
            // Use only its copied pose for retreat, never the other fighter's bounds.
            if target.is_none_or(|enemy| enemy.id != source) {
                ctx.spacing_body = None;
                *target = snapshot.counter.and_then(|frame| frame.attacks.iter()
                    .find(|attack| attack.key.source == source))
                    .map(|attack| kirby_assist_core::shared::observations::gameplay::Opponent {
                        id: source, status: attack.key.status, situation: attack.key.situation,
                        position: attack.root.position, velocity: attack.root.velocity,
                        air_physics: attack.root.air, ..Default::default()
                    });
            }
        }
    }
    sample_ledge(state, snapshot, tick);
    admit_automatic(state, snapshot);
    sample_reactions(state, snapshot);
    sample_kirby(state, snapshot);
    if let Some(context) = snapshot.facts.ledge.guard_context {
        sample_defensive_guard(state, snapshot, &context);
    } else {
        state.delivery.action_owner.set_guard_threat(false);
        state.survival.guard.reset();
    }
    if state.survival.oos.passive_guard()
        && snapshot.facts.oos_context.is_some_and(|shield| shield.threatened || !shield.shield_ready)
    {
        state.delivery.action_owner.set_guard_threat(true);
    }
    sample_spacing(state, snapshot, tick);
    state.delivery.mash_stick = if policy_tick.is_none() {
        None
    } else {
        state.delivery.policy.as_ref().and_then(RawAutoControls::mash_stick)
    };
    state.delivery.evaluated_snapshot = Some(publication.snapshot);
    state.delivery.request_seen = Some(now);
    None
}

// Release completed reservations before sampling new candidates, so a finished
// tape cannot reject the next legal action or add an unnecessary release frame.
pub(super) fn release_completed_owners(state: &mut State) {
    if !state.combat.reactions.policy().is_some_and(|engine| engine.committed()) {
        state.delivery.action_owner.release(Owner::AutoReact);
    }
    if state.survival.oos.policy().target().is_none() {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
}

// Reuse facts already read by active analyses. Missing targets are not
// evidence of a new event; a known native status change is. This adds
// no roster pass or native queries and prevents duplicate/stale reads.
/// Feeds cached status transitions into policies without repeating native reads.
pub(super) fn observe_known_statuses(state: &mut State, snapshot: &BattleSnapshot) {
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
    let pose = snapshot.facts.manual_context;
    if snapshot.flags.capture_link || clatter || stopped {
        state.delivery.delay.abort();
    } else {
        state.delivery.delay.observe(pose, state.combat.manual_context);
    }
    state.delivery.missed_at = None;
    state.delivery.ledge_hint = None;
    state.combat.manual_context = Some(pose);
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
    if !state.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active) {
        state.delivery.action_owner.release(Owner::Ledge);
    }
    state.combat.ledge.clear_output();
    state.combat.trump = Default::default();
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
    state.combat.trump.sample(
        trump_allowed,
        tick,
        trump_held,
        GameplayContext { gameplay: !clatter, ..context },
        edge,
    );
    if state.combat.trump.output().owned == 0 {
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
    if receipt_pending && !state.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active) {
        state.combat.ledge.clear_output();
        return;
    }
    if pending {
        if let Some(owner) = state.delivery.action_owner.current_owner()
            .filter(|owner| !state.delivery.action_owner.protected(*owner)
                && kirby_assist_core::assistance::controller::mode_rules::ModeRules::ledge_displaces(*owner))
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
        let released = state.presentation.settings_menu.as_ref().is_some_and(|m| m.button_repeat_released());
        state.combat.ledge.evaluate(|trap| {
            // Check before crossing a loop boundary and after a short tap
            // released before the first native observation.
            if released { trap.finish_button_pass(); }
            let output = trap.sample_with_visits(visits, config.assist, tick, *context, opponent);
            if released { trap.finish_button_pass(); }
            output
        });
        if state.combat.ledge_visits.visit_epoch() != before {
            // A new ledge visit invalidates the previous approach shield
            // tail, even when our stationary guard clock cannot advance.
            state.survival.guard.reset();
        }
    }
    // Completion hands ownership back before the general reaction pass.
    // Keep the final emitted input protected until its frame is delivered.
    let reserve = state.combat.ledge_active
        && state.combat.ledge.policy().is_some_and(|trap| {
            trap.file_timeline_active() || state.combat.ledge.output().owned != 0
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

/// A hold watches for contact without reserving a special during idle polls.
pub(super) fn sample_counter(state: &mut State, snapshot: &BattleSnapshot) -> Option<u32> {
    use kirby_assist_core::assistance::autopilot_guard::IncomingAssessment;
    use kirby_assist_core::assistance::controller::mode_rules::feature;
    use kirby_assist_core::shared::observations::battle_objects::{
        BITSHIFT_CATEGORY, OBJECT_CATEGORY_FIGHTER, OBJECT_CATEGORY_ITEM, OBJECT_CATEGORY_WEAPON,
    };
    let held = state.held_modes().counter_watch && feature(Owner::Counter).supports_fighter(snapshot.fighter_kind);
    let own = &snapshot.own.native;
    // A frozen scan can lack both fighters' geometry. Keep the mapped receipt
    // until the next live observation can confirm a new attack or a retry.
    if held && own.stopped {
        state.survival.counter_press = false;
        return None;
    }
    let ready = held && !snapshot.flags.capture_link && !snapshot.tech_obs.clatter
        && own.status != kirby_assist_core::fighters::native_states::status::SPECIAL_LW
        && snapshot.facts.ledge.guard_context.is_some_and(|c| c.can_down_special);
    let predicted = snapshot.counter.and_then(|frame| state.survival.counter_history.observe(frame, ready));
    // An active sample can only predict a separate, later swing. A same-source
    // disagreement without that evidence still invalidates the prediction.
    let later_swing = |id| snapshot.counter.is_some_and(|frame| {
        frame.attacks.iter().any(|a| a.key.source == id && !a.hits.is_empty())
    });
    let contact = match snapshot.facts.ledge.guard_assessment {
        IncomingAssessment::ObservedGeometry { source: Some(id), time: Some(time), hit: true } => {
            predicted.filter(|&(other, eta)| eta < time && (other != id || later_swing(id)))
                .or(Some((id, time)))
        }
        IncomingAssessment::Clear => predicted,
        IncomingAssessment::ObservedGeometry { source, hit: false, .. } => {
            predicted.filter(|&(id, _)| source.is_some_and(|miss| miss != id || later_swing(id)))
        }
        _ => None,
    };
    let window = kirby_assist_core::assistance::autopilot_guard::counter_window(
        snapshot.fighter_kind, snapshot.own.sequence_input_delay,
    );
    let in_window = held && contact.zip(window).is_some_and(|((id, time), window)| {
        id != snapshot.object_id && matches!(id >> BITSHIFT_CATEGORY,
            OBJECT_CATEGORY_FIGHTER | OBJECT_CATEGORY_WEAPON | OBJECT_CATEGORY_ITEM)
            && window.contains(&time)
    });
    state.survival.counter_press = ready && in_window;
    if in_window && !ready {
        state.delivery.trace.note_wait(Owner::Counter, "Down-B unavailable");
    }
    // A receipt belongs to this attack, not every later attack by the same fighter.
    use kirby_assist_core::shared::timing::{motion_progress, MotionProgress, MotionStamp};
    let source = contact.map(|(id, _)| id).filter(|_| in_window);
    let motion = snapshot.counter.and_then(|frame| {
        let attack = frame.attacks.iter().find(|a| Some(a.key.source) == source)?;
        Some(MotionStamp::new(attack.key.status, attack.key.motion, attack.frame, attack.rate))
    });
    let restarted = motion.is_some_and(|stamp| matches!(
        motion_progress(state.survival.counter_motion, stamp),
        MotionProgress::Transition | MotionProgress::Rewind
    ));
    let survival = &mut state.survival;
    if source.is_none() || source != survival.counter_source || restarted {
        survival.counter_delivered = false;
        survival.counter_motion = None;
        survival.counter_attempt = None;
        survival.counter_retried = false;
    }
    survival.counter_motion = motion.or(survival.counter_motion);
    survival.counter_source = source;
    if survival.counter_press {
        let now = MotionStamp::new(own.status, own.motion_kind, own.motion_frame, own.motion_rate);
        // Mapped Down+B confirms input only. If the fighter remains actionable
        // in the same animation past delivery, allow one fresh button edge.
        if !survival.counter_delivered {
            survival.counter_attempt = Some(now);
        } else if !survival.counter_retried && matches!(
            motion_progress(survival.counter_attempt, now),
            MotionProgress::Advanced(frames) if frames >= (snapshot.own.sequence_input_delay + 1.).max(2.)
        ) {
            survival.counter_delivered = false;
            survival.counter_retried = true;
        }
    }
    let horizon = snapshot.policy.analysis_settings.defense_envelope()
        .contact_window(own.situation, snapshot.own.sequence_input_delay).forecast;
    contact.filter(|&(id, time)| !ready && Some((id, time)) == predicted && id != snapshot.object_id
        && id >> BITSHIFT_CATEGORY == OBJECT_CATEGORY_FIGHTER && time <= horizon).map(|(id, _)| id)
}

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
    let passive_plan = state.combat.ledge.policy().is_none_or(|trap| !trap.file_timeline_active());
    // Compare a fresh block, not the preceding poll's shield tail, against reservations.
    state.delivery.action_owner.set_guard_threat(guard_threat && guard_ready);
    let defense_eligible = (guard_threat || !state.combat.manual_jump_fence.pending())
        && state.delivery.action_owner.allows_after_release(Owner::Defense, Owner::Ledge)
        && state
            .presentation
            .settings_menu
            .as_ref()
            .is_some_and(|m| m.auto_shield_active())
        && passive_plan
        && (guard_threat || !state.survival.oos.policy().reserves_input(state.survival.oos.output())
            || state.survival.oos.passive_guard())
        && context.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && !clatter
        && state.combat.ledge.output().owned == 0
        && state.combat.ledge.output().requested == 0;
    if guard_threat && (!guard_ready || !defense_eligible) && state.delivery.trace.enabled()
        && state.presentation.settings_menu.as_ref().is_some_and(|m| m.auto_shield_active())
    {
        note_response_wait(state, Owner::Defense, if guard_ready { "guard unavailable" } else { "shield not ready" });
    }
    // Publications and manual edges can change several times on one native tick.
    let stamp = snapshot.provenance;
    state.survival.guard.acquire_policy().begin_tick(stamp.native_tick, stamp.baseline_captured, stopped);
    let physical = state.delivery.action_owner.physical_inputs();
    let threat = state.survival.guard.sample_guard(GuardSample {
        eligible: defense_eligible,
        ready: guard_ready,
        threat: guard_threat,
        context,
        stopped,
        manual_shield: physical.shield_held() || physical.manual_shield_action(),
        hold: snapshot.policy.analysis_settings.get(kirby_assist_core::config::fighter::SHIELD_HOLD),
        enemy: snapshot.guard_clock,
    });
    state.delivery.action_owner.set_guard_threat(threat);
}

/// Refresh reservations once per native snapshot. A final ledge release
/// still owns its packet. Idle watches alone never reserve an action.
pub(super) fn admit_automatic(state: &mut State, snapshot: &BattleSnapshot) {
    let ledge = &state.combat.ledge;
    let reserved = state.combat.ledge_active && (ledge.output().owned != 0
        || ledge.policy().is_some_and(LedgeTrap::file_timeline_active));
    let finished = state.combat.ledge_active && !reserved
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
    sample_auto_react(state, snapshot);
}

/// Explain a real candidate that never reached mapper arbitration. Use only
/// the current reservation and the same copied observations as the policy.
fn note_response_wait(state: &mut State, owner: Owner, fallback: &'static str) {
    if !state.delivery.trace.enabled() { return; }
    let input = &state.delivery.action_owner;
    let rules = input.rules();
    let reason = if input.allows(owner) {
        fallback
    } else if rules.awaiting_grab {
        "waiting for Catch"
    } else if let Some(other) = input.current_owner().filter(|&active| active != owner) {
        other.label()
    } else if rules.ledge_priority || rules.ledge_held {
        "ledge reserved"
    } else if rules.automatic_suspended {
        "sequence playback"
    } else {
        fallback
    };
    state.delivery.trace.note_wait(owner, reason);
}

/// An incoming-grab defense is sampled once before new offensive
/// choices. Existing committed owners remain protected by allows().
pub(super) fn sample_spot_dodge(state: &mut State, snapshot: &BattleSnapshot) {
    let enabled = snapshot.policy.grab_dodge_enabled;
    let tech = snapshot.tech_obs.tech;
    if let Some((context, targets)) = snapshot.facts.spot_observation {
        let allowed = enabled && !tech
            && snapshot.allows_response(state, Owner::GrabDodge);
        if state.delivery.trace.enabled() && enabled && (!allowed || !context.can_spot_dodge)
            && targets.iter().flatten().any(|&target| kirby_assist_core::assistance::spot_dodge::
                contact_with_lookahead(context, target, snapshot.policy.dodge_lookahead).is_some())
        {
            note_response_wait(state, Owner::GrabDodge, if tech { "tech active" } else { "dodge unavailable" });
        }
        let action_owner = &mut state.delivery.action_owner;
        state.survival.spot_dodge.evaluate(|spot| {
            // Catch can end on the same update that confirms our dodge.
            let confirming = context.status == kirby_assist_core::fighters::native_states::ESCAPE;
            if !confirming {
                spot.observe_statuses(&snapshot.known_statuses);
            }
            let output = spot.sample_with_lookahead(
                allowed,
                context,
                targets,
                snapshot.policy.dodge_lookahead,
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
        context.can_act = snapshot.facts.dodge_response_ready;
        if state.delivery.trace.enabled() && (!punish_allowed || !context.can_act)
            && state.survival.spot_dodge.policy().is_some_and(|spot| spot.punish_pending() && !spot.punish_committed())
            && state.presentation.settings_menu.as_ref().is_some_and(|menu| menu.grab_dodge_sequence().is_some())
        {
            note_response_wait(state, Owner::OptionRead, "dodge recovery");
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
        && kirby_assist_core::assistance::out_of_shield::shielding(status);
    state.delivery.action_owner.set_shielding(watching_shield);
    // A ledge tape that is holding shield owns the block and its cancel.
    // Otherwise passive OOS wins during hitstop, discards the tape and
    // then has no eligible grab when the ledge attacker crosses behind us.
    if watching_shield && state.combat.ledge_active
        && state.combat.ledge.policy().is_some_and(LedgeTrap::file_timeline_active)
        && !state.survival.oos.policy().configured_committed()
        && !state.survival.oos.policy().grab_delivery_pending()
        && !state.survival.oos.policy().up_b_receipt_pending()
    {
        if policy.oos_enabled {
            state.delivery.trace.note_wait(Owner::OutOfShield, "ledge owns shield");
        }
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
        let continuing = state.survival.oos.policy().configured_committed();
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
            assist.fighter.grab_startup(gameplay_context.shield_hit),
            assist,
            sequences,
        ));
        if state.delivery.trace.enabled() && policy.oos_enabled
            && (continuing || gameplay_context.shield_hit
                || status == kirby_assist_core::fighters::native_states::GUARD_DAMAGE)
            && (state.survival.oos.passive_guard() || state.survival.oos.output().owned == 0)
            && !state.survival.oos.policy().grab_delivery_pending()
            && !state.survival.oos.policy().up_b_receipt_pending()
        {
            let reason = if context.stopped { "hitstop" }
                else if context.threatened { "incoming attack" }
                else if !eligible { "shield response unavailable" }
                else if continuing { "no follow-up input" }
                else if !context.shield_ready { "shield recovery" }
                else { "no valid punish" };
            note_response_wait(state, Owner::OutOfShield, reason);
        }
    } else {
        state.survival.oos.reset();
    }
    if state.survival.oos.policy().target().is_none() && state.survival.oos.output().owned == 0 {
        state.delivery.action_owner.release(Owner::OutOfShield);
    }
}

/// Advances Auto React from observed target and follow-up state.
pub(super) fn sample_auto_react(state: &mut State, snapshot: &BattleSnapshot) {
    if !snapshot.policy.rules_on {
        state.combat.reactions.reset();
    } else if let Some((context, targets, follow)) = snapshot.facts.rule_observation {
        let shield = &state.survival.oos;
        let allowed = snapshot.allows_response(state, Owner::AutoReact)
            && (!shield.policy().reserves_input(shield.output()) || shield.passive_guard());
        let rules = state.presentation.settings_menu.as_ref().and_then(|m| m.rule_config());
        // Finishing a protected tape must not start another event during a held mode.
        let readiness = if state.delivery.action_owner.rules().admits(Owner::AutoReact) {
            snapshot.facts.simple_readiness
        } else {
            [false; 3]
        };
        let previous = state.combat.reactions.policy().map(|engine| engine.generation());
        state.combat.reactions.evaluate(|engine| kirby_assist_core::assistance::reaction_rules::sample_optional_simple(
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
            state.delivery.action_owner.release(Owner::AutoReact);
        }
        if state.delivery.trace.enabled() && !state.combat.reactions.reserves_input() {
            use kirby_assist_core::assistance::reaction_rules::{simple_event_for_status, Feedback};
            let mut candidates = targets.iter().flatten().filter_map(|t| simple_event_for_status(t.status))
                .filter(|&index| snapshot.policy.simple_starts[index].is_some()).peekable();
            if candidates.peek().is_some() {
                let reason = if !allowed {
                    Some(if shield.policy().reserves_input(shield.output()) { "shield response" } else { "reaction unavailable" })
                } else if !candidates.any(|index| readiness[index]) {
                    Some(Feedback::Readiness.label())
                } else {
                    state.combat.reactions.policy().map(|engine| engine.feedback)
                        .filter(|f| !matches!(f, Feedback::Watching | Feedback::Finished | Feedback::Matched(_)))
                        .map(Feedback::label)
                };
                if let Some(reason) = reason {
                    note_response_wait(state, Owner::AutoReact, reason);
                }
            }
        }
    } else {
        state.combat.reactions.cancel();
    }
    if !state.combat.reactions.reserves_input() {
        state.delivery.action_owner.release(Owner::AutoReact);
    }
}
