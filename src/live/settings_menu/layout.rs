pub(super) fn control_width(available: f32, font_height: f32) -> f32 {
    available.max(1.0).min((font_height * 18.0).max(1.0))
}
