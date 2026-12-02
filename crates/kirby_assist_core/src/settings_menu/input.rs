//! One mapper sample in, the buttons the menu consumes out. The state machine
//! is split by input mode; each phase either handles the sample and returns its
//! consumed-button mask or declines with `None` so the next phase can run.
use super::*;

/// Editing commands other than the separate test/save buttons.
const EDITOR_BUTTONS: u32 = MAPPER_A | MAPPER_B | MAPPER_ZL | MAPPER_ZR | MAPPER_R;
/// Editor-owned commands, including test/save, quarantined through their release.
const EDITOR_OWNED_BUTTONS: u32 = EDITOR_BUTTONS | MAPPER_X | MAPPER_Y;

/// One controller sample shared by every input phase.
#[derive(Clone, Copy)]
struct Sample {
    /// Runtime buttons value used by Sample..
    buttons: u32,
    /// Runtime pressed value used by Sample..
    pressed: u32,
    /// Directions this page owns; none on a lightweight page without the L modifier.
    directions: u32,
    /// Owned directions currently held.
    pad: u32,
    /// Direction quarantine as it was before this sample.
    quarantined: u32,
    /// Runtime toggled value used by Sample..
    toggled: bool,
    /// Runtime editing value used by Sample..
    editing: bool,
    /// Runtime allow editing value used by Sample..
    allow_editing: bool,
    navigation: bool,
}
impl Sample {
    /// Every phase hides the owned directions plus Minus and R3 from gameplay.
    fn consume(&self, extra: u32) -> u32 {
        self.directions | MAPPER_MINUS | MENU_STICK_CLICK | extra
    }
    /// Exactly one owned direction, newly pressed.
    fn pad_pressed(&self) -> bool {
        self.pad.count_ones() == 1 && self.pressed & self.pad != 0
    }
}

impl MenuSelection {
    fn command_buttons(&self, buttons: u32) -> u32 {
        buttons & !MAPPER_L
    }

    /// Minus opens ledge home or closes. R3 edits; page rows navigate directly.
    /// Visible D-pad navigation requires held L in every scene; otherwise
    /// custom D-pad inputs remain gameplay controls.
    pub fn input(&mut self, buttons: u32, presets: &MenuPresets) -> u32 {
        self.input_with_editing(buttons, presets, true)
    }
    /// Runtime scene permission; saved recipes and mode/choice controls remain usable.
    pub fn input_with_editing(
        &mut self,
        buttons: u32,
        presets: &MenuPresets,
        allow_editing: bool,
    ) -> u32 {
        let navigating = !self.menu_hidden && buttons & MAPPER_L != 0;
        let mask = self.input_menu_sample(buttons, presets, allow_editing);
        if navigating || buttons & MAPPER_MINUS != 0 {
            self.pad_quarantine &= MAPPER_L | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK;
            self.binding_ready &= !MENU_STICK_CLICK;
            mask & (MAPPER_L | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MAPPER_MINUS
                | if buttons & MAPPER_DPAD_BUTTONS != 0 { MAPPER_R } else { 0 })
        } else {
            mask
        }
    }

