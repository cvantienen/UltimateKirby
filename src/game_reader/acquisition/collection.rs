//! Ordered native collection and bounded spacing, rule, and readiness queries.
use super::*;
use kirby_assist_core::fighters::native_states::{situation, transition_terms};
use kirby_assist_core::fighters::{game_and_watch, kirby, native_states};
use kirby_assist_core::manual_controls::turbo_movement_allowed;
use kirby_assist_core::policies::out_of_shield::{shield_action_status, shielding, ShieldReadiness};
use kirby_assist_core::policies::{
    auto_spacing, autopilot_guard, counter as counter_policy, ledge_trap, out_of_shield, posture,
    reaction_rules, spot_dodge,
};
use kirby_assist_core::shared::observations::gameplay::{ObservedOpponent, Opponent};
use kirby_assist_core::shared::survival::auto_di;

impl CaptureContext<'_> {
    /// Use the same verified shield-stun boundary for dodge, reaction and grab decisions.
    fn shield_action_status(&self) -> i32 {
        shield_action_status(self.tech_obs.derived.assessment.status, self.own.native.shield_stun_frames)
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

/// Copied fighter observations shared by the combat policies.
#[derive(Clone, Copy)]
pub(super) struct CapturedFacts {
    /// Optional reaction-rule context and candidate targets.
    pub(super) rule_observation: Option<RuleObservation>,
    /// Per-event readiness results for simple rules.
    pub(super) simple_readiness: [bool; 3],
    /// Ledge, trump, and defensive guard facts.
    pub(super) ledge: LedgeFacts,
    /// Trip, aerial follow-up, and attacker-direction facts.
    pub(super) combat: CombatFacts,
    /// Posture target and floor-safety facts.
    pub(super) posture: PostureFacts,
    /// Validated gameplay context for manual actions.
    pub(super) manual_context: ManualContext,
    /// Vertical velocity copied for combo decisions.
    pub(super) combo_velocity_y: f32,
    /// Whether dodge-response conditions were satisfied.
    pub(super) dodge_response_ready: bool,
    /// Spot-dodge context and bounded candidate target array.
    pub(super) spot_observation: Option<([f32; 2], spot_dodge::Context, spot_dodge::GrabTargets)>,
    /// Damage-stop, launch, and survival geometry facts.
    pub(super) damage: DamageFacts,
    /// Optional out-of-shield response context.
    pub(super) oos_context: Option<out_of_shield::Context>,
    /// Optional projectile-reflection mode, context, and threat.
    pub(super) reflect_observation: Option<ReflectObservation>,
    /// Optional configured melee counter.
    pub(super) counter_observation: Option<CounterObservation>,
    pub(super) counter_attacker_poses: counter::AttackerPoses,
    pub(super) spacing_observation: Option<(auto_spacing::Config, GameplayContext, Option<Opponent>)>,
    pub(super) counter_aim_direction: Option<f32>,
}
/// Own context, nearby roll-read targets and the followed actor of the rule pass.
pub(super) type RuleObservation = (GameplayContext, [Option<ObservedOpponent>; 8], Option<Opponent>);
/// The configured reflector mode, its context and the best incoming projectile threat.
pub(super) type ReflectObservation =
    (game_and_watch::Config, game_and_watch::Context, Option<game_and_watch::Threat>);
pub(super) type CounterObservation =
    (counter_policy::Config, counter_policy::Context, Option<counter_policy::Threat>);

/// Collects every native fact the policies need, in the order the native reads
/// must happen. No `STATE` lock is held across a native read.
pub(super) unsafe fn collect_observations(capture: &CaptureContext) -> CapturedFacts {
    let CaptureContext { reads, object, object_id, own, .. } = *capture;
    let DerivedTechFacts { assessment, clatter, .. } = capture.tech_obs.derived;
    let scope = capture.flags.scope;
    // Read native data outside STATE's mutex to avoid re-entrant deadlocks.
    // One bounded roster pass, only while custom rules are enabled. Follow the
    // locked target through recovery without a second scan or stale position.
    let mut rule_observation = collect_rule_observation(capture);
    let simple_readiness = collect_simple_readiness(capture, rule_observation.as_ref());
    let oos_readiness = collect_oos_readiness(capture, rule_observation.as_ref());
    let mut ledge = collect_ledge(capture);
    if !ledge.guard_threat
        && !ledge.guard_ready
        && !own.native.stopped
        && shielding(own.native.status)
        && (rule_observation.is_some() || ledge.observation.is_some())
    {
        ledge.guard_assessment = observations::incoming_fighter_assessment(
            reads,
            object,
            object_id,
            reads.position(object),
            [reads.speed_x(object), reads.speed_y(object)],
            capture.policy.analysis_settings.defense_envelope(capture.fighter_kind),
        );
    }
    let shield_threat = ledge.guard_assessment.imminent(capture.own.configured.sequence_input_delay);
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
        facing: combat.trip_context.facing,
    };
    let combo_velocity_y =
        if combat.fair_hit_window || combat.fair_pending { reads.speed_y(object) } else { 0.0 };
    let dodge_response_ready = capture.policy.grab_dodge_enabled
        && !capture.policy.dodge_direct_up_b
        && !capture.flags.capture_link
        && !own.native.stopped
        && assessment.situation == situation::GROUND
        && (scope.acquire
            || scope.follow && assessment.status == native_states::ESCAPE && game::cancel_enabled(object));
    let spot_observation = collect_spot_dodge(capture);
    let damage = collect_damage(capture, combat.outward);
    let spacing_observation =
        game::queries::optional_feature(|| collect_spacing(capture, ledge.guard_assessment));
    let oos_context = collect_oos_context(capture, oos_readiness, shield_threat);
    let reflect_observation = game::queries::optional_feature(|| collect_reflect(capture));
    let mut poses = [None; 16];
    let counter_observation = game::queries::optional_counter(|| collect_counter(capture, &mut poses));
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
        reflect_observation,
        counter_observation,
        counter_attacker_poses: if counter_observation.is_some() { poses } else { [None; 16] },
        spacing_observation,
        counter_aim_direction: game::queries::optional_feature(|| collect_counter_aim(capture)),
    }
}

