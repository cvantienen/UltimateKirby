//! Ordered native collection and bounded spacing, rule, and readiness queries.
use super::*;

/// Tests locked and nearby targets against the configured ground-rule watch range.
pub(super) fn rule_needs_ground_observation(
    ground_watch: Option<(f32, f32, bool)>,
    target_is_locked: bool,
    targets: &[Option<kirby_assist_core::shared::observations::gameplay::ObservedOpponent>; 8],
    position: [f32; 2],
    follow_requested: bool,
    follow: Option<&kirby_assist_core::shared::observations::gameplay::Opponent>,
) -> bool {
    let Some((distance, height, active)) = ground_watch else {
        return false;
    };
    if target_is_locked {
        return active;
    }

    let limits = [distance, height];
    targets.iter().flatten().any(|target| {
        (kirby_assist_core::policies::reaction_rules::simple_event_for_status(target.status).is_some()
            || target.vulnerable_in.is_some())
            && observations::within_observation_range(position, target.position, limits)
    }) || follow_requested
        && follow.is_some_and(|enemy| {
            observations::within_observation_range(position, enemy.position, limits)
        })
}

/// Everything the fighter's observation reads from the game before sampling any policy.
/// Aggregates copied observations for the later policy-sampling stages.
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
    pub(super) spot_observation: Option<(
        [f32; 2],
        kirby_assist_core::policies::spot_dodge::Context,
        kirby_assist_core::policies::spot_dodge::GrabTargets,
    )>,
    /// Damage-stop, launch, and survival geometry facts.
    pub(super) damage: DamageFacts,
    /// Optional out-of-shield response context.
    pub(super) oos_context: Option<kirby_assist_core::policies::out_of_shield::Context>,
    /// Optional projectile-reflection mode, context, and threat.
    pub(super) reflect_observation: Option<ReflectObservation>,
    /// Optional configured melee counter.
    pub(super) counter_observation: Option<CounterObservation>,
    pub(super) counter_attacker_poses: [Option<(u32, i32, u64, f32)>; 16],
    pub(super) spacing_observation: Option<(
        kirby_assist_core::policies::auto_spacing::Config,
        GameplayContext,
        Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    )>,
    pub(super) counter_aim_direction: Option<f32>,
}
/// Own context, nearby roll-read targets and the followed actor of the rule pass.
/// Tuple containing current gameplay facts and bounded rule candidates.
pub(super) type RuleObservation = (
    GameplayContext,
    [Option<kirby_assist_core::shared::observations::gameplay::ObservedOpponent>; 8],
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
);
/// The configured reflector mode, its context and the best incoming projectile threat.
/// Tuple pairing reflection configuration, context, and selected projectile threat.
pub(super) type ReflectObservation = (
    kirby_assist_core::fighters::game_and_watch::Config,
    kirby_assist_core::fighters::game_and_watch::Context,
    Option<kirby_assist_core::fighters::game_and_watch::Threat>,
);
pub(super) type CounterObservation = (
    kirby_assist_core::policies::counter::Config,
    kirby_assist_core::policies::counter::Context,
    Option<kirby_assist_core::policies::counter::Threat>,
);

