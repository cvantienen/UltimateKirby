#[test]
fn controls_follow_page_content_and_preserve_status_messages() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.input(0, &profile.menu_options);
    let empty = view::build(profile, &menu, false, 0).unwrap();
    let empty_text = draw(&empty, false);
    assert!(empty_text.iter().any(|text| text == "L+R3  Select"));
    assert!(empty_text.iter().any(|text| text == empty.commands[0].to_str().unwrap()));
    menu.save_status = Some("Save failed: device unavailable".into());
    let status = view::build(profile, &menu, false, 0).unwrap();
    draw(&status, false);
    TRACE.with(|trace| {
        let trace = trace.borrow();
        let message = trace.layout_text.iter().position(|(_, text, _, _)| text == "Save failed: device unavailable").unwrap();
        let heading = trace.layout_text.iter().position(|(_, text, _, _)| text.ends_with(" / Ledge")).unwrap();
        assert!(message > heading);
        let bar = trace.layout_text.iter().position(|(_, text, _, _)| text == "L+R3  Select").unwrap();
        let content = trace.layout_text.iter().position(|(name, _, _, _)| name == "##menu_values").unwrap();
        assert!(heading < message && message < content && content < bar);
        assert!(!trace.text.iter().any(|t| t.contains("Actions")));
    });
}

#[test]
fn default_pages_show_their_controls_without_opening_a_menu() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    input(&mut menu, profile, 0, true);
    for page in MenuSelection::PAGE_ORDER.into_iter().chain([7, 8]) {
        match page {
            7 => {
                menu.set_training_category(0);
                direct_command(&mut menu, profile, "Edit sequence", true);
            }
            8 => direct_command(&mut menu, profile, "Next step", true),
            _ => menu.set_training_category(page),
        }
        let snapshot = view::build(profile, &menu, false, 0).unwrap();
        assert!(snapshot.command_cursor.is_none());
        for (w, h) in [(640., 360.), (1280., 720.), (1920., 1080.)] {
            render_default(&snapshot, w, h);
            TRACE.with(|trace| {
                let trace = trace.borrow();
                assert!(!trace.text.iter().any(|text|
                    matches!(text.as_str(), "Actions" | "MENU ACTIONS") || text.contains("L+R3  Actions")
                ), "unexpected action menu on page {page}");
                let frame = trace.finished.iter().find(|r| r.name == "##saved_options").unwrap();
                assert!(frame.y <= frame.height + 1., "page {page}: {} / {}", frame.y, frame.height);
                for label in &snapshot.commands {
                    assert!(trace.layout_text.iter().any(|(name, text, y, h)|
                        name == "##saved_options" && text.as_bytes() == label.as_bytes() && *y >= 0. && y + h <= frame.height + 1.),
                        "page {page} at {w}, hidden {label:?} of {:?}", snapshot.commands);
                }
            });
        }
    }
}

#[test]
fn narrow_reports_show_controls_only_on_the_connections_page() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.appearance.width = 240;
    menu.appearance.text_size = 24;
    for page in [MenuSelection::TELEMETRY_CATEGORY, MenuSelection::DIAGNOSTICS_CATEGORY] {
        menu.set_training_category(page);
        let lines = draw(&view::build(p, &menu, false, 0).unwrap(), false);
        assert!(lines.iter().any(|s| s.contains("L+Up/Down Scroll")));
        assert!(!lines.iter().any(|s| s.contains("L+Left/Right Report")));
        if menu.diagnostics_page() {
            assert!(!lines.iter().any(|s| s.contains("L+R3")));
            continue;
        }
        menu.menu_action_cursor = Some(0);
        let lines = draw(&view::build(p, &menu, false, 0).unwrap(), false);
        assert!(lines.iter().any(|s| s == "L+Down Back"));
        assert!(lines.iter().any(|s| s == "L+Left/Right Select"));
        assert!(!lines.iter().any(|s| s.contains("L+Up/Down Scroll") || s.contains("L+L3")));
    }
}

#[test]
fn global_controls_are_visible_above_the_workspace() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.assistance_off = true;
    for (page, text) in [(2, "L+L3 Assists OFF"), (3, "L+L3 Assists OFF"),
        (4, "L+L3 Save"), (5, "L+L3 Assists OFF")] {
        menu.set_training_category(page);
        let snapshot = view::build(profile, &menu, false, 0).unwrap();
        let lines = draw(&snapshot, false);
        assert!(lines.iter().any(|line| line == text));
        assert!(lines.iter().any(|line| line.contains("ZL/ZR")));
        assert_eq!(lines.iter().any(|line| line == "L+L3 Save"), page == 4);
        assert_eq!(snapshot.commands.iter().any(|label| label.as_bytes() == b"Save settings"), page == 4);
    }
}

#[test]
fn ledge_and_button_pages_fit_their_rows_without_a_large_empty_tail() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    for page in [0, 1] {
        menu.set_training_category(page);
        let snapshot = view::build(profile, &menu, false, 0).unwrap();
        draw(&snapshot, false);
        TRACE.with(|trace| {
            let trace = trace.borrow();
            assert!(trace.window_size[1] < menu.appearance.panel_size(1280., 720.)[1]);
        });
    }
}

#[test]
fn browser_shows_only_current_breadcrumb_and_page_content() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    assert!(!snapshot.commands.iter().any(|command| command.as_bytes() == b"Pages"));
    for (width, height) in [(640., 360.), (1280., 720.)] {
        render_default(&snapshot, width, height);
        TRACE.with(|trace| {
            let trace = trace.borrow();
            assert!(trace.text.iter().any(|text| text.ends_with(" / Ledge")));
            assert!(!trace.text.iter().any(|text| matches!(text.as_str(), "Buttons" | "Assists" | "Style" | "TCP" | "Diagnostics")));
            assert!(!trace.text.iter().any(|text| text == "Actions"));
            assert!(trace.finished.iter().any(|region| region.name == "##page_content" && region.height > 0.));
        });
    }
}

