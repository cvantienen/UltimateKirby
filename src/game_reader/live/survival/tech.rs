//! Native collision-timed auto-tech eligibility.
//!
//! Guard is requested only for a bounded, imminent stage collision. Native
//! transition flags act as an eligibility check; they are not, by themselves,
//! a reason to press Guard.

use crate::game_reader as game;
use kirby_assist_core::shared::survival::tech_prediction::NativeTechMotion;
use kirby_assist_core::fighters::ganondorf::grounded_ganon_contact_in;
use kirby_assist_core::fighters::ganondorf::grounded_ganon_release;
use kirby_assist_core::shared::survival::tech_prediction::late_damage_stop_prediction;
use kirby_assist_core::shared::survival::tech_prediction::tech_gate_with_floor;
use kirby_assist_core::shared::survival::tech_prediction::Body;
use kirby_assist_core::shared::survival::tech_prediction::TechGate;

/// One mapper/controller frame accounts for the live callback and overlay
/// before the game consumes the Guard edge.
pub(super) const TECH_INPUT_DELAY_FRAMES: f32 = 1.0;

/// Mixed assessment: copied native status/situation and stop duration, plus a
/// program-derived contact deadline. This is not a raw game-state snapshot.
#[derive(Clone, Copy)]
pub(super) struct TechAssessment {
    /// Native fighter status at assessment time.
    pub(super) status: i32,
    /// Native ground/air situation at assessment time.
    pub(super) situation: i32,
    /// First predicted floor, wall, or ceiling contact, including remaining hitstop.
    pub(super) contact_in: Option<f32>,
    /// Remaining native damage-stop frames.
    pub(super) remaining_stop: u64,
    /// Stable diagnostic label for the native gate that matched.
    #[cfg(test)]
    pub(super) reason: &'static str,
}

/// Reads the fighter's consumed Guard and independent damage-reaction clock.
/// # Safety
/// `object` must be a live fighter with the pinned native control/work modules.
pub(super) unsafe fn input_feedback(object: *mut game::Object, status: i32) -> (bool, Option<f32>) {
    if !kirby_assist_core::shared::survival::tech_prediction::is_tech_status(status) {
        return (false, None);
    }
    // CONTROL_PAD_BUTTON_GUARD / GUARD_HOLD in the pinned skyline-smash constants.
    let guard = game::check_button_on(object, 0x3) || game::check_button_on(object, 0x10);
    let reaction = kirby_assist_core::shared::survival::tech_prediction::is_tumble_status(status).then(|| {
        game::work_float(
            object,
            kirby_assist_core::fighters::native_states::work_ids::FIGHTER_INSTANCE_WORK_ID_FLOAT_DAMAGE_REACTION_FRAME,
        )
    });
    (guard, reaction)
}

