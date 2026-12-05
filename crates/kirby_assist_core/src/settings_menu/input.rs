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

    /// Minus opens or closes the menu. Hold L for navigation and contextual
    /// commands; release L for gameplay, after used command buttons release.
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
        let navigating = !self.menu_hidden
            && self.binding_input.map_or(buttons, |(physical, _)| physical) & MAPPER_L != 0;
        let mask = self.input_menu_sample(buttons, presets, allow_editing);
        if navigating {
            self.binding_layout.binding_ownership(mask)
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
        if self.rule_binding_stamp != Some(self.recipe_revision) {
            self.refresh_rule_bindings(presets, buttons);
            self.rule_binding_stamp = Some(self.recipe_revision);
        }
        let was_navigation_modifier =
            self.binding_physical & self.binding_layout.physical_buttons(MAPPER_L) != 0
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
        let ledge_held =
            self.binding_physical & self.binding_layout.physical_buttons(MAPPER_L) != 0;
        self.binding_ledge_previous = Some(ledge_held);
        let buttons = if !self.menu_hidden && self.binding_physical & MAPPER_L != 0
            || buttons & MAPPER_MINUS != 0
        {
            self.binding_physical
                & (MAPPER_L
                    | MAPPER_DPAD_BUTTONS
                    | MENU_STICK_CLICK
                    | MAPPER_MINUS
                    | MAPPER_PLUS
                    | EDITOR_OWNED_BUTTONS)
        } else if self.menu_hidden && buttons & MAPPER_MINUS == 0 {
            native
        } else {
            buttons
        };
        let cancel_editor = self.sync_scene(presets, allow_editing);
        if permission_changed {
            self.content_changed();
        }
        let mut s = self.begin_sample(presets, buttons, allow_editing, cancel_editor);
        if s.toggled {
            self.toggle_menu();
        }
        s.editing = !self.menu_hidden;
        if s.navigation {
            self.pad_quarantine |= s.pad;
        }
        if !s.navigation && !s.toggled {
            if self.quick_menu
                && self.preview_slot.is_some()
                && s.pressed & (MAPPER_Y | MAPPER_A | MAPPER_B) != 0
                && !self.binding_starts_blocked
            {
                self.changed();
            }
            let bound = self.process_bindings(presets, s.buttons, s.pressed, true, s.quarantined);
            self.trigger_ready |= !s.buttons & (MAPPER_L | bindings::BUTTON_MASK);
            return bound | self.button_latch | self.pad_quarantine | MAPPER_MINUS;
        }
        if let Some(mask) = self.direct_page_input(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.training_category_input(&s) {
            return mask;
        }
        if let Some(mask) = self.mode_shortcuts(presets, &s) {
            return mask;
        }
        if s.editing && !self.lightweight && !self.recipe_editing && s.pad != 0 {
            self.pad_quarantine |= s.buttons & MAPPER_R;
        }
        if self.unified && !s.editing && !s.toggled {
            let bound =
                self.process_bindings(presets, s.buttons, s.pressed, !s.navigation, s.quarantined);
            return self.page_mask(&s, bound);
        }
        if s.editing && self.appearance_page() && !s.navigation {
            let bound =
                self.process_bindings(presets, s.buttons, s.pressed, !s.toggled, s.quarantined);
            return s.consume(bound | s.quarantined | self.pad_quarantine);
        }
        if let Some(mask) = self.appearance_input(s.buttons, s.pressed, s.pad) {
            return mask;
        }
        if let Some(mask) = self.tuning_input(&s) {
            return mask;
        }
        if s.editing
            && s.navigation
            && self.modes_menu
            && !self.mode_rule_list
            && self.row.slot().is_none()
            && (s.pad == DPAD_LEFT || s.pad == DPAD_RIGHT)
        {
            self.hold.reset();
            if !s.toggled && s.pad_pressed() {
                self.adjust_mode(s.pad == DPAD_RIGHT);
                self.changed();
            }
            self.pad_quarantine |= s.pad;
            return s.consume(MAPPER_L);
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

    fn direct_page_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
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
            } else if select && (self.appearance_row == 7 || self.appearance_row >= 8) {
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
            } else if select && crate::fighter_tuning::Tuning::is_bool(self.tuning_row) {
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
    pub(super) fn dispatch_test_command(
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
            "Return to page" => {}
            "Manage focused rule" => {
                self.mode_list_input(presets, MAPPER_Y, MAPPER_Y);
            }
            "Confirm focused item" if self.mode_rule_list => {
                self.mode_list_input(presets, MAPPER_A, MAPPER_A);
            }
            "Confirm focused item" => {
                self.editor_command_input(presets, &command);
            }
            "Categories" => {
                if self.recipe_editing || self.managing() || self.mode_rule_list {
                    self.set_training_category(self.training_category);
                }
                self.training_tab_focus = true;
            }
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
            "Back" => {
                self.training_tab_focus = true;
            }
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
    }

    /// Resolve the scene's layout (Training editor vs lightweight selector) on
    /// the first sample after entry or a scene change. Returns whether leaving
    /// Training cancels tools that were still open.
    fn sync_scene(&mut self, presets: &MenuPresets, allow_editing: bool) -> bool {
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
    fn training_tools_open(&self) -> bool {
        self.preview_slot.is_some()
            || self.held_binding.is_some()
            || self.recipe_editing
            || self.tuning_page
            || self.mode_editor_origin.is_some()
            || self.managing()
            || self.editor.as_ref().is_some_and(|e| e.command_active())
    }
    /// Updates the `change_layout` state using the supplied inputs.
    fn change_layout(&mut self, presets: &MenuPresets, allow_editing: bool) {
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
                    self.training_tab_focus = true;
                }
            }
            self.menu_hidden = false;
        } else {
            self.menu_hidden = true;
        }
        self.view_changed();
    }
    /// Assist rule lists and their menu-action commands.
    fn mode_shortcuts(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
        if !(s.editing && s.navigation && s.allow_editing && !s.toggled) {
            return None;
        }
        if self.mode_list_input(presets, s.buttons, s.pressed) {
            return Some(s.consume(MAPPER_L | s.quarantined | self.pad_quarantine));
        }
        None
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
            self.recipes_edited("Default restored — hold L + Y to save");
            self.changed();
        } else if s.pressed & MAPPER_Y != 0 {
            self.tuning_save_requested = self.command_buttons(s.buttons) == MAPPER_Y;
            if !self.tuning_save_requested {
                self.save_status = Some("Select Actions > Save fighter settings".into());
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
        self.recipes_edited("Unsaved fighter settings — hold L + Y to save");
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
            self.recipes_edited("Unsaved changes — hold L + Y to save");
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
        self.manage_input(
            presets,
            self.command_buttons(s.buttons),
            self.command_buttons(s.pressed),
        );
        let changed =
            before != self.recipe_revision || self.delete_requested || self.default_requested;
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
        if !s.editing
            || !s.allow_editing && !self.unified
            || s.toggled
            || self.lightweight
            || self.managing()
            || self.recipe_editing && !self.tuning_page
            || self.mode_rule_list
            || self.mode_editor_origin.is_some()
        {
            return None;
        }
        if self.training_tab_focus {
            let vertical = s.pad == DPAD_UP || s.pad == DPAD_DOWN;
            let repeated = self.hold.step(if vertical { s.pad } else { 0 });
            if vertical && (s.pad_pressed() || repeated) {
                let forward = s.pad == DPAD_DOWN;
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

    /// Full-page controls: D-pad navigation and contextual controller commands.
    fn page_input(&mut self, presets: &MenuPresets, s: &Sample, bound: u32) -> u32 {
        if s.toggled || s.pressed & MENU_STICK_CLICK != 0 {
            self.hold.reset();
        }
        let cancels_test = MAPPER_L | if s.editing { MAPPER_Y } else { 0 };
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
                edited = editor.repeatable(key) && editor.adjust(key, s.pad == DPAD_RIGHT);
            } else {
                editor.navigate(key, s.pad == DPAD_DOWN);
            }
        }
        if edited {
            self.recipes_edited("Unsaved changes — hold L + Y to save");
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
            && self.command_buttons(s.buttons)
                & (MAPPER_L | MAPPER_X | MAPPER_PLUS | MENU_STICK_CLICK)
                == 0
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
