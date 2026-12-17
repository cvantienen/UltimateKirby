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
pub(super) struct Collected {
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
    /// Optional opponent retained for a shield follow-up.
    pub(super) oos_follow: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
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
    kirby_assist_core::fighters::auto_counter::Config,
    kirby_assist_core::fighters::auto_counter::Context,
    Option<kirby_assist_core::fighters::auto_counter::Threat>,
);

/// Collects every native fact the policies need, in the order the native reads
/// must happen. No `STATE` lock is held across a native read.
pub(super) unsafe fn collect_observations(p: &Pass) -> Collected {
    let Pass {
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
    } = *p;
    // Read native data outside STATE's mutex to avoid re-entrant deadlocks.
    // One bounded roster pass, only while custom rules are enabled. Follow the
    // locked target through recovery without a second scan or stale position.
    let mut rule_observation = collect_rule_observation(p);
    let simple_readiness = collect_simple_readiness(p, rule_observation);
    let oos_readiness = collect_oos_readiness(p, rule_observation);
    let mut ledge = collect_ledge(p);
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
            p.policy.analysis_settings.shield(),
        );
    }
    let shield_threat = ledge.guard_threat || ledge.guard_assessment.requires_guard();
    if let Some((context, _, _)) = rule_observation.as_mut() {
        context.shield_threat = shield_threat;
    }
    if let Some((context, _, _, _)) = ledge.observation.as_mut() {
        context.shield_threat = shield_threat;
    }
    let combat = collect_combat(p);
    let posture = collect_posture(p);
    let manual_context = ManualContext {
        status: p.tech_obs.derived.assessment.status,
        situation: p.tech_obs.derived.assessment.situation,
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
            && p.tech_obs.derived.assessment.situation
                == kirby_assist_core::fighters::native_states::situation::GROUND
            && (automatic_scope.acquire
                || automatic_scope.follow
                    && p.tech_obs.derived.assessment.status == kirby_assist_core::fighters::native_states::ESCAPE
                    && game::cancel_enabled(object))
    } else {
        false
    };
    let spot_observation = collect_spot_dodge(p);
    let damage = collect_damage(p, combat.outward);
    let oos_follow = rule_observation.and_then(|(_, _, follow)| follow);
    let mut spacing_observation = game::queries::optional_feature(|| collect_spacing(p));
    if let Some((_, context, _)) = spacing_observation.as_mut() {
        if context.situation == kirby_assist_core::fighters::native_states::situation::GROUND {
            context.shield_threat = shield_threat;
        }
    }
    let oos_context = collect_oos_context(p, oos_readiness, shield_threat);
    let reflect_observation = game::queries::optional_feature(|| collect_reflect(p));
    let counter_observation = game::queries::optional_feature(|| collect_counter(p));
    Collected {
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
        oos_follow,
        reflect_observation,
        counter_observation,
        counter_attacker_poses: if p.policy.counter_held && counter_observation.is_some() {
            counter::attacker_poses(p.reads, p.object, p.object_id)
        } else {
            [None; 16]
        },
        spacing_observation,
        counter_aim_direction: game::queries::optional_feature(|| collect_counter_aim(p)),
    }
}

// Reaction work is only present on damage samples. Reading it for an
// ordinary aerial attack would invalidate unrelated assists in this lease.
unsafe fn airborne_reaction_remaining(p: &Pass) -> Option<f32> {
    use kirby_assist_core::fighters::native_states::{situation, status, work_ids};
    let pose = p.own.native;
    if pose.situation != situation::AIR || !(status::DAMAGE_AIR..=status::DAMAGE_FALL).contains(&pose.status) {
        return None;
    }
    if kirby_assist_core::shared::survival::tech_prediction::is_tumble_status(pose.status) {
        return p.tech_obs.native.reaction_remaining;
    }
    Some(game::work_float(p.object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME))
}


