//! Game-thread capture transaction: collect native observations, freeze copied
//! battle facts, and hand off to snapshot-only assistance evaluation.
//! Native accessors and lazy readers never cross the decision boundary.
use super::*;

mod admission;
mod collection;
mod decisions;
mod snapshot;

use self::admission::*;
use self::collection::*;
use self::snapshot::*;
/// Read-only inputs shared by the stages of one accepted observation.
struct CaptureContext<'a> {
    /// Lazily copied spatial context shared only within this accepted observation.
    spatial: std::cell::Cell<Option<GameplayContext>>,
    /// Per-callback cache for native values and roster data.
    reads: &'a frame::FrameReads,
    /// Current fighter accessor, used only during the synchronous capture.
    object: *mut game::Object,
    /// Immutable startup configuration borrowed for this capture.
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

impl CaptureContext<'_> {
    /// Common spatial facts remain lazy so inactive features do not widen capture.
    unsafe fn spatial_context(&self) -> GameplayContext {
        if let Some(context) = self.spatial.get() {
            return context;
        }
        let context = GameplayContext {
            position: [self.reads.pos_x(self.object), self.reads.pos_y(self.object)],
            velocity: [
                self.reads.speed_x(self.object),
                self.reads.speed_y(self.object),
            ],
            facing: self.reads.facing(self.object),
            ..self.own.gameplay_context()
        };
        self.spatial.set(Some(context));
        context
    }
}

