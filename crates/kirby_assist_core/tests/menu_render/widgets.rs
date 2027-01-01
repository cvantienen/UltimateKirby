#[test]
fn damage_toggles_are_independent_persisted_and_invalidate_cached_rows() {
    use kirby_assist_core::fighters::fighter_tuning::{AUTO_DI_DEFAULT, AUTO_SDI_DEFAULT};
    use kirby_assist_core::sequence_config::toml_format::persist;
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    m.begin_match();
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_MINUS, false);
    input(&mut m, p, 0, false);
    direct_command(&mut m, p, "Assist settings", false);
    assert!(m.modes_menu);
    let runtime = kirby_assist_core::live_input::LiveConfig::default();
    assert_eq!(m.damage_sticks(), [runtime.auto_di.enabled, runtime.auto_sdi]);
    m.set_damage_defaults([false; 2]);
    assert_eq!(m.damage_sticks(), [false; 2]);
    let before = view::build(p, &m, false, 0).unwrap();
    for row in [MenuRow::AutoDi, MenuRow::AutoSdi] {
        assert_eq!(
            before.values.iter().find(|v| v.row == row).unwrap().enabled,
            Some(false)
        );
    }
    m.row = MenuRow::AutoDi;
    input(&mut m, p, 0, false);
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT,
        false,
    );
    assert_eq!(m.damage_sticks(), [true, false], "D-pad must toggle DI");
    input(&mut m, p, MAPPER_L, false);
    input(&mut m, p, MAPPER_L, false);
    assert_eq!(m.damage_sticks(), [true, false]);
    assert!(!before.reusable(p, &m, false, 0));
    let after = view::build(p, &m, false, 0).unwrap();
    assert_eq!(
        after
            .values
            .iter()
            .find(|v| v.row == MenuRow::AutoDi)
            .unwrap()
            .enabled,
        Some(true)
    );
    m.row = MenuRow::AutoSdi;
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT, false);
    input(&mut m, p, MAPPER_L, false);
    assert_eq!(m.damage_sticks(), [true, true]);
    m.tuning.0[AUTO_DI_DEFAULT] = Some(0.);
    m.tuning_values[AUTO_DI_DEFAULT] = 1.;
    assert_eq!(
        m.damage_sticks(),
        [false, true],
        "saved OFF overrides startup ON"
    );
    let source = format!("[{}.neutral.keep]\nstart_delay=0\nactions='grab:4'\n", support::FIXTURE_NAME);
    let saved = persist::update_tuning(&source, FIXTURE_KIND, m.tuning).unwrap();
    let parsed = Catalog::parse_toml(&saved).unwrap();
    assert_eq!(parsed.entries(), Catalog::parse_toml(&source).unwrap().entries());
    let tuning = parsed.tuning.get(&FIXTURE_KIND).unwrap();
    assert_eq!(tuning.0[AUTO_DI_DEFAULT], Some(0.));
    assert_eq!(tuning.0[AUTO_SDI_DEFAULT], Some(1.));
    assert!(Catalog::parse_toml(&format!("[{}.settings]\nauto_di_default=1\n", support::FIXTURE_NAME)).is_err());
}

#[test]
fn custom_widgets_register_terminal_cursor_before_ending_native_containers() {
    use bindings::*;
    for kind in ["button", "choice"] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            igPushStyleVar_Vec2(ImGuiStyleVar_ItemSpacing, ImVec2_c { x: 4.0, y: 8.0 });
            igBegin(
                c"##cursor_regression".as_ptr(),
                std::ptr::null_mut(),
                ImGuiWindowFlags_NoInputs,
            );
            igBeginTable(c"##cell".as_ptr(), 1, 0, ImVec2_c { x: 0.0, y: 0.0 }, 0.0);
            igTableNextColumn();
            match kind {
                "button" => style::button(c"Open", true, 1.0, style::palette::focus()),
                _ => style::choice(
                    c"Name",
                    c"Recipe / name",
                    None,
                    false,
                    false,
                    1.0,
                    style::palette::value(),
                ),
            }
            igEndTable();
            igEnd();
            igPopStyleVar(1);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(
                t.widgets.contains(&"dummy"),
                "{kind} needs a registered cursor boundary"
            );
            assert_eq!(
                (t.tables, t.children, t.vars, t.colors, t.ids),
                (0, 0, 0, 0, 0)
            );
        });
    }
}

