pub(super) fn control_width(available: f32, font_height: f32) -> f32 {
    available.max(1.0).min((font_height * 8.0).max(1.0))
}

pub(super) fn button_width(available: f32, label_width: f32, padding: f32) -> f32 {
    available
        .max(1.0)
        .min((label_width + padding * 2.0).max(1.0))
}

pub(super) fn row_columns(available: f32, font_height: f32, gap: f32) -> Option<(f32, f32)> {
    let content = (available - gap).max(1.0);
    (content >= font_height * 14.0).then_some((content * 0.48, content * 0.52))
}

#[cfg(test)]
#[path = "../../../tests/unit/live/settings_menu/layout.rs"]
mod tests;
