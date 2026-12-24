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
        generation,
        update,
        local: object_id,
        index,
        config,
        needs,
        mut policy,
        flags,
        tracked,
        preview,
        observe_hit,
    } = request;
    let (baseline, local_status, fighter_kind) = game::with_current(|sample, now| {
        let fighter = sample.fighter(sample.local, now)?;
        let same_sample =
            (sample.generation, sample.update, sample.local) == (generation, update, object_id);
        (fighter.stable_combat_pose() && same_sample).then_some((
            sample.stamp(),
            fighter.status,
            fighter.kind,
        ))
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
        &config,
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
    let counter = counter_frame(&capture, &collected.ledge);
    if !game::complete() {
        return None;
    }
    let incoming = collected.ledge.guard_assessment;
    let guard_clock_source = incoming.source()
        .filter(|id| incoming.imminent(capture.own.sequence_input_delay)
            && id >> 28 == kirby_assist_core::shared::observations::battle_objects::OBJECT_CATEGORY_FIGHTER)
        .or(capture.policy.guard_clock_source);
    let guard_clock = reads.known_guard_clock(object_id, guard_clock_source);
    let Some((current, grab_clock_opponent)) = game::with_current(|sample, _| {
        let opponent = if capture.policy.grab_handoff_pending {
            sample.opponent_clock(capture.policy.grab_handoff_target)
        } else {
            None
        };
        (sample.stamp(), opponent)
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
        floor_history: capture.policy.floor_history,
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
    config: &CaptureOptions,
    auto_tech_enabled: bool,
    floor_history: &mut kirby_assist_core::assistance::survival::tech_prediction::FloorMotionHistory,
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let input_delay =
        f32::from(config.sequence_input_delay_frames).max(tech::TECH_INPUT_DELAY_FRAMES);
    let assessment = assess_tech(
        reads,
        object,
        auto_tech_enabled,
        (config.lookahead + input_delay).min(120.0),
        input_delay,
        stopped,
        floor_history,
    );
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