#[test]
fn native_controls_follow_controller_state_without_a_second_input_owner() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in [4, MenuSelection::APPEARANCE_CATEGORY] {
        menu.set_training_category(category);
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        let before = (menu.revision, menu.choices, menu.appearance, menu.tuning.0);
        render_default(&snapshot, 1280.0, 720.0);
        TRACE.with(|t| {
            let t = t.borrow();
            match category {
                4 => assert!(!t.widgets.contains(&"slider")),
                _ => assert!(t.text.iter().any(|text| text.contains("Theme"))),
            }
            assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
        });
        assert_eq!(
            before,
            (menu.revision, menu.choices, menu.appearance, menu.tuning.0)
        );
    }
}

#[test]
fn typed_rows_do_not_duplicate_text_fragments() {
    let profiles = profiles();
    let profile = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    assert_eq!(snapshot.body_details.len(), snapshot.body_widgets.len());
    for (widget, fragments) in snapshot.body_widgets.iter().zip(&snapshot.body_details) {
        if !matches!(widget, view::PanelWidget::Text) {
            assert!(fragments.is_empty());
        }
    }
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|trace| assert!(trace.borrow().text.iter().any(|text| text.contains("Theme"))));
}

#[test]
fn cached_numeric_fields_render_text_without_sliders() {
    let panel = kirby_assist_core::settings_menu::RecipePanel {
        body: vec!["Timing: Inherited".into()],
        rows: vec![kirby_assist_core::settings_menu::PanelRow {
            widget: kirby_assist_core::settings_menu::PanelWidget::Meter {
                label: "Timing".into(), value: "Inherited".into(), fraction: f32::NAN,
            },
            field: None,
        }],
        ..Default::default()
    };
    let widgets = view::panel_widgets(&panel, &[c"Timing: Inherited".to_owned()]).unwrap();
    assert!(matches!(&widgets[0], view::PanelWidget::Choice { .. }));
}

#[test]
fn field_and_button_measurements_match_wrapped_widget_height() {
    for width in [180.0, 500.0] {
        for scale in [0.65, 1.0, 1.5] {
            for field in [false, true] {
                TRACE.with(|t| {
                    *t.borrow_mut() = Trace {
                        spacing: 2.0,
                        regions: vec![Region {
                            width,
                            height: 600.0,
                            ..Region::default()
                        }],
                        ..Trace::default()
                    }
                });
                let label = c"Selected recipe with a long name that wraps on narrow pages";
                let measured = unsafe {
                    if field {
                        let height = style::field_height(
                            label,
                            c"Input schedule and timing",
                            width,
                            scale,
                        );
                        style::choice(
                            label,
                            c"Input schedule and timing",
                            None,
                            false,
                            false,
                            scale,
                            style::palette::value(),
                        );
                        height
                    } else {
                        let height = style::button_height(label, width, scale);
                        style::button(label, true, scale, style::palette::focus());
                        height
                    }
                };
                TRACE.with(|t| {
                    let t = t.borrow();
                    let region = t.regions.last().unwrap();
                    assert!(
                        (region.y - measured - if field { 0.0 } else { 2.0 }).abs() < 0.01,
                        "widget measurement diverged: field={field}, {} versus {measured}",
                        region.y
                    );
                });
            }
        }
    }
}

#[test]
fn wrapped_choice_values_do_not_add_an_empty_control_above_the_text() {
    let value = c"A long saved recipe name with several words that must wrap in a narrow menu";
    TRACE.with(|t| {
        *t.borrow_mut() = Trace {
            regions: vec![Region {
                width: 180.0,
                height: 400.0,
                ..Region::default()
            }],
            ..Trace::default()
        }
    });
    unsafe {
        style::choice(
            c"Binding",
            value,
            None,
            false,
            true,
            1.0,
            style::palette::focus(),
        );
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(
            !t.widgets.contains(&"combo"),
            "wrapped value must not have an empty combo"
        );
        assert!(t.text.iter().any(|text| text == value.to_str().unwrap()));
        assert_eq!((t.colors, t.vars, t.wraps), (0, 0, 0));
    });
}

