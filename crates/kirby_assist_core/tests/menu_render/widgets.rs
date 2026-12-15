#[test]
fn damage_toggles_are_independent_persisted_and_invalidate_cached_rows() {
    use kirby_assist_core::fighters::fighter_tuning::AUTO_DI_DEFAULT;
    use kirby_assist_core::fighters::fighter_tuning::AUTO_SDI_DEFAULT;
    use kirby_assist_core::sequence_config::persist;
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    m.begin_match();
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_MINUS, false);
    input(&mut m, p, 0, false);
    direct_command(&mut m, p, "Assist settings", false);
    assert!(m.modes_menu);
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
    let source = "[universal.settings]\nauto_di=true\n[bowser.neutral.keep]\nstart_delay=0\nactions=grab:4\n";
    let saved = persist::update_tuning(source, 15, m.tuning).unwrap();
    assert!(saved.contains("[universal.settings]\nauto_di=true"));
    assert!(saved.contains("[bowser.neutral.keep]\nstart_delay=0\nactions=grab:4"));
    let parsed = Catalog::parse(&saved).unwrap();
    let tuning = parsed.tuning.get(&15).unwrap();
    assert_eq!(tuning.0[AUTO_DI_DEFAULT], Some(0.));
    assert_eq!(tuning.0[AUTO_SDI_DEFAULT], Some(1.));
    assert!(Catalog::parse("[bowser.settings]\nauto_di_default=1\n").is_err());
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
                "button" => style::design::button(c"Open", true, 1.0, style::palette::focus()),
                _ => style::design::choice(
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
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in [4, MenuSelection::APPEARANCE_CATEGORY] {
        menu.set_training_category(category);
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        let before = (menu.revision, menu.choices, menu.appearance, menu.tuning.0);
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            full::render(&snapshot, 1280.0, 720.0);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            match category {
                4 => assert!(t.widgets.contains(&"slider")),
                _ => assert!(t.text.iter().any(|text| text.contains("Accent color"))),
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
fn numeric_meters_never_submit_nonfinite_geometry() {
    for fraction in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 2.0] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            style::design::meter(c"Timing", c"Inherited", fraction, style::palette::success());
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert_eq!(t.rectangles, 0);
            assert!(t.widgets.contains(&"slider"));
            assert_eq!(t.colors, 0);
        });
    }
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
                        let height = style::design::field_height(
                            label,
                            c"Input schedule and timing",
                            width,
                            scale,
                        );
                        style::design::choice(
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
                        let height = style::design::button_height(label, width, scale);
                        style::design::button(label, true, scale, style::palette::focus());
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
        style::design::choice(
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
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.set_training_category(0);
    menu.training_tab_focus = false;
    menu.appearance.show_help = true;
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
        for (table, ratio) in [("##property", 2.0 / 3.0)] {
            let widths: Vec<_> = t
                .column_widths
                .iter()
                .filter(|(name, _, _)| name == table)
                .collect();
            assert!(widths.len() >= 2, "missing {table}");
            assert!((widths[0].2 / widths[1].2 - ratio).abs() < 0.01);
            assert!(widths.iter().all(|(_, _, width)| *width > 100.0));
        }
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
            style::design::choice(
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
fn fighter_numeric_settings_use_cached_typed_rails_without_mutating_defaults() {
    use kirby_assist_core::fighters::fighter_tuning;
    use kirby_assist_core::fighters::fighter_tuning::Tuning;
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.tuning_page = true;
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
            let Some((label, _)) = source.split_once(": ") else {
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
                view::PanelWidget::Meter {
                    label: cached,
                    fraction,
                    value,
                } => {
                    let (min, max, _) = Tuning::bounds(index);
                    assert_eq!(cached.to_str().unwrap(), label);
                    assert_eq!(
                        *fraction,
                        if max > min && expected.is_finite() {
                            ((expected - min) / (max - min)).clamp(0.0, 1.0)
                        } else {
                            0.0
                        }
                    );
                    assert!(
                        source.ends_with(value.to_str().unwrap()),
                        "units and origin must remain visible"
                    );
                    numeric += 1;
                }
                _ => panic!("unconverted fighter setting: {label}"),
            }
        }
    assert!(numeric > 0 && toggles == 0);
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
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(2);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 1280.0, 720.0);
    }
    TRACE.with(|t| {
        assert!(t.borrow().column_widths.iter().any(|(table, column, width)|
            table == "##assist_group" && *column == 1 && *width > 0.0));
    });
    let text = TRACE.with(|t| t.borrow().text.clone());
    assert!(!text.iter().any(|line| line == "REACTIONS"));
    assert!(text.iter().any(|line| line.contains("Auto Walk")));
    let controls = snapshot.control_legend().to_str().unwrap();
    assert!(controls.contains("Hold L: Up/Down"));
    assert!(controls.contains("R3 actions"));
    assert!(text.iter().any(|line| line.contains("ZL/ZR: change page")));
}

