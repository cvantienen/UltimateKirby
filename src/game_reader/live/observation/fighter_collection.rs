//! Demand-driven fighter combat, ledge, damage, and defense facts.
use super::*;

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
pub(super) unsafe fn collect_ledge(p: &Pass) -> LedgeFacts {
    let mut guard_threat = false;
    let mut guard_assessment = kirby_assist_core::policies::autopilot_guard::IncomingAssessment::Clear;
    let mut guard_ready = false;
    // Status-gated opponent acquisition comes first. Unrelated enemies stop at
    // their status checks; a ledge grab/getup gets full facts in this same pass.
    let ledge_opponent = if p.needs.observe_ledge
        && p.needs.literal_ledge_timeline
        && kirby_assist_core::policies::ledge_trap::needs_opponent_clock(p.own.native.status, p.own.native.motion_rate)
    {
        observations::tracked_ledge_clock(p.reads)
    } else {
        (p.needs.observe_ledge && !p.needs.literal_ledge_timeline)
            .then(|| nearest_ledge_opponent(p.reads, p.object, p.object_id, p.config.assist))
            .flatten()
    };
    let response_observation = p.needs.observe_ledge
        && !p.needs.file_ledge_timeline
        && (ledge_opponent.is_some() || p.needs.continue_ledge_response);
    let spatial_timeline = p.needs.observe_ledge && p.needs.ground_ledge_timeline;
    let ledge_observation = if p.needs.observe_ledge || p.needs.observe_trump || p.needs.observe_guard || p.needs.observe_spacing {
        let spatial = p.spatial_context();
        let position = spatial.position;
        let velocity = spatial.velocity;
        let guard_armed = (p.needs.observe_guard || p.needs.observe_spacing)
            && !p.needs.file_ledge_timeline
            && p.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
            && !kirby_assist_core::fighters::native_states::fighter_sequence_interrupted(
                p.fighter_kind,
                p.tech_obs.derived.assessment.status,
            )
            && !p.tech_obs.derived.clatter;
        if guard_armed {
            // CONT_GUARD_ON, verified in pinned skyline-smash lua_const.rs.
            // Existing guard/shieldstun can retain ZR even during hitstop.
            guard_ready = p.needs.observe_guard && (matches!(
                p.tech_obs.derived.assessment.status,
                kirby_assist_core::fighters::native_states::GUARD_ON
                    | kirby_assist_core::fighters::native_states::GUARD
                    | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
            ) || (!p.own.native.stopped
                && game::transition_enabled(
                    p.object,
                    kirby_assist_core::fighters::native_states::transition_terms::CONT_GUARD_ON,
                )));
            guard_ready &= !kirby_assist_core::shared::controller::action_owner::native_grab_active(p.tech_obs.derived.assessment.status)
                && !p.reads.capture_link(p.object);
            guard_assessment = observations::incoming_fighter_assessment(
                p.reads,
                p.object,
                p.object_id,
                position,
                velocity,
                p.policy.analysis_settings.shield(),
            );
            guard_threat = guard_assessment.imminent(p.own.configured.sequence_input_delay);
        }
        // File actions are literal inputs; do not query move startup/readiness.
        let context = GameplayContext {
            manual_input_epoch: p.policy.manual_input_epoch,
            ground_brake: if response_observation || spatial_timeline {
                p.reads.ground_brake(p.object)
            } else {
                None
            },
            previous_status: p.reads
                .previous_status(p.object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
            safe_ground: if p.tech_obs.derived.assessment.situation
                == kirby_assist_core::fighters::native_states::situation::GROUND
                && (response_observation || spatial_timeline)
            {
                p.reads.ground_support(p.object, position, velocity[0])
            } else {
                [false, false]
            },
            ..spatial
        };
        // The trump uses the current fighter's floor geometry, independently of the
        // opponent roster or Y acquisition range. Query native rays outside STATE.
        let edge = if p.needs.find_trump_edge
            && turbo_movement_allowed(context.status, context.situation, p.own.native.stopped)
            && !p.tech_obs.derived.clatter
        {
            let budget = game::queries::OptionalProbeLease::acquire();
            let edge = nearest_floor_edge(position, context.facing, |probe| {
                let origin = game::Vector2 {
                    x: probe[0],
                    y: probe[1] + 2.0,
                };
                let delta = game::Vector2 { x: 0.0, y: -6.0 };
                game::ray_check(p.object, &origin, &delta, true) != 0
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
        observation: ledge_observation.filter(|_| p.needs.observe_ledge || p.needs.observe_trump),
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
pub(super) unsafe fn collect_combat(p: &Pass) -> CombatFacts {
    let (trip_targets, outward) = if p.flags.trip_watch || p.own.derived.damage_stop {
        combat_targets(p.reads, p.object, p.object_id, p.flags.trip_watch, p.own.derived.damage_stop)
    } else {
        (Default::default(), 0.0)
    };
    let followup_observation = kirby_followups::Observation {
        object: p.object_id,
        kind: p.fighter_kind,
        status: p.tech_obs.derived.assessment.status,
        situation: p.tech_obs.derived.assessment.situation,
        motion: p.own.native.motion_kind,
        frame: p.own.native.motion_frame,
        rate: p.own.native.motion_rate,
        stopped: p.own.native.stopped,
        facing: p.reads.facing(p.object),
    };
    let trip_context =
        kirby_followups::trip_context(&followup_observation, p.flags.trip_kirby, trip_targets);
    let fair_pending = p.policy.fair_pending;
    // Only the still-supported Kirby automatic fair-one follow-up needs hit
    // evidence. Retired manually bound finishers do not widen this window.
    let fair_hit_window = kirby_followups::fair_hit_window(
        p.policy.automatic_suspended,
        kirby_followups::is_kirby(p.fighter_kind),
        p.config.kirby_fair1_smash,
        p.tech_obs.derived.assessment.status,
        p.own.native.motion_kind,
    );
    let fair_context =
        kirby_followups::fair_context(&followup_observation, fair_hit_window, || {
            game::attack_infliction_now(p.object, game::COLLISION_KIND_MASK_HIT)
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
pub(super) unsafe fn collect_posture(p: &Pass) -> PostureFacts {
    // Capture the target before the first eligible tilt input reaches the mapper.
    let observe_posture_target = (p.policy.posture_modes.0
        || p.policy.posture_modes.1
            && p.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND)
        && kirby_assist_core::policies::posture::Posture::needs_configured_target(
            p.tech_obs.derived.assessment.status,
            p.tech_obs.derived.assessment.situation,
            p.own.native.stopped || p.tech_obs.derived.clatter,
        );
    let posture_opponent = if observe_posture_target {
        observations::posture_opponent(p.reads, p.object, p.object_id, p.own.configured.sequence_input_delay)
    } else {
        None
    };
    let posture_target = posture_opponent
        .map(|offset| offset[0])
        .filter(|x| x.is_finite() && x.abs() > 0.5)
        .map(f32::signum);
    // A Down input on a passable platform may drop through. Leave those floors
    // free of automatic Down; walking remains capped on these floors.
    let posture_floor_safe = p.policy.posture_modes.0
        && p.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::posture::Posture::opponent_near_with(
            posture_opponent,
            p.policy.analysis_settings.get(kirby_assist_core::fighters::fighter_tuning::CROUCH_RANGE),
            p.policy.analysis_settings.get(kirby_assist_core::fighters::fighter_tuning::CROUCH_HEIGHT),
        )
        && !game::passable_ground(p.object);
    PostureFacts {
        target: posture_target,
        floor_safe: posture_floor_safe,
    }
}

/// Collects incoming-grab and spot-dodge context for an observation pass.
/// # Safety
/// Native objects must be revalidated and remain live during this query.
pub(super) unsafe fn collect_spot_dodge(
    p: &Pass,
) -> Option<(
    [f32; 2],
    kirby_assist_core::policies::spot_dodge::Context,
    kirby_assist_core::policies::spot_dodge::GrabTargets,
)> {
    // Observe pending ground dodges through hitstop without acquiring another request.
    if p.policy.grab_dodge_enabled
        && !p.flags.capture_link
        && p.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::spot_dodge::observation_status(
            p.tech_obs.derived.assessment.status, p.policy.dodge_follow.is_some(),
        )
    {
        // Detect a real grab before querying our dodge transition. Keep the
        // ordinary sample even with no target so pending requests can release.
        let targets = observations::grab_targets(p.reads, p.object, p.object_id);
        let incoming = targets.iter().any(Option::is_some);
        let body = if incoming {
            p.policy.analysis_settings.grab_dodge_body(p.reads.scale(p.object))?
        } else {
            // No geometry is used while waiting for an existing receipt.
            [0.; 2]
        };
        Some((
            body,
            kirby_assist_core::policies::spot_dodge::Context {
                object: p.object_id,
                status: p.tech_obs.derived.assessment.status,
                situation: p.tech_obs.derived.assessment.situation,
                motion: p.own.native.motion_kind,
                frame: p.own.native.motion_frame,
                rate: p.own.native.motion_rate,
                stopped: p.own.native.stopped,
                can_spot_dodge: incoming
                    && !p.tech_obs.derived.clatter
                    && !p.own.native.stopped
                    && {
                        let escape = game::transition_enabled(
                            p.object,
                            kirby_assist_core::fighters::native_states::transition_terms::CONT_ESCAPE,
                        );
                        kirby_assist_core::policies::spot_dodge::native_ready(p.tech_obs.derived.assessment.status, escape)
                    },
                position: [p.reads.pos_x(p.object), p.reads.pos_y(p.object)],
                velocity: [p.reads.speed_x(p.object), p.reads.speed_y(p.object)],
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
/// `p` must refer to the current validated fighter observation.
pub(super) unsafe fn collect_damage(p: &Pass, outward: f32) -> DamageFacts {
    let sdi_context = SdiContext {
        object: p.object_id,
        damage_stop: p.own.derived.damage_stop,
        damage_percent: if p.own.derived.damage_stop {
            game::damage_percent(p.object, 0)
        } else {
            0.0
        },
        input_delay: p.own.configured.sequence_input_delay,
        remaining: if p.own.derived.damage_stop {
            game::hitstop_remaining(p.object)
        } else {
            0
        },
        outward,
    };
    // Read reserved launch velocity only for the damage victim during hitstop.
    // Pinned FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X/Y.
    let di_context = (p.config.auto_di.enabled
        && p.own.derived.damage_stop
        && (kirby_assist_core::fighters::native_states::status::DAMAGE_FLY
            ..=kirby_assist_core::fighters::native_states::status::DAMAGE_FALL)
            .contains(&p.own.native.status))
    .then(|| kirby_assist_core::shared::survival::auto_di::Context {
        object: p.object_id,
        damage_stop: p.own.derived.damage_stop,
        remaining: sdi_context.remaining,
        launch: p.reads.damage_launch(p.object),
        outward,
    });
    let sdi_enabled = p.config.auto_sdi
        && p.own.derived.damage_stop
        && sdi_context.damage_percent.is_finite()
        && (0.0..=60.0).contains(&sdi_context.damage_percent);
    let (damage_geometry, damage_safety, damage_trajectory) = if di_context.is_some() || sdi_enabled {
        let cached_geometry = p.policy.damage_geometry;
        damage::observe(
            p.reads,
            p.object,
            p.object_id,
            p.own.derived.damage_stop,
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
    p: &Pass,
    oos_readiness: (bool, bool, bool, bool),
    guard_threat: bool,
) -> Option<kirby_assist_core::policies::out_of_shield::Context> {
    let guarding = matches!(
        p.tech_obs.derived.assessment.status,
        kirby_assist_core::fighters::native_states::GUARD_ON
            | kirby_assist_core::fighters::native_states::GUARD
            | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
    );
    ((p.policy.oos_enabled && (p.flags.scope.acquire || guarding)) || p.policy.oos_target.is_some()).then(|| {
        let threatened = guard_threat;
        kirby_assist_core::policies::out_of_shield::Context {
            object: p.object_id,
            kind: p.fighter_kind,
            // Policy-only shield classification after verified zero stun;
            // the native status and recorded fighter snapshot stay untouched.
            status: if oos_readiness.0 {
                kirby_assist_core::policies::out_of_shield::shield_action_status(
                    p.tech_obs.derived.assessment.status, p.own.native.shield_stun_frames,
                )
            } else { p.tech_obs.derived.assessment.status },
            motion: p.own.native.motion_kind,
            frame: p.own.native.motion_frame,
            rate: p.own.native.motion_rate,
            stopped: p.own.native.stopped,
            grounded: p.tech_obs.derived.assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
            position: [p.reads.pos_x(p.object), p.reads.pos_y(p.object)],
            facing: p.reads.facing(p.object),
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
pub(super) unsafe fn collect_reflect(p: &Pass) -> Option<ReflectObservation> {
    let configured = p.policy.reflect_config;
    let target = p.policy.reflect_target;
    let allowed = p.policy.reflect_allowed && !p.policy.automatic_suspended && !p.tech_obs.derived.clatter;
    reflect::observe(
        p.reads,
        p.object,
        p.object_id,
        p.fighter_kind,
        configured,
        target,
        allowed,
    )
}

pub(super) unsafe fn collect_counter_aim(p: &Pass) -> Option<f32> {
    if p.own.native.stopped
        || p.own.native.status != kirby_assist_core::fighters::native_states::status::SPECIAL_LW
        || p.fighter_kind != kirby_assist_core::fighters::fighter_kinds::LUCINA
    {
        return None;
    }
    let mut id = p.policy.counter_aim_target?;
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
    if id == p.object_id
        || !p.reads.roster()?.contains(&Some(id))
        || !p.reads.hostile_to(enemy, p.reads.team(p.object))
    {
        return None;
    }
    let delay = p.own.configured.sequence_input_delay;
    let speed = |actor| if delay == 0. || p.reads.is_stop(actor) {
        0.
    } else {
        p.reads.projected_speed_x(actor, delay.min(4.))
    };
    kirby_assist_core::policies::counter::aim_offset(
        p.reads.pos_x(enemy) - p.reads.pos_x(p.object),
        speed(enemy) - speed(p.object), delay,
    )
}

pub(super) unsafe fn collect_counter(p: &Pass) -> Option<CounterObservation> {
    let configured = p.policy.counter_config;
    let allowed = p.policy.counter_allowed && !p.tech_obs.derived.clatter;
    counter::observe(
        p.reads,
        p.object,
        p.object_id,
        p.fighter_kind,
        configured,
        allowed,
    )
}
