//! Basic native pose and tech eligibility copied for the accepted callback.
use super::*;

/// Copied native tech eligibility for one policy evaluation.
#[derive(Clone, Copy)]
pub(super) struct TechObservation {
    /// Remaining clatter duration reported by native state.
    pub(super) clatter_remaining: f32,
    /// Whether clatter behavior applies to the current situation.
    pub(super) clatter: bool,
    /// Effective Auto Tech mode after menu and startup settings.
    pub(super) auto_tech_enabled: bool,
    /// Native eligibility result.
    pub(super) assessment: tech::TechAssessment,
    /// Guard already consumed by the fighter, not merely written by the mapper.
    pub(super) native_guard: bool,
    /// Remaining native hitstun advances even when the damage pose is frozen.
    pub(super) reaction_remaining: Option<f32>,
    /// Whether a collision is currently predicted inside the tech window.
    pub(super) tech: bool,
}

/// Represents the basic native observation of a fighter, including status, situation, motion details, and input blocking information.
/// Small copy of fighter state needed to construct policy contexts.
#[derive(Clone, Copy, Default)]
pub(super) struct NativeObservationBasics {
    /// Native fighter status kind.
    pub(super) status: i32,
    /// Native ground/air situation kind.
    pub(super) situation: i32,
    /// Whether native game stop is active.
    pub(super) stopped: bool,
    /// Current native motion frame.
    pub(super) motion_frame: f32,
    /// Current native motion identifier.
    pub(super) motion_kind: u64,
    /// Current native motion rate.
    pub(super) motion_rate: f32,
    /// Explicit queue compensation for file sequence playback.
    pub(super) sequence_input_delay: f32,
    pub(super) shield_stun_frames: Option<i32>,
    /// Whether damage-stop state is active.
    pub(super) damage_stop: bool,
}
impl NativeObservationBasics {
    /// The pose every `GameplayContext` of this observation starts from.
    pub(super) fn gameplay_context(&self) -> GameplayContext {
        GameplayContext {
            gameplay: true,
            status: self.status,
            situation: self.situation,
            stopped: self.stopped,
            motion_kind: self.motion_kind,
            motion_frame: self.motion_frame,
            motion_rate: self.motion_rate,
            sequence_input_delay: self.sequence_input_delay,
            shield_stun_frames: self.shield_stun_frames,
            ..GameplayContext::default()
        }
    }
}
/// Observes the basic native state of a fighter, including status, situation, motion details, and input blocking information. Returns a `NativeObservationBasics` struct with the observed values.
pub(super) unsafe fn observe_native_basics(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    config: &Config,
) -> NativeObservationBasics {
    let mut basics = NativeObservationBasics {
        status: reads.status_kind(object),
        situation: reads.situation_kind(object),
        stopped: reads.is_stop(object),
        motion_frame: reads.motion_frame(object),
        motion_kind: reads.motion_kind(object),
        motion_rate: reads.motion_rate(object),
        sequence_input_delay: f32::from(config.sequence_input_delay_frames),
        ..NativeObservationBasics::default()
    };
    if basics.status == kirby_assist_core::fighters::native_states::GUARD_DAMAGE {
        basics.shield_stun_frames = Some(game::work_int(
            object,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_GUARD_DAMAGE_WORK_INT_STIFF_FRAME,
        ));
    }
    basics.damage_stop = kirby_assist_core::config::AUTO_DAMAGE_STICK_ENABLED
        && (config.auto_sdi || config.auto_di.enabled)
        && (kirby_assist_core::fighters::native_states::status::DAMAGE
            ..=kirby_assist_core::fighters::native_states::status::DOWN_REFLECT_LR)
            .contains(&basics.status)
        && basics.stopped
        && game::is_damage_stop(object);
    basics
}
/// Observes native auto-tech eligibility and clatter state.
pub(super) unsafe fn observe_tech_state(
    reads: &frame::FrameReads,
    object: *mut game::Object,
    stopped: bool,
    config: &Config,
    tuning: kirby_assist_core::fighters::fighter_tuning::Tuning,
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = !stopped && clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let auto_tech_enabled = STATE.lock().ok().is_some_and(|state| {
        state
            .presentation
            .settings_menu
            .as_ref()
            .map_or(config.controls.auto_tech, |menu| {
                menu.auto_tech(config.controls.auto_tech)
            })
    });
    let assessment = assess_tech(
        reads,
        object,
        auto_tech_enabled,
        (config.lookahead + tech::TECH_INPUT_DELAY_FRAMES).min(5.0),
        stopped,
        tuning.tech_body(),
    );
    let tech = !clatter && assessment.contact_in.is_some();
    let (native_guard, reaction_remaining) = tech::input_feedback(object, assessment.status);
    TechObservation {
        clatter_remaining,
        clatter,
        auto_tech_enabled,
        assessment,
        native_guard,
        reaction_remaining,
        tech,
    }
}