/// Reads only native status, work flags, and passive transition terms.
///
/// # Safety
/// `object` must remain a valid fighter module accessor for these reads.
pub(super) unsafe fn assess_tech(
    reads: &super::frame::FrameReads,
    object: *mut game::Object,
    enabled: bool,
    horizon: f32,
    input_delay: f32,
    stopped: bool,
    body: Body,
    history: &mut kirby_assist_core::shared::survival::tech_prediction::FloorMotionHistory,
) -> TechAssessment {
    // An interrupted forecast cannot contribute acceleration to a later hit.
    let mut previous = core::mem::take(history);
    let status = reads.status_kind(object);
    let situation = reads.situation_kind(object);
    if !enabled {
        return TechAssessment {
            status,
            situation,
            contact_in: None,
            remaining_stop: 0,
            #[cfg(test)]
            reason: "auto_tech_disabled",
        };
    }

    if !kirby_assist_core::shared::survival::tech_prediction::is_tech_status(status) {
        return TechAssessment {
            status,
            situation,
            contact_in: None,
            remaining_stop: 0,
            #[cfg(test)]
            reason: "not_tech_status",
        };
    }

    // A collision forecast alone cannot make Guard safe during native air escape.
    if game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::CONT_ESCAPE_AIR,
    ) {
        return TechAssessment {
            status,
            situation,
            contact_in: None,
            remaining_stop: 0,
            #[cfg(test)]
            reason: "air_escape_enabled",
        };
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
    let remaining_stop = if stopped && game::is_damage_stop(object) {
        game::hitstop_remaining(object)
    } else {
        0
    };
    if (kirby_assist_core::fighters::native_states::status::PASSIVE
        ..=kirby_assist_core::fighters::native_states::status::PASSIVE_CEIL)
        .contains(&status)
    {
        return TechAssessment {
            status,
            situation,
            contact_in: None,
            remaining_stop,
            #[cfg(test)]
            reason: "tech_status_observed",
        };
    }
    if status == kirby_assist_core::fighters::native_states::status::CATCHED_GANON {
        let contact_in = if situation == kirby_assist_core::fighters::native_states::situation::GROUND
            && !stopped
            && game::is_link(object, 0)
        {
            u32::try_from(game::link_node_object_id(object, 0))
                .ok()
                .filter(|id| {
                    *id >> 28 == 0 && *id != game::battle_object_id(object) && game::is_active(*id)
                })
                .and_then(|id| {
                    let captor = game::module_accessor(id);
                    if !game::object_pointer_aligned(captor)
                        || game::battle_object_id(captor) != id
                        || reads.situation_kind(captor)
                            != kirby_assist_core::fighters::native_states::situation::GROUND
                        || reads.is_stop(captor)
                    {
                        return None;
                    }
                    grounded_ganon_contact_in(
                        status,
                        game::fighter_kind(id),
                        reads.status_kind(captor),
                        reads.motion_frame(captor),
                        reads.motion_rate(captor),
                    )
                })
        } else {
            None
        };
        return TechAssessment {
            status,
            situation,
            contact_in,
            remaining_stop,
            #[cfg(test)]
            reason: if contact_in.is_some() {
                "grounded_ganon_capture"
            } else {
                "unverified_ganon_capture"
            },
        };
    }
    if status == kirby_assist_core::fighters::native_states::status::CATCHED_AIR_END_GANON
        && grounded_ganon_release(status, game::previous_status(object, 0))
    {
        let contact_in = (situation == kirby_assist_core::fighters::native_states::situation::GROUND
            && floor_enabled
            && !passive_disabled
            && !stopped)
            .then_some(0.0);
        return TechAssessment {
            status,
            situation,
            contact_in,
            remaining_stop,
            #[cfg(test)]
            reason: "grounded_ganon_release",
        };
    }
    let wall_enabled = game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::PASSIVE_WALL,
    );
    let ceiling_enabled = game::transition_enabled(
        object,
        kirby_assist_core::fighters::native_states::transition_terms::PASSIVE_CEIL,
    );
    let native_contact = kirby_assist_core::shared::survival::tech_input::native_contact_due(
        status,
        situation,
        passive_disabled,
        floor_enabled,
        wall_enabled,
        ceiling_enabled,
    );
    if native_contact {
        return TechAssessment {
            status,
            situation,
            contact_in: Some(0.0),
            remaining_stop,
            #[cfg(test)]
            reason: "native_tech_contact",
        };
    }
    let gate = tech_gate_with_floor(status, situation, passive_disabled, stopped, floor_enabled);
    let late_hitstop = gate == TechGate::Hitstop
        && late_damage_stop_prediction(remaining_stop, input_delay);
    if !matches!(gate, TechGate::Predict) && !late_hitstop {
        return TechAssessment {
            status,
            situation,
            contact_in: None,
            remaining_stop,
            #[cfg(test)]
            reason: gate.label(),
        };
    }
    let x = reads.pos_x(object);
    let y = reads.pos_y(object);
    let current_velocity = [reads.speed_x(object), reads.speed_y(object)];
    let reserved_velocity = (stopped
        && remaining_stop > 0
        && kirby_assist_core::shared::survival::tech_prediction::is_tumble_status(status))
    .then(|| reads.damage_launch(object));
    let native_motion = NativeTechMotion {
        position: [x, y],
        current_velocity,
        reserved_velocity,
        remaining_stop,
        surfaces_enabled: [floor_enabled, wall_enabled, ceiling_enabled],
    };
    let acceleration = if floor_enabled && !stopped && current_velocity[1] < 0. {
        let acceleration = previous.sample(kirby_assist_core::shared::survival::tech_prediction::FloorMotionSample {
            object: game::battle_object_id(object),
            status,
            motion: reads.motion_kind(object),
            frame: reads.motion_frame(object),
            rate: reads.motion_rate(object),
            vy: current_velocity[1],
        });
        *history = previous;
        acceleration
    } else {
        0.
    };
    let contact_in = native_motion.predicted_contact(horizon, body.scaled(reads.scale(object)), acceleration, |probe| {
        let origin = game::Vector2 { x: probe.origin[0], y: probe.origin[1] };
        let delta = game::Vector2 { x: probe.delta[0], y: probe.delta[1] };
        game::ray_check(object, &origin, &delta, probe.passable) != 0
    });
    #[cfg(test)]
    let reason = if contact_in.is_some() {
        "collision_predicted"
    } else {
        gate.label()
    };
    TechAssessment {
        status,
        situation,
        contact_in,
        remaining_stop,
        #[cfg(test)]
        reason,
    }
}
