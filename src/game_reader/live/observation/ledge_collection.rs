//! Demand-driven native ledge, trump, and defensive-guard facts.
use super::*;

/// Own-fighter and opponent facts for the ledge, trump and defensive-guard policies.
/// Copied candidate, timeline, and guard readiness data for ledge policies.
#[derive(Clone, Copy)]
pub(super) struct LedgeFacts {
    /// Best observed ledge opponent, when available.
    pub(super) opponent: Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    /// Optional copied context for ledge/trump/ground rules.
    pub(super) observation: Option<LedgeObservation>,
    /// Whether native guard input is available for a ledge response.
    pub(super) guard_ready: bool,
    /// Whether an incoming threat requires defensive guard.
    pub(super) guard_threat: bool,
    pub(super) guard_assessment: kirby_assist_core::policies::autopilot_guard::IncomingAssessment,
    pub(super) guard_context: Option<GameplayContext>,
}
/// Own context, the ledge opponent, the trump edge and the locked ground spot.
/// Tuple of ledge gameplay context, followed actor, edge, and ground spot.
pub(super) type LedgeObservation = (
    GameplayContext,
    Option<kirby_assist_core::shared::observations::gameplay::Opponent>,
    Option<[f32; 2]>,
    Option<kirby_assist_core::policies::ledge_position::LedgeSpot>,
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
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        config,
        needs:
            ObservationNeeds {
                find_trump_edge,
                find_trap_edge,
                observe_ledge,
                continue_ledge_response,
                literal_ledge_timeline,
                file_ledge_timeline,
                ground_ledge_timeline,
                observe_trump,
                observe_guard,
                observe_spacing,
                ..
            },
        policy:
            ObservationPolicySnapshot {
                manual_input_epoch,
                analysis_settings,
                ..
            },
        own:
            own @ NativeObservationBasics { native: NativeFighterPose { status: native_status, stopped, motion_rate: timing_rate, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *p;
    let mut guard_threat = false;
    let mut guard_assessment = kirby_assist_core::policies::autopilot_guard::IncomingAssessment::Clear;
    let mut guard_ready = false;
    // Status-gated opponent acquisition comes first. Unrelated enemies stop at
    // their status checks; a ledge grab/getup gets full facts in this same pass.
    let ledge_opponent = if observe_ledge
        && literal_ledge_timeline
        && kirby_assist_core::policies::ledge_trap::needs_opponent_clock(native_status, timing_rate)
    {
        observations::tracked_ledge_clock(reads)
    } else {
        (observe_ledge && !literal_ledge_timeline)
            .then(|| nearest_ledge_opponent(reads, object, object_id, config.assist))
            .flatten()
    };
    let response_observation = observe_ledge
        && !file_ledge_timeline
        && (ledge_opponent.is_some() || continue_ledge_response);
    let spatial_timeline = observe_ledge && ground_ledge_timeline;
    let position_observation = observe_ledge
        && !file_ledge_timeline
        && config.assist.auto_position
        && !config.assist.manual_spacing
        && !config.assist.distance_agnostic;
    let ledge_observation = if observe_ledge || observe_trump || observe_guard || observe_spacing {
        let position = [reads.pos_x(object), reads.pos_y(object)];
        let velocity = [reads.speed_x(object), reads.speed_y(object)];
        let guard_armed = (observe_guard || observe_spacing)
            && !file_ledge_timeline
            && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
            && !kirby_assist_core::fighters::native_states::fighter_sequence_interrupted(
                fighter_kind,
                assessment.status,
            )
            && !clatter;
        if guard_armed {
            // CONT_GUARD_ON, verified in pinned skyline-smash lua_const.rs.
            // Existing guard/shieldstun can retain ZR even during hitstop.
            guard_ready = observe_guard && (matches!(
                assessment.status,
                kirby_assist_core::fighters::native_states::GUARD_ON
                    | kirby_assist_core::fighters::native_states::GUARD
                    | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
            ) || (!stopped
                && game::transition_enabled(
                    object,
                    kirby_assist_core::fighters::native_states::transition_terms::CONT_GUARD_ON,
                )));
            guard_ready &= !kirby_assist_core::shared::controller::action_owner::native_grab_active(assessment.status)
                && !reads.capture_link(object);
            guard_assessment = observations::incoming_fighter_assessment(
                reads,
                object,
                object_id,
                position,
                velocity,
                analysis_settings.shield(),
            );
            guard_threat = guard_assessment.requires_guard();
        }
        // File actions are literal inputs; do not query move startup/readiness.
        let context = GameplayContext {
            manual_input_epoch,
            position,
            velocity,
            ground_brake: if response_observation || spatial_timeline || position_observation {
                reads.ground_brake(object)
            } else {
                None
            },
            facing: reads.facing(object),
            previous_status: reads
                .previous_status(object, game::LATEST_PREVIOUS_STATUS_HISTORY_INDEX),
            safe_ground: if assessment.situation
                == kirby_assist_core::fighters::native_states::situation::GROUND
                && (response_observation
                    || spatial_timeline
                    || observe_trump
                    || position_observation)
            {
                reads.ground_support(object, position, velocity[0])
            } else {
                [false, false]
            },
            ..own.gameplay_context()
        };
        // The trump uses the current fighter's floor geometry, independently of the
        // opponent roster or Y acquisition range. Query native rays outside STATE.
        let edge = if find_trump_edge
            && turbo_movement_allowed(context.status, context.situation, stopped)
            && !clatter
        {
            let budget = game::queries::OptionalProbeLease::acquire();
            let edge = nearest_floor_edge(position, context.facing, |probe| {
                let origin = game::Vector2 {
                    x: probe[0],
                    y: probe[1] + 2.0,
                };
                let delta = game::Vector2 { x: 0.0, y: -6.0 };
                game::ray_check(object, &origin, &delta, true) != 0
            });
            edge.filter(|_| budget.complete())
        } else {
            None
        };
        let spot = if find_trap_edge
            && turbo_movement_allowed(context.status, context.situation, stopped)
            && !clatter
        {
            let budget = game::queries::OptionalProbeLease::acquire();
            let spot = nearest_ground_ledge(
                position,
                context.facing,
                |probe| {
                    let origin = game::Vector2 {
                        x: probe[0],
                        y: probe[1] + 2.0,
                    };
                    let delta = game::Vector2 { x: 0.0, y: -6.0 };
                    game::ray_check(object, &origin, &delta, true) != 0
                },
                config.assist.stand_distance,
            );
            spot.filter(|_| budget.complete())
        } else {
            None
        };
        Some((context, ledge_opponent, edge, spot))
    } else {
        None
    };
    LedgeFacts {
        opponent: ledge_opponent,
        observation: ledge_observation.filter(|_| observe_ledge || observe_trump),
        guard_ready,
        guard_threat,
        guard_assessment,
        guard_context: ledge_observation.map(|(context, _, _, _)| context),
    }
}
