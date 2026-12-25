//! One mapper sample in, the buttons the menu consumes out. The state machine
//! is split by input mode; each phase either handles the sample and returns its
//! consumed-button mask or declines with `None` so the next phase can run.
use super::*;

#[path = "action_menu.rs"]
mod action_menu;

impl MenuSelection {
    fn command_buttons(&self, buttons: u32) -> u32 {
        buttons & !(MAPPER_L | MENU_STICK_CLICK | self.navigation_blocked)
    }

    /// Editor-only commands: no allocations or label work on the idle path.
    fn editor_command_input(&mut self, presets: &MenuPresets, sample: &Sample) -> Option<u32> {
        let slot = self.row.slot()?;
        let key = (slot as usize, self.choices[slot as usize]);
        if slot.is_button() && sample.pressed & MAPPER_A != 0
            && self.choice_builtin(presets, slot, key.1).is_some()
        {
            self.changed();
            self.choices[key.0] = presets.list(slot).options.len() + PresetSlot::BUTTON_CUSTOM_OFFSET;
            self.open_editor(presets, slot);
            self.hold.reset();
            return Some(sample.consume(MAPPER_L));
        }
        let command_buttons = self.command_buttons(sample.buttons);
        let command_pressed = self.command_buttons(sample.pressed);
        let (ui_changed, mut recipe_changed) =
            self.editor.as_mut().and_then(|e| e.command_input(key, command_buttons, command_pressed))?;
        recipe_changed |= self.service_editor_requests(presets, key);
        self.pad_quarantine |= sample.buttons & (sample.directions | EDITOR_OWNED_BUTTONS);
        self.hold.reset();
        if recipe_changed {
            self.recipes_edited("Unsaved sequence");
            self.changed();
        } else if ui_changed {
            self.content_changed();
        }
        Some(sample.consume(MAPPER_L | EDITOR_OWNED_BUTTONS))
    }
    /// Carry out what the editor asked of the menu while handling a command;
    /// true when a template rewrote the recipe.
    fn service_editor_requests(&mut self, presets: &MenuPresets, key: (usize, usize)) -> bool {
        use editor::CopyRequest;
        let Some(request) = self.editor.as_mut().and_then(|e| e.copy_request.take()) else { return false };
        let (source_key, sequence) = match request {
            CopyRequest::List => {
                let sources = self.template_sources(presets, key);
                if let Some(editor) = self.editor.as_mut() {
                    editor.set_copy_sources(sources);
                    editor.set_copy_templates(presets.templates);
                }
                return false;
            }
            CopyRequest::Recipe(slot, index) => (
                Some((slot as usize, index)),
                self.source(presets, slot, index).map(|source| source.sequence()),
            ),
            CopyRequest::Template(index) => (None, presets.templates.get(index).map(|t| t.sequence)),
        };
        let Some(editor) = self.editor.as_mut() else { return false };
        let Some(sequence) = sequence else {
            editor.reject_copy();
            return false;
        };
        match source_key {
            Some(source) => editor.apply_template(key, source, sequence),
            None => editor.apply_generic_template(key, sequence),
        }
    }

