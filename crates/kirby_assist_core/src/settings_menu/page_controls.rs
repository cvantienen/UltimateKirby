use super::*;

const SEQUENCE_ACTIONS: [&str; 5] =
    ["Rename sequence", "New sequence", "Duplicate sequence", "Delete sequence", "Set as default"];

impl MenuSelection {
    fn editable_steps(&self) -> Option<(&editor::RecipeEditor, (usize, usize))> {
        let slot = self.row.slot()? as usize;
        let key = (slot, self.choices[slot]);
        let editor = self.editor.as_deref()?;
        editor.has(key).then_some((editor, key))
    }

    pub(in crate::settings_menu) fn editor_command_active(&self) -> bool {
        self.editor.as_deref().is_some_and(editor::RecipeEditor::command_active)
    }

    pub(in crate::settings_menu) fn action_group(action: &str) -> Option<&'static str> {
        Some(match action {
            "Previous step" | "Next step" | "Steps" | "Sequence settings" => "Navigate",
            "Insert before" | "Insert after" | "Duplicate step" | "Move up" | "Move down"
            | "Delete step" => "Edit steps",
            "Copy step" | "Paste step before" | "Paste step after" | "Mark range" | "Copy range"
            | "Copy sequence" | "Paste sequence" | "Use sequence or template" | "Insert template" => "Clipboard",
            "Undo last edit" | "Redo" | "Revert steps" => "History",
            "Rename rule" | "Delete rule" => "Rule",
            name if SEQUENCE_ACTIONS.contains(&name) => "Sequence",
            _ => return None,
        })
    }

    // Derive the rail and submenus from the same availability checks.
    pub fn menu_actions(&self) -> Vec<&'static str> {
        let mut actions = self.available_actions();
        if self.recipe_editing && !self.managing() && !self.editor_command_active()
            && self.editable_steps().is_some()
        {
            let mut shown = Vec::new();
            for action in actions {
                let label = Self::action_group(action).unwrap_or(action);
                if !shown.contains(&label) { shown.push(label); }
            }
            actions = shown;
        }
        actions
    }

    pub(in crate::settings_menu) fn available_actions(&self) -> Vec<&'static str> {
        if self.recipe_editing && !self.managing() && !self.editor_command_active() {
            let Some((editor, key)) = self.editable_steps() else {
                return vec!["Confirm focused item", "Save sequence", "New sequence", "Back"];
            };
            let mut actions = editor.edit_actions(key, self.preview_allowed(), self.clipboard.is_some());
            if self.assist_rule_page() {
                actions.extend(["Rename rule", "Delete rule"]);
            } else {
                actions.extend(SEQUENCE_ACTIONS);
            }
            actions.push("Back");
            return actions;
        }
        let mut actions = Vec::new();
        if self.managing() {
            if self.rename_presentation().is_some() {
                actions.extend([
                    "Save name",
                    "Insert character",
                    "Confirm selected item / erase character",
                    "Alphabet / term picker",
                ]);
            } else if self.catalog.as_ref().is_some_and(|c| matches!(c.mode, catalog::Mode::Delete)) {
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
        if self.recipe_editing && self.editor_command_active() {
            if let Some(command) = self.editable_steps().and_then(|(e, key)| e.favorite_command(key)) {
                return vec!["Confirm focused item", command, "Back"];
            }
            return if self.editor.as_ref().is_some_and(|e| e.confirm_label() == "Delete step") {
                vec!["Back", "Confirm focused item"]
            } else { vec!["Confirm focused item", "Back"] };
        }
        if self.diagnostics_page() {
            return actions;
        }
        if self.appearance_page() {
            // Restore and undo keep their direct R3 action.
            if !self.appearance_action_selected() {
                if self.connected_players & !(1u8 << self.active_player) != 0 {
                    actions.push("Controller");
                }
                actions.push("Save settings");
            }
            return actions;
        }
        if self.tcp_page() {
            actions.push("Toggle Live Editor");
            if !self.reader_unavailable {
                actions.push("Toggle Assist sampling");
                actions.push("Toggle TCP telemetry");
            }
            return actions;
        }
        let can_edit_fighter = self.editing_allowed();
        let has_slot = self.row.slot().is_some();
        if self.tuning_page {
            actions.push("Save fighter settings");
            if self.tuning_row < crate::config::fighter::COUNT { actions.push("Restore selected setting"); }
        } else if can_edit_fighter {
            if has_slot {
                actions.push("Edit sequence");
                if !self.assist_rule_page() { actions.push("New sequence"); }
                if self.preview_allowed() {
                    actions.push("Test / stop sequence");
                }
            }
            if has_slot || matches!(self.row, MenuRow::AutoReact | MenuRow::GrabDodge | MenuRow::OutOfShield) {
                actions.push("Open rule list");
            }
        }
        if self.modes_menu && self.focused_assistance_editable() && Self::tuning_toggle_index(self.row).is_some() {
            actions.push("Save fighter settings");
        }
        if self.tuning_page {
            if self.modified_settings().next().is_some() { actions.push("Modified settings"); }
            if self.selected_tuning_section().is_some() { actions.push("Restore section"); }
            actions.push("Restore saved settings");
        }
        if has_slot && !self.tuning_page {
            actions.extend(["Assignments", "Sequence details"]);
            if self.editing_allowed() && !self.assist_rule_page() {
                actions.extend(["Duplicate sequence", "Set as default"]);
            }
        }
        if self.browsing_without_fighter && !self.roster.is_empty() { actions.push("Change fighter"); }
        if can_edit_fighter && self.has_edits() {
            actions.push("Save all fighter edits");
        }
        actions
    }

    pub(in crate::settings_menu) fn action_label(&self, action: &'static str) -> &'static str {
        match action {
            "Controller" => "Switch pad",
            "Modified settings" => "Changes",
            "Sequence details" => "Details",
            "Change fighter" => "Choose fighter",
            "Open rule list" => match self.row {
                MenuRow::GrabDodge => "Dodge rules",
                MenuRow::OutOfShield => "Shield rules",
                _ => "Reaction rules",
            },
            "Save sequence" if self.editable_steps().is_none() => "Set default",
            "Set as default" => "Set default",
            "Save all fighter edits" => "Save all edits",
            "Save fighter settings" => "Save fighter",
            "Restore selected setting" => "Reset value",
            "Restore section" => "Reset group",
            "Restore saved settings" => "Revert changes",
            "Duplicate sequence" => "Duplicate",
            "Sequence settings" => "Timing & rules",
            "Use sequence or template" => "Load steps",
            "Undo last edit" => "Undo",
            "Test / stop sequence" if self.testing_sequence() => "Stop test",
            "Test / stop sequence" if self.preview_slot.is_some() => "Stop sequence",
            "Test / stop sequence" => "Test",
            "Confirm selected item / erase character" if self.rename_presentation().is_some() => {
                "Erase character"
            }
            "Confirm selected item / erase character"
                if self.catalog.as_ref().is_some_and(|c| matches!(c.mode, catalog::Mode::Delete)) =>
            {
                "Confirm deletion"
            }
            "Confirm selected item / erase character" => "Confirm selection",
            "Steps" if self.editor.as_ref().is_some_and(|e| e.step_list_focused()) => "Edit step fields",
            "Steps" => "Browse steps",
            "Save name" => "Apply name",
            "Confirm focused item" if self.mode_rule_list => "Open rule",
            "Confirm focused item" if self.editable_steps().is_none() => "Customize",
            "Confirm focused item" if self.editor_tool_title().is_none() => "Open picker",
            "Confirm focused item" => self.editor.as_ref().map_or("Apply selection", |e| e.confirm_label()),
            "Alphabet / term picker"
                if self.rename_presentation().is_some_and(|(_, _, p)| p == "Alphabet") =>
            {
                "Use move names"
            }
            "Alphabet / term picker" => "Use alphabet",
            "Back" if self.managing() => "Cancel",
            "Back" if self.mode_rule_list || self.editor_command_active() => "Back",
            "Back" if self.assist_rule_page() => "Back to rules",
            other => other,
        }
    }

    pub fn sync_reader_controls(&mut self, available: bool, disabled: bool) {
        if self.reader_disabled != disabled || self.reader_unavailable == available {
            self.reader_disabled = disabled;
            self.reader_unavailable = !available;
            self.reset_control_focus();
            self.content_changed();
        }
    }

    pub fn sync_menu_controllers(&mut self, active: u8, connected: u8) {
        if active >= u8::BITS as u8 { return; }
        if (active, connected) != (self.active_player, self.connected_players) {
            self.active_player = active;
            self.connected_players = connected;
            // A hotplug can change both the command indices and the player list.
            self.reset_control_focus();
            self.content_changed();
        }
    }

    pub(in crate::settings_menu) fn reset_control_focus(&mut self) {
        self.select_pending = false;
        self.dropdown = None;
        self.menu_action_cursor = None;
        self.hold.reset();
    }

    pub(super) fn page_controls_input(&mut self, presets: &MenuPresets, sample: &Sample) -> Option<u32> {
        let shoulders = sample.buttons & (MAPPER_ZL | MAPPER_ZR);
        // A click interrupted by navigation cannot confirm the new selection.
        if shoulders != 0 || sample.buttons & MAPPER_DPAD_BUTTONS != 0 {
            self.select_pending = false;
        }
        if shoulders != 0 {
            if sample.pressed & shoulders != 0 && sample.pad == 0 {
                if shoulders == (MAPPER_ZL | MAPPER_ZR) {
                    self.hold.reset();
                    self.open_dropdown("Pages", presets);
                    self.content_changed();
                } else if self.dropdown_title() == Some("Fighter") {
                    let count = self.action_count();
                    let cursor = self.menu_action_cursor.unwrap_or(0);
                    let jump = 8.min(count - 1);
                    self.menu_action_cursor = Some(if shoulders == MAPPER_ZR {
                        (cursor + jump).min(count - 1)
                    } else {
                        cursor.saturating_sub(jump)
                    });
                    self.content_changed();
                } else {
                    self.open_category(Self::adjacent_page(self.current_page(), shoulders == MAPPER_ZR));
                }
            }
            return Some(sample.consume(MAPPER_L | MAPPER_ZL | MAPPER_ZR));
        }
        let fighter_picker = self.dropdown_title() == Some("Fighter");
        if (fighter_picker || self.assistance_switch_visible() || self.appearance_page())
            && self.binding_physical & MENU_L3 != 0 {
            self.select_pending = false;
            self.pad_quarantine |= MENU_L3;
            if (fighter_picker || self.menu_action_cursor.is_none()) && self.binding_pressed & MENU_L3 != 0
                && sample.buttons == MAPPER_L && sample.quarantined & MENU_L3 == 0
                && self.binding_physical & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y | MAPPER_R) == 0
            {
                if fighter_picker {
                    self.toggle_favorite_fighter(presets);
                } else if self.assistance_switch_visible() {
                    self.end_playback(None);
                    self.assistance_off = !self.assistance_off;
                    self.cancel_actions();
                    self.changed();
                    self.appearance_status = Some("Unsaved mode - save in Menu settings".into());
                } else {
                    self.save_settings_requested = true;
                }
            }
            return Some(sample.consume(MAPPER_L | MENU_L3));
        }
        let select = sample.buttons & MENU_STICK_CLICK == 0 && std::mem::take(&mut self.select_pending) && sample.pad == 0;
        if sample.buttons & MENU_STICK_CLICK != 0 && sample.pad == 0 {
            if sample.pressed & MENU_STICK_CLICK != 0 {
                self.select_pending = true;
            }
            return Some(sample.consume(MAPPER_L));
        }
        if let Some(cursor) = self.menu_action_cursor {
            let horizontal = matches!(sample.pad, DPAD_LEFT | DPAD_RIGHT);
            let move_cursor = sample.direction_due(&mut self.hold, horizontal) && horizontal;
            if select {
                let action = if let Some(name) = self.dropdown_command(cursor) {
                    Some(name)
                } else if self.choose_dropdown(cursor) {
                    return Some(sample.consume(MAPPER_L));
                } else {
                    self.menu_actions().get(cursor).copied()
                };
                self.reset_control_focus();
                if let Some(name) = action {
                    self.activate_menu_action(presets, sample, name);
                }
            } else if move_cursor {
                self.menu_action_cursor = Some(cycle(cursor, self.action_count(), sample.pad == DPAD_RIGHT));
            } else if sample.pad_pressed() && sample.pad == DPAD_DOWN {
                self.navigation_blocked |= DPAD_DOWN;
                self.reset_control_focus();
            } else {
                return Some(sample.consume(MAPPER_L));
            }
        } else if select {
            if self.tuning_page && self.tuning_row >= crate::config::fighter::COUNT {
                self.toggle_tuning_section();
            } else if self.appearance_action_selected() {
                if self.appearance_row == Self::RESTORE_APPEARANCE {
                    self.open_dropdown("Restore appearance defaults", presets);
                } else {
                    self.apply_appearance_action();
                }
            } else {
                let controls = self.menu_actions();
                match controls.as_slice() {
                    [] => {}
                    [only] => self.activate_menu_action(presets, sample, only),
                    _ => self.menu_action_cursor = Some(0),
                }
            }
            self.hold.reset();
        } else {
            return None;
        }
        self.content_changed();
        Some(sample.consume(MAPPER_L))
    }

    pub(super) fn navigation_command_input(&mut self, presets: &MenuPresets, sample: &Sample) -> Option<u32> {
        if !sample.editing || !sample.navigation || sample.toggled {
            return None;
        }
        if self.telemetry_page() {
            let move_cursor = sample.vertical_due(&mut self.hold);
            if move_cursor {
                let previous = self.telemetry_scroll;
                self.telemetry_scroll = if sample.pad == DPAD_DOWN {
                    previous.saturating_add(1).min(Self::TELEMETRY_SCROLL_STEPS)
                } else {
                    previous.saturating_sub(1)
                };
                if previous != self.telemetry_scroll {
                    self.content_changed();
                }
            }
            return Some(sample.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        if !sample.allow_editing {
            return None;
        }
        let confirmation = self.catalog.as_ref().is_some_and(|c| matches!(c.mode, catalog::Mode::Delete))
            || self.editor_tool_title() == Some("Delete step?");
        if confirmation && matches!(sample.pad, DPAD_UP | DPAD_DOWN) {
            if sample.pad_pressed() || self.hold.step(sample.pad) {
                self.popup_scroll = if sample.pad == DPAD_DOWN { (self.popup_scroll + 1).min(8) }
                    else { self.popup_scroll.saturating_sub(1) };
                self.content_changed();
            }
            return Some(sample.consume(MAPPER_L));
        }
        if self.managing() {
            return Some(self.manage_page_input(presets, sample));
        }
        if self.recipe_editing && self.editor_command_active() {
            return self.editor_command_input(presets, sample);
        }
        self.mode_list_input(presets, sample.pad, sample.pressed).then(|| sample.consume(MAPPER_L))
    }

    pub(super) fn activate_menu_action(&mut self, presets: &MenuPresets, sample: &Sample, action: &str) {
        self.popup_scroll = 0;
        self.navigation_blocked |= sample.buttons & MAPPER_DPAD_BUTTONS;
        if action == "Save settings" && self.appearance_page() && !self.menu_hidden {
            self.save_settings_requested = true;
            return;
        }
        if self.tcp_page() {
            if action == "Toggle Live Editor" && !self.menu_hidden {
                self.editor_toggle_requested = true;
                self.telemetry_scroll = 0;
                return;
            }
            if matches!(action, "Toggle Assist sampling" | "Toggle TCP telemetry") && !self.menu_hidden {
                self.reader_toggle_requested = action == "Toggle Assist sampling";
                self.telemetry_toggle_requested = action == "Toggle TCP telemetry";
                self.telemetry_scroll = 0;
                return;
            }
        }
        if self.open_dropdown(action, presets) { return; }
        if matches!(action, "Steps" | "Sequence settings")
            && self.recipe_editing && !self.managing()
            && !self.editor_command_active()
        {
            if let (Some(slot), Some(editor)) = (self.row.slot(), self.editor.as_mut()) {
                let key = (slot as usize, self.choices[slot as usize]);
                if action == "Steps" { editor.focus_steps(key); } else { editor.focus_settings(key); }
            }
            return;
        }
        let mut command = *sample;
        command.pad = 0;
        let button = match action {
            "Back" => MAPPER_B,
            "Insert character" => MAPPER_X,
            "Save name" => MAPPER_Y,
            "Alphabet / term picker" => MAPPER_ZL,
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
            "Back" if self.editor_command_active() => {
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
            "Save all fighter edits" if sample.allow_editing => {
                self.save_all_requested = true;
                self.changed();
            }
            "Save fighter settings" => {
                self.tuning_save_requested = true;
                self.changed();
            }
            "Open rule list" => self.open_mode_list(self.row),
            "Confirm selected item / erase character" | "Insert character" | "Save name" | "Alphabet / term picker" => {
                self.manage_page_input(presets, &command);
            }
            "Test / stop sequence" if self.preview_allowed() => {
                self.toggle_recipe_test(presets);
            }
            "Edit sequence" | "Save sequence" if sample.allow_editing => {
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
            name if sample.allow_editing && SEQUENCE_ACTIONS.contains(&name) => {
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
            name if sample.allow_editing && self.recipe_editing && !self.managing() => {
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
                    if let Some(sequence) = self.clipboard.as_deref().copied() {
                        if editor.apply_generic_template(key, sequence) {
                            self.recipes_edited("Pasted sequence");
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
            _ => {}
        }
        // Internal command tokens are never physical holds.
        self.pad_quarantine &= !EDITOR_OWNED_BUTTONS;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_input_commands.rs"]
mod test_helpers;

#[cfg(test)]
#[test]
fn top_level_commands_are_unique_and_do_not_repeat_navigation() {
    let mut menu = MenuSelection::default();
    for page in MenuSelection::PAGE_ORDER {
        menu.set_training_category(page);
        let rows: Vec<_> = menu.visible_rows().chain(std::iter::once(menu.row)).collect();
        for row in rows {
            menu.row = row;
            let labels = menu.command_labels();
            for (i, label) in labels.iter().enumerate() {
                assert!(!matches!(label.as_str(), "Back" | "Pages" | "Dismiss"));
                assert!(!labels[..i].contains(label), "page {page}: {label}");
            }
        }
    }
}