#[test]
fn studio_and_property_tables_prioritize_content_and_values() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.set_training_category(0);
    menu.menu_action_cursor = None;
    menu.appearance.scale = 200;
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.details.push(view::Detail {
        label: Some(std::ffi::CString::new("Schedule").unwrap()),
        value: std::ffi::CString::new("A longer value describing the selected input schedule")
            .unwrap(),
        control: false,
    });
    TRACE.with(|t| {
        *t.borrow_mut() = Trace {
            auto_resize_tables: true,
            ..Trace::default()
        }
    });
    unsafe {
        full::render(&snapshot, 1280.0, 720.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(
            !t.column_widths
                .iter()
                .any(|(name, _, _)| name == "##studio_layout"),
            "compact workspace must not force a second pane"
        );
        assert!(t.finished.iter().any(|region| region.name == "##workspace"));
        assert_eq!((t.colors, t.vars, t.fonts, t.tables), (0, 0, 0, 0));
    });
    TRACE.with(|t| {
        *t.borrow_mut() = Trace {
            regions: vec![Region {
                width: 800.0,
                height: 500.0,
                ..Region::default()
            }],
            ..Trace::default()
        }
    });
    unsafe {
        full::detail(snapshot.details.last().unwrap());
    }
    TRACE.with(|t| {
        let t = t.borrow();
        let (table, ratio) = ("##property", 2.0 / 3.0);
        let widths: Vec<_> = t
            .column_widths
            .iter()
            .filter(|(name, _, _)| name == table)
            .collect();
        assert!(widths.len() >= 2, "missing {table}");
        assert!((widths[0].2 / widths[1].2 - ratio).abs() < 0.01);
        assert!(widths.iter().all(|(_, _, width)| *width > 100.0));
        assert_eq!((t.colors, t.vars, t.fonts, t.tables), (0, 0, 0, 0));
    });
}

#[test]
fn shared_fields_keep_source_names_states_and_selection_unchanged() {
    for (value, enabled, action) in [
        (c"Folder / Recipe: Alpha", None, false),
        (c"ON", Some(true), false),
        (c"OFF", Some(false), false),
        (c"Open >", None, true),
    ] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            style::choice(
                c"Binding",
                value,
                enabled,
                action,
                true,
                1.0,
                style::palette::focus(),
            );
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.text.iter().any(|line| line == "Binding"));
            if enabled.is_none() {
                assert!(t
                    .text
                    .iter()
                    .any(|line| line.ends_with(value.to_str().unwrap())));
            }
            if let Some(enabled) = enabled {
                assert!(t
                    .text
                    .iter()
                    .any(|line| line == if enabled { "ON" } else { "OFF" }));
            }
            assert!(
                !t.widgets
                    .iter()
                    .any(|widget| ["checkbox", "button", "combo"].contains(widget)),
                "read-only fields must not introduce another input owner"
            );
            assert!(t.rectangles > 0);
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps, t.ids), (0, 0, 0, 0, 0));
            assert_eq!(
                t.begins, 0,
                "fields must not create an independent navigation surface"
            );
        });
    }
}

#[test]
fn fighter_settings_use_cached_choices_without_mutating_defaults() {
    use kirby_assist_core::fighters::fighter_tuning;
    use kirby_assist_core::fighters::fighter_tuning::Tuning;
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(3);
    for section in 0..MenuSelection::TUNING_SECTIONS.len() {
        if menu.tuning_section_available(section) {
            menu.tuning_row = fighter_tuning::COUNT + section;
            input(&mut menu, p, MAPPER_L, true);
            input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
            input(&mut menu, p, MAPPER_L, true);
        }
    }
    let original = (
        menu.tuning.0,
        menu.tuning_values.0,
        menu.revision,
        menu.tuning_row,
    );
    let mut numeric = 0;
    let mut toggles = 0;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        for (line, widget) in snapshot.body.iter().zip(&snapshot.body_widgets) {
            let source = line.to_str().unwrap().trim().trim_start_matches("> ");
            let Some((label, _)) = source.rsplit_once(": ") else {
                continue;
            };
            let Some(index) = fighter_tuning::LABELS
                .iter()
                .position(|name| *name == label)
            else {
                continue;
            };
            let expected = menu.tuning.0[index].unwrap_or(menu.tuning_values[index]);
            match widget {
                view::PanelWidget::Toggle {
                    label: cached,
                    enabled,
                } => {
                    assert!(Tuning::is_bool(index));
                    assert_eq!(cached.to_str().unwrap(), label);
                    assert_eq!(*enabled, expected == 1.0);
                    toggles += 1;
                }
                view::PanelWidget::Choice { label: cached, value } => {
                    assert_eq!(cached.to_str().unwrap(), MenuSelection::tuning_row_label(index));
                    assert!(!cached.to_bytes().ends_with(b"(units)"));
                    assert!(!cached.to_bytes().ends_with(b"(frames)"));
                    assert!(
                        source.ends_with(value.to_str().unwrap()),
                        "units and origin must remain visible"
                    );
                    numeric += 1;
                }
                _ => panic!("unconverted fighter setting: {label}"),
            }
        }
    assert!(numeric > 0, "no expanded numeric choices rendered; toggles={toggles}");
    assert_eq!(
        original,
        (
            menu.tuning.0,
            menu.tuning_values.0,
            menu.revision,
            menu.tuning_row
        )
    );
}