/// Collects every native fact the policies need, in the order the native reads
/// must happen. No `STATE` lock is held across a native read.
pub(super) unsafe fn collect_observations(capture: &CaptureContext) -> CapturedFacts {
    let CaptureContext {
        reads,
        object,
        object_id,
        own,
        tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                dodge_direct_up_b,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                ..
            },
        ..
    } = *capture;
    // Read native data outside STATE's mutex to avoid re-entrant deadlocks.
    // One bounded roster pass, only while custom rules are enabled. Follow the
    // locked target through recovery without a second scan or stale position.
    let mut rule_observation = collect_rule_observation(capture);
    let simple_readiness = collect_simple_readiness(capture, rule_observation);
    let oos_readiness = collect_oos_readiness(capture, rule_observation);
    let mut ledge = collect_ledge(capture);
    if !ledge.guard_threat && !ledge.guard_ready
            && !own.native.stopped
            && matches!(
                own.native.status,
                kirby_assist_core::fighters::native_states::GUARD_ON
                    | kirby_assist_core::fighters::native_states::GUARD
                    | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
            )
            && (rule_observation.is_some() || ledge.observation.is_some())
    {
        ledge.guard_assessment = observations::incoming_fighter_assessment(
            reads,
            object,
            object_id,
            [reads.pos_x(object), reads.pos_y(object)],
            [reads.speed_x(object), reads.speed_y(object)],
            capture.policy.analysis_settings.shield(),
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
        status: capture.tech_obs.derived.assessment.status,
        situation: capture.tech_obs.derived.assessment.situation,
        motion: own.native.motion_kind,
        frame: own.native.motion_frame,
        rate: own.native.motion_rate,
        stopped: own.native.stopped || clatter,
        facing: combat.trip_context.facing,
    };
    let combo_velocity_y = if combat.fair_hit_window || combat.fair_pending {
        reads.speed_y(object)
    } else {
        0.0
    };
    let dodge_response_ready = if grab_dodge_enabled && !dodge_direct_up_b {
        !own_capture_link
            && !own.native.stopped
            && capture.tech_obs.derived.assessment.situation
                == kirby_assist_core::fighters::native_states::situation::GROUND
            && (automatic_scope.acquire
                || automatic_scope.follow
                    && capture.tech_obs.derived.assessment.status == kirby_assist_core::fighters::native_states::ESCAPE
                    && game::cancel_enabled(object))
    } else {
        false
    };
    let spot_observation = collect_spot_dodge(capture);
    let damage = collect_damage(capture, combat.outward);
    let mut spacing_observation = game::queries::optional_feature(|| collect_spacing(capture));
    if let Some((_, context, _)) = spacing_observation.as_mut() {
        if context.situation == kirby_assist_core::fighters::native_states::situation::GROUND {
            context.shield_threat = shield_threat;
        }
    }
    let oos_context = collect_oos_context(capture, oos_readiness, shield_threat);
    let reflect_observation = game::queries::optional_feature(|| collect_reflect(capture));
    let counter_observation = game::queries::optional_counter(|| collect_counter(capture));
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
        counter_attacker_poses: if capture.policy.counter_held && counter_observation.is_some() {
            counter::attacker_poses(capture.reads, capture.object, capture.object_id)
        } else {
            [None; 16]
        },
        spacing_observation,
        counter_aim_direction: game::queries::optional_feature(|| collect_counter_aim(capture)),
    }
}

// Reaction work is only present on damage samples. Reading it for an
// ordinary aerial attack would invalidate unrelated assists in this lease.
unsafe fn airborne_reaction_remaining(capture: &CaptureContext) -> Option<f32> {
    use kirby_assist_core::fighters::native_states::{situation, status, work_ids};
    let pose = capture.own.native;
    if pose.situation != situation::AIR || !(status::DAMAGE_AIR..=status::DAMAGE_FALL).contains(&pose.status) {
        return None;
    }
    if kirby_assist_core::shared::survival::tech_prediction::is_tumble_status(pose.status) {
        return capture.tech_obs.native.reaction_remaining;
    }
    Some(game::work_float(capture.object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME))
}