pub(super) unsafe fn collect_spacing(
    p: &Pass,
) -> Option<(
    kirby_assist_core::policies::auto_spacing::Config,
    GameplayContext,
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
)> {
    if !p.policy.spacing_held {
        return None;
    }
    let mut spacing_config = p.policy.analysis_settings.live_spacing(p.fighter_kind, p.reads.scale(p.object))?;
    let target = observations::spacing_opponent_ranked(p.reads, p.object, p.object_id,
        spacing_config.escape_frames + p.own.configured.sequence_input_delay,
        spacing_config.minimum_distance,
        spacing_config.engagement_height)
        .map(|(enemy, reach)| {
            spacing_config.threat_reach = Some(reach);
            enemy
        });
    let position = [p.reads.pos_x(p.object), p.reads.pos_y(p.object)];
    let recovery_remaining = airborne_reaction_remaining(p);
    let recovering = kirby_assist_core::fighters::native_states::airborne_damage_input(
        p.own.native.status, p.own.native.situation, recovery_remaining,
    );
    let available = !p.own.native.stopped
        && !p.tech_obs.derived.clatter
        && !p.reads.capture_link(p.object)
        && kirby_assist_core::policies::auto_spacing::input_available(
            p.fighter_kind, p.own.native.status, p.own.native.situation, recovery_remaining,
        );
    let ground_ready = available
        && p.own.native.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (matches!(
            p.own.native.status,
            kirby_assist_core::fighters::native_states::status::WAIT
                | kirby_assist_core::fighters::native_states::status::WALK
                | kirby_assist_core::fighters::native_states::status::TURN
                | kirby_assist_core::fighters::native_states::status::SQUAT
                ..=kirby_assist_core::fighters::native_states::status::SQUAT_RV
        ) || game::cancel_enabled(p.object))
        && !matches!(
            p.own.native.status,
            kirby_assist_core::fighters::native_states::status::JUMP_SQUAT
                | kirby_assist_core::fighters::native_states::status::GUARD_ON
                ..=kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE
        );
    let air_ready = available
        && p.own.native.situation == kirby_assist_core::fighters::native_states::situation::AIR
        && (recovering
            || kirby_assist_core::fighters::native_states::jump_or_fall(p.own.native.status)
            || game::cancel_enabled(p.object));
    let walking = available && target.is_some()
        && p.own.native.situation == kirby_assist_core::fighters::native_states::situation::GROUND;
    if let Some(enemy) = target.filter(|enemy| walking && spacing_config.corner_pressure
        && enemy.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (enemy.position[1] - position[1]).abs() <= 3.
        && (enemy.position[0] - position[0]).abs() <= 60.)
    {
        let side = (enemy.position[0] - position[0]).signum();
        let origin = game::Vector2 { x: enemy.position[0] + side * 8., y: enemy.position[1] + 2. };
        let down = game::Vector2 { x: 0., y: -6. };
        spacing_config.cornered = game::ray_check(p.object, &origin, &down, true) == 0;
    }
    let walk = walking.then(|| p.reads.walk_limits(p.object)).flatten();
    spacing_config.walk_min = walk.map_or(0., |(min, _)| min);
    let mut context = GameplayContext {
        held: true,
        ground_brake: walking.then(|| p.reads.ground_brake(p.object)).flatten(),
        walk_stick: walk.map(|(_, max)| max),
        position,
        facing: p.reads.facing(p.object),
        velocity: [p.reads.speed_x(p.object), p.reads.speed_y(p.object)],
        air_physics: (available && p.own.native.situation
            == kirby_assist_core::fighters::native_states::situation::AIR)
            .then(|| p.reads.air_physics(p.object, false)).flatten(),
        can_control: available
            && (p.own.native.situation == kirby_assist_core::fighters::native_states::situation::GROUND
                && matches!(p.own.native.status, kirby_assist_core::fighters::native_states::status::WAIT
                ..=kirby_assist_core::fighters::native_states::status::TURN_RUN_BRAKE
                | kirby_assist_core::fighters::native_states::status::SQUAT
                    ..=kirby_assist_core::fighters::native_states::status::SQUAT_RV)
                || recovering
                || kirby_assist_core::fighters::native_states::jump_or_fall(p.own.native.status)
                || p.own.native.situation == kirby_assist_core::fighters::native_states::situation::AIR
                    && p.own.native.status == kirby_assist_core::fighters::native_states::status::ATTACK_AIR),
        safe_ground: if available
            && p.own.native.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        {
            p.reads
                .ground_support(p.object, position, p.reads.speed_x(p.object))
        } else {
            [false; 2]
        },
        can_forward_tilt: Some(ground_ready
            && game::transition_enabled(
                p.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_S3,
            )),
        can_up_tilt: Some(ground_ready
            && game::transition_enabled(
                p.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_HI3,
            )),
        can_down_tilt: ground_ready
            && game::transition_enabled(
                p.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_LW3,
            ),
        can_air_attack: air_ready
            && game::transition_enabled(
                p.object,
                kirby_assist_core::fighters::native_states::transition_terms::CONT_ATTACK_AIR,
            ),
        ..p.own.gameplay_context()
    };
    if context.situation == kirby_assist_core::fighters::native_states::situation::AIR
        && (context.can_control || context.can_air_attack)
    {
        let incoming = observations::incoming_fighter_assessment(
            p.reads,
            p.object,
            p.object_id,
            context.position,
            context.velocity,
            p.policy.analysis_settings.shield(),
        );
        context.shield_threat = matches!(incoming,
            kirby_assist_core::policies::autopilot_guard::IncomingAssessment::ObservedGeometry {
                time: Some(time), hit: true, ..
            } if time <= context.input_delay + 1.);
    }
    if let Some(away) = target.and_then(|enemy|
        kirby_assist_core::policies::auto_spacing::dash_retreat(spacing_config, context, enemy))
    {
        spacing_config.dash_safe = observations::supported_path(p.object, position, away, 16.);
    }
    Some((spacing_config, context, target))
}