#[test]
fn assistance_keeps_content_visible_without_a_tab_bar() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    for (width, height) in [(1280., 720.), (1920., 1080.)] {
        render_default(&snapshot, width, height);
        TRACE.with(|trace| {
            let t = trace.borrow();
            let region = t.finished.iter().find(|r| r.name == "##menu_values").unwrap();
            let visible = t.layout_text.iter().filter(|(name, _, y, h)| {
                name == "##menu_values" && *y >= region.scroll && y + h <= region.scroll + region.height
            }).count();
            assert!(visible >= 4);
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps, t.tables), (0, 0, 0, 0, 0));
        });
    }
}

#[test]
fn telemetry_renders_in_the_menu_workspace_without_a_separate_window() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.set_training_category(MenuSelection::TELEMETRY_CATEGORY);
    menu.menu_hidden = false;
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|trace| {
        let trace = trace.borrow();
        assert_eq!(trace.begins, 1);
        assert_eq!(trace.begins, trace.ends);
        assert!(trace.text.iter().any(|text| text.ends_with(" / Connections")));
        assert!(trace.text.iter().any(|text| text == "TCP 42420 / Off"));
        for label in ["Assist sampling", "On", "L+L3 Assists ON", "Live Editor 42421", "Read failures", "Queued / dropped"] {
            assert!(trace.text.iter().any(|text| text == label), "{label}");
        }
        assert_eq!(
            (trace.colors, trace.vars, trace.fonts, trace.wraps),
            (0, 0, 0, 0)
        );
    });
}

#[test]
fn assistance_status_and_conflicts_share_one_read_only_page() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.set_training_category(MenuSelection::DIAGNOSTICS_CATEGORY);
    menu.menu_hidden = false;
    assert!(menu.command_labels().is_empty());
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    for (w, h) in [(1280., 720.), (1920., 1080.)] {
        render_default(&snapshot, w, h);
        TRACE.with(|trace| {
            let t = trace.borrow();
            for s in ["Assistance status", "Active assist", "Last conflict", "Last skip", "Stale",
                      "Skipped polls", "Mapper avg / max", "450 / 800 us"] {
                assert!(t.text.iter().any(|v| v == s), "{s}");
            }
            assert_eq!(t.begins, t.ends);
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
        });
    }
}


#[test]
fn each_page_renders_in_one_compact_pane_without_mutating_menu_state() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for page in MenuSelection::PAGE_ORDER {
        menu.set_training_category(page);
        assert!(!menu.command_labels().iter().any(|label| matches!(label.as_str(), "Category" | "Layout")));
        let before = (menu.choices, menu.revision, menu.row);
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        render_default(&snapshot, 1280.0, 720.0);
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.window_size[0] <= 1280.0 * 0.85);
            assert!(t.window_size[1] <= 720.0 * 0.85);
            let maximum = menu.appearance.panel_size(1280.0, 720.0);
            assert_eq!(t.window_size[0], maximum[0]);
            assert!(t.window_size[1] > 0. && t.window_size[1] <= maximum[1]);

            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
            assert!(t.smallest_font >= 15.0);
            assert!(!t.finished.iter().any(|r| r.name == "##page_details"));
            assert!(!t
                .text
                .iter()
                .any(|text| text == "Categories" || text == "Pages"));
        });
        assert_eq!(before, (menu.choices, menu.revision, menu.row));
    }
}

#[test]
fn menu_spacing_tracks_text_and_center_workspace_has_no_background() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    for ui_scale in [50, 100, 200] {
        menu.appearance.scale = ui_scale;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        render_default(&snapshot, 1280.0, 720.0);
        TRACE.with(|t| {
            let t = t.borrow();
            let (_, padding) = t
                .style_vectors
                .iter()
                .rev()
                .find(|(slot, _)| *slot == bindings::ImGuiStyleVar_FramePadding)
                .unwrap();
            assert!(padding[0] <= 4.0 * menu.appearance.ui_scale(720.0) && padding[1] <= 2.0 * menu.appearance.ui_scale(720.0));
            let (_, margin) = t
                .style_vectors
                .iter()
                .find(|(slot, _)| *slot == bindings::ImGuiStyleVar_WindowPadding)
                .unwrap();
            assert!(margin[0] <= 6.0 * menu.appearance.ui_scale(720.0) + 0.001 && margin[1] <= 5.0 * menu.appearance.ui_scale(720.0) + 0.001);
            let (_, flags) = t
                .child_flags
                .iter()
                .find(|(name, _)| name == "##workspace")
                .unwrap();
            assert_ne!(flags & bindings::ImGuiWindowFlags_NoBackground, 0);
            let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
            assert!(workspace.height > t.window_size[1] * 0.4, "scale {ui_scale}: workspace {} / {}", workspace.height, t.window_size[1]);
        });
    }
}

#[test]
fn explicit_same_line_columns_keep_separate_text_and_shared_vertical_position() {
    TRACE.with(|t| {
        *t.borrow_mut() = Trace {
            regions: vec![Region {
                width: 400.0,
                height: 200.0,
                ..Region::default()
            }],
            ..Trace::default()
        }
    });
    unsafe {
        bindings::igTextUnformatted(c"Binding".as_ptr(), std::ptr::null());
        bindings::igSameLine(200.0, 0.0);
        bindings::igTextUnformatted(c"Recipe".as_ptr(), std::ptr::null());
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.text, ["Binding", "Recipe"]);
        assert_eq!(t.layout_text[0].2, t.layout_text[1].2);
    });
}

