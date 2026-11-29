//! Portable controller-navigation state; no native calls, rendering, or filesystem work.
use crate::configuration::{MenuConfiguration, TransportConfiguration};

pub const PAGE_NAMES: [&str; 5] = [
    "Connection",
    "Observations",
    "Widget examples",
    "Appearance settings",
    "About",
];
/// Nintendo HID bits: Minus, stick-R press, and directional-pad left/up/right/down.
pub const MINUS: u64 = 1 << 11;
pub const RIGHT_STICK_PRESS: u64 = 1 << 5;
pub const LEFT: u64 = 1 << 12;
pub const UP: u64 = 1 << 13;
pub const RIGHT: u64 = 1 << 14;
pub const DOWN: u64 = 1 << 15;
pub const SETTING_NAMES: [&str; 9] = [
    "Width",
    "Height",
    "Position X",
    "Position Y",
    "Background opacity",
    "Corner rounding",
    "Accent color",
    "Save to SD card",
    "Reset appearance",
];

/// Number of controller-selectable demonstrations in the general-purpose widget gallery.
/// Beginner explanation: D-pad up/down visits each example, including items below the fold.
pub const WIDGET_EXAMPLE_ROW_COUNT: usize = 8;

pub struct MenuState {
    pub configuration: TransportConfiguration,
    pub visible: bool,
    pub page: usize,
    pub selected_row: usize,
    /// Controller scroll requests for read-only pages without selectable controls.
    pub content_scroll_steps: i32,
    pub demo_enabled: bool,
    pub demo_value: f32,
    pub demo_expanded: bool,
    /// Selected sample choice; no application or game settings are changed.
    pub demo_choice_index: usize,
    /// Counts explicit preview-button presses to show a harmless button action.
    pub demo_button_press_count: u32,
    /// Toggles the preview notification without scheduling any real work.
    pub demo_notification_visible: bool,
    /// Bounded, NUL-terminated text used by the read-only native textbox preview.
    pub demo_textbox_buffer: [u8; 64],
    pub dirty: bool,
    previous_buttons: u64,
}
impl MenuState {
    pub fn new(configuration: TransportConfiguration) -> Self {
        let mut demo_textbox_buffer = [0; 64];
        let initial_preview_text = b"Starter project";
        demo_textbox_buffer[..initial_preview_text.len()].copy_from_slice(initial_preview_text);
        Self {
            configuration,
            visible: true,
            page: 0,
            selected_row: 0,
            content_scroll_steps: 0,
            demo_enabled: true,
            demo_value: 0.65,
            demo_expanded: true,
            demo_choice_index: 0,
            demo_button_press_count: 0,
            demo_notification_visible: true,
            demo_textbox_buffer,
            dirty: false,
            previous_buttons: 0,
        }
    }
    /// Returns true only for an explicit Save action; holding a button never repeats an action.
    pub fn navigate(&mut self, buttons: u64) -> bool {
        let pressed = buttons & !self.previous_buttons;
        self.previous_buttons = buttons;
        if pressed & MINUS != 0 {
            self.visible = !self.visible;
        }
        if !self.visible {
            return false;
        }
        if pressed & RIGHT_STICK_PRESS != 0 {
            self.page = (self.page + 1) % PAGE_NAMES.len();
            self.selected_row = 0;
            self.content_scroll_steps = 0;
        }
        if !matches!(self.page, 2 | 3) {
            if pressed & DOWN != 0 {
                self.content_scroll_steps = self.content_scroll_steps.saturating_add(1);
            }
            if pressed & UP != 0 {
                self.content_scroll_steps = self.content_scroll_steps.saturating_sub(1);
            }
        }
        let rows = match self.page {
            2 => WIDGET_EXAMPLE_ROW_COUNT,
            3 => SETTING_NAMES.len(),
            _ => 1,
        };
        if pressed & DOWN != 0 {
            self.selected_row = (self.selected_row + 1) % rows;
        }
        if pressed & UP != 0 {
            self.selected_row = (self.selected_row + rows - 1) % rows;
        }
        let direction = if pressed & RIGHT != 0 {
            1.0
        } else if pressed & LEFT != 0 {
            -1.0
        } else {
            return false;
        };
        if self.page == 2 {
            match self.selected_row {
                0 => self.demo_enabled = !self.demo_enabled,
                1 => self.demo_value = (self.demo_value + direction * 0.05).clamp(0.0, 1.0),
                2 => self.demo_expanded = !self.demo_expanded,
                3 => {
                    self.demo_choice_index =
                        (self.demo_choice_index + if direction > 0.0 { 1 } else { 2 }) % 3
                }
                4 => {
                    self.demo_textbox_buffer.fill(0);
                    let preview_text: &[u8] = if direction > 0.0 {
                        b"My custom menu"
                    } else {
                        b"Starter project"
                    };
                    self.demo_textbox_buffer[..preview_text.len()].copy_from_slice(preview_text);
                }
                5 => self.demo_button_press_count = self.demo_button_press_count.saturating_add(1),
                6 => self.demo_notification_visible = !self.demo_notification_visible,
                _ => {}
            }
        }
        if self.page != 3 {
            return false;
        }
        let menu = &mut self.configuration.menu;
        match self.selected_row {
            0 => menu.width = (menu.width + direction * 20.0).clamp(420.0, 1200.0),
            1 => menu.height = (menu.height + direction * 20.0).clamp(360.0, 680.0),
            2 => menu.position_x = (menu.position_x + direction * 10.0).clamp(0.0, 800.0),
            3 => menu.position_y = (menu.position_y + direction * 10.0).clamp(0.0, 360.0),
            4 => menu.opacity = (menu.opacity + direction * 0.05).clamp(0.35, 1.0),
            5 => menu.rounding = (menu.rounding + direction * 2.0).clamp(0.0, 24.0),
            6 => menu.accent_color = ((menu.accent_color as i32 + direction as i32 + 4) % 4) as u32,
            7 => return true,
            _ => *menu = MenuConfiguration::default(),
        }
        self.dirty = true;
        false
    }
}