fn airborne_reaction_remaining(capture: &CaptureContext) -> Option<f32> {
    let pose = capture.own.native;
    capture
        .tech_obs
        .native
        .reaction_remaining
        .filter(|_| native_states::airborne_damage(pose.status, pose.situation))
}

pub(super) unsafe fn collect_spacing(
    capture: &CaptureContext,
    ground_threat: autopilot_guard::IncomingAssessment,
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
    spacing_config.tilt_stick = capture.config.auto_turn_tilts_c_stick_tilt_mapping;
    let spatial = capture.spatial_context();
    let position = spatial.position;
    let recovery_remaining = airborne_reaction_remaining(capture);
    let recovering = airborne_damage_input(pose.status, pose.situation, recovery_remaining);
    let available = !pose.stopped
        && !capture.tech_obs.derived.clatter
        && !capture.reads.capture_link(capture.object)
        && auto_spacing::input_available(
            capture.fighter_kind,
            pose.status,
            pose.situation,
            recovery_remaining,
        );
    let airborne = pose.situation == situation::AIR;
    let air_movement = airborne && (recovering || jump_or_fall(pose.status));
    let ground_ready = available
        && pose.situation == situation::GROUND
        && !matches!(pose.status, status::JUMP_SQUAT | status::GUARD_ON..=status::GUARD_DAMAGE)
        && (turbo_movement_allowed(pose.status, pose.situation, pose.stopped)
            || game::cancel_enabled(capture.object));
    let air_ready = available && airborne && (air_movement || game::cancel_enabled(capture.object));
    let ground_transition = |term| ground_ready && game::transition_enabled(capture.object, term);
    let mut context = GameplayContext {
        held: true,
        shield_threat: !airborne && ground_threat.imminent(capture.own.configured.sequence_input_delay),
        reaction_remaining: recovery_remaining,
        air_physics: if available && airborne {
            capture.reads.air_physics(capture.object, false)
        } else {
            None
        },
        can_control: available
            && (turbo_movement_allowed(pose.status, pose.situation, pose.stopped)
                || air_movement
                || airborne && pose.status == status::ATTACK_AIR),
        can_forward_tilt: Some(ground_transition(transition_terms::CONT_ATTACK_S3)),
        can_up_tilt: Some(ground_transition(transition_terms::CONT_ATTACK_HI3)),
        can_down_tilt: ground_transition(transition_terms::CONT_ATTACK_LW3),
        can_air_attack: air_ready
            && game::transition_enabled(capture.object, transition_terms::CONT_ATTACK_AIR),
        ..spatial
    };
    if context.situation == situation::AIR && (context.can_control || context.can_air_attack) {
        let incoming = observations::incoming_fighter_assessment(
            capture.reads,
            capture.object,
            capture.object_id,
            context.position,
            context.velocity,
            capture.policy.analysis_settings.defense_envelope(capture.fighter_kind),
        );
        context.shield_threat = incoming.contact_within(context.input_delay, 1.);
    }
    // A disjoint can reach past a closer opponent. Never retreat from
    // that unrelated fighter when the measured source is a projectile.
    let source = if context.situation == situation::GROUND && context.shield_threat {
        ground_threat.source()
    } else {
        None
    };
    let ranked = observations::spacing_opponent_ranked(
        capture.reads,
        capture.object,
        capture.object_id,
        4. + capture.own.configured.sequence_input_delay,
        spacing_config.engagement_range,
        spacing_config.engagement_height,
        source,
    );
    let target = ranked.map(|(enemy, _)| enemy);
    if context.can_control && context.situation == situation::GROUND {
        context.spacing_reach = ranked.map(|(_, reach)| reach);
        let adjustment = target.and_then(|enemy| auto_spacing::walk_adjustment(spacing_config, context, enemy));
        let limits = capture.reads.walk_limits(capture.object);
        context.walk_stick = limits.map(|(min, max)| {
            if adjustment.is_some_and(|(_, short)| short) { min } else { max }
        });
        context.safe_ground = capture.reads.ground_support(capture.object, position, context.velocity[0]);
        if let (Some(enemy), Some((direction, false)), Some(limits)) = (target, adjustment, limits) {
            if let Some(axis) = auto_spacing::retreat_axis(context, enemy, direction, limits) {
                if axis.abs() <= limits.1 {
                    context.walk_stick = Some(axis.abs());
                } else if observations::supported_path(capture.object, position, direction, 16.) {
                    context.retreat_stick = Some(axis);
                }
            }
        }
    }
    Some((spacing_config, context, target))
}