#[test]
fn menu_font_scale_does_not_override_saved_dimensions() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    for category in [0, 3] {
        let mut menu = MenuSelection::new(&p.menu_options);
        menu.menu_hidden = false;
        menu.set_training_category(category);
        let mut measured = Vec::new();
        for scale in [50, 100] {
            menu.appearance.scale = scale;
            menu.appearance.text_size = 24;
            let snapshot = view::build(p, &menu, false, 0).unwrap();
            render_default(&snapshot, 1280.0, 720.0);
            measured.push(TRACE.with(|t| {
                let t = t.borrow();
                assert!((t.smallest_font - menu.appearance.font_size(720.0)).abs() < 0.001);
                (t.window_size, t.smallest_font)
            }));
        }
        assert!(measured[1].1 >= measured[0].1);
        assert!(measured[1].1 <= 24.0);
        assert!(measured[1].0[0] > measured[0].0[0]);
        assert_eq!(measured[1].1, measured[0].1);
        let maximum = menu.appearance.panel_size(1280.0, 720.0)[1];
        assert!(measured
            .iter()
            .all(|(size, _)| size[1] > 0.0 && size[1] <= maximum));
    }
}

#[test]
fn compact_controls_keep_labels_and_values_without_stretched_sliders() {
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        style::toggle(c"Enable assistance", true, 300.);
        style::choice(c"Text size", c"16 px", None, false, false, 1.0, style::palette::value());
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.item_widths.is_empty());
        assert!(t.text.iter().any(|s| s == "Enable assistance"));
        assert!(t.text.iter().any(|s| s == "16 px"));
        assert!(t.text.iter().any(|s| s == "ON"));
        assert!(!t.widgets.contains(&"checkbox") && !t.widgets.contains(&"slider"));
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn page_bar_selects_destinations_without_entering_recipe_editor() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    for category in [1, 2, 3, 4, 5, 6, 0] {
        input(&mut menu, p, MAPPER_L, true);
        input(&mut menu, p, MAPPER_L | MAPPER_ZR, true);
        input(&mut menu, p, MAPPER_L, true);
        assert_eq!(menu.training_category, category);
        assert!(menu.dropdown_title().is_none() && !menu.recipe_editing);
    }
    assert_eq!(menu.training_category, 0);
}

#[test]
fn shoulder_opens_buttons_directly() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, true);
    menu.menu_hidden = false;
    menu.training_categories_active = false;
    direct_command(&mut menu, p, "Button bindings", true);
    input(&mut menu, p, MAPPER_L, true);
    assert!(menu.button_menu);
}

#[test]
fn categories_fit_content_and_highlighting_settings_does_not_expand_panel() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, true);
    let mut sizes = Vec::new();
    for category in [0, MenuSelection::APPEARANCE_CATEGORY] {
        menu.set_training_category(category);
        menu.menu_action_cursor = None;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        render_default(&snapshot, 1280.0, 720.0);
        TRACE.with(|t| {
            let t = t.borrow();
            sizes.push(t.window_size);
            let maximum = menu.appearance.panel_size(1280.0, 720.0);
            assert_eq!(t.window_size[0], maximum[0]);
            assert!(t.window_size[1] > 0. && t.window_size[1] <= maximum[1]);
            let label = MenuSelection::TRAINING_CATEGORIES[category as usize];
            assert!(t.text.iter().any(|text| text.contains(label)));
            assert!(!t
                .finished
                .iter()
                .any(|region| region.name == "##categories"));
            assert!(!t.text.iter().any(|text| text == "TCP" || text == "Diagnostics"));
        });
    }
    assert_eq!(sizes[0][0], sizes[1][0]);
    menu.menu_action_cursor = None;
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.window_size[0] <= 1280.0 * 0.90);
        assert!(t.window_size[1] <= 720.0 * 0.85);
        assert!(t.smallest_font >= 15.0);
    });
}

#[test]
fn category_picker_fits_rows_at_handheld_and_docked_sizes_without_shrinking_text() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, true);
    menu.set_training_category(0);
    menu.menu_action_cursor = None;
    for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        for text_size in [15, 24] {
            menu.appearance.text_size = text_size;
            let snapshot = view::build(p, &menu, false, 0).unwrap();
            render_default(&snapshot, width, height);
            TRACE.with(|t| {
                let t = t.borrow();
                assert!(!t.finished.iter().any(|r| r.name == "##categories"));
                let font = menu.appearance.font_size(height);
                let maximum = menu.appearance.panel_size(width, height);
                assert_eq!(t.window_size[0], maximum[0]);
                assert!(t.window_size[1] <= maximum[1]);
                assert!((t.smallest_font - font).abs() < 0.001);
                assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
            });
        }
    }
}

#[test]
fn directions_adjust_appearance_settings_without_leaving_pages() {
    use kirby_assist_core::manual_controls::{DPAD_LEFT, DPAD_RIGHT, DPAD_UP};
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    input(&mut menu, p, 0, true);
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() as u8 {
        menu.set_training_category(category);
        for pad in [DPAD_LEFT, DPAD_RIGHT, DPAD_UP] {
            input(&mut menu, p, MAPPER_L, true);
            input(&mut menu, p, MAPPER_L | pad, true);
            assert_eq!(menu.training_category, category);
            assert!(menu.dropdown_title().is_none());
        }
    }
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.appearance_row = 1;
    let scale = menu.appearance.scale;
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | DPAD_RIGHT, true);
    assert_ne!(menu.appearance.scale, scale);
    menu.appearance_row = 12;
    input(&mut menu, p, MAPPER_L, true);
    direct_command(&mut menu, p, "Restore appearance defaults", true);
    assert_eq!(
        menu.appearance,
        kirby_assist_core::settings_menu::Appearance::default()
    );
    menu.appearance_row = 0;
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | DPAD_UP, true);
    assert_eq!(menu.appearance_row, MenuSelection::APPEARANCE_ROWS - 1);
    assert!(menu.dropdown_title().is_none());
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | MAPPER_B, true);
    assert!(
        menu.dropdown_title().is_none(),
        "face buttons do not reopen a retired category picker"
    );
}

