//! One mapper sample in, the buttons the menu consumes out. The state machine
//! is split by input mode; each phase either handles the sample and returns its
//! consumed-button mask or declines with `None` so the next phase can run.
use super::*;

#[path = "input/commands.rs"]
mod commands;
#[path = "input/editor.rs"]
mod editor_commands;
#[path = "input/navigation.rs"]
mod navigation;

/// Editing commands other than the separate test/save buttons.
const EDITOR_BUTTONS: u32 = MAPPER_A | MAPPER_B | MAPPER_ZL | MAPPER_ZR | MAPPER_R;
/// Editor-owned commands, including test/save, quarantined through their release.
const EDITOR_OWNED_BUTTONS: u32 = EDITOR_BUTTONS | MAPPER_X | MAPPER_Y;

/// One controller sample shared by every input phase.
#[derive(Clone, Copy)]
struct Sample {
    buttons: u32,
    pressed: u32,
    /// Directions this page owns; none without the L navigation modifier.
    directions: u32,
    /// Owned directions currently held.
    pad: u32,
    /// Direction quarantine as it was before this sample.
    quarantined: u32,
    toggled: bool,
    editing: bool,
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
    /// Minus toggles visibility. Hold L for D-pad navigation, ZL pages,
    /// R3 selection, and ZR contextual actions.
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
            let mask = mask & (MAPPER_L | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MAPPER_ZL | MAPPER_MINUS);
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
        let permission_changed = self.menu_editing_allowed != allow_editing;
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
        let buttons = if !self.menu_hidden && buttons & MAPPER_L != 0 {
            buttons & !(EDITOR_OWNED_BUTTONS & !(MAPPER_ZL | MAPPER_ZR))
        } else {
            buttons
        };
        let mut s = self.begin_sample(presets, buttons, allow_editing, cancel_editor);
        if s.toggled {
            self.toggle_menu();
        }
        s.editing = !self.menu_hidden;
        if s.navigation {
            self.pad_quarantine |= s.pad;
        }
        if let Some(mask) = self.page_cycle_input(&s) {
            return mask;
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
        if s.navigation && !s.toggled && s.pad == 0 && s.pressed & MAPPER_ZR != 0 {
            self.menu_action_cursor = self.menu_action_cursor.is_none().then_some(0);
            self.hold.reset();
            self.content_changed();
            self.pad_quarantine |= MAPPER_ZR;
            return s.consume(MAPPER_L | MAPPER_ZR);
        }
        if let Some(mask) = self.menu_actions_input(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.navigation_command_input(presets, &s) {
            return mask;
        }
        if let Some(mask) = self.mode_rule_command_input(presets, &s) {
            return mask;
        }
        if s.editing && !self.recipe_editing && s.pad != 0 {
            self.pad_quarantine |= s.buttons & MAPPER_R;
        }
        if !s.editing && !s.toggled {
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
        let released_navigation_dpad = s.buttons & MAPPER_DPAD_BUTTONS != 0
            && self.binding_pressed & MAPPER_DPAD_BUTTONS != 0;
        let bound = self.process_bindings(
            presets,
            s.buttons,
            s.pressed,
            (!s.editing
                || dpad_gameplay
                || released_navigation_dpad)
                && !s.toggled,
            s.quarantined,
        );
        if s.editing && self.quick_menu {
            return self.quick_page_input(presets, &s, bound);
        }
        if let Some(mask) = self.editor_input(presets, &s) {
            return mask;
        }
        self.page_input(presets, &s, bound)
    }
}

impl MenuSelection {
    /// Apply Training tool permissions without changing the menu layout.
    pub(super) fn sync_scene(&mut self, presets: &MenuPresets, allow_editing: bool) -> bool {
        let starting_match = std::mem::take(&mut self.match_visibility_pending);
        // Button recipes are battle actions, not Training-only previews.
        let cancel = !allow_editing
            && (self.preview_slot.is_some_and(|slot| !slot.is_button())
                || self.recipe_editing
                || self.mode_editor_origin.is_some()
                || self.managing()
                || self.editor.as_ref().is_some_and(|e| e.command_active()));
        if cancel {
            self.cancel_training_tools(presets);
        }
        if starting_match {
            self.menu_hidden = true;
        }
        cancel
    }
    /// Release editor state when Training permission is revoked.
    pub(super) fn cancel_training_tools(&mut self, presets: &MenuPresets) {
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
        self.passthrough_directions &= buttons;
        let previous = self.previous.unwrap_or(buttons);
        let mut pressed = buttons & !previous;
        if buttons & MAPPER_L != 0 && previous & MAPPER_L == 0 {
            // L deliberately resumes held navigation, except directions carried
            // out of passthrough: those require a real physical release first.
            pressed |= buttons & MAPPER_DPAD_BUTTONS & !self.passthrough_directions;
        }
        self.previous = Some(buttons);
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
                {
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

impl MenuSelection {
    fn tuning_input(&mut self, s: &Sample) -> Option<u32> {
        if !(s.editing && s.navigation && self.tuning_page) || self.training_tab_focus {
            return None;
        }
        if !s.allow_editing {
            return Some(s.consume(MAPPER_L | EDITOR_OWNED_BUTTONS));
        }
        if !(0..crate::fighters::fighter_tuning::COUNT).any(|i| self.tuning_group_visible(i)) {
            self.change_tuning_group(true);
        }
        self.tuning_row = self.tuning_visible_index(self.tuning_row);
        let repeat = self
            .hold
            .step(if s.pad.count_ones() == 1 { s.pad } else { 0 });
        if s.pressed & MAPPER_B != 0 {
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
            } else if self.tuning_row < crate::fighters::fighter_tuning::COUNT
                && !crate::fighters::fighter_tuning::Tuning::is_bool(self.tuning_row)
            {
                self.adjust_tuning(s.pad == DPAD_RIGHT);
            }
            if s.pad & (DPAD_UP | DPAD_DOWN) != 0 {
                self.content_changed();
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
    pub(super) fn next_tuning_row(&self, forward: bool) -> usize {
        let mut row = self.tuning_row;
        let count = crate::fighters::fighter_tuning::COUNT;
        for _ in 0..count {
            row = cycle(row, count, forward);
            if self.tuning_group_visible(row) {
                return row;
            }
        }
        self.tuning_row
    }
    pub(super) fn adjust_tuning(&mut self, increase: bool) {
        let i = self.tuning_row;
        let (lo, hi, step) = crate::fighters::fighter_tuning::Tuning::bounds(i);
        let value = self.tuning.0[i].unwrap_or(self.tuning_values[i]);
        self.tuning.0[i] = Some((value + if increase { step } else { -step }).clamp(lo, hi));
        self.recipes_edited("Unsaved fighter settings — hold L + Y to save");
    }
}