/// The one bounded rule-target pass: own context, nearby targets and the followed actor.
pub(super) unsafe fn collect_rule_observation(capture: &CaptureContext) -> Option<RuleObservation> {
    let CaptureContext { reads, object, object_id, own, .. } = *capture;
    let policy = &capture.policy;
    let scope = capture.flags.scope;
    let DerivedTechFacts { clatter, assessment, .. } = capture.tech_obs.derived;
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
        && !reads.capture_link(object);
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
                    && targets.iter().any(Option::is_some)
                    && game::transition_enabled(object, transition_terms::CONT_JUMP_SQUAT_BUTTON),

                previous_status: reads.previous_status(object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
                // Only admit a new grounded Up-B reaction when the native game
                // can accept it now; ordinary reaction tapes use their own readiness.
                can_act: policy.want_up_special
                    && ground_action
                    && (scope.acquire
                        || shield_recovered
                        || scope.follow
                            && assessment.status == native_states::ESCAPE
                            && game::cancel_enabled(object))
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

/// Per-event readiness is computed outside STATE, only for an actual nearby
/// candidate. Ordinary fighter recipes never depend on Up-B availability.
pub(super) unsafe fn collect_simple_readiness(
    capture: &CaptureContext,
    rule_observation: Option<&RuleObservation>,
) -> [bool; 3] {
    use transition_terms::CONT_CATCH;
    let Some((context, targets, _)) = rule_observation else {
        return [false; 3];
    };
    reaction_rules::simple_readiness(capture.policy.simple_starts, *context, targets, || {
        game::transition_enabled(capture.object, CONT_CATCH) || ground_jump_ready(capture.object)
    })
}

unsafe fn ground_jump_ready(object: *mut game::Object) -> bool {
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
    let assessment = capture.tech_obs.derived.assessment;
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
    let can_grab = has_target
        && out_of_shield::automatic_grab_ready_with_shield(grab_status, policy.self_shielded, |term| {
            game::transition_enabled(object, term)
        });
    let can_jump = has_target && policy.ordinary_backup && policy.self_shielded && ground_jump_ready(object);
    // Use the same native Up-B observation for both admission and playback.
    let can_up_special =
        has_target && policy.self_shielded && rule_observation.is_some_and(|(context, _, _)| context.can_act);
    ShieldReadiness { no_target: !has_target, can_grab, can_jump, can_up_special }
}

/// Own-fighter and opponent facts for the ledge, trump and defensive-guard policies.
#[derive(Clone, Copy)]
pub(super) struct LedgeFacts {
    /// Optional copied context for ledge/trump/ground rules.
    pub(super) observation: Option<LedgeObservation>,
    /// Whether native guard input is available for a ledge response.
    pub(super) guard_ready: bool,
    /// Whether an incoming threat requires defensive guard.
    pub(super) guard_threat: bool,
    pub(super) guard_assessment: autopilot_guard::IncomingAssessment,
    pub(super) guard_context: Option<GameplayContext>,
}
/// Own context, the ledge opponent and the trump edge.
pub(super) type LedgeObservation = (GameplayContext, Option<Opponent>, Option<[f32; 2]>);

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
    let assessment = &capture.tech_obs.derived.assessment;
    let mut guard_threat = false;
    let mut guard_assessment = autopilot_guard::IncomingAssessment::Clear;
    let mut guard_ready = false;
    // Status-gated opponent acquisition comes first. Unrelated enemies stop at
    // their status checks; a ledge grab/getup gets full facts in this same pass.
    let ledge_opponent = if needs.observe_ledge
        && needs.literal_ledge_timeline
        && ledge_trap::needs_opponent_clock(pose.status, pose.motion_rate)
    {
        observations::tracked_ledge_clock(capture.reads)
    } else {
        (needs.observe_ledge && !needs.literal_ledge_timeline)
            .then(|| {
                nearest_ledge_opponent(
                    capture.reads,
                    capture.object,
                    capture.object_id,
                    capture.config.assist,
                )
            })
            .flatten()
    };
    let response_observation = needs.observe_ledge
        && !needs.file_ledge_timeline
        && (ledge_opponent.is_some() || needs.continue_ledge_response);
    let spatial_timeline = needs.observe_ledge && needs.ground_ledge_timeline;
    let ledge_observation =
        if needs.observe_ledge || needs.observe_trump || needs.observe_guard || needs.observe_spacing {
            let spatial = capture.spatial_context();
            let position = spatial.position;
            let velocity = spatial.velocity;
            let guard_armed = (needs.observe_guard || needs.observe_spacing)
                && !needs.file_ledge_timeline
                && assessment.situation == situation::GROUND
                && !native_states::fighter_sequence_interrupted(capture.fighter_kind, assessment.status)
                && !capture.tech_obs.derived.clatter;
            if guard_armed {
                // CONT_GUARD_ON, verified in pinned skyline-smash lua_const.rs.
                // Existing guard/shieldstun can retain ZR even during hitstop.
                guard_ready = needs.observe_guard
                    && (shielding(assessment.status)
                        || (!pose.stopped
                            && game::transition_enabled(capture.object, transition_terms::CONT_GUARD_ON)));
                guard_ready &= !kirby_assist_core::shared::controller::action_owner::native_grab_active(
                    assessment.status,
                ) && !capture.reads.capture_link(capture.object);
                guard_assessment = observations::incoming_fighter_assessment(
                    capture.reads,
                    capture.object,
                    capture.object_id,
                    position,
                    velocity,
                    capture.policy.analysis_settings.defense_envelope(capture.fighter_kind),
                );
                guard_threat = guard_assessment.imminent(capture.own.configured.sequence_input_delay);
            }
            // File actions are literal inputs; do not query move startup/readiness.
            let context = GameplayContext {
                manual_input_epoch: capture.policy.manual_input_epoch,
                ground_brake: if response_observation || spatial_timeline {
                    capture.reads.ground_brake(capture.object)
                } else {
                    None
                },
                previous_status: capture
                    .reads
                    .previous_status(capture.object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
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
                && !capture.tech_obs.derived.clatter
            {
                let budget = game::queries::OptionalProbeLease::acquire();
                let edge = nearest_floor_edge(position, context.facing, |probe| {
                    let origin = game::Vector2 { x: probe[0], y: probe[1] + 2.0 };
                    let delta = game::Vector2 { x: 0.0, y: -6.0 };
                    game::ray_check(capture.object, &origin, &delta, true) != 0
                });
                edge.filter(|_| budget.complete())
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

/// Kirby follow-up contexts and the attacker direction used by SDI/DI.
/// Copied target and movement facts for combat and launch policies.
#[derive(Clone, Copy)]
pub(super) struct CombatFacts {
    /// Native-compatible Kirby trip target context.
    pub(super) trip_context: kirby::TripContext,
    /// Native-compatible fair follow-up context.
    pub(super) fair_context: kirby::FairContext,
    /// Whether a fair follow-up request is pending.
    pub(super) fair_pending: bool,
    /// Whether a fair hit window is currently active.
    pub(super) fair_hit_window: bool,
    /// Signed attacker direction used for outward DI.
    pub(super) outward: f32,
}

/// Builds copied combat-target and attack-threat facts from the pass.
/// # Safety
/// Native object references in the pass must remain valid during this synchronous collection.
pub(super) unsafe fn collect_combat(capture: &CaptureContext) -> CombatFacts {
    let pose = &capture.own.native;
    let assessment = &capture.tech_obs.derived.assessment;
    let (trip_targets, outward) = if capture.flags.trip_watch || capture.own.derived.damage_stop {
        combat_targets(
            capture.reads,
            capture.object,
            capture.object_id,
            capture.flags.trip_watch,
            capture.own.derived.damage_stop,
        )
    } else {
        (Default::default(), 0.0)
    };
    let followup_observation = kirby_followups::Observation {
        object: capture.object_id,
        kind: capture.fighter_kind,
        status: assessment.status,
        situation: assessment.situation,
        motion: pose.motion_kind,
        frame: pose.motion_frame,
        rate: pose.motion_rate,
        stopped: pose.stopped,
        facing: capture.reads.facing(capture.object),
    };
    let trip_context =
        kirby_followups::trip_context(&followup_observation, capture.flags.trip_kirby, trip_targets);
    let fair_pending = capture.policy.fair_pending;
    // Only the still-supported Kirby automatic fair-one follow-up needs hit
    // evidence. Retired manually bound finishers do not widen this window.
    let fair_hit_window = kirby_followups::fair_hit_window(
        capture.policy.automatic_suspended,
        kirby_followups::is_kirby(capture.fighter_kind),
        capture.config.kirby_fair1_smash,
        assessment.status,
        pose.motion_kind,
    );
    let fair_context = kirby_followups::fair_context(&followup_observation, fair_hit_window, || {
        game::attack_infliction_now(capture.object, game::COLLISION_KIND_MASK_HIT)
    });
    CombatFacts { trip_context, fair_context, fair_pending, fair_hit_window, outward }
}

/// Opponent side and platform safety for the automatic posture assists.
/// Captures the selected facing target and platform safety result.
#[derive(Clone, Copy)]
pub(super) struct PostureFacts {
    /// Opponent-relative target side, if an opponent was observed.
    pub(super) target: Option<f32>,
    /// Whether the proposed posture movement is safe on the current floor.
    pub(super) floor_safe: bool,
}

/// Collects posture, floor-safety, and manual movement observations.
/// # Safety
/// The pass must contain current validated native object references.
pub(super) unsafe fn collect_posture(capture: &CaptureContext) -> PostureFacts {
    let assessment = &capture.tech_obs.derived.assessment;
    // Capture the target before the first eligible tilt input reaches the mapper.
    let observe_posture_target = (capture.policy.posture_modes.0
        || capture.policy.posture_modes.1 && assessment.situation == situation::GROUND)
        && posture::Posture::needs_configured_target(
            assessment.status,
            assessment.situation,
            capture.own.native.stopped || capture.tech_obs.derived.clatter,
        );
    let posture_opponent = if observe_posture_target {
        observations::posture_opponent(
            capture.reads,
            capture.object,
            capture.object_id,
            capture.own.configured.sequence_input_delay,
        )
    } else {
        None
    };
    let posture_target =
        posture_opponent.map(|offset| offset[0]).filter(|x| x.is_finite() && x.abs() > 0.5).map(f32::signum);
    // A Down input on a passable platform may drop through. Leave those floors
    // free of automatic Down; walking remains capped on these floors.
    let posture_floor_safe = capture.policy.posture_modes.0
        && assessment.situation == situation::GROUND
        && posture::Posture::opponent_near_with(
            posture_opponent,
            capture.policy.analysis_settings.get(kirby_assist_core::config::fighter::CROUCH_RANGE),
            capture.policy.analysis_settings.get(kirby_assist_core::config::fighter::CROUCH_HEIGHT),
        )
        && !game::passable_ground(capture.object);
    PostureFacts { target: posture_target, floor_safe: posture_floor_safe }
}

/// Collects incoming-grab and spot-dodge context for an observation pass.
/// # Safety
/// Native objects must be revalidated and remain live during this query.
pub(super) unsafe fn collect_spot_dodge(
    capture: &CaptureContext,
) -> Option<([f32; 2], spot_dodge::Context, spot_dodge::GrabTargets)> {
    let pose = &capture.own.native;
    let assessment = &capture.tech_obs.derived.assessment;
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
        let mut targets = observations::grab_targets(
            capture.reads,
            capture.object,
            capture.object_id,
            capture.policy.analysis_settings.defense_envelope(capture.fighter_kind),
        );
        let mut position = capture.reads.position(capture.object);
        let body = spot_dodge::startup_geometry(
            &mut targets,
            &mut position,
            || capture.reads.body(capture.object, true),
            || capture.policy.analysis_settings.grab_dodge_body(capture.reads.scale(capture.object)),
        );
        let incoming =
            targets.iter().flatten().any(|target| target.forecast != spot_dodge::GrabForecast::NoContact);
        Some((
            body,
            spot_dodge::Context {
                object: capture.object_id,
                status: action_status,
                situation: assessment.situation,
                motion: pose.motion_kind,
                frame: pose.motion_frame,
                rate: pose.motion_rate,
                stopped: pose.stopped,
                can_spot_dodge: incoming && !capture.tech_obs.derived.clatter && !pose.stopped && {
                    let escape = game::transition_enabled(capture.object, transition_terms::CONT_ESCAPE);
                    spot_dodge::native_ready(action_status, escape)
                },
                position,
                velocity: [capture.reads.speed_x(capture.object), capture.reads.speed_y(capture.object)],
            },
            targets,
        ))
    } else {
        None
    }
}

/// Copied launch and environment inputs for damage survival policies.
#[derive(Clone, Copy)]
pub(super) struct DamageFacts {
    /// SDI context derived from the current damage-stop observation.
    pub(super) sdi_context: SdiContext,
    /// Optional DI context for the current launch.
    pub(super) di_context: Option<auto_di::Context>,
    /// Cached blast-zone bounds used for trajectory analysis.
    pub(super) geometry: Option<damage::GeometryCache>,
    /// Copied position and blast bounds for SDI safety.
    pub(super) safety: Option<damage::SafetyContext>,
    /// Optional predicted launch trajectory.
    pub(super) trajectory: Option<auto_di::Trajectory>,
}

/// Collects copied damage-stop, launch, and survival geometry facts.
/// # Safety
/// `capture` must refer to the current validated fighter observation.
pub(super) unsafe fn collect_damage(capture: &CaptureContext, outward: f32) -> DamageFacts {
    let sdi_context = SdiContext {
        object: capture.object_id,
        damage_stop: capture.own.derived.damage_stop,
        damage_percent: if capture.own.derived.damage_stop {
            game::damage_percent(capture.object, 0)
        } else {
            0.0
        },
        input_delay: capture.own.configured.sequence_input_delay,
        remaining: if capture.own.derived.damage_stop { game::hitstop_remaining(capture.object) } else { 0 },
        outward,
    };
    // Read reserved launch velocity only for the damage victim during hitstop.
    // Pinned FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X/Y.
    let launch_window = kirby_assist_core::shared::survival::launch_di_window(sdi_context.input_delay);
    let di_context = (capture.config.auto_di.enabled
        && capture.own.derived.damage_stop
        && launch_window.is_some_and(|window| sdi_context.remaining <= window)
        && (native_states::status::DAMAGE_FLY..=native_states::status::DAMAGE_FALL)
            .contains(&capture.own.native.status))
    .then(|| auto_di::Context {
        object: capture.object_id,
        damage_stop: capture.own.derived.damage_stop,
        remaining: sdi_context.remaining,
        launch: capture.reads.damage_launch(capture.object),
        outward,
    });
    let sdi_enabled = capture.config.auto_sdi
        && capture.own.derived.damage_stop
        && launch_window.is_some_and(|window| sdi_context.remaining > window)
        && (0.0..=60.0).contains(&sdi_context.damage_percent);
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
    let assessment = &capture.tech_obs.derived.assessment;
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
            can_up_special: readiness.can_up_special,
            threatened: guard_threat,
        }
    })
}

/// Reflector observation: the configured mode, the tracked projectile and its threat.
/// # Safety
/// The supplied pass must contain a live validated fighter accessor.
pub(super) unsafe fn collect_reflect(capture: &CaptureContext) -> Option<ReflectObservation> {
    let configured = capture.policy.reflect_config;
    let allowed = capture.policy.reflect_allowed
        && !capture.policy.automatic_suspended
        && !capture.tech_obs.derived.clatter;
    reflect::observe(
        capture.reads,
        capture.object,
        capture.object_id,
        capture.fighter_kind,
        configured,
        capture.policy.reflect_targets.as_ref(),
        allowed,
    )
}

pub(super) unsafe fn collect_counter_aim(capture: &CaptureContext) -> Option<f32> {
    if capture.own.native.stopped
        || capture.own.native.status != native_states::status::SPECIAL_LW
        || capture.fighter_kind != kirby_assist_core::fighters::fighter_kinds::LUCINA
    {
        return None;
    }
    let mut id = capture.policy.counter_aim_target?;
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
    if id == capture.object_id
        || !capture.reads.roster()?.contains(&Some(id))
        || !capture.reads.hostile_to(enemy, capture.reads.team(capture.object))
    {
        return None;
    }
    let delay = capture.own.configured.sequence_input_delay;
    let speed = |actor| {
        if delay == 0. || capture.reads.is_stop(actor) {
            0.
        } else {
            capture.reads.projected_speed_x(actor, delay.min(4.))
        }
    };
    counter_policy::aim_offset(
        capture.reads.pos_x(enemy) - capture.reads.pos_x(capture.object),
        speed(enemy) - speed(capture.object),
        delay,
    )
}

unsafe fn collect_counter(
    capture: &CaptureContext,
    poses: &mut counter::AttackerPoses,
) -> Option<CounterObservation> {
    let configured = capture.policy.counter_config;
    let allowed = capture.policy.counter_allowed && !capture.tech_obs.derived.clatter;
    counter::observe_tracked(
        capture.reads,
        capture.object,
        capture.object_id,
        capture.fighter_kind,
        configured,
        allowed,
        poses,
    )
}
