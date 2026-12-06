use super::*;

impl MenuSelection {
    pub fn menu_actions(&self) -> Vec<&'static str> {
        let mut actions = vec!["Return to page", "Back"];
        if self.appearance_page() {
            actions.extend(["Restore appearance defaults", "Save appearance"]);
        } else if self.editing_allowed() {
            if self.tuning_page {
                actions.extend(["Previous setting group", "Next setting group", "Restore selected setting", "Save fighter settings"]);
            } else if self.managing() {
                actions.extend(["Confirm selected item / erase character", "Insert character", "Save name", "Alphabet / term picker"]);
            } else if self.mode_rule_list {
                actions.extend(["Confirm focused item", "Manage focused rule", "Add rule"]);
            } else if self.recipe_editing {
                actions.extend(["Manage recipe", "Test / stop sequence", "Save sequence", "Previous step", "Next step", "Step tools"]);
                if self.mode_editor_origin.is_some() {
                    actions.extend(["Previous rule", "Next rule"]);
                }
            } else if self.row.slot().is_some() {
                actions.extend(["Edit sequence", "Manage recipe", "Test / stop sequence", "Save sequence"]);
            } else if Self::mode_trigger(self.row).is_some() {
                actions.push("Open rule list");
            }
        }
        actions
    }

    pub(super) fn page_cycle_input(&mut self, s: &Sample) -> Option<u32> {
        if !s.editing || s.toggled || s.buttons & MAPPER_L == 0 || s.buttons & MAPPER_ZL == 0 {
            return None;
        }
        if s.pressed & MAPPER_ZL != 0 {
            let current = if self.training_category < Self::TRAINING_CATEGORIES.len() as u8 {
                self.training_category
            } else if self.tuning_page { 3 } else if self.modes_menu { 2 } else if self.button_menu { 1 } else { 0 };
            let next = cycle(current as usize, Self::TRAINING_CATEGORIES.len(), true) as u8;
            self.menu_action_cursor = None;
            self.set_training_category(self.allowed_category(next, true, s.allow_editing));
        }
        self.pad_quarantine |= MAPPER_ZL;
        Some(s.consume(MAPPER_L | MAPPER_ZL))
    }

    pub(super) fn menu_actions_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        if !self.unified && s.pressed & MAPPER_ZR != 0 {
            self.menu_action_cursor = self.menu_action_cursor.is_none().then_some(0);
            self.hold.reset();
            self.content_changed();
        } else if let Some(cursor) = self.menu_action_cursor {
            let actions = self.menu_actions();
            let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeat) {
                self.menu_action_cursor = Some(cycle(cursor, actions.len(), s.pad == DPAD_DOWN));
                self.content_changed();
            } else if s.pad == 0 && s.pressed & MENU_STICK_CLICK != 0 {
                self.menu_action_cursor = None;
                self.activate_menu_action(presets, s, actions[cursor.min(actions.len() - 1)]);
                self.content_changed();
            }
        } else {
            return None;
        }
        self.pad_quarantine |= s.pad | (s.buttons & (MENU_STICK_CLICK | MAPPER_ZR));
        Some(s.consume(MAPPER_L | MAPPER_ZR))
    }

    pub(super) fn navigation_command_input(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
    ) -> Option<u32> {
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        let command = s.pressed & EDITOR_OWNED_BUTTONS;
        let held_commands = s.buttons & EDITOR_OWNED_BUTTONS;
        let select = s.pressed & MENU_STICK_CLICK != 0 && s.pad == 0;
        if command != 0
            && (s.pad != 0
                || held_commands.count_ones() > 1 && held_commands != (MAPPER_ZL | MAPPER_ZR))
        {
            self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        let action = if command & MAPPER_B != 0 {
            Some("Back")
        } else if self.training_tab_focus {
            if select {
                self.training_tab_focus = false;
                self.content_changed();
            }
            None
        } else if self.appearance_page() {
            if command & MAPPER_Y != 0 {
                Some("Save appearance")
            } else if command & MAPPER_X != 0 {
                Some("Restore appearance defaults")
            } else if select && self.appearance_row >= 12 {
                self.appearance_input(MAPPER_L | MAPPER_A, MAPPER_A, 0);
                None
            } else {
                None
            }
        } else if self.tuning_page {
            if command & MAPPER_Y != 0 {
                Some("Save fighter settings")
            } else if command & MAPPER_X != 0 {
                Some("Restore selected setting")
            } else if command & MAPPER_ZL != 0 {
                Some("Previous setting group")
            } else if command & MAPPER_ZR != 0 {
                Some("Next setting group")
            } else if select && crate::fighters::fighter_tuning::Tuning::is_bool(self.tuning_row) {
                let enabled = self.tuning.0[self.tuning_row]
                    .unwrap_or(self.tuning_values[self.tuning_row])
                    == 1.0;
                self.adjust_tuning(!enabled);
                self.changed();
                None
            } else {
                None
            }
        } else if self.managing() {
            if select {
                let mut confirm = *s;
                confirm.buttons = MAPPER_L | MAPPER_A;
                confirm.pressed = MAPPER_A;
                self.manage_page_input(presets, &confirm);
            } else {
                self.manage_page_input(presets, s);
            }
            self.pad_quarantine |=
                s.buttons & (EDITOR_OWNED_BUTTONS | MENU_STICK_CLICK | MAPPER_DPAD_BUTTONS);
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        } else if self
            .editor
            .as_ref()
            .is_some_and(|editor| editor.command_active())
        {
            if command & (MAPPER_X | MAPPER_Y) != 0 {
                self.close_editor_commands();
                let action = if command & MAPPER_Y != 0 {
                    "Save sequence"
                } else {
                    "Test / stop sequence"
                };
                self.activate_menu_action(presets, s, action);
                self.content_changed();
            } else if select {
                let mut confirm = *s;
                confirm.buttons = MAPPER_L | MAPPER_A;
                confirm.pressed = MAPPER_A;
                self.editor_command_input(presets, &confirm);
            } else {
                self.editor_command_input(presets, s);
            }
            self.pad_quarantine |=
                s.buttons & (EDITOR_OWNED_BUTTONS | MENU_STICK_CLICK | MAPPER_DPAD_BUTTONS);
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        } else if self.mode_rule_list {
            if command & MAPPER_X != 0 {
                self.mode_list_input(presets, MAPPER_X, MAPPER_X);
                self.content_changed();
                None
            } else if select {
                Some("Confirm focused item")
            } else if command & MAPPER_A != 0 {
                Some("Manage focused rule")
            } else {
                None
            }
        } else if self.recipe_editing {
            if command & MAPPER_Y != 0 {
                Some("Save sequence")
            } else if command & MAPPER_X != 0 {
                Some("Test / stop sequence")
            } else if command & MAPPER_A != 0 {
                Some("Manage recipe")
            } else if command & MAPPER_ZL != 0 && command & MAPPER_ZR != 0 {
                Some("Step tools")
            } else if command & MAPPER_ZL != 0 {
                Some("Previous step")
            } else if command & MAPPER_ZR != 0 {
                Some("Next step")
            } else if select {
                let picker = self.row.slot().is_some_and(|slot| {
                    self.editor.as_ref().is_some_and(|editor| {
                        editor.picker_field((slot as usize, self.choices[slot as usize]))
                    })
                });
                if picker {
                    let mut confirm = *s;
                    confirm.buttons = MAPPER_L | MAPPER_A;
                    confirm.pressed = MAPPER_A;
                    self.editor_command_input(presets, &confirm);
                    None
                } else {
                    Some("Change focused field")
                }
            } else {
                None
            }
        } else if command & (MAPPER_ZL | MAPPER_ZR) != 0 {
            let forward = command & MAPPER_ZR != 0;
            let category = if self.training_category < Self::TRAINING_CATEGORIES.len() as u8 {
                self.training_category
            } else if self.button_menu {
                1
            } else if self.modes_menu {
                2
            } else {
                0
            };
            let next = cycle(category as usize, Self::TRAINING_CATEGORIES.len(), forward) as u8;
            let next = self.allowed_category(next, forward, s.allow_editing);
            self.set_training_category(next);
            None
        } else if Self::page_link(self.row) && select {
            Some("Open selected page")
        } else if self.row.slot().is_some() && s.allow_editing {
            if command & MAPPER_A != 0 {
                Some("Manage recipe")
            } else if command & MAPPER_Y != 0 {
                Some("Save sequence")
            } else if command & MAPPER_X != 0 {
                Some("Test / stop sequence")
            } else if select {
                Some("Edit sequence")
            } else {
                None
            }
        } else if select && self.row.slot().is_none() {
            if Self::mode_trigger(self.row).is_some() && s.allow_editing {
                Some("Open rule list")
            } else {
                self.adjust_mode(true);
                self.changed();
                None
            }
        } else {
            None
        };
        if let Some(action) = action {
            self.activate_menu_action(presets, s, action);
            self.content_changed();
        }
        if select || command != 0 {
            self.pad_quarantine |= s.buttons & (EDITOR_OWNED_BUTTONS | MENU_STICK_CLICK);
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        None
    }

    #[cfg(test)]
    pub(in super::super) fn dispatch_test_command(
        &mut self,
        presets: &MenuPresets,
        label: &str,
        allow_editing: bool,
    ) -> u32 {
        self.input_with_editing(0, presets, allow_editing);
        self.training_tab_focus = false;
        let sample = Sample {
            buttons: MAPPER_L,
            pressed: 0,
            directions: MAPPER_DPAD_BUTTONS,
            pad: 0,
            quarantined: 0,
            toggled: false,
            editing: true,
            allow_editing,
            navigation: true,
        };
        self.activate_menu_action(presets, &sample, label);
        self.content_changed();
        sample.consume(MAPPER_L | EDITOR_OWNED_BUTTONS)
    }

    pub(super) fn activate_menu_action(&mut self, presets: &MenuPresets, s: &Sample, action: &str) {
        let mut command = *s;
        command.pad = 0;
        let button = match action {
            "Back" | "Manage recipe" => MAPPER_B,
            "Test / stop sequence" | "Restore selected setting" | "Insert character" => MAPPER_X,
            "Save sequence" | "Save fighter settings" | "Save name" => MAPPER_Y,
            "Previous step" => MAPPER_ZL,
            "Next step" => MAPPER_ZR,
            _ => MAPPER_A,
        };
        command.buttons = MAPPER_L | button;
        command.pressed = button;
        match action {
            "Return to page" => {}
            "Manage focused rule" => {
                self.mode_list_input(presets, MAPPER_Y, MAPPER_Y);
            }
            "Add rule" => {
                self.mode_list_input(presets, MAPPER_X, MAPPER_X);
            }
            "Confirm focused item" if self.mode_rule_list => {
                self.mode_list_input(presets, MAPPER_A, MAPPER_A);
            }
            "Confirm focused item" => {
                self.editor_command_input(presets, &command);
            }
            "Categories" => self.set_training_category(self.training_category),
            "Open selected page" => self.open_page(self.row),
            "Ledge page" => self.open_page(MenuRow::LedgePage),
            "Button bindings" => self.open_page(MenuRow::ButtonsPage),
            "Assist settings" => self.open_page(MenuRow::ModesPage),
            "Back"
                if self
                    .editor
                    .as_ref()
                    .is_some_and(|editor| editor.command_active()) =>
            {
                self.editor_command_input(presets, &command);
            }
            "Back" if self.managing() => {
                self.manage_page_input(presets, &command);
            }
            "Back" if self.mode_rule_list => {
                self.mode_list_input(presets, MAPPER_B, MAPPER_B);
            }
            "Back" if self.recipe_editing => {
                self.show_quick();
            }
            "Back" if self.lightweight => {
                self.open_page(MenuRow::LedgePage);
            }
            "Back" => self.set_training_category(self.training_category),
            "Restore appearance defaults" => {
                self.appearance = Appearance::default();
                self.appearance_status = Some("Defaults restored - select Save appearance".into());
            }
            "Save appearance" => self.appearance_save_requested = true,
            "Previous setting group" | "Next setting group" => {
                self.change_tuning_group(action == "Next setting group")
            }
            "Restore selected setting" | "Save fighter settings" => {
                self.tuning_input(&command);
            }
            "Edit sequence" => {
                if !self.recipe_editing {
                    self.quick_menu = false;
                    self.toggle_recipe_editor(presets);
                }
            }
            "Open rule list" => self.open_mode_list(presets, self.row),
            "Manage recipe" => {
                self.manage_page_input(presets, &command);
            }
            "Test / stop sequence" => {
                self.test_press(presets, &command);
            }
            "Save sequence" => {
                if !self.recipe_editing {
                    self.quick_menu = false;
                    if let Some(slot) = self.row.slot() {
                        self.open_editor(presets, slot);
                    }
                }
                if self.save_builtin_default(presets, &command).is_none() {
                    self.save_press(presets, &command);
                }
            }
            "Previous rule" | "Next rule" => {
                if let Some((row, _)) = self.mode_editor_origin {
                    self.open_mode_response(presets, row, Some(action == "Next rule"));
                }
            }
            "Change focused field" => {
                if let Some(slot) = self.row.slot() {
                    let key = (slot as usize, self.choices[slot as usize]);
                    if self
                        .editor
                        .as_mut()
                        .is_some_and(|editor| editor.adjust(key, true))
                    {
                        self.recipes_edited("Unsaved changes — select Save sequence");
                        self.changed();
                    }
                }
            }
            "Step tools" => {
                command.buttons = MAPPER_L | MAPPER_ZL | MAPPER_ZR;
                command.pressed = MAPPER_ZL | MAPPER_ZR;
                self.editor_command_input(presets, &command);
            }
            "Previous step" | "Next step" => {
                self.editor_command_input(presets, &command);
            }
            "Alphabet / term picker" => {
                command.buttons = MAPPER_L | MAPPER_ZL;
                command.pressed = MAPPER_ZL;
                self.manage_page_input(presets, &command);
            }
            "Confirm selected item / erase character" | "Insert character" | "Save name" => {
                self.manage_page_input(presets, &command);
            }
            _ => {}
        }
        self.pad_quarantine &= !(MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y);
    }
    /// Assist rule lists and their menu-action commands.
    pub(super) fn mode_rule_command_input(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
    ) -> Option<u32> {
        if !(s.editing && s.navigation && s.allow_editing && !s.toggled) {
            return None;
        }
        if self.mode_list_input(presets, s.buttons, s.pressed) {
            return Some(s.consume(MAPPER_L | s.quarantined | self.pad_quarantine));
        }
        None
    }
}
