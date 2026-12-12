//! Basic native pose and tech eligibility copied for the accepted callback.
use super::*;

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
        self.native.gameplay_context(self.configured.sequence_input_delay)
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
    let damage_stop = kirby_assist_core::config::AUTO_DAMAGE_STICK_ENABLED
        && (config.auto_sdi || config.auto_di.enabled)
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
) -> TechObservation {
    // Hitstop freezes native action progress. It differs from cancellation:
    // keep remembered cooldowns/plans while withholding new mash/tech requests.
    let clatter_remaining = game::clatter_time(object, 0);
    let clatter = !stopped && clatter_remaining.is_finite() && clatter_remaining > 0.0;
    let auto_tech_enabled = STATE.try_lock().ok().is_some_and(|state| {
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
        native: NativeTechFacts { clatter_remaining, native_guard, reaction_remaining },
        configured: TechConfig { auto_tech_enabled },
        derived: DerivedTechFacts { assessment, clatter, tech },
    }
}
