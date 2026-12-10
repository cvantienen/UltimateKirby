//! Cheap admission/observation gates. No scans, native writes or recovery waits.

/// Controllable grounded movement, ordinary landing, or native ready shield.
/// A cancel flag alone never admits a new punish during an attack or dodge.
pub fn automatic_start_status(status: i32) -> bool {
    matches!(
        status,
        crate::fighters::native_states::status::WAIT..=crate::fighters::native_states::status::TURN_RUN_BRAKE
            | crate::fighters::native_states::status::SQUAT..=crate::fighters::native_states::status::LANDING_LIGHT
            | crate::fighters::native_states::GUARD_ON
            | crate::fighters::native_states::GUARD
            | crate::fighters::native_states::status::OTTOTTO
            | crate::fighters::native_states::status::OTTOTTO_WAIT
    )
}
/// Determines whether the `automatic_start_allowed` condition holds.
/// Checks whether automatic start allowed.
pub fn automatic_start_allowed(status: i32, situation: i32, stopped: bool, linked: bool) -> bool {
    situation == crate::fighters::native_states::situation::GROUND
        && !stopped
        && !linked
        && automatic_start_status(status)
}
/// Grab attempts may be defended/punished. Pull/hold/pummel/throw and victims
/// already in capture are not ordinary automatic-punish targets.
pub fn automatic_target_available(status: i32) -> bool {
    status >= crate::fighters::native_states::status::WAIT
        && !crate::fighters::native_states::captured_or_scripted(status)
        && !matches!(status,crate::fighters::native_states::status::CATCH_PULL|crate::fighters::native_states::status::CATCH_DASH_PULL|crate::fighters::native_states::status::CATCH_WAIT..=crate::fighters::native_states::status::THROW|crate::fighters::native_states::status::CLIFF_CATCH_MOVE..=crate::fighters::native_states::status::CLIFF_JUMP3|crate::fighters::native_states::status::DEAD|crate::fighters::native_states::status::REBIRTH)
}
/// An existing authored sequence may keep reading its locked target through
/// ledge invulnerability; it cannot acquire or retarget an attack there.
pub fn automatic_follow_target_available(status: i32) -> bool {
    automatic_target_available(status)
        || (crate::fighters::native_states::status::CLIFF_CATCH_MOVE
            ..=crate::fighters::native_states::status::CLIFF_JUMP3)
            .contains(&status)
}
/// Determines whether the `automatic_up_b_status` condition holds.
/// Checks whether automatic up b status.
pub fn automatic_up_b_status(kind: i32, status: i32, _previous: i32) -> bool {
    crate::fighters::native_states::up_special_status(kind, status)
}

/// Passive receipt observation is grounded and cannot admit an attack. A dodge
/// cancel receipt belongs only to the already assisted own spot dodge.
pub fn automatic_up_b_receipt_status(status: i32, situation: i32, assisted_dodge: bool) -> bool {
    situation == crate::fighters::native_states::situation::GROUND
        && (automatic_start_status(status)
            || matches!(
                status,
                // Guard states: off means the character is not actively guarding. 
                // Guard damage indicates the character has been hit while guarding.
                crate::fighters::native_states::GUARD_OFF | crate::fighters::native_states::GUARD_DAMAGE
            )
            // Check for assisted dodge condition. 
            || assisted_dodge && status == crate::fighters::native_states::ESCAPE)
}

/// Runtime Smash data carried by `AutomaticObservationScope`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutomaticObservationScope {
    /// Runtime acquire value used by AutomaticObservationScope..
    pub acquire: bool,
    /// Runtime follow value used by AutomaticObservationScope..
    pub follow: bool,
}
impl AutomaticObservationScope {
    /// Constructs a new value with the type’s initial state.
    pub fn new(
        suspended: bool,
        status: i32,
        situation: i32,
        stopped: bool,
        linked: bool,
        assisted_dodge: bool,
        committed_sequence: bool,
    ) -> Self {
        if suspended || linked {
            return Self::default();
        }
        Self {
            acquire: automatic_start_allowed(status, situation, stopped, false),
            follow: assisted_dodge
                && situation == crate::fighters::native_states::situation::GROUND
                && status == crate::fighters::native_states::ESCAPE
                || committed_sequence
                    && automatic_target_available(status)
                    && !crate::shared::controller::action_owner::native_grab_active(status)
                    && !crate::policies::ledge_trap::sequence_interrupted(status)
                    && !matches!(
                        status,
                        crate::fighters::native_states::ESCAPE..=crate::fighters::native_states::ESCAPE_AIR_SLIDE
                            | crate::fighters::native_states::status::PASSIVE..=crate::fighters::native_states::status::PASSIVE_CEIL
                            | crate::fighters::native_states::status::DOWN_STAND..=crate::fighters::native_states::status::DOWN_STAND_ATTACK
                    ),
        }
    }
    /// Returns the `with_up_b_receipt` result.
    pub fn with_up_b_receipt(
        mut self,
        suspended: bool,
        linked: bool,
        receipt: bool,
        status: i32,
        situation: i32,
        assisted_dodge: bool,
    ) -> Self {
        if suspended || linked {
            return Self::default();
        }
        self.follow |= receipt && automatic_up_b_receipt_status(status, situation, assisted_dodge);
        self
    }
    /// Observes the targets.
    pub fn observe_targets(self) -> bool {
        self.acquire || self.follow
    }
}

/// Determines whether the `automatic_fighter_target_available` condition holds.
/// Checks whether automatic fighter target available.
pub fn automatic_fighter_target_available(kind: i32, status: i32) -> bool {
    automatic_target_available(status) && !crate::fighters::native_states::fighter_noncombat(kind, status)
}

#[cfg(test)]
#[path = "../../../../tests/unit/policy_reaction_scope.rs"]
mod tests;
