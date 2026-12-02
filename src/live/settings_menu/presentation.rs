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
    lightweight::design::surface(height, scale, tint, selected);
}

#[derive(Clone, Copy)]
pub(super) enum MenuIcon {
    Grid,
    Controller,
    Assist,
    Recipe,
    Settings,
    Network,
    Logs,
    Appearance,
    Save,
    Back,
    Play,
    Edit,
    Reset,
    Info,
}

unsafe fn draw_icon(icon: MenuIcon, scale: f32, tint: ImVec4_c) {
    let p = igGetCursorScreenPos();
    let size = igGetTextLineHeight() * 0.85;
    let stroke = scale.max(size * 0.09);
    let draw = igGetWindowDrawList();
    let packed = igGetColorU32_Vec4(tint);
    let bar = |x: f32, y: f32, w: f32, h: f32| {
        let a = ImVec2_c { x: p.x + x * size, y: p.y + y * size };
        ImDrawList_AddRectFilled(draw, a,
            ImVec2_c { x: a.x + (w * size).max(stroke), y: a.y + (h * size).max(stroke) },
            packed, stroke * 0.5, 0 as _);
    };
    let dot = |x: f32, y: f32, radius: f32| {
        ImDrawList_AddCircleFilled(draw,
            ImVec2_c { x: p.x + x * size, y: p.y + y * size },
            radius * size, packed, 16);
    };
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        let steps = (((x2 - x1).hypot(y2 - y1) * size / stroke) * 2.0).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            dot(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, stroke / size * 0.5);
        }
    };
    match icon {
        MenuIcon::Grid => {
            for x in [0.1, 0.6] { for y in [0.1, 0.6] { bar(x, y, 0.3, 0.3); } }
        }
        MenuIcon::Controller => {
            bar(0.05, 0.25, 0.9, 0.5);
            let cutout = igGetColorU32_Vec4(palette::surface(1.0));
            ImDrawList_AddRectFilled(draw,
                ImVec2_c { x: p.x + size * 0.13, y: p.y + size * 0.33 },
                ImVec2_c { x: p.x + size * 0.87, y: p.y + size * 0.67 }, cutout, stroke, 0 as _);
            bar(0.2, 0.46, 0.25, 0.0); bar(0.28, 0.38, 0.0, 0.25);
            dot(0.68, 0.44, 0.06); dot(0.8, 0.56, 0.06);
        }
        MenuIcon::Assist => {
            bar(0.15, 0.15, 0.7, 0.0); bar(0.15, 0.15, 0.0, 0.45);
            bar(0.78, 0.15, 0.0, 0.45);             line(0.15, 0.6, 0.5, 0.9); line(0.85, 0.6, 0.5, 0.9);
        }
        MenuIcon::Settings | MenuIcon::Appearance => {
            for (y, x) in [(0.15, 0.3), (0.45, 0.65), (0.75, 0.4)] {
                bar(0.1, y, 0.8, 0.0); dot(x, y + 0.04, 0.11);
            }
        }
        MenuIcon::Network => {
            bar(0.45, 0.2, 0.0, 0.4); bar(0.15, 0.55, 0.7, 0.0);
            for (x, y) in [(0.5, 0.15), (0.15, 0.75), (0.85, 0.75)] { dot(x, y, 0.13); }
        }
        MenuIcon::Back => {
            line(0.15, 0.5, 0.85, 0.5);
            line(0.15, 0.5, 0.45, 0.2); line(0.15, 0.5, 0.45, 0.8);
        }
        MenuIcon::Play => {
            line(0.2, 0.15, 0.2, 0.85); line(0.2, 0.15, 0.85, 0.5);
            line(0.85, 0.5, 0.2, 0.85);
        }
        MenuIcon::Info => {
            dot(0.5, 0.2, 0.08); bar(0.46, 0.4, 0.0, 0.45); bar(0.3, 0.8, 0.4, 0.0);
        }
        MenuIcon::Edit => {
            line(0.2, 0.75, 0.75, 0.2); line(0.3, 0.8, 0.85, 0.25);
            line(0.2, 0.75, 0.3, 0.8); bar(0.15, 0.9, 0.7, 0.0);
        }
        MenuIcon::Reset => {
            bar(0.2, 0.15, 0.65, 0.0); bar(0.78, 0.15, 0.0, 0.65);
            bar(0.2, 0.75, 0.65, 0.0); bar(0.15, 0.55, 0.0, 0.25);
            bar(0.1, 0.05, 0.0, 0.3); bar(0.1, 0.3, 0.25, 0.0);
        }
        MenuIcon::Recipe | MenuIcon::Logs | MenuIcon::Save => {
            bar(0.1, 0.1, 0.0, 0.8); bar(0.1, 0.1, 0.8, 0.0);
            bar(0.82, 0.1, 0.0, 0.8); bar(0.1, 0.82, 0.8, 0.0);
            if matches!(icon, MenuIcon::Save) {
                bar(0.3, 0.15, 0.35, 0.2); bar(0.3, 0.6, 0.35, 0.15);
            } else {
                for y in [0.3, 0.5, 0.7] { bar(0.3, y, 0.4, 0.0); }
            }
        }
    }
}

