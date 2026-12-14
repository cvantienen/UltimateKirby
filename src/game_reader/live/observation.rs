//! Technical: Collects live fighter observations and coordinates read-only
//! native facts with portable policy state.
//! Plain English: This module watches the active fighter and passes copied
//! information to the assistance logic.
use super::*;

#[path = "observation/admission.rs"]
mod admission;
#[path = "observation/collection.rs"]
mod collection;
#[path = "observation/combat_collection.rs"]
mod combat_collection;
mod damage_collection {
    //! Native damage survival geometry and out-of-shield context.
    use super::*;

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
                NativeObservationBasics { native: NativeFighterPose { status: native_status, .. }, derived: DerivedFighterState { damage_stop }, .. },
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
        let (damage_geometry, damage_trajectory) = if di_context.is_some() {
            let cached_geometry = STATE.try_lock().ok().and_then(|s| s.survival.damage_geometry);
            damage::observe(
                reads,
                object,
                object_id,
                damage_stop,
                sdi_context.remaining,
                cached_geometry,
            )
        } else {
            (None, None)
        };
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
                NativeObservationBasics { native: NativeFighterPose { stopped, motion_frame: ledge_motion_frame, motion_kind: own_motion_kind, motion_rate: timing_rate, .. }, .. },
            tech_obs: TechObservation { derived: DerivedTechFacts { assessment, .. }, .. },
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
                    && !p.own.native.stopped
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
}
mod defense_collection {
    //! Native projectile-reflection and melee-counter facts.
    use super::*;

    /// Reflector observation: the configured mode, the tracked projectile and its threat.
    /// # Safety
    /// The supplied pass must contain a live validated fighter accessor.
    pub(super) unsafe fn collect_reflect(p: &Pass) -> Option<ReflectObservation> {
        let Pass {
            reads,
            object,
            object_id,
            fighter_kind,
            policy:
                ObservationPolicySnapshot {
                    automatic_suspended,
                    ..
                },
            tech_obs: TechObservation { derived: DerivedTechFacts { clatter, .. }, .. },
            ..
        } = *p;
        let (configured, target, allowed) = STATE.try_lock().ok().map_or((None, None, false), |s| {
            (
                s.presentation
                    .settings_menu
                    .as_ref()
                    .and_then(|m| m.reflect_config(fighter_kind)),
                s.combat.reflector.policy().target_key(),
                !automatic_suspended && !clatter && s.delivery.action_owner.allows(Owner::Reflect),
            )
        });
        reflect::observe(
            reads,
            object,
            object_id,
            fighter_kind,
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
        let mut id = {
            let state = STATE.try_lock().ok()?;
            let menu = state.presentation.settings_menu.as_ref()?;
            if !menu.counter_held()
                || menu
                    .fighter_tuning(p.fighter_kind)
                    .get(kirby_assist_core::fighters::fighter_tuning::COUNTER_AIM_AFTER_ACTIVATION)
                    != 1.
            {
                return None;
            }
            state.combat.counter.policy().aim_target()?
        };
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
        if p.reads.team(enemy) == p.reads.team(p.object) {
            return None;
        }
        Some(p.reads.pos_x(enemy) - p.reads.pos_x(p.object))
    }

    pub(super) unsafe fn collect_counter(p: &Pass) -> Option<CounterObservation> {
        let (configured, allowed) = STATE.try_lock().ok().map_or((None, false), |s| {
            (
                p.policy.counter_config,
                s.presentation
                    .settings_menu
                    .as_ref()
                    .is_some_and(|m| m.counter_held())
                    && !p.tech_obs.derived.clatter
                    && s.delivery.action_owner.allows(Owner::Counter),
            )
        });
        counter::observe(
            p.reads,
            p.object,
            p.object_id,
            p.fighter_kind,
            configured,
            allowed,
        )
    }
}
#[path = "../../live/decisions/defense_sampling.rs"]
mod defense_sampling;
#[path = "observation/ledge_collection.rs"]
mod ledge_collection;
#[path = "../../live/decisions/ledge_sampling.rs"]
mod ledge_sampling;
#[path = "observation/native_basics.rs"]
mod native_basics;
#[path = "../../live/decisions/publication.rs"]
mod publication;
#[path = "../../live/decisions/reaction_sampling.rs"]
mod reaction_sampling;
#[path = "observation/snapshot.rs"]
mod snapshot;
#[path = "../../live/decisions/survival_sampling.rs"]
mod survival_sampling;

use self::admission::*;
use self::collection::*;
use self::combat_collection::*;
use self::damage_collection::*;
use self::defense_collection::*;
use self::defense_sampling::*;
use self::ledge_collection::*;
use self::ledge_sampling::*;
use self::native_basics::*;
use self::publication::*;
use self::reaction_sampling::*;
use self::snapshot::*;
use self::survival_sampling::*;

/// Read-only inputs of one accepted observation, shared by every stage.
/// Borrows frame-local facts and groups copied state for read-only observation stages.
#[derive(Clone, Copy)]
struct Pass<'a> {
    /// Per-callback cache for native values and roster data.
    reads: &'a frame::FrameReads,
    /// Current fighter accessor, used only during the synchronous pass.
    object: *mut game::Object,
    /// Immutable startup configuration borrowed for this pass.
    config: &'a Config,
    /// Copied battle-object identifier.
    object_id: u32,
    /// Copied fighter kind for profile and tuning lookup.
    fighter_kind: i32,
    /// Precomputed set of required observation queries.
    needs: ObservationNeeds,
    /// Copied menu and policy decisions.
    policy: ObservationPolicySnapshot,
    /// Resolved automatic-mode switches and thresholds.
    flags: AutomaticFlags,
    /// Basic copied native state for the local fighter.
    own: NativeObservationBasics,
    /// Native passive-transition availability and current tech result.
    tech_obs: TechObservation,
}

