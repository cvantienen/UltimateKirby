use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub theme: u8,
    pub scale: u16,
    pub text_size: u16,
    pub anchor: u8,
    pub offset_x: u16,
    pub offset_y: u16,
    pub opacity: u16,
    #[serde(skip_serializing)]
    pub compact: bool,
    pub show_help: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: 0,
            scale: 100,
            text_size: 15,
            anchor: 2,
            offset_x: 2,
            offset_y: 2,
            opacity: 96,
            compact: false,
            show_help: false,
        }
    }
}

impl Appearance {
    pub fn validated(mut self) -> Self {
        self.theme = self.theme.min(4);
        self.scale = self.scale.clamp(50, 200);
        self.compact = false;
        self.text_size = self.text_size.clamp(12, 24);
        self.anchor = self.anchor.min(4);
        self.offset_x = self.offset_x.min(40);
        self.offset_y = self.offset_y.min(40);
        self.opacity = self.opacity.clamp(60, 100);
        self
    }

    pub fn parse(source: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str::<Self>(source).map(Self::validated)
    }

    pub fn to_json(self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.validated())
    }

    pub fn accent(self) -> (f32, f32, f32) {
        match self.theme {
            1 => (0.45, 0.85, 1.0),
            2 => (0.60, 0.95, 0.72),
            3 => (0.88, 0.70, 1.0),
            4 => (1.0, 1.0, 1.0),
            _ => (1.0, 0.62, 0.76),
        }
    }

    pub fn surface(self) -> (f32, f32, f32) {
        match self.theme {
            1 => (0.035, 0.065, 0.10),
            2 => (0.035, 0.075, 0.06),
            3 => (0.065, 0.045, 0.09),
            4 => (0.0, 0.0, 0.0),
            _ => (0.055, 0.058, 0.065),
        }
    }

    pub fn ui_scale(self, display_height: f32) -> f32 {
        let v = self.validated();
        ((display_height / 720.0).clamp(0.65, 3.0) * v.scale as f32 / 100.0)
            .max(8.0 / v.text_size as f32)
    }

    pub fn font_size(self, display_height: f32) -> f32 {
        self.validated().text_size as f32 * self.ui_scale(display_height)
    }

    pub fn panel_size(self, width: f32, height: f32) -> [f32; 2] {
        let v = self.validated();
        let factor = v.ui_scale(height) / (height / 720.0).clamp(0.65, 3.0);
        let text = v.font_size(height);
        [
            (width * 0.42 * factor).max(text * 20.0).min(width * 0.85),
            (height * 0.62 * factor).max(text * 16.0).min(height * 0.85),
        ]
    }

    pub fn placement(self, width: f32, height: f32) -> ([f32; 2], [f32; 2]) {
        let v = self.validated();
        let x = width * v.offset_x as f32 / 100.0;
        let y = height * v.offset_y as f32 / 100.0;
        match v.anchor {
            1 => ([width - x, y], [1.0, 0.0]),
            2 => ([x, height - y], [0.0, 1.0]),
            3 => ([width - x, height - y], [1.0, 1.0]),
            4 => ([width * 0.5, height * 0.5], [0.5, 0.5]),
            _ => ([x, y], [0.0, 0.0]),
        }
    }
}

impl MenuSelection {
    pub const APPEARANCE_CATEGORY: u8 = 6;
    pub const APPEARANCE_ROWS: usize = 11;

    pub fn appearance_page(&self) -> bool {
        !self.lightweight
            && self.training_categories_active
            && self.training_category == Self::APPEARANCE_CATEGORY
    }

    pub fn appearance_panel(&self) -> RecipePanel {
        let v = self.appearance.validated();
        let themes = ["Charcoal · Rose", "Ocean", "Mint", "Violet", "High contrast"];
        let anchors = [
            "Top left",
            "Top right",
            "Bottom left",
            "Bottom right",
            "Center",
        ];
        RecipePanel {
            header: vec!["Menu appearance".into()],
            body: vec![
                format!("Theme: {}", themes[v.theme as usize]),
                format!("UI scale: {}%", v.scale),
                format!("Text size: {}", v.text_size),
                format!("Location: {}", anchors[v.anchor as usize]),
                format!("Horizontal inset: {}%", v.offset_x),
                format!("Vertical inset: {}%", v.offset_y),
                format!("Background opacity: {}%", v.opacity),
                format!("Show help: {}", if v.show_help { "ON" } else { "OFF" }),
                "Browse fighter: Left/Right to select a profile".into(),
                "Restore defaults: L + A".into(),
                "Save appearance: L + Y (or L + A here)".into(),
            ],
            footer: vec![self.appearance_status.clone().unwrap_or_else(|| {
                "Hold L + D-pad: adjust | L + Y: save | Release L: gameplay".into()
            })],
            focus: Some(self.appearance_row),
        }
    }

