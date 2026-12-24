//! Game-thread capture transaction: collect native observations, freeze copied
//! battle facts, and hand off to snapshot-only assistance evaluation.
//! Native accessors and lazy readers never cross the decision boundary.
use super::*;

mod collection;
use crate::live::api::*;

use self::collection::*;

use kirby_assist_core::shared::observations::gameplay::NativeFighterPose;



/// Borrowed for one synchronous capture. Only copied facts may leave this scope.
struct CaptureContext<'a> {
    spatial: std::cell::Cell<Option<GameplayContext>>,
    reads: &'a frame::FrameReads,
    object: *mut game::Object,
    config: &'a Config,
    object_id: u32,
    fighter_kind: i32,
    tracked: Option<u32>,
    preview: bool,
    needs: ObservationNeeds,
    policy: ObservationPolicySnapshot,
    flags: AutomaticFlags,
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
            velocity: [self.reads.speed_x(self.object), self.reads.speed_y(self.object)],
            facing: self.reads.facing(self.object),
            ..self.own.gameplay_context()
        };
        self.spatial.set(Some(context));
        context
    }
}

pub(super) unsafe fn collect(request: Request) -> Option<Response> {
    let Request { generation, update, local:object_id, index, config, needs, mut policy, .. } = request;
    let (baseline,local_status,fighter_kind) = game::with_current(|sample,now| {
        let fighter = sample.fighter(sample.local,now)?;
        (fighter.stable_combat_pose() && (sample.generation,sample.update,sample.local)==(generation,update,object_id))
            .then_some((sample.stamp(),fighter.status,fighter.kind))
    })??;
    let object=observations::local_accessor(object_id,index)?;
    let reads = frame::FrameReads::default();
    let own = observe_native_basics(&reads, object, &config);
    if own.native.status != local_status {
        return None;
    }
    let flags = derive_automatic_flags(&reads, object, &config, fighter_kind, &own, &policy);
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
        tracked: request.tracked, preview: request.preview, needs,
        policy,
        flags,
        own,
        tech_obs,
    };
    let collected = collect_observations(&capture);
    if !game::complete() {
        return None;
    }
    let incoming = collected.ledge.guard_assessment;
    let guard_clock_source = incoming.source()
        .filter(|id| incoming.imminent(capture.own.sequence_input_delay)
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
        return None;
    };
    if current != baseline {
        return None;
    }
    if !game::complete() || observations::local_accessor(object_id,index)!=Some(object) {return None;}
    Some(Response {facts: collected, flags, own, tech_obs, floor_history: capture.policy.floor_history,
        known_statuses, grab_clock_opponent, guard_clock})
}

unsafe fn observe_native_basics(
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
        sequence_input_delay: f32::from(config.sequence_input_delay_frames),
        damage_stop,
    }
}
/// Observes native auto-tech eligibility and clatter state.
unsafe fn observe_tech_state(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    stopped: bool,
    config: &Config,
    tuning: kirby_assist_core::config::fighter::Tuning,
    auto_tech_enabled: bool,
    floor_history: &mut kirby_assist_core::assistance::survival::tech_prediction::FloorMotionHistory,
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let input_delay = f32::from(config.sequence_input_delay_frames).max(tech::TECH_INPUT_DELAY_FRAMES);
    let assessment = assess_tech(
        reads,
        object,
        auto_tech_enabled,
        (config.lookahead + input_delay).min(120.0),
        input_delay,
        stopped,
        tuning.tech_body(),
        floor_history,
    );
    let tech = !clatter && assessment.contact_in.is_some();
    let (native_guard, reaction_remaining) = tech::input_feedback(object, assessment.status);
    TechObservation {
        assessment, clatter_remaining, native_guard, reaction_remaining,
        clatter, tech, auto_tech_enabled,
    }
}
/// Derives the automatic-mode scope, Kirby follow-up watches and grab limits
/// from the policy snapshot and the fighter's own pose.
pub(super) unsafe fn derive_automatic_flags(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    config: &Config,
    fighter_kind: i32,
    own: &NativeObservationBasics,
    policy: &ObservationPolicySnapshot,
) -> AutomaticFlags {
    let NativeFighterPose { status: native_status, situation, stopped, .. } = own.native;
    let ObservationPolicySnapshot {
        automatic_suspended,
        trip_queued,
        grab_dodge_enabled,
        oos_enabled,
        rules_on,
        dodge_follow,
        automatic_sequence_committed,
        up_b_receipt,
        analysis_settings,
        automatic_limits,
        ..
    } = *policy;
    // Both acquisition and receipt tracking use the same scope. A held
    // mode may suspend ordinary helpers while a response remains enabled.
    let watch_responses = rules_on || oos_enabled || grab_dodge_enabled;
    // The baseline includes both capture links even with reaction rules off.
    // Other policies need the same safety gate independently of those rules.
    let capture_link = reads.capture_link(object);
    let automatic_scope = kirby_assist_core::assistance::reaction_rules::AutomaticObservationScope::new(
        !watch_responses,
        native_status,
        situation,
        stopped,
        capture_link,
        dodge_follow.is_some(),
        automatic_sequence_committed,
    )
    .with_up_b_receipt(
        !watch_responses,
        capture_link,
        up_b_receipt,
        native_status,
        situation,
        dodge_follow.is_some(),
    );
    let trip_kirby =
        kirby_followups::trip_enabled(
            automatic_suspended && !trip_queued,
            analysis_settings.get(kirby_assist_core::config::fighter::TRIP_FOLLOWUP) == 1.,
            fighter_kind,
        );
    let fallback_grab_range = if oos_enabled && automatic_limits[1].is_none() {
        let standing = if config.assist.fighter_kind == fighter_kind {
            config.assist.fighter.grab.standing_range
        } else {
            0.
        };
        analysis_settings.live_auto_grab_range(fighter_kind, standing, reads.scale(object))
    } else {
        0.
    };
    let trip_watch = kirby_followups::trip_watch(trip_kirby, native_status, trip_queued);
    AutomaticFlags {
        capture_link,
        scope: automatic_scope,
        trip_kirby,
        trip_watch,
        fallback_grab_range,
    }
}