fn category_icon(index: usize) -> MenuIcon {
    match index {
        0 => MenuIcon::Grid,
        1 => MenuIcon::Controller,
        2 => MenuIcon::Recipe,
        3 => MenuIcon::Assist,
        4 => MenuIcon::Settings,
        5 => MenuIcon::Network,
        6 => MenuIcon::Appearance,
        _ => MenuIcon::Logs,
    }
}

fn action_icon(label: &CStr) -> MenuIcon {
    let text = label.to_bytes();
    if text.windows(4).any(|part| part == b"Save") {
        MenuIcon::Save
    } else if text.windows(4).any(|part| part == b"Back") || text.windows(6).any(|part| part == b"Return") {
        MenuIcon::Back
    } else if text.windows(4).any(|part| part == b"Test") || text.windows(6).any(|part| part == b"Record") {
        MenuIcon::Play
    } else if text.windows(7).any(|part| part == b"Restore") {
        MenuIcon::Reset
    } else if text.windows(7).any(|part| part == b"Details") {
        MenuIcon::Info
    } else {
        MenuIcon::Edit
    }
}

pub(super) unsafe fn icon_label(label: &CStr, icon: MenuIcon, scale: f32, tint: ImVec4_c) {
    draw_icon(icon, scale, tint);
    let inset = igGetTextLineHeightWithSpacing() * 0.9;
    igIndent(inset);
    section(label, tint);
    igUnindent(inset);
}

