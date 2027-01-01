//! Ordered native collection and bounded spacing, rule, and readiness queries.
use super::*;
use kirby_assist_core::fighters::native_states::{situation, transition_terms};
use kirby_assist_core::fighters::native_states;
use kirby_assist_core::manual_controls::turbo_movement_allowed;
use kirby_assist_core::assistance::out_of_shield::{shield_action_status, shielding, ShieldReadiness};
use kirby_assist_core::assistance::{
    auto_spacing, autopilot_guard, ledge_trap, out_of_shield, posture,
    reaction_rules, spot_dodge,
};
use kirby_assist_core::shared::observations::gameplay::{ObservedOpponent, Opponent};
use kirby_assist_core::assistance::survival::auto_di;

impl CaptureContext<'_> {
    fn defense_envelope(&self) -> autopilot_guard::Envelope {
        self.policy.analysis_settings.defense_envelope()
            .contact_window(self.own.native.situation, self.own.sequence_input_delay)
    }

    /// Counter has its own timing. Shield settings never limit a held Down+B.
    unsafe fn counter_envelope(&self) -> Option<autopilot_guard::Envelope> {
        let pose = &self.own.native;
        if !self.needs.observe_counter || self.policy.automatic_suspended || self.needs.file_ledge_timeline
            || pose.stopped || self.tech_obs.clatter || self.flags.capture_link || shielding(pose.status)
            || pose.status == native_states::status::SPECIAL_LW
            || !matches!(pose.situation, situation::GROUND | situation::AIR)
            || native_states::fighter_sequence_interrupted(self.fighter_kind, pose.status)
        {
            return None;
        }
        let window = autopilot_guard::counter_window(self.fighter_kind, self.own.sequence_input_delay)?;
        // Ground movement (including jump squat) can take a physical input
        // before the transition bit appears. Other states require permission.
        if !native_states::moving_down_special_input(pose.status, pose.situation) {
            let free = match pose.situation {
                situation::GROUND => reaction_rules::automatic_start_status(pose.status),
                _ => native_states::jump_or_fall(pose.status),
            };
            if !game::transition_enabled(self.object, transition_terms::CONT_SPECIAL_LW)
                || !free && !game::cancel_enabled(self.object)
            {
                return None;
            }
        }
        Some(autopilot_guard::Envelope { forecast: *window.end() })
    }

    unsafe fn incoming(&self, envelope: autopilot_guard::Envelope) -> autopilot_guard::IncomingAssessment {
        let spatial = self.spatial_context();
        observations::incoming_fighter_assessment(
            self.reads, self.object, self.object_id, spatial.position, spatial.velocity, envelope,
        )
    }

    unsafe fn standing_catch_ready(&self) -> bool {
        out_of_shield::standing_catch_ready(
            self.own.native.stopped,
            self.flags.capture_link,
            |term| game::transition_enabled(self.object, term),
            |key| game::work_int(self.object, key),
        )
    }

    /// Use the same verified shield-stun boundary for dodge, reaction and grab decisions.
    fn shield_action_status(&self) -> i32 {
        shield_action_status(self.tech_obs.assessment.status, self.own.native.shield_stun_frames)
    }
}

/// Tests locked and nearby targets against the configured ground-rule watch range.
pub(super) fn rule_needs_ground_observation(
    ground_watch: Option<(f32, f32, bool)>,
    target_is_locked: bool,
    targets: &[Option<ObservedOpponent>; 8],
    position: [f32; 2],
    follow_requested: bool,
    follow: Option<&Opponent>,
) -> bool {
    let Some((distance, height, active)) = ground_watch else {
        return false;
    };
    if target_is_locked {
        return active;
    }

    let limits = [distance, height];
    targets.iter().flatten().any(|target| {
        (reaction_rules::simple_event_for_status(target.status).is_some() || target.vulnerable_in.is_some())
            && observations::within_observation_range(position, target.position, limits)
    }) || follow_requested
        && follow
            .is_some_and(|enemy| observations::within_observation_range(position, enemy.position, limits))
}

