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
#[path = "input/sample.rs"]
mod sample;
#[path = "input/tuning.rs"]
mod tuning;

/// Editing commands other than the separate test/save buttons.
const EDITOR_BUTTONS: u32 = MAPPER_A | MAPPER_B | MAPPER_ZL | MAPPER_ZR | MAPPER_R;
/// Editor-owned commands, including test/save, quarantined through their release.
const EDITOR_OWNED_BUTTONS: u32 = EDITOR_BUTTONS | MAPPER_X | MAPPER_Y;
const MENU_ACTION_HOLD_TICKS: u16 = 30;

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
    /// Minus toggles visibility. Hold L for D-pad navigation and ZL pages;
    /// tap R3 to select, or hold R3 to open Actions.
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
            let mask = if self.unified {
                mask & (MAPPER_L | MAPPER_DPAD_BUTTONS | MENU_STICK_CLICK | MAPPER_ZL | MAPPER_MINUS)
            } else {
                mask & !(MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y)
            };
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
        let buttons = if !self.menu_hidden && buttons & MAPPER_L != 0 {
            buttons & !(MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y)
        } else {
            buttons
        };
        let buttons = if self.unified && !self.menu_hidden && buttons & MAPPER_L != 0 {
            buttons & !(EDITOR_OWNED_BUTTONS & !MAPPER_ZL)
        } else {
            buttons
        };
        let mut s = self.begin_sample(presets, buttons, allow_editing, cancel_editor);
        if !s.navigation || s.toggled || s.buttons & MAPPER_ZL != 0 {
            self.select_hold = None;
        }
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
        if self.unified {
            let select_pressed = s.pressed & MENU_STICK_CLICK != 0;
            s.pressed &= !MENU_STICK_CLICK;
            if !s.navigation || s.toggled || s.pad != 0 || s.buttons & MAPPER_ZL != 0 {
                self.select_hold = None;
            } else if s.buttons & MENU_STICK_CLICK != 0 {
                if select_pressed {
                    self.select_hold = Some(0);
                }
                if let Some(ticks) = self.select_hold.as_mut() {
                    *ticks = ticks.saturating_add(1);
                    if *ticks == MENU_ACTION_HOLD_TICKS {
                        self.menu_action_cursor = self.menu_action_cursor.is_none().then_some(0);
                        self.hold.reset();
                        self.content_changed();
                    }
                }
            } else if self.select_hold.take().is_some_and(|ticks| ticks < MENU_ACTION_HOLD_TICKS) {
                s.pressed |= MENU_STICK_CLICK;
            }
            if s.navigation && s.buttons & MENU_STICK_CLICK != 0 && s.pad == 0 {
                return s.consume(MAPPER_L);
            }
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
}
