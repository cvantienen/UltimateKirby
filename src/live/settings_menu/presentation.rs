/// Window flags shared by every overlay: never focused, clickable or persisted.
const OVERLAY_FLAGS: i32 = (ImGuiWindowFlags_NoDecoration
    | ImGuiWindowFlags_NoScrollbar
    | ImGuiWindowFlags_AlwaysAutoResize
    | ImGuiWindowFlags_NoSavedSettings
    | ImGuiWindowFlags_NoInputs
    | ImGuiWindowFlags_NoFocusOnAppearing
    | ImGuiWindowFlags_NoBringToFrontOnFocus) as i32;
fn accent(view: &Snapshot) -> ImVec4_c {
    let (r, g, b) = view.appearance.accent();
    color(r, g, b, 1.0)
}

unsafe fn tile(height: f32, scale: f32, tint: ImVec4_c, selected: bool) {
    let p = igGetCursorScreenPos();
    let width = igGetContentRegionAvail().x.max(1.0);
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(
        draw,
        p,
        ImVec2_c {
            x: p.x + width,
            y: p.y + height,
        },
        igGetColorU32_Vec4(if selected {
            color(tint.x, tint.y, tint.z, 0.16)
        } else {
            color(0.5, 0.5, 0.55, 0.06)
        }),
        5.0 * scale,
        0 as _,
    );
    if selected {
        ImDrawList_AddRectFilled(
            draw,
            p,
            ImVec2_c {
                x: p.x + 2.0 * scale,
                y: p.y + height,
            },
            igGetColorU32_Vec4(tint),
            1.0 * scale,
            0 as _,
        );
    }
}

unsafe fn section(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    card_text(label);
    igPopStyleColor(1);
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, scale: f32) {
    // Preserve the selected font size; bound the workspace and scroll its content.
    let gap = 4.0 * scale;
    let [width, height] = view.appearance.panel_size(display.x, display.y);
    let font_scale = (display.y / 720.0).clamp(0.65, 3.0);
    igPushFont(
        std::ptr::null_mut(),
        (view.appearance.text_size as f32 * font_scale).max(reference_font(display.y)),
    );
    for (slot, value) in [
        (ImGuiCol_WindowBg, {
            let (r, g, b) = view.appearance.surface();
            color(r, g, b, view.appearance.opacity as f32 / 100.0)
        }),
        (ImGuiCol_Border, palette::border()),
        (ImGuiCol_Separator, palette::border()),
        (ImGuiCol_Text, palette::text()),
        (ImGuiCol_FrameBg, color(0.14, 0.15, 0.18, 1.0)),
        (ImGuiCol_PlotHistogram, accent(view)),
        (ImGuiCol_TableRowBgAlt, color(0.5, 0.5, 0.55, 0.06)),
    ] {
        igPushStyleColor_Vec4(slot as _, value);
    }
    igPushStyleVar_Float(ImGuiStyleVar_WindowBorderSize as _, 1.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 10.0 * scale);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c {
            x: 10.0 * scale,
            y: 8.0 * scale,
        },
    );
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c {
            x: gap,
            y: 3.0 * scale,
        },
    );
    let (mut position, pivot) = view.appearance.placement(display.x, display.y);
    position[0] = position[0].clamp(width * pivot[0], display.x - width * (1.0 - pivot[0]));
    position[1] = position[1].clamp(height * pivot[1], display.y - height * (1.0 - pivot[1]));
    igSetNextWindowPos(
        ImVec2_c {
            x: position[0],
            y: position[1],
        },
        ImGuiCond_Always as _,
        ImVec2_c {
            x: pivot[0],
            y: pivot[1],
        },
    );
    igSetNextWindowSize(
        ImVec2_c {
            x: width,
            y: height,
        },
        ImGuiCond_Always as _,
    );
    if igBegin(
        c"##saved_options".as_ptr(),
        std::ptr::null_mut(),
        OVERLAY_FLAGS,
    ) {
        draw_card_contents(view, display, scale);
    }
    igEnd();
    igPopStyleVar(4);
    igPopStyleColor(7);
    igPopFont();
}