/// Collects every native fact the policies need, in the order the native reads
/// must happen. No `STATE` lock is held across a native read.
pub(super) unsafe fn collect_observations(capture: &CaptureContext) -> CapturedFacts {
    let CaptureContext { reads, object, own, .. } = *capture;
    let TechObservation { assessment, clatter, .. } = capture.tech_obs;
    // Read native data outside STATE's mutex to avoid re-entrant deadlocks.
    // One bounded roster pass, only while custom rules are enabled. Follow the
    // locked target through recovery without a second scan or stale position.
    let mut rule_observation = collect_rule_observation(capture);
    let simple_readiness = collect_simple_readiness(capture, rule_observation.as_ref());
    let oos_readiness = collect_oos_readiness(capture, rule_observation.as_ref());
    let mut ledge = collect_ledge(capture);
    // A ready reaction or airborne spacing can need the same warning even
    // without a legal shield. FrameReads reuses an existing ground scan.
    let shield_response = shielding(own.native.status)
        && (capture.policy.oos_enabled || rule_observation.is_some() || ledge.observation.is_some());
    let air_spacing = capture.policy.spacing_allowed && own.native.situation == situation::AIR;
    if !ledge.guard_threat && !ledge.guard_ready && !own.native.stopped && !clatter
        && !capture.flags.capture_link
        && (shield_response || air_spacing || simple_readiness.contains(&true))
    {
        ledge.guard_assessment = capture.incoming(capture.defense_envelope());
        ledge.guard_threat = capture.defense_envelope().includes(ledge.guard_assessment);
    }
    let shield_threat = ledge.guard_threat;
    if let Some(context) = ledge.guard_context.as_mut() {
        context.shield_threat = shield_threat;
    }
    if let Some((context, _, _)) = rule_observation.as_mut() {
        context.shield_threat = shield_threat;
    }
    if let Some((context, _, _)) = ledge.observation.as_mut() {
        context.shield_threat = shield_threat;
    }
    let combat = collect_combat(capture);
    let posture = collect_posture(capture);
    let manual_context = ManualContext {
        status: assessment.status,
        situation: assessment.situation,
        motion: own.native.motion_kind,
        frame: own.native.motion_frame,
        rate: own.native.motion_rate,
        stopped: own.native.stopped || clatter,
        facing: combat.facing,
    };
    let combo_velocity_y =
        if capture.observe_hit || capture.policy.fair_pending { reads.speed_y(object) } else { 0.0 };
    let dodge_response_ready = collect_dodge_readiness(capture, rule_observation.as_ref());
    let spot_observation = collect_spot_dodge(capture);
    let damage = collect_damage(capture, combat.outward);
    let spacing_observation = collect_spacing(capture, &ledge);
    let oos_context = collect_oos_context(capture, oos_readiness, shield_threat);
    CapturedFacts {
        rule_observation,
        simple_readiness,
        ledge,
        combat,
        posture,
        manual_context,
        combo_velocity_y,
        dodge_response_ready,
        spot_observation,
        damage,
        oos_context,
        spacing_observation,
    }
}

fn airborne_reaction_remaining(capture: &CaptureContext) -> Option<f32> {
    let pose = capture.own.native;
    capture
        .tech_obs
        .reaction_remaining
        .filter(|_| native_states::airborne_damage(pose.status, pose.situation))
}

pub(super) unsafe fn collect_spacing(
    capture: &CaptureContext,
    ledge: &LedgeFacts,
) -> Option<(auto_spacing::Config, GameplayContext, Option<Opponent>)> {
    use kirby_assist_core::fighters::native_states::{airborne_damage_input, jump_or_fall, status};

    if !capture.policy.spacing_allowed {
        return None;
    }
    let pose = &capture.own.native;
    let mut spacing_config = capture
        .policy
        .analysis_settings
        .live_spacing(capture.fighter_kind, capture.reads.scale(capture.object))?;
    spacing_config.tilt_stick = capture.config.tilt_stick;
    let spatial = capture.spatial_context();
    let position = spatial.position;
    let recovery_remaining = airborne_reaction_remaining(capture);
    let recovering = airborne_damage_input(pose.status, pose.situation, recovery_remaining);
    let available = !pose.stopped
        && !capture.tech_obs.clatter
        && !capture.flags.capture_link
        && auto_spacing::input_available(
            capture.fighter_kind,
            pose.status,
            pose.situation,
            recovery_remaining,
        );
    let airborne = pose.situation == situation::AIR;
    let air_movement = airborne && (recovering || jump_or_fall(pose.status));
    let can_move = available && turbo_movement_allowed(pose.status, pose.situation, pose.stopped);
    let ground_ready = available
        && pose.situation == situation::GROUND
        && !matches!(pose.status, status::JUMP_SQUAT | status::GUARD_ON..=status::GUARD_DAMAGE)
        && (can_move || game::cancel_enabled(capture.object));
    let air_ready = available && airborne && (air_movement || game::cancel_enabled(capture.object));
    let ground_transition = |term| ground_ready && game::transition_enabled(capture.object, term);
    let mut context = GameplayContext {
        held: true,
        shield_threat: ledge.guard_threat,
        reaction_remaining: recovery_remaining,
        air_physics: if available && airborne {
            capture.reads.air_physics(capture.object, false)
        } else {
            None
        },
        can_control: available
            && (can_move
                || air_movement
                || airborne && pose.status == status::ATTACK_AIR),
        can_forward_tilt: ground_transition(transition_terms::CONT_ATTACK_S3),
        can_up_tilt: ground_transition(transition_terms::CONT_ATTACK_HI3),
        can_down_tilt: ground_transition(transition_terms::CONT_ATTACK_LW3),
        can_air_attack: air_ready
            && game::transition_enabled(capture.object, transition_terms::CONT_ATTACK_AIR),
        ..spatial
    };
    // A disjoint can reach past a closer opponent. Never retreat from
    // that unrelated fighter when the measured source is a projectile.
    let source = if context.situation == situation::GROUND && context.shield_threat {
        ledge.guard_assessment.source()
    } else {
        None
    };
    let target = observations::spacing_opponent_ranked(
        capture.reads,
        capture.object,
        capture.object_id,
        source,
    );
    if game::supported_spacing_version() && (context.can_control || context.can_down_tilt || context.can_air_attack
        || context.can_forward_tilt || context.can_up_tilt)
    {
        use kirby_assist_core::shared::observations::projectile_geometry::Body;
        context.spacing_body = target.and_then(|enemy| {
            let object = capture.reads.hostile_fighter(enemy.id, capture.object_id, capture.reads.team(capture.object))?;
            let Body::Measured(bounds) = capture.reads.body(object, false) else { return None };
            Some((enemy.id, bounds, game::pos_z(capture.object)))
        });
        if context.spacing_body.is_some() {
            if let Body::Measured(bounds) = capture.reads.body(capture.object, true) {
                context.spacing_self = Some(bounds);
            }
        }
    }
    if context.can_control && context.situation == situation::GROUND {
        if context.velocity[0] != 0. {
            context.ground_brake = capture.reads.ground_brake(capture.object);
        }
        if let Some((min, max)) = capture.reads.walk_limits(capture.object) {
            context.walk_stick_min = Some(min);
            context.walk_stick = Some(max);
            context.safe_ground = observations::spacing_support(
                capture.object, position, context.velocity[0], context.input_delay,
            );
        }
    }
    Some((spacing_config, context, target))
}