#[test]
fn refreshed_action_cards_keep_labels_and_one_context_hint() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, true);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    menu.appearance_row = 13;
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.text.iter().any(|text| text == "Undo appearance"));
        assert!(t.text.iter().any(|text| text == "Restore defaults"));
        assert!(!t
            .text
            .iter()
            .any(|text| text.contains("[L + R3] Save") || text.contains("[L + R3] Restore")));
        assert!(
            t.rectangles > snapshot.body.len() * 2,
            "icons were not drawn"
        );
        assert_eq!(
            t.text
                .iter()
                .filter(|text| text.starts_with("Hold L:") || text.starts_with("Hold L |"))
                .count(),
            0
        );
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn short_toggle_page_does_not_reserve_an_eight_line_workspace() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.set_training_category(2);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot
        .values
        .retain(|value| value.row == MenuRow::AutoTech);
    snapshot.row = MenuRow::AutoTech;
    snapshot.body.clear();
    snapshot.body_widgets.clear();
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        let maximum = menu.appearance.panel_size(1280.0, 720.0);
        assert_eq!(t.window_size[0], maximum[0]);
        assert!(t.window_size[1] > 0. && t.window_size[1] < maximum[1]);
        assert!(t
            .text
            .iter()
            .any(|text| text == "Auto tech" || text.contains("tech")));
        assert!(t.smallest_font >= 15.0);
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn short_sequence_choice_list_does_not_reserve_a_third_of_the_workspace() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, true);
    menu.set_training_category(0);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.values.retain(|value| value.row == snapshot.row);
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(!t.finished.iter().any(|r| r.name == "##preview_choices"));
        let maximum = menu.appearance.panel_size(1280., 720.);
        assert!(t.window_size[1] < maximum[1]);
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn stick_click_and_l_alone_leave_page_controls_unfocused() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.menu_action_cursor = None;
    input(&mut menu, p, 0, true);
    input(&mut menu, p, MENU_STICK_CLICK, true);
    assert!(menu.menu_action_cursor.is_none());
    input(&mut menu, p, 0, true);
    menu.set_training_category(menu.training_category);
    input(&mut menu, p, MAPPER_L, true);
    assert!(menu.dropdown_title().is_none() && !menu.recipe_editing);
    assert!(menu.menu_action_cursor.is_none());
}

#[test]
fn editor_tools_and_list_management_remain_available_with_direct_controls() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    direct_command(&mut menu, p, "Edit sequence", true);
    assert!(menu.recipe_editing);
    let initial = view::build(p, &menu, false, 0).unwrap();
    assert!(initial.editor_workspace);
    let original = initial.timing.len();
    draw(&initial, false);
    for label in ["Save sequence", "Navigate", "Clipboard", "Back"] {
        assert!(initial.commands.iter().any(|text| text.to_str().unwrap() == label), "{label}");
    }
    assert!(!initial.commands.iter().any(|label| label.to_bytes() == b"Duplicate step"));
    direct_command(&mut menu, p, "Next step", true);
    direct_command(&mut menu, p, "Duplicate step", true);
    let edited = view::build(p, &menu, false, 0).unwrap();
    assert_eq!(edited.timing.len(), original + 1);
    direct_command(&mut menu, p, "Undo last edit", true);
    assert_eq!(view::build(p, &menu, false, 0).unwrap().timing.len(), original);
    direct_command(&mut menu, p, "Rename sequence", true);
    let rename = view::build(p, &menu, false, 0).unwrap();
    assert!(menu.managing() && !rename.draft.is_empty());
    assert!(!draw(&rename, false).iter().any(|line| line == "Current sequence"));
    direct_command(&mut menu, p, "Back", true);
    assert!(menu.recipe_editing && !menu.managing());
    direct_command(&mut menu, p, "Back", true);
    assert!(!menu.recipe_editing);

}

#[test]
fn direct_controls_restore_and_undo_appearance() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    input(&mut menu, p, 0, true);
    input(
        &mut menu,
        p,
        MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT,
        true,
    );
    assert_eq!(menu.appearance.theme, 1);
    direct_command(&mut menu, p, "Restore appearance defaults", true);
    assert_eq!(menu.appearance.theme, 0);
    assert!(menu
        .appearance_status
        .as_ref()
        .unwrap()
        .contains("Defaults restored"));
    menu.appearance_row = 13;
    input(&mut menu, p, 0, true);
    direct_command(&mut menu, p, "Undo appearance", true);
    assert_eq!(menu.appearance.theme, 1);
    let mask = menu.input_with_editing(MAPPER_L, &p.menu_options, true);
    assert_eq!(mask & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y), 0);
    assert!(!menu.save_requested && menu.preview_slot.is_none());
}

#[test]
fn sequence_browsing_hides_steps_until_editing() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.row = MenuRow::Neutral;
    let before = (menu.choices, menu.revision, menu.recipe_editing);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert!(snapshot.body.is_empty() && snapshot.timing.is_empty());
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(!t.text.iter().any(|s| s.starts_with("SEQUENCE PREVIEW")));
        assert!(!t.finished.iter().any(|r| r.name == "##recipe_actions"));
    });
    assert_eq!(before, (menu.choices, menu.revision, menu.recipe_editing));
}

#[test]
fn cached_punctuation_has_font_safe_fallback_without_losing_user_text() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert!(snapshot
        .navigation
        .as_ref()
        .unwrap()
        .to_str()
        .unwrap()
        .contains("Menu settings -"));
    assert!(!snapshot
        .body
        .iter()
        .any(|line| line.to_string_lossy().contains('·')));
}

