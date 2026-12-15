use super::*;

const PAGE_ACTIONS: [&str; MenuSelection::TRAINING_CATEGORIES.len()] = [
    "Go to Ledge",
    "Go to Buttons",
    "Go to Assistance",
    "Go to Fighter settings",
    "Go to Appearance",
    "Go to Battle logs",
];

const ASSIST_GROUPS: [(&str, MenuRow); 6] = [
    ("Jump to shield punishes", MenuRow::OutOfShield),
    ("Jump to defense", MenuRow::GrabDodge),
    ("Jump to ledge and spacing", MenuRow::AutoLedge),
    ("Jump to damage and escape", MenuRow::AutoTech),
    ("Jump to follow-ups", MenuRow::ComboAssist),
    ("Jump to movement", MenuRow::TiltTurn),
];

impl MenuSelection {
    fn assist_group_jumps(&self) -> impl Iterator<Item = (&'static str, MenuRow)> + '_ {
        let browsing = self.training_categories_active && self.training_category == 2
            && !self.training_tab_focus && !self.recipe_editing && !self.mode_rule_list && !self.managing();
        ASSIST_GROUPS.into_iter().filter(move |&(_, row)| browsing && row != self.row && self.row_visible(row))
    }

    pub fn menu_actions(&self) -> Vec<&'static str> {
        let mut actions = vec!["Return to page"];
        if self.managing() || self.recipe_editing || self.mode_rule_list {
            actions.push("Back");
        }
        if self.battle_logs_page() {
            self.append_page_actions(&mut actions);
            return actions;
        }
        if self.appearance_page() {
            actions.extend(["Restore appearance defaults", "Save appearance"]);
        } else if self.tuning_page {
            actions.extend(["Restore selected setting", "Save fighter settings"]);
        } else if self.editing_allowed() {
            if self.managing() {
                actions.extend([
                    "Confirm selected item / erase character",
                    "Insert character",
                    "Save name",
                    "Alphabet / term picker",
                ]);
            } else if self.mode_rule_list {
                actions.extend(["Confirm focused item", "Manage focused rule", "Add rule"]);
            } else if self.recipe_editing {
                actions.extend([
                    "Manage recipe",
                    "Test / stop sequence",
                    "Save sequence",
                    "Previous step",
                    "Next step",
                    "Step tools",
                    "Confirm focused item",
                ]);
                if self.mode_editor_origin.is_some() {
                    actions.extend(["Previous rule", "Next rule"]);
                }
            } else if self.row.slot().is_some() {
                actions.extend([
                    "Edit sequence",
                    "Manage recipe",
                    "Test / stop sequence",
                    "Save sequence",
                ]);
            } else if Self::mode_trigger(self.row).is_some() {
                actions.push("Open rule list");
            }
        }
        if Self::page_link(self.row) && !self.tuning_page {
            actions.push("Open selected page");
        }
        if self.recipe_editing || !self.appearance_page() && !self.tuning_page
            && self.row.slot().is_none() && Self::mode_trigger(self.row).is_none()
            && !Self::page_link(self.row)
        {
            actions.push("Change focused field");
        }
        actions.extend(self.assist_group_jumps().map(|(label, _)| label));
        self.append_page_actions(&mut actions);
        actions
    }

    fn append_page_actions(&self, actions: &mut Vec<&'static str>) {
        actions.extend(Self::PAGE_ORDER.into_iter()
            .filter(|&page| page != self.training_category)
            .map(|page| PAGE_ACTIONS[page as usize]));
    }

    pub(super) fn page_cycle_input(&mut self, s: &Sample) -> Option<u32> {
        let triggers = s.buttons & (MAPPER_ZL | MAPPER_ZR);
        if !s.editing || s.toggled || !s.navigation || triggers == 0 {
            return None;
        }
        if triggers.count_ones() == 1 && s.pressed & triggers & !s.quarantined != 0 {
            self.cycle_menu_page(triggers == MAPPER_ZR);
        }
        self.pad_quarantine |= triggers;
        Some(s.consume(MAPPER_L | triggers))
    }

