//! Fighter-specific sequences and explicitly assigned reaction toggle groups.
use super::*;

#[path = "bindings/activation.rs"]
mod activation;
#[path = "bindings/physical_input.rs"]
mod physical_input;
#[path = "bindings/roles.rs"]
mod roles;

use crate::config::button_bindings::Builtin;
use crate::manual_controls::TURBO_TRIGGER;
use crate::sequence_config::{Action, Sequence};
use crate::shared::native_input::ControlLayout;
use crate::shared::native_input::MAPPER_STICK_CLICKS;
use crate::shared::native_input::SEQUENCE_JUMP_BUTTONS;

/// `BUTTON_MASK` is a configuration value used by the Smash runtime.
pub const BUTTON_MASK: u32 = MAPPER_X | MAPPER_Y | MAPPER_DPAD_BUTTONS | MAPPER_STICK_CLICKS;

/// A literal one-frame jump input. Damage/tech safety routes it as input
/// instead of replacing the safety owner with a tape.
fn is_single_jump_tape(s: &Sequence) -> bool {
    s.start_delay == 0
        && !s.ground_only
        && !s.while_held
        && !s.reaction.active()
        && matches!(
            s.actions(),
            [Action::Input { buttons, stick, frames: 1, .. }]
                if *buttons != 0
                    && *buttons & !SEQUENCE_JUMP_BUTTONS == 0
                    && *stick == [0.; 2]
        )
}

impl MenuSelection {
    /// Determines whether the `ledge_mode` condition holds.
    pub fn ledge_mode(&self) -> bool {
        self.auto_ledge
    }
    /// Determines whether the `ledge_trump_held` condition holds.
    pub fn ledge_trump_held(&self) -> bool {
        self.physical_hold_active(self.trump_sources)
    }
    /// The selected L mode runs only during a physical L hold in gameplay.
    pub fn auto_spacing_held(&self) -> bool {
        self.l_spacing_selected && self.physical_hold_active(MAPPER_L) && !self.counter_held()
    }
    pub fn l_spacing_selected(&self) -> bool {
        self.l_spacing_selected
    }
    pub fn defensive_owner(&self) -> Option<crate::shared::controller::action_owner::Owner> {
        if self.physical_hold_active(self.counter_sources)
            || self.latched_toggle_active(self.counter_toggle_sources, self.counter_toggled)
        {
            Some(crate::shared::controller::action_owner::Owner::Counter)
        } else {
            None
        }
    }
    pub fn counter_held(&self) -> bool {
        self.defensive_owner() == Some(crate::shared::controller::action_owner::Owner::Counter)
    }
}

impl MenuSelection {
    /// Existing owners finish before another button can start a sequence.
    /// Still observe releases and menu controls; never queue a held button.
    pub fn block_binding_starts(&mut self, blocked: bool) {
        self.binding_starts_blocked = blocked;
        self.binding_safety_jump = false;
    }
    /// Ordinary jump inputs must remain bufferable during damage/tech safety.
    /// Other custom tapes remain blocked and cannot replace that safety owner.
    pub fn preserve_safety_jump(&mut self, enabled: bool) {
        self.binding_safety_jump = enabled;
    }
    /// Physical binding keys remain physical even with the alternate layout.
    pub fn set_binding_input(&mut self, physical: u32, layout: ControlLayout) {
        self.binding_input = Some((physical, layout));
    }
    /// Actual manual gameplay roles after custom bindings. Automatic rule
    /// buttons are explicit commands to their own rule, not manual jump intent.
    pub fn manual_native_actions(&self, p: &MenuPresets) -> u32 {
        let mut actions = self
            .native_buttons(self.binding_layout.policy_buttons(self.binding_physical))
            & !self.rule_button_mask
            & (MAPPER_A | MAPPER_B | MAPPER_R | SEQUENCE_JUMP_BUTTONS);
        if self.binding_layout == ControlLayout::Default
            && self.binding_physical & MAPPER_X != 0
            && self.rule_button_mask & MAPPER_X == 0
            && self.selected_builtin(p, PresetSlot::X) == Some(Some(Builtin::Normal))
        {
            actions |= MAPPER_X;
        }
        if self.binding_layout == ControlLayout::Brother
            && self.binding_physical & (MAPPER_R | MAPPER_ZR) != 0
        {
            actions |= MAPPER_X;
        }
        actions
    }
}