/// The one bounded rule-target pass: own context, nearby targets and the followed actor.
pub(super) unsafe fn collect_rule_observation(capture: &CaptureContext) -> Option<RuleObservation> {
    let CaptureContext { reads, object, object_id, own, .. } = *capture;
    let policy = &capture.policy;
    let scope = capture.flags.scope;
    let TechObservation { clatter, assessment, .. } = capture.tech_obs;
    let available = !own.native.stopped && !clatter;
    let grounded = assessment.situation == situation::GROUND;
    let ground_action = available && grounded && !capture.flags.capture_link;
    let reaction_remaining =
        if policy.rules_on && available { airborne_reaction_remaining(capture) } else { None };
    let recovering =
        native_states::airborne_damage_input(assessment.status, assessment.situation, reaction_remaining);
    let airborne_reaction = policy.rules_on
        && available
        && assessment.situation == situation::AIR
        && (recovering || native_states::jump_or_fall(assessment.status))
        && !capture.flags.capture_link;
    let action_status = capture.shield_action_status();
    let shield_recovered = policy.self_shielded && ground_action && action_status != assessment.status;
    let watch_reactions = policy.rules_on && (scope.acquire || airborne_reaction || shield_recovered);
    let watch_shield_punish =
        policy.oos_enabled && policy.self_shielded && (scope.acquire || shield_recovered);
    if scope.acquire && policy.oos_enabled
        || watch_shield_punish
        || watch_reactions
        || policy.rule_target.is_some()
        || policy.oos_target.is_some()
        || policy.dodge_follow.is_some()
    {
        let (targets, follow) =
            if !clatter && (scope.observe_targets() || watch_shield_punish || watch_reactions) {
                observations::rule_targets(
                    reads,
                    object,
                    object_id,
                    observations::RuleTargetQuery {
                        follow: policy.reaction_target,
                        watch_shield_punish,
                        watch_events: watch_reactions,
                        sequence_follow: policy.automatic_sequence_committed,
                    },
                )
            } else {
                ([None; 8], None)
            };
        let spatial = capture.spatial_context();
        let position = spatial.position;
        let velocity = spatial.velocity;
        let rule_needs_ground = rule_needs_ground_observation(
            policy.rules_ground,
            policy.rule_target.is_some() || policy.oos_target.is_some(),
            &targets,
            position,
            policy.dodge_follow.is_some(),
            follow.as_ref(),
        );
        let needs_ground = grounded && rule_needs_ground;
        Some((
            GameplayContext {
                held: true,
                manual_input_epoch: policy.manual_input_epoch,
                reaction_remaining,
                // Only the measured end of hitstun has an explicit input buffer.
                can_air_attack: airborne_reaction
                    && (recovering || game::transition_enabled(object, transition_terms::CONT_ATTACK_AIR)),
                air_physics: airborne_reaction.then(|| reads.air_physics(object, false)).flatten(),
                can_jump: ground_action
                    && (targets.iter().any(Option::is_some)
                        || policy.dodge_follow.is_some() && policy.dodge_start.is_some_and(|start|
                            start.ground_transition == Some(transition_terms::CONT_JUMP_SQUAT_BUTTON)))
                    && game::transition_enabled(object, transition_terms::CONT_JUMP_SQUAT_BUTTON),

                // Only admit a new grounded Up-B reaction when the native game
                // can accept it now; ordinary reaction tapes use their own readiness.
                can_act: policy.want_up_special
                    && (airborne_reaction || ground_action && (scope.acquire
                        || shield_recovered
                        || scope.follow
                            && assessment.status == native_states::ESCAPE
                            && game::cancel_enabled(object)))
                    && game::transition_enabled(object, transition_terms::CONT_SPECIAL_HI),
                ground_brake: if needs_ground { reads.ground_brake(object) } else { None },
                safe_ground: if needs_ground {
                    reads.ground_support(object, position, velocity[0])
                } else {
                    [false; 2]
                },
                status: if watch_reactions || watch_shield_punish {
                    action_status
                } else {
                    assessment.status
                },
                ..spatial
            },
            targets,
            follow,
        ))
    } else {
        None
    }
}