    pub(super) fn menu_actions_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        if let Some(cursor) = self.menu_action_cursor {
            let actions = self.menu_actions();
            let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeat) {
                self.menu_action_cursor = Some(cycle(cursor, actions.len(), s.pad == DPAD_DOWN));
                self.content_changed();
            } else if s.pad == DPAD_RIGHT && s.pad_pressed() {
                self.menu_action_cursor = None;
                self.activate_menu_action(presets, s, actions[cursor.min(actions.len() - 1)]);
                self.content_changed();
            }
        } else {
            return None;
        }
        self.pad_quarantine |= s.pad;
        Some(s.consume(MAPPER_L))
    }

    pub(super) fn navigation_command_input(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
    ) -> Option<u32> {
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        if self.battle_logs_page() && !self.training_tab_focus {
            let vertical = matches!(s.pad, DPAD_UP | DPAD_DOWN);
            let horizontal = matches!(s.pad, DPAD_LEFT | DPAD_RIGHT);
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if horizontal && s.pad_pressed() {
                self.battle_log_section = cycle(
                    self.battle_log_section,
                    Self::BATTLE_LOG_SECTIONS.len(),
                    s.pad == DPAD_RIGHT,
                );
                self.battle_log_scroll = 0;
                self.content_changed();
            } else if vertical && (s.pad_pressed() || repeat) {
                let previous = self.battle_log_scroll;
                self.battle_log_scroll = if s.pad == DPAD_DOWN {
                    previous.saturating_add(1).min(Self::BATTLE_LOG_SCROLL_STEPS)
                } else {
                    previous.saturating_sub(1)
                };
                if previous != self.battle_log_scroll {
                    self.content_changed();
                }
            }
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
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
            let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeat) {
                self.training_category = Self::adjacent_page(self.training_category, s.pad == DPAD_DOWN);
                self.content_changed();
            } else if select {
                self.set_training_category(self.training_category);
            }
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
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
            } else if select && crate::fighters::fighter_tuning::Tuning::is_bool(self.tuning_row) {
                let enabled = self.tuning.0[self.tuning_row]
                    .unwrap_or(self.tuning_values[self.tuning_row])
                    == 1.0;
                self.adjust_tuning(!enabled);
                self.changed();
                self.pad_quarantine |= MENU_STICK_CLICK;
                return Some(s.consume(MAPPER_L));
            } else {
                None
            }
        } else if self.managing()
            || self.editor.as_ref().is_some_and(|editor| editor.command_active())
        {
            let mut input = *s;
            if select {
                input.buttons = MAPPER_L | MAPPER_A;
                input.pressed = MAPPER_A;
            }
            if self.managing() {
                self.manage_page_input(presets, &input);
            } else if command & (MAPPER_X | MAPPER_Y) != 0 {
                self.close_editor_commands();
                let action = if command & MAPPER_Y != 0 {
                    "Save sequence"
                } else {
                    "Test / stop sequence"
                };
                self.activate_menu_action(presets, s, action);
                self.content_changed();
            } else {
                self.editor_command_input(presets, &input);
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

    pub(super) fn activate_menu_action(&mut self, presets: &MenuPresets, s: &Sample, action: &str) {
        if let Some(category) = PAGE_ACTIONS.iter().position(|candidate| *candidate == action) {
            self.set_training_category(category as u8);
            return;
        }
        let group = self.assist_group_jumps().find(|(label, _)| *label == action);
        if let Some((_, row)) = group {
            self.row = row;
            self.hold.reset();
            self.content_changed();
            return;
        }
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
            "Confirm focused item" | "Previous step" | "Next step" => {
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
            "Back" => self.set_training_category(self.training_category),
            "Restore appearance defaults" => {
                self.appearance = Appearance::default();
                self.appearance_status = Some("Defaults restored - select Save appearance".into());
            }
            "Save appearance" => self.appearance_save_requested = true,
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
            "Manage recipe" | "Confirm selected item / erase character" | "Insert character"
            | "Save name" => {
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
                if self.row.slot().is_none() {
                    self.adjust_mode(true);
                    self.changed();
                } else if let Some(slot) = self.row.slot() {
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
            "Alphabet / term picker" => {
                command.buttons = MAPPER_L | MAPPER_ZL;
                command.pressed = MAPPER_ZL;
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

#[cfg(test)]
#[path = "../../../tests/unit/settings_menu_input_commands.rs"]
mod test_helpers;


#[cfg(test)]
#[test]
fn every_page_offers_direct_jumps_to_the_other_five_pages() {
    let mut selection = MenuSelection::default();
    for (active, _) in PAGE_ACTIONS.iter().enumerate() {
        selection.set_training_category(active as u8);
        let actions = selection.menu_actions();
        for (index, action) in PAGE_ACTIONS.iter().enumerate() {
            assert_eq!(actions.contains(action), index != active);
        }
    }
}