unsafe fn section(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    card_text(label);
    igPopStyleColor(1);
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, _scale: f32) {
    // Preserve the selected font size; bound the workspace and scroll its content.
    let scale = view.appearance.ui_scale(display.y);
    let gap = 8.0 * scale;
    let [mut width, mut height] = view.appearance.panel_size(display.x, display.y);
    width = width.min(display.x * 0.90);
    height = (height * 1.15).min(display.y * 0.90);
    let logs = view.training_categories_active && view.training_category == MenuSelection::LOGS_CATEGORY
        && !view.training_tab_focus && !view.details_open && view.mode != 5;
    let text_size = view.appearance.font_size(display.y);
    if logs {
        width = (text_size * 44.0 + 12.0 * scale).min(display.x * 0.85);
    } else if !view.details_open {
        width = width.min(text_size * 20.0 + 12.0 * scale);
    }
    if view.training_tab_focus && !view.details_open {
        let text = text_size;
        width = width.min((text * 18.0 + 24.0 * scale).min(display.x * 0.85));
    }
    if view.details_open {
        width = (width * 1.35).min(display.x * 0.90);
        height = (height * 1.25).min(display.y * 0.90);
    }
    igPushFont(std::ptr::null_mut(), text_size);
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
            x: 6.0 * scale,
            y: 4.0 * scale,
        },
    );
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c {
            x: gap,
            y: 2.0 * scale,
        },
    );
    igPushStyleVar_Vec2(
        ImGuiStyleVar_FramePadding as _,
        ImVec2_c { x: 4.0 * scale, y: 2.0 * scale },
    );
    lightweight::design::push_theme(accent(view), scale);
    if logs {
        height = display.y * 0.58;
    }
    if !logs && !view.details_open && !view.training_tab_focus {
        let content_width = (width - 12.0 * scale).max(1.0);
        let line = igGetTextLineHeightWithSpacing();
        let content = {
            let (start, end, _) = view.row_window();
            let rows = view.values[start..end].iter().filter(|value| view.mode == 0 || value.row == view.row)
                .map(|value| value_row_height(value, (content_width - 8.0 * scale).max(1.0), scale) + 2.0 * scale).sum::<f32>();
            let body = view.body.iter().enumerate().map(|(index, text)| {
                let width = (content_width - line).max(1.0);
                match view.body_widgets.get(index) {
                    Some(view::PanelWidget::Choice { label, value }) => lightweight::design::choice_height(label, value, width, scale) + 2.0 * scale,
                    Some(view::PanelWidget::Field { label, value }) => lightweight::design::field_height(label, value, width, scale) + 2.0 * scale,
                    Some(view::PanelWidget::Toggle { label, .. }) => toggle_height(label, width) + 2.0 * scale,
                    Some(view::PanelWidget::Meter { label, value, .. }) => lightweight::design::meter_height(label, value, width) + 2.0 * scale,
                    Some(view::PanelWidget::Action { label }) => lightweight::design::button_height(label, width, scale) + 2.0 * scale,
                    _ => igCalcTextSize(text.as_ptr(), std::ptr::null(), false, width).y + 2.0 * scale,
                }
            }).sum::<f32>();
            rows + body + if view.row.slot().is_some() && !view.body.is_empty() { line * 3.0 } else { 0.0 }
        };
        let chrome = line * 6.0 + 24.0 * scale;
        height = height.min(content + chrome).max((line * 8.0 + 20.0 * scale).min(display.y * 0.85));
    }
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
    lightweight::design::pop_theme();
    igPopStyleVar(5);
    igPopStyleColor(7);
    igPopFont();
}

unsafe fn toggle_height(label: &CStr, width: f32) -> f32 {
    lightweight::design::toggle_height(label, width)
}

unsafe fn value_row_height(value: &view::SavedChoice, width: f32, scale: f32) -> f32 {
    if value.enabled.is_some() {
        return toggle_height(&value.label, width);
    }
    lightweight::design::choice_height(&value.label, &value.value, width, scale)
}

unsafe fn draw_toggle(label: &CStr, enabled: bool) {
    lightweight::design::toggle(label, enabled);
}

unsafe fn status_marker(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igBullet();
    igSameLine(0.0, 4.0);
    card_text(label);
    igPopStyleColor(1);
}