#[test]
fn full_renderer_preserves_category_content_and_balances_all_clipping_paths() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        for tab_focus in [false, true] {
            menu.menu_action_cursor = tab_focus.then_some(0);
            let snapshot = view::build(p, &menu, false, 0).unwrap();
            for (collapse, clip_children, clip_tables) in [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (false, false, true),
            ] {
                TRACE.with(|t| {
                    *t.borrow_mut() = Trace {
                        collapse,
                        clip_children,
                        clip_tables,
                        ..Default::default()
                    }
                });
                unsafe {
                    full::render(&snapshot, 1280.0, 720.0);
                }
                TRACE.with(|t| {
                    let t = t.borrow();
                    assert_eq!(
                        (t.colors, t.vars, t.fonts, t.wraps, t.ids, t.children, t.tables),
                        (0, 0, 0, 0, 0, 0, 0)
                    );
                    assert_eq!(t.begins, t.ends);
                    assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
                    if !collapse && !clip_children && !clip_tables {
                        assert!(t.rectangles > 0);
                        assert!(t
                            .text
                            .iter()
                            .any(|s| s.contains(MenuSelection::TRAINING_CATEGORIES[category])));
                        {
                            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
                            if tab_focus || snapshot.focus.is_none() && !snapshot.values.is_empty()
                            {
                                return;
                            }
                            for (i, details) in snapshot.body_details.iter().enumerate() {
                                if matches!(
                                    snapshot.body_widgets.get(i),
                                    Some(view::PanelWidget::Text)
                                ) {
                                    for detail in details {
                                        assert!(t
                                            .text
                                            .iter()
                                            .any(|s| s == detail.value.to_str().unwrap()));
                                    }
                                }
                            }
                        }
                    }
                });
            }
        }
    }
}

#[test]
fn recipe_views_keep_focused_actions_and_save_status_visible_to_renderer() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    for mode in [1, 2, 3] {
        let mut snapshot = view::build(p, &menu, false, 0).unwrap();
        snapshot.mode = mode;
        snapshot.header = vec![std::ffi::CString::new("Recipe details").unwrap()];
        snapshot.body = vec![
            std::ffi::CString::new("01 First action").unwrap(),
            std::ffi::CString::new(
                "02 Selected action with a long description that wraps within the editor",
            )
            .unwrap(),
        ];
        snapshot.body_widgets = vec![view::PanelWidget::Text, view::PanelWidget::Text];
        snapshot.focus = Some(1);
        snapshot.status = Some(std::ffi::CString::new("Unsaved changes").unwrap());
        snapshot.status = Some(std::ffi::CString::new("Unsaved changes").unwrap());
        snapshot.details = vec![view::Detail {
            label: None,
            value: std::ffi::CString::new("Unsaved changes").unwrap(),
            control: false,
        }];
        snapshot.body_details.clear();
        render_default(&snapshot, 1280.0, 720.0);
        TRACE.with(|t| {
            let t = t.borrow();
            for line in snapshot.body.iter() {
                assert!(t.text.iter().any(|text| text == line.to_str().unwrap()));
            }
            assert_eq!(
                (t.colors, t.vars, t.fonts, t.wraps, t.ids, t.children, t.tables),
                (0, 0, 0, 0, 0, 0, 0)
            );
        });
    }
}

#[test]
fn toast_balances_styles_and_appearance_changes_invalidate_compact_cache() {
    for enabled in [false, true] {
        for collapse in [false, true] {
            TRACE.with(|t| {
                *t.borrow_mut() = Trace {
                    collapse,
                    ..Default::default()
                }
            });
            unsafe {
                full::toast(enabled);
            }
            TRACE.with(|t| {
                let t = t.borrow();
                assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
                assert_eq!(t.begins, t.ends);
                if !collapse {
                    let label = if enabled {
                        "Kirby Assist ON"
                    } else {
                        "Kirby Assist OFF"
                    };
                    assert!(t.text.iter().any(|line| line == label));
                    assert!(!t.widgets.contains(&"checkbox"));
                }
            });
        }
    }
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, false);
    let mut cached = view::build(p, &menu, false, 0).unwrap();
    menu.appearance.theme = 2;
    assert!(!cached.refresh_cursor(p, &menu, false, 0));
    let rebuilt = view::build(p, &menu, false, 0).unwrap();
    draw(&rebuilt, false);
    let (r, g, b) = menu.appearance.surface();
    TRACE.with(|t| {
        assert!(t
            .borrow()
            .surfaces
            .contains(&[r, g, b, menu.appearance.opacity as f32 / 100.0]))
    });
}

#[test]
fn both_renderers_apply_saved_theme_and_full_panel_stays_on_screen() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, false);
    for theme in 0..5 {
        menu.appearance.theme = theme;
        menu.appearance.opacity = 75;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        draw(&snapshot, false);
        let (r, g, b) = menu.appearance.surface();
        TRACE.with(|t| {
            let trace = t.borrow();
            assert!(trace.surfaces.contains(&[r, g, b, 0.75]));
            let (r, g, b) = menu.appearance.accent();
            assert!(trace.surfaces.contains(&[r, g, b, 0.06]),
                "table stripes must use the selected theme, not a gray overlay");
        });
        for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0), (640.0, 360.0)] {
            for scale in [50, 100, 200] {
                let mut snapshot = view::build(p, &menu, false, 0).unwrap();
                snapshot.appearance.scale = scale;
                snapshot.appearance.text_size = 24;
                render_default(&snapshot, width, height);
                TRACE.with(|t| {
                    let t = t.borrow();
                    assert!(t.window_size[0] <= width && t.window_size[1] <= height);
                    assert!(t.position[0] >= 0.0 && t.position[0] + t.window_size[0] <= width);
                    assert!(t.position[1] >= 0.0 && t.position[1] + t.window_size[1] <= height);
                    assert!(t.surfaces.contains(&[r, g, b, 0.75]));
                    assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
                });
            }
        }
    }
}


