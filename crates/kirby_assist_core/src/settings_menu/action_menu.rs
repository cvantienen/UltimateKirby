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
    ("Jump to ledge and spacing", MenuRow::HeldLedge),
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
        if self.editing_allowed() && !self.assist_rule_page() && !self.recipe_editing && !self.managing() {
            actions.push("Open rule list");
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
                actions.push("Confirm selected item / erase character");
                if self.catalog.as_ref().is_some_and(|catalog| matches!(catalog.mode, catalog::Mode::Name { .. })) {
                    actions.extend(["Insert character", "Save name", "Alphabet / term picker"]);
                }
            } else if self.mode_rule_list {
                actions.push("Confirm focused item");
            } else if self.recipe_editing {
                if self.preview_allowed() {
                    actions.push("Test / stop sequence");
                }
                actions.push("Save sequence");
                if self.editor.as_ref().is_some_and(|editor| editor.command_active()) {
                    actions.push("Confirm focused item");
                } else {
                    actions.extend(["Previous step", "Next step", "Step tools"]);
                    if self.assist_rule_page() {
                        actions.extend(["Rename rule", "Delete rule"]);
                    } else {
                        actions.push("Manage recipe");
                    }
                }
            } else if self.row.slot().is_some() {
                actions.extend(["Edit sequence", "Manage recipe", "Save sequence"]);
                if self.preview_allowed() {
                    actions.push("Test / stop sequence");
                }
            }
        }
        if Self::page_link(self.row) && !self.tuning_page {
            actions.push("Open selected page");
        }
        if !self.assist_rule_page() && self.focused_assistance_editable() {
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
        if self.training_tab_focus {
            let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeat) {
                self.training_category = Self::adjacent_page(self.training_category, s.pad == DPAD_DOWN);
                self.content_changed();
            }
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        if !s.allow_editing {
            return None;
        }
        if self.managing() {
            return Some(self.manage_page_input(presets, s));
        }
        if self.recipe_editing && self.editor.as_ref().is_some_and(|editor| editor.command_active()) {
            return self.editor_command_input(presets, s);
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
            "Restore selected setting" | "Insert character" => MAPPER_X,
            "Save fighter settings" | "Save name" => MAPPER_Y,
            _ => MAPPER_A,
        };
        command.buttons = MAPPER_L | button;
        command.pressed = button;
        match action {
            "Return to page" => {}
            "Confirm focused item" if self.mode_rule_list => {
                self.confirm_mode_rule(presets);
            }
            "Confirm focused item" => {
                self.editor_command_input(presets, &command);
            }
            "Open selected page" => self.open_page(self.row),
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
                self.show_quick();
            }
            "Back" if self.recipe_editing => {
                self.mode_cursor_to_current(presets);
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
            "Edit sequence" if s.allow_editing => {
                if !self.recipe_editing {
                    self.quick_menu = false;
                    if let Some(slot) = self.row.slot() {
                        self.open_editor(presets, slot);
                    }
                }
            }
            "Open rule list" => self.open_mode_list(self.row),
            "Manage recipe" | "Confirm selected item / erase character" | "Insert character"
            | "Save name" => {
                self.manage_page_input(presets, &command);
            }
            "Test / stop sequence" if self.preview_allowed() => {
                self.toggle_recipe_test(presets);
            }
            "Save sequence" if s.allow_editing => {
                if !self.recipe_editing {
                    self.quick_menu = false;
                    if let Some(slot) = self.row.slot() {
                        self.open_editor(presets, slot);
                    }
                }
                self.request_recipe_save(presets);
            }
            "Rename rule" => self.open_rule_rename(presets),
            "Delete rule" => self.open_rule_delete(),
            "Change focused field" => self.toggle_focused_assistance(),
            "Step tools" | "Previous step" | "Next step" => {
                if let Some(slot) = self.row.slot() {
                    let key = (slot as usize, self.choices[slot as usize]);
                    if let Some(editor) = self.editor.as_mut() {
                        if action == "Step tools" {
                            editor.open_step_tools(key);
                        } else {
                            editor.jump_step(key, action == "Next step");
                        }
                        self.hold.reset();
                    }
                }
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
#[path = "../../tests/unit/settings_menu_input_commands.rs"]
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