/// The compact heading and navigation leave the controller-focused list room to scroll.
unsafe fn draw_card_contents(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let current = view.categories.get(view.training_category as usize);
    let header_start = igGetCursorScreenPos();
    let header_width = igGetContentRegionAvail().x.max(1.0);
    ImDrawList_AddRectFilled(igGetWindowDrawList(), header_start,
        ImVec2_c { x: header_start.x + header_width, y: header_start.y + 2.0 * scale },
        igGetColorU32_Vec4(accent(view)), 1.0, 0 as _);
    icon_label(
        if view.training_tab_focus { c"CATEGORIES" }
            else if view.mode == 5 { c"MENU ACTIONS" }
            else { current.map_or(c"KIRBY ASSIST", |label| label.as_c_str()) },
        if view.training_tab_focus { MenuIcon::Grid }
            else if view.mode == 5 { MenuIcon::Edit }
            else { category_icon(view.training_category as usize) },
        scale,
        accent(view),
    );
    if !view.training_tab_focus {
    let nav_x = igGetCursorPosX();
    let nav_y = igGetCursorPosY();
    let nav_width = igGetContentRegionAvail().x.max(1.0) / 3.0;
    let mut nav_end = nav_y;
    for (index, label) in [c"Back", c"Categories", c"Actions"].iter().enumerate() {
        igSetCursorPosX(nav_x + index as f32 * nav_width);
        igSetCursorPosY(nav_y);
        let selected = view.navigation_focus == Some(index);
        let height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false,
            (nav_width - 8.0 * scale).max(1.0)).y;
        if selected {
            let p = igGetCursorScreenPos();
            ImDrawList_AddRectFilled(igGetWindowDrawList(), p,
                ImVec2_c { x: p.x + nav_width - 4.0 * scale, y: p.y + height },
                igGetColorU32_Vec4(color(accent(view).x, accent(view).y, accent(view).z, 0.18)),
                3.0 * scale, 0 as _);
        }
        igPushTextWrapPos(nav_x + (index + 1) as f32 * nav_width - 8.0 * scale);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, if selected { accent(view) } else { palette::muted() });
        igTextUnformatted(label.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        igPopTextWrapPos();
        nav_end = nav_end.max(igGetCursorPosY());
    }
    igSetCursorPosX(nav_x);
    igSetCursorPosY(nav_end);
    igDummy(ImVec2_c { x: 0.0, y: 0.0 });
    }
    let line = igGetTextLineHeightWithSpacing();
    let available = igGetContentRegionAvail();
    let footer = if view.navigation_focus.is_some() {
        c"Hold L | Left/Right Button | Down Return | R3 Activate"
    } else if view.details_open {
        c"L+D-pad Scroll | L+R3 Back"
    } else if view.training_categories_active && view.training_category == MenuSelection::LOGS_CATEGORY && !view.training_tab_focus {
        c"L+R3: Logs | L+Left: Navigation"
    } else if view.training_tab_focus {
        c"Hold L | Up/Down Category | R3 Open | - Close"
    } else if view.mode == 5 {
        c"Hold L | Up/Down Choose | R3 Run | - Close"
    } else {
        c"Hold L: D-pad Move/Adjust | R3 Open | - Close\nUp at first row: Navigation"
    };
    let footer_height = igCalcTextSize(
        footer.as_ptr(),
        std::ptr::null(),
        false,
        available.x.max(1.0),
    )
    .y;
    let status = view.status.as_ref();
    let status_height = status.map_or(0.0, |status| {
        igCalcTextSize(
            status.as_ptr(), std::ptr::null(), false,
            (available.x - igGetTextLineHeightWithSpacing() * 0.9).max(1.0),
        ).y + 2.0 * scale
    });
    let logs = view.training_categories_active && view.training_category == MenuSelection::LOGS_CATEGORY
        && !view.training_tab_focus && view.mode != 5;
    let help = view.contextual_help.as_ref().filter(|_| !view.details_open && !logs && available.y > line * 12.0);
    let help_height = help.map_or(0.0, |help| {
        igCalcTextSize(help.as_ptr(), std::ptr::null(), false, available.x.max(1.0)).y + 4.0 * scale
    });
    let help = help.filter(|_| help_height < available.y * 0.25);
    let help_height = if help.is_some() { help_height } else { 0.0 };
    let height = (available.y - footer_height - status_height - help_height - 8.0 * scale).max(line);
    if view.details_open {
        lightweight::draw_details(view, height, display.y);
        if let Some(status) = status {
            icon_label(status, MenuIcon::Save, scale, footer_tint(status));
        }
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
        let wide = view.appearance.show_help && !view.training_tab_focus && !logs
            && igGetContentRegionAvail().x >= 640.0 * scale
            && igGetContentRegionAvail().y >= line * 8.0;
        let columns = wide && igBeginTable(c"##studio_layout".as_ptr(), 2,
            (ImGuiTableFlags_BordersInnerV | ImGuiTableFlags_SizingStretchProp) as _, ImVec2_c { x: 0.0, y: 0.0 }, 0.0);
        if columns {
            igTableSetupColumn(c"Content".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 3.0, 0);
            igTableSetupColumn(c"Context".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 2.0, 0);
            igTableNextColumn();
        }
        if !view.diagnostics.is_empty() {
            icon_label(c"DIAGNOSTICS", MenuIcon::Info, scale, accent(view));
            for diagnostic in &view.diagnostics {
                let height = igCalcTextSize(diagnostic.as_ptr(), std::ptr::null(), false,
                    igGetContentRegionAvail().x.max(1.0)).y;
                tile(height, scale, palette::muted(), false);
                section(diagnostic, palette::muted());
            }
        }
        if view.training_tab_focus {
            draw_categories(view, scale);
        } else if logs {
            draw_logs(view, scale, display.y);
        } else if view.focus.is_some() || view.values.is_empty() || view.mode != 0
            || view.row.slot().is_some() && !view.body.is_empty()
        {
            if view.mode == 0 && view.row.slot().is_some() && igGetContentRegionAvail().y >= line * 8.0 {
                let shown = igBeginChild_Str(
                    c"##preview_choices".as_ptr(),
                    ImVec2_c {
                        x: 0.0,
                        y: {
                            let available = igGetContentRegionAvail();
                            let (start, end, _) = view.row_window();
                            let rows: f32 = view.values[start..end].iter().map(|value| {
                                value_row_height(value, (available.x - 8.0 * scale).max(1.0), scale)
                                    + 2.0 * scale
                            }).sum();
                            rows.max(line).min(available.y * 0.35)
                        },
                    },
                    0 as _,
                    (ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoBackground) as _,
                );
                if shown {
                    draw_value_rows(view, scale);
                }
                igEndChild();
                igSeparator();
                section(c"SEQUENCE PREVIEW", palette::muted());
            }
            draw_timing_preview(view, scale);
            draw_recipe_body(view, display, scale);
        } else {
            draw_value_rows(view, scale);
        }
        if columns {
            igTableNextColumn();
            draw_inspector(view, height - 4.0 * scale, scale, display.y);
            igEndTable();
        }
    }
    igEndChild();
    if let Some(help) = help {
        section(help, palette::muted());
    }
    if let Some(status) = status {
        icon_label(status, MenuIcon::Save, scale, footer_tint(status));
    }
    section(footer, palette::muted());
}