    fn manage_page_input(&mut self, presets: &MenuPresets, sample: &Sample) -> u32 {
        let before = self.recipe_revision;
        let content_before = self.catalog.as_ref().map_or(0, |c| c.revision);
        self.manage_input(presets, self.command_buttons(sample.buttons), self.command_buttons(sample.pressed));
        let changed = before != self.recipe_revision || self.delete_requested || self.default_requested;
        self.pad_quarantine |= sample.pad | (sample.buttons & (MAPPER_X | EDITOR_BUTTONS));
        self.hold.reset();
        if changed {
            self.changed();
        } else if content_before != self.catalog.as_ref().map_or(0, |c| c.revision) {
            self.content_changed();
        }
        sample.consume(MAPPER_L | EDITOR_OWNED_BUTTONS)
    }
    fn request_recipe_save(&mut self, presets: &MenuPresets) {
        let Some(slot) = self.row.slot() else {
            return;
        };
        let builtin = self.choice_builtin(presets, slot, self.choices[slot as usize]).is_some();
        self.changed();
        if !builtin {
            if let Some(error) = self.recipe_input_error(presets) {
                self.save_status = Some(format!("Cannot save: {error}"));
                return;
            }
            self.trigger_ready &= !(MAPPER_L | MAPPER_Y);
        }
        self.save_requested = true;
        self.default_requested = builtin;
    }
    /// Left/Right adjust the focused editor field, Up/Down move between fields.
    fn recipe_direction(&mut self, sample: &Sample) {
        let Some(slot) = self.row.slot() else {
            return;
        };
        let key = (slot as usize, self.choices[slot as usize]);
        let mut edited = false;
        if let Some(editor) = self.editor.as_mut() {
            if sample.pad & DPAD_SIDES != 0 {
                if editor.picker_field(key) {
                    if sample.pad_pressed() && sample.allow_editing {
                        editor.command_input(key, MAPPER_A, MAPPER_A);
                        self.navigation_blocked |= sample.pad;
                        self.hold.reset();
                    }
                } else if sample.pad_pressed() || editor.repeatable(key) {
                    edited = editor.adjust(key, sample.pad == DPAD_RIGHT);
                }
            } else {
                editor.navigate(key, sample.pad == DPAD_DOWN);
            }
        }
        if edited {
            self.recipes_edited("Unsaved sequence");
            self.trigger_ready &= !(MAPPER_L | MAPPER_Y);
            self.changed();
        } else {
            self.content_changed();
        }
    }

    /// Validate the selected draft before requesting playback.
    fn toggle_recipe_test(&mut self, presets: &MenuPresets) {
        let next = if self.preview_slot.is_some() {
            None
        } else {
            let Some(slot) = self.row.slot() else {
                return;
            };
            if let Some(error) = self.recipe_input_error(presets) {
                self.save_status = Some(format!("Cannot test: {error}"));
                self.content_changed();
                return;
            }
            Some(slot)
        };
        self.changed();
        self.preview_slot = next;
        self.test_result = None;
        self.menu_preview_active = next.is_some();
        self.trigger_ready &= !(MAPPER_L | MAPPER_Y);
    }

    fn page_input(&mut self, presets: &MenuPresets, sample: &Sample, bound: u32) -> u32 {
        let quick = sample.editing && self.quick_menu;
        let cancel = if quick {
            !self.binding_starts_blocked
                && sample.pressed & (MAPPER_L | MAPPER_Y | MAPPER_A | MAPPER_B | MAPPER_PLUS) != 0
        } else {
            sample.editing && sample.pressed & MAPPER_Y != 0 && sample.pressed & (MAPPER_L | MAPPER_MINUS) == 0
        };
        if self.preview_slot.is_some() && cancel {
            self.changed();
        }
        if sample.toggled || (!quick && sample.pressed & MENU_STICK_CLICK != 0) {
            self.hold.reset();
        }
        if sample.editing && !sample.toggled {
            // Rows and recipes repeat; assistance toggles require a fresh press.
            let recipe = !quick && self.recipe_editing;
            let repeatable = recipe || self.row.slot().is_some() || sample.vertical();
            if sample.direction_due(&mut self.hold, repeatable) {
                if recipe {
                    self.recipe_direction(sample);
                } else {
                    self.page_direction(presets, sample);
                }
            }
        }
        self.trigger_ready |= !sample.buttons & (MAPPER_L | bindings::BUTTON_MASK);
        if quick {
            self.trigger_ready &= !MAPPER_Y;
            return sample.consume(self.button_latch | bound);
        }
        self.page_mask(sample, bound)
    }