#[test]
fn assistance_page_keeps_toggles_separate_and_renders_compact_controls() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        assert!(!t.borrow().column_widths.iter().any(|(table, _, _)| table == "##assist_group"));
    });
    let text = TRACE.with(|t| t.borrow().text.clone());
    assert!(!text.iter().any(|line| line == "REACTIONS"));
    assert!(!text.iter().any(|line| line.contains("Auto Walk")));
    assert!(!text.iter().any(|line| line.starts_with("Hold L")));
    assert!(!text.iter().any(|line| line.contains("ZL/ZR: change page")));
}

#[test]
fn short_pages_shrink_without_changing_saved_height_or_width() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.mode = 0;
    snapshot.focus = None;
    snapshot.body.clear();
    snapshot.contextual_help = None;
    snapshot.status = None;
    snapshot.values.truncate(1);
    let appearance = snapshot.appearance;
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.window_size[0], appearance.width as f32);
        assert!(t.window_size[1] < appearance.height as f32);
    });
    assert_eq!(snapshot.appearance, appearance);
}

#[test]
fn telemetry_page_shrinks_without_mutating_saved_geometry() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::TELEMETRY_CATEGORY);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    let appearance = snapshot.appearance;
    render_default(&snapshot, 1280.0, 720.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.window_size[0], appearance.width as f32);
        assert!(t.window_size[1] < appearance.height as f32);
        assert!(t.window_size[1] > 0.);
    });
    assert_eq!(snapshot.appearance, appearance);
}

#[test]
fn saved_geometry_is_preserved_when_usable_and_adaptive_layout_stays_on_screen() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for (width, height) in [(240, 360), (420, 360), (1200, 680)] {
        menu.appearance.width = width;
        menu.appearance.height = height;
        menu.appearance.position_x = 800;
        menu.appearance.position_y = 360;
        menu.appearance.text_size = 24;
        for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
            menu.set_training_category(category as u8);
            for picker in [false, true] {
                menu.menu_action_cursor = picker.then_some(0);
                let snapshot = view::build(p, &menu, false, 0).unwrap();
                let before = (menu.revision, menu.choices, menu.appearance);
                render_default(&snapshot, 1280.0, 720.0);
                TRACE.with(|t| {
                    let t = t.borrow();
                    if width >= 420 {
                        assert_eq!(t.window_size[0], width as f32);
                        assert!(t.window_size[1] <= height as f32);
                    } else {
                        assert!(t.window_size[0] >= width as f32);
                    }
                    let frame = t.finished.iter().find(|r| r.name == "##saved_options").unwrap();
                    assert!(frame.y <= frame.height + 1., "page {category}, picker {picker}");
                    assert!(t.position[0] >= 0. && t.position[1] >= 0.);
                    assert!(t.position[0] + t.window_size[0] <= 1280.0);
                    assert!(t.position[1] + t.window_size[1] <= 720.0);
                    assert_eq!(t.flags & bindings::ImGuiWindowFlags_AlwaysAutoResize, 0);
                    assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
                });
                assert_eq!(before, (menu.revision, menu.choices, menu.appearance));
            }
        }
    }
}

#[test]
fn long_status_never_crowds_out_the_focused_command_or_page() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu.menu_action_cursor = Some(0);
    menu.appearance.width = 240;
    menu.appearance.height = 360;
    menu.appearance.text_size = 24;
    for scale in [50, 100, 200] {
        menu.appearance.scale = scale;
        let mut snapshot = view::build(p, &menu, false, 0).unwrap();
        for detail in ["long path ".repeat(50), "a\r\nb\n".repeat(25)] {
            snapshot.status = Some(std::ffi::CString::new(format!("Save failed: {detail}")).unwrap());
            for (width, height) in [(640., 360.), (1280., 720.), (1920., 1080.)] {
                render_default(&snapshot, width, height);
                TRACE.with(|t| {
                    let t = t.borrow();
                    let frame = t.finished.iter().find(|r| r.name == "##saved_options").unwrap();
                    let page = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
                    assert!(page.height >= menu.appearance.font_size(height) * 2.);
                    assert!(frame.y <= frame.height + 1.);
                    assert!(t.text.iter().any(|s| s.starts_with("Save failed") && !s.contains(['\r', '\n'])));
                    assert!(t.text.iter().any(|s| s == snapshot.commands[0].to_str().unwrap()));
                });
            }
        }
    }
}

