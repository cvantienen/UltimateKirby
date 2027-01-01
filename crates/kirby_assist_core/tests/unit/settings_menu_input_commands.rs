use super::*;

impl MenuSelection {
    pub(in super::super::super) fn dispatch_test_command(
        &mut self,
        presets: &MenuPresets,
        label: &str,
        allow_editing: bool,
    ) -> u32 {
        let confirm_reset = |menu: &mut MenuSelection| {
            assert_eq!(menu.dropdown_title(), Some("Confirm reset"));
            assert_eq!(menu.menu_action_cursor, Some(0));
            for keys in [MAPPER_L | DPAD_RIGHT, MAPPER_L, MAPPER_L | MENU_STICK_CLICK, MAPPER_L] {
                menu.input_with_editing(keys, presets, allow_editing);
            }
        };
        // Contextual actions are invoked while L remains held; simulating a
        // release here would cancel an active preview before Test / stop runs.
        self.input_with_editing(MAPPER_L, presets, allow_editing);
        if matches!(label, "Restore appearance defaults" | "Undo appearance") {
            self.appearance_row = if label == "Undo appearance" { 13 } else { 12 };
            self.input_with_editing(MAPPER_L | MENU_STICK_CLICK, presets, allow_editing);
            let consumed = self.input_with_editing(MAPPER_L, presets, allow_editing);
            if label == "Restore appearance defaults" { confirm_reset(self); }
            return consumed;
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
            _ => self.activate_menu_action(presets, &sample, label),
        }
        if matches!(label, "Restore selected setting" | "Restore saved settings" | "Revert steps") {
            confirm_reset(self);
        }
        self.content_changed();
        sample.consume(MAPPER_L | EDITOR_OWNED_BUTTONS)
    }
}
