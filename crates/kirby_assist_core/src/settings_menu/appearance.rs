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
            width: 680,
            height: 560,
            position_x: 8,
            position_y: 8,
            rounding: 6,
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
        (display_height / 720.0).clamp(0.65, 3.0) * v.scale as f32 / 100.0
    }

    pub fn font_size(self, display_height: f32) -> f32 {
        let display_scale = (display_height / 720.0).clamp(0.65, 3.0);
        self.validated().text_size as f32 * display_scale
    }

    pub fn panel_size(self, width: f32, height: f32) -> [f32; 2] {
        let v = self.validated();
        [
            (v.width as f32 * width / 1280.0 * v.scale as f32 / 100.0).max(240.0_f32.min(width)).min(width),
            (v.height as f32 * height / 720.0 * v.scale as f32 / 100.0).max(300.0_f32.min(height)).min(height),
        ]
    }

    pub fn workspace_size(self, width: f32, height: f32, editor: bool) -> [f32; 2] {
        let [w, h] = self.panel_size(width, height);
        if editor { [(w * 1.2).min(width), (h * 1.1).min(height)] } else { [w, h] }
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
        if !self.appearance_advanced {
            let mut body = Vec::new();
            let mut rows = Vec::new();
            let mut focus = None;
            for (i, (text, row)) in panel.body.into_iter().zip(panel.rows).enumerate() {
                if self.appearance_visible(i) {
                    if i == self.appearance_row { focus = Some(body.len()); }
                    body.push(text); rows.push(row);
                }
            }
            panel.body = body; panel.rows = rows; panel.focus = focus;
        }
        panel
    }

    pub fn set_appearance_advanced(&mut self, advanced: bool) {
        self.appearance_advanced = advanced;
        self.appearance_row = 0;
        self.content_changed();
    }

    fn appearance_visible(&self, row: usize) -> bool {
        self.appearance_advanced || matches!(row, 0..=5 | 11..=13) || row == self.appearance_row
    }

    pub(super) fn apply_appearance_action(&mut self) {
        match self.appearance_row {
            12 => {
                self.appearance = Appearance::default();
                self.appearance_status = Some("Defaults restored".into());
            }
            13 => self.appearance_save_requested = true,
            _ => {}
        }
        self.content_changed();
    }

    pub(super) fn appearance_input(&mut self, pressed: u32, pad: u32) -> Option<u32> {
        if self.menu_hidden
            || !self.appearance_page()
            || self.training_tab_focus
            || !self.menu_navigation()
        {
            return None;
        }
        let single = pad.count_ones() == 1;
        let repeat = self.hold.step(if single { pad } else { 0 });
        if single && (pressed & pad != 0 || repeat) {
            match pad {
                DPAD_UP | DPAD_DOWN => {
                    let mut next = self.appearance_row;
                    for _ in 0..Self::APPEARANCE_ROWS {
                        next = cycle(next, Self::APPEARANCE_ROWS, pad == DPAD_DOWN);
                        if self.appearance_visible(next) { self.appearance_row = next; break; }
                    }
                }
                _ if self.appearance_row < 12 => self.adjust_appearance(pad == DPAD_RIGHT),
                _ => {}
            }
            self.content_changed();
        }
        self.pad_quarantine |= pad;
        Some(MAPPER_DPAD_BUTTONS | MAPPER_MINUS | MENU_STICK_CLICK | MAPPER_L)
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
            self.appearance_status = Some("Unsaved appearance".into());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_appearance.rs"]
mod tests;
