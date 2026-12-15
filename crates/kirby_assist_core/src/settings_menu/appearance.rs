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
    pub width: u16,
    pub height: u16,
    pub position_x: u16,
    pub position_y: u16,
    pub rounding: u16,
    #[serde(skip_serializing)]
    pub compact: bool,
    pub show_help: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: 0,
            scale: 100,
            text_size: 17,
            anchor: 0,
            offset_x: 0,
            offset_y: 0,
            opacity: 96,
            width: 752,
            height: 560,
            position_x: 16,
            position_y: 16,
            rounding: 10,
            compact: false,
            show_help: true,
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
        self.opacity = self.opacity.clamp(35, 100);
        self.width = self.width.clamp(240, 1200);
        self.height = self.height.clamp(360, 680);
        self.position_x = self.position_x.min(800);
        self.position_y = self.position_y.min(360);
        self.rounding = self.rounding.min(24);
        self
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        Self::from_toml_value(source.parse::<toml::Value>().map_err(|e| e.to_string())?)
    }

    pub fn from_toml_value(value: toml::Value) -> Result<Self, String> {
        let mut fields = value.as_table().ok_or("menu: expected a TOML table")?.clone();
        // Unknown structured extensions survive saves but do not affect rendering.
        fields.retain(|key, _| matches!(key, "theme" | "scale" | "text_size" | "anchor" | "offset_x" | "offset_y" | "opacity" | "width" | "height" | "position_x" | "position_y" | "rounding" | "show_help"));
        let appearance: Self = toml::Value::Table(fields).try_into().map_err(|e: toml::de::Error| e.to_string())?;
        Ok(appearance.validated())
    }

    pub fn to_toml_value(self) -> Result<toml::Value, String> {
        toml::Value::try_from(self.validated()).map_err(|e| e.to_string())
    }

    pub fn to_toml(self) -> Result<String, String> {
        toml::to_string_pretty(&self.validated()).map_err(|e| e.to_string())
    }

    pub fn accent(self) -> (f32, f32, f32) {
        match self.theme {
            1 => (0.35, 0.65, 1.0),
            2 => (1.0, 0.73, 0.30),
            3 => (0.72, 0.50, 1.0),
            4 => (1.0, 1.0, 1.0),
            _ => (0.25, 0.88, 0.75),
        }
    }

    pub fn surface(self) -> (f32, f32, f32) {
        if self.theme == 4 {
            (0.0, 0.0, 0.0)
        } else {
            (0.018, 0.020, 0.026)
        }
    }

    pub fn ui_scale(self, display_height: f32) -> f32 {
        let v = self.validated();
        ((display_height / 720.0).clamp(0.65, 3.0) * v.scale as f32 / 100.0)
            .max(8.0 / v.text_size as f32)
    }

    pub fn font_size(self, display_height: f32) -> f32 {
        let display_scale = (display_height / 720.0).clamp(0.65, 3.0);
        (self.validated().text_size as f32 * self.ui_scale(display_height))
            .min(24.0 * display_scale)
    }

    pub fn panel_size(self, width: f32, height: f32) -> [f32; 2] {
        let v = self.validated();
        [
            (v.width as f32 * width / 1280.0).min(width),
            (v.height as f32 * height / 720.0).min(height),
        ]
    }

    pub fn placement(self, width: f32, height: f32) -> ([f32; 2], [f32; 2]) {
        let v = self.validated();
        let x = width * (v.offset_x as f32 / 100.0 + v.position_x as f32 / 1280.0);
        let y = height * (v.offset_y as f32 / 100.0 + v.position_y as f32 / 720.0);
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
    pub const APPEARANCE_CATEGORY: u8 = 4;
    pub const APPEARANCE_ROWS: usize = 14;

    pub fn appearance_page(&self) -> bool {
        self.training_categories_active
            && self.training_category == Self::APPEARANCE_CATEGORY
    }

    pub fn appearance_panel(&self) -> RecipePanel {
        let v = self.appearance.validated();
        let themes = ["Teal", "Blue", "Amber", "Violet", "High contrast"];
        let anchors = [
            "Top left",
            "Top right",
            "Bottom left",
            "Bottom right",
            "Center",
        ];
        let mut panel = RecipePanel {
            header: vec!["Menu appearance".into()],
            body: vec![
                format!("Accent color: {}", themes[v.theme as usize]),
                format!("UI scale: {}%", v.scale),
                format!("Text size: {}", v.text_size),
                format!("Width: {} px", v.width),
                format!("Height: {} px", v.height),
                format!("Location: {}", anchors[v.anchor as usize]),
                format!("Position X: {} px", v.position_x),
                format!("Position Y: {} px", v.position_y),
                format!("Horizontal inset: {}%", v.offset_x),
                format!("Vertical inset: {}%", v.offset_y),
                format!("Corner rounding: {} px", v.rounding),
                format!("Background opacity: {}%", v.opacity),
                "Restore defaults".into(),
                "Save appearance".into(),
            ],
            footer: vec![self.appearance_status.clone().unwrap_or_else(|| {
                "Hold L + D-pad: adjust | Select Save appearance to save | Release L: gameplay"
                    .into()
            })],
            focus: Some(self.appearance_row),
            ..Default::default()
        };
        for (index, text) in panel.body.iter().enumerate() {
            let widget = match index {
                0 => PanelWidget::Choice {
                    label: "Accent color".into(),
                    value: themes[v.theme as usize].into(),
                },
                5 => PanelWidget::Choice {
                    label: "Anchor".into(),
                    value: anchors[v.anchor as usize].into(),
                },
                12 | 13 => PanelWidget::Action {
                    label: text.clone(),
                },
                _ => {
                    let (label, value, min, max, percent) = match index {
                        1 => ("UI scale", v.scale, 50, 200, true),
                        2 => ("Text size", v.text_size, 12, 24, false),
                        3 => ("Width", v.width, 240, 1200, false),
                        4 => ("Height", v.height, 360, 680, false),
                        6 => ("Position X", v.position_x, 0, 800, false),
                        7 => ("Position Y", v.position_y, 0, 360, false),
                        8 => ("Horizontal inset", v.offset_x, 0, 40, true),
                        9 => ("Vertical inset", v.offset_y, 0, 40, true),
                        10 => ("Corner rounding", v.rounding, 0, 24, false),
                        11 => ("Background opacity", v.opacity, 35, 100, true),
                        _ => unreachable!(),
                    };
                    PanelWidget::Meter {
                        label: label.into(),
                        fraction: (value - min) as f32 / (max - min) as f32,
                        value: format!("{value}{}", if percent { "%" } else if index == 2 { " pt" } else { " px" }),
                    }
                }
            };
            panel.rows.push(PanelRow {
                field: Some(PanelField::Appearance(index)),
                widget,
            });
        }
        panel
    }

    pub(super) fn appearance_input(&mut self, buttons: u32, pressed: u32, pad: u32) -> Option<u32> {
        if self.menu_hidden
            || !self.appearance_page()
            || self.training_tab_focus
            || !self.menu_navigation()
        {
            return None;
        }
        let row_count = Self::APPEARANCE_ROWS;
        let repeat = pad.count_ones() == 1 && self.hold.step(pad);
        if pad.count_ones() == 1 && (pressed & pad != 0 || repeat) {
            if pad & (DPAD_UP | DPAD_DOWN) != 0 {
                self.appearance_row = cycle(self.appearance_row, row_count, pad == DPAD_DOWN);
            } else {
                self.adjust_appearance(pad == DPAD_RIGHT);
            }
            self.view_changed();
        } else if pad == 0 {
            self.hold.reset();
        }
        let defaults_row = 12;
        let save_row = defaults_row + 1;
        if pressed & MAPPER_A != 0 && self.appearance_row == defaults_row || pressed & MAPPER_X != 0
        {
            self.appearance = Appearance::default();
            self.appearance_status = Some("Defaults restored — select Save appearance".into());
            self.view_changed();
        }
        if pressed & MAPPER_Y != 0 || pressed & MAPPER_A != 0 && self.appearance_row == save_row {
            self.appearance_save_requested = true;
            self.view_changed();
        }
        if pressed & MAPPER_B != 0 {
            self.set_training_category(Self::APPEARANCE_CATEGORY);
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

    fn adjust_appearance(&mut self, forward: bool) {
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
            3 => v.width = adjust(v.width, 20, 240, 1200),
            4 => v.height = adjust(v.height, 20, 360, 680),
            5 => v.anchor = cycle(v.anchor as usize, 5, forward) as u8,
            6 => v.position_x = adjust(v.position_x, 10, 0, 800),
            7 => v.position_y = adjust(v.position_y, 10, 0, 360),
            8 => v.offset_x = adjust(v.offset_x, 1, 0, 40),
            9 => v.offset_y = adjust(v.offset_y, 1, 0, 40),
            10 => v.rounding = adjust(v.rounding, 2, 0, 24),
            11 => v.opacity = adjust(v.opacity, 5, 35, 100),
            _ => {}
        }
        if self.appearance_row < 12 {
            self.appearance_status = Some("Unsaved appearance — select Save appearance".into());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_appearance.rs"]
mod tests;