#[test]
fn measured_workspace_keeps_controller_focus_and_frame_inside_extreme_panels() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        for (panel_width, panel_height) in [(480, 560), (240, 360), (240, 680), (1200, 360)] {
            menu.appearance.width = panel_width;
            menu.appearance.height = panel_height;
            for (width, height) in [(640.0, 360.0), (1280.0, 720.0), (1920.0, 1080.0)] {
                for scale in [50, 100, 200] {
                    for text in [12, 17, 24] {
                        menu.appearance.scale = scale;
                        menu.appearance.text_size = text;
                        let snapshot = view::build(p, &menu, false, 0).unwrap();
                        TRACE.with(|t| {
                            *t.borrow_mut() = Trace {
                                auto_resize_tables: true,
                                ..Trace::default()
                            }
                        });
                        unsafe {
                            full::render(&snapshot, width, height);
                        }
                        TRACE.with(|t| {
                            let t = t.borrow();
                            assert!(t.window_size[0] <= width && t.window_size[1] <= height);
                            assert!(
                                t.smallest_font >= menu.appearance.font_size(height) - 0.001,
                                "unreadable font {} category {category}",
                                t.smallest_font
                            );
                            let frame = t
                                .finished
                                .iter()
                                .find(|r| r.name == "##saved_options")
                                .unwrap();
                            assert!(
                                frame.y <= frame.height + 1.0,
                                "frame overflow category {category} at {width}x{height}, panel {panel_width}x{panel_height}, scale {scale}, text {text}: {} > {}",
                                frame.y,
                                frame.height
                            );
                            let workspace =
                                t.finished.iter().find(|r| r.name == "##workspace").unwrap();
                            assert!(
                                workspace.height >= (12.0_f32 * height / 720.0).max(8.0),
                                "workspace collapsed on page {category} at {width}x{height}, scale {scale}, text {text}"
                            );
                            assert!(
                                workspace.y <= workspace.height + 4.0,
                                "inspector overflow category {category}: {} > {}",
                                workspace.y,
                                workspace.height
                            );
                            for region in t.finished.iter().filter(|r| {
                                matches!(r.name.as_str(), "##menu_values" | "##recipe_actions")
                            }) {
                                assert!(region.height > 0.0);
                                if snapshot.focus.is_some() || !snapshot.values.is_empty() {
                                    assert!(t
                                        .layout_text
                                        .iter()
                                        .any(|(name, _, y, h)| name == &region.name
                                            && *y + *h > region.scroll
                                            && *y < region.scroll + region.height));
                                }
                            }
                        });
                    }
                }
            }
        }
    }
}