/// The one bounded rule-target pass: own context, nearby targets and the followed actor.
pub(super) unsafe fn collect_rule_observation(p: &Pass) -> Option<RuleObservation> {
    let Pass {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                rules_on,
                rule_target,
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
    } = *p;
    let airborne_reaction = rules_on
        && (!p.policy.automatic_suspended || automatic_sequence_committed)
        && !stopped && !clatter
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::AIR
        && !reads.capture_link(object)
        && (kirby_assist_core::fighters::native_states::jump_or_fall(assessment.status)
            || kirby_assist_core::fighters::native_states::airborne_damage_input(assessment.status, assessment.situation,
                airborne_reaction_remaining(p)));
    let action_status = kirby_assist_core::policies::out_of_shield::shield_action_status(
        assessment.status, own.native.shield_stun_frames,
    );
    let shield_recovered = self_shielded && !stopped && !clatter && !own_capture_link
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && action_status != assessment.status;
    let watch_reactions = rules_on && (!p.policy.automatic_suspended || automatic_sequence_committed)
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
                        follow: rule_target.or(oos_target).or(dodge_follow),
                        watch_shield_punish,
                        watch_events: watch_reactions,
                        sequence_follow: automatic_sequence_committed,
                    },
                )
            } else {
                ([None; 8], None)
            };
        let position = [reads.pos_x(object), reads.pos_y(object)];
        let velocity = [reads.speed_x(object), reads.speed_y(object)];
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
                position,
                velocity,
                facing: reads.facing(object),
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
                ..own.gameplay_context()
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
    p: &Pass,
    rule_observation: Option<RuleObservation>,
) -> [bool; 3] {
    let Pass {
        object,
        policy: ObservationPolicySnapshot { simple_starts, .. },
        ..
    } = *p;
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
    p: &Pass,
    rule_observation: Option<RuleObservation>,
) -> (bool, bool, bool, bool) {
    let Pass {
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
    } = *p;
    let grab_status = kirby_assist_core::policies::out_of_shield::shield_action_status(
        assessment.status, shield_stun_frames,
    );
    let shield_recovered = self_shielded && grab_status != assessment.status;
    if oos_enabled && !capture_link
        && (automatic_scope.acquire || shield_recovered)
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::out_of_shield::ground_grab_state(grab_status)
        && (oos_target.is_some()
            || rule_observation.as_ref().is_some_and(|(_, targets, follow)| {
                follow.is_some_and(|enemy| enemy.vulnerable_in.is_some())
                    || targets
                        .iter()
                        .flatten()
                        .any(|t| t.vulnerable_in.is_some())
            }))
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
        (
            ready,
            ready
                && kirby_assist_core::policies::out_of_shield::automatic_grab_ready_with_shield(
                    grab_status,
                    self_shielded,
                    |term| game::transition_enabled(object, term),
                ),
            ready
                && ordinary_backup
                && self_shielded
                && ground_jump_ready(object),
            ready && self_shielded && want_up_special && game::transition_enabled(
                object, kirby_assist_core::fighters::native_states::transition_terms::CONT_SPECIAL_HI,
            ),
        )
    } else {
        (false, false, false, false)
    }
}