unsafe fn draw_toggle(label: &CStr, enabled: bool) {
    card_text(label);
    let mut displayed = enabled;
    igPushStyleColor_Vec4(ImGuiCol_CheckMark as _, palette::success());
    igCheckbox(c"##toggle".as_ptr(), &mut displayed);
    igPopStyleColor(1);
    igSameLine(0.0, 6.0);
    igPushStyleColor_Vec4(
        ImGuiCol_Text as _,
        if enabled {
            palette::success()
        } else {
            palette::muted()
        },
    );
    card_text(if enabled { c"ON" } else { c"OFF" });
    igPopStyleColor(1);
}

unsafe fn status_marker(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igBullet();
    igSameLine(0.0, 4.0);
    card_text(label);
    igPopStyleColor(1);
}

/// The frame reserves two short lines; only the controller-focused list scrolls.
unsafe fn draw_card_contents(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let current = view.categories.get(view.training_category as usize);
    section(
        current.map_or(c"KIRBY ASSIST", |label| label.as_c_str()),
        accent(view),
    );
    let available = igGetContentRegionAvail();
    let line = igGetTextLineHeightWithSpacing();
    let footer = if view.details_open {
        c"[L + Up · Down] Scroll   [L + B] Back   [Minus] Close"
    } else if view.training_tab_focus {
        c"[L + Left · Right] Category   [L + Down] Open   [L + R + B] Details"
    } else {
        c"[L + D-pad] Navigate   [L + R + B] Details   [Minus] Close"
    };
    let footer_height = igCalcTextSize(
        footer.as_ptr(),
        std::ptr::null(),
        false,
        available.x.max(1.0),
    )
    .y;
    let height = (available.y - footer_height - 6.0 * scale).max(line);
    if view.details_open {
        lightweight::draw_details(view, height, display.y);
        section(footer, palette::muted());
        return;
    }
    let shown = igBeginChild_Str(
        c"##workspace".as_ptr(),
        ImVec2_c { x: 0.0, y: height },
        0 as _,
        (ImGuiWindowFlags_NoInputs
            | ImGuiWindowFlags_NoScrollbar
            | ImGuiWindowFlags_NoBackground
            | ImGuiWindowFlags_NoSavedSettings) as _,
    );
    if shown {
        let table = igBeginTable(
            c"##workspace_columns".as_ptr(),
            2,
            ImGuiTableFlags_BordersInnerV as _,
            ImVec2_c { x: 0.0, y: 0.0 },
            0.0,
        );
        if table {
            igTableNextColumn();
        }
        if view.training_tab_focus {
            draw_categories(view, scale);
        } else if view.training_categories_active
            && view.training_category == MenuSelection::LOGS_CATEGORY
        {
            draw_logs(view, scale);
        } else if view.focus.is_some() || view.values.is_empty() || view.mode != 0 {
            draw_recipe_body(view, display, scale);
        } else {
            draw_value_rows(view, scale);
        }
        if table {
            igTableNextColumn();
        }
        draw_inspector(view, height, scale, display.y);
        if table {
            igEndTable();
        }
    }
    igEndChild();
    section(footer, palette::muted());
}

unsafe fn draw_categories(view: &Snapshot, scale: f32) {
    let shown = igBeginChild_Str(
        c"##categories".as_ptr(),
        ImVec2_c {
            x: 0.0,
            y: (igGetContentRegionAvail().y - 3.0 * scale).max(1.0),
        },
        0 as _,
        (ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoBackground)
            as _,
    );
    if shown {
        for (index, label) in view.categories.iter().enumerate() {
            let selected = index == view.training_category as usize;
            let height = igCalcTextSize(
                label.as_ptr(),
                std::ptr::null(),
                false,
                igGetContentRegionAvail().x.max(1.0),
            )
            .y;
            tile(height, scale, accent(view), selected);
            section(
                label,
                if selected {
                    accent(view)
                } else {
                    palette::muted()
                },
            );
            if selected {
                igSetScrollHereY(0.5);
            }
        }
    }
    igEndChild();
}

