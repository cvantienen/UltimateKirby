pub(super) fn control_width(available: f32, font_height: f32) -> f32 {
    available.max(1.0).min((font_height * 8.0).max(1.0))
}

pub(super) fn button_width(available: f32, label_width: f32, padding: f32) -> f32 {
    available.max(1.0).min((label_width + padding * 2.0).max(1.0))
}

pub(super) fn row_columns(available: f32, font_height: f32, gap: f32) -> Option<(f32, f32)> {
    let content = (available - gap).max(1.0);
    (content >= font_height * 14.0).then_some((content * 0.48, content * 0.52))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_fit_labels_without_filling_the_panel() {
        assert_eq!(button_width(400.0, 80.0, 2.0), 84.0);
        assert_eq!(button_width(60.0, 80.0, 2.0), 60.0);
        assert_eq!(button_width(0.0, 80.0, 2.0), 1.0);
    }

    #[test]
    fn compact_rows_reserve_separate_label_and_value_columns() {
        let (label, value) = row_columns(300.0, 15.0, 8.0).unwrap();
        assert!((label + value + 8.0 - 300.0).abs() < 0.001);
        assert!(value > label);
        assert!(row_columns(180.0, 15.0, 8.0).is_none());
        assert!(row_columns(0.0, 15.0, 8.0).is_none());
        assert!(row_columns(300.0, 24.0, 8.0).is_none());
    }

    #[test]
    fn sliders_remain_bounded_in_narrow_panels() {
        assert_eq!(control_width(400.0, 20.0), 160.0);
        assert_eq!(control_width(60.0, 20.0), 60.0);
        assert_eq!(control_width(0.0, 20.0), 1.0);
    }
}
