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
}

#[derive(Clone, Copy)]
pub struct ThemeScheme {
    pub surface: (f32, f32, f32),
    pub row: (f32, f32, f32),
    pub selected: (f32, f32, f32),
    pub text: (f32, f32, f32),
    pub muted: (f32, f32, f32),
    pub accent: (f32, f32, f32),
    pub value: (f32, f32, f32),
    pub success: (f32, f32, f32),
    pub warning: (f32, f32, f32),
    pub error: (f32, f32, f32),
}

pub const THEMES: [&str; 5] = ["Dracula", "Monokai", "Nord", "Solarized Dark", "High contrast"];

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: 0,
            scale: 100,
            text_size: 17,
            anchor: 0,
            offset_x: 0,
            offset_y: 0,
            opacity: 100,
            width: 680,
            height: 560,
            position_x: 8,
            position_y: 8,
            rounding: 6,
        }
    }
}

const ANCHORS: [&str; 5] = ["Top left", "Top right", "Bottom left", "Bottom right", "Center"];

/// Display, editing and validation use the same units, bounds and increments.
struct Meter<'a> {
    label: &'static str,
    value: &'a mut u16,
    min: u16,
    max: u16,
    step: u16,
    unit: &'static str,
}

impl Appearance {
    fn meter(&mut self, row: usize) -> Option<Meter<'_>> {
        let (label, value, min, max, step, unit) = match row {
            1 => ("UI scale", &mut self.scale, 50, 200, 5, "%"),
            2 => ("Text size", &mut self.text_size, 12, 24, 1, " pt"),
            3 => ("Width", &mut self.width, 240, 1200, 20, " px"),
            4 => ("Height", &mut self.height, 360, 680, 20, " px"),
            6 => ("Position X", &mut self.position_x, 0, 800, 10, " px"),
            7 => ("Position Y", &mut self.position_y, 0, 360, 10, " px"),
            8 => ("Horizontal inset", &mut self.offset_x, 0, 40, 1, "%"),
            9 => ("Vertical inset", &mut self.offset_y, 0, 40, 1, "%"),
            10 => ("Corner rounding", &mut self.rounding, 0, 24, 2, " px"),
            11 => ("Background opacity", &mut self.opacity, 35, 100, 5, "%"),
            _ => return None,
        };
        Some(Meter { label, value, min, max, step, unit })
    }

    pub fn validated(mut self) -> Self {
        self.theme = self.theme.min(THEMES.len() as u8 - 1);
        self.anchor = self.anchor.min(ANCHORS.len() as u8 - 1);
        for row in 1..12 {
            if let Some(Meter { value, min, max, .. }) = self.meter(row) {
                *value = (*value).clamp(min, max);
            }
        }
        self
    }

    pub fn parse(source: &str) -> Result<Self, String> {
        Self::from_toml_value(source.parse::<toml::Value>().map_err(|e| e.to_string())?)
    }

    pub fn from_toml_value(value: toml::Value) -> Result<Self, String> {
        let toml::Value::Table(mut fields) = value else { return Err("menu: expected a TOML table".into()) };
        // Structured extensions remain data, never appearance controls.
        fields.remove("show_help");
        fields.retain(|key, value| matches!(key, "theme" | "scale" | "text_size" | "anchor"
            | "offset_x" | "offset_y" | "opacity" | "width" | "height" | "position_x" | "position_y"
            | "rounding") || (!value.is_table() && !value.is_array()));
        let appearance: Self = toml::Value::Table(fields).try_into().map_err(|e: toml::de::Error| e.to_string())?;
        Ok(appearance.validated())
    }

    pub fn to_toml_value(self) -> Result<toml::Value, String> {
        toml::Value::try_from(self.validated()).map_err(|e| e.to_string())
    }

    pub fn to_toml(self) -> Result<String, String> {
        toml::to_string_pretty(&self.validated()).map_err(|e| e.to_string())
    }

    pub fn scheme(self) -> ThemeScheme {
        let rgb = |hex: u32| ((hex >> 16) as f32 / 255.0,
            ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0);
        // Opaque control surfaces keep game scenery out of the text contrast.
        let [surface, row, selected, text, muted, accent, value, success, warning, error] =
            match self.theme.min(THEMES.len() as u8 - 1) {
                1 => [0x121410, 0x1c1f19, 0x382331, 0xfffcef, 0xc5c9b6, 0xff83ae, 0x78e5ff, 0xb4f36b, 0xffd678, 0xff9585],
                2 => [0x101925, 0x192535, 0x203951, 0xf5faff, 0xc1cfdf, 0x98d9ff, 0xa7f3ed, 0xc0eba1, 0xffdc99, 0xffa9b0],
                3 => [0x001b22, 0x03272e, 0x083d42, 0xfff5dc, 0xc0d6cf, 0x5ce7ce, 0x91ccff, 0xc4e773, 0xffd372, 0xffab94],
                4 => [0x000000, 0x090909, 0x122943, 0xffffff, 0xdadada, 0x00ffff, 0xfff070, 0x63ff89, 0xffbc56, 0xff909c],
                _ => [0x11111e, 0x1c1c30, 0x322949, 0xfaf9ff, 0xcac6e5, 0xd0adff, 0x84e8ff, 0x79f6ac, 0xffda88, 0xff9fae],
            };
        ThemeScheme { surface: rgb(surface), row: rgb(row), selected: rgb(selected),
            text: rgb(text), muted: rgb(muted),
            accent: rgb(accent), value: rgb(value), success: rgb(success),
            warning: rgb(warning), error: rgb(error) }
    }

    pub fn accent(self) -> (f32, f32, f32) { self.scheme().accent }

    pub fn surface(self) -> (f32, f32, f32) { self.scheme().surface }

    pub fn ui_scale(self, display_height: f32) -> f32 {
        let v = self.validated();
        (display_height / 720.0).clamp(0.65, 3.0) * v.scale as f32 / 100.0
    }

    pub fn font_size(self, display_height: f32) -> f32 {
        let display_scale = (display_height / 720.0).clamp(0.65, 3.0);
        (self.validated().text_size as f32 * display_scale).round().max(8.)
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
        self.training_categories_active && self.training_category == Self::APPEARANCE_CATEGORY
    }

    pub fn appearance_panel(&self) -> RecipePanel {
        let mut appearance = self.appearance.validated();
        let mut panel = RecipePanel {
            header: vec!["Menu appearance".into()],
            focus: Some(self.appearance_row),
            ..Default::default()
        };
        for row in 0..Self::APPEARANCE_ROWS {
            let (text, widget) = match row {
                0 | 5 => {
                    let (title, label, value) = if row == 0 {
                        ("Color theme", "Color theme", THEMES[appearance.theme as usize])
                    } else {
                        ("Location", "Anchor", ANCHORS[appearance.anchor as usize])
                    };
                    (format!("{title}: {value}"), PanelWidget::Choice { label: label.into(), value: value.into() })
                }
                12 | 13 => {
                    let label = if row == 12 { "Restore defaults" } else { "Save appearance" };
                    (label.into(), PanelWidget::Action { label: label.into() })
                }
                _ => {
                    let centered = appearance.anchor == 4 && (6..=9).contains(&row);
                    let Meter { label, value, min, max, unit, .. } = appearance.meter(row).unwrap();
                    let text = format!("{label}: {value}{}", if row == 2 { "" } else { unit });
                    let widget = if centered {
                        PanelWidget::Field { label: label.into(), value: "Centered".into() }
                    } else {
                        PanelWidget::Meter {
                            label: label.into(),
                            fraction: f32::from(*value - min) / f32::from(max - min),
                            value: format!("{value}{unit}"),
                        }
                    };
                    (text, widget)
                }
            };
            panel.push_field(text, Some(PanelField::Appearance(row)), widget);
        }
        panel
    }

    fn appearance_visible(&self, row: usize) -> bool {
        row < Self::APPEARANCE_ROWS && !(self.appearance.anchor == 4 && (6..=9).contains(&row))
    }

    pub(super) fn apply_appearance_action(&mut self) {
        match self.appearance_row {
            12 => {
                if self.appearance != Appearance::default() {
                    self.previous_appearance = Some(self.appearance);
                    self.appearance = Appearance::default();
                }
                self.appearance_status = Some("Defaults restored".into());
            }
            13 => self.appearance_save_requested = true,
            _ => {}
        }
        self.content_changed();
    }

    pub(super) fn appearance_input(&mut self, pressed: u32, pad: u32) -> Option<u32> {
        if self.menu_hidden || !self.appearance_page() || !self.menu_navigation() {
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
        if !self.appearance_visible(self.appearance_row) { return; }
        let previous = self.appearance;
        match self.appearance_row {
            0 => self.appearance.theme = cycle(previous.theme as usize, THEMES.len(), forward) as u8,
            5 => self.appearance.anchor = cycle(previous.anchor as usize, ANCHORS.len(), forward) as u8,
            row => {
                let Some(Meter { value, step, min, max, .. }) = self.appearance.meter(row) else { return };
                *value = if forward {
                    value.saturating_add(step).min(max)
                } else {
                    value.saturating_sub(step).max(min)
                };
            }
        }
        if self.appearance != previous {
            self.previous_appearance = Some(previous);
            self.appearance_status = Some("Unsaved appearance".into());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/settings_menu_appearance.rs"]
mod tests;