    pub(super) fn appearance_input(&mut self, buttons: u32, pressed: u32, pad: u32) -> Option<u32> {
        if self.menu_hidden || !self.appearance_page() || self.training_tab_focus || !self.menu_navigation() {
            return None;
        }
        let repeat = pad.count_ones() == 1 && self.hold.step(pad);
        if pad.count_ones() == 1 && (pressed & pad != 0 || repeat) {
            if pad & (DPAD_UP | DPAD_DOWN) != 0 {
                self.appearance_row =
                    cycle(self.appearance_row, Self::APPEARANCE_ROWS, pad == DPAD_DOWN);
            } else {
                let forward = pad == DPAD_RIGHT;
                let adjust = |value: u16, step: u16, min: u16, max: u16| {
                    if forward {
                        value.saturating_add(step).min(max)
                    } else {
                        value.saturating_sub(step).max(min)
                    }
                };
                let v = &mut self.appearance;
                match self.appearance_row {
                    0 => v.theme = cycle(v.theme as usize, 5, forward) as u8,
                    1 => v.scale = adjust(v.scale, 5, 50, 200),
                    2 => v.text_size = adjust(v.text_size, 1, 12, 24),
                    3 => v.anchor = cycle(v.anchor as usize, 5, forward) as u8,
                    4 => v.offset_x = adjust(v.offset_x, 1, 0, 40),
                    5 => v.offset_y = adjust(v.offset_y, 1, 0, 40),
                    6 => v.opacity = adjust(v.opacity, 5, 60, 100),
                    7 => {},
                    8 => self.browse_fighter_requested = Some(forward),
                    _ => {}
                }
                if self.appearance_row < 8 {
                    self.appearance_status = Some("Unsaved appearance — L + Y: Save".into());
                }
            }
            self.view_changed();
        } else if pad == 0 {
            self.hold.reset();
        }
        if pressed & MAPPER_A != 0 && self.appearance_row == 7 {
            self.appearance.show_help = !self.appearance.show_help;
            self.appearance_status = Some("Unsaved appearance — select Save appearance".into());
            self.view_changed();
        }
        if pressed & MAPPER_A != 0 && self.appearance_row == 9 || pressed & MAPPER_X != 0 {
            self.appearance = Appearance::default();
            self.appearance_status = Some("Defaults restored — L + Y: Save".into());
            self.view_changed();
        }
        if pressed & MAPPER_Y != 0 || pressed & MAPPER_A != 0 && self.appearance_row == 10 {
            self.appearance_save_requested = true;
            self.view_changed();
        }
        if pressed & MAPPER_B != 0 {
            self.training_tab_focus = true;
            self.view_changed();
        }
        self.pad_quarantine |= pad | (buttons & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y));
        Some(
            DPAD_UP
                | DPAD_DOWN
                | DPAD_SIDES
                | MAPPER_MINUS
                | MENU_STICK_CLICK
                | MAPPER_A
                | MAPPER_B
                | MAPPER_X
                | MAPPER_Y
                | MAPPER_L
                | MAPPER_ZL
                | MAPPER_ZR,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_preferences_are_clamped_and_unknown_keys_rejected() {
        let v = Appearance::parse(r#"{"scale":65535,"text_size":0,"anchor":255,"theme":255,"opacity":0,"offset_x":65535}"#).unwrap();
        assert_eq!(
            (
                v.scale,
                v.text_size,
                v.anchor,
                v.theme,
                v.opacity,
                v.offset_x
            ),
            (200, 12, 4, 4, 60, 40)
        );
        assert!(Appearance::parse(r#"{"scale":"large"}"#).is_err());
        assert!(Appearance::parse(r#"{"unrecognized":true}"#).is_err());
        assert_eq!(Appearance::parse("{}").unwrap(), Appearance::default());
    }

    #[test]
    fn settings_navigation_adjustment_reset_and_save_never_start_actions() {
        let p = MenuPresets::default();
        let mut m = MenuSelection::new(&p);
        m.menu_hidden = false;
        m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
        let tap = |m: &mut MenuSelection, b| {
            m.input(0, &p);
            m.input(b | crate::native_input::MAPPER_L, &p)
        };
        tap(&mut m, DPAD_RIGHT);
        assert_eq!(m.appearance.theme, 1);
        tap(&mut m, DPAD_DOWN);
        tap(&mut m, DPAD_RIGHT);
        assert_eq!(m.appearance.scale, 105);
        let consumed = tap(&mut m, MAPPER_Y);
        assert_eq!(consumed & MAPPER_Y, 0);
        assert!(!m.appearance_save_requested);
        m.appearance_row = 10;
        tap(&mut m, MENU_STICK_CLICK);
        assert!(m.appearance_save_requested);
        assert!(!m.save_requested && m.preview_slot.is_none());
        m.appearance_row = 9;
        tap(&mut m, MENU_STICK_CLICK);
        assert_eq!(m.appearance, Appearance::default());
        m.appearance_row = 0;
        tap(&mut m, DPAD_UP);
        assert_eq!(m.navigation_focus, Some(0));
        tap(&mut m, DPAD_RIGHT);
        tap(&mut m, MENU_STICK_CLICK);
        assert!(m.training_tab_focus);
    }

    #[test]
    fn appearance_actions_require_navigation_but_saving_does_not_require_training() {
        let p = MenuPresets::default();
        let mut m = MenuSelection::new(&p);
        m.unified = true;
        m.menu_hidden = false;
        m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
        m.appearance.theme = 2;
        m.input_with_editing(0, &p, false);
        assert_eq!(m.input_with_editing(MAPPER_X, &p, false) & MAPPER_X, 0);
        assert_eq!(m.appearance.theme, 2);
        m.input_with_editing(0, &p, false);
        assert_eq!(m.input_with_editing(MAPPER_Y, &p, false) & MAPPER_Y, 0);
        assert!(!m.appearance_save_requested);
        m.input_with_editing(0, &p, false);
        m.appearance_row = 10;
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
        assert!(m.appearance_save_requested);
        assert!(!m.save_requested && m.preview_slot.is_none());
        m.input_with_editing(0, &p, false);
        m.appearance_row = MenuSelection::APPEARANCE_ROWS - 1;
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
        assert!(m.appearance_save_requested, "the selected Save row must work too");
        assert!(!m.save_requested && m.preview_slot.is_none());
        assert_eq!(m.appearance.theme, 2, "Save must not reset appearance");
    }

    #[test]
    fn panel_size_scales_with_a_readable_minimum_and_screen_bound() {
        let mut v = Appearance::default();
        for (width, height) in [(1280.0, 720.0), (640.0, 360.0), (1920.0, 1080.0)] {
            for text_size in [12, 15, 24] {
                v.text_size = text_size;
                let mut previous = [0.; 2];
                for scale in (50..=200).step_by(5) {
                    v.scale = scale;
                    let size = v.panel_size(width, height);
                    assert!(size[0] >= previous[0] && size[1] >= previous[1]);
                    assert!(size[0] < width && size[1] < height);
                    assert!(size[0] >= (v.font_size(height) * 20.0).min(width * 0.85));
                    assert!(size[1] >= (v.font_size(height) * 16.0).min(height * 0.85));
                    previous = size;
                }
            }
        }
        let legacy = Appearance::parse(r#"{"compact":true,"theme":2}"#).unwrap();
        assert_eq!(legacy.theme, 2);
        assert!(!legacy.to_json().unwrap().contains("compact"));
    }

    #[test]
    fn placement_respects_each_anchor_and_bounded_insets() {
        for anchor in 0..5 {
            let v = Appearance {
                anchor,
                offset_x: 65535,
                offset_y: 65535,
                ..Appearance::default()
            };
            let (pos, pivot) = v.placement(1280.0, 720.0);
            assert!(pos[0] >= 0.0 && pos[0] <= 1280.0 && pos[1] >= 0.0 && pos[1] <= 720.0);
            assert!(pivot.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
