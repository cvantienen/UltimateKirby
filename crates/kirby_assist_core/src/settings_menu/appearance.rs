use super::*;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuPreferences {
    pub appearance: Appearance,
    pub assistance_off: bool,
    pub favorite_fighters: u128,
}

impl MenuPreferences {
    pub fn parse(source: &str) -> Result<Self, String> {
        let document = source.parse::<toml::Table>().map_err(|e| e.to_string())?;
        let Some(menu) = document.get("menu") else { return Ok(Self::default()) };
        let appearance: Appearance = menu.clone().try_into().map_err(|e: toml::de::Error| e.to_string())?;
        let assistance_off = match menu.get("assistance_enabled") {
            None => false,
            Some(toml::Value::Boolean(enabled)) => !enabled,
            _ => return Err("menu.assistance_enabled must be true or false".into()),
        };
        let mut favorite_fighters = 0;
        if let Some(value) = menu.get("favorite_fighters") {
            let ids = value.as_array().ok_or("Expected a list of favorite fighter IDs")?;
            for id in ids {
                let kind = id.as_integer().filter(|n| (0..128).contains(n))
                    .ok_or("Invalid favorite fighter ID")?;
                favorite_fighters |= 1u128 << kind;
            }
        }
        Ok(Self { appearance: appearance.validated(), assistance_off, favorite_fighters })
    }

    pub fn update(self, source: &str) -> Result<String, String> {
        let mut document = source.parse::<toml::Table>().map_err(|e| e.to_string())?;
        let menu = document.entry("menu").or_insert_with(|| toml::Value::Table(toml::Table::new()))
            .as_table_mut().ok_or("Expected a [menu] table in config.toml")?;
        let fields = toml::Table::try_from(self.appearance.validated()).map_err(|e| e.to_string())?;
        menu.extend(fields);
        menu.insert("assistance_enabled".into(), toml::Value::Boolean(!self.assistance_off));
        let ids = (0..128).filter(|id| self.favorite_fighters & (1u128 << id) != 0)
            .map(toml::Value::Integer).collect();
        menu.insert("favorite_fighters".into(), toml::Value::Array(ids));
        toml::to_string_pretty(&document).map_err(|e| e.to_string())
    }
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
            width: 480,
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

    fn centered_offset(&self, row: usize) -> bool {
        self.anchor == 4 && (6..=9).contains(&row)
    }

    pub fn validated(mut self) -> Self {
        self.theme = self.theme.min(THEMES.len() as u8 - 1);
        self.anchor = self.anchor.min(ANCHORS.len() as u8 - 1);
        for row in 1..MenuSelection::RESTORE_APPEARANCE {
            if let Some(Meter { value, min, max, .. }) = self.meter(row) {
                *value = (*value).clamp(min, max);
            }
        }
        self
    }

    pub fn scheme(self) -> ThemeScheme {
        let rgb = |hex: u32| ((hex >> 16) as f32 / 255.0,
            ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0);
        // Opaque control surfaces keep game scenery out of the text contrast.
        let [surface, row, selected, text, muted, accent, value, success, warning, error] =
            match self.theme.min(THEMES.len() as u8 - 1) {
                1 => [0x160e13, 0x281623, 0x481b31, 0xfffaf2, 0xe3c9cc, 0xff86ac, 0xffd166, 0xadff68, 0xffca77, 0xff9890],
                2 => [0x070f20, 0x101e34, 0x173250, 0xf6fbff, 0xbad7f0, 0x58dfff, 0xc5baff, 0x66ffcf, 0xffdc77, 0xffa5ba],
                3 => [0x001513, 0x042521, 0x063b32, 0xfffae7, 0xc0e0d6, 0x38ffe0, 0xffdd76, 0xc3ff76, 0xffc982, 0xffaaa0],
                4 => [0x000000, 0x0d0d0d, 0x102648, 0xffffff, 0xe3eaff, 0x00ffff, 0xfff66b, 0x55ff88, 0xffc45a, 0xff9898],
                _ => [0x100b1f, 0x1d1632, 0x372456, 0xfcfaff, 0xd1c8ef, 0xff94d4, 0x56eeff, 0x68ffb7, 0xffda72, 0xff9d9d],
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
    pub const RESTORE_APPEARANCE: usize = 12;
    const UNDO_APPEARANCE: usize = Self::RESTORE_APPEARANCE + 1;
    pub const APPEARANCE_ROWS: usize = Self::UNDO_APPEARANCE + 1;

    pub fn appearance_action_selected(&self) -> bool {
        self.appearance_page() && self.appearance_row >= Self::RESTORE_APPEARANCE
    }

    pub fn appearance_page(&self) -> bool {
        self.training_categories_active && self.training_category == Self::APPEARANCE_CATEGORY
    }

    pub fn sync_appearance(&mut self, appearance: Appearance) {
        if self.appearance != appearance {
            self.appearance = appearance;
            self.previous_appearance = None;
            self.appearance_status = None;
            self.content_changed();
        }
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
                Self::RESTORE_APPEARANCE | Self::UNDO_APPEARANCE => {
                    let label = if row == Self::RESTORE_APPEARANCE { "Restore defaults" } else { "Undo appearance" };
                    (label.into(), PanelWidget::Action { label: label.into() })
                }
                _ => {
                    let centered = appearance.centered_offset(row);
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
        row < Self::APPEARANCE_ROWS && !self.appearance.centered_offset(row)
    }

    pub(super) fn apply_appearance_action(&mut self) {
        match self.appearance_row {
            Self::RESTORE_APPEARANCE => {
                if self.appearance != Appearance::default() {
                    self.previous_appearance = Some(self.appearance);
                    self.appearance = Appearance::default();
                }
                self.appearance_status = Some("Defaults restored".into());
            }
            Self::UNDO_APPEARANCE => {
                if let Some(old) = self.previous_appearance.take() {
                    self.appearance = old;
                    self.appearance_status = Some("Appearance restored".into());
                } else {
                    self.appearance_status = Some("Nothing to undo".into());
                }
            }
            _ => {}
        }
        self.content_changed();
    }

    pub(super) fn appearance_input(&mut self, pressed: u32, pad: u32) -> Option<u32> {
        if self.menu_hidden || !self.appearance_page() || !self.menu_navigation() {
            return None;
        }
        if self.hold.direction_due(pad, pressed, true) {
            match pad {
                DPAD_UP | DPAD_DOWN => {
                    let mut rows = cycle_indices(self.appearance_row, Self::APPEARANCE_ROWS, pad == DPAD_DOWN);
                    if let Some(next) = rows.find(|&row| self.appearance_visible(row)) {
                        self.appearance_row = next;
                    }
                }
                _ if self.appearance_row < Self::RESTORE_APPEARANCE => self.adjust_appearance(pad == DPAD_RIGHT),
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