// This observer reads game facts and publishes input requests; it never changes
// fighter status. Native reads happen outside STATE and publication revalidates
/// Observes the fighter's state, including native reads and session validation. This function never changes fighter status and ensures that the session is revalidated because native reads can re-enter hooks.
pub(super) unsafe fn observe_fighter(object: *mut game::Object, discover_roster: bool) {
    let Some(config) = CONFIG.get().map(Box::as_ref) else {
        return;
    };
    if !config.controls.enabled || !RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let Some(_observation_guard) = FighterObservationGuard::acquire() else {
        return;
    };
    let Some(FighterObservation {
        object_id,
        index,
        session_ticket,
        fighter_kind,
        tick,
    }) = admit_fighter_observation(object, discover_roster)
    else {
        return;
    };
    // Only an accepted local observation needs profile/menu resolution and
    // policy setup. Duplicate command hooks still refresh human routing and
    // presence above, including the existing roster-discovery exception.
    // Training settings are identical to gameplay settings; recording/menu
    // passthrough was handled above. No extra scene query or config identity pass.
    let config = *config;
    let Some((config, setup_sequence, needs)) =
        resolve_observation_setup(index, session_ticket, fighter_kind, config)
    else {
        return;
    };
    let reads = frame::FrameReads::default();
    let own = observe_native_basics(&reads, object, &config);
    // Copy saved-mode flags once; no native queries happen while holding this
    // lock. All readers in this observation use the same configuration snapshot.
    let policy = snapshot_observation_policy(fighter_kind, own.native.status, &config);
    let flags = derive_automatic_flags(&reads, object, &config, fighter_kind, &own, &policy);
    // A first Down input can need facing before any other assist discovered
    // opponents. Seed once here; ordinary refreshes stay on the existing path.
    let publication = ObservationPublication {
        session_ticket,
        index,
        tick,
        setup_sequence,
    };
    refresh_observation_roster(discover_roster, &needs, &policy, &own, &flags, &publication);
    let Some(observation_sequence) = begin_full_observation(
        &publication,
        object_id,
        fighter_kind,
        own.native.status,
        discover_roster,
    ) else {
        return;
    };
    if !config.controls.enabled || !game::is_active(object_id) || out_of_play(own.native.status) {
        if let Ok(mut state) = STATE.try_lock() {
            if publication.accepts_at(&state, observation_sequence) {
                state.cancel();
            }
        }
        return;
    }
    let tech_obs = observe_tech_state(
        &reads,
        object,
        own.native.stopped,
        &config,
        policy.analysis_settings,
    );
    let pass = Pass {
        reads: &reads,
        object,
        config: &config,
        object_id,
        fighter_kind,
        needs,
        policy,
        flags,
        own,
        tech_obs,
    };
    let collected = collect_observations(&pass);
    if !game::complete() {
        if let Ok(mut state) = STATE.try_lock() {
            if publication.accepts_at(&state, observation_sequence) {
                state.cancel();
            }
        }
        return;
    }
    if let Ok(mut state) = STATE.try_lock() {
        publish_observation(
            &mut state,
            &pass,
            &collected,
            &publication,
            observation_sequence,
        );
    }
}