/// A confirmed dodge can be followed by any saved recipe. Use the same
/// transition as Auto React and reuse already sampled jump and special facts.
unsafe fn collect_dodge_readiness(capture: &CaptureContext, observation: Option<&RuleObservation>) -> bool {
    let Some(start) = capture.policy.dodge_start else { return false };
    let Some((context, _, _)) = observation else { return false };
    if !capture.policy.grab_dodge_enabled || capture.policy.dodge_follow.is_none()
        || capture.flags.capture_link || context.stopped || context.situation != situation::GROUND
    {
        return false;
    }
    let scope = capture.flags.scope;
    (scope.acquire || scope.follow && context.status == native_states::ESCAPE
        && game::cancel_enabled(capture.object))
        && ground_transition_ready(capture, context, start.ground_transition)
}

unsafe fn ground_transition_ready(
    capture: &CaptureContext, context: &GameplayContext, term: Option<i32>,
) -> bool {
    match term {
        None => true,
        Some(transition_terms::CONT_SPECIAL_HI) => context.can_act,
        Some(transition_terms::CONT_JUMP_SQUAT_BUTTON) => context.can_jump,
        Some(transition_terms::CONT_CATCH) => capture.standing_catch_ready(),
        Some(term) => game::transition_enabled(capture.object, term),
    }
}

/// Per-event readiness is computed outside STATE, only for an actual nearby
/// candidate. Ordinary fighter recipes never depend on Up-B availability.
pub(super) unsafe fn collect_simple_readiness(
    capture: &CaptureContext,
    rule_observation: Option<&RuleObservation>,
) -> [bool; 3] {
    let Some((context, targets, _)) = rule_observation else {
        return [false; 3];
    };
    let starts = capture.policy.simple_starts;
    let mut ready = reaction_rules::simple_readiness(starts, *context, targets, || {
        capture.standing_catch_ready() || ground_jump_ready(capture.object)
    });
    if context.situation == situation::GROUND {
        for (ready, start) in ready.iter_mut().zip(starts) {
            if !*ready { continue; }
            let term = start.and_then(|s| s.ground_transition);
            // Ordinary attacks start with the timeline's neutral shield drop.
            // Their grounded transition only becomes available after that drop.
            if out_of_shield::ground_grab_state(context.status)
                && matches!(term, Some(transition_terms::CONT_ATTACK | transition_terms::CONT_ATTACK_S3
                    | transition_terms::CONT_ATTACK_HI3 | transition_terms::CONT_ATTACK_LW3
                    | transition_terms::CONT_ATTACK_S4_START | transition_terms::CONT_ATTACK_LW4_START))
            {
                continue;
            }
            *ready = ground_transition_ready(capture, context, term);
        }
    }
    ready
}

unsafe fn ground_jump_ready(object: game::Handle) -> bool {
    use transition_terms::*;
    game::transition_enabled(object, CONT_JUMP_SQUAT_BUTTON)
        || game::transition_enabled(object, CONT_JUMP_SQUAT)
}

/// Query grab/OOS readiness only with a current vulnerable target or active attempt.
unsafe fn collect_oos_readiness(
    capture: &CaptureContext,
    rule_observation: Option<&RuleObservation>,
) -> ShieldReadiness {
    let object = capture.object;
    let policy = &capture.policy;
    let assessment = capture.tech_obs.assessment;
    let grab_status = capture.shield_action_status();
    let shield_recovered = policy.self_shielded && grab_status != assessment.status;
    if !policy.oos_enabled
        || capture.flags.capture_link
        || capture.own.native.stopped
        || !(capture.flags.scope.acquire || shield_recovered)
        || assessment.situation != situation::GROUND
        || !out_of_shield::ground_grab_state(grab_status)
    {
        return ShieldReadiness::default();
    }

    // Consume a shield hit on the first safe frame even if the attacker left.
    // Query action transitions only when there is a target.
    let has_target = policy.oos_target.is_some()
        || rule_observation.is_some_and(|(_, targets, follow)| {
            follow.is_some_and(|enemy| enemy.vulnerable_in.is_some())
                || targets.iter().flatten().any(|target| target.vulnerable_in.is_some())
        });
    let can_grab = has_target && policy.self_shielded && capture.standing_catch_ready();
    let backup = policy.backup_start.filter(|_| has_target && policy.self_shielded);
    let transition = backup.and_then(|start| start.ground_transition);
    let can_up_smash = transition == Some(transition_terms::CONT_ATTACK_HI4_START)
        && game::transition_enabled(object, transition_terms::CONT_ATTACK_HI4_START);
    let can_jump = match transition {
        Some(transition_terms::CONT_JUMP_SQUAT_BUTTON) =>
            game::transition_enabled(object, transition_terms::CONT_JUMP_SQUAT_BUTTON),
        Some(transition_terms::CONT_SPECIAL_HI | transition_terms::CONT_ATTACK_HI4_START
            | transition_terms::CONT_CATCH) => false,
        _ => backup.is_some() && ground_jump_ready(object),
    };
    // Use the same native Up-B observation for both admission and playback.
    let can_up_special =
        has_target && policy.self_shielded && rule_observation.is_some_and(|(context, _, _)| context.can_act);
    ShieldReadiness { no_target: !has_target, can_grab, can_jump, can_up_smash, can_up_special }
        .for_recipes(policy.shield_grab_up_special, transition)
}

