use super::*;

impl MenuSelection {
    /// `None` when the selected choice is unavailable, `Some(None)` for a recipe.
    pub(super) fn selected_builtin(
        &self,
        p: &MenuPresets,
        slot: PresetSlot,
    ) -> Option<Option<Builtin>> {
        self.source(p, slot, self.choices[slot as usize])
            .map(|source| source.builtin())
    }
    /// Updates the `refresh_native_bindings` state using the supplied inputs.
    pub fn refresh_native_bindings(&mut self, p: &MenuPresets) {
        let layout = self.binding_layout;
        let stamp = (
            layout,
            self.choices,
            self.recipe_revision,
            self.rule_button_mask,
            self.binding_safety_jump,
        );
        if self.binding_roles_stamp == Some(stamp) {
            return;
        }
        self.binding_roles_stamp = Some(stamp);
        #[cfg(test)]
        {
            self.binding_roles_rebuilds += 1;
        }
        self.ledge_assist_sources = 0;
        self.turbo_sources = 0;
        self.trump_sources = 0;
        self.l_swap_sources = 0;
        self.counter_sources = 0;
        self.counter_toggle_sources = 0;
        self.builtin_consumed = 0;
        self.binding_sources = 0;
        self.single_jump_sources = 0;
        self.builtin_consumed = layout.binding_ownership(MAPPER_L);
        if !self.l_spacing_selected {
            self.ledge_assist_sources = MAPPER_L;
        }
        for slot in PresetSlot::BUTTONS {
            let button = slot.button();
            if self.rule_button_mask & button != 0 {
                continue;
            }
            let Some(kind) = self.selected_builtin(p, slot) else {
                continue;
            };
            let sources = match kind {
                Some(Builtin::Normal) => continue,
                Some(Builtin::LedgeAssist) => &mut self.ledge_assist_sources,
                Some(Builtin::TurboTeabag) => &mut self.turbo_sources,
                Some(Builtin::LedgeTrump) => &mut self.trump_sources,
                Some(Builtin::LModeSwap) => &mut self.l_swap_sources,
                Some(Builtin::Counter) => &mut self.counter_sources,
                Some(Builtin::CounterToggle) => &mut self.counter_toggle_sources,
                None => {
                    self.binding_sources |= button;
                    // Only inspect literal jump tapes when recovering from damage;
                    // ordinary gameplay needs only the existing binding identity.
                    if self.binding_safety_jump
                        && self
                            .source(p, slot, self.choices[slot as usize])
                            .is_some_and(|s| is_single_jump_tape(&s.sequence()))
                    {
                        self.single_jump_sources |= button;
                        self.builtin_consumed |= layout.binding_ownership(button);
                    }
                    continue;
                }
            };
            *sources |= button;
            self.binding_sources |= button;
            self.builtin_consumed |= layout.binding_ownership(button);
        }
    }
    /// Canonical inputs for existing helpers only. Physical game inputs are
    /// untouched until the final overlay consumes the chosen binding source.
    pub fn native_buttons(&self, buttons: u32) -> u32 {
        let mut result = buttons
            & !(MAPPER_X
                | MAPPER_L
                | TURBO_TRIGGER
                | self
                    .binding_layout
                    .binding_ownership(self.binding_sources | MAPPER_L));
        if self.binding_layout == ControlLayout::Brother {
            result |= self.binding_physical & MAPPER_B;
        }
        result |= buttons & self.rule_button_mask;
        let reserved = if self.menu_hidden || self.unified && !self.lightweight_navigation() {
            0
        } else {
            (if !self.lightweight || self.lightweight_navigation() {
                MENU_STICK_CLICK
            } else {
                0
            }) | if !self.lightweight {
                MENU_L3 | MAPPER_DPAD_BUTTONS
            } else if self.lightweight_navigation() {
                MAPPER_DPAD_BUTTONS
            } else {
                0
            }
        };
        let latched = self
            .binding_layout
            .physical_buttons(self.button_latch | self.pad_quarantine);
        let safety_jumps = if self.binding_safety_jump {
            self.single_jump_sources
        } else {
            0
        };
        // The source always comes from the captured PHYSICAL trace. Using an
        // already-routed logical button here can remap it a second time.
        for (dest, sources, blocked) in [
            (MAPPER_X, safety_jumps, reserved | latched),
            (MAPPER_L, self.ledge_assist_sources, reserved),
            (TURBO_TRIGGER, self.turbo_sources, reserved | latched),
        ] {
            if dest == MAPPER_L && self.l_spacing_selected {
                continue;
            }
            if self.binding_physical & sources & !blocked != 0 {
                result |= dest;
            }
        }
        result
    }
}
