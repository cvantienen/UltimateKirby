use super::*;

impl MenuSelection {
    /// Resolve the scene's layout (Training editor vs lightweight selector) on
    /// the first sample after entry or a scene change. Returns whether leaving
    /// Training cancels tools that were still open.
    pub(super) fn sync_scene(&mut self, presets: &MenuPresets, allow_editing: bool) -> bool {
        if self.unified {
            let starting_match = std::mem::take(&mut self.match_visibility_pending);
            // Button recipes are battle actions, not Training-only previews.
            let cancel = !allow_editing
                && (self.preview_slot.is_some_and(|slot| !slot.is_button())
                    || self.recipe_editing
                    || self.tuning_page
                    || self.mode_editor_origin.is_some()
                    || self.managing()
                    || self.editor.as_ref().is_some_and(|e| e.command_active()));
            if cancel {
                self.change_layout(presets, false);
            }
            self.lightweight = false;
            if starting_match {
                self.menu_hidden = true;
            }
            return cancel;
        }
        // Battle entry can reuse a selector prepared during the intro/results.
        // Resolve its default from the actual scene, even if layout did not change.
        let starting_match = std::mem::take(&mut self.match_visibility_pending);
        if starting_match {
            self.menu_hidden = allow_editing;
            self.lightweight_initialized = !allow_editing;
        }
        let cancel_editor = !allow_editing && !self.lightweight && self.training_tools_open();
        let layout_changed = self.lightweight != !allow_editing;
        if layout_changed {
            self.change_layout(presets, allow_editing);
        } else if starting_match && self.lightweight {
            self.open_page(MenuRow::LedgePage);
        }
        cancel_editor
    }
    /// Determines whether the `training_tools_open` condition holds.
    pub(super) fn training_tools_open(&self) -> bool {
        self.preview_slot.is_some()
            || self.held_binding.is_some()
            || self.recipe_editing
            || self.tuning_page
            || self.mode_editor_origin.is_some()
            || self.managing()
            || self.editor.as_ref().is_some_and(|e| e.command_active())
    }
    /// Updates the `change_layout` state using the supplied inputs.
    pub(super) fn change_layout(&mut self, presets: &MenuPresets, allow_editing: bool) {
        self.lightweight = !allow_editing;
        if self.lightweight {
            if !self.lightweight_initialized {
                self.menu_hidden = false;
                self.lightweight_initialized = true;
            }
            let restored = self.restore_mode_choices().is_some();
            self.mode_rule_list = false;
            self.mode_rule_cursor = 0;
            self.preview_slot = None;
            self.held_binding = None;
            self.recipe_editing = false;
            self.tuning_page = false;
            self.hold.reset();
            self.release_training_tools(presets);
            self.close_catalog();
            if restored {
                self.refresh_native_bindings(presets);
            }
        }
        if !self.menu_hidden {
            self.open_page(MenuRow::LedgePage);
        }
        self.view_changed();
    }
    /// Per-sample bookkeeping: clear one-shot outputs, take the button edges and
    /// split the directions this page owns from the ones gameplay keeps.
    pub(super) fn begin_sample(
        &mut self,
        presets: &MenuPresets,
        buttons: u32,
        allow_editing: bool,
        cancel_editor: bool,
    ) -> Sample {
        // Cancellation belongs to one mapper sample, not a later observer.
        self.cancel_pending = cancel_editor;
        self.toggle_mash = false;
        self.clear_requests();
        self.button_latch &= self.binding_layout.binding_ownership(self.binding_physical);
        let previous = self.previous.unwrap_or(buttons);
        let mut pressed = buttons & !previous;
        if buttons & (MAPPER_L | MENU_STICK_CLICK) == MAPPER_L | MENU_STICK_CLICK
            && previous & (MAPPER_L | MENU_STICK_CLICK) != MAPPER_L | MENU_STICK_CLICK
        {
            pressed |= buttons & MAPPER_DPAD_BUTTONS;
        }
        self.previous = Some(buttons);
        self.tuning_group_direction &= buttons;
        if self.rule_binding_stamp != Some(self.recipe_revision) {
            self.refresh_rule_bindings(presets, buttons);
            self.rule_binding_stamp = Some(self.recipe_revision);
        }
        let navigation = self.menu_navigation();
        let directions = if navigation { MAPPER_DPAD_BUTTONS } else { 0 };
        let quarantined = self.pad_quarantine;
        self.pad_quarantine &= self.binding_layout.binding_ownership(self.binding_physical);
        Sample {
            buttons,
            pressed,
            directions,
            pad: buttons & directions,
            quarantined,
            toggled: menu_toggle_pressed(buttons, pressed),
            editing: false,
            allow_editing,
            navigation,
        }
    }
    /// Minus toggles visibility without changing selection, modes, or active tools.
    pub(super) fn toggle_menu(&mut self) {
        if self.menu_hidden {
            if !self.training_categories_active
                && !self.quick_menu
                && !self.button_menu
                && !self.modes_menu
            {
                self.quick_menu = true;
                self.row = MenuRow::Neutral;
                if self.unified || self.browsing_without_fighter {
                    self.set_training_category(0);
                    self.quick_menu = true;
                    self.training_tab_focus = false;
                }
            }
            self.menu_hidden = false;
        } else {
            self.menu_hidden = true;
        }
        self.view_changed();
    }
}