    /// Every selector uses Up/Down for rows and Left/Right for values.
    fn page_direction(&mut self, presets: &MenuPresets, sample: &Sample) {
        let forward = sample.pad & (DPAD_DOWN | DPAD_RIGHT) != 0;
        if sample.vertical() {
            self.navigate_row(forward);
            self.view_changed();
            return;
        }
        if let Some(slot) = self.row.slot() {
            let next = self.cycle_visible(presets, slot, forward, self.quick_menu);
            if self.quick_menu && self.choices[slot as usize] == next { return; }
            self.choices[slot as usize] = next;
        } else if self.quick_menu {
            return;
        }
        self.changed();
    }
    /// Buttons the page consumes after all phases declined the sample.
    fn page_mask(&mut self, sample: &Sample, bound: u32) -> u32 {
        if sample.editing && self.row.slot().is_some() {
            self.pad_quarantine |= sample.buttons & MAPPER_X;
        }
        // The active editor owns its navigation directions.
        let editor_buttons =
            if sample.editing && self.recipe_editing { EDITOR_BUTTONS & !MAPPER_B } else { 0 };
        self.pad_quarantine |= sample.buttons & editor_buttons;
        if !self.menu_navigation() {
            self.trigger_ready |= !self.binding_physical & MAPPER_L;
        }
        // input_with_permissions retains all quarantined buttons through release.
        let mut mask = bound | editor_buttons | self.button_latch | MAPPER_MINUS;
        if sample.editing {
            mask |= sample.directions | MAPPER_Y | MENU_STICK_CLICK;
            if !self.menu_navigation() {
                mask |= MAPPER_L;
            }
            if self.row.slot().is_some() {
                mask |= MAPPER_X;
            }
        }
        mask
    }
}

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
    /// Menu-control quarantine as it was before this sample.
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
    fn vertical(&self) -> bool {
        matches!(self.pad, DPAD_UP | DPAD_DOWN)
    }

    fn direction_due(&self, hold: &mut HoldRepeat, repeatable: bool) -> bool {
        hold.direction_due(self.pad, self.pressed, repeatable)
    }

    fn vertical_due(&self, hold: &mut HoldRepeat) -> bool {
        self.direction_due(hold, self.vertical()) && self.vertical()
    }

    /// Exactly one owned direction, newly pressed.
    fn pad_pressed(&self) -> bool {
        self.pad.count_ones() == 1 && self.pressed & self.pad != 0
    }
}

impl MenuSelection {
    /// Hold L to navigate; ZL/ZR switch pages and R3 selects inline actions.
    pub fn input(&mut self, buttons: u32, presets: &MenuPresets) -> u32 {
        self.input_with_editing(buttons, presets, true)
    }
    /// Runtime scene permission; saved recipes and mode/choice controls remain usable.
    pub fn input_with_editing(&mut self, buttons: u32, presets: &MenuPresets, allow_editing: bool) -> u32 {
        self.input_with_permissions(buttons, presets, allow_editing, allow_editing)
    }

    /// Local editing and delivery of a live recipe test have separate permissions.
    pub fn input_with_permissions(
        &mut self,
        buttons: u32,
        presets: &MenuPresets,
        allow_editing: bool,
        allow_preview: bool,
    ) -> u32 {
        let navigating = !self.menu_hidden
            && self.binding_input.map_or(buttons, |(physical, _)| physical) & MAPPER_L != 0;
        // Carry ownership across every early return, including release edges.
        let quarantined = self.pad_quarantine;
        let mask = self.input_menu_sample(buttons, presets, allow_editing, allow_editing && allow_preview)
            | quarantined | self.pad_quarantine;
        if navigating {
            mask & (MAPPER_L | MAPPER_ZL | MAPPER_ZR | MAPPER_DPAD_BUTTONS | MENU_L3 | MENU_STICK_CLICK | MAPPER_MINUS)
        } else if self.assistance_off {
            MAPPER_MINUS | (quarantined | self.pad_quarantine) & (MAPPER_DPAD_BUTTONS | MENU_L3 | MENU_STICK_CLICK | MAPPER_ZL | MAPPER_ZR)
        } else {
            mask
        }
    }