unsafe fn draw_timing_preview(view: &Snapshot, scale: f32) {
    let Some(label) = &view.timing_label else { return; };
    section(label, palette::muted());
    let p = igGetCursorScreenPos();
    let width = igGetContentRegionAvail().x.max(1.0);
    let height = 5.0 * scale;
    // Variable checks and zero-frame actions need a visible marker, not a fake duration.
    let total: f32 = view.timing.iter().map(|(frames, _)| (*frames).max(1) as f32).sum();
    let mut offset = 0.0;
    for (index, (frames, variable)) in view.timing.iter().enumerate() {
        let segment = (*frames).max(1) as f32 / total * width;
        let tint = if *variable { palette::warning() }
            else if index == 0 { palette::muted() }
            else { accent(view) };
        ImDrawList_AddRectFilled(igGetWindowDrawList(),
            ImVec2_c { x: p.x + offset, y: p.y },
            ImVec2_c { x: p.x + offset + segment, y: p.y + height },
            igGetColorU32_Vec4(tint), 1.0 * scale, 0 as _);
        offset += segment;
    }
    igDummy(ImVec2_c { x: width, y: height + 3.0 * scale });
}

unsafe fn keep_focus_visible(start: f32) {
    let end = igGetCursorPosY();
    let start = end - (igGetCursorScreenPos().y - start).max(0.0);
    let top = igGetScrollY() + 4.0;
    let viewport = (igGetWindowHeight() - 8.0).max(1.0);
    if start < top || end - start > viewport {
        igSetScrollY((start - 4.0).max(0.0));
    } else if end > top + viewport {
        igSetScrollY((end - viewport - 4.0).max(0.0));
    }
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
        let columns = 1;
        let grid = igBeginTable(c"##category_grid".as_ptr(), columns, ImGuiTableFlags_SizingStretchSame as _, ImVec2_c { x: 0.0, y: 0.0 }, 0.0);
        if grid {
        for (index, label) in view.categories.iter().enumerate() {
            if index % columns as usize == 0 { igTableNextRow(0 as _, 0.0); }
            igTableNextColumn();
            let selected = index == view.training_category as usize && view.navigation_focus.is_none();
            let row_start = igGetCursorScreenPos().y;
            let height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false,
                (igGetContentRegionAvail().x - igGetTextLineHeightWithSpacing()).max(1.0)).y;
            tile(height, scale, accent(view), selected);
            icon_label(label, category_icon(index), scale,
                if selected { accent(view) } else { palette::text() });
            if selected {
                keep_focus_visible(row_start);
            }
            igSpacing();
        }
        igEndTable();
        }
    }
    igEndChild();
}