#[test]
fn page_strip_tracks_every_page_and_commands_keep_the_page_visible() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    for (index, label) in MenuSelection::TRAINING_CATEGORIES.iter().enumerate() {
        menu.set_training_category(index as u8);
        menu.appearance.width = 900;
        let view = view::build(profile, &menu, false, 0).unwrap();
        let lines = draw(&view, false);
        assert!(lines.iter().any(|s| s.contains(label)));
        assert!(!lines.iter().any(|s| s == "Go to Buttons"));
        menu.appearance.width = 240;
        let small = view::build(profile, &menu, false, 0).unwrap();
        let lines = draw(&small, false);
        assert!(lines.iter().any(|s| s.contains(label)));
        assert_eq!(lines.iter().filter(|s| s.starts_with("Hold L")).count(), 0);
    }
    input(&mut menu, profile, 0, true);
    menu.set_training_category(0);
    menu.menu_action_cursor = Some(0);
    menu.appearance.width = 680;
    let actions = view::build(profile, &menu, false, 0).unwrap();
    let lines = draw(&actions, false);
    assert!(lines.iter().any(|s| s.starts_with("L+R3 Confirm   1 /")));
    assert!(lines.iter().any(|s| s == "Edit sequence"));
    assert!(!lines.iter().any(|s| s == "SEQUENCE PREVIEW"));
    assert!(!lines.iter().any(|s| s.starts_with("Hold L")));
}

#[test]
fn rule_list_is_interactive_content_even_with_help_hidden() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    direct_command(&mut menu, p, "Open rule list", true);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert!(menu.assist_rule_page());
    assert!(snapshot.focus.is_some_and(|i| i < snapshot.body.len()));
    assert_eq!(snapshot.body.len(), snapshot.body_widgets.len());
}

#[test]
fn moving_command_focus_keeps_the_same_workspace_on_all_pages() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    input(&mut menu, p, 0, true);
    for page in MenuSelection::PAGE_ORDER {
        menu.set_training_category(page);
        input(&mut menu, p, MAPPER_L, true);
        if page == 3 {
            input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
            input(&mut menu, p, MAPPER_L, true);
            let field = menu.tuning_rows().find(|&row| row < kirby_assist_core::fighters::fighter_tuning::COUNT).unwrap();
            menu.tuning_row = field;
        }
        let before = view::build(p, &menu, false, 0).unwrap();
        input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
        input(&mut menu, p, MAPPER_L, true);
        let focused = view::build(p, &menu, false, 0).unwrap();
        if menu.diagnostics_page() {
            assert!(focused.command_cursor.is_none() && focused.commands.is_empty());
            continue;
        }
        if before.commands.len() == 1 {
            assert!(focused.command_cursor.is_none());
            assert!(menu.assist_rule_page() || menu.save_settings_requested);
            continue;
        }
        assert_eq!(focused.command_cursor, Some(0));
        assert!(focused.command_heading.as_ref().unwrap().to_bytes().starts_with(b"L+R3 Confirm"));
        assert_eq!(focused.body, before.body);
        assert_eq!(focused.row, before.row);
        assert_eq!(focused.location, before.location);
        assert_eq!(focused.commands, before.commands);
        assert_eq!(focused.commands.iter().filter(|s| s.as_bytes() == b"Pages").count(), 0);
        assert!(!focused.commands.iter().any(|s| s.as_bytes() == b"Back"));
        for (width, height) in [(640., 360.), (1280., 720.), (1920., 1080.)] {
            render_default(&focused, width, height);
            TRACE.with(|t| {
                let t = t.borrow();
                assert!(t.finished.iter().any(|r| r.name == "##workspace" && r.height > 0. && r.width > 0.));
                assert_eq!((t.children, t.vars, t.colors, t.fonts), (0, 0, 0, 0));
            });
        }
        input(&mut menu, p, MAPPER_L, true);
        input(&mut menu, p, MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN, true);
        input(&mut menu, p, MAPPER_L, true);
        assert!(menu.menu_action_cursor.is_none());
    }
}

#[test]
fn editor_grows_at_its_saved_anchor_and_keeps_draft_visible_when_choosing_actions() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.appearance.width = 240;
    menu.appearance.height = 360;
    let saved = menu.appearance;
    direct_command(&mut menu, p, "Edit sequence", true);
    let editor = view::build(p, &menu, false, 0).unwrap();
    assert!(editor.editor_workspace);
    assert!(!editor.draft.is_empty());
    assert!(!menu.menu_actions().iter().any(|a| matches!(*a, "Step tools" | "Manage recipe")));
    input(&mut menu, p, MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN, true);
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    input(&mut menu, p, MAPPER_L, true);
    let focused_controls = view::build(p, &menu, false, 0).unwrap();
    assert_eq!(focused_controls.draft_focus, Some(0));
    assert_eq!(focused_controls.draft, editor.draft);
    input(&mut menu, p, MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN, true);
    input(&mut menu, p, MAPPER_L, true);
    direct_command(&mut menu, p, "Confirm focused item", true);
    let picker = view::build(p, &menu, false, 0).unwrap();
    assert!(!picker.draft.is_empty());
    assert!(picker.directions.contains(&c"L+Left/Right Group"));
    assert_eq!(editor.timing, picker.timing);
    for (width, height) in [(640., 360.), (1280., 720.), (1920., 1080.)] {
        for view in [&editor, &focused_controls, &picker] {
            render_default(view, width, height);
            TRACE.with(|t| {
                let t = t.borrow();
                let base = view.appearance.workspace_size(width, height, true);
                assert!(t.window_size[0] >= base[0] && t.window_size[0] <= width);
                assert!(t.window_size[1] >= base[1] && t.window_size[1] <= height);
                assert_eq!(t.position, saved.placement(width, height).0);
                let ordinary = saved.panel_size(width, height);
                assert!(t.window_size[0] > ordinary[0] && t.window_size[1] > ordinary[1]);
                for id in ["##workspace", "##saved_options"] {
                    let region = t.finished.iter().find(|r| r.name == id).unwrap();
                    assert!(region.y <= region.height + 4., "{id} overflow at {width}");
                }
                assert!(t.finished.iter().any(|r| r.name == "##page_content"));
                assert!(!t.finished.iter().any(|r| r.name == "##commands"));

            });
        }
    }
    direct_command(&mut menu, p, "Back", true);
    assert_eq!(menu.appearance, saved);
    assert!(menu.recipe_editing);
}

