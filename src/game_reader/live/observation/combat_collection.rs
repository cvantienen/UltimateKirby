//! Native combat follow-up, posture, and incoming-grab facts.
use super::*;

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
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        config,
        policy:
            ObservationPolicySnapshot {
                automatic_suspended,
                ..
            },
        flags:
            AutomaticFlags {
                trip_kirby,
                trip_watch,
                ..
            },
        own:
            NativeObservationBasics { native: NativeFighterPose { stopped, motion_frame: ledge_motion_frame, motion_kind: own_motion_kind, motion_rate: timing_rate, .. }, derived: DerivedFighterState { damage_stop }, .. },
        tech_obs: TechObservation { derived: DerivedTechFacts { assessment, .. }, .. },
        ..
    } = *p;
    let (trip_targets, outward) = if trip_watch || damage_stop {
        combat_targets(reads, object, object_id, trip_watch, damage_stop)
    } else {
        ([None; 8], 0.0)
    };
    let followup_observation = kirby_followups::Observation {
        object: object_id,
        kind: fighter_kind,
        status: assessment.status,
        situation: assessment.situation,
        motion: own_motion_kind,
        frame: ledge_motion_frame,
        rate: timing_rate,
        stopped,
        facing: reads.facing(object),
    };
    let trip_context =
        kirby_followups::trip_context(&followup_observation, trip_kirby, trip_targets);
    let fair_pending = !automatic_suspended
        && STATE
            .try_lock()
            .ok()
            .is_some_and(|s| kirby_followups::fair_active(&s.combat.fair_followup));
    // Only the still-supported Kirby automatic fair-one follow-up needs hit
    // evidence. Retired manually bound finishers do not widen this window.
    let fair_hit_window = kirby_followups::fair_hit_window(
        automatic_suspended,
        kirby_followups::is_kirby(fighter_kind),
        config.kirby_fair1_smash,
        assessment.status,
        own_motion_kind,
    );
    let fair_context =
        kirby_followups::fair_context(&followup_observation, fair_hit_window, || {
            game::attack_infliction_now(object, game::COLLISION_KIND_MASK_HIT)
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
    let Pass {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                posture_modes,
                analysis_settings,
                ..
            },
        own: NativeObservationBasics { native: NativeFighterPose { stopped, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *p;
    // Refresh the target for every grounded tilt-turn-eligible observation.
    // Waiting for the previous mapper poll to report `posture_down` created a
    // race for a fresh A + left-stick-down input: the attack could arrive
    // before the target was captured, while C-stick tilt input often had a
    // directional bit available early enough. This remains limited to the
    // existing grounded target gate and never emits an attack or facing write.
    let observe_posture_target = (posture_modes.0
        || posture_modes.1
            && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND)
        && kirby_assist_core::policies::posture::Posture::needs_configured_target(
            assessment.status,
            assessment.situation,
            stopped || clatter,
        );
    let posture_opponent = if observe_posture_target {
        observations::posture_opponent(reads, object, object_id)
    } else {
        None
    };
    let posture_target = posture_opponent
        .map(|offset| offset[0])
        .filter(|x| x.abs() > 0.5)
        .map(f32::signum);
    // A Down input on a passable platform may drop through. Leave those floors
    // free of automatic Down; walking remains capped on these floors.
    let posture_floor_safe = posture_modes.0
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && kirby_assist_core::policies::posture::Posture::opponent_near_with(
            posture_opponent,
            analysis_settings.value(kirby_assist_core::fighters::fighter_tuning::CROUCH_RANGE, 45.),
            analysis_settings.value(kirby_assist_core::fighters::fighter_tuning::CROUCH_HEIGHT, 20.),
        )
        && !game::passable_ground(object);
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
    kirby_assist_core::policies::spot_dodge::Context,
    [Option<kirby_assist_core::policies::spot_dodge::Target>; 8],
)> {
    let Pass {
        reads,
        object,
        object_id,
        policy:
            ObservationPolicySnapshot {
                grab_dodge_enabled,
                spacing_held,
                counter_held,
                dodge_follow,
                ..
            },
        flags:
            AutomaticFlags {
                capture_link: own_capture_link,
                scope: automatic_scope,
                ..
            },
        own:
            NativeObservationBasics { native: NativeFighterPose { stopped, motion_frame: ledge_motion_frame, motion_kind: own_motion_kind, motion_rate: timing_rate, .. }, .. },
        tech_obs:
            TechObservation { derived: DerivedTechFacts { clatter, assessment, .. }, .. },
        ..
    } = *p;
    let automatic_scope = if (spacing_held || counter_held) && grab_dodge_enabled {
        kirby_assist_core::policies::reaction_rules::AutomaticObservationScope::new(
            false,
            assessment.status,
            assessment.situation,
            stopped,
            own_capture_link,
            dodge_follow.is_some(),
            false,
        )
    } else {
        automatic_scope
    };
    if grab_dodge_enabled
        && !own_capture_link
        && assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND
        && (automatic_scope.acquire
            || automatic_scope.follow && assessment.status == kirby_assist_core::policies::spot_dodge::ESCAPE)
        && (automatic_scope.acquire
            && kirby_assist_core::policies::spot_dodge::ground_status(assessment.status)
            || assessment.status == kirby_assist_core::policies::spot_dodge::ESCAPE && dodge_follow.is_some())
    {
        // Detect a real grab before querying our dodge transition. Keep the
        // ordinary sample even with no target so pending requests can release.
        let targets = observations::grab_targets(reads, object, object_id);
        Some((
            kirby_assist_core::policies::spot_dodge::Context {
                object: object_id,
                status: assessment.status,
                situation: assessment.situation,
                motion: own_motion_kind,
                frame: ledge_motion_frame,
                rate: timing_rate,
                stopped,
                can_spot_dodge: targets.iter().any(Option::is_some)
                    && !clatter
                    && !stopped
                    && (matches!(assessment.status,
                        kirby_assist_core::fighters::native_states::GUARD_ON
                            | kirby_assist_core::fighters::native_states::GUARD)
                        || game::transition_enabled(
                        object,
                        kirby_assist_core::fighters::native_states::transition_terms::CONT_ESCAPE,
                    ) || kirby_assist_core::policies::spot_dodge::ground_status(assessment.status)
                        && game::transition_enabled(
                            object,
                            kirby_assist_core::fighters::native_states::transition_terms::CONT_GUARD_ON,
                        )),
                position: [reads.pos_x(object), reads.pos_y(object)],
                velocity: [reads.speed_x(object), reads.speed_y(object)],
            },
            targets,
        ))
    } else {
        None
    }
}