unsafe fn draw_logs(view: &Snapshot, scale: f32) {
    let shown = igBeginChild_Str(
        c"##runtime_logs".as_ptr(),
        ImVec2_c {
            x: 0.0,
            y: (igGetContentRegionAvail().y - 3.0 * scale).max(1.0),
        },
        0 as _,
        (ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoBackground)
            as _,
    );
    if shown {
        if !crate::logging::with_runtime_logs(view.logs_offset, |line| card_text(line)) {
            card_text(c"No runtime logs available (or logger busy)");
        }
        igSetScrollHereY(1.0);
    }
    igEndChild();
}

unsafe fn draw_detail(detail: &view::Detail) {
    if let Some(label) = &detail.label {
        let width = igGetContentRegionAvail().x;
        let label_width = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, f32::MAX).x;
        let value_width =
            igCalcTextSize(detail.value.as_ptr(), std::ptr::null(), false, f32::MAX).x;
        section(
            label,
            if detail.control {
                palette::action()
            } else {
                palette::muted()
            },
        );
        if label_width + value_width + 6.0 <= width {
            igSameLine(0.0, 6.0);
        }
    }
    section(&detail.value, footer_tint(&detail.value));
}

/// Never trade legibility for fitting static reference text.
fn reference_font(display_height: f32) -> f32 {
    (12.0 * (display_height / 720.0)).max(8.0)
}

/// Controller focus owns the adjacent scrolling list. This reference region has
/// no independent input route; explicitly disclose overflow instead of shrinking.
unsafe fn draw_inspector(view: &Snapshot, height: f32, scale: f32, display_height: f32) {
    let size = reference_font(display_height);
    igPushFont(std::ptr::null_mut(), size);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c {
            x: 2.0 * scale,
            y: size * 0.12,
        },
    );
    let notice = c"[L + R + B] Read all context";
    let width = igGetContentRegionAvail().x.max(1.0);
    let notice_height =
        igCalcTextSize(notice.as_ptr(), std::ptr::null(), false, width).y + size * 0.24;
    let content_height = (height - notice_height).max(size);
    let shown = igBeginChild_Str(
        c"##reference".as_ptr(),
        ImVec2_c {
            x: 0.0,
            y: content_height,
        },
        0 as _,
        (ImGuiWindowFlags_NoInputs
            | ImGuiWindowFlags_NoScrollbar
            | ImGuiWindowFlags_NoBackground
            | ImGuiWindowFlags_NoSavedSettings) as _,
    );
    let mut overflow = false;
    if shown {
        section(
            if view.mode == 1 {
                c"RECIPE STUDIO"
            } else if view.mode == 2 {
                c"RECIPE LIBRARY"
            } else {
                c"CONTEXT"
            },
            accent(view),
        );
        if let Some(navigation) = &view.navigation {
            card_text(navigation);
        }
        if view.browsing_without_fighter {
            status_marker(c"Profile browsing · Playback disabled", palette::warning());
        }
        if !view.editing_allowed {
            section(c"Recipe editing requires Training", palette::muted());
        }
        if super::save::busy() {
            status_marker(c"Saving · Keep Smash open", palette::warning());
        }
        for detail in &view.details {
            draw_detail(detail);
        }
        if !view.controls.is_empty() {
            section(c"CONTROLS", accent(view));
            for detail in &view.controls {
                draw_detail(detail);
            }
        }
        overflow = igGetCursorPosY() > content_height;
        igSetScrollY(0.0);
    }
    igEndChild();
    if overflow {
        section(notice, palette::warning());
    }
    igPopStyleVar(1);
    igPopFont();
}