pub(super) unsafe fn collect_spacing(
    capture: &CaptureContext,
) -> Option<(
    kirby_assist_core::policies::auto_spacing::Config,
    GameplayContext,
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
)> {
    if !capture.policy.spacing_allowed {
        return None;
    }
    let mut spacing_config = capture.policy.analysis_settings.live_spacing(capture.fighter_kind, capture.reads.scale(capture.object))?;
    spacing_config.tilt_stick = capture.config.auto_turn_tilts_c_stick_tilt_mapping;
    let ranked = observations::spacing_opponent_ranked(capture.reads, capture.object, capture.object_id,
        4. + capture.own.configured.sequence_input_delay,
        spacing_config.engagement_range, spacing_config.engagement_height);
    let target = ranked.map(|(enemy, _)| enemy);
    let spatial = capture.spatial_context();
    let position = spatial.position;
    let recovery_remaining = airborne_reaction_remaining(capture);
    let recovering = kirby_assist_core::fighters::native_states::airborne_damage_input(
        capture.own.native.status, capture.own.native.situation, recovery_remaining,
    );
    let available = !capture.own.native.stopped
        && !capture.tech_obs.derived.clatter
        && !capture.reads.capture_link(capture.object)
        && kirby_assist_core::policies::auto_spacing::input_available(
            capture.fighter_kind, capture.own.native.status, capture.own.native.situation, recovery_remaining,
        );
    let ground_ready = available
        && capture.own.native.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (matches!(
            capture.own.native.status,
            kirby_assist_core::fighters::native_states::status::WAIT
                | kirby_assist_core::fighters::native_states::status::WALK
                | kirby_assist_core::fighters::native_states::status::TURN
                | kirby_assist_core::fighters::native_states::status::SQUAT
                ..=kirby_assist_core::fighters::native_states::status::SQUAT_RV
        ) || game::cancel_enabled(capture.object))
        && !matches!(
            capture.own.native.status,
            kirby_assist_core::fighters::native_states::status::JUMP_SQUAT
                | kirby_assist_core::fighters::native_states::status::GUARD_ON
                ..=kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE
        );
    let air_ready = available
        && capture.own.native.situation == kirby_assist_core::fighters::native_states::situation::AIR
        && (recovering
            || kirby_assist_core::fighters::native_states::jump_or_fall(capture.own.native.status)
            || game::cancel_enabled(capture.object));
    let mut context = GameplayContext {
        held: true,

        air_physics: (available && capture.own.native.situation
            == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| capture.reads.air_physics(capture.object, false)).flatten(),
        can_control: available
            && (capture.own.native.situation == kirby_assist_core::fighters::native_states::situation::GROUND
                && matches!(capture.own.native.status, kirby_assist_core::fighters::native_states::status::WAIT
                ..=kirby_assist_core::fighters::native_states::status::TURN_RUN_BRAKE
                | kirby_assist_core::fighters::native_states::status::SQUAT
                    ..=kirby_assist_core::fighters::native_states::status::SQUAT_RV)
                || recovering
                || kirby_assist_core::fighters::native_states::jump_or_fall(capture.own.native.status)
                || capture.own.native.situation == kirby_assist_core::fighters::native_states::situation::AIR
                    && capture.own.native.status == kirby_assist_core::fighters::native_states::status::ATTACK_AIR),
        can_forward_tilt: Some(ground_ready
            && game::transition_enabled(
                capture.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_S3,
            )),
        can_up_tilt: Some(ground_ready
            && game::transition_enabled(
                capture.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_HI3,
            )),
        can_down_tilt: ground_ready
            && game::transition_enabled(
                capture.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_LW3,
            ),
        can_air_attack: air_ready
            && game::transition_enabled(
                capture.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_AIR,
            ),
        ..spatial
    };
    if context.situation == kirby_assist_core::fighters::native_states::situation::AIR
        && (context.can_control || context.can_air_attack)
    {
        let incoming = observations::incoming_fighter_assessment(
            capture.reads,
            capture.object,
            capture.object_id,
            context.position,
            context.velocity,
            capture.policy.analysis_settings.shield(),
        );
        context.shield_threat = matches!(incoming,
            kirby_assist_core::policies::autopilot_guard::IncomingAssessment::ObservedGeometry {
                time: Some(time), hit: true, ..
            } if time <= context.input_delay + 1.);
    }
    if context.can_control && context.situation == kirby_assist_core::fighters::native_states::situation::GROUND {
        if let Some((enemy, reach)) = ranked {
            context.spacing_reach = Some(reach);
            if let Some((_, short)) = kirby_assist_core::policies::auto_spacing::walk_adjustment(
                spacing_config, context, enemy,
            ) {
                context.walk_stick = capture.reads.walk_limits(capture.object)
                    .map(|(min, max)| if short { min } else { max });
                context.safe_ground = capture.reads.ground_support(capture.object, position, context.velocity[0]);
            }
        }
    }
    Some((spacing_config, context, target))
}

