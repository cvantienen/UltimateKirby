use super::*;

const SEQUENCE_ACTIONS: [&str; 5] = [
    "Rename sequence", "New sequence", "Duplicate sequence", "Delete sequence", "Set as default",
];

impl MenuSelection {
    fn editable_steps(&self) -> Option<(&editor::RecipeEditor, (usize, usize))> {
        let slot = self.row.slot()? as usize;
        let key = (slot, self.choices[slot]);
        let editor = self.editor.as_deref()?;
        editor.has(key).then_some((editor, key))
    }

    // Keep the displayed commands and the controller cursor in the same order.
    pub fn menu_actions(&self) -> Vec<&'static str> {
        let mut actions = Vec::new();
        if self.recipe_editing && !self.managing() && !self.editor.as_ref().is_some_and(|e| e.command_active()) {
            let Some((editor, key)) = self.editable_steps() else {
                return vec!["Confirm focused item", "Save sequence", "New sequence", "Back"];
            };
            if editor.picker_field(key) { actions.push("Confirm focused item"); }
            actions.push("Save sequence");
            if self.preview_allowed() { actions.push("Test / stop sequence"); }
            if editor.can_jump_step(key, false) { actions.push("Previous step"); }
            if editor.can_jump_step(key, true) { actions.push("Next step"); }
            actions.push("Steps");
            if !editor.settings_focused(key) { actions.push("Sequence settings"); }
            if editor.can_redo(key) { actions.push("Redo"); }
            if editor.step_selected(key) {
                actions.push(if editor.range_marked() { "Copy range" } else { "Mark range" });
                actions.push("Insert template");
            }
            actions.push("Copy sequence");
            if self.clipboard.is_some() { actions.push("Paste sequence"); }
            if editor.edited(key) { actions.push("Revert steps"); }
            actions.extend(editor::TOOLS.iter().copied().filter(|tool| editor.tool_available(key, tool)));
            if self.assist_rule_page() {
                actions.extend(["Rename rule", "Delete rule"]);
            } else {
                actions.extend(SEQUENCE_ACTIONS);
            }
            actions.push("Back");
            return actions;
        }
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
                return vec!["Confirm selected item / erase character", "Back"];
            }
            actions.push("Back");
            return actions;
        }
        if self.mode_rule_list {
            return vec!["Confirm focused item", "Back"];
        }
        if self.recipe_editing && self.editor.as_ref().is_some_and(|e| e.command_active()) {
            if let Some(command) = self.editable_steps().and_then(|(e, key)| e.favorite_command(key)) {
                return vec!["Confirm focused item", command, "Back"];
            }
            return if self.editor.as_ref().is_some_and(|e| e.confirm_label() == "Delete step") {
                vec!["Back", "Confirm focused item"]
            } else { vec!["Confirm focused item", "Back"] };
        }
        if self.battle_logs_page() {
            actions.extend(Self::BATTLE_LOG_SECTIONS);
        }
        if self.tuning_page {
            actions.push("Save fighter settings");
            if self.tuning_row < crate::fighters::fighter_tuning::COUNT { actions.push("Restore selected setting"); }
        } else if self.editing_allowed() && !self.appearance_page() && !self.battle_logs_page() {
            if self.row.slot().is_some() {
                actions.push("Edit sequence");
                if !self.assist_rule_page() { actions.push("New sequence"); }
                if self.preview_allowed() {
                    actions.push("Test / stop sequence");
                }
            }
            if matches!(
                self.row,
                MenuRow::RollRules
                    | MenuRow::GrabDodge
                    | MenuRow::OutOfShield
            ) || self.row.slot().is_some()
            {
                actions.push("Open rule list");
            }
        }
        if self.modes_menu && Self::tuning_toggle_index(self.row).is_some() {
            actions.push("Save fighter settings");
        }
        if self.tuning_page {
            if self.modified_settings().next().is_some() { actions.push("Modified settings"); }
            if self.selected_tuning_section().is_some() { actions.push("Restore section"); }
            actions.push("Restore saved settings");
        }
        if self.appearance_page() {
            actions.extend(["Restore defaults", "Save appearance"]);
            if self.previous_appearance.is_some() { actions.push("Undo appearance"); }
        }
        if self.row.slot().is_some() && !self.appearance_page() && !self.battle_logs_page() && !self.tuning_page {
            actions.extend(["Assignments", "Sequence details"]);
            if self.editing_allowed() && !self.assist_rule_page() {
                actions.extend(["Duplicate sequence", "Set as default"]);
            }
        }
        if self.browsing_without_fighter && !self.roster.is_empty() { actions.push("Change fighter"); }
        if self.has_edits() && self.editing_allowed() && !self.appearance_page() && !self.battle_logs_page() {
            actions.push("Save all fighter edits");
        }
        actions.push("Dismiss");
        actions
    }

    pub(in crate::settings_menu) fn action_label(&self, action: &'static str) -> &'static str {
        match action {
            "Modified settings" => "Modified settings...",
            "Sequence details" => "Sequence details...",
            "Change fighter" => "Change fighter...",
            "Assignments" => "Assignments...",
            "Open rule list" => match self.row {
                MenuRow::GrabDodge => "Go to grab dodge rules",
                MenuRow::OutOfShield => {
                    "Go to shield rules"
                }
                _ => "Go to reaction rules",
            },
            "Edit sequence" => "Open Sequence Editor",
            "Save sequence" if self.editable_steps().is_none() => "Save as startup default",
            "Set as default" => "Set startup default",
            "New sequence" => "Create sequence",
            "Test / stop sequence" if self.testing_sequence() => "Stop test",
            "Test / stop sequence" if self.preview_slot.is_some() => "Stop sequence",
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
            "Steps" if self.editor.as_ref().is_some_and(|e| e.step_list_focused()) => "Edit step fields",
            "Steps" => "Browse steps",
            "Save name" => "Apply name to draft",
            "Dismiss" => "Back",
            "Confirm focused item" if self.mode_rule_list => "Open highlighted rule",
            "Confirm focused item" if self.editable_steps().is_none() => "Switch to custom sequence",
            "Confirm focused item" if self.editor_tool_title().is_none() => "Open picker",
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
            "Back" if self.managing() => "Back without changes",
            "Back" if self.mode_rule_list => "Back",
            "Back" if self.editor.as_ref().is_some_and(|e| e.command_active()) => "Back to sequence",
            "Back" if self.assist_rule_page() => "Back to rules",
            "Back" => "Back to options",
            other => other,
        }
    }

    fn close_toolbar(&mut self) {
        self.dropdown = None;
        self.menu_action_cursor = None;
        self.hold.reset();
    }

    pub(super) fn toolbar_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        let shoulders = s.buttons & (MAPPER_ZL | MAPPER_ZR);
        // A click interrupted by navigation cannot confirm the new selection.
        if shoulders != 0 || s.buttons & MAPPER_DPAD_BUTTONS != 0 {
            self.select_pending = false;
        }
        if shoulders != 0 {
            if shoulders.count_ones() == 1 && s.pressed & shoulders != 0 {
                let index = cycle(Self::page_position(self.current_page()), Self::PAGE_ORDER.len(), shoulders == MAPPER_ZR);
                self.open_category(Self::PAGE_ORDER[index]);
            }
            return Some(s.consume(MAPPER_L | MAPPER_ZL | MAPPER_ZR));
        }
        let select = s.buttons & MENU_STICK_CLICK == 0 && std::mem::take(&mut self.select_pending) && s.pad == 0;
        if s.buttons & MENU_STICK_CLICK != 0 && s.pad == 0 {
            if s.pressed & MENU_STICK_CLICK != 0 {
                self.select_pending = true;
            }
            return Some(s.consume(MAPPER_L));
        }
        let forward = matches!(s.pad, DPAD_RIGHT | DPAD_DOWN);
        if let Some(cursor) = self.menu_action_cursor {
            let vertical = matches!(s.pad, DPAD_UP | DPAD_DOWN);
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if select {
                if self.choose_dropdown(cursor) {
                    return Some(s.consume(MAPPER_L));
                }
                let action = self.menu_actions().get(cursor).copied();
                self.close_toolbar();
                match action {
                    Some("Dismiss") | None => (),
                    Some(name) => self.activate_menu_action(presets, s, name),
                }
            } else if vertical && (s.pad_pressed() || repeat) {
                self.menu_action_cursor = Some(cycle(cursor, self.action_count(), forward));
            } else if s.pad_pressed() && s.pad & DPAD_SIDES != 0 {
                self.close_toolbar();
            } else {
                return Some(s.consume(MAPPER_L));
            }
        } else if select {
            if self.tuning_page && self.tuning_row >= crate::fighters::fighter_tuning::COUNT {
                self.toggle_tuning_section();
            } else if self.appearance_page() && self.appearance_row >= 12 {
                self.apply_appearance_action();
            } else {
                self.menu_action_cursor = Some(0);
            }
            self.hold.reset();
        } else {
            return None;
        }
        self.content_changed();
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
        if self.battle_logs_page() {
            let vertical = matches!(s.pad, DPAD_UP | DPAD_DOWN);
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeat) {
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
        if !s.allow_editing {
            return None;
        }
        let confirmation = self.catalog.as_ref().is_some_and(|c| matches!(c.mode, catalog::Mode::Delete))
            || self.editor_tool_title() == Some("Delete step?");
        if confirmation && matches!(s.pad, DPAD_UP | DPAD_DOWN) {
            if s.pad_pressed() || self.hold.step(s.pad) {
                self.popup_scroll = if s.pad == DPAD_DOWN { (self.popup_scroll + 1).min(8) }
                    else { self.popup_scroll.saturating_sub(1) };
                self.content_changed();
            }
            return Some(s.consume(MAPPER_L));
        }
        if self.managing() {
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
        self.popup_scroll = 0;
        self.navigation_blocked |= s.buttons & MAPPER_DPAD_BUTTONS;
        if self.battle_logs_page() {
            if let Some(section) = Self::BATTLE_LOG_SECTIONS.iter().position(|&name| action == name) {
                self.battle_log_section = section;
                self.battle_log_scroll = 0;
                return;
            }
        }
        if self.open_dropdown(action, presets) { return; }
        if self.appearance_page() {
            match action {
                "Restore defaults" | "Save appearance" => {
                    self.appearance_row = if action == "Restore defaults" { 12 } else { 13 };
                    self.apply_appearance_action();
                    return;
                }
                "Undo appearance" => {
                    if let Some(old) = self.previous_appearance.take() { self.appearance = old; }
                }
                _ => return,
            }
            self.appearance_status = Some("Unsaved appearance".into());
            self.content_changed();
            return;
        }
        if action == "Restore saved settings" && self.tuning_page {
            self.tuning = self.saved_tuning;
            self.tuning_row = self.tuning_visible_index(self.tuning_row);
            self.recipes_edited("Saved settings restored");
            self.changed();
            return;
        }
        if self.recipe_editing && !self.managing() && !self.editor.as_ref().is_some_and(|e| e.command_active()) {
            if action == "Steps" {
                if let Some(slot) = self.row.slot() {
                    if let Some(editor) = self.editor.as_mut() {
                        editor.focus_steps((slot as usize, self.choices[slot as usize]));
                    }
                }
                return;
            }
            if action == "Sequence settings" {
                if let Some(slot) = self.row.slot() {
                    if let Some(editor) = self.editor.as_mut() {
                        editor.focus_settings((slot as usize, self.choices[slot as usize]));
                    }
                }
                return;
            }
        }
        let mut command = *s;
        command.pad = 0;
        let button = match action {
            "Back" => MAPPER_B,
            "Insert character" => MAPPER_X,
            "Save name" => MAPPER_Y,
            _ => MAPPER_A,
        };
        command.buttons = MAPPER_L | button;
        command.pressed = button;
        match action {
            "Add favorite" | "Remove favorite" => {
                if let Some(slot) = self.row.slot() {
                    let key = (slot as usize, self.choices[slot as usize]);
                    if let Some(editor) = self.editor.as_mut() { editor.toggle_favorite(key); }
                }
            }
            "Confirm focused item" if self.mode_rule_list => {
                self.confirm_mode_rule(presets);
            }
            "Confirm focused item" => {
                self.editor_command_input(presets, &command);
            }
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
            "Save all fighter edits" if s.allow_editing => {
                self.save_all_requested = true;
                self.changed();
            }
            "Save fighter settings" => {
                self.tuning_save_requested = true;
                self.changed();
            }
            "Restore selected setting" if self.tuning_page && self.tuning_visible(self.tuning_row) => {
                self.tuning.0[self.tuning_row] = None;
                self.recipes_edited("Default restored");
                self.changed();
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
                } else if name == "Copy sequence" {
                    if let Some(sequence) = editor.compiled(key) {
                        self.clipboard = Some(std::sync::Arc::new(sequence));
                        self.clipboard_fighter = Some(self.y_fighter_kind);
                        self.save_status = Some("Sequence copied".into());
                    }
                } else if name == "Paste sequence" {
                    if let Some(sequence) = self.clipboard.as_deref() {
                        if editor.apply_generic_template(key, *sequence) {
                            self.recipes_edited("Pasted sequence");
                            self.changed();
                        }
                    }
                } else if name == "Revert steps" {
                    if let Some(source) = self.source(presets, slot, key.1) {
                        let sequence = source.sequence();
                        if self.editor.as_mut().unwrap().apply_generic_template(key, sequence) {
                            self.recipes_edited("Restored saved steps");
                            self.changed();
                        }
                    }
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
        // Internal command tokens are never physical holds.
        self.pad_quarantine &= !EDITOR_OWNED_BUTTONS;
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
        if self.mode_list_input(presets, s.pad, s.pressed) {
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
fn every_page_has_inline_actions_without_a_page_picker() {
    let mut menu = MenuSelection::default();
    for page in MenuSelection::PAGE_ORDER {
        menu.set_training_category(page);
        assert!(menu.menu_actions().ends_with(&["Dismiss"]));
        assert!(!menu.menu_actions().contains(&"Pages"));
    }
}