/// Selects a footer tint based on the cached line's status prefix.
fn footer_tint(line: &CStr) -> ImVec4_c {
    let bytes = line.to_bytes();
    if bytes.starts_with(b"Save failed")
        || bytes.starts_with(b"Appearance save failed")
        || bytes.starts_with(b"Cannot start appearance save")
    {
        palette::error()
    } else if bytes.starts_with(b"Saved") || bytes.starts_with(b"Appearance saved") {
        palette::success()
    } else if bytes.starts_with(b"Unsaved") || bytes.starts_with(b"Earlier appearance saved") {
        palette::warning()
    } else {
        palette::muted()
    }
}

/// Draws cached selectable rows and updates focus only when its identity changes.
unsafe fn draw_value_rows(view: &Snapshot, scale: f32) {
    let (start, end, focus) = view.row_window();
    if let Some(context) = view.row_context.get(focus) {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        card_text(context);
        igPopStyleColor(1);
    }
    if view.values.is_empty() {
        return;
    }
    let scroll_rows = view.mode == 0;
    let visible = !scroll_rows
        || igBeginChild_Str(
            c"##menu_values".as_ptr(),
            ImVec2_c {
                x: 0.0,
                y: (igGetContentRegionAvail().y - 3.0 * scale).max(1.0),
            },
            0 as _,
            (ImGuiWindowFlags_NoInputs
                | ImGuiWindowFlags_NoScrollbar
                | ImGuiWindowFlags_NoBackground
                | ImGuiWindowFlags_NoSavedSettings) as _,
        );
    if visible {
        // Editors retain the focused option; navigation shows neighboring options.
        for value in view.values[start..end]
            .iter()
            .filter(|v| view.mode == 0 || v.row == view.row)
        {
            if MenuSelection::page_link(value.row) {
                igSeparator();
            }
            let selected = value.row == view.row;
            let width = (igGetContentRegionAvail().x - 12.0 * scale).max(1.0);
            let label_height =
                igCalcTextSize(value.label.as_ptr(), std::ptr::null(), false, width).y;
            let value_height =
                igCalcTextSize(value.value.as_ptr(), std::ptr::null(), false, width).y;
            tile(
                label_height + value_height + 8.0 * scale,
                scale,
                accent(view),
                selected,
            );
            igPushID_Int(value.row as i32);
            igIndent(6.0 * scale);
            igPushTextWrapPos(0.0);
            igPushStyleColor_Vec4(
                ImGuiCol_Text as _,
                if selected {
                    let (r, g, b) = view.appearance.accent();
                    color(r, g, b, 1.0)
                } else {
                    palette::text()
                },
            );
            if let Some(enabled) = value.enabled {
                draw_toggle(&value.label, enabled);
            } else {
                card_text(&value.label);
                igIndent(12.0 * scale);
                igPushStyleColor_Vec4(
                    ImGuiCol_Text as _,
                    lightweight::value_tint(None, MenuSelection::page_link(value.row)),
                );
                card_text(&value.value);
                igPopStyleColor(1);
                igUnindent(12.0 * scale);
            }
            igPopStyleColor(1);
            igSpacing();
            igPopTextWrapPos();
            igUnindent(6.0 * scale);
            igPopID();
            if selected && scroll_rows {
                igSetScrollHereY(0.5);
            }
        }
    }
    if scroll_rows {
        igEndChild();
    }
}