#[test]
fn short_pages_shrink_without_changing_saved_height_or_width() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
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
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 1280.0, 720.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.window_size[0], appearance.width as f32);
        assert!(t.window_size[1] < appearance.height as f32);
    });
    assert_eq!(snapshot.appearance, appearance);
}

#[test]
fn battle_log_page_shrinks_without_mutating_saved_geometry() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::BATTLE_LOG_CATEGORY);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    let appearance = snapshot.appearance;
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.window_size[0], appearance.width as f32);
        assert!(t.window_size[1] < appearance.height as f32);
        assert!(t.window_size[1] > 0.);
    });
    assert_eq!(snapshot.appearance, appearance);
}

#[test]
fn saved_geometry_is_exact_on_every_page_and_clamped_inside_canvas() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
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
                menu.training_tab_focus = picker;
                let snapshot = view::build(p, &menu, false, 0).unwrap();
                let before = (menu.revision, menu.choices, menu.appearance);
                TRACE.with(|t| *t.borrow_mut() = Trace::default());
                unsafe {
                    full::render(&snapshot, 1280.0, 720.0);
                }
                TRACE.with(|t| {
                    let t = t.borrow();
                    assert_eq!(t.window_size[0], width as f32);
                    assert!(t.window_size[1] > 0. && t.window_size[1] <= height as f32);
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
fn measured_workspace_keeps_controller_focus_and_frame_inside_extreme_panels() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        for help in [false, true] {
            menu.appearance.show_help = help;
            for (width, height) in [(640.0, 360.0), (1280.0, 720.0), (1920.0, 1080.0)] {
                for scale in [50, 200] {
                    for text in [12, 24] {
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
                                "frame overflow category {category}: {} > {}",
                                frame.y,
                                frame.height
                            );
                            let workspace =
                                t.finished.iter().find(|r| r.name == "##workspace").unwrap();
                            assert!(
                                workspace.height >= (12.0_f32 * height / 720.0).max(8.0),
                                "workspace collapsed"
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
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.set_training_category(0);
    input(&mut menu, p, 0, true);
    direct_command(&mut menu, p, "Edit sequence", true);
    assert!(menu.recipe_editing);
    let mut modes = Vec::new();
    for button in [
        0,
        MAPPER_L | kirby_assist_core::policies::ledge_trap::DPAD_DOWN,
        MAPPER_L | MAPPER_A,
        MAPPER_L | MAPPER_B,
        MAPPER_L | MAPPER_Y,
    ] {
        input(&mut menu, p, 0, true);
        input(&mut menu, p, button, true);
        menu.appearance.show_help = true;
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
                TRACE.with(|t| *t.borrow_mut() = Trace::default());
                unsafe {
                    full::render(&snapshot, width, height);
                }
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
                                Some(view::PanelWidget::Meter { value, .. }) => value.as_c_str(),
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
    direct_command(&mut menu, p, "Manage recipe", true);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert_eq!(snapshot.mode, 2, "builtin library route");
    input(&mut menu, p, 0, true);
    direct_command(
        &mut menu,
        p,
        "Confirm selected item / erase character",
        true,
    );
    let rename = view::build(p, &menu, false, 0).unwrap();
    assert!(rename.focus.is_none());
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&rename, 640.0, 360.0);
    }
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
                .any(|text| text == "More content below; select an option to edit"));
        }
    });
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 640.0, 360.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(workspace.y <= workspace.height + 4.0);
    });
}

#[test]
fn overflowing_static_context_is_disclosed_without_shrinking_or_claiming_scroll_controls() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.details=(0..50).map(|_| view::Detail {
        label:None, value:std::ffi::CString::new("Long static reference explanation with no independent controller navigation route.").unwrap(), control:false,
    }).collect();
    for (width, height) in [(640.0, 360.0), (1280.0, 720.0)] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            full::render(&snapshot, width, height);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.smallest_font >= (12.0_f32 * height / 720.0).max(8.0));
            assert!(t
                .text
                .iter()
                .any(|text| text == snapshot.control_legend().to_str().unwrap()));
            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
            let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
            assert!(workspace.y <= workspace.height + 4.0);
        });
    }
}

#[test]
fn oversized_unfocused_form_discloses_unreachable_text_at_readable_size() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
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
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 640.0, 360.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.smallest_font >= 8.0);
        assert!(t
            .text
            .iter()
            .any(|text| text == "More content below; select an option to edit"));
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(workspace.y <= workspace.height + 4.0);
    });
}
