use super::*;

impl MenuSelection {
    /// Updates the `capture_binding_input` state using the supplied inputs.
    pub(in super::super) fn capture_binding_input(&mut self, buttons: u32, p: &MenuPresets) {
        let (physical, layout) = self
            .binding_input
            .take()
            .unwrap_or((buttons, ControlLayout::Default));
        self.binding_layout = layout;
        self.binding_physical = physical;
        self.binding_pressed = physical & !self.binding_previous.unwrap_or(physical);
        self.binding_previous = Some(physical);
        self.binding_ready |= !physical & BUTTON_MASK;
        self.refresh_native_bindings(p);
        if self.binding_starts_blocked {
            self.binding_ready &= !physical;
            // trigger_ready also owns the LOGICAL L destination. Clearing it
            // from physical held keys cancels L's own committed ledge sequence.
            // Only legacy rule-button starts use this extra rearm mask.
            self.trigger_ready &= !(layout.binding_ownership(physical) & self.rule_button_mask);
            let continuing_hop = if self.binding_safety_jump {
                self.single_jump_sources
            } else {
                0
            };
            self.button_latch |= layout.binding_ownership(
                physical & BUTTON_MASK & !continuing_hop & !self.counter_sources,
            );
        }
        if self.binding_safety_jump {
            self.button_latch &= !layout.binding_ownership(physical & self.single_jump_sources);
        }
    }
}