// Observation stage: build ordinary Rust values from read-only game calls.
// Startup/cancel/hit-status queries describe the real game; they do not
// make an input legal. The core uses these values to decide what to request.
// Full movement/ledge queries (including ground rays) are demand-driven.
// Stick-click/Y shortcuts use the existing motion sample, without ground rays.
/// Collects native ledge, opponent, and response facts for this pass.
/// # Safety
/// The pass must contain current validated native object references for its lifetime.
pub(super) unsafe fn collect_ledge(capture: &CaptureContext) -> LedgeFacts {
    let needs = &capture.needs;
    let pose = &capture.own.native;
    let assessment = &capture.tech_obs.assessment;
    let mut guard_threat = false;
    let mut guard_assessment = autopilot_guard::IncomingAssessment::Unavailable;
    let mut guard_ready = false;
    // Status-gated opponent acquisition comes first. Unrelated enemies stop at
    // their status checks; a ledge grab/getup gets full facts in this same pass.
    let ledge_opponent = if needs.observe_ledge
        && needs.literal_ledge_timeline
        && ledge_trap::needs_opponent_clock(pose.status, pose.motion_rate)
    {
        observations::tracked_ledge_clock(capture.reads, capture.tracked)
    } else {
        (needs.observe_ledge && !needs.literal_ledge_timeline)
            .then(|| {
                nearest_ledge_opponent(
                    capture.reads,
                    capture.object,
                    capture.object_id,
                    capture.config.ledge, capture.tracked, capture.preview,
                )
            })
            .flatten()
    };
    let response_observation = needs.observe_ledge
        && !needs.file_ledge_timeline
        && (ledge_opponent.is_some() || needs.continue_ledge_response);
    let spatial_timeline = needs.observe_ledge && needs.ground_ledge_timeline;
    let counter = capture.counter_envelope();
    let counter_ready = counter.is_some();
    let ledge_observation =
        if needs.observe_ledge || needs.observe_trump || needs.observe_guard || needs.observe_spacing || counter_ready {
            let spatial = capture.spatial_context();
            let position = spatial.position;
            let velocity = spatial.velocity;
            let guard_armed = (needs.observe_guard || needs.observe_spacing)
                && !needs.file_ledge_timeline
                && assessment.situation == situation::GROUND
                && !native_states::fighter_sequence_interrupted(capture.fighter_kind, assessment.status)
                && !capture.tech_obs.clatter;
            if guard_armed || counter_ready {
                // CONT_GUARD_ON, verified in pinned skyline-smash lua_const.rs.
                // Existing guard/shieldstun can retain ZR even during hitstop.
                guard_ready = needs.observe_guard
                    && capture.reads.shield_available(capture.object_id)
                    && (shielding(assessment.status)
                        || (!pose.stopped
                            && game::transition_enabled(capture.object, transition_terms::CONT_GUARD_ON)));
                guard_ready &= !kirby_assist_core::assistance::controller::action_owner::native_grab_active(
                    assessment.status,
                ) && !capture.flags.capture_link;
                guard_assessment = if let Some(envelope) = counter {
                    observations::incoming_counter_assessment(
                        capture.reads, capture.object, capture.object_id, velocity, envelope,
                    )
                } else {
                    capture.incoming(capture.defense_envelope())
                };
                guard_threat = capture.defense_envelope().includes(guard_assessment);
            }
            let context = GameplayContext {
                can_down_special: counter_ready,
                // A shielded ledge response owns its own tape even when
                // ordinary out-of-shield assistance is disabled.
                can_grab: needs.file_ledge_timeline
                    && out_of_shield::ground_grab_state(capture.shield_action_status())
                    && capture.standing_catch_ready(),
                manual_input_epoch: capture.policy.manual_input_epoch,
                ground_brake: if response_observation || spatial_timeline {
                    capture.reads.ground_brake(capture.object)
                } else {
                    None
                },
                safe_ground: if assessment.situation == situation::GROUND
                    && (response_observation || spatial_timeline)
                {
                    capture.reads.ground_support(capture.object, position, velocity[0])
                } else {
                    [false, false]
                },
                ..spatial
            };
            // The trump uses the current fighter's floor geometry, independently of the
            // opponent roster or Y acquisition range. Query native rays outside STATE.
            let edge = if needs.find_trump_edge
                && turbo_movement_allowed(context.status, context.situation, pose.stopped)
                && !capture.tech_obs.clatter
            {
                nearest_floor_edge(position, context.facing, |probe| {
                    let origin = game::Vector2 { x: probe[0], y: probe[1] + 2.0 };
                    let delta = game::Vector2 { x: 0.0, y: -6.0 };
                    game::ray_check(capture.object, &origin, &delta, true) != 0
                })
            } else {
                None
            };
            Some((context, ledge_opponent, edge))
        } else {
            None
        };
    LedgeFacts {
        observation: ledge_observation.filter(|_| needs.observe_ledge || needs.observe_trump),
        guard_ready,
        guard_threat,
        guard_assessment,
        guard_context: ledge_observation.map(|(context, _, _)| context),
    }
}

