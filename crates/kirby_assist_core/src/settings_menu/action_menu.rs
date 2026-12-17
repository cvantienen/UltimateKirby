use super::*;

const PAGE_ACTIONS: [&str; MenuSelection::TRAINING_CATEGORIES.len()] = [
    "Go to Ledge",
    "Go to Buttons",
    "Go to Assistance",
    "Go to Fighter settings",
    "Go to Appearance",
    "Go to Battle logs",
];

const SEQUENCE_ACTIONS: [&str; 5] = [
    "Rename sequence", "New sequence", "Duplicate sequence", "Delete sequence", "Set as default",
];

impl MenuSelection {
    // Page links belong to the main pages. Editors expose only local commands.
    pub fn menu_actions(&self) -> Vec<&'static str> {
        let mut actions = Vec::new();
        if self.managing() {
            if self.rename_presentation().is_some() {
                actions.extend([
                    "Save name",
                    "Insert character",
                    "Confirm selected item / erase character",
                    "Alphabet / term picker",
                ]);
            } else if self
                .catalog
                .as_ref()
                .is_some_and(|c| matches!(c.mode, catalog::Mode::Delete))
            {
                // Never select a destructive operation by default.
                return vec!["Back", "Confirm selected item / erase character"];
            } else {
                self.append_page_actions(&mut actions);
                return actions;
            }
            actions.push("Back");
            return actions;
        }
        if self.mode_rule_list {
            return vec!["Back"];
        }
        if self.recipe_editing && self.editor.as_ref().is_some_and(|e| e.command_active()) {
            return vec!["Confirm focused item", "Back"];
        }
        if self.tuning_page {
            actions.extend(["Save fighter settings", "Restore selected setting"]);
        } else if self.editing_allowed() && !self.appearance_page() && !self.battle_logs_page() {
            if let Some(slot) = self.row.slot() {
                let has_steps = self
                    .editor
                    .as_ref()
                    .is_some_and(|editor| editor.has((slot as usize, self.choices[slot as usize])));
                if self.recipe_editing {
                    // A fixed button action has no editable steps or user-owned name.
                    if !has_steps && !self.assist_rule_page() {
                        return vec!["Save sequence", "New sequence", "Back"];
                    }
                    actions.push("Save sequence");
                    if self.preview_allowed() && has_steps {
                        actions.push("Test / stop sequence");
                    }
                    actions.push("Back");
                    if self.assist_rule_page() {
                        actions.extend(["Rename rule", "Delete rule"]);
                    } else {
                        actions.extend_from_slice(&SEQUENCE_ACTIONS);
                    }
                    if has_steps {
                        actions.extend(["Previous step", "Next step"]);
                        actions.extend_from_slice(editor::TOOLS);
                    }
                    return actions;
                }
                actions.extend(["Edit sequence", "New sequence"]);
                if self.preview_allowed() {
                    actions.push("Test / stop sequence");
                }
            }
            if matches!(
                self.row,
                MenuRow::RollRules
                    | MenuRow::GrabDodge
                    | MenuRow::OutOfShield
                    | MenuRow::AutoGrab
                    | MenuRow::ShieldBackup
            ) || self.row.slot().is_some()
            {
                actions.push("Open rule list");
            }
        }
        self.append_page_actions(&mut actions);
        actions
    }

    pub(in crate::settings_menu) fn action_label(&self, action: &'static str) -> &'static str {
        match action {
            "Open rule list" => match self.row {
                MenuRow::GrabDodge => "Go to grab dodge rules",
                MenuRow::OutOfShield | MenuRow::AutoGrab | MenuRow::ShieldBackup => {
                    "Go to shield rules"
                }
                _ => "Go to reaction rules",
            },
            "Edit sequence" => "Open Sequence Editor",
            "Save sequence" if self.row.slot().is_some_and(|slot| {
                !self.editor.as_ref().is_some_and(|editor| editor.has((slot as usize, self.choices[slot as usize])))
            }) => "Save as startup default",
            "Set as default" => "Set startup default",
            "New sequence" => "Create sequence",
            "Test / stop sequence" if self.preview_slot.is_some() => "Stop test",
            "Test / stop sequence" => "Test sequence",
            "Confirm selected item / erase character" if self.rename_presentation().is_some() => {
                "Erase character"
            }
            "Confirm selected item / erase character"
                if self
                    .catalog
                    .as_ref()
                    .is_some_and(|c| matches!(c.mode, catalog::Mode::Delete)) =>
            {
                "Confirm deletion"
            }
            "Confirm selected item / erase character" => "Confirm selection",
            "Confirm focused item" => self
                .editor
                .as_ref()
                .map_or("Apply selection", |e| e.confirm_label()),
            "Alphabet / term picker"
                if self
                    .rename_presentation()
                    .is_some_and(|(_, _, p)| p == "Alphabet") =>
            {
                "Use move names"
            }
            "Alphabet / term picker" => "Use alphabet",
            "Back" if self.managing() => "Cancel",
            "Back" if self.mode_rule_list => "Close editor",
            "Back" if self.editor.as_ref().is_some_and(|e| e.command_active()) => "Return to sequence",
            "Back" if self.assist_rule_page() => "Choose another rule",
            "Back" => "Close editor",
            other => other,
        }
    }

    fn append_page_actions(&self, actions: &mut Vec<&'static str>) {
        let current = self.current_page();
        actions.extend(
            Self::PAGE_ORDER
                .into_iter()
                .filter(|&page| page != current)
                .map(|page| PAGE_ACTIONS[page as usize]),
        );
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
            let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeat) {
                let count = self.menu_actions().len();
                self.menu_action_cursor = Some(cycle(cursor, count, s.pad == DPAD_DOWN));
                self.content_changed();
            } else if s.pad == DPAD_LEFT && s.pad_pressed() {
                self.menu_action_cursor = None;
                self.content_changed();
            } else if s.pad == DPAD_RIGHT && s.pad_pressed() {
                let actions = self.menu_actions();
                self.menu_action_cursor = None;
                if let Some(action) = actions.get(cursor) {
                    self.activate_menu_action(presets, s, action);
                }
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
        if Self::page_link(self.row)
            && !self.tuning_page
            && !self.training_tab_focus
            && s.pad == DPAD_RIGHT
            && s.pad_pressed()
        {
            self.open_page(self.row);
            return Some(s.consume(MAPPER_L));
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
                    previous
                        .saturating_add(1)
                        .min(Self::BATTLE_LOG_SCROLL_STEPS)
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
                self.training_category =
                    Self::adjacent_page(self.training_category, s.pad == DPAD_DOWN);
                self.content_changed();
            }
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        if !s.allow_editing {
            return None;
        }
        if self.managing() {
            if s.pad_pressed()
                && self
                    .catalog
                    .as_ref()
                    .is_some_and(|c| matches!(c.mode, catalog::Mode::Actions(_)))
            {
                let action = match s.pad {
                    DPAD_RIGHT => Some("Confirm selected item / erase character"),
                    DPAD_LEFT => Some("Back"),
                    _ => None,
                };
                if let Some(action) = action {
                    self.activate_menu_action(presets, s, action);
                    self.content_changed();
                    return Some(s.consume(MAPPER_L));
                }
            }
            return Some(self.manage_page_input(presets, s));
        }
        if self.recipe_editing
            && self
                .editor
                .as_ref()
                .is_some_and(|editor| editor.command_active())
        {
            return self.editor_command_input(presets, s);
        }
        None
    }

    pub(super) fn activate_menu_action(&mut self, presets: &MenuPresets, s: &Sample, action: &str) {
        if let Some(category) = PAGE_ACTIONS
            .iter()
            .position(|candidate| *candidate == action)
        {
            self.set_training_category(category as u8);
            return;
        }
        let mut command = *s;
        command.pad = 0;
        let button = match action {
            "Back" => MAPPER_B,
            "Restore selected setting" | "Insert character" => MAPPER_X,
            "Save fighter settings" | "Save name" => MAPPER_Y,
            _ => MAPPER_A,
        };
        command.buttons = MAPPER_L | button;
        command.pressed = button;
        match action {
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
                self.catalog_mut().close();
                self.hold.reset();
            }
            "Back" if self.mode_rule_list => {
                self.show_quick();
            }
            "Back" if self.recipe_editing => {
                self.mode_cursor_to_current(presets);
                self.show_quick();
            }
            "Back" => self.set_training_category(self.training_category),
            "Restore selected setting" | "Save fighter settings" => {
                self.tuning_input(&command);
            }
            "Open rule list" => self.open_mode_list(self.row),
            "Confirm selected item / erase character"
            | "Insert character"
            | "Save name" => {
                self.manage_page_input(presets, &command);
            }
            "Test / stop sequence" if self.preview_allowed() => {
                self.toggle_recipe_test(presets);
            }
            "Edit sequence" | "Save sequence" if s.allow_editing => {
                let Some(slot) = self.row.slot() else { return };
                if !self.recipe_editing {
                    self.open_editor(presets, slot);
                }
                if action == "Save sequence" && self.recipe_editing {
                    self.request_recipe_save(presets);
                }
            }
            "Rename rule" => self.open_rule_rename(presets),
            "Delete rule" => self.open_rule_delete(),
            name if s.allow_editing && SEQUENCE_ACTIONS.contains(&name) => {
                let Some(slot) = self.row.slot() else { return };
                if self.assist_rule_page() { return; }
                let index = SEQUENCE_ACTIONS.iter().position(|&a| a == name).unwrap();
                if !self.recipe_editing {
                    self.open_editor(presets, slot);
                }
                if self.recipe_editing {
                    // Reuse validation and draft handling without entering a library screen.
                    self.changed();
                    self.catalog_mut().mode = catalog::Mode::Actions(index);
                    self.manage_page_input(presets, &command);
                }
            }
            name if s.allow_editing && self.recipe_editing && !self.managing() => {
                let Some(slot) = self.row.slot() else { return };
                let key = (slot as usize, self.choices[slot as usize]);
                let Some(editor) = self.editor.as_mut() else { return };
                if matches!(name, "Previous step" | "Next step") {
                    editor.jump_step(key, name == "Next step");
                } else if let Some(edited) = editor.apply_tool(key, name) {
                    let copied = self.service_editor_requests(presets, key);
                    if edited || copied {
                        self.recipes_edited("Unsaved sequence");
                        self.changed();
                    }
                }
                self.hold.reset();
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
