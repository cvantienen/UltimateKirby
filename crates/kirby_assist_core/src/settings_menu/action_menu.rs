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
        if self.recipe_editing && !self.managing() && !self.editor.as_ref().is_some_and(|e| e.command_active()) {
            let draft = self.row.slot().and_then(|slot| {
                let key = (slot as usize, self.choices[slot as usize]);
                self.editor.as_ref().filter(|e| e.has(key)).map(|e| (e, key))
            });
            match self.command_group {
                None => {}
                Some(CommandGroup::Sequence) => {
                    if let Some((editor, key)) = draft {
                        let list = editor.step_list_focused();
                        if list { actions.push("Steps"); }
                        if editor.picker_field(key) { actions.push("Confirm focused item"); }
                        actions.push("Save sequence");
                        if self.preview_allowed() { actions.push("Test / stop sequence"); }
                        if !list { actions.push("Steps"); }
                        actions.push("Sequence settings");
                        if editor.tool_available(key, "Undo last edit") { actions.push("Undo last edit"); }
                    } else {
                        actions.extend(["Confirm focused item", "Save sequence", "New sequence"]);
                    }
                    actions.extend(["Close editor", "Back"]);
                    return actions;
                }
                Some(CommandGroup::Step) => {
                    if let Some((editor, key)) = draft {
                        actions.extend(["Previous step", "Next step"]);
                        actions.extend(editor::TOOLS.iter().copied().filter(|tool| editor.tool_available(key, tool)));
                    } else {
                        actions.push("Confirm focused item");
                    }
                    actions.push("Back");
                    return actions;
                }
                Some(CommandGroup::More) => {
                    if self.assist_rule_page() {
                        actions.extend(["Rename rule", "Delete rule"]);
                    } else {
                        actions.extend(SEQUENCE_ACTIONS.into_iter().filter(|name| draft.is_some()
                            || !matches!(*name, "Rename sequence" | "Delete sequence")));
                    }
                    actions.push("Back");
                    return actions;
                }
            }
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
            return if self.editor.as_ref().is_some_and(|e| e.confirm_label() == "Delete step") {
                vec!["Back", "Confirm focused item"]
            } else { vec!["Confirm focused item", "Back"] };
        }
        if self.battle_logs_page() {
            actions.extend(Self::BATTLE_LOG_SECTIONS);
        }
        if self.appearance_page() {
            actions.push(if self.appearance_advanced { "Basic appearance" } else { "Advanced appearance" });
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
        if Self::page_link(self.row) && !self.tuning_page { actions.push("Open selected page"); }
        self.append_page_actions(&mut actions);
        actions.push("Dismiss");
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
            "Steps" if self.editor.as_ref().is_some_and(|e| e.step_list_focused()) => "Edit step fields",
            "Steps" => "Browse steps",
            "Dismiss" => "Back",
            "Confirm focused item" if self.mode_rule_list => "Open highlighted rule",
            "Confirm focused item" if self.row.slot().is_some_and(|slot| slot.is_button()
                && self.editor.as_ref().is_none_or(|e| !e.has((slot as usize, self.choices[slot as usize])))) => "Switch to custom sequence",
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
            "Back" if self.managing() => "Cancel",
            "Back" if self.command_group.is_some() => "Return to fields",
            "Back" if self.mode_rule_list => "Back",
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

    pub fn tool_tab(&self) -> Option<usize> {
        self.command_group.map(|group| group as usize)
    }

    fn close_toolbar(&mut self) {
        self.menu_action_cursor = None;
        self.command_group = None;
        self.hold.reset();
    }

    fn focus_pages(&mut self) {
        self.close_toolbar();
        self.tab_cursor = self.current_page();
        self.training_tab_focus = true;
        self.page_hold = None;
        self.content_changed();
    }

    // A click is committed on release. A long press can never also fire Save or Delete.
    pub(super) fn toolbar_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if s.pressed & MENU_STICK_CLICK != 0 && s.pad == 0 {
            self.page_hold = Some(std::time::Instant::now());
            self.pad_quarantine |= MENU_STICK_CLICK;
        }
        let mut select = false;
        if let Some(start) = self.page_hold {
            if start.elapsed().as_millis() >= 350 {
                self.focus_pages();
                return Some(s.consume(MAPPER_L));
            }
            if s.buttons & MENU_STICK_CLICK != 0 {
                return Some(s.consume(MAPPER_L));
            }
            self.page_hold = None;
            select = s.pad == 0;
        }
        let forward = matches!(s.pad, DPAD_RIGHT | DPAD_DOWN);
        if self.training_tab_focus {
            if select {
                if self.tab_cursor as usize == Self::PAGE_ORDER.len() {
                    self.training_tab_focus = false;
                } else {
                    self.set_training_category(self.tab_cursor);
                }
            } else if s.pad_pressed() {
                self.tab_cursor = cycle(self.tab_cursor as usize, Self::PAGE_ORDER.len() + 1, forward) as u8;
            } else {
                return Some(s.consume(MAPPER_L));
            }
        } else if let Some(cursor) = self.menu_action_cursor {
            let vertical = matches!(s.pad, DPAD_UP | DPAD_DOWN);
            let repeat = self.hold.step(if vertical { s.pad } else { 0 });
            if select {
                let action = self.menu_actions().get(cursor).copied();
                let tools = self.command_group.is_some();
                self.close_toolbar();
                match action {
                    Some("Back") if tools => (),
                    Some("Dismiss") | None => (),
                    Some("Close editor") => self.activate_menu_action(presets, s, "Back"),
                    Some(name) => self.activate_menu_action(presets, s, name),
                }
            } else if vertical && (s.pad_pressed() || repeat) {
                self.menu_action_cursor = Some(cycle(cursor, self.menu_actions().len(), forward));
            } else if s.pad_pressed() && self.command_group.is_some() {
                let tabs = [CommandGroup::Sequence, CommandGroup::Step, CommandGroup::More];
                self.command_group = Some(tabs[cycle(self.tool_tab()?, tabs.len(), forward)]);
                self.menu_action_cursor = Some(0);
            } else {
                return Some(s.consume(MAPPER_L));
            }
        } else if select {
            if self.appearance_page() && self.appearance_row >= 12 {
                self.apply_appearance_action();
            } else {
                self.menu_action_cursor = Some(0);
                let tools = self.recipe_editing && !self.managing()
                    && !self.editor.as_ref().is_some_and(|e| e.command_active());
                self.command_group = tools.then_some(CommandGroup::Sequence);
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
        if self.battle_logs_page() && !self.training_tab_focus {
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
        self.navigation_blocked |= s.buttons & MAPPER_DPAD_BUTTONS;
        if self.battle_logs_page() {
            if let Some(section) = Self::BATTLE_LOG_SECTIONS.iter().position(|&name| action == name) {
                self.battle_log_section = section;
                self.battle_log_scroll = 0;
                return;
            }
        }
        if matches!(action, "Advanced appearance" | "Basic appearance") {
            self.set_appearance_advanced(action == "Advanced appearance");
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