/// The one bounded rule-target pass: own context, nearby targets and the followed actor.
pub(super) unsafe fn collect_rule_observation(capture: &CaptureContext) -> Option<RuleObservation> {
    let CaptureContext {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                rules_on,
                rule_target,
                reaction_target,
                oos_enabled,
                oos_target,
                dodge_follow,
                automatic_sequence_committed,
                rules_ground,
                self_shielded,
                manual_input_epoch,
                want_up_special,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                ..
            },
        own: own @ NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *capture;
    let airborne_reaction = rules_on
        && !stopped && !clatter
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::AIR
        && !reads.capture_link(object)
        && (kirby_assist_core::fighters::native_states::jump_or_fall(assessment.status)
            || kirby_assist_core::fighters::native_states::airborne_damage_input(assessment.status, assessment.situation,
                airborne_reaction_remaining(capture)));
    let action_status = kirby_assist_core::policies::out_of_shield::shield_action_status(
        assessment.status, own.native.shield_stun_frames,
    );
    let shield_recovered = self_shielded && !stopped && !clatter && !own_capture_link
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && action_status != assessment.status;
    let watch_reactions = rules_on
        && (automatic_scope.acquire || airborne_reaction || shield_recovered);
    let watch_shield_punish = oos_enabled && self_shielded
        && (automatic_scope.acquire || shield_recovered);
    if automatic_scope.acquire && (rules_on || oos_enabled)
        || watch_shield_punish
        || watch_reactions
        || airborne_reaction
        || rule_target.is_some()
        || oos_target.is_some()
        || dodge_follow.is_some()
    {
        let (targets, follow) =
            if !clatter && (automatic_scope.observe_targets() || watch_shield_punish || watch_reactions) {
                observations::rule_targets(
                    reads,
                    object,
                    object_id,
                    observations::RuleTargetQuery {
                        follow: reaction_target,
                        watch_shield_punish,
                        watch_events: watch_reactions,
                        sequence_follow: automatic_sequence_committed,
                    },
                )
            } else {
                ([None; 8], None)
            };
        let spatial = capture.spatial_context();
        let position = spatial.position;
        let velocity = spatial.velocity;
        let rule_needs_ground = rule_needs_ground_observation(
            rules_ground,
            rule_target.is_some() || oos_target.is_some(),
            &targets,
            position,
            dodge_follow.is_some(),
            follow.as_ref(),
        );
        let needs_ground = assessment.situation
            == kirby_assist_core::fighters::native_states::situation::GROUND
            && rule_needs_ground;
        Some((
            GameplayContext {
                held: true,
                manual_input_epoch,
                can_air_attack: airborne_reaction,
                air_physics: airborne_reaction.then(|| reads.air_physics(object, false)).flatten(),
                can_jump: !stopped && !clatter && !own_capture_link
                    && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
                    && targets.iter().any(Option::is_some)
                    && game::transition_enabled(object,
                        kirby_assist_core::fighters::native_states::transition_terms::CONT_JUMP_SQUAT_BUTTON),

                previous_status: reads
                    .previous_status(object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
                // Only admit a new grounded Up-B reaction when the native game
                // can accept it now; ordinary reaction tapes use their own readiness.
                can_act: want_up_special
                    && !own_capture_link
                    && !clatter
                    && !stopped
                    && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
                    && (automatic_scope.acquire || watch_reactions && shield_recovered
                        || automatic_scope.follow
                            && assessment.status == kirby_assist_core::fighters::native_states::ESCAPE
                            && game::cancel_enabled(object))
                    && game::transition_enabled(
                        object,
                        kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_HI,
                    ), // CONT_SPECIAL_HI
                ground_brake: if assessment.situation
                    == kirby_assist_core::fighters::native_states::situation::GROUND
                    && rule_needs_ground
                {
                    reads.ground_brake(object)
                } else {
                    None
                },
                safe_ground: if needs_ground {
                    reads.ground_support(object, position, velocity[0])
                } else {
                    [false; 2]
                },
                status: if watch_reactions || watch_shield_punish { action_status } else { assessment.status },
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
    rule_observation: Option<RuleObservation>,
) -> [bool; 3] {
    let CaptureContext {
        object,
        policy: ObservationPolicySnapshot { simple_starts, .. },
        ..
    } = *capture;
    rule_observation
        .as_ref()
        .map_or([false; 3], |(context, targets, _)| {
            kirby_assist_core::policies::reaction_rules::simple_readiness(
                simple_starts,
                *context,
                targets,
                || {
                    game::transition_enabled(object, kirby_assist_core::fighters::native_states::transition_terms::CONT_CATCH) // CONT_CATCH
                    || ground_jump_ready(object)
                },
            )
        })
}

unsafe fn ground_jump_ready(object: *mut game::Object) -> bool {
    use kirby_assist_core::fighters::native_states::transition_terms::*;
    game::transition_enabled(object, CONT_JUMP_SQUAT_BUTTON)
        || game::transition_enabled(object, CONT_JUMP_SQUAT)
}

/// Query grab/OOS readiness only with a current vulnerable target or active attempt.
/// Returns shield-ready, can-grab, can-jump and can-up-special.
pub(super) unsafe fn collect_oos_readiness(
    capture: &CaptureContext,
    rule_observation: Option<RuleObservation>,
) -> (bool, bool, bool, bool) {
    let CaptureContext {
        object,
        policy:
            ObservationPolicySnapshot {
                oos_enabled,
                oos_target,
                self_shielded,
                ordinary_backup,
                want_up_special,
                ..
            },
        flags: AutomaticFlags {
            scope: automatic_scope,
            capture_link,
            ..
        },
        own: NativeObservationBasics { native: NativeFighterPose { stopped, shield_stun_frames, .. }, .. },
        tech_obs: TechObservation { derived: DerivedTechFacts { assessment, .. }, .. },
        ..
    } = *capture;
    let grab_status = kirby_assist_core::policies::out_of_shield::shield_action_status(
        assessment.status, shield_stun_frames,
    );
    let shield_recovered = self_shielded && grab_status != assessment.status;
    if oos_enabled && !capture_link
        && (automatic_scope.acquire || shield_recovered)
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::out_of_shield::ground_grab_state(grab_status)
    {
        let ready = kirby_assist_core::shared::reliability::Eligibility {
            current: true,
            stopped,
            recovery: if assessment.status == kirby_assist_core::fighters::native_states::GUARD_DAMAGE {
                shield_stun_frames.filter(|frames| *frames >= 0).map(|frames| frames as f32)
            } else { Some(0.) },
            transition: Some(true),
            resource: Some(true),
            ownership: true,
            ..Default::default()
        }.acquisition().is_ok();
        // A shield hit expires on the first actionable safe frame even if
        // its attacker left. Only transition queries need a current target.
        let has_target = oos_target.is_some() || rule_observation.as_ref().is_some_and(
            |(_, targets, follow)| {
                follow.is_some_and(|enemy| enemy.vulnerable_in.is_some())
                    || targets.iter().flatten().any(|t| t.vulnerable_in.is_some())
            },
        );
        if !ready || !has_target {
            return (ready, false, false, false);
        }
        (
            ready,
            kirby_assist_core::policies::out_of_shield::automatic_grab_ready_with_shield(
                grab_status, self_shielded, |term| game::transition_enabled(object, term),
            ),
            ordinary_backup && self_shielded && ground_jump_ready(object),
            self_shielded && want_up_special && game::transition_enabled(
                object, kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_HI,
            ),
        )
    } else {
        (false, false, false, false)
    }
}


/// Own-fighter and opponent facts for the ledge, trump and defensive-guard policies.
/// Copied candidate, timeline, and guard readiness data for ledge policies.
#[derive(Clone, Copy)]
pub(super) struct LedgeFacts {
    /// Optional copied context for ledge/trump/ground rules.
    pub(super) observation: Option<LedgeObservation>,
    /// Whether native guard input is available for a ledge response.
    pub(super) guard_ready: bool,
    /// Whether an incoming threat requires defensive guard.
    pub(super) guard_threat: bool,
    pub(super) guard_assessment: kirby_assist_core::policies::autopilot_guard::IncomingAssessment,
    pub(super) guard_context: Option<GameplayContext>,
}
/// Own context, the ledge opponent and the trump edge.
pub(super) type LedgeObservation = (
    GameplayContext,
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    Option<[f32; 2]>,
);

// Observation stage: build ordinary Rust values from read-only game calls.
// Startup/cancel/hit-status queries describe the real game; they do not
// make an input legal. The core uses these values to decide what to request.
// Full movement/ledge queries (including ground rays) are demand-driven.
// Stick-click/Y shortcuts use the existing motion sample, without ground rays.
/// Collects native ledge, opponent, and response facts for this pass.
/// # Safety
/// The pass must contain current validated native object references for its lifetime.
pub(super) unsafe fn collect_ledge(capture: &CaptureContext) -> LedgeFacts {
    let mut guard_threat = false;
    let mut guard_assessment = kirby_assist_core::policies::autopilot_guard::IncomingAssessment::Clear;
    let mut guard_ready = false;
    // Status-gated opponent acquisition comes first. Unrelated enemies stop at
    // their status checks; a ledge grab/getup gets full facts in this same pass.
    let ledge_opponent = if capture.needs.observe_ledge
        && capture.needs.literal_ledge_timeline
        && kirby_assist_core::policies::ledge_trap::needs_opponent_clock(capture.own.native.status, capture.own.native.motion_rate)
    {
        observations::tracked_ledge_clock(capture.reads)
    } else {
        (capture.needs.observe_ledge && !capture.needs.literal_ledge_timeline)
            .then(|| nearest_ledge_opponent(capture.reads, capture.object, capture.object_id, capture.config.assist))
            .flatten()
    };
    let response_observation = capture.needs.observe_ledge
        && !capture.needs.file_ledge_timeline
        && (ledge_opponent.is_some() || capture.needs.continue_ledge_response);
    let spatial_timeline = capture.needs.observe_ledge && capture.needs.ground_ledge_timeline;
    let ledge_observation = if capture.needs.observe_ledge || capture.needs.observe_trump || capture.needs.observe_guard || capture.needs.observe_spacing {
        let spatial = capture.spatial_context();
        let position = spatial.position;
        let velocity = spatial.velocity;
        let guard_armed = (capture.needs.observe_guard || capture.needs.observe_spacing)
            && !capture.needs.file_ledge_timeline
            && capture.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
            && !kirby_assist_core::fighters::native_states::fighter_sequence_interrupted(
                capture.fighter_kind,
                capture.tech_obs.derived.assessment.status,
            )
            && !capture.tech_obs.derived.clatter;
        if guard_armed {
            // CONT_GUARD_ON, verified in pinned skyline-smash lua_const.rs.
            // Existing guard/shieldstun can retain ZR even during hitstop.
            guard_ready = capture.needs.observe_guard && (matches!(
                capture.tech_obs.derived.assessment.status,
                kirby_assist_core::fighters::native_states::GUARD_ON
                    | kirby_assist_core::fighters::native_states::GUARD
                    | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
            ) || (!capture.own.native.stopped
                && game::transition_enabled(
                    capture.object,
                    kirby_assist_core::fighters::native_states::transition_terms::CONT_GUARD_ON,
                )));
            guard_ready &= !kirby_assist_core::shared::controller::action_owner::native_grab_active(capture.tech_obs.derived.assessment.status)
                && !capture.reads.capture_link(capture.object);
            guard_assessment = observations::incoming_fighter_assessment(
                capture.reads,
                capture.object,
                capture.object_id,
                position,
                velocity,
                capture.policy.analysis_settings.shield(),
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
            previous_status: capture.reads
                .previous_status(capture.object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
            safe_ground: if capture.tech_obs.derived.assessment.situation
                == kirby_assist_core::fighters::native_states::situation::GROUND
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
        let edge = if capture.needs.find_trump_edge
            && turbo_movement_allowed(context.status, context.situation, capture.own.native.stopped)
            && !capture.tech_obs.derived.clatter
        {
            let budget = game::queries::OptionalProbeLease::acquire();
            let edge = nearest_floor_edge(position, context.facing, |probe| {
                let origin = game::Vector2 {
                    x: probe[0],
                    y: probe[1] + 2.0,
                };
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
        observation: ledge_observation.filter(|_| capture.needs.observe_ledge || capture.needs.observe_trump),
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
    pub(super) trip_context: kirby_assist_core::fighters::kirby::TripContext,
    /// Native-compatible fair follow-up context.
    pub(super) fair_context: kirby_assist_core::fighters::kirby::FairContext,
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
    let (trip_targets, outward) = if capture.flags.trip_watch || capture.own.derived.damage_stop {
        combat_targets(capture.reads, capture.object, capture.object_id, capture.flags.trip_watch, capture.own.derived.damage_stop)
    } else {
        (Default::default(), 0.0)
    };
    let followup_observation = kirby_followups::Observation {
        object: capture.object_id,
        kind: capture.fighter_kind,
        status: capture.tech_obs.derived.assessment.status,
        situation: capture.tech_obs.derived.assessment.situation,
        motion: capture.own.native.motion_kind,
        frame: capture.own.native.motion_frame,
        rate: capture.own.native.motion_rate,
        stopped: capture.own.native.stopped,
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
        capture.tech_obs.derived.assessment.status,
        capture.own.native.motion_kind,
    );
    let fair_context =
        kirby_followups::fair_context(&followup_observation, fair_hit_window, || {
            game::attack_infliction_now(capture.object, game::COLLISION_KIND_MASK_HIT)
        });
    CombatFacts {
        trip_context,
        fair_context,
        fair_pending,
        fair_hit_window,
        outward,
    }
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
    // Capture the target before the first eligible tilt input reaches the mapper.
    let observe_posture_target = (capture.policy.posture_modes.0
        || capture.policy.posture_modes.1
            && capture.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND)
        && kirby_assist_core::policies::posture::Posture::needs_configured_target(
            capture.tech_obs.derived.assessment.status,
            capture.tech_obs.derived.assessment.situation,
            capture.own.native.stopped || capture.tech_obs.derived.clatter,
        );
    let posture_opponent = if observe_posture_target {
        observations::posture_opponent(capture.reads, capture.object, capture.object_id, capture.own.configured.sequence_input_delay)
    } else {
        None
    };
    let posture_target = posture_opponent
        .map(|offset| offset[0])
        .filter(|x| x.is_finite() && x.abs() > 0.5)
        .map(f32::signum);
    // A Down input on a passable platform may drop through. Leave those floors
    // free of automatic Down; walking remains capped on these floors.
    let posture_floor_safe = capture.policy.posture_modes.0
        && capture.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::posture::Posture::opponent_near_with(
            posture_opponent,
            capture.policy.analysis_settings.get(kirby_assist_core::fighters::fighter_tuning::CROUCH_RANGE),
            capture.policy.analysis_settings.get(kirby_assist_core::fighters::fighter_tuning::CROUCH_HEIGHT),
        )
        && !game::passable_ground(capture.object);
    PostureFacts {
        target: posture_target,
        floor_safe: posture_floor_safe,
    }
}

/// Collects incoming-grab and spot-dodge context for an observation pass.
/// # Safety
/// Native objects must be revalidated and remain live during this query.
pub(super) unsafe fn collect_spot_dodge(
    capture: &CaptureContext,
) -> Option<(
    [f32; 2],
    kirby_assist_core::policies::spot_dodge::Context,
    kirby_assist_core::policies::spot_dodge::GrabTargets,
)> {
    // Observe pending ground dodges through hitstop without acquiring another request.
    if capture.policy.grab_dodge_enabled
        && !capture.flags.capture_link
        && capture.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::spot_dodge::observation_status(
            capture.tech_obs.derived.assessment.status, capture.policy.dodge_follow.is_some(),
        )
    {
        // Detect a real grab before querying our dodge transition. Keep the
        // ordinary sample even with no target so pending requests can release.
        let targets = observations::grab_targets(capture.reads, capture.object, capture.object_id);
        let incoming = targets.iter().any(Option::is_some);
        let body = if incoming {
            capture.policy.analysis_settings.grab_dodge_body(capture.reads.scale(capture.object))?
        } else {
            // No geometry is used while waiting for an existing receipt.
            [0.; 2]
        };
        Some((
            body,
            kirby_assist_core::policies::spot_dodge::Context {
                object: capture.object_id,
                status: capture.tech_obs.derived.assessment.status,
                situation: capture.tech_obs.derived.assessment.situation,
                motion: capture.own.native.motion_kind,
                frame: capture.own.native.motion_frame,
                rate: capture.own.native.motion_rate,
                stopped: capture.own.native.stopped,
                can_spot_dodge: incoming
                    && !capture.tech_obs.derived.clatter
                    && !capture.own.native.stopped
                    && {
                        let escape = game::transition_enabled(
                            capture.object,
                            kirby_assist_core::fighters::native_states::transition_terms::CONT_ESCAPE,
                        );
                        kirby_assist_core::policies::spot_dodge::native_ready(capture.tech_obs.derived.assessment.status, escape)
                    },
                position: [capture.reads.pos_x(capture.object), capture.reads.pos_y(capture.object)],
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
    pub(super) di_context: Option<kirby_assist_core::shared::survival::auto_di::Context>,
    /// Cached blast-zone bounds used for trajectory analysis.
    pub(super) geometry: Option<damage::GeometryCache>,
    /// Copied position and blast bounds for SDI safety.
    pub(super) safety: Option<damage::SafetyContext>,
    /// Optional predicted launch trajectory.
    pub(super) trajectory: Option<kirby_assist_core::shared::survival::auto_di::Trajectory>,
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
        remaining: if capture.own.derived.damage_stop {
            game::hitstop_remaining(capture.object)
        } else {
            0
        },
        outward,
    };
    // Read reserved launch velocity only for the damage victim during hitstop.
    // Pinned FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X/Y.
    let di_context = (capture.config.auto_di.enabled
        && capture.own.derived.damage_stop
        && (kirby_assist_core::fighters::native_states::status::DAMAGE_FLY
            ..=kirby_assist_core::fighters::native_states::status::DAMAGE_FALL)
            .contains(&capture.own.native.status))
    .then(|| kirby_assist_core::shared::survival::auto_di::Context {
        object: capture.object_id,
        damage_stop: capture.own.derived.damage_stop,
        remaining: sdi_context.remaining,
        launch: capture.reads.damage_launch(capture.object),
        outward,
    });
    let sdi_enabled = capture.config.auto_sdi
        && capture.own.derived.damage_stop
        && sdi_context.damage_percent.is_finite()
        && (0.0..=60.0).contains(&sdi_context.damage_percent);
    let (damage_geometry, damage_safety, damage_trajectory) = if di_context.is_some() || sdi_enabled {
        let cached_geometry = capture.policy.damage_geometry;
        damage::observe(
            capture.reads,
            capture.object,
            capture.object_id,
            capture.own.derived.damage_stop,
            sdi_context.remaining,
            cached_geometry,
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
pub(super) unsafe fn collect_oos_context(
    capture: &CaptureContext,
    oos_readiness: (bool, bool, bool, bool),
    guard_threat: bool,
) -> Option<kirby_assist_core::policies::out_of_shield::Context> {
    let guarding = matches!(
        capture.tech_obs.derived.assessment.status,
        kirby_assist_core::fighters::native_states::GUARD_ON
            | kirby_assist_core::fighters::native_states::GUARD
            | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
    );
    ((capture.policy.oos_enabled && (capture.flags.scope.acquire || guarding)) || capture.policy.oos_target.is_some()).then(|| {
        let threatened = guard_threat;
        kirby_assist_core::policies::out_of_shield::Context {
            object: capture.object_id,
            kind: capture.fighter_kind,
            // Policy-only shield classification after verified zero stun;
            // the native status and recorded fighter snapshot stay untouched.
            status: if oos_readiness.0 {
                kirby_assist_core::policies::out_of_shield::shield_action_status(
                    capture.tech_obs.derived.assessment.status, capture.own.native.shield_stun_frames,
                )
            } else { capture.tech_obs.derived.assessment.status },
            motion: capture.own.native.motion_kind,
            frame: capture.own.native.motion_frame,
            rate: capture.own.native.motion_rate,
            stopped: capture.own.native.stopped,
            grounded: capture.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
            position: [capture.reads.pos_x(capture.object), capture.reads.pos_y(capture.object)],
            facing: capture.reads.facing(capture.object),
            shield_ready: oos_readiness.0,
            can_grab: oos_readiness.1,
            can_jump: oos_readiness.2,
            can_up_special: oos_readiness.3,
            threatened,
        }
    })
}


/// Reflector observation: the configured mode, the tracked projectile and its threat.
/// # Safety
/// The supplied pass must contain a live validated fighter accessor.
pub(super) unsafe fn collect_reflect(capture: &CaptureContext) -> Option<ReflectObservation> {
    let configured = capture.policy.reflect_config;
    let target = capture.policy.reflect_target;
    let allowed = capture.policy.reflect_allowed && !capture.policy.automatic_suspended && !capture.tech_obs.derived.clatter;
    reflect::observe(
        capture.reads,
        capture.object,
        capture.object_id,
        capture.fighter_kind,
        configured,
        target,
        allowed,
    )
}

pub(super) unsafe fn collect_counter_aim(capture: &CaptureContext) -> Option<f32> {
    if capture.own.native.stopped
        || capture.own.native.status != kirby_assist_core::fighters::native_states::status::SPECIAL_LW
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
    let speed = |actor| if delay == 0. || capture.reads.is_stop(actor) {
        0.
    } else {
        capture.reads.projected_speed_x(actor, delay.min(4.))
    };
    kirby_assist_core::policies::counter::aim_offset(
        capture.reads.pos_x(enemy) - capture.reads.pos_x(capture.object),
        speed(enemy) - speed(capture.object), delay,
    )
}

pub(super) unsafe fn collect_counter(capture: &CaptureContext) -> Option<CounterObservation> {
    let configured = capture.policy.counter_config;
    let allowed = capture.policy.counter_allowed && !capture.tech_obs.derived.clatter;
    counter::observe(
        capture.reads,
        capture.object,
        capture.object_id,
        capture.fighter_kind,
        configured,
        allowed,
    )
}