fn menu_owner_label(owner: Option<kirby_assist_core::action_owner::Owner>) -> &'static std::ffi::CStr {
    use kirby_assist_core::action_owner::Owner;
    match owner {
        None => c"None / physical input",
        Some(Owner::Safety) => c"Tech / mash / SDI / DI",
        Some(Owner::OptionRead) => c"Configured punish",
        Some(Owner::Ledge) => c"Ledge",
        Some(Owner::RollRead) => c"Roll / shield pressure",
        Some(Owner::Trip) => c"Trip follow-up",
        Some(Owner::Fair) => c"Fair follow-up",
        Some(Owner::Trump) => c"Ledge trump",
        Some(Owner::Defense) => c"Defense",
        Some(Owner::Turbo) => c"Turbo",
        Some(Owner::Posture) => c"Crouch / tilt facing",
        Some(Owner::OutOfShield) => c"Out of shield",
        Some(Owner::GrabDodge) => c"Grab dodge",
        Some(Owner::Reflect) => c"Reflect / absorb",
        Some(Owner::Counter) => c"Counter",
        Some(Owner::Spacing) => c"Spacing",
    }
}

unsafe fn draw_logs(view: &Snapshot, scale: f32, display_height: f32) {
    igPushFont(std::ptr::null_mut(), view.appearance.font_size(display_height));
    let shown = igBeginChild_Str(c"##menu_indicators".as_ptr(),
        ImVec2_c { x: 0.0, y: (igGetContentRegionAvail().y - 2.0 * scale).max(1.0) }, 0 as _,
        (ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoBackground) as _);
    if shown {
    icon_label(
        if view.logging_paused { c"In-game logs: OFF | L + R3 to enable" }
        else { c"In-game logs: ON | L + R3 to disable" },
        MenuIcon::Logs,
        scale,
        if view.logging_paused { palette::muted() } else { palette::success() },
    );
    if let Some(page) = kirby_assist_core::menu_logs::page() {
        if page.enabled {
            let current = page.current;
            section(if current.assistance_enabled { c"Assistance: enabled" } else { c"Assistance: off / no sample" }, palette::muted());
            section(if current.available { c"Runtime: available" } else { c"Runtime: waiting for fighter" }, palette::muted());
            section(c"Selected input owner", palette::muted());
            section(menu_owner_label(current.selected), palette::text());
            if current.recipe[0] != 0 {
                if let Ok(label) = std::ffi::CStr::from_bytes_until_nul(&current.recipe) {
                    section(c"Recipe (bounded label)", palette::muted());
                    section(label, palette::text());
                }
            }
            section(if current.delivered { c"Mapped input: observed (not move/hit confirmation)" }
                else { c"Mapped input: not confirmed" }, palette::muted());
            for (mask, label) in [(1, c"Tech guard"), (2, c"Mash"), (4, c"SDI"), (8, c"DI")] {
                if current.safety & mask != 0 { section(label, palette::success()); }
            }
            section(if current.proposed != 0 { c"Assist proposals: present (not enabled settings)" }
                else { c"Assist proposals: none" }, palette::muted());
            section(c"Last four transitions | newest first", palette::muted());
            for event in page.transitions.into_iter().flatten().skip(view.logs_offset.min(3)) {
                section(if event.available { menu_owner_label(event.selected) } else { c"Runtime unavailable" }, palette::text());
            }
        } else {
            section(c"No menu capture or retained events", palette::muted());
        }
    } else {
        section(c"Indicators busy; retry next frame", palette::muted());
    }
    }
    igEndChild();
    igPopFont();
}

