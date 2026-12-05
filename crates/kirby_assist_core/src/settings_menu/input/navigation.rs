use super::*;

impl MenuSelection {
    /// R3 on a compact row opens its recipe editor instead of the compact page.
    pub(super) fn arm_recipe_open(&mut self, s: &Sample) {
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

    pub(super) fn navigation_steps(buttons: u32) -> usize {
        if buttons & MAPPER_R != 0 {
            8
        } else {
            1
        }
    }

    /// Repeat rows and saved choices, but never repeatedly toggle an assist.
    pub(super) fn row_repeat(&mut self, pad: u32) -> bool {
        if pad.count_ones() == 1 && (pad & (DPAD_UP | DPAD_DOWN) != 0 || self.row.slot().is_some())
        {
            self.hold.step(pad)
        } else {
            self.hold.reset();
            false
        }
    }
    /// The single direction a compact page acts on this sample (press or repeat).
    pub(super) fn compact_direction(&mut self, s: &Sample) -> Option<u32> {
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
    pub(super) fn lightweight_page_input(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
        bound: u32,
    ) -> u32 {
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
    pub(super) fn quick_page_input(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
        bound: u32,
    ) -> u32 {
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
    pub(super) fn toggle_compact_test(&mut self, presets: &MenuPresets) {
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

    pub(super) fn allowed_category(
        &self,
        mut category: u8,
        forward: bool,
        allow_editing: bool,
    ) -> u8 {
        while self.unified && !allow_editing && category == 4 {
            category = cycle(category as usize, Self::TRAINING_CATEGORIES.len(), forward) as u8;
        }
        category
    }

    pub(super) fn training_category_input(&mut self, s: &Sample) -> Option<u32> {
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
    pub(super) fn page_input(&mut self, presets: &MenuPresets, s: &Sample, bound: u32) -> u32 {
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
    /// Every selector uses Up/Down for rows and Left/Right for values.
    pub(super) fn page_direction(&mut self, presets: &MenuPresets, s: &Sample) {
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
    /// Buttons the page consumes after all phases declined the sample.
    pub(super) fn page_mask(&mut self, s: &Sample, bound: u32) -> u32 {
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
