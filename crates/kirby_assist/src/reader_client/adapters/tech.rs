//! Native collision-timed auto-tech eligibility.
//!
//! Guard is requested only for a bounded, imminent stage collision. Native
//! transition flags act as an eligibility check; they are not, by themselves,
//! a reason to press Guard.

use crate::game_reader as game;
pub(super) use super::tech_types::{TechAssessment, TECH_INPUT_DELAY_FRAMES};

/// Reads the fighter's consumed Guard and independent damage-reaction clock.
/// # Safety
/// `object` must be a live fighter with the pinned native control/work modules.
pub(super) unsafe fn input_feedback(object: game::Handle, status: i32) -> (bool, Option<f32>) {
    use kirby_assist_core::fighters::native_states::{status as native, work_ids};
    use kirby_assist_core::assistance::survival::tech_prediction::{is_tech_status, is_tumble_status};

    // Ordinary aerial damage has a recovery clock even when tech is unavailable.
    let guard = is_tech_status(status)
        && (game::check_button_on(object, 0x3) || game::check_button_on(object, 0x10));
    let reaction = (status == native::DAMAGE_AIR || is_tumble_status(status)).then(|| {
        game::work_float(object, work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME)
    });
    (guard, reaction.filter(|v| v.is_finite()))
}

/// Reads only native status, work flags, and passive transition terms.
///
/// # Safety
/// `object` must remain a valid fighter module accessor for these reads.
#[allow(clippy::too_many_arguments)] // Shared signature with the host observation fixture.
pub(super) unsafe fn assess_tech(
    reads: &super::frame::FrameReads,
    object: game::Handle,
    enabled: bool,
    _horizon: f32,
    _input_delay: f32,
    stopped: bool,
    history: &mut kirby_assist_core::assistance::survival::tech_prediction::FloorMotionHistory,
) -> TechAssessment {
    // An interrupted forecast cannot contribute acceleration to a later hit.
    *history = Default::default();
    let status = reads.status_kind(object);
    let situation = reads.situation_kind(object);
    let no_contact = || TechAssessment {
        status,
        situation,
        contact_in: None,
        remaining_stop: 0,
    };
    if !enabled {
        return no_contact();
    }
    if !kirby_assist_core::assistance::survival::tech_prediction::is_tech_status(status) {
        return no_contact();
    }
    // A collision forecast alone cannot make Guard safe during native air escape.
    if game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::CONT_ESCAPE_AIR,
    ) {
        return no_contact();
    }
    let passive_disabled = game::is_flag(
        object,
        kirby_assist_core::fighters::native_states::work_ids::FIGHTER_STATUS_DAMAGE_FLAG_FLY_DISABLE_PASSIVE,
    );
    let floor_enabled = game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::PASSIVE,
    ) || game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::PASSIVE_FB,
    );
    let remaining_stop =
        if stopped && game::is_damage_stop(object) { game::hitstop_remaining(object) } else { 0 };
    let wall_enabled = game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::PASSIVE_WALL,
    );
    let ceiling_enabled = game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::PASSIVE_CEIL,
    );
    let native_contact = kirby_assist_core::assistance::survival::tech_input::native_contact_due(
        status,
        situation,
        passive_disabled,
        floor_enabled,
        wall_enabled,
        ceiling_enabled,
    );
    // Touch flags can precede the situation change. Only accept a surface we
    // are moving into, with its corresponding native passive term enabled.
    let early_touch = !native_contact && !passive_disabled && !stopped
        && situation == kirby_assist_core::fighters::native_states::situation::AIR
        && kirby_assist_core::assistance::survival::tech_prediction::is_tumble_status(status)
        && (floor_enabled || wall_enabled || ceiling_enabled)
        && game::surface_contacts(object).is_some_and(|[down, left, right, up]| {
            let vx = reads.speed_x(object);
            let vy = reads.speed_y(object);
            floor_enabled && down && vy < 0.
                || wall_enabled && (left && vx < 0. || right && vx > 0.)
                || ceiling_enabled && up && vy > 0.
        });
    TechAssessment {
        status,
        situation,
        contact_in: (native_contact || early_touch).then_some(0.),
        remaining_stop,
    }
}