unsafe fn draw_detail(detail: &view::Detail) {
    let table = detail.label.is_some() && !detail.control
        && igGetContentRegionAvail().x >= igGetTextLineHeightWithSpacing() * 24.0
        && igBeginTable(c"##property".as_ptr(), 2, (ImGuiTableFlags_RowBg | ImGuiTableFlags_SizingStretchProp) as _,
            ImVec2_c { x: 0.0, y: 0.0 }, 0.0);
    if table {
        igTableSetupColumn(c"Label".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 2.0, 0);
        igTableSetupColumn(c"Value".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 3.0, 0);
        igTableNextColumn();
        section(detail.label.as_ref().unwrap(), palette::muted());
        igTableNextColumn();
        section(&detail.value, footer_tint(&detail.value));
        igEndTable();
        return;
    }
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
    let tint = footer_tint(&detail.value);
    if detail.label.is_some() && !detail.control {
        let p = igGetCursorScreenPos();
        let width = igGetContentRegionAvail().x.max(1.0);
        let size = igCalcTextSize(detail.value.as_ptr(), std::ptr::null(), false, width);
        ImDrawList_AddRectFilled(
            igGetWindowDrawList(), p,
            ImVec2_c { x: p.x + size.x.min(width), y: p.y + size.y },
            igGetColorU32_Vec4(color(0.03, 0.05, 0.09, 0.45)), 4.0, 0 as _,
        );
        section(&detail.value, if detail.value.to_bytes().starts_with(b"Saved")
            || detail.value.to_bytes().starts_with(b"Unsaved")
            || detail.value.to_bytes().starts_with(b"Save failed") { tint } else { palette::value() });
    } else {
        section(&detail.value, tint);
    }
}

/// Never trade legibility for fitting static reference text.
pub(super) fn reference_font(display_height: f32) -> f32 {
    (12.0 * (display_height / 720.0)).max(8.0)
}

/// Controller focus owns the adjacent scrolling list. This reference region has
/// no independent input route; explicitly disclose overflow instead of shrinking.
unsafe fn draw_inspector(view: &Snapshot, height: f32, scale: f32, display_height: f32) {
    let size = view.appearance.font_size(display_height);
    igPushFont(std::ptr::null_mut(), size);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c {
            x: 2.0 * scale,
            y: size * 0.12,
        },
    );
    let notice = c"L+R3: Actions > Details";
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
pub(super) fn footer_tint(line: &CStr) -> ImVec4_c {
    let bytes = line.to_bytes();
    if bytes.starts_with(b"Save failed")
        || bytes.starts_with(b"Appearance save failed")
        || bytes.starts_with(b"Cannot start appearance save")
    {
        palette::error()
    } else if bytes.starts_with(b"Saved") || bytes.starts_with(b"Appearance saved") {
        palette::success()
    } else if bytes.starts_with(b"Unsaved") || bytes.starts_with(b"Earlier appearance saved")
        || bytes.starts_with(b"Saving") || bytes.windows(4).any(|part| part == b"busy")
        || bytes.windows(7).any(|part| part == b"pending") {
        palette::warning()
    } else {
        palette::muted()
    }
}

/// Draws cached selectable rows and updates focus only when its identity changes.
unsafe fn draw_value_rows(view: &Snapshot, scale: f32) {
    let (start, end, _) = view.row_window();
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
            let selected = value.row == view.row && view.navigation_focus.is_none()
                && view.focus.is_none() && !view.training_tab_focus && view.mode == 0;
            let row_start = igGetCursorScreenPos().y;
            igPushID_Int(value.row as i32);
            lightweight::design::choice(
                &value.label, &value.value, value.enabled,
                MenuSelection::page_link(value.row), selected, scale, accent(view),
            );
            igPopID();
            if selected && scroll_rows {
                keep_focus_visible(row_start);
            }
        }
    }
    if scroll_rows {
        igEndChild();
    }
}