#[test]
fn new_sequence_opens_on_first_step_and_held_picker_shortcut_cannot_edit_it() {
    use kirby_assist_core::manual_controls::DPAD_RIGHT;
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    direct_command(&mut menu, profile, "New sequence", true);
    let initial = view::build(profile, &menu, false, 0).unwrap();
    assert_eq!(initial.draft_focus, Some(0));
    let revision = menu.recipe_revision;
    for _ in 0..60 {
        input(&mut menu, profile, MAPPER_L | DPAD_RIGHT, true);
    }
    assert_eq!(menu.editor_tool_title(), Some("Attacks"));
    assert_eq!(menu.recipe_revision, revision);
    direct_command(&mut menu, profile, "Confirm focused item", true);
    direct_command(&mut menu, profile, "Add step", true);
    assert_eq!(menu.editor_tool_title(), Some("Recent actions"));
    let picker = view::build(profile, &menu, false, 0).unwrap();
    assert_eq!(picker.draft_focus, Some(1));
    assert!(picker.location.to_str().unwrap().contains("Step 2"));
    direct_command(&mut menu, profile, "Confirm focused item", true);
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    assert_eq!(snapshot.draft_focus, Some(1));
    assert!(snapshot.timing_label.unwrap().to_str().unwrap().contains("2 / 32 inputs"));
    assert!(!menu.save_requested && menu.preview_slot.is_none());
}

#[test]
fn controller_only_editor_routes_return_to_the_selected_sequence() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    input(&mut m, p, MAPPER_MINUS, true);
    let command = |menu: &mut MenuSelection, label| direct_command(menu, p, label, true);
    let down = |menu: &mut MenuSelection| {
        input(menu, p, MAPPER_L, true);
        input(menu, p, MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN, true);
        input(menu, p, MAPPER_L, true);
    };
    let row = m.row;
    command(&mut m, "Edit sequence");
    down(&mut m);
    command(&mut m, "Confirm focused item");
    assert!(m.editor_tool_title().is_some());
    command(&mut m, "Back");
    assert!(m.editor_tool_title().is_none());
    command(&mut m, "Steps");
    assert!(m.workspace_commands().contains(&"Edit steps"));
    command(&mut m, "Steps");
    command(&mut m, "Duplicate step");
    command(&mut m, "Delete step");
    assert_eq!(m.editor_tool_title(), Some("Delete step?"));
    command(&mut m, "Back");
    command(&mut m, "Undo last edit");
    command(&mut m, "Use sequence or template");
    assert!(m.editor_tool_title().is_some());
    command(&mut m, "Back");
    command(&mut m, "Rename sequence");
    command(&mut m, "Alphabet / term picker");
    assert_ne!(m.rename_presentation().unwrap().2, "Alphabet");
    command(&mut m, "Alphabet / term picker");
    command(&mut m, "Insert character");
    command(&mut m, "Confirm selected item / erase character");
    down(&mut m);
    command(&mut m, "Save name");
    assert!(!m.managing() && !m.save_requested);
    command(&mut m, "Save sequence");
    assert!(m.save_requested && !m.default_requested);
    command(&mut m, "Set as default");
    assert!(m.default_requested && m.save_requested);
    command(&mut m, "Delete sequence");
    command(&mut m, "Back");
    assert!(!m.managing() && !m.delete_requested);
    command(&mut m, "Back");
    assert_eq!(m.row, row);
    assert!(!m.recipe_editing);
}

#[test]
fn controller_only_appearance_and_assist_save() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    input(&mut m, p, MAPPER_MINUS, true);
    let press = |m: &mut MenuSelection, button| {
        input(m, p, MAPPER_L, true);
        input(m, p, MAPPER_L | button, true);
        input(m, p, MAPPER_L, true);
    };
    let down = kirby_assist_core::assistance::ledge_trap::DPAD_DOWN;
    let right = kirby_assist_core::manual_controls::DPAD_RIGHT;
    direct_command(&mut m, p, "Assist settings", true);
    for _ in 0..MenuSelection::ASSIST_ROWS.len() {
        if m.row == MenuRow::AutoDi { break; }
        press(&mut m, down);
    }
    assert_eq!(m.row, MenuRow::AutoDi);
    let before = m.damage_sticks();
    press(&mut m, right);
    assert_ne!(before, m.damage_sticks());
    direct_command(&mut m, p, "Save fighter settings", true);
    assert!(m.tuning_save_requested);
    press(&mut m, MAPPER_ZR);
    press(&mut m, MAPPER_ZR);
    assert!(m.appearance_page());
    assert_eq!(m.appearance_panel().body.len(), MenuSelection::APPEARANCE_ROWS);
    for row in 0..MenuSelection::APPEARANCE_ROWS {
        assert_eq!(m.appearance_row, row);
        press(&mut m, right);
        assert!(!m.telemetry_toggle_requested);
        if row >= 12 {
            press(&mut m, MENU_STICK_CLICK);
            if row == 12 {
                assert_eq!(m.dropdown_title(), Some("Confirm reset"));
                press(&mut m, right);
                press(&mut m, MENU_STICK_CLICK);
            }
            assert_eq!(m.appearance == Default::default(), row == 12);
        }
        press(&mut m, down);
    }
    assert_eq!(m.appearance_panel().body.len(), MenuSelection::APPEARANCE_ROWS);
}