/// Captures one accepted fighter observation outside the state lock, then
/// evaluates its immutable snapshot only if publication fences still match.
/// Native calls may re-enter hooks; no accessor escapes this transaction.
pub(super) unsafe fn observe_fighter(object: *mut game::Object, discover_roster: bool) {
    let Some(config) = CONFIG.get().map(Box::as_ref) else {
        return;
    };
    if !config.controls.enabled || !RUNTIME_ENABLED.load(Ordering::Acquire) {
        return;
    }
    let Some(_observation_guard) = FighterObservationGuard::acquire(&OBSERVING_FIGHTER) else {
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
    // Keep only the local status and sample stamp across native reads.
    let Some((baseline, local_status)) = game::with_current(|sample, now| {
        let fighter = sample.fighter(object_id, now)?;
        (sample.local == object_id
            && fighter.kind == fighter_kind
            && fighter.additional.readiness.stable())
            .then_some((sample.stamp(), fighter.status))
    }).flatten() else {
        return;
    };
    // Only an accepted local observation needs profile/menu resolution and
    // policy setup. Duplicate command hooks still refresh human routing and
    // presence above, including the existing roster-discovery exception.
    // Training settings are identical to gameplay settings; recording/menu
    // passthrough was handled above. No extra scene query or config identity capture.
    let config = *config;
    let Some((config, setup_sequence, needs, mut policy)) =
        resolve_observation_setup(index, session_ticket, fighter_kind, local_status, config)
    else {
        return;
    };
    let reads = frame::FrameReads::default();
    let own = observe_native_basics(&reads, object, &config);
    if own.native.status != local_status {
        return;
    }
    let flags = derive_automatic_flags(&reads, object, &config, fighter_kind, &own, &policy);
    // A first Down input can need facing before any other assist discovered
    // opponents. Seed once here; ordinary refreshes stay on the existing path.
    let publication = ObservationPublication {
        snapshot: baseline.id,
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
        policy.auto_tech_enabled,
        &mut policy.floor_history,
    );
    let capture = CaptureContext {
        spatial: std::cell::Cell::new(None),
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
    let collected = collect_observations(&capture);
    if !game::complete() {
        if let Ok(mut state) = STATE.try_lock() {
            if publication.accepts_at(&state, observation_sequence) {
                state.cancel();
            }
        }
        return;
    }
    let incoming = collected.ledge.guard_assessment;
    let guard_clock_source = incoming.source()
        .filter(|id| incoming.imminent(capture.own.configured.sequence_input_delay)
            && id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER)
        .or(capture.policy.guard_clock_source);
    let known_statuses = reads.known_statuses();
    let guard_clock = reads.known_guard_clock(object_id, guard_clock_source);
    let Some((current, grab_clock_opponent)) = game::with_current(|sample, _| {
        let opponent = if capture.policy.grab_handoff_pending {
            sample.opponent_clock(capture.policy.grab_handoff_target)
        } else {
            None
        };
        (sample.stamp(), opponent)
    }) else {
        return;
    };
    if current != baseline {
        return;
    }
    let snapshot = decisions::EvaluationContext {
        config: capture.config,
        object_id: capture.object_id,
        fighter_kind: capture.fighter_kind,
        policy: capture.policy,
        flags: capture.flags,
        own: capture.own,
        tech_obs: capture.tech_obs,
        known_statuses,
        grab_clock_opponent,
        guard_clock,
    };
    let completed = Instant::now();
    let snapshot = decisions::BattleSnapshot {
        provenance: decisions::SnapshotProvenance {
            id: baseline.id,
            baseline_captured: baseline.captured,
            completed,
            input_tick: tick,
            observation_sequence,
        },
        context: snapshot,
        facts: collected,
    };
    let _snapshot_only = game::queries::SnapshotOnlyLease::acquire();
    if let Ok(mut state) = STATE.try_lock() {
        decisions::evaluate(
            &mut state,
            &snapshot,
            &publication,
            observation_sequence,
            Instant::now(),
        );
    }
}

/// Values returned by native clatter/control/work queries, before policy interpretation.
#[derive(Clone, Copy)]
pub(super) struct NativeTechFacts {
    pub(super) clatter_remaining: f32,
    pub(super) native_guard: bool,
    pub(super) reaction_remaining: Option<f32>,
}

#[derive(Clone, Copy)]
pub(super) struct TechConfig {
    pub(super) auto_tech_enabled: bool,
}

/// Collision assessment combines native eligibility with program forecasts.
#[derive(Clone, Copy)]
pub(super) struct DerivedTechFacts {
    pub(super) assessment: tech::TechAssessment,
    pub(super) clatter: bool,
    pub(super) tech: bool,
}

#[derive(Clone, Copy)]
pub(super) struct TechObservation {
    pub(super) native: NativeTechFacts,
    pub(super) configured: TechConfig,
    pub(super) derived: DerivedTechFacts,
}

pub(super) use kirby_assist_core::shared::observations::gameplay::NativeFighterPose;

#[derive(Clone, Copy, Default)]
pub(super) struct ObservationConfig {
    pub(super) sequence_input_delay: f32,
}

/// Policy-gated classification, not the raw StopModule damage-stop result.
#[derive(Clone, Copy, Default)]
pub(super) struct DerivedFighterState {
    pub(super) damage_stop: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct NativeObservationBasics {
    pub(super) native: NativeFighterPose,
    pub(super) configured: ObservationConfig,
    pub(super) derived: DerivedFighterState,
}

impl NativeObservationBasics {
    pub(super) fn gameplay_context(&self) -> GameplayContext {
        self.native
            .gameplay_context(self.configured.sequence_input_delay)
    }
}

pub(super) unsafe fn observe_native_basics(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    config: &Config,
) -> NativeObservationBasics {
    let mut native = NativeFighterPose {
        status: reads.status_kind(object),
        situation: reads.situation_kind(object),
        stopped: reads.is_stop(object),
        motion_frame: reads.motion_frame(object),
        motion_kind: reads.motion_kind(object),
        motion_rate: reads.motion_rate(object),
        ..NativeFighterPose::default()
    };
    if native.status == kirby_assist_core::fighters::native_states::GUARD_DAMAGE {
        native.shield_stun_frames = Some(game::work_int(
            object,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
        ));
    }
    let damage_stop = (config.auto_sdi || config.auto_di.enabled)
        && (kirby_assist_core::fighters::native_states::status::DAMAGE
            ..=kirby_assist_core::fighters::native_states::status::DOWN_REFLECT_LR)
            .contains(&native.status)
        && native.stopped
        && game::is_damage_stop(object);
    NativeObservationBasics {
        native,
        configured: ObservationConfig {
            sequence_input_delay: f32::from(config.sequence_input_delay_frames),
        },
        derived: DerivedFighterState { damage_stop },
    }
}
/// Observes native auto-tech eligibility and clatter state.
pub(super) unsafe fn observe_tech_state(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    stopped: bool,
    config: &Config,
    tuning: kirby_assist_core::fighters::fighter_tuning::Tuning,
    auto_tech_enabled: bool,
    floor_history: &mut kirby_assist_core::shared::survival::tech_prediction::FloorMotionHistory,
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let assessment = assess_tech(
        reads,
        object,
        auto_tech_enabled,
        (config.lookahead
            + f32::from(config.sequence_input_delay_frames).max(tech::TECH_INPUT_DELAY_FRAMES))
        .min(120.0),
        f32::from(config.sequence_input_delay_frames).max(tech::TECH_INPUT_DELAY_FRAMES),
        stopped,
        tuning.tech_body(),
        floor_history,
    );
    let tech = !clatter && assessment.contact_in.is_some();
    let (native_guard, reaction_remaining) = tech::input_feedback(object, assessment.status);
    TechObservation {
        native: NativeTechFacts {
            clatter_remaining,
            native_guard,
            reaction_remaining,
        },
        configured: TechConfig { auto_tech_enabled },
        derived: DerivedTechFacts {
            assessment,
            clatter,
            tech,
        },
    }
}
