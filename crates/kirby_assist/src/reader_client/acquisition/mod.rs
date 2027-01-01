//! Game-thread capture transaction: collect native observations, freeze copied
//! battle facts, and hand off to snapshot-only assistance evaluation.
//! Native accessors and lazy readers never cross the decision boundary.
use super::targets as observations;
use super::*;

mod collection;
use crate::api::*;

use self::collection::*;

use kirby_assist_core::shared::observations::gameplay::NativeFighterPose;

/// Borrowed for one synchronous capture. Only copied facts may leave this scope.
struct CaptureContext<'a> {
    spatial: std::cell::Cell<Option<GameplayContext>>,
    reads: &'a frame::FrameReads,
    object: game::Handle,
    config: &'a CaptureOptions,
    object_id: u32,
    fighter_kind: i32,
    tracked: Option<u32>,
    preview: bool,
    needs: ObservationNeeds,
    policy: ObservationPolicySnapshot,
    flags: AutomaticFlags,
    observe_hit: bool,
    own: NativeObservationBasics,
    tech_obs: TechObservation,
}

impl CaptureContext<'_> {
    /// Common spatial facts remain lazy so inactive features do not widen capture.
    unsafe fn spatial_context(&self) -> GameplayContext {
        if let Some(context) = self.spatial.get() {
            return context;
        }
        let context = GameplayContext {
            position: self.reads.position(self.object),
            velocity: [
                self.reads.speed_x(self.object),
                self.reads.speed_y(self.object),
            ],
            facing: self.reads.facing(self.object),
            grab_scale: Some(self.reads.scale(self.object)),
            ..self.own.gameplay_context()
        };
        self.spatial.set(Some(context));
        context
    }
}

pub(super) unsafe fn collect(request: Request) -> Option<CaptureResult> {
    let Request {
        snapshot: baseline,
        index,
        config,
        needs,
        policy,
        flags,
        tracked,
        preview,
        observe_hit,
    } = request;
    let object_id = baseline.local;
    let (local_status, fighter_kind) = game::with_current(|sample, now| {
        if sample.index != index || sample.identity() != baseline { return None; }
        let fighter = sample.fighter(object_id, now)?;
        fighter.stable_combat_pose().then_some((fighter.status, fighter.kind))
    })??;
    let object = observations::local_accessor(object_id, index)?;
    let reads = frame::FrameReads::default();
    let own = observe_native_basics(&reads, object, &config);
    if own.native.status != local_status {
        return None;
    }
    let tech_obs = observe_tech_state(
        &reads,
        object,
        own.native.stopped,
        policy.auto_tech_enabled,
    );
    let capture = CaptureContext {
        spatial: std::cell::Cell::new(None),
        reads: &reads,
        object,
        config: &config,
        object_id,
        fighter_kind,
        tracked,
        preview,
        needs,
        policy,
        flags,
        observe_hit,
        own,
        tech_obs,
    };
    let collected = collect_observations(&capture);
    let counter = counter_frame(&capture, &collected);
    if !game::complete() {
        return None;
    }
    let incoming = collected.ledge.guard_assessment;
    let guard_clock_source = incoming.source()
        .filter(|id| collected.ledge.guard_threat
            && id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER)
        .or(capture.policy.guard_clock_source);
    let guard_clock = reads.known_guard_clock(object_id, guard_clock_source);
    let Some((current, grab_clock_opponent)) = game::with_current(|sample, _| {
        let opponent = if capture.policy.grab_handoff_pending {
            sample.opponent_clock(capture.policy.grab_handoff_target)
        } else {
            None
        };
        (sample.identity(), opponent)
    }) else {
        return None;
    };
    if current != baseline {
        return None;
    }
    if !game::complete() || observations::local_accessor(object_id, index) != Some(object) {
        return None;
    }
    let response = Response {
        facts: collected,
        own,
        tech_obs,
        grab_clock_opponent,
        guard_clock,
    };
    Some((response, counter))
}

unsafe fn observe_native_basics(
    reads: &frame::FrameReads,
    object: game::Handle,
    config: &CaptureOptions,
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
        let stun = game::work_int(
            object,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
        );
        native.shield_stun_frames = (stun >= 0).then_some(stun);
    }
    let damage_stop = (config.auto_sdi || config.auto_di)
        && (kirby_assist_core::fighters::native_states::status::DAMAGE
            ..=kirby_assist_core::fighters::native_states::status::DOWN_REFLECT_LR)
            .contains(&native.status)
        && native.stopped
        && game::is_damage_stop(object);
    NativeObservationBasics {
        native,
        sequence_input_delay: f32::from(config.sequence_input_delay_frames),
        damage_stop,
    }
}
/// Observes native auto-tech eligibility and clatter state.
unsafe fn observe_tech_state(
    reads: &frame::FrameReads,
    object: game::Handle,
    stopped: bool,
    auto_tech_enabled: bool,
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let assessment = assess_tech(reads, object, auto_tech_enabled, stopped);
    let tech = !clatter && assessment.contact_in.is_some();
    let (native_guard, reaction_remaining) = tech::input_feedback(object, assessment.status);
    TechObservation {
        assessment,
        clatter_remaining,
        native_guard,
        reaction_remaining,
        clatter,
        tech,
        auto_tech_enabled,
    }
}