    fn input_menu_sample(
        &mut self,
        buttons: u32,
        presets: &MenuPresets,
        allow_editing: bool,
    ) -> u32 {
        let permission_changed = self.unified && self.menu_editing_allowed != allow_editing;
        self.menu_editing_allowed = allow_editing;
        self.appearance_save_requested = false;
        self.browse_fighter_requested = None;
        self.lan_toggle_requested = false;
        self.lan_receive_requested = false;
        self.telemetry_toggle_requested = false;
        if self.rule_binding_stamp != Some(self.recipe_revision) {
            self.refresh_rule_bindings(presets, buttons);
            self.rule_binding_stamp = Some(self.recipe_revision);
        }
        let was_navigation_modifier = self.binding_physical
            & self.binding_layout.physical_buttons(MAPPER_L) != 0
            && (!self.menu_hidden || self.pad_quarantine & MAPPER_DPAD_BUTTONS != 0);
        self.capture_binding_input(buttons, presets);
        if was_navigation_modifier
            && self.binding_physical & self.binding_layout.physical_buttons(MAPPER_L) == 0
            && self.binding_physical & MAPPER_DPAD_BUTTONS != 0
        {
            let held_dpad = self.binding_physical & MAPPER_DPAD_BUTTONS;
            self.binding_pressed |= held_dpad;
            self.binding_ready |= held_dpad;
            self.pad_quarantine &= !held_dpad;
        }
        let native = self.native_buttons(buttons);
        let ledge_held = self.binding_physical
            & self.binding_layout.physical_buttons(MAPPER_L)
            != 0;
        self.binding_ledge_previous = Some(ledge_held);
        let buttons = if !self.menu_hidden && buttons & MAPPER_L != 0
            || buttons & MAPPER_MINUS != 0
        {
            buttons & (MAPPER_L | MAPPER_R | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MAPPER_MINUS | MAPPER_PLUS)
        } else if self.menu_hidden && buttons & MAPPER_MINUS == 0 {
            native
        } else {
            buttons
        };
        let cancel_editor = self.sync_scene(presets, allow_editing);
        if permission_changed {
            self.content_changed();
        }
        let mut s = self.begin_sample(
            presets,
            buttons,
            allow_editing,
            cancel_editor,
        );
        if s.toggled {
            self.toggle_menu();
        }
        s.editing = !self.menu_hidden;
        if s.navigation {
            self.pad_quarantine |= s.pad;
        }
        if !s.navigation && !s.toggled {
            if self.quick_menu && self.preview_slot.is_some()
                && s.pressed & (MAPPER_Y | MAPPER_A | MAPPER_B | MAPPER_PLUS) != 0
                && !self.binding_starts_blocked
            {
                self.changed();
            }
            let bound = self.process_bindings(presets, s.buttons, s.pressed, true, s.quarantined);
            self.trigger_ready |= !s.buttons & (MAPPER_L | bindings::BUTTON_MASK);
            return bound | self.button_latch | self.pad_quarantine | MAPPER_MINUS;
        }
        if let Some(mask) = self.navigation_input(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.menu_action_input(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.details_input(&s) {
            return mask;
        }
        if let Some(mask) = self.lightweight_page_switch(&s) {
            return mask;
        }
        if let Some(mask) = self.training_category_input(&s) {
            return mask;
        }
        if s.editing && self.logs_page() {
            if s.navigation && !self.training_tab_focus {
                if s.pressed & MAPPER_B != 0 {
                    self.training_tab_focus = true;
                    self.pad_quarantine |= MAPPER_B;
                    self.view_changed();
                } else if !s.toggled && s.pressed & MAPPER_A != 0 {
                    self.logging_toggle_requested = true;
                    self.pad_quarantine |= MAPPER_A;
                    self.view_changed();
                } else if s.pad_pressed() && s.pad == DPAD_UP {
                    self.logs_offset = (self.logs_offset + 1).min(3);
                    self.view_changed();
                } else if s.pad_pressed() && s.pad == DPAD_DOWN {
                    self.logs_offset = self.logs_offset.saturating_sub(1);
                    self.view_changed();
                } else if s.pad_pressed() && s.pad == DPAD_RIGHT {
                    self.logs_offset = 0;
                    self.view_changed();
                }
                self.pad_quarantine |= s.pad;
            }
            let bound = self.process_bindings(
                presets, s.buttons, s.pressed, !s.navigation && !s.toggled, s.quarantined,
            );
            return s.consume(bound | s.quarantined | self.pad_quarantine);
        }
        if let Some(mask) = self.mode_shortcuts(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.page_shortcuts(&s) {
            return mask;
        }
        if s.editing && !self.lightweight && !self.recipe_editing && s.pad != 0 {
            self.pad_quarantine |= s.buttons & MAPPER_R;
        }
        if self.unified && !s.editing && !s.toggled {
            let bound = self.process_bindings(
                presets,
                s.buttons,
                s.pressed,
                !s.navigation,
                s.quarantined,
            );
            return self.page_mask(&s, bound);
        }
        if s.editing && self.appearance_page() && !s.navigation {
            let bound = self.process_bindings(presets, s.buttons, s.pressed, !s.toggled, s.quarantined);
            return s.consume(bound | s.quarantined | self.pad_quarantine);
        }
        if let Some(mask) = self.appearance_input(s.buttons, s.pressed, s.pad) {
            return mask;
        }
        if let Some(mask) = self.network_input(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.tuning_input(&s) {
            return mask;
        }
        self.arm_recipe_open(&s);
        let dpad_gameplay = !s.navigation && s.buttons & MAPPER_DPAD_BUTTONS != 0;
        let released_navigation_dpad = (self.lightweight || self.unified)
            && s.buttons & MAPPER_DPAD_BUTTONS != 0
            && self.binding_pressed & MAPPER_DPAD_BUTTONS != 0;
        let bound = self.process_bindings(
            presets,
            s.buttons,
            s.pressed,
            (!s.editing
                || self.lightweight && !s.navigation
                || dpad_gameplay
                || released_navigation_dpad)
                && !s.toggled,
            s.quarantined,
        );
        if s.editing && (self.quick_menu || self.lightweight && self.modes_menu) {
            return if self.lightweight {
                self.lightweight_page_input(presets, &s, bound)
            } else {
                self.quick_page_input(presets, &s, bound)
            };
        }
        if let Some(mask) = self.editor_input(presets, &s) {
            return mask;
        }
        self.page_input(presets, &s, bound)
    }

    pub(super) fn menu_action_labels(&self) -> Vec<&'static str> {
        let mut actions = vec!["Return to page", "Back", "Details"];
        if !self.lightweight { actions.push("Categories"); }
        if self.editor.as_ref().is_some_and(|editor| editor.command_active()) || self.mode_rule_list && !self.managing() {
            actions.push("Confirm focused item");
            if self.mode_rule_list && !self.managing() { actions.push("Manage focused rule"); }
            if self.recipe_editing { actions.extend(["Save sequence", "Test / stop sequence"]); }
        } else if self.lightweight {
            actions.extend(["Ledge page", "Button bindings", "Assist settings"]);
        } else if self.appearance_page() {
            actions.extend(["Restore appearance defaults", "Save appearance"]);
        } else if self.network_page() {
            actions.push("Toggle selected connection setting");
        } else if self.logs_page() {
            actions.push("Record / pause logs");
        } else if self.tuning_page && self.editing_allowed() {
            actions.extend(["Previous setting group", "Next setting group", "Restore selected setting", "Save fighter settings"]);
        } else if self.row.slot().is_some() && self.editing_allowed() {
            if self.managing() {
                actions.extend(["Confirm selected item / erase character", "Insert character", "Save name", "Alphabet / term picker"]);
            } else {
                actions.extend(["Edit sequence", "Manage recipe", "Test / stop sequence", "Save sequence"]);
                if self.recipe_editing {
                    actions.extend(["Step tools", "Previous step", "Next step", "Change focused field"]);
                    if self.mode_editor_origin.is_some() { actions.extend(["Previous rule", "Next rule"]); }
                }
            }
        } else if self.modes_menu && Self::mode_trigger(self.row).is_some() && self.editing_allowed() {
            actions.push("Open rule list");
        } else if Self::page_link(self.row) {
            actions.push("Open selected page");
        }
        actions
    }

    fn navigation_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if s.toggled {
            self.navigation_focus = None;
        }
        if self.training_tab_focus {
            self.navigation_focus = None;
            return None;
        }
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        if let Some(cursor) = self.navigation_focus {
            let repeated = self.hold.step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
            if s.pad_pressed() || repeated {
                if s.pad == DPAD_DOWN {
                    self.navigation_focus = None;
                } else if s.pad == DPAD_LEFT || s.pad == DPAD_RIGHT {
                    self.navigation_focus = Some(cycle(cursor, 3, s.pad == DPAD_RIGHT));
                }
                self.view_changed();
            } else if s.pressed & MENU_STICK_CLICK != 0 && s.pad == 0 {
                self.navigation_focus = None;
                self.hold.reset();
                match cursor {
                    0 => self.activate_menu_action(presets, s, "Back"),
                    1 => self.activate_menu_action(presets, s, "Categories"),
                    _ => self.menu_actions = Some(0),
                }
                self.content_changed();
            }
            return Some(s.consume(MAPPER_L));
        }
        let first = if self.training_tab_focus { self.training_category == 0 }
            else if self.menu_actions.is_some() { self.menu_actions == Some(0) }
            else if self.details_open || self.logs_page() { true }
            else if self.appearance_page() { self.appearance_row == 0 }
            else if self.network_page() { self.network_row == 0 }
            else if self.tuning_page { self.tuning_row == self.tuning_visible_index(0) }
            else if self.recipe_editing { self.editor.as_ref().is_some_and(|editor| editor.cursor == 0) }
            else { self.display_rows().iter().copied().find(|row| self.row_visible(*row)) == Some(self.row) };
        if first && s.buttons & MAPPER_R == 0 && s.pressed & MENU_STICK_CLICK == 0 && s.pad_pressed() && (s.pad == DPAD_UP && !self.logs_page() && !self.details_open
            || s.pad == DPAD_LEFT && (self.logs_page() || self.details_open)) {
            self.navigation_focus = Some(0);
            self.hold.reset();
            self.view_changed();
            return Some(s.consume(MAPPER_L));
        }
        None
    }

    fn menu_action_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        let select = s.pressed & MENU_STICK_CLICK != 0 && (s.pad == 0 || s.pad == DPAD_LEFT);
        if self.training_tab_focus {
            if select && s.pad == 0 {
                self.training_tab_focus = false;
                self.content_changed();
                self.pad_quarantine |= MENU_STICK_CLICK;
                return Some(s.consume(MAPPER_L));
            }
            return None;
        }
        if self.menu_actions.is_none() && select {
            if s.pad == DPAD_LEFT {
                self.menu_actions = Some(0);
                self.content_changed();
                self.pad_quarantine |= MENU_STICK_CLICK | s.pad;
                return Some(s.consume(MAPPER_L));
            }
            if self.training_tab_focus {
                self.training_tab_focus = false;
                self.view_changed();
            } else if self.details_open {
                self.details_open = false;
                self.content_changed();
            } else if Self::page_link(self.row) && !self.recipe_editing && !self.managing() {
                self.open_page(self.row);
            } else if self.editor.as_ref().is_some_and(|editor| editor.command_active()) {
                let mut confirm = *s;
                confirm.buttons = MAPPER_L | MAPPER_A;
                confirm.pressed = MAPPER_A;
                self.editor_command_input(presets, &confirm);
            } else if self.mode_rule_list && !self.managing() {
                self.mode_list_input(presets, MAPPER_A, MAPPER_A);
                self.content_changed();
            } else if self.recipe_editing && self.row.slot().is_some_and(|slot| {
                self.editor.as_ref().is_some_and(|editor| !editor.repeatable((slot as usize, self.choices[slot as usize])))
            }) {
                self.activate_menu_action(presets, s, "Change focused field");
            } else if self.appearance_page() && (self.appearance_row == 7 || self.appearance_row >= 9) {
                self.appearance_input(MAPPER_L | MAPPER_A, MAPPER_A, 0);
            } else if self.tuning_page && crate::fighter_tuning::Tuning::is_bool(self.tuning_row) {
                self.adjust_tuning(true);
                self.changed();
            } else if !self.recipe_editing && !self.appearance_page() && !self.network_page() && !self.tuning_page
                && !Self::page_link(self.row) && self.row.slot().is_none()
                && !self.logs_page()
            {
                self.adjust_mode(true);
                self.changed();
            } else if self.logs_page() {
                self.logging_toggle_requested = true;
                self.content_changed();
            } else if self.network_page() {
                let mut confirm = *s;
                confirm.buttons = MAPPER_L | MAPPER_A;
                confirm.pressed = MAPPER_A;
                self.network_input(presets, &confirm);
            } else {
                self.menu_actions = Some(0);
                self.content_changed();
            }
            self.pad_quarantine |= MENU_STICK_CLICK;
            return Some(s.consume(MAPPER_L));
        }
        let cursor = self.menu_actions?;
        let actions = self.menu_action_labels();
        let repeated = self.hold.step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
        if s.pad.count_ones() == 1 && (s.pad_pressed() || repeated) {
            self.menu_actions = Some(cycle(cursor, actions.len(), s.pad == DPAD_DOWN || s.pad == DPAD_RIGHT));
            self.view_changed();
        } else if select {
            let action = actions[cursor.min(actions.len() - 1)];
            self.menu_actions = None;
            self.hold.reset();
            self.activate_menu_action(presets, s, action);
            self.content_changed();
        }
        self.pad_quarantine |= s.pad | (s.buttons & MENU_STICK_CLICK);
        Some(s.consume(MAPPER_L))
    }

    fn activate_menu_action(&mut self, presets: &MenuPresets, s: &Sample, action: &str) {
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
            "Return to page" => {},
            "Manage focused rule" => { self.mode_list_input(presets, MAPPER_Y, MAPPER_Y); }
            "Confirm focused item" if self.mode_rule_list => { self.mode_list_input(presets, MAPPER_A, MAPPER_A); }
            "Confirm focused item" => { self.editor_command_input(presets, &command); }
            "Details" => {
                self.details_open = true;
                self.details_session = self.details_session.wrapping_add(1);
                self.details_scroll = 0;
            }
            "Categories" => {
                self.details_open = false;
                self.menu_actions = None;
                if self.recipe_editing || self.managing() || self.mode_rule_list {
                    self.set_training_category(self.training_category);
                }
                self.training_tab_focus = true;
            }
            "Open selected page" => self.open_page(self.row),
            "Ledge page" => self.open_page(MenuRow::LedgePage),
            "Button bindings" => self.open_page(MenuRow::ButtonsPage),
            "Assist settings" => self.open_page(MenuRow::ModesPage),
            "Back" if self.details_open => { self.details_open = false; }
            "Back" if self.menu_actions.is_some() => { self.menu_actions = None; }
            "Back" if self.editor.as_ref().is_some_and(|editor| editor.command_active()) => { self.editor_command_input(presets, &command); }
            "Back" if self.managing() => { self.manage_page_input(presets, &command); }
            "Back" if self.mode_rule_list => { self.mode_list_input(presets, MAPPER_B, MAPPER_B); }
            "Back" if self.recipe_editing => { self.show_quick(); }
            "Back" if self.lightweight => { self.open_page(MenuRow::LedgePage); }
            "Back" => { self.training_tab_focus = true; }
            "Record / pause logs" => self.logging_toggle_requested = true,
            "Restore appearance defaults" => {
                self.appearance = Appearance::default();
                self.appearance_status = Some("Defaults restored - select Save appearance".into());
            }
            "Save appearance" => self.appearance_save_requested = true,
            "Toggle selected connection setting" => { self.network_input(presets, &command); }
            "Previous setting group" | "Next setting group" => self.change_tuning_group(action == "Next setting group"),
            "Restore selected setting" | "Save fighter settings" => { self.tuning_input(&command); }
            "Edit sequence" => {
                if !self.recipe_editing {
                    self.quick_menu = false;
                    self.toggle_recipe_editor(presets);
                }
            }
            "Open rule list" => self.open_mode_list(presets, self.row),
            "Manage recipe" => { self.manage_page_input(presets, &command); }
            "Test / stop sequence" => { self.test_press(presets, &command); }
            "Save sequence" => {
                if !self.recipe_editing {
                    self.quick_menu = false;
                    if let Some(slot) = self.row.slot() { self.open_editor(presets, slot); }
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
                    if self.editor.as_mut().is_some_and(|editor| editor.adjust(key, true)) {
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
            "Previous step" | "Next step" => { self.editor_command_input(presets, &command); }
            "Alphabet / term picker" => {
                command.buttons = MAPPER_L | MAPPER_ZL;
                command.pressed = MAPPER_ZL;
                self.manage_page_input(presets, &command);
            }
            "Confirm selected item / erase character" | "Insert character" | "Save name" => { self.manage_page_input(presets, &command); }
            _ => {},
        }
    }

    fn details_input(&mut self, s: &Sample) -> Option<u32> {
        if !s.editing || !s.navigation || s.toggled {
            return None;
        }
        let chord = MAPPER_L | MAPPER_R | MAPPER_B;
        if s.buttons == chord && s.pressed & MAPPER_B != 0 {
            self.details_open = !self.details_open;
            if self.details_open {
                self.details_session = self.details_session.wrapping_add(1);
                self.details_scroll = 0;
            }
            self.hold.reset();
            self.pad_quarantine |= MAPPER_R | MAPPER_B;
            self.content_changed();
        } else if self.details_open {
            if s.pressed & MAPPER_B != 0 {
                self.details_open = false;
                self.hold.reset();
                self.content_changed();
            } else {
                let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
                let repeated = self.hold.step(if vertical { s.pad } else { 0 });
                if vertical && (s.pad_pressed() || repeated) {
                    self.details_scroll = self.details_scroll.wrapping_add(
                        if s.pad == DPAD_DOWN { 1 } else { -1 });
                    self.view_changed();
                }
            }
            self.pad_quarantine |= s.buttons & (EDITOR_OWNED_BUTTONS | MENU_STICK_CLICK | MENU_L3);
        } else {
            return None;
        }
        Some(s.consume(MAPPER_L | (self.pad_quarantine & !MAPPER_L)))
    }

    /// Resolve the scene's layout (Training editor vs lightweight selector) on
    /// the first sample after entry or a scene change. Returns whether leaving
    /// Training cancels tools that were still open.
    fn sync_scene(&mut self, presets: &MenuPresets, allow_editing: bool) -> bool {
        if self.unified {
            if !allow_editing {
                self.lan_enabled = false;
                self.lan_receiving = false;
                self.lan_status = None;
            }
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
    fn training_tools_open(&self) -> bool {
        self.preview_slot.is_some()
            || self.held_binding.is_some()
            || self.recipe_editing
            || self.tuning_page
            || self.network_page()
            || self.mode_editor_origin.is_some()
            || self.managing()
            || self.editor.as_ref().is_some_and(|e| e.command_active())
    }
    /// Updates the `change_layout` state using the supplied inputs.
    fn change_layout(&mut self, presets: &MenuPresets, allow_editing: bool) {
        self.lightweight = !allow_editing;
        if self.lightweight {
            self.lan_enabled = false;
            self.lan_receiving = false;
            self.lan_status = None;
            if !self.unified {
                self.telemetry_enabled = false;
                self.telemetry_status = None;
            }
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
    fn begin_sample(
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
        let pressed = buttons & !previous;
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
    fn toggle_menu(&mut self) {
        if self.menu_hidden {
            if !self.training_categories_active && !self.quick_menu && !self.button_menu && !self.modes_menu {
                self.quick_menu = true;
                self.row = MenuRow::Neutral;
                if self.unified || self.browsing_without_fighter {
                    self.set_training_category(0);
                    self.quick_menu = true;
                    self.training_tab_focus = true;
                }
            }
            self.menu_hidden = false;
        } else {
            self.menu_hidden = true;
            self.details_open = false;
        }
        self.menu_actions = None;
        self.view_changed();
    }
    /// Lightweight L+R3 cycles ledge, button bindings, and assist settings.
    /// It never allocates an editor or opens list-management tools.
    fn lightweight_page_switch(&mut self, s: &Sample) -> Option<u32> {
        if !(self.lightweight
            && s.editing
            && !s.toggled
            && s.navigation
            && s.pressed & MENU_STICK_CLICK != 0
            && s.pad == 0)
        {
            return None;
        }
        self.open_page(match (self.button_menu, self.modes_menu) {
            (true, false) => MenuRow::ModesPage,
            (false, true) => MenuRow::LedgePage,
            (false, false) => MenuRow::ButtonsPage,
            (true, true) => unreachable!("menu pages are mutually exclusive"),
        });
        self.pad_quarantine |= s.buttons & bindings::BUTTON_MASK;
        Some(s.consume(MAPPER_L | (self.pad_quarantine & MAPPER_DPAD_BUTTONS)))
    }
    /// Assist rule lists and the R+Left/Right rule switch inside a rule editor.
    fn mode_shortcuts(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !(s.editing && s.allow_editing && !s.toggled) {
            return None;
        }
        if self.mode_list_input(presets, s.buttons, s.pressed) {
            return Some(s.consume(s.buttons | MENU_L3 | s.quarantined | self.pad_quarantine));
        }
        if s.pressed & (MENU_STICK_CLICK | MENU_L3) != 0
            && self.modes_menu
            && !self.tuning_page
            && Self::mode_trigger(self.row).is_some()
        {
            self.open_mode_list(presets, self.row);
            self.content_changed();
            return Some(s.consume(MAPPER_L));
        }
        None
    }
    /// A, R3 or a side press on a page link opens that page.
    fn page_shortcuts(&mut self, s: &Sample) -> Option<u32> {
        if !s.editing || s.toggled || self.tuning_page || self.network_page() {
            return None;
        }
        if self.training_categories_active && Self::page_link(self.row) {
            return None;
        }
        if Self::page_link(self.row) {
            let confirm = !self.lightweight
                && !self.recipe_editing
                && s.pad == 0
                && s.pressed & (MAPPER_A | MENU_STICK_CLICK) != 0;
            if confirm {
                self.open_page(self.row);
                self.pad_quarantine |= s.pad | (s.buttons & (MAPPER_A | MENU_STICK_CLICK));
                return Some(s.consume(MAPPER_X | MAPPER_L | MAPPER_A));
            }
        }
        if s.allow_editing
            && self.row == MenuRow::FighterSettings
            && s.pressed & MENU_STICK_CLICK != 0
        {
            self.open_page(MenuRow::FighterSettings);
            return Some(s.consume(MAPPER_L | MAPPER_X | MAPPER_Y));
        }
        None
    }
    fn network_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !(s.editing && self.network_page()) {
            return None;
        }
        if self.unified && !s.navigation {
            let bound = self.process_bindings(
                presets, s.buttons, s.pressed, !s.toggled, s.quarantined,
            );
            return Some(s.consume(bound | s.quarantined | self.pad_quarantine));
        }
        let repeat = self.hold.step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
        if s.pressed & (MAPPER_B | MENU_STICK_CLICK) != 0 {
            self.set_training_category(0);
        } else if !s.toggled && (s.pressed & MAPPER_A != 0) {
            match self.network_row {
                0 if s.allow_editing => self.lan_toggle_requested = true,
                1 if s.allow_editing => self.lan_receive_requested = true,
                2 if !self.unified || s.navigation => self.telemetry_toggle_requested = true,
                3 if !self.unified || s.navigation => self.log_stream_toggle_requested = true,
                _ => {},
            }
            self.changed();
        } else if !s.toggled && (s.pad_pressed() || repeat) && s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
            self.network_row = cycle(self.network_row, 4, s.pad == DPAD_DOWN);
            self.view_changed();
        }
        self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
        Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS))
    }

    /// Returns an optional `tuning_input` value.
    fn tuning_input(&mut self, s: &Sample) -> Option<u32> {
        if !(s.editing && s.allow_editing && self.tuning_page) {
            return None;
        }
        if !(0..crate::fighter_tuning::COUNT).any(|i| self.tuning_group_visible(i)) {
            self.change_tuning_group(true);
        }
        self.tuning_row = self.tuning_visible_index(self.tuning_row);
        if s.buttons & (MAPPER_L | MAPPER_R) == (MAPPER_L | MAPPER_R) && s.pad & DPAD_SIDES != 0 {
            if !s.toggled
                && s.pad_pressed()
                && s.buttons & ((EDITOR_OWNED_BUTTONS & !MAPPER_R) | MENU_STICK_CLICK | MENU_L3) == 0
            {
                self.change_tuning_group(s.pad == DPAD_RIGHT);
            }
            self.tuning_group_direction |= s.pad;
            self.pad_quarantine |= s.pad | (s.buttons & EDITOR_OWNED_BUTTONS);
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        // Releasing L while still holding a group-switch direction must not edit a value.
        if s.pad & self.tuning_group_direction != 0 {
            self.hold.reset();
            self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        let repeat = self
            .hold
            .step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
        if s.pressed & (MENU_STICK_CLICK | MAPPER_B) != 0 {
            self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
            self.open_page(MenuRow::LedgePage);
        } else if !s.toggled && (s.pad_pressed() || repeat) {
            if s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
                let steps = Self::navigation_steps(s.buttons);
                let initial_row = self.tuning_row;
                for _ in 0..steps {
                    let next = self.next_tuning_row(s.pad == DPAD_DOWN);
                    if next == initial_row {
                        break;
                    }
                    self.tuning_row = next;
                }
            } else if self.tuning_row < crate::fighter_tuning::COUNT
                && !crate::fighter_tuning::Tuning::is_bool(self.tuning_row)
            {
                self.adjust_tuning(s.pad == DPAD_RIGHT);
            }
            if s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
                self.view_changed();
            } else {
                self.changed();
            }
        } else if s.pressed & MAPPER_X != 0 {
            self.tuning.0[self.tuning_row] = None;
            self.recipes_edited("Default restored — Y: Save");
            self.changed();
        } else if s.pressed & MAPPER_Y != 0 {
            self.tuning_save_requested = self.command_buttons(s.buttons) == MAPPER_Y;
            if !self.tuning_save_requested {
                self.save_status = Some("Release other buttons, then press Y to save".into());
            }
            self.changed();
        }
        self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
        Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS))
    }
    /// Next visible fighter-setting row, wrapping; stays put when none is visible.
    fn next_tuning_row(&self, forward: bool) -> usize {
        let mut row = self.tuning_row;
        let count = crate::fighter_tuning::COUNT;
        for _ in 0..count {
            row = cycle(row, count, forward);
            if self.tuning_group_visible(row) {
                return row;
            }
        }
        self.tuning_row
    }
    /// Updates the `adjust_tuning` state using the supplied inputs.
    fn adjust_tuning(&mut self, increase: bool) {
        let i = self.tuning_row;
        let (lo, hi, step) = crate::fighter_tuning::Tuning::bounds(i);
        let value = self.tuning.0[i].unwrap_or(self.tuning_values[i]);
        self.tuning.0[i] = Some((value + if increase { step } else { -step }).clamp(lo, hi));
        self.recipes_edited("Unsaved fighter settings — Y: Save");
    }
    /// R3 on a compact row opens its recipe editor instead of the compact page.
    fn arm_recipe_open(&mut self, s: &Sample) {
        if s.editing
            && s.allow_editing
            && !self.recipe_editing
            && !self.managing()
            && self.quick_menu
            && !s.toggled
            && self.row.slot().is_some()
            && s.pad == 0
            && s.pressed & MENU_STICK_CLICK != 0
            && s.buttons & (MAPPER_X | MAPPER_Y | MAPPER_PLUS | MAPPER_B | MAPPER_A) == 0
        {
            self.quick_menu = false;
        }
    }

    fn navigation_steps(buttons: u32) -> usize {
        if buttons & MAPPER_R != 0 {
            8
        } else {
            1
        }
    }

    /// Repeat rows and saved choices, but never repeatedly toggle an assist.
    fn row_repeat(&mut self, pad: u32) -> bool {
        if pad.count_ones() == 1 && (pad & (DPAD_UP | DPAD_DOWN) != 0 || self.row.slot().is_some())
        {
            self.hold.step(pad)
        } else {
            self.hold.reset();
            false
        }
    }
    /// The single direction a compact page acts on this sample (press or repeat).
    fn compact_direction(&mut self, s: &Sample) -> Option<u32> {
        if s.toggled {
            self.hold.reset();
            return None;
        }
        let repeat = self.row_repeat(s.pad);
        (s.pad.count_ones() == 1 && (s.pressed & s.pad != 0 || repeat)).then_some(s.pad)
    }
    /// The Match-only selector: no preview/editor/save controls; physical face
    /// buttons keep their normal behavior and navigation must not interrupt
    /// held-L ledge work.
    fn lightweight_page_input(&mut self, presets: &MenuPresets, s: &Sample, bound: u32) -> u32 {
        if let Some(pad) = self.compact_direction(s) {
            if pad & (DPAD_UP | DPAD_DOWN) != 0 {
                let before = self.row;
                self.navigate_row(pad == DPAD_DOWN);
                if self.row != before {
                    self.view_changed();
                }
            } else if let Some(slot) = self.row.slot() {
                let next = self.cycle_quick_choice(presets, slot, pad == DPAD_RIGHT);
                if next != self.choices[slot as usize] {
                    self.choices[slot as usize] = next;
                    self.changed();
                }
            }
        }
        self.trigger_ready |= !s.buttons & (MAPPER_L | bindings::BUTTON_MASK);
        self.button_latch
            | bound
            | s.consume(0)
            | ((s.quarantined | self.pad_quarantine) & MAPPER_DPAD_BUTTONS)
    }
    /// The Training compact page: choices per row, L3 test, no editing.
    fn quick_page_input(&mut self, presets: &MenuPresets, s: &Sample, bound: u32) -> u32 {
        // Ordinary gameplay buttons are not compact-menu controls. A manual
        // action cancels a test so its owned inputs cannot swallow that press.
        let manual = MAPPER_L | MAPPER_Y | MAPPER_A | MAPPER_B | MAPPER_PLUS;
        if self.preview_slot.is_some() && s.pressed & manual != 0 && !self.binding_starts_blocked {
            self.changed();
        }
        if let Some(pad) = self.compact_direction(s) {
            if pad & (DPAD_UP | DPAD_DOWN) != 0 {
                for _ in 0..Self::navigation_steps(s.buttons) {
                    self.navigate_row(pad == DPAD_DOWN);
                }
                self.view_changed();
            } else if let Some(slot) = self.row.slot() {
                let before = self.choices[slot as usize];
                for _ in 0..Self::navigation_steps(s.buttons) {
                    self.choices[slot as usize] =
                        self.cycle_quick_choice(presets, slot, pad == DPAD_RIGHT);
                }
                if self.choices[slot as usize] != before {
                    self.changed();
                }
            }
        }
        if !s.toggled
            && self.binding_pressed & MENU_L3 != 0
            && s.pad == 0
            && s.buttons & (manual | MENU_STICK_CLICK) == 0
        {
            self.toggle_compact_test(presets);
        }
        // Compact selection must preserve held-L autopilot, including
        // resuming after navigation. Y remains separate from this page.
        self.trigger_ready |= !s.buttons & (MAPPER_L | bindings::BUTTON_MASK);
        self.trigger_ready &= !MAPPER_Y;
        self.pad_quarantine |= self
            .binding_layout
            .binding_ownership(self.binding_physical & MENU_L3);
        self.button_latch
            | bound
            | s.consume(MENU_L3)
            | ((s.quarantined | self.pad_quarantine) & EDITOR_OWNED_BUTTONS)
    }
    /// L3 starts, or stops, a test of the selected recipe without opening the editor.
    fn toggle_compact_test(&mut self, presets: &MenuPresets) {
        let running = self.preview_slot.is_some();
        self.changed();
        if running {
            return;
        }
        if let Some(slot) = self.row.slot() {
            let selected = self.source(presets, slot, self.choices[slot as usize]);
            if selected.is_some_and(|source| source.builtin().is_none()) {
                self.preview_slot = Some(slot);
            }
        }
    }

    /// Recipe editor commands, its Back press and the list manager.
    fn editor_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !s.editing || self.unified && !s.allow_editing {
            return None;
        }
        // A modified Save press must explain why nothing was written. This
        // applies to picker/tools screens too, before they consume the input.
        if s.allow_editing
            && self.recipe_editing
            && !s.toggled
            && s.pressed & MAPPER_Y != 0
            && self.command_buttons(s.buttons) != MAPPER_Y
        {
            self.changed();
            self.save_status = Some("Release other buttons, then press Y to save".into());
            return Some(s.consume(MAPPER_Y | MAPPER_L));
        }
        if self.recipe_editing && !s.toggled && !self.managing() {
            if let Some(mask) = self.editor_command_input(presets, s) {
                return Some(mask);
            }
            if s.pressed & MAPPER_B != 0 {
                let builtin = self.row.slot().and_then(|slot| {
                    self.source(presets, slot, self.choices[slot as usize])
                        .and_then(|s| s.builtin())
                });
                if builtin.is_some() {
                    return Some(self.manage_page_input(presets, s));
                }
                self.show_quick();
                self.pad_quarantine |= s.buttons & EDITOR_OWNED_BUTTONS;
                return Some(s.consume(MAPPER_L | MAPPER_B | self.pad_quarantine));
            }
        }
        if !s.toggled && self.row.slot().is_some() && (self.managing() || s.pressed & MAPPER_B != 0)
        {
            return Some(self.manage_page_input(presets, s));
        }
        None
    }
    /// Editor-only commands: no allocations or label work on the idle path.
    fn editor_command_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        let slot = self.row.slot()?;
        let key = (slot as usize, self.choices[slot as usize]);
        let command_buttons = self.command_buttons(s.buttons);
        let command_pressed = self.command_buttons(s.pressed);
        let (ui_changed, mut recipe_changed) = self
            .editor
            .as_mut()
            .and_then(|e| e.command_input(key, command_buttons, command_pressed))?;
        recipe_changed |= self.service_editor_requests(presets, key);
        self.pad_quarantine |= s.buttons & (s.directions | EDITOR_OWNED_BUTTONS);
        self.hold.reset();
        if recipe_changed {
            self.recipes_edited("Unsaved changes — Y: Save");
            self.changed();
        } else if ui_changed {
            self.content_changed();
        }
        Some(s.consume(MAPPER_L | MAPPER_Y | MAPPER_X | EDITOR_BUTTONS))
    }
    /// Carry out what the editor asked of the menu while handling a command;
    /// true when a template rewrote the recipe.
    fn service_editor_requests(&mut self, presets: &MenuPresets, key: (usize, usize)) -> bool {
        let mut recipe_changed = false;
        if self.editor.as_mut().is_some_and(|e| e.take_copy_request()) {
            let sources = self.template_sources(presets, key);
            if let Some(editor) = self.editor.as_mut() {
                editor.set_copy_sources(sources);
                editor.set_copy_templates(presets.templates);
            }
        }
        if let Some((source_slot, source_index)) =
            self.editor.as_mut().and_then(|e| e.take_copy_apply())
        {
            let source = self
                .source(presets, source_slot, source_index)
                .map(|s| s.sequence());
            if let Some(editor) = self.editor.as_mut() {
                match source {
                    Some(source) => {
                        recipe_changed |= editor.apply_template(
                            key,
                            (source_slot as usize, source_index),
                            source,
                        );
                    }
                    None => editor.reject_copy(),
                }
            }
        }
        if let Some(index) = self.editor.as_mut().and_then(|e| e.take_template_apply()) {
            if let Some(editor) = self.editor.as_mut() {
                match presets.templates.get(index) {
                    Some(template) => {
                        recipe_changed |= editor.apply_generic_template(key, template.sequence);
                    }
                    None => editor.reject_copy(),
                }
            }
        }
        if self
            .editor
            .as_mut()
            .is_some_and(|e| e.take_manage_request())
        {
            self.manage_input(presets, MAPPER_B, MAPPER_B);
        }
        recipe_changed
    }
    /// Returns the `manage_page_input` result.
    fn manage_page_input(&mut self, presets: &MenuPresets, s: &Sample) -> u32 {
        let before = self.recipe_revision;
        let content_before = self.catalog.as_ref().map_or(0, |c| c.revision);
        self.manage_input(presets, self.command_buttons(s.buttons), self.command_buttons(s.pressed));
        let changed = before != self.recipe_revision || self.delete_requested || self.default_requested;
        self.pad_quarantine |= s.pad | (s.buttons & (MAPPER_X | EDITOR_BUTTONS));
        self.hold.reset();
        if changed {
            self.changed();
        } else if content_before != self.catalog.as_ref().map_or(0, |c| c.revision) {
            self.content_changed();
        }
        s.consume(MAPPER_L | MAPPER_Y | MAPPER_X | EDITOR_BUTTONS)
    }