#[test]
fn real_editor_and_library_routes_keep_focus_visible_without_mutating_cached_content() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    input(&mut menu, p, 0, true);
    direct_command(&mut menu, p, "Edit sequence", true);
    assert!(menu.recipe_editing);
    let mut modes = Vec::new();
    for button in [
        0,
        MAPPER_L | kirby_assist_core::assistance::ledge_trap::DPAD_DOWN,
        MAPPER_L | MAPPER_A,
        MAPPER_L | MAPPER_B,
        MAPPER_L | MAPPER_Y,
    ] {
        input(&mut menu, p, 0, true);
        input(&mut menu, p, button, true);
        let mut snapshot = view::build(p, &menu, false, 0).unwrap();
        modes.push(snapshot.mode);
        let before = (
            menu.revision,
            menu.content_revision,
            menu.row,
            menu.recipe_editing,
            menu.managing(),
        );
        let pointers: Vec<_> = snapshot.body.iter().map(|line| line.as_ptr()).collect();
        for (width, height) in [(640.0, 360.0), (1280.0, 720.0)] {
            snapshot.appearance.text_size = 24;
            snapshot.appearance.scale = 200;
            for _ in 0..2 {
                render_default(&snapshot, width, height);
                TRACE.with(|t| {
                    let t = t.borrow();
                    let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
                    assert!(
                        workspace.y <= workspace.height + 4.0,
                        "editor reference overflow"
                    );
                    assert!(
                        t.smallest_font >= (12.0_f32 * height / 720.0).max(8.0),
                        "editor font {}",
                        t.smallest_font
                    );
                    if let Some(focus) = snapshot.focus {
                        if let Some(detail) =
                            snapshot.body_details.get(focus).and_then(|row| row.last())
                        {
                            let r = t
                                .finished
                                .iter()
                                .find(|r| r.name == "##recipe_actions")
                                .unwrap();
                            let expected = match snapshot.body_widgets.get(focus) {
                                Some(view::PanelWidget::Choice { value, .. }) | Some(view::PanelWidget::Field { value, .. }) => value.as_c_str(),
                                Some(view::PanelWidget::Action { label }) => label.as_c_str(),
                                Some(view::PanelWidget::Toggle { enabled, .. }) => if *enabled { c"ON" } else { c"OFF" },
                                _ => detail.value.as_c_str(),
                            };
                            let (_, _, y, h) = t
                                .layout_text
                                .iter()
                                .find(|(name, text, _, _)| {
                                    name == &r.name && text == expected.to_str().unwrap()
                                })
                                .unwrap_or_else(|| panic!("missing focused value {expected:?}"));
                            assert!(
                                *y + *h > r.scroll && *y < r.scroll + r.height,
                                "focused field clipped: {width}x{height}, mode={}, y={y}, h={h}, scroll={}, height={}, value={expected:?}", snapshot.mode, r.scroll, r.height
                            );
                        }
                    }
                });
            }
        }
        assert_eq!(
            before,
            (
                menu.revision,
                menu.content_revision,
                menu.row,
                menu.recipe_editing,
                menu.managing()
            )
        );
        assert_eq!(
            pointers,
            snapshot
                .body
                .iter()
                .map(|line| line.as_ptr())
                .collect::<Vec<_>>()
        );
    }
    assert!(modes.contains(&1));
    menu.set_training_category(1);
    input(&mut menu, p, 0, true);
    direct_command(&mut menu, p, "New sequence", true);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert!(snapshot.editor_workspace);
    direct_command(&mut menu, p, "Rename sequence", true);
    let rename = view::build(p, &menu, false, 0).unwrap();
    assert!(rename.focus.is_none());
    render_default(&rename, 640.0, 360.0);
    TRACE.with(|t| {
        let t = t.borrow();
        let form = t
            .finished
            .iter()
            .find(|r| r.name == "##recipe_actions")
            .unwrap();
        assert!(form.height > 0.0);
        if form.y > form.height {
            assert!(t
                .text
                .iter()
                .any(|text| text == "More below"));
        }
    });
    render_default(&snapshot, 640.0, 360.0);
    TRACE.with(|t| {
        let t = t.borrow();
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(workspace.y <= workspace.height + 4.0);
    });
}

#[test]
fn overflowing_static_context_is_disclosed_without_shrinking_or_claiming_scroll_controls() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.details=(0..50).map(|_| view::Detail {
        label:None, value:std::ffi::CString::new("Long static reference explanation with no independent controller navigation route.").unwrap(), control:false,
    }).collect();
    for (width, height) in [(640.0, 360.0), (1280.0, 720.0)] {
        render_default(&snapshot, width, height);
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.smallest_font >= (12.0_f32 * height / 720.0).max(8.0));
            assert!(!t.text.iter().any(|text| text.starts_with("Hold L")));
            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
            let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
            assert!(workspace.y <= workspace.height + 4.0);
        });
    }
}

#[test]
fn oversized_unfocused_form_discloses_unreachable_text_at_readable_size() {
    let profiles = profiles();
    let p = profiles.profile(FIXTURE_KIND).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.mode = 2;
    snapshot.focus = None;
    snapshot.body = (0..40)
        .map(|_| {
            std::ffi::CString::new("Long source-owned form text without a controller cursor")
                .unwrap()
        })
        .collect();
    snapshot.body_widgets.clear();
    snapshot.body_details.clear();
    render_default(&snapshot, 640.0, 360.0);
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.smallest_font >= 8.0);
        assert!(t
            .text
            .iter()
            .any(|text| text == "More below"));
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(workspace.y <= workspace.height + 4.0);
    });
}
