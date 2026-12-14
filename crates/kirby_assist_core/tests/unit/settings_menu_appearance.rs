use super::*;

#[test]
fn damaged_preferences_are_clamped_and_unknown_keys_rejected() {
    let v = Appearance::parse(
        r#"{"scale":65535,"text_size":0,"anchor":255,"theme":255,"opacity":0,"offset_x":65535}"#,
    )
    .unwrap();
    assert_eq!(
        (
            v.scale,
            v.text_size,
            v.anchor,
            v.theme,
            v.opacity,
            v.offset_x
        ),
        (200, 12, 4, 4, 35, 40)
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
        let consumed = m.input(
            b | MENU_STICK_CLICK | crate::shared::native_input::MAPPER_L,
            &p,
        );
        consumed
    };
    tap(&mut m, DPAD_RIGHT);
    assert_eq!(m.appearance.theme, 1);
    tap(&mut m, DPAD_DOWN);
    tap(&mut m, DPAD_RIGHT);
    assert_eq!(m.appearance.scale, 105);
    super::super::select_menu_action(&mut m, &p, "Save appearance", true);
    assert!(m.appearance_save_requested);
    m.appearance_row = 13;
    super::super::select_menu_action(&mut m, &p, "Save appearance", true);
    assert!(m.appearance_save_requested);
    assert!(!m.save_requested && m.preview_slot.is_none());
    m.appearance_row = 12;
    super::super::select_menu_action(&mut m, &p, "Restore appearance defaults", true);
    assert_eq!(m.appearance, Appearance::default());
    m.appearance_row = 0;
    tap(&mut m, DPAD_UP);
    super::super::select_menu_action(&mut m, &p, "Back", true);
    assert!(!m.training_tab_focus);
}

#[test]
fn appearance_actions_require_navigation_but_saving_does_not_require_training() {
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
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
    m.appearance_row = 13;
    super::super::select_menu_action(&mut m, &p, "Save appearance", false);
    assert!(m.appearance_save_requested);
    assert!(!m.save_requested && m.preview_slot.is_none());
    m.input_with_editing(0, &p, false);
    m.appearance_row = 13;
    super::super::select_menu_action(&mut m, &p, "Save appearance", false);
    assert!(
        m.appearance_save_requested,
        "the selected Save row must work too"
    );
    assert!(!m.save_requested && m.preview_slot.is_none());
    assert_eq!(m.appearance.theme, 2, "Save must not reset appearance");
}

#[test]
fn panel_size_remains_independent_of_font_and_inside_screen() {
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
                assert_eq!(size, [680.0 * width / 1280.0, 560.0 * height / 720.0]);
                previous = size;
            }
        }
    }
    let legacy = Appearance::parse(r#"{"compact":true,"theme":2}"#).unwrap();
    assert_eq!(legacy.theme, 2);
    assert!(!legacy.to_json().unwrap().contains("compact"));
}

#[test]
fn narrow_dimensions_survive_validation_saving_and_controller_adjustments() {
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    m.appearance_row = 3;
    m.appearance.width = 260;
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, &p);
    assert_eq!(m.appearance.width, 240);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_LEFT, &p);
    assert_eq!(m.appearance.width, 240);
    let saved = Appearance::parse(&m.appearance.to_json().unwrap()).unwrap();
    assert_eq!(saved.panel_size(1280.0, 720.0)[0], 240.0);
    assert_eq!(saved.panel_size(640.0, 360.0)[0], 120.0);
    m.input(0, &p);
    m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p);
    assert_eq!(m.appearance.width, 260);
    assert!(m.appearance_status.as_ref().unwrap().contains("Unsaved"));
}

#[test]
fn ordered_appearance_fields_adjust_the_displayed_setting() {
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    for (row, label) in [
        (3, "Width:"),
        (4, "Height:"),
        (5, "Location:"),
        (6, "Position X:"),
        (7, "Position Y:"),
        (8, "Horizontal inset:"),
        (9, "Vertical inset:"),
        (10, "Corner rounding:"),
        (11, "Background opacity:"),
    ] {
        m.appearance_row = row;
        let before = m.appearance_panel();
        assert!(before.body[row].starts_with(label));
        m.input(0, &p);
        m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_RIGHT, &p);
        let after = m.appearance_panel();
        assert_ne!(before.body[row], after.body[row]);
        for other in 0..MenuSelection::APPEARANCE_ROWS {
            if other != row {
                assert_eq!(before.body[other], after.body[other]);
            }
        }
        assert!(!m.appearance_save_requested);
    }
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