    fn allowed_category(&self, mut category: u8, forward: bool, allow_editing: bool) -> u8 {
        while self.unified && !allow_editing && category == 4 {
            category = cycle(category as usize, Self::TRAINING_CATEGORIES.len(), forward) as u8;
        }
        category
    }

    fn training_category_input(&mut self, s: &Sample) -> Option<u32> {
        if !s.editing || !s.allow_editing && !self.unified
            || s.toggled
            || self.lightweight
            || self.managing()
            || self.recipe_editing && !self.tuning_page
            || self.mode_rule_list
            || self.mode_editor_origin.is_some()
        {
            return None;
        }
        let shoulders = MAPPER_ZL | MAPPER_ZR;
        if s.buttons & shoulders != 0
            && (s.buttons & shoulders).count_ones() == 1
            && s.pressed & shoulders != 0
            && s.navigation
            && s.buttons & !(shoulders | MAPPER_MINUS | MAPPER_L) == 0
        {
            let current = if self.training_categories_active {
                self.training_category as usize
            } else if self.tuning_page {
                4
            } else if self.button_menu {
                1
            } else if self.modes_menu {
                2
            } else {
                0
            };
            let next = cycle(
                current,
                Self::TRAINING_CATEGORIES.len(),
                s.buttons & MAPPER_ZR != 0,
            );
            let next = self.allowed_category(next as u8, s.buttons & MAPPER_ZR != 0, s.allow_editing);
            let categories = self.training_tab_focus;
            self.set_training_category(next);
            self.training_tab_focus = categories;
            self.pad_quarantine |= s.buttons & shoulders;
            return Some(s.consume(MAPPER_L | shoulders));
        }
        if self.training_tab_focus {
            let repeated = self.hold.step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
            if s.pad.count_ones() == 1 && (s.pad_pressed() || repeated) {
                let forward = s.pad == DPAD_RIGHT || s.pad == DPAD_DOWN;
                let next = cycle(
                    self.training_category as usize,
                    Self::TRAINING_CATEGORIES.len(),
                    forward,
                );
                let next = self.allowed_category(next as u8, forward, s.allow_editing);
                self.set_training_category(next);
                self.training_tab_focus = true;
            }
            self.pad_quarantine |= s.pad | (s.buttons & (EDITOR_OWNED_BUTTONS | MENU_L3));
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS | MENU_L3));
        }
        None
    }

    /// Full-page controls: R3 editor toggle, direction navigation, test and save.
    fn page_input(&mut self, presets: &MenuPresets, s: &Sample, bound: u32) -> u32 {
        if s.toggled || s.pressed & MENU_STICK_CLICK != 0 {
            self.hold.reset();
        }
        let cancels_test = MAPPER_L | MAPPER_PLUS | if s.editing { MAPPER_Y } else { 0 };
        if self.preview_slot.is_some()
            && s.pressed & cancels_test != 0
            && !((s.navigation || s.toggled) && s.pressed & (MAPPER_L | MAPPER_MINUS) != 0)
        {
            self.changed();
        }
        if s.editing && s.allow_editing && !s.toggled && s.pressed & MENU_STICK_CLICK != 0 {
            self.toggle_recipe_editor(presets);
        }
        if s.editing && self.recipe_editing && s.pressed & MAPPER_Y != 0 {
            if let Some(mask) = self.save_builtin_default(presets, s) {
                return mask;
            }
        }
        let repeat = self.recipe_editing && self.recipe_hold_repeat(s);
        let recipe_direction = s.editing
            && self.recipe_editing
            && !s.toggled
            && s.pad.count_ones() == 1
            && (s.pressed & s.pad != 0 || repeat);
        if recipe_direction {
            self.recipe_direction(s, repeat);
        } else if s.editing
            && !self.recipe_editing
            && (s.navigation || !self.unified && !self.lightweight)
            && self.compact_direction(s).is_some()
        {
            self.page_direction(presets, s);
        }
        if let Some(mask) = self.test_press(presets, s) {
            return mask;
        }
        if let Some(mask) = self.save_press(presets, s) {
            return mask;
        }
        self.page_mask(s, bound)
    }
    /// Toggles the recipe editor.
    fn toggle_recipe_editor(&mut self, presets: &MenuPresets) {
        if self.recipe_editing {
            self.mode_cursor_to_current(presets);
            self.show_quick();
        } else if let Some(slot) = self.row.slot() {
            self.open_editor(presets, slot);
            self.content_changed();
        }
    }
    /// Y on a built-in action saves it as the startup default; there is no recipe to write.
    fn save_builtin_default(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        let slot = self.row.slot()?;
        let selected = self.source(presets, slot, self.choices[slot as usize]);
        if !selected.is_some_and(|source| source.builtin().is_some()) {
            return None;
        }
        self.save_requested = self.command_buttons(s.buttons) == MAPPER_Y;
        self.default_requested = self.save_requested;
        self.changed();
        if !self.save_requested {
            self.save_status = Some("Release other buttons, then press Y to save".into());
        }
        Some(s.consume(MAPPER_Y))
    }
    /// Determines whether the `recipe_hold_repeat` condition holds.
    fn recipe_hold_repeat(&mut self, s: &Sample) -> bool {
        if s.editing
            && self.recipe_editing
            && !s.toggled
            && s.pad.count_ones() == 1
            && s.pressed & MENU_STICK_CLICK == 0
        {
            self.hold.step(s.pad)
        } else {
            self.hold.reset();
            false
        }
    }
    /// Left/Right adjust the focused editor field, Up/Down move between fields.
    fn recipe_direction(&mut self, s: &Sample, _repeat: bool) {
        let Some(slot) = self.row.slot() else {
            return;
        };
        let key = (slot as usize, self.choices[slot as usize]);
        let mut edited = false;
        if let Some(editor) = self.editor.as_mut() {
            if s.pad & DPAD_SIDES != 0 {
                edited =
                    editor.repeatable(key) && editor.adjust(key, s.pad == DPAD_RIGHT);
            } else {
                editor.navigate(key, s.pad == DPAD_DOWN);
            }
        }
        if edited {
            self.recipes_edited("Unsaved changes — Y: Save");
            self.trigger_ready &= !(MAPPER_L | MAPPER_Y);
            self.changed();
        } else {
            self.view_changed();
        }
    }
    /// Every selector uses Up/Down for rows and Left/Right for values.
    fn page_direction(&mut self, presets: &MenuPresets, s: &Sample) {
        let cursor_only = s.pad & (DPAD_UP | DPAD_DOWN) != 0;
        let positive = s.pad & (DPAD_DOWN | DPAD_RIGHT) != 0;
        if s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
            for _ in 0..Self::navigation_steps(s.buttons) {
                self.navigate_row(positive);
            }
        } else if let Some(slot) = self.row.slot() {
            for _ in 0..Self::navigation_steps(s.buttons) {
                self.choices[slot as usize] = self.cycle_choice(presets, slot, positive);
            }
        }
        if cursor_only {
            self.view_changed();
        } else {
            self.changed();
        }
    }
    /// X starts or stops a test of the selected recipe.
    fn test_press(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !(s.editing
            && (!self.unified || s.allow_editing)
            && !s.toggled
            && s.pressed & MAPPER_X != 0
            && self.command_buttons(s.buttons) & (MAPPER_L | MAPPER_Y | MAPPER_PLUS) == 0
            && s.pad == 0
            && s.pressed & MENU_STICK_CLICK == 0)
        {
            return None;
        }
        let slot = self.row.slot()?;
        let running = self.preview_slot.is_some();
        if !running {
            if let Some(error) = self.recipe_input_error(presets) {
                self.changed();
                self.save_status = Some(format!("Cannot test: {error}"));
                return Some(s.consume(MAPPER_X | MAPPER_L));
            }
        }
        self.changed();
        if !running {
            self.preview_slot = Some(slot);
        }
        self.trigger_ready &= !(MAPPER_L | MAPPER_Y);
        None
    }
    /// A clean Y press requests a save when the recipe validates.
    fn save_press(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !(s.editing
            && self.recipe_editing
            && !s.toggled
            && s.pressed & MAPPER_Y != 0
            && self.command_buttons(s.buttons) & (MAPPER_L | MAPPER_X | MAPPER_PLUS | MENU_STICK_CLICK) == 0
            && s.pad == 0)
        {
            return None;
        }
        self.changed();
        if let Some(error) = self.recipe_input_error(presets) {
            self.save_status = Some(format!("Cannot save: {error}"));
            return Some(s.consume(MAPPER_Y | MAPPER_L));
        }
        self.save_requested = self.row.slot().is_some();
        self.trigger_ready &= !(MAPPER_L | MAPPER_Y);
        None
    }
    /// Buttons the page consumes after all phases declined the sample.
    fn page_mask(&mut self, s: &Sample, bound: u32) -> u32 {
        if s.editing && self.row.slot().is_some() {
            self.pad_quarantine |= s.buttons & MAPPER_X;
        }
        // The editor's B is handled by its own phase above.
        let editor_buttons = if s.editing && self.recipe_editing {
            EDITOR_BUTTONS & !MAPPER_B
        } else {
            0
        };
        self.pad_quarantine |= s.buttons & editor_buttons;
        self.trigger_ready |= !s.buttons & (MAPPER_L | bindings::BUTTON_MASK);
        if !self.lightweight_navigation() {
            self.trigger_ready |= !self.binding_physical & MAPPER_L;
        }
        // Visible directions and their release edges cannot reach gameplay.
        // Hidden Left/Right/Down are reserved separately by the enabled tools.
        let held = s.quarantined | self.pad_quarantine;
        let mut mask = bound
            | editor_buttons
            | self.button_latch
            | MAPPER_MINUS
            | (held & (MAPPER_X | MAPPER_A | MAPPER_B | MAPPER_R | MAPPER_ZL | MAPPER_ZR));
        if s.editing {
            mask |= s.directions | MAPPER_Y | MENU_STICK_CLICK;
            if !self.lightweight_navigation() {
                mask |= MAPPER_L;
            }
            if self.row.slot().is_some() {
                mask |= MAPPER_X;
            }
        } else {
            mask |= held;
        }
        mask
    }
}