pub(super) unsafe fn counter_frame(capture: &CaptureContext, facts: &CapturedFacts) -> autopilot_guard::CounterFrame {
    use super::super::hitboxes::{AttackScan, DamageSlot};
    use kirby_assist_core::shared::observations::{projectile_geometry::Body, trajectory::Motion};
    let mut result = autopilot_guard::CounterFrame::default();
    let defense = capture.needs.observe_guard || capture.needs.observe_spacing
        || facts.simple_readiness.contains(&true)
        || capture.policy.self_shielded && capture.policy.oos_enabled;
    let counter = capture.needs.learn_counter.then(|| autopilot_guard::counter_window(
        capture.fighter_kind, capture.own.sequence_input_delay,
    )).flatten();
    let horizon = counter.map_or(0., |window| *window.end()).max(
        if defense { capture.defense_envelope().forecast } else { 0. }
    );
    if !(0. < horizon && horizon <= 120.) { return result; }
    if !game::supported_spacing_version() { return result; }
    let reads = capture.reads;
    let defender_situation = capture.own.native.situation;
    let counter_ready = facts.ledge.guard_context.is_some_and(|c| c.can_down_special);
    let ready = defense || counter_ready;
    let movement = |object, situation| -> Option<Motion> {
        let air = match situation {
            situation::GROUND => None,
            situation::AIR => Some(reads.air_physics(object, false)?),
            _ => return None,
        };
        Some(Motion { position: reads.position(object), velocity: reads.movement_velocity(object, false), air })
    };
    let Some(roster) = reads.roster() else { return result };
    let team = reads.team(capture.object);
    let Some(statuses) = game::with_current(|sample, _| {
        sample.fighters.map(|actor| actor.map(|f| (f.id, f.status)))
    }) else { return result };
    for source in roster.into_iter().flatten() {
        let Some(&(_, status)) = statuses.iter().flatten().find(|&&(id, _)| id == source) else { continue };
        // Neutral movement, grabs and interrupted actions cannot start a strike.
        if native_states::sequence_interrupted(status) || reaction_rules::automatic_start_status(status)
            || native_states::jump_or_fall(status)
            || kirby_assist_core::assistance::controller::action_owner::native_grab_active(status)
        { continue; }
        let Some(enemy) = reads.hostile_fighter(source, capture.object_id, team) else { continue };
        if reads.status_kind(enemy) != status || reads.is_stop(enemy) || reads.capture_link(enemy) { continue; }
        let kind = reads.fighter_kind(enemy);
        if native_states::fighter_noncombat(kind, status) { continue; }
        let motion = reads.motion_kind(enemy);
        let rate = reads.motion_rate(enemy);
        let frame = reads.motion_frame(enemy);
        if !kirby_assist_core::shared::timing::clock_known(motion, frame, rate)
            || kirby_assist_core::fighters::fighter_data::fighter(kind).is_none()
        { continue; }
        let Some(active) = game::fighter_attack_active(enemy) else { continue };
        let situation = reads.situation_kind(enemy);
        let Some(root) = movement(enemy, situation) else { continue };
        let depth = game::pos_z(enemy);
        let facing = reads.facing(enemy);
        let scale = reads.scale(enemy);
        if !depth.is_finite() || facing.abs() != 1. || !(0.01..=10.).contains(&scale) { continue; }
        let key = autopilot_guard::CounterMove { source, kind, status, motion, facing, scale, situation, defender_situation };
        let mut hits = Vec::new();
        if active {
            let mut scan = AttackScan::new(enemy);
            while let Some(slot) = scan.next_damage(reads, defender_situation, [0.; 2], false) {
                match slot {
                    DamageSlot::Hitbox { shape, shieldable } => hits.push((shape, shieldable)),
                    DamageSlot::Miss => {}
                    // An incomplete active shape must never train a later counter.
                    DamageSlot::Unknown => { hits.clear(); break; }
                }
            }
            if hits.is_empty() { continue; }
        }
        let body = if !active && ready
            && key.startup(frame, rate, counter_ready).is_some_and(|([start, _], _)| start <= horizon)
        {
            match reads.body(enemy, false) {
                Body::Measured(bounds) => Some(bounds),
                _ => None,
            }
        } else { None };
        result.attacks.push(autopilot_guard::CounterSample { key, rate, frame, root, depth, body, hits });
    }
    // The current swing can miss while the next one is already in the input window.
    // A missing defender blocks prediction, but never discards an observed attack.
    if ready && !capture.own.native.stopped && !result.attacks.is_empty() {
        if let Body::Measured(body) = reads.body(capture.object, true) {
            result.defender = movement(capture.object, defender_situation).map(|own| (own, body));
        }
    }
    result
}