    fn input_menu_sample(
        &mut self,
        buttons: u32,
        presets: &MenuPresets,
        allow_editing: bool,
        allow_preview: bool,
    ) -> u32 {
        let preview_permission_changed = self.menu_preview_disabled == allow_preview;
        let permission_changed = self.menu_editing_allowed != allow_editing || preview_permission_changed;
        self.menu_editing_allowed = allow_editing;
        self.menu_preview_disabled = !allow_preview;
        let cancel_preview = !allow_preview && std::mem::take(&mut self.menu_preview_active)
            && self.preview_slot.take().is_some();
        let was_navigation_modifier = self.binding_physical & MAPPER_L != 0
            && (!self.menu_hidden || self.pad_quarantine & MAPPER_DPAD_BUTTONS != 0);
        self.capture_binding_input(buttons, presets);
        if was_navigation_modifier && self.binding_physical & MAPPER_L == 0 {
            let held_dpad = self.binding_physical & MAPPER_DPAD_BUTTONS;
            self.pad_quarantine |= held_dpad;
            self.binding_ready &= !held_dpad;
        }
        let native = self.native_buttons(buttons);
        let buttons = if !self.menu_hidden && self.binding_physical & MAPPER_L != 0 {
            self.binding_physical & (MAPPER_L | MAPPER_ZL | MAPPER_ZR | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MAPPER_MINUS | MAPPER_PLUS)
        } else if buttons & MAPPER_MINUS != 0
        {
            self.binding_physical
                & (MAPPER_L
                    | MAPPER_DPAD_BUTTONS
                    | MENU_STICK_CLICK
                    | MAPPER_MINUS
                    | MAPPER_PLUS
                    | EDITOR_OWNED_BUTTONS)
        } else if self.menu_hidden {
            native
        } else {
            buttons
        };
        let cancel_editor = self.sync_scene(presets, allow_editing);
        if permission_changed {
            // Training adds/removes actions. An old cursor or held click can
            // otherwise select a different command at the same index.
            self.close_toolbar();
            self.content_changed();
        }
        let mut sample = self.begin_sample(buttons, allow_editing, cancel_editor || cancel_preview);
        // Navigation and toolbar commands can return before process_bindings.
        self.release_recipe_hold_if_interrupted();
        if sample.toggled {
            self.toggle_menu();
        }
        sample.editing = !self.menu_hidden;
        if sample.navigation {
            self.pad_quarantine |= sample.pad | (sample.buttons & MENU_STICK_CLICK);
            if !sample.toggled {
                self.pad_quarantine |= sample.buttons & (MAPPER_ZL | MAPPER_ZR);
            }
        }
        if !sample.navigation || sample.toggled {
            self.select_pending = false;
        } else if let Some(mask) = self.toolbar_input(presets, &sample) {
            return mask;
        }
        if !sample.navigation && !sample.toggled {
            if self.assistance_off {
                self.binding_ready &= !self.binding_physical;
                return MAPPER_MINUS;
            }
            if self.quick_menu
                && self.preview_slot.is_some()
                && sample.pressed & (MAPPER_Y | MAPPER_A | MAPPER_B) != 0
                && !self.binding_starts_blocked
            {
                self.changed();
            }
            let bound = self.process_bindings(presets, true, sample.quarantined);
            self.trigger_ready |= !sample.buttons & (MAPPER_L | bindings::BUTTON_MASK);
            return bound | self.button_latch | MAPPER_MINUS;
        }
        // Only navigation and visibility toggles reach the page handlers.
        if let Some(mask) = self.navigation_command_input(presets, &sample) {
            return mask;
        }
        if sample.editing && self.appearance_page() && !sample.navigation {
            let bound = self.process_bindings(presets, !sample.toggled, sample.quarantined);
            return sample.consume(bound | sample.quarantined | self.pad_quarantine);
        }
        if let Some(mask) = self.appearance_input(sample.pressed, sample.pad) {
            return mask;
        }
        if let Some(mask) = self.tuning_input(&sample) {
            return mask;
        }
        if sample.editing
            && sample.navigation
            && self.modes_menu
            && !self.mode_rule_list
            && self.row.slot().is_none()
            && (sample.pad == DPAD_LEFT || sample.pad == DPAD_RIGHT)
        {
            self.hold.reset();
            if !sample.toggled && sample.pad_pressed() {
                self.toggle_focused_assistance();
            }
            self.pad_quarantine |= sample.pad;
            return sample.consume(MAPPER_L);
        }
        let released_navigation_dpad = sample.buttons & MAPPER_DPAD_BUTTONS != 0
            && self.binding_pressed & MAPPER_DPAD_BUTTONS != 0;
        let bound = self.process_bindings(presets, released_navigation_dpad && !sample.toggled, sample.quarantined);
        self.page_input(presets, &sample, bound)
    }
    /// Apply Training tool permissions without changing the menu layout.
    pub(super) fn sync_scene(&mut self, presets: &MenuPresets, allow_editing: bool) -> bool {
        let starting_match = std::mem::take(&mut self.match_visibility_pending);
        // Button recipes are battle actions, not Training-only previews.
        let cancel = !allow_editing
            && (self.preview_slot.is_some_and(|slot| !slot.is_button())
                || self.recipe_editing
                || self.mode_editor_origin.is_some()
                || self.managing()
                || self.editor_command_active());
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
            self.open_category(0);
        }
        self.view_changed();
    }
    /// Per-sample bookkeeping: clear one-shot outputs, take the button edges and
    /// split the directions this page owns from the ones gameplay keeps.
    fn begin_sample(&mut self, buttons: u32, allow_editing: bool, cancel_editor: bool) -> Sample {
        // Cancellation belongs to one mapper sample, not a later observer.
        self.cancel_pending = cancel_editor;
        self.toggle_mash = false;
        self.clear_requests();
        self.button_latch &= self.binding_physical;
        self.passthrough_directions &= buttons;
        let previous = self.previous.unwrap_or(buttons);
        self.navigation_blocked &= buttons;
        if buttons & MAPPER_L != 0 && previous & MAPPER_L == 0 {
            self.navigation_blocked |= buttons & previous & MAPPER_DPAD_BUTTONS;
        }
        let pressed = buttons & !previous & !self.navigation_blocked;
        self.previous = Some(buttons);
        let navigation = self.menu_navigation();
        let directions = if navigation { MAPPER_DPAD_BUTTONS } else { 0 };
        let quarantined = self.pad_quarantine;
        self.pad_quarantine &= self.binding_physical;
        Sample {
            buttons,
            pressed,
            directions,
            pad: buttons & directions & !self.navigation_blocked,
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
            if !self.training_categories_active && !self.quick_menu && !self.button_menu && !self.modes_menu {
                self.open_category(0);
            }
            self.menu_hidden = false;
        } else {
            self.close_toolbar();
            self.menu_hidden = true;
        }
        self.view_changed();
    }
    fn tuning_input(&mut self, sample: &Sample) -> Option<u32> {
        if !(sample.editing && sample.navigation && self.tuning_page) {
            return None;
        }
        self.tuning_row = self.tuning_visible_index(self.tuning_row);
        if sample.direction_due(&mut self.hold, true) && !sample.toggled {
            if sample.vertical() {
                self.tuning_row = self.next_tuning_row(sample.pad == DPAD_DOWN);
                self.content_changed();
            } else if self.tuning_row < crate::config::fighter::COUNT {
                self.adjust_tuning(sample.pad == DPAD_RIGHT);
                self.changed();
            } else if sample.pad_pressed() {
                // Section navigation never edits a value or toggles on repeat.
                let section = self.tuning_row - crate::config::fighter::COUNT;
                if self.tuning_section_expanded(section) != (sample.pad == DPAD_RIGHT) {
                    self.toggle_tuning_section();
                }
            }
        }
        Some(sample.consume(MAPPER_L))
    }
    pub(super) fn next_tuning_row(&self, forward: bool) -> usize {
        let count = self.tuning_rows().count();
        if count == 0 { return self.tuning_row; }
        let cursor = self.tuning_rows().position(|row| row == self.tuning_row).unwrap_or(0);
        self.tuning_rows().nth(cycle(cursor, count, forward)).unwrap_or(self.tuning_row)
    }
    pub(super) fn adjust_tuning(&mut self, increase: bool) {
        let i = self.tuning_row;
        if !self.tuning_visible(i) { return; }
        use crate::config::fighter::Tuning;
        let (lo, hi, step) = Tuning::bounds(i);
        let value = self.resolved_tuning_value(i);
        self.tuning.0[i] = Some((value + if increase { step } else { -step }).clamp(lo, hi));
        self.tuning_edited();
    }
}