#[test]
fn page_controls_preserve_full_width_content_and_stay_inside_display() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    for (width, height) in [(640.0, 360.0), (1280.0, 720.0), (1920.0, 1080.0)] {
        for text_size in [12, 24] {
            menu.appearance.width = 240;
            menu.appearance.text_size = text_size;
            menu.menu_action_cursor = None;
            let closed = view::build(profile, &menu, false, 0).unwrap();
            render_default(&closed, width, height);
            let content_width = TRACE.with(|trace| {
                let trace = trace.borrow();
                assert!(!trace.finished.iter().any(|region| region.name == "##commands"));
                assert!(trace.text.iter().any(|text| text == "L+R3  Select"));
                trace.finished.iter().find(|region| region.name == "##page_content").unwrap().width
            });
            menu.menu_action_cursor = Some(0);
            let opened = view::build(profile, &menu, false, 0).unwrap();
            render_default(&opened, width, height);
            TRACE.with(|trace| {
                let trace = trace.borrow();
                let content = trace.finished.iter().find(|region| region.name == "##page_content").unwrap();
                assert_eq!(content.width, content_width);
                assert!(!trace.finished.iter().any(|region| matches!(region.name.as_str(), "##actions_dropdown" | "##commands")));
                assert!(trace.text.iter().any(|text| text == opened.commands[0].to_str().unwrap()));
                assert!(trace.window_bounds.iter().all(|(size, position)| {
                    position[0] >= 0.0 && position[1] >= 0.0
                        && position[0] + size[0] <= width && position[1] + size[1] <= height
                }));
                assert_ne!(trace.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
                assert_eq!((trace.colors, trace.vars, trace.fonts, trace.children, trace.tables), (0, 0, 0, 0, 0));
            });
        }
    }
}

#[test]
fn full_theme_palette_is_scoped_to_menu_and_restored_for_badge_and_toast() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let default = style::palette::text();
    for theme in 0..5 {
        menu.appearance.theme = theme;
        menu.appearance_row = 3;
        menu.appearance_status = Some("Save failed: unavailable".into());
        let scheme = menu.appearance.scheme();
        let snapshot = view::build(profile, &menu, false, 0).unwrap();
        draw(&snapshot, false);
        TRACE.with(|trace| {
            let trace = trace.borrow();
            let rgb = |value: (f32, f32, f32)| [value.0, value.1, value.2, 1.0];
            for expected in [scheme.text, scheme.muted, scheme.accent, scheme.value, scheme.error] {
                assert!(trace.colored_text.iter().any(|(_, tint)| *tint == rgb(expected)), "missing palette color for theme {theme}");
            }
            assert!(trace.text.iter().any(|text| text == kirby_assist_core::settings_menu::THEMES[theme as usize]));
        });
        let restored = style::palette::text();
        assert_eq!([restored.x, restored.y, restored.z], [default.x, default.y, default.z]);
    }
}

#[test]
fn fighter_page_shows_a_direct_section_button_or_field_controls() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(3);
    for width in [240, 900] {
        menu.appearance.width = width;
        let header = view::build(profile, &menu, false, 0).unwrap();
        let lines = draw(&header, false);
        assert!(lines.iter().any(|line| line == "L+R3  Expand"));
        assert!(!lines.iter().any(|line| line.contains("R3 Actions")));
    }
    input(&mut menu, profile, MAPPER_L, true);
    input(&mut menu, profile, MAPPER_L | MENU_STICK_CLICK, true);
    input(&mut menu, profile, MAPPER_L, true);
    input(&mut menu, profile, MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN, true);
    input(&mut menu, profile, MAPPER_L, true);
    for width in [240, 900] {
        menu.appearance.width = width;
        let field = view::build(profile, &menu, false, 0).unwrap();
        let lines = draw(&field, false);
        assert!(!lines.iter().any(|line| line.contains("R3 Actions")));
        assert!(lines.iter().any(|line| line.starts_with("L+R3  ") && !line.contains("Collapse section") && !line.contains("Expand section")));
    }
}


#[test]
fn large_editors_keep_every_selected_control_in_view() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    direct_command(&mut menu, profile, "Edit sequence", true);
    let labels = menu.command_labels();
    assert!((4..=8).contains(&labels.len()));
    menu.appearance.text_size = 24;
    menu.appearance.width = 240;
    menu.appearance.height = 360;
    for (cursor, expected) in labels.iter().enumerate() {
        menu.menu_action_cursor = Some(cursor);
        let snapshot = view::build(profile, &menu, false, 0).unwrap();
        for (width, height) in [(640., 360.), (1280., 720.), (1920., 1080.)] {
            render_default(&snapshot, width, height);
            TRACE.with(|trace| {
                let trace = trace.borrow();
                assert_eq!(trace.begins, 1, "Actions must share the parent window");
                let frame = trace.finished.iter().find(|r| r.name == "##saved_options").unwrap();
                assert!(trace.layout_text.iter().any(|(name, text, y, h)|
                    name == "##saved_options" && text == expected && *y >= 0. && y + h <= frame.height + 1.),
                    "hidden command {cursor} {expected} at {width}");
                assert_eq!((trace.children, trace.fonts, trace.vars, trace.colors, trace.ids), (0, 0, 0, 0, 0));
            });
        }
    }
}


#[test]
fn fighter_picker_wraps_to_the_last_choice_without_stale_scroll() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.set_fighter_browser(true, &[
        (1,"One"), (2,"Two"), (3,"Three"), (4,"Four"), (5,"Five"), (6,"Six"),
        (7,"Seven"), (8,"Eight"), (9,"Nine"), (10,"Ten"), (11,"Eleven"), (12,"Twelve"),
    ]);
    direct_command(&mut menu, profile, "Change fighter", true);
    assert_eq!(menu.dropdown_title(), Some("Fighter"));
    for (direction, expected, position) in [
        (kirby_assist_core::manual_controls::DPAD_LEFT, "Twelve", "12 / 12"),
        (kirby_assist_core::manual_controls::DPAD_RIGHT, "One", "1 / 12"),
    ] {
        input(&mut menu, profile, MAPPER_L | direction, true);
        input(&mut menu, profile, MAPPER_L, true);
        let view = view::build(profile, &menu, false, 0).unwrap();
        render_default(&view, 1280., 720.);
        TRACE.with(|trace| {
            let trace = trace.borrow();
            let frame = trace.finished.iter().find(|r| r.name == "##saved_options").unwrap();
            assert_eq!(trace.begins, 1);
            assert!(trace.text.iter().any(|s| s.contains(position)));
            assert!(trace.layout_text.iter().any(|(name, text, y, h)|
                name == "##saved_options" && text == expected && *y >= 0. && y + h <= frame.height));
        });
    }
}