/// Only standard directional motions can be selected again by the spacing controller.
unsafe fn measured_strikes(capture: &CaptureContext) -> Option<[Option<auto_spacing::Strike>; 8]> {
    use kirby_assist_core::{fighters::{fighter_data, native_states::status}, shared::timing::motion_hash};
    use super::super::hitboxes::{AttackScan, ActiveAttack};
    let pose = capture.own.native;
    if pose.stopped || pose.motion_rate != 1. || pose.motion_frame.fract() != 0.
        || !(0.0..120.).contains(&pose.motion_frame) || capture.flags.capture_link
    { return None; }
    let motion = pose.motion_kind;
    let standard = match (pose.situation, pose.status) {
        (situation::GROUND, status::ATTACK_S3) => motion == motion_hash("attack_s3_s"),
        (situation::GROUND, status::ATTACK_HI3) => motion == motion_hash("attack_hi3"),
        (situation::GROUND, status::ATTACK_LW3) => motion == motion_hash("attack_lw3"),
        (situation::AIR, status::ATTACK_AIR) => ["attack_air_f", "attack_air_b", "attack_air_hi", "attack_air_lw"]
            .iter().any(|name| motion_hash(name) == motion),
        _ => false,
    };
    let reads = capture.reads;
    let object = capture.object;
    if !standard || !game::supported_spacing_version() || game::fighter_attack_active(object) != Some(true)
        || pose.situation == situation::GROUND && [reads.speed_x(object), reads.speed_y(object)] != [0.; 2]
    { return None; }
    let data = fighter_data::fighter(capture.fighter_kind)?.move_for_motion(motion)?;
    let frame = pose.motion_frame as u16 + 1;
    if !data.active.iter().any(|s| s.native_frames().contains(&pose.motion_frame)) { return None; }
    let facing = reads.facing(object);
    let scale = reads.scale(object);
    let [x,y] = reads.position(object);
    let z = game::pos_z(object);
    if facing.abs() != 1. || !(0.01..=10.).contains(&scale) || !z.is_finite() { return None; }
    let relative = |[a,b,c]: [f32; 3]| [a-x,b-y,c-z];
    let mut scan = AttackScan::new(object);
    let mut strikes = [None; 8];
    while let Some(slot) = scan.next() {
        let ActiveAttack::Copied(attack) = slot else { return None };
        if !attack.targets_fighter()? { continue; }
        if !attack.power.is_finite() { return None; }
        if attack.power <= 0. { continue; }
        let hit = scan.geometry(reads, attack, [0.; 2])?;
        let slot = scan.current_slot();
        strikes[slot] = Some(auto_spacing::Strike { motion, slot: slot as u8, frame, facing, scale, situation: pose.situation,
            mask: attack.situation, start: relative(hit.start), end: relative(hit.end), radius: hit.radius });
    }
    Some(strikes)
}

/// Builds copied combat-target and attack-threat facts from the pass.
/// # Safety
/// Native object references in the pass must remain valid during this synchronous collection.
pub(super) unsafe fn collect_combat(capture: &CaptureContext) -> CombatFacts {
    let pose = &capture.own.native;
    let assessment = &capture.tech_obs.assessment;
    let (trip_targets, outward) = if capture.flags.trip_watch || capture.own.damage_stop {
        combat_targets(
            capture.reads,
            capture.object,
            capture.object_id,
            capture.flags.trip_watch,
            capture.own.damage_stop,
        )
    } else {
        (Default::default(), 0.0)
    };
    let recovery_frames = if capture.flags.trip_watch && !pose.stopped && pose.motion_kind != 0
        && matches!(assessment.status, native_states::status::ATTACK_LW3 | native_states::status::ATTACK_S3)
    {
        let cancel = game::cancel_frame(capture.object, pose.motion_kind, false);
        kirby_assist_core::shared::observations::gameplay::recovery_frames(
            pose.motion_frame, capture.reads.motion_end_frame(capture.object), cancel, pose.motion_rate,
        )
    } else {
        None
    };
    CombatFacts {
        strikes: measured_strikes(capture).unwrap_or_default(),
        facing: capture.reads.facing(capture.object),
        targets: trip_targets,
        recovery_frames,
        hit_now: capture.observe_hit.then(|| game::attack_infliction_now(capture.object, game::COLLISION_KIND_MASK_HIT)),
        outward,
    }
}

/// Opponent side and platform safety for the automatic posture assists.
/// Collects posture, floor-safety, and manual movement observations.
/// # Safety
/// The pass must contain current validated native object references.
pub(super) unsafe fn collect_posture(capture: &CaptureContext) -> PostureFacts {
    let assessment = &capture.tech_obs.assessment;
    // Capture the target before the first eligible tilt input reaches the mapper.
    let observe_posture_target = !capture.flags.capture_link && (capture.policy.posture_modes.0
        || capture.policy.posture_modes.1 && assessment.situation == situation::GROUND)
        && posture::Posture::needs_configured_target(
            assessment.status,
            assessment.situation,
            capture.own.native.stopped || capture.tech_obs.clatter,
        );
    let (posture_opponent, overlap) = if observe_posture_target {
        observations::posture_opponent(
            capture.reads,
            capture.object,
            capture.object_id,
            capture.own.sequence_input_delay,
            capture.policy.posture_modes.0 && assessment.situation == situation::GROUND,
        )
    } else {
        (None, false)
    };
    let posture_target =
        posture_opponent.map(|offset| offset[0]).filter(|x| x.is_finite() && x.abs() > 0.5).map(f32::signum);
    // A Down input on a passable platform may drop through. Leave those floors
    // free of automatic Down; walking remains capped on these floors.
    let posture_floor_safe = !capture.flags.capture_link && capture.policy.posture_modes.0
        && assessment.situation == situation::GROUND
        && overlap
        && !game::passable_ground(capture.object);
    PostureFacts { target: posture_target, floor_safe: posture_floor_safe }
}

