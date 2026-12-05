use super::*;

impl MenuSelection {
    pub(super) fn latched_toggle_active(&self, sources: u32, toggled: bool) -> bool {
        sources != 0 && toggled && !self.cancel_pending
    }
    pub(super) fn physical_hold_active(&self, sources: u32) -> bool {
        !self.cancel_pending
            && (!self.binding_starts_blocked || sources & (self.counter_sources | MAPPER_L) != 0)
            && (self.binding_physical
                & sources
                & !self
                    .binding_layout
                    .physical_buttons(self.button_latch | self.pad_quarantine))
                != 0
    }
    fn release_recipe_hold_if_interrupted(&mut self, physical: u32, exclusive: u32) {
        let hold_ended = self.held_binding.is_some_and(|slot| {
            physical & slot.button() == 0
                || physical & MAPPER_PLUS != 0
                || (!self.menu_navigation()
                    && (physical & self.ledge_assist_sources != 0
                        || (physical & exclusive).count_ones() != 1))
        });
        if hold_ended {
            self.changed();
        }
    }

    /// Observe hold release before toggles, refresh roles after toggles, then
    /// consider recipe starts. Unavailable held keys must release before rearming.
    pub(in super::super) fn process_bindings(
        &mut self,
        p: &MenuPresets,
        buttons: u32,
        pressed: u32,
        available: bool,
        quarantined: u32,
    ) -> u32 {
        let physical = self.binding_physical;
        let exclusive = MAPPER_X | MAPPER_Y | MAPPER_DPAD_BUTTONS | self.binding_sources;
        self.release_recipe_hold_if_interrupted(physical, exclusive);
        self.activate_rule_toggles_on_clean_press(buttons, pressed, available, quarantined);
        self.activate_builtin_toggles_on_physical_press(available, quarantined);
        self.refresh_native_bindings(p);
        let sequences =
            self.activate_recipes_on_clean_physical_press(p, available, quarantined, exclusive);
        if !available {
            self.binding_ready &= !(physical & BUTTON_MASK);
            return self.builtin_consumed;
        }
        self.rule_button_mask | sequences | self.builtin_consumed
    }
    pub(super) fn activate_builtin_toggles_on_physical_press(
        &mut self,
        available: bool,
        quarantined: u32,
    ) {
        let source = self.binding_physical;
        let source_pressed = self.binding_pressed;
        let swap_sources = self.l_swap_sources;
        let counter_sources = self.counter_toggle_sources;
        let eligible = available
            && !self.binding_starts_blocked
            && !self.cancel_pending
            && (self.menu_hidden || self.unified && !self.lightweight_navigation())
            && (self.unified || !self.recipe_editing && !self.managing() && !self.tuning_page)
            && source & (MAPPER_MINUS | MAPPER_PLUS | self.ledge_assist_sources) == 0
            && (source & BUTTON_MASK).count_ones() == 1;
        let clean_toggle_press = |sources: u32| {
            eligible && sources & source_pressed != 0 && sources & source & !quarantined != 0
        };
        let swap_eligible = available
            && !self.cancel_pending
            && (self.menu_hidden || self.lightweight || self.unified)
            && (!(self.lightweight || self.unified) || !self.lightweight_navigation())
            && (self.unified || !self.recipe_editing && !self.managing() && !self.tuning_page)
            && source & (MAPPER_MINUS | MAPPER_PLUS) == 0
            && (source & BUTTON_MASK).count_ones() == 1;
        if swap_eligible
            && swap_sources
                & source_pressed
                & source
                & !self.binding_layout.physical_buttons(quarantined)
                != 0
        {
            self.cancel_pending |= self.preview_slot.is_some()
                || self.held_binding.is_some()
                || source & MAPPER_L != 0;
            self.content_changed();
            self.preview_slot = None;
            self.held_binding = None;
            self.l_spacing_selected = !self.l_spacing_selected;
            self.binding_roles_stamp = None;
        }
        if clean_toggle_press(counter_sources) {
            self.counter_toggled = !self.counter_toggled;
        }
    }
    /// Explicitly assigned rule buttons toggle their reaction group on a clean press.
    pub(super) fn activate_rule_toggles_on_clean_press(
        &mut self,
        buttons: u32,
        pressed: u32,
        available: bool,
        quarantined: u32,
    ) {
        if self.rule_button_mask == 0 {
            return;
        }
        let armed = available
            && !self.binding_starts_blocked
            && buttons & (MAPPER_L | MAPPER_MINUS | MAPPER_PLUS) == 0
            && (buttons & BUTTON_MASK).count_ones() == 1;
        if !armed {
            return;
        }
        for control in crate::policies::reaction_rules::Control::ALL
            .into_iter()
            .skip(1)
        {
            let button = control.button();
            if self.rule_button_mask & button != 0
                && self.trigger_ready & button != 0
                && quarantined & button == 0
                && pressed & button != 0
            {
                self.changed();
                self.rule_toggles ^= control.bit();
                self.button_latch |= button;
            }
        }
    }
    /// Own every button bound to a literal recipe and start the one pressed
    /// cleanly. Returns the owned logical buttons.
    pub(super) fn activate_recipes_on_clean_physical_press(
        &mut self,
        p: &MenuPresets,
        available: bool,
        quarantined: u32,
        exclusive: u32,
    ) -> u32 {
        let physical = self.binding_physical;
        let layout = self.binding_layout;
        let physical_quarantine = layout.physical_buttons(quarantined);
        let can_start = available
            && !self.binding_starts_blocked
            && !self.lightweight_navigation()
            && physical & (MAPPER_MINUS | MAPPER_PLUS) == 0
            && physical & (MAPPER_L | self.counter_sources | self.ledge_assist_sources) == 0
            && (physical & exclusive).count_ones() == 1;
        let mut bound = 0;
        for slot in PresetSlot::BUTTONS {
            let button = slot.button();
            if self.preview_slot == Some(slot) {
                bound |= layout.binding_ownership(button);
                continue;
            }
            if self.binding_safety_jump && self.single_jump_sources & button != 0 {
                bound |= layout.binding_ownership(button);
                continue; // Safety routes this literal one-frame jump as input, not a tape.
            }
            if self.rule_button_mask & button != 0 {
                continue;
            }
            // Identity-only checks: never copy/format a full recipe per poll.
            if !matches!(self.selected_builtin(p, slot), Some(None)) {
                continue;
            }
            bound |= layout.binding_ownership(button);
            if can_start
                && self.binding_ready & button != 0
                && physical_quarantine & button == 0
                && physical & button != 0
                && self.binding_pressed & button != 0
            {
                self.start_recipe_binding(p, slot);
            }
        }
        bound
    }
    /// Starts the binding.
    pub(super) fn start_recipe_binding(&mut self, p: &MenuPresets, slot: PresetSlot) {
        self.changed();
        self.preview_slot = Some(slot);
        self.button_latch |= self.binding_layout.binding_ownership(slot.button());
        let key = (slot as usize, self.choices[slot as usize]);
        let hold = self
            .editor
            .as_ref()
            .and_then(|e| e.while_held(key))
            .unwrap_or_else(|| {
                self.source(p, slot, key.1)
                    .is_some_and(|s| s.sequence().while_held)
            });
        if hold {
            self.held_binding = Some(slot);
        }
    }
}
