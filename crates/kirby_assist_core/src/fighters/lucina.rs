//! Lucina-specific down-special admission and confirmed counter aiming.
use crate::shared::observations::gameplay::ControllerOutput;

/// Reports the currently verified down-special counter adapter: Lucina only.
///
/// This is narrower than universal held shield/air-dodge defense. Adding a
/// fighter requires verified native readiness/startup/confirmation behavior and
/// focused regression cases, not merely adding its name to this predicate.
pub fn supports(kind: i32) -> bool {
    crate::shared::controller::fighter_capabilities::supports(
        kind,
        crate::shared::controller::fighter_capabilities::Capability::MeleeCounter,
    )
}

/// Movement may submit an input before its transition term is enabled;
/// native input handling still decides whether the special starts.
pub fn can_request(status: i32, situation: i32, transition_enabled: bool) -> bool {
    ready(status, situation)
        && (transition_enabled
            || crate::fighters::native_states::moving_down_special_input(status, situation)
            || situation == crate::fighters::native_states::situation::AIR
                && matches!(
                    status,
                    crate::fighters::native_states::status::JUMP
                        | crate::fighters::native_states::status::JUMP_AERIAL
                        | crate::fighters::native_states::status::FALL
                        | crate::fighters::native_states::status::FALL_AERIAL
                ))
}

/// `recovery_input` is admitted by the native airborne damage countdown, not a
/// permission to request specials from arbitrary interrupted states.
pub fn input_ready(status: i32, situation: i32, recovery_input: bool) -> bool {
    ready(status, situation)
        || recovery_input
            && crate::fighters::native_states::airborne_damage_input(status, situation, Some(0.0))
}

pub fn aim_confirmed(
    kind: i32,
    status: i32,
    motion: u64,
    enabled: bool,
    direction: f32,
) -> ControllerOutput {
    if !enabled
        || !supports(kind)
        || status != crate::fighters::native_states::status::SPECIAL_LW
        || !["special_lw", "special_air_lw"]
            .into_iter()
            .any(|name| motion == crate::shared::timing::motion_hash(name))
        || !direction.is_finite()
        || direction.abs() < 0.001
    {
        return ControllerOutput::NONE;
    }
    ControllerOutput {
        owned: crate::shared::native_input::MAPPER_LEFT_STICK_HORIZONTAL,
        stick: Some([direction.signum(), 0.]),
        ..ControllerOutput::NONE
    }
}

pub fn ready(status: i32, situation: i32) -> bool {
    matches!(
        situation,
        crate::fighters::native_states::situation::GROUND
            | crate::fighters::native_states::situation::AIR
    ) && !crate::fighters::native_states::sequence_interrupted(status)
        && !crate::shared::controller::action_owner::native_grab_active(status)
        && status != crate::fighters::native_states::status::SPECIAL_LW
}

