use super::*;

#[test]
fn damaged_preferences_are_clamped_and_unknown_extensions_ignored() {
    let v = Appearance::parse(
        "scale=65535\ntext_size=0\nanchor=255\ntheme=255\nopacity=0\noffset_x=65535",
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
    assert!(Appearance::parse("scale=\"large\"").is_err());
    assert!(Appearance::parse("unrecognized={value=true}").is_ok());
    assert_eq!(Appearance::parse("").unwrap(), Appearance::default());
}

#[test]
fn theme_selection_updates_the_displayed_name_and_full_scheme() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    m.appearance_row = 0;
    let first = m.appearance.scheme();
    m.adjust_appearance(true);
    let next = m.appearance.scheme();
    assert!(matches!(&m.appearance_panel().rows[0].widget,
        PanelWidget::Choice { value, .. } if value == "Monokai"));
    assert_ne!(first.surface, next.surface);
    assert_ne!(first.accent, next.accent);
    assert_ne!(first.muted, next.muted);
    let saved = Appearance::parse(&m.appearance.to_toml().unwrap()).unwrap();
    assert_eq!(saved, m.appearance);
}

#[test]
fn theme_foreground_colors_remain_readable_on_their_surfaces() {
    fn luminance(rgb: (f32, f32, f32)) -> f32 {
        let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * linear(rgb.0) + 0.7152 * linear(rgb.1) + 0.0722 * linear(rgb.2)
    }
    for theme in 0..THEMES.len() {
        let scheme = Appearance { theme: theme as u8, ..Default::default() }.scheme();
        for surface in [scheme.surface, scheme.row, scheme.selected] {
            let background = luminance(surface);
            for foreground in [scheme.text, scheme.muted, scheme.accent, scheme.value,
                scheme.success, scheme.warning, scheme.error] {
                let contrast = (luminance(foreground) + 0.05) / (background + 0.05);
                assert!(contrast >= 4.5, "{} foreground contrast: {contrast}", THEMES[theme]);
            }
        }
    }
}

#[test]
fn clamped_appearance_adjustment_preserves_the_last_useful_undo() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    m.appearance_row = 3;
    m.appearance.width = 260;
    m.adjust_appearance(false);
    let previous = m.previous_appearance;
    m.adjust_appearance(false);
    assert_eq!(m.previous_appearance, previous);
    assert_eq!(m.appearance.width, 240);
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
    assert!(m.dropdown_title().is_none());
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
                assert!(size[0] <= width && size[1] <= height);
                assert_eq!(size, [(680.0 * width / 1280.0 * scale as f32 / 100.0).max(240.0_f32.min(width)).min(width), (560.0 * height / 720.0 * scale as f32 / 100.0).max(300.0_f32.min(height)).min(height)]);
                assert_eq!(v.font_size(height), (text_size as f32 * (height / 720.0).clamp(0.65, 3.0)).round().max(8.));
                previous = size;
            }
        }
    }
    assert!(Appearance::parse("compact=true\ntheme=2").is_err());
    assert!(Appearance::parse("hide_battle_hud=true").is_err());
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
    let saved = Appearance::parse(&m.appearance.to_toml().unwrap()).unwrap();
    assert_eq!(saved.panel_size(1280.0, 720.0)[0], 240.0);
    assert_eq!(saved.panel_size(640.0, 360.0)[0], 240.0);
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
        let direction = if row == 11 { DPAD_LEFT } else { DPAD_RIGHT };
        m.input(MAPPER_L | MENU_STICK_CLICK | direction, &p);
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
fn appearance_shows_all_fields_and_preserves_their_values() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    m.menu_hidden = false;
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    m.appearance.position_x = 80;
    assert_eq!(m.appearance_panel().body.len(), MenuSelection::APPEARANCE_ROWS);
    m.appearance_row = 5;
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(m.appearance_row, 6);
    assert_eq!(m.appearance_panel().focus, Some(6));
    assert_eq!(m.appearance_panel().body.len(), MenuSelection::APPEARANCE_ROWS);
    m.appearance_row = 6;
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | DPAD_RIGHT, &p);
    assert_eq!(m.appearance.position_x, 90);
    assert_eq!(m.appearance.position_x, 90);
    assert_eq!(m.appearance_panel().body.len(), MenuSelection::APPEARANCE_ROWS);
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


#[test]
fn restoring_defaults_twice_keeps_the_last_real_appearance_change() {
    let mut menu = MenuSelection::new(&MenuPresets::EMPTY);
    menu.appearance.theme = 3;
    let customized = menu.appearance;
    menu.appearance_row = 12;
    menu.apply_appearance_action();
    menu.apply_appearance_action();
    assert_eq!(menu.appearance, Appearance::default());
    assert_eq!(menu.previous_appearance, Some(customized));
}

#[test]
fn closing_the_menu_discards_pending_confirm_and_one_shot_save_requests_reset() {
    let mut menu = MenuSelection::new(&MenuPresets::EMPTY);
    menu.menu_hidden = false;
    menu.menu_action_cursor = Some(1);
    menu.select_pending = true;
    menu.toggle_menu();
    assert!(menu.menu_hidden && !menu.select_pending && menu.menu_action_cursor.is_none());
    menu.save_all_requested = true;
    menu.appearance_save_requested = true;
    menu.reset_inputs();
    assert!(!menu.save_all_requested && !menu.appearance_save_requested);
}