/// Scroll follows controller focus, including the full height of wrapped widgets.
unsafe fn draw_recipe_body(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let size = reference_font(display.y);
    let notice = c"[L + R + B] Read complete form";
    let notice_height = if view.focus.is_none() {
        igPushFont(std::ptr::null_mut(), size);
        let height = igCalcTextSize(
            notice.as_ptr(),
            std::ptr::null(),
            false,
            igGetContentRegionAvail().x.max(1.0),
        )
        .y;
        igPopFont();
        height + 3.0 * scale
    } else {
        0.0
    };
    let height = (igGetContentRegionAvail().y - 3.0 * scale - notice_height).max(1.0);
    let mut overflow = false;
    let shown = igBeginChild_Str(
        c"##recipe_actions".as_ptr(),
        ImVec2_c { x: 0.0, y: height },
        0 as _,
        (ImGuiWindowFlags_NoInputs
            | ImGuiWindowFlags_NoScrollbar
            | ImGuiWindowFlags_NoBackground
            | ImGuiWindowFlags_NoSavedSettings) as _,
    );
    if shown {
        // These forms have no controller cursor. Keep their text readable; do
        // not imply that an inaccessible overflow can be scrolled with a mouse.
        let fitted = view.focus.is_none();
        if fitted {
            let size = reference_font(display.y);
            igPushFont(std::ptr::null_mut(), size);
            igPushStyleVar_Vec2(
                ImGuiStyleVar_ItemSpacing as _,
                ImVec2_c {
                    x: 2.0 * scale,
                    y: size * 0.12,
                },
            );
        }
        for (index, line) in view.body.iter().enumerate() {
            let focused = view.focus == Some(index);
            igPushID_Int(index as i32);
            igPushStyleColor_Vec4(
                ImGuiCol_Text as _,
                if focused {
                    accent(view)
                } else {
                    palette::text()
                },
            );
            if focused {
                tile(igGetTextLineHeightWithSpacing(), scale, accent(view), true);
            }
            match view.body_widgets.get(index) {
                Some(view::PanelWidget::Action { label }) => {
                    section(label, palette::action());
                    section(
                        if index == 9 {
                            c"[L + A] Restore"
                        } else {
                            c"[L + Y] Save"
                        },
                        palette::muted(),
                    );
                }
                Some(view::PanelWidget::Toggle { label, enabled }) => draw_toggle(label, *enabled),
                Some(view::PanelWidget::Meter {
                    label,
                    fraction,
                    value,
                }) => {
                    card_text(label);
                    igProgressBar(*fraction, ImVec2_c { x: -1.0, y: 0.0 }, value.as_ptr());
                }
                _ => {
                    if let Some(details) = view.body_details.get(index) {
                        for detail in details {
                            draw_detail(detail);
                        }
                    } else {
                        card_text(line);
                    }
                }
            }
            igPopStyleColor(1);
            if focused {
                igSetScrollHereY(0.5);
            }
            igSpacing();
            igPopID();
        }
        if fitted {
            overflow = igGetCursorPosY() > height;
            igSetScrollY(0.0);
            igPopStyleVar(1);
            igPopFont();
        }
    }
    igEndChild();
    if overflow {
        igPushFont(std::ptr::null_mut(), size);
        section(notice, palette::warning());
        igPopFont();
    }
}

/// Draws and expires a pending master-switch toast within the current display.
unsafe fn draw_master_toast(scale: f32, enabled: bool, display: ImVec2_c) {
    igSetNextWindowPos(
        ImVec2_c {
            x: display.x - 8.0 * scale,
            y: display.y - 6.0 * scale,
        },
        ImGuiCond_Always as _,
        ImVec2_c { x: 1.0, y: 1.0 },
    );
    igPushFont(std::ptr::null_mut(), 13.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 8.0 * scale);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c {
            x: 12.0 * scale,
            y: 8.0 * scale,
        },
    );
    igPushStyleColor_Vec4(ImGuiCol_WindowBg as _, palette::surface(0.96));
    igPushStyleColor_Vec4(
        ImGuiCol_Text as _,
        if enabled {
            palette::success()
        } else {
            palette::muted()
        },
    );
    if igBegin(
        c"##kirby_assist_master".as_ptr(),
        std::ptr::null_mut(),
        OVERLAY_FLAGS,
    ) {
        igTextUnformatted(
            if enabled {
                c"Kirby Assist: ON".as_ptr()
            } else {
                c"Kirby Assist: OFF".as_ptr()
            },
            std::ptr::null(),
        );
    }
    igEnd();
    igPopStyleColor(2);
    igPopStyleVar(2);
    igPopFont();
}
