use super::*;

impl MenuSelection {
    pub(in super::super::super) fn dispatch_test_command(
        &mut self,
        presets: &MenuPresets,
        label: &str,
        allow_editing: bool,
    ) -> u32 {
        // Contextual actions are invoked while L remains held; simulating a
        // release here would cancel an active preview before Test / stop runs.
        self.input_with_editing(MAPPER_L, presets, allow_editing);
        self.training_tab_focus = false;
        if matches!(label, "Restore appearance defaults" | "Save appearance") {
            self.appearance_row = if label == "Save appearance" { 13 } else { 12 };
            self.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, allow_editing);
            return self.input_with_editing(MAPPER_L, presets, allow_editing);
        }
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
        match label {
            // Exercise the underlying catalog and tool state machines in isolation.
            "Manage recipe" => self.manage_input(presets, MAPPER_B, MAPPER_B),
            "Step tools" => {
                if let Some(slot) = self.row.slot() {
                    let key = (slot as usize, self.choices[slot as usize]);
                    if let Some(editor) = self.editor.as_mut() { editor.open_step_tools(key); }
                }
            }
            "Categories" => self.set_training_category(self.training_category),
            "Ledge page" => self.open_page(MenuRow::LedgePage),
            "Button bindings" => self.open_page(MenuRow::ButtonsPage),
            "Assist settings" => self.open_page(MenuRow::ModesPage),
            _ => self.activate_menu_action(presets, &sample, label),
        }
        self.content_changed();
        sample.consume(MAPPER_L | EDITOR_OWNED_BUTTONS)
    }
}