/// Scroll follows controller focus, including the full height of wrapped widgets.
unsafe fn draw_recipe_body(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let size = view.appearance.font_size(display.y);
    let notice = c"L+R3: Actions > Details";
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
            let focused = view.focus == Some(index) && view.navigation_focus.is_none();
            let row_start = igGetCursorScreenPos().y;
            igPushID_Int(index as i32);
            igPushStyleColor_Vec4(
                ImGuiCol_Text as _,
                if focused {
                    accent(view)
                } else {
                    palette::text()
                },
            );
            let action = view.mode == 5 || matches!(view.body_widgets.get(index), Some(view::PanelWidget::Action { .. }));
            let inset = if action { igGetTextLineHeightWithSpacing() * 0.9 } else { 0.0 };
            let width = (igGetContentRegionAvail().x - inset).max(1.0);
            let inline = igCalcTextSize(line.as_ptr(), std::ptr::null(), false, f32::MAX).x <= width;
            let mut row_height = igCalcTextSize(line.as_ptr(), std::ptr::null(), false, width).y;
            if !inline {
                if let Some(details) = view.body_details.get(index) {
                    row_height = details.iter().map(|detail| {
                        let value = igCalcTextSize(detail.value.as_ptr(), std::ptr::null(), false, width);
                        detail.label.as_ref().map_or(value.y, |label| {
                            let label = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width);
                            if label.x + value.x + 6.0 <= width {
                                label.y.max(value.y)
                            } else {
                                label.y + value.y + 2.0 * scale
                            }
                        }) + 2.0 * scale
                    }).sum();
                }
            }
            match view.body_widgets.get(index) {
                Some(view::PanelWidget::Choice { label, value }) => {
                    row_height = lightweight::design::choice_height(label, value, width, scale);
                }
                Some(view::PanelWidget::Field { label, value }) => {
                    row_height = lightweight::design::field_height(label, value, width, scale);
                }
                Some(view::PanelWidget::Action { label }) => {
                    row_height = lightweight::design::button_height(label, width, scale);
                }
                Some(view::PanelWidget::Toggle { label, .. }) => {
                    row_height = toggle_height(label, width);
                }
                Some(view::PanelWidget::Meter { label, value, .. }) => {
                    row_height = lightweight::design::meter_height(label, value, width);
                }
                _ => {},
            }
            if !matches!(view.body_widgets.get(index), Some(view::PanelWidget::Choice { .. })) {
                tile(row_height, scale, if action { palette::action() } else { accent(view) }, focused);
            }
            if action {
                draw_icon(action_icon(line), scale, if focused { accent(view) } else { palette::action() });
                igIndent(inset);
            }
            match view.body_widgets.get(index) {
                Some(view::PanelWidget::Choice { label, value }) => {
                    lightweight::design::choice(label, value, None, false, focused, scale, accent(view));
                }
                Some(view::PanelWidget::Action { label }) => {
                    lightweight::design::button(label, focused, scale, palette::action());
                }
                Some(view::PanelWidget::Field { label, value }) => {
                    lightweight::design::field(label, value, scale);
                }
                Some(view::PanelWidget::Toggle { label, enabled }) => draw_toggle(label, *enabled),
                Some(view::PanelWidget::Meter {
                    label,
                    fraction,
                    value,
                }) => {
                    lightweight::design::meter(label, value, *fraction, accent(view));
                }
                _ => {
                    if let Some(details) = view.body_details.get(index) {
                        let width = igGetContentRegionAvail().x.max(1.0);
                        let inline = igCalcTextSize(line.as_ptr(), std::ptr::null(), false, f32::MAX).x <= width;
                        for (part, detail) in details.iter().enumerate() {
                            if inline && part > 0 {
                                igSameLine(0.0, 6.0 * scale);
                            }
                            draw_detail(detail);
                        }
                    } else {
                        card_text(line);
                    }
                }
            }
            if action {
                igUnindent(inset);
            }
            igPopStyleColor(1);
            if focused {
                keep_focus_visible(row_start);
            }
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
    lightweight::design::push_theme(palette::success(), scale);
    if igBegin(
        c"##kirby_assist_master".as_ptr(),
        std::ptr::null_mut(),
        OVERLAY_FLAGS,
    ) {
        card_text(if enabled { c"Kirby Assist ON" } else { c"Kirby Assist OFF" });
    }
    igEnd();
    lightweight::design::pop_theme();
    igPopStyleColor(2);
    igPopStyleVar(2);
    igPopFont();
}
