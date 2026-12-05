//! Native damage survival geometry and out-of-shield context.
use super::*;

/// Hitstop SDI/DI contexts and the blast-zone geometry observed for them.
/// Copied launch and environment inputs for damage survival policies.
#[derive(Clone, Copy)]
pub(super) struct DamageFacts {
    /// SDI context derived from the current damage-stop observation.
    pub(super) sdi_context: SdiContext,
    /// Optional DI context for the current launch.
    pub(super) di_context: Option<kirby_assist_core::shared::survival::auto_di::Context>,
    /// Cached blast-zone bounds used for trajectory analysis.
    pub(super) geometry: Option<damage::GeometryCache>,
    /// Optional predicted launch trajectory.
    pub(super) trajectory: Option<kirby_assist_core::shared::survival::auto_di::Trajectory>,
}

/// Collects copied damage-stop, launch, and survival geometry facts.
/// # Safety
/// `p` must refer to the current validated fighter observation.
pub(super) unsafe fn collect_damage(p: &Pass, outward: f32) -> DamageFacts {
    let Pass {
        reads,
        object,
        object_id,
        config,
        own:
            NativeObservationBasics {
                status: native_status,
                damage_stop,
                ..
            },
        ..
    } = *p;
    let sdi_context = SdiContext {
        object: object_id,
        damage_stop,
        damage_percent: if damage_stop {
            game::damage_percent(object, 0)
        } else {
            0.0
        },
        input_delay: 0.0,
        remaining: if damage_stop {
            game::hitstop_remaining(object)
        } else {
            0
        },
        outward,
    };
    // Read reserved launch velocity only for the damage victim during hitstop.
    // Pinned FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_SPEED_RESERVED_X/Y.
    let di_context = (kirby_assist_core::config::AUTO_DAMAGE_STICK_ENABLED
        && config.auto_di.enabled
        && damage_stop
        && (kirby_assist_core::fighters::native_states::status::DAMAGE_FLY
            ..=kirby_assist_core::fighters::native_states::status::DAMAGE_FALL)
            .contains(&native_status))
    .then(|| kirby_assist_core::shared::survival::auto_di::Context {
        object: object_id,
        damage_stop,
        remaining: sdi_context.remaining,
        launch: reads.damage_launch(object),
        outward,
    });
    let cached_geometry = STATE.lock().ok().and_then(|s| s.survival.damage_geometry);
    let (damage_geometry, damage_trajectory) = damage::observe(
        reads,
        object,
        object_id,
        damage_stop,
        sdi_context.remaining,
        cached_geometry,
    );
    DamageFacts {
        sdi_context,
        di_context,
        geometry: damage_geometry,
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
    let Pass {
        reads,
        object,
        object_id,
        fighter_kind,
        policy:
            ObservationPolicySnapshot {
                oos_enabled,
                oos_target,
                ..
            },
        flags: AutomaticFlags {
            scope: automatic_scope,
            ..
        },
        own:
            NativeObservationBasics {
                stopped,
                motion_frame: ledge_motion_frame,
                motion_kind: own_motion_kind,
                motion_rate: timing_rate,
                ..
            },
        tech_obs: TechObservation { assessment, .. },
        ..
    } = *p;
    let guarding = matches!(
        assessment.status,
        kirby_assist_core::fighters::native_states::GUARD_ON
            | kirby_assist_core::fighters::native_states::GUARD
            | kirby_assist_core::fighters::native_states::GUARD_DAMAGE
    );
    ((oos_enabled && (automatic_scope.acquire || guarding)) || oos_target.is_some()).then(|| {
        let threatened = guard_threat
            || oos_enabled
                && guarding
                && !p.own.stopped
                && observations::incoming_fighter_attack(
                    reads,
                    object,
                    object_id,
                    [reads.pos_x(object), reads.pos_y(object)],
                    [reads.speed_x(object), reads.speed_y(object)],
                    p.policy.analysis_settings.shield(),
                );
        kirby_assist_core::policies::out_of_shield::Context {
            object: object_id,
            kind: fighter_kind,
            status: assessment.status,
            motion: own_motion_kind,
            frame: ledge_motion_frame,
            rate: timing_rate,
            stopped,
            grounded: assessment.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
            position: [reads.pos_x(object), reads.pos_y(object)],
            facing: reads.facing(object),
            shield_ready: oos_readiness.0,
            can_grab: oos_readiness.1,
            can_jump: oos_readiness.2,
            can_up_special: oos_readiness.3,
            threatened,
        }
    })
}
