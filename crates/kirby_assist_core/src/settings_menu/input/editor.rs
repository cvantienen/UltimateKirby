use super::*;

impl MenuSelection {
    pub(super) fn command_buttons(&self, buttons: u32) -> u32 {
        buttons & !MAPPER_L
    }

    /// Recipe editor commands, its Back press and the list manager.
    pub(super) fn editor_input(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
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
    pub(super) fn editor_command_input(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
    ) -> Option<u32> {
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
    pub(super) fn service_editor_requests(
        &mut self,
        presets: &MenuPresets,
        key: (usize, usize),
    ) -> bool {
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
    pub(super) fn manage_page_input(&mut self, presets: &MenuPresets, s: &Sample) -> u32 {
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
    /// Toggles the recipe editor.
    pub(super) fn toggle_recipe_editor(&mut self, presets: &MenuPresets) {
        if self.recipe_editing {
            self.mode_cursor_to_current(presets);
            self.show_quick();
        } else if let Some(slot) = self.row.slot() {
            self.open_editor(presets, slot);
            self.content_changed();
        }
    }
    /// Y on a built-in action saves it as the startup default; there is no recipe to write.
    pub(super) fn save_builtin_default(
        &mut self,
        presets: &MenuPresets,
        s: &Sample,
    ) -> Option<u32> {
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
    pub(super) fn recipe_hold_repeat(&mut self, s: &Sample) -> bool {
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
    pub(super) fn recipe_direction(&mut self, s: &Sample, _repeat: bool) {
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
    /// X starts or stops a test of the selected recipe.
    pub(super) fn test_press(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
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
    pub(super) fn save_press(&mut self, presets: &MenuPresets, s: &Sample) -> Option<u32> {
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
}
