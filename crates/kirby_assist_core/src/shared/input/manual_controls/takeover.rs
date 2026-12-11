/// Constant-size physical-input history for explicit sequence handback.
#[derive(Clone, Copy, Default)]
pub struct ManualTakeover {
    previous: Option<(u32, [f32; 4])>,
    epoch: u64,
    action_epoch: u64,
}
impl ManualTakeover {
    /// Constructs a new value with the type’s initial state.
    pub const fn new() -> Self {
        Self {
            previous: None,
            epoch: 0,
            action_epoch: 0,
        }
    }
    /// Returns the current session epoch.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
    /// Returns the requested stick direction.
    pub fn stick(&self) -> [f32; 2] {
        self.previous
            .map_or([0.; 2], |(_, axes)| [axes[0], axes[1]])
    }
    /// Physical gameplay-button/C-stick edges, separate from movement intent.
    /// Committed automation reads the owner's frozen policy snapshot.
    pub fn action_epoch(&self) -> u64 {
        self.action_epoch
    }
    /// Checks whether shield input is currently held.
    pub fn shield_held(&self) -> bool {
        self.previous
            .is_some_and(|(buttons, _)| buttons & crate::shared::native_input::MAPPER_ZR != 0)
    }
    /// Native WAIT can lag a fresh run input. Stationary assists must inspect
    /// the physical stick too; an existing shield still permits OOS actions.
    pub fn stationary_assist(&self, status: i32) -> bool {
        use crate::shared::native_input::*;
        self.previous.is_some_and(|(buttons, axes)| {
            if !axes.iter().all(|v| v.is_finite())
                || buttons & (MAPPER_A | MAPPER_B | MAPPER_R) != 0
                || axes[2].abs() > 0.2
                || axes[3].abs() > 0.2
            {
                return false;
            }
            let cap = if matches!(
                status,
                crate::fighters::native_states::GUARD_ON | crate::fighters::native_states::GUARD
            ) && buttons & MAPPER_ZR != 0
            {
                0.7
            } else {
                0.2
            };
            axes[0].abs() <= cap && axes[1].abs() <= cap
        })
    }
    /// Grounded offense may use a held horizontal walk/run input. Native or
    /// freshly pressed shield keeps the stricter tilt/roll gate; manual attacks,
    /// C-stick, and strong vertical jump/drop intent keep player priority.
    pub fn grounded_grab_assist(&self, status: i32) -> bool {
        use crate::shared::native_input::*;
        self.previous.is_some_and(|(buttons, axes)| {
            if buttons & MAPPER_ZR != 0
                || matches!(
                    status,
                    crate::fighters::native_states::GUARD_ON
                        ..=crate::fighters::native_states::GUARD_DAMAGE
                )
            {
                return self.stationary_assist(status);
            }
            axes.iter().all(|v| v.is_finite())
                && axes[1].abs() <= 0.7
                && axes[2].abs() <= 0.2
                && axes[3].abs() <= 0.2
                && buttons & (MAPPER_A | MAPPER_B | MAPPER_R) == 0
        })
    }
    /// Updates the toggle state from the current button sample and match state.
    pub fn sample(&mut self, buttons: u32, sticks: [f32; 4]) {
        use crate::shared::native_input::*;
        let mask = MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y | MAPPER_R | MAPPER_ZR | MAPPER_ZL;
        let axis_changed = |(new, old): (&f32, &f32)| {
            new.is_finite()
                && old.is_finite()
                && ((new.abs() > 0.25) != (old.abs() > 0.25) || (*new - *old).abs() > 0.2)
        };
        if let Some((old_buttons, old)) = self.previous {
            let pressed = buttons & !old_buttons & mask != 0;
            let moved = sticks.iter().zip(&old).any(axis_changed);
            if pressed || moved {
                self.epoch = self.epoch.wrapping_add(1);
            }
            let cstick_moved = sticks[2..].iter().zip(&old[2..]).any(axis_changed);
            if pressed || cstick_moved {
                self.action_epoch = self.action_epoch.wrapping_add(1);
            }
        }
        self.previous = Some((buttons, sticks));
    }
}
