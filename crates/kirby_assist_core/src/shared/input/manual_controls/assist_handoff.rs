//! Release-to-rearm for physical shield suppressed by an automatic punish.
//! No timers, allocations, native queries or changes to requested assist inputs.
use crate::policies::ledge_trap::NativeAttempt;
use crate::shared::native_input::ButtonTrace;
use crate::shared::observations::gameplay::GameplayContext;

/// Keep a released manual jump from racing a new grounded automatic input
/// while the native fighter has not acknowledged the queued jump yet.
#[derive(Default)]
pub struct ManualJumpFence {
    owner: Option<(u32, i32)>,
    held: bool,
    pending: bool,
    clock: NativeAttempt,
}
impl ManualJumpFence {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            owner: None,
            held: false,
            pending: false,
            clock: NativeAttempt::new(),
        }
    }
    /// Checks whether a pending operation is stored.
    pub fn pending(&self) -> bool {
        self.pending
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(&mut self, object: u32, kind: i32, held: bool, c: GameplayContext) -> bool {
        if self.owner != Some((object, kind)) {
            *self = Self::new();
            self.owner = Some((object, kind));
        }
        if !c.gameplay {
            *self = Self::new();
            return false;
        }
        if held && !self.held {
            self.pending = true;
            self.clock = NativeAttempt::new();
        }
        self.held = held;
        if self.pending {
            if c.status == crate::fighters::native_states::status::JUMP_SQUAT
                || c.situation == crate::fighters::native_states::situation::AIR
            {
                self.pending = false;
            } else {
                // A lag pause/duplicate mapper poll cannot spend this fence.
                // Invalid/skipped animation samples cannot prove jump expiry.
                self.clock.advance_pause(c, None, u16::MAX);
                if self.clock.elapsed() >= crate::policies::move_input::ACCEPTANCE_TIMEOUT {
                    self.pending = false;
                }
            }
        }
        held || self.pending
    }
}

/// Runtime Smash data carried by `AssistGuardHandoff`.
#[derive(Default)]
pub struct AssistGuardHandoff {
    blocked: u32,
    previous: Option<u32>,
    protected: u32,
}
impl AssistGuardHandoff {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            blocked: 0,
            previous: None,
            protected: 0,
        }
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(
        &mut self,
        active: bool,
        human: ButtonTrace,
        guards: u32,
        owned: u32,
        requested: u32,
    ) -> u32 {
        // A real release immediately rearms the physical button. A fresh press
        // is an intentional manual command, not an old hold to resurrect.
        let pressed = self.previous.map_or(0, |old| human.held & !old);
        self.previous = Some(human.held);
        self.blocked &= human.held & guards & !pressed;
        if !active {
            self.blocked |= self.protected & human.held & guards & !pressed;
        }
        // Only an actually SUPPRESSED human guard needs release-to-rearm.
        // Direct shield grab/Up-B explicitly keeps guard; quarantining that
        // unchanged hold after a failed request drops a perfectly valid shield.
        self.protected = if active {
            human.held & guards & owned & !requested & !pressed
        } else {
            0
        };
        self.blocked &= !(requested & guards);
        if active {
            self.blocked |= human.held & guards & owned & !requested & !pressed;
        }
        self.blocked
    }
}
#[cfg(test)]
include!("../../../../tests/unit/manual_controls_assist_handoff.rs");
