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
}