/// Collects incoming-grab and spot-dodge context for an observation pass.
/// # Safety
/// Native objects must be revalidated and remain live during this query.
pub(super) unsafe fn collect_spot_dodge(
    capture: &CaptureContext,
) -> Option<(spot_dodge::Context, spot_dodge::GrabTargets)> {
    let pose = &capture.own.native;
    let assessment = &capture.tech_obs.assessment;
    // A confirmed zero-stun frame can accept escape before GUARD_DAMAGE ends.
    let action_status = capture.shield_action_status();
    // Observe pending ground dodges through hitstop without acquiring another request.
    if capture.policy.grab_dodge_enabled
        && !capture.flags.capture_link
        && assessment.situation == situation::GROUND
        && spot_dodge::observation_status(action_status, capture.policy.dodge_follow.is_some())
    {
        // Detect a real grab before querying our dodge transition. Keep the
        // ordinary sample even with no target so pending requests can release.
        let targets = observations::grab_targets(capture.reads, capture.object, capture.object_id);
        let spatial = capture.spatial_context();
        let position = spatial.position;
        let incoming =
            targets.iter().flatten().any(|target| target.forecast != spot_dodge::GrabForecast::NoContact);
        Some((
            spot_dodge::Context {
                object: capture.object_id,
                status: action_status,
                situation: assessment.situation,
                motion: pose.motion_kind,
                frame: pose.motion_frame,
                rate: pose.motion_rate,
                stopped: pose.stopped,
                can_spot_dodge: incoming && !capture.tech_obs.clatter && !pose.stopped && {
                    let escape = game::transition_enabled(capture.object, transition_terms::CONT_ESCAPE);
                    spot_dodge::native_ready(action_status, escape)
                },
                position,
                velocity: spatial.velocity,
            },
            targets,
        ))
    } else {
        None
    }
}

/// Collects copied damage-stop, launch, and survival geometry facts.
/// # Safety
/// `capture` must refer to the current validated fighter observation.
pub(super) unsafe fn collect_damage(capture: &CaptureContext, outward: f32) -> DamageFacts {
    let sdi_context = SdiContext {
        object: capture.object_id,
        damage_stop: capture.own.damage_stop,
        damage_percent: if capture.own.damage_stop {
            game::damage_percent(capture.object, 0)
        } else {
            0.0
        },
        input_delay: capture.own.sequence_input_delay,
        remaining: if capture.own.damage_stop { game::hitstop_remaining(capture.object) } else { 0 },
        outward,
    };
    // Read reserved launch velocity only for the damage victim during hitstop.
    // Pinned FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X/Y.
    let launch_window = kirby_assist_core::assistance::survival::launch_di_window(sdi_context.input_delay);
    let di_context = (capture.config.auto_di
        && capture.own.damage_stop
        && launch_window.is_some_and(|window| sdi_context.remaining <= window)
        && (native_states::status::DAMAGE_FLY..=native_states::status::DAMAGE_FALL)
            .contains(&capture.own.native.status))
    .then(|| auto_di::Context {
        object: capture.object_id,
        damage_stop: capture.own.damage_stop,
        remaining: sdi_context.remaining,
        launch: capture.reads.damage_launch(capture.object),
        outward,
    });
    let sdi_enabled = kirby_assist_core::assistance::survival::combat_assist::SdiState::eligible(
        capture.config.auto_sdi, sdi_context,
    );
    let (damage_geometry, damage_safety, damage_trajectory) = if di_context.is_some() || sdi_enabled {
        damage::observe(
            capture.reads,
            capture.object,
            sdi_context,
            capture.policy.damage_geometry,
            di_context.is_some(),
        )
    } else {
        (None, None, None)
    };
    DamageFacts {
        sdi_context,
        di_context,
        geometry: damage_geometry,
        safety: damage_safety,
        trajectory: damage_trajectory,
    }
}

/// Collects out-of-shield eligibility and timing facts for current targets.
/// # Safety
/// Native object accessors must remain valid for this synchronous query.
unsafe fn collect_oos_context(
    capture: &CaptureContext,
    readiness: ShieldReadiness,
    guard_threat: bool,
) -> Option<out_of_shield::Context> {
    let pose = &capture.own.native;
    let assessment = &capture.tech_obs.assessment;
    let guarding = shielding(assessment.status);
    ((capture.policy.oos_enabled && (capture.flags.scope.acquire || guarding))
        || capture.policy.oos_target.is_some())
    .then(|| {
        out_of_shield::Context {
            object: capture.object_id,
            kind: capture.fighter_kind,
            // Policy-only shield classification after verified zero stun;
            // the native status and recorded fighter snapshot stay untouched.
            status: if readiness.ready() { capture.shield_action_status() } else { assessment.status },
            motion: pose.motion_kind,
            frame: pose.motion_frame,
            rate: pose.motion_rate,
            stopped: pose.stopped,
            grounded: assessment.situation == situation::GROUND,
            position: capture.reads.position(capture.object),
            facing: capture.reads.facing(capture.object),
            shield_ready: readiness.ready(),
            can_grab: readiness.can_grab,
            can_jump: readiness.can_jump,
            can_up_smash: readiness.can_up_smash,
            can_up_special: readiness.can_up_special,
            threatened: guard_threat,
        }
    })
}
