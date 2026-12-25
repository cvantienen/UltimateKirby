#[cfg_attr(test, allow(unused_imports))]
use super::*;

unsafe fn measure_text(text: &CStr, width: f32) -> ImVec2_c {
    igCalcTextSize(text.as_ptr(), std::ptr::null(), false, width)
}

unsafe fn push_style_spacing(slot: i32, x: f32, y: f32) {
    igPushStyleVar_Vec2(slot as _, ImVec2_c { x, y });
}

unsafe fn begin_child(label: &CStr, size: ImVec2_c, no_saved_settings: bool) -> bool {
    let mut flags = ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoBackground;
    if no_saved_settings {
        flags |= ImGuiWindowFlags_NoSavedSettings;
    }
    igBeginChild_Str(label.as_ptr(), size, 0 as _, flags as _)
}

#[derive(Clone, Copy)]
pub(super) enum MenuIcon {
    Grid,
    Grab,
    Shield,
    Tilt,
    Spacing,
    Movement,
    Controller,
    Recipe,
    Settings,
    Tcp,
    Appearance,
    Save,
    Back,
    Play,
    Edit,
    Reset,
}

unsafe fn draw_icon(icon: MenuIcon, scale: f32, tint: ImVec4_c) {
    let p = igGetCursorScreenPos();
    let size = igGetTextLineHeight() * 0.85;
    let stroke = scale.max(size * 0.09);
    let draw = igGetWindowDrawList();
    let packed = igGetColorU32_Vec4(tint);
    let bar = |x: f32, y: f32, w: f32, h: f32| {
        let a = ImVec2_c { x: p.x + x * size, y: p.y + y * size };
        ImDrawList_AddRectFilled(
            draw,
            a,
            ImVec2_c { x: a.x + (w * size).max(stroke), y: a.y + (h * size).max(stroke) },
            packed,
            stroke * 0.5,
            0 as _,
        );
    };
    let dot = |x: f32, y: f32, radius: f32| {
        ImDrawList_AddCircleFilled(
            draw,
            ImVec2_c { x: p.x + x * size, y: p.y + y * size },
            radius * size,
            packed,
            16,
        );
    };
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        let steps = (((x2 - x1).hypot(y2 - y1) * size / stroke) * 2.0).ceil().max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            dot(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, stroke / size * 0.5);
        }
    };
    match icon {
        MenuIcon::Grab => {
            for x in [0.2, 0.4, 0.6, 0.8] { bar(x, 0.12, 0.12, 0.5); }
            bar(0.2, 0.48, 0.72, 0.35);
            bar(0.04, 0.36, 0.13, 0.32);
        }
        MenuIcon::Shield => {
            bar(0.15, 0.12, 0.7, 0.45);
            bar(0.25, 0.57, 0.5, 0.16);
            bar(0.4, 0.73, 0.2, 0.15);
        }
        MenuIcon::Tilt => {
            line(0.12, 0.8, 0.82, 0.15);
            bar(0.48, 0.1, 0.4, 0.1);
            bar(0.78, 0.1, 0.1, 0.4);
        }
        MenuIcon::Spacing => {
            for x in [0.08, 0.82] { bar(x, 0.2, 0.1, 0.6); }
            bar(0.23, 0.45, 0.54, 0.1);
        }
        MenuIcon::Movement => {
            for x in [0.08, 0.47] {
                line(x, 0.16, x + 0.36, 0.5);
                line(x, 0.84, x + 0.36, 0.5);
            }
        }
        MenuIcon::Grid => {
            for x in [0.1, 0.6] {
                for y in [0.1, 0.6] {
                    bar(x, y, 0.3, 0.3);
                }
            }
        }
        MenuIcon::Controller => {
            bar(0.05, 0.25, 0.9, 0.5);
            let cutout = igGetColorU32_Vec4(palette::surface(1.0));
            ImDrawList_AddRectFilled(
                draw,
                ImVec2_c { x: p.x + size * 0.13, y: p.y + size * 0.33 },
                ImVec2_c { x: p.x + size * 0.87, y: p.y + size * 0.67 },
                cutout,
                stroke,
                0 as _,
            );
            bar(0.2, 0.46, 0.25, 0.0);
            bar(0.28, 0.38, 0.0, 0.25);
            dot(0.68, 0.44, 0.06);
            dot(0.8, 0.56, 0.06);
        }
        MenuIcon::Appearance => {
            for (x, y, r) in [(0.28, 0.32, 0.19), (0.71, 0.32, 0.19), (0.5, 0.72, 0.19)] {
                dot(x, y, r);
            }
        }
        MenuIcon::Settings => {
            for (y, x) in [(0.15, 0.3), (0.45, 0.65), (0.75, 0.4)] {
                bar(0.1, y, 0.8, 0.0);
                dot(x, y + 0.04, 0.11);
            }
        }
        MenuIcon::Back => {
            line(0.15, 0.5, 0.85, 0.5);
            line(0.15, 0.5, 0.45, 0.2);
            line(0.15, 0.5, 0.45, 0.8);
        }
        MenuIcon::Play => {
            line(0.2, 0.15, 0.2, 0.85);
            line(0.2, 0.15, 0.85, 0.5);
            line(0.85, 0.5, 0.2, 0.85);
        }
        MenuIcon::Edit => {
            line(0.2, 0.75, 0.75, 0.2);
            line(0.3, 0.8, 0.85, 0.25);
            line(0.2, 0.75, 0.3, 0.8);
            bar(0.15, 0.9, 0.7, 0.0);
        }
        MenuIcon::Reset => {
            bar(0.2, 0.15, 0.65, 0.0);
            bar(0.78, 0.15, 0.0, 0.65);
            bar(0.2, 0.75, 0.65, 0.0);
            bar(0.15, 0.55, 0.0, 0.25);
            bar(0.1, 0.05, 0.0, 0.3);
            bar(0.1, 0.3, 0.25, 0.0);
        }
        MenuIcon::Tcp => {
            for i in 0..4 {
                let h = 0.2 * (i + 1) as f32;
                bar(0.05 + i as f32 * 0.24, 0.9 - h, 0.15, h);
            }
        }
        MenuIcon::Recipe | MenuIcon::Save => {
            bar(0.1, 0.1, 0.0, 0.8);
            bar(0.1, 0.1, 0.8, 0.0);
            bar(0.82, 0.1, 0.0, 0.8);
            bar(0.1, 0.82, 0.8, 0.0);
            if matches!(icon, MenuIcon::Save) {
                bar(0.3, 0.15, 0.35, 0.2);
                bar(0.3, 0.6, 0.35, 0.15);
            } else {
                for y in [0.3, 0.5, 0.7] {
                    bar(0.3, y, 0.4, 0.0);
                }
            }
        }
    }
}

fn category_icon(index: usize) -> MenuIcon {
    match index {
        0 => MenuIcon::Grid,
        1 => MenuIcon::Controller,
        2 => MenuIcon::Recipe,
        3 => MenuIcon::Settings,
        4 => MenuIcon::Appearance,
        5 => MenuIcon::Tcp,
        _ => MenuIcon::Recipe,
    }
}

fn action_icon(label: &CStr) -> MenuIcon {
    let text = label.to_bytes();
    if let Some(title) = text.strip_prefix(b"[+] ").or_else(|| text.strip_prefix(b"[-] ")) {
        const ICONS: [MenuIcon; MenuSelection::TUNING_SECTIONS.len()] = [
            MenuIcon::Grab, MenuIcon::Shield,
            MenuIcon::Tilt, MenuIcon::Spacing, MenuIcon::Movement,
        ];
        if let Some(index) = MenuSelection::TUNING_SECTIONS.iter().position(|name| name.as_bytes() == title) {
            return ICONS[index];
        }
    }
    if text.windows(4).any(|part| part == b"Save") {
        MenuIcon::Save
    } else if text.windows(4).any(|part| part == b"Back") || text.windows(6).any(|part| part == b"Return") {
        MenuIcon::Back
    } else if text.windows(3).any(|part| part == b"TCP") {
        MenuIcon::Tcp
    } else if text.windows(4).any(|part| part == b"Test") {
        MenuIcon::Play
    } else if text.windows(7).any(|part| part == b"Restore") {
        MenuIcon::Reset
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

pub(super) unsafe fn section(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    card_text(label);
    igPopStyleColor(1);
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
pub(super) unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, scale: f32) {
    // Keep padding and controls proportional to the selected font, not just the display.
    let _palette = palette::apply(view.appearance);
    let text_size = view.appearance.font_size(display.y);
    let gap = 4.0 * scale;
    let [width, height] = view.appearance.workspace_size(display.x, display.y, view.editor_workspace);
    igPushFont(std::ptr::null_mut(), text_size);
    let dashboard = if view.telemetry {
        telemetry_report(view.telemetry_section)
    } else {
        diagnostics::deactivate_telemetry_report();
        None
    };
    // Short pages fit their contents within the configured maximum height.
    let line = igGetTextLineHeightWithSpacing();
    let inside = (width - 12.0 * scale).max(1.0);
    let max_height = height;
    let height = if view.editor_workspace { height } else if let Some(report) = dashboard.as_ref() {
        let lines_per_row = if inside >= line * 20.0 { 1.15 } else { 2.2 };
        height.min(line * (5.0 + report.metric_count() as f32 * lines_per_row) + 24.0 * scale)
    } else if view.training_category == 3 && view.body_widgets.iter().all(|w| matches!(w, view::PanelWidget::Action { .. })) && !view.body.is_empty() {
        height.min(line * (4.0 + view.body.len() as f32 * 1.5) + 24.0 * scale)
    } else if view.mode == 0 && view.focus.is_none() && !view.values.is_empty()
        && view.body.is_empty() && (view.training_category <= 1 || view.values.len() == 1)
    {
        let rows: f32 = view.values.iter().map(|value|
            value_row_height(value, inside, scale) + 2.0 * scale).sum();
        let status = view.status.as_ref().map_or(0.0, |status| measure_text(status, inside).y + 4.0 * scale);
        let groups = view.values.iter().filter(|v| row_group(v.row).is_some()).count();
        height.min(rows + line * (3.0 + groups as f32) + status + 24.0 * scale)
    } else { height };
    let actions_height = view.action_list.as_ref().map_or(0., |labels| {
        measure_text(labels, inside).y.min(line * 5.)
    });
    let height = (height + actions_height + line * 2. + 10.0 * scale).min(max_height);
    for (slot, value) in [
        (ImGuiCol_WindowBg, {
            let (r, g, b) = view.appearance.surface();
            color(r, g, b, view.appearance.opacity as f32 / 100.0)
        }),
        (ImGuiCol_Border, palette::action()),
        (ImGuiCol_Separator, color(palette::action().x, palette::action().y, palette::action().z, 0.28)),
        (ImGuiCol_Text, palette::text()),
        (ImGuiCol_ChildBg, color(0.0, 0.0, 0.0, 0.0)),
        (ImGuiCol_TableRowBgAlt, color(palette::action().x, palette::action().y, palette::action().z, 0.06)),
    ] {
        igPushStyleColor_Vec4(slot as _, value);
    }
    igPushStyleVar_Float(ImGuiStyleVar_WindowBorderSize as _, 1.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, view.appearance.rounding as f32 * scale);
    push_style_spacing(ImGuiStyleVar_WindowPadding as _, 6.0 * scale, 5.0 * scale);
    push_style_spacing(ImGuiStyleVar_ItemSpacing as _, gap, 2.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_FrameRounding as _, 3.0 * scale);
    push_style_spacing(ImGuiStyleVar_FramePadding as _, 4.0 * scale, 2.0 * scale);
    let (mut position, pivot) = view.appearance.placement(display.x, display.y);
    position[0] = position[0].clamp(width * pivot[0], display.x - width * (1.0 - pivot[0]));
    position[1] = position[1].clamp(height * pivot[1], display.y - height * (1.0 - pivot[1]));
    igSetNextWindowPos(
        ImVec2_c { x: position[0], y: position[1] },
        ImGuiCond_Always as _,
        ImVec2_c { x: pivot[0], y: pivot[1] },
    );
    igSetNextWindowSize(ImVec2_c { x: width, y: height }, ImGuiCond_Always as _);
    if igBegin(
        c"##saved_options".as_ptr(),
        std::ptr::null_mut(),
        style::overlay_flags(false),
    ) {
        draw_card_contents(view, scale, dashboard.as_deref());
    }
    igEnd();
    igPopStyleVar(6);
    igPopStyleColor(6);
    igPopFont();
}

unsafe fn value_row_height(value: &view::SavedChoice, width: f32, scale: f32) -> f32 {
    if value.enabled.is_some() {
        return style::toggle_height(&value.label, (width - 8.0 * scale).max(1.0));
    }
    style::choice_height(&value.label, &value.value, width, scale)
}

/// The compact heading and navigation leave the controller-focused list room to scroll.
unsafe fn draw_card_contents(view: &Snapshot, scale: f32, dashboard: Option<&TelemetryReport>) {
    let origin = ImVec2_c { x: igGetCursorPosX(), y: igGetCursorPosY() };
    let area = igGetContentRegionAvail();
    icon_label(&view.location, category_icon(view.training_category as usize), scale, palette::action());
    let width = area.x.max(1.);
    let line = igGetTextLineHeightWithSpacing();
    let compact = width < line * 19.;
    let nav = if view.command_cursor.is_some() {
        c"L+Up/Down Select"
    } else if compact {
        c"L+ZL/ZR Page  - Close"
    } else if view.training_category == MenuSelection::DIAGNOSTICS_CATEGORY {
        c"L+ZL/ZR Page | Up/Down Scroll | Left/Right Report | - Close"
    } else if view.telemetry {
        c"L+ZL/ZR Page  |  L+Up/Down Scroll  |  - Close"
    } else {
        c"L+ZL/ZR Page  |  L+D-pad Move/Edit  |  - Close"
    };
    section(nav, palette::muted());
    if let Some(label) = view.shortcut {
        let tint = if view.assistance_off { palette::warning() } else { palette::value() };
        style::list_item(label, true, scale, tint);
    }
    style::list_item(view.action_bar, true, scale, palette::action());
    let after_heading = igGetCursorPosY();
    if let Some(labels) = &view.action_list {
        let status_height = view.status.as_ref().map_or(0., |text| measure_text(text, width - line).y);
        let room = igGetContentRegionAvail().y - line * 5. - status_height;
        if measure_text(labels, width).y <= room.min(line * 7.) {
            section(labels, palette::text());
        } else if room >= line {
            section(c"L+R3: full list", palette::muted());
        }
    }
    igSeparator();
    if let Some(status) = &view.status {
        let icon = if view.training_category == MenuSelection::APPEARANCE_CATEGORY {
            MenuIcon::Appearance
        } else {
            MenuIcon::Save
        };
        icon_label(status, icon, scale, message_tint(status));
    }
    if let Some(summary) = &view.summary {
        if igGetContentRegionAvail().y >= line * 6.0 + measure_text(summary, width).y {
            section(summary, if view.editor_workspace { palette::warning() } else { palette::muted() });
        }
    }
    let height = (igGetContentRegionAvail().y - 2.0 * scale).max(1.0);
    let shown = begin_child(c"##workspace", ImVec2_c { x: 0.0, y: height }, true);
    if shown {
        draw_workspace(view, scale, dashboard);
    }
    igEndChild();
    if let Some(cursor) = view.command_cursor {
        draw_commands(view, cursor, origin, area, after_heading, scale);
    }
}

/// Last sibling of the workspace. Its own opaque draw list stays above all page children
/// without taking focus from the game or relying on top-level window ordering.
unsafe fn draw_commands(view: &Snapshot, cursor: usize, origin: ImVec2_c, area: ImVec2_c, after_heading: f32, scale: f32) {
    let Some(heading) = &view.command_heading else { return };
    if cursor >= view.commands.len() { return; }
    let line = igGetTextLineHeightWithSpacing();
    let inset = 6.0 * scale;
    let widest = view.commands.iter().map(|s| measure_text(s, f32::MAX).x)
        .fold(measure_text(heading, f32::MAX).x, f32::max);
    let width = (widest + inset * 3.).clamp(line * 10., line * 19.).min(area.x).floor().max(1.);
    let text_width = (width - inset * 2.).max(1.);
    let spacing = (line - igGetTextLineHeight()).max(2. * scale);
    let header = measure_text(heading, text_width).y + spacing;
    let room = (area.y - header - 4. * scale - (after_heading - origin.y)).max(line);
    let row_height = |i: usize| measure_text(&view.commands[i], text_width).y + spacing;
    // Fit complete wrapped rows around focus immediately, including wraparound and submenu changes.
    let mut first = cursor;
    let mut end = cursor + 1;
    let mut rows = row_height(cursor);
    loop {
        let before = first > 0 && rows + row_height(first - 1) <= room;
        let after = end < view.commands.len() && rows + row_height(end) <= room;
        if before && (!after || cursor - first < end - cursor) {
            first -= 1;
            rows += row_height(first);
        } else if after {
            rows += row_height(end);
            end += 1;
        } else { break; }
    }
    let height = (header + rows + 2. * scale).ceil().min(area.y).max(1.);
    igSetCursorPosX(origin.x + (area.x - width).max(0.));
    igSetCursorPosY(after_heading.min(origin.y + area.y - height).max(origin.y));
    if begin_child(c"##actions_dropdown", ImVec2_c { x: width, y: height }, true) {
        let p = igGetCursorScreenPos();
        ImDrawList_AddRectFilled(igGetWindowDrawList(), p, ImVec2_c { x: p.x + width, y: p.y + height },
            igGetColorU32_Vec4(palette::surface(1.)), 0., 0 as _);
        style::list_item(heading, true, scale, palette::value());
        if begin_child(c"##commands", ImVec2_c { x: 0., y: 0. }, true) {
            for i in first..end {
                style::list_item(&view.commands[i], i == cursor, scale, palette::action());
            }
        }
        igEndChild();
    }
    igEndChild();
}

unsafe fn draw_workspace(view: &Snapshot, scale: f32, dashboard: Option<&TelemetryReport>) {
    let region = igGetContentRegionAvail();
    let line = igGetTextLineHeightWithSpacing();
    let mut pane_height = region.y;
    if view.editor_workspace {
        if let Some(note) = &view.editor_note {
            if measure_text(note, region.x).y + line * 2. < region.y {
                section(note, palette::muted());
            } else {
                style::inline_text(note, region.x, palette::muted());
            }
        }
        if region.y >= line * 12.0 { draw_timing_preview(view, scale); }
        let available = igGetContentRegionAvail();
        pane_height = available.y;
        let wide = available.x >= line * 24.0;
        if !view.draft.is_empty() && (wide || available.y > line * 10.0) {
            let size = if wide {
                ImVec2_c { x: available.x * 0.34, y: (available.y - 4.0 * scale).max(1.0) }
            } else {
                ImVec2_c { x: 0.0, y: (available.y * 0.24).min(line * 4.0) }
            };
            if begin_child(c"##sequence_draft", size, true) {
                for (i, text) in view.draft.iter().enumerate() {
                    let start = igGetCursorScreenPos().y;
                    let selected = view.draft_focus == Some(i);
                    section(text, if selected { palette::action() } else { palette::muted() });
                    if selected { keep_focus_visible(start); }
                }
                if view.draft_focus.is_none() { igSetScrollY(0.0); }
            }
            igEndChild();
            if wide {
                igSameLine(0.0, 6.0 * scale);
            } else {
                pane_height = igGetContentRegionAvail().y;
            }
        }
    }
    if begin_child(c"##page_content", ImVec2_c { x: 0.0, y: (pane_height - 4.0 * scale).max(1.0) }, true) {
        if view.editor_workspace {
            draw_recipe_body(view, scale, igGetContentRegionAvail().y);
        } else {
            draw_page(view, scale, dashboard);
        }
    }
    igEndChild();
}

unsafe fn draw_page(view: &Snapshot, scale: f32, dashboard: Option<&TelemetryReport>) {
    let line = igGetTextLineHeightWithSpacing();
    if let Some(report) = dashboard {
        let height = (igGetContentRegionAvail().y - 4.0 * scale).max(1.0);
        if begin_child(c"##telemetry_report", ImVec2_c { x: 0.0, y: height }, true) {
            draw_telemetry_report(report, scale);
            let fraction = f32::from(view.telemetry_scroll) / f32::from(MenuSelection::TELEMETRY_SCROLL_STEPS);
            igSetScrollY(igGetScrollMaxY().max(0.0) * fraction.min(1.0));
        }
        igEndChild();
    } else if view.focus.is_some()
        || view.values.is_empty()
        || view.mode != 0
        || view.row.slot().is_some() && !view.body.is_empty()
    {
        if view.mode == 0
            && view.focus.is_none()
            && view.row.slot().is_some()
            && igGetContentRegionAvail().y >= line * 8.0
        {
            let shown = begin_child(
                c"##preview_choices",
                ImVec2_c {
                    x: 0.0,
                    y: {
                        let available = igGetContentRegionAvail();
                        let rows: f32 = view.values
                            .iter()
                            .map(|value| {
                                value_row_height(value, (available.x - 8.0 * scale).max(1.0), scale)
                                    + 2.0 * scale
                            })
                            .sum();
                        rows.max(line).min(available.y * 0.35)
                    },
                },
                false,
            );
            if shown {
                draw_value_rows(view, scale);
            }
            igEndChild();
            igSeparator();
            icon_label(c"Sequence preview", MenuIcon::Edit, scale, palette::muted());
        }
        draw_timing_preview(view, scale);
        draw_recipe_body(view, scale, igGetContentRegionAvail().y);
    } else {
        draw_value_rows(view, scale);
    }
}

unsafe fn draw_timing_preview(view: &Snapshot, scale: f32) {
    if igGetContentRegionAvail().y < igGetTextLineHeightWithSpacing() * 4.0 {
        return;
    }
    let Some(label) = &view.timing_label else {
        return;
    };
    if measure_text(label, igGetContentRegionAvail().x).y > igGetContentRegionAvail().y * 0.5 { return; }
    section(label, palette::muted());
    let p = igGetCursorScreenPos();
    let width = igGetContentRegionAvail().x.max(1.0);
    let height = 5.0 * scale;
    // Variable checks and zero-frame actions need a visible marker, not a fake duration.
    let total: f32 = view.timing.iter().map(|(frames, _)| (*frames).max(1) as f32).sum();
    let mut offset = 0.0;
    for (index, (frames, variable)) in view.timing.iter().enumerate() {
        let segment = (*frames).max(1) as f32 / total * width;
        let tint = if *variable {
            palette::warning()
        } else if index == 0 {
            palette::muted()
        } else {
            palette::action()
        };
        ImDrawList_AddRectFilled(
            igGetWindowDrawList(),
            ImVec2_c { x: p.x + offset, y: p.y },
            ImVec2_c { x: p.x + offset + segment - scale.min(segment * 0.15), y: p.y + height },
            igGetColorU32_Vec4(tint),
            1.0 * scale,
            0 as _,
        );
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

unsafe fn draw_detail(detail: &view::Detail) {
    let table = detail.label.is_some()
        && !detail.control
        && igGetContentRegionAvail().x >= igGetTextLineHeightWithSpacing() * 24.0
        && igBeginTable(
            c"##property".as_ptr(),
            2,
            (ImGuiTableFlags_RowBg | ImGuiTableFlags_SizingStretchProp) as _,
            ImVec2_c { x: 0.0, y: 0.0 },
            0.0,
        );
    if table {
        igTableSetupColumn(c"Label".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 2.0, 0);
        igTableSetupColumn(c"Value".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 3.0, 0);
        igTableNextColumn();
        section(detail.label.as_ref().unwrap(), palette::muted());
        igTableNextColumn();
        section(&detail.value, message_tint(&detail.value));
        igEndTable();
        return;
    }
    if let Some(label) = &detail.label {
        let width = igGetContentRegionAvail().x;
        let label_width = measure_text(label, f32::MAX).x;
        let value_width = measure_text(&detail.value, f32::MAX).x;
        section(label, if detail.control { palette::action() } else { palette::muted() });
        if label_width + value_width + 6.0 <= width {
            igSameLine(0.0, 6.0);
        }
    }
    let tint = message_tint(&detail.value);
    if detail.label.is_some() && !detail.control {
        section(
            &detail.value,
            if detail.value.to_bytes().starts_with(b"Saved")
                || detail.value.to_bytes().starts_with(b"Unsaved")
                || detail.value.to_bytes().starts_with(b"Save failed")
            {
                tint
            } else {
                palette::value()
            },
        );
    } else {
        section(&detail.value, tint);
    }
}

/// Selects a message tint based on the cached line's status prefix.
pub(super) fn message_tint(line: &CStr) -> ImVec4_c {
    let bytes = line.to_bytes();
    if bytes.starts_with(b"Save failed")
    {
        palette::error()
    } else if bytes.starts_with(b"Unsaved")
        || bytes.windows(7).any(|word| word == b"unsaved")
        || bytes.starts_with(b"Saving")
        || bytes.windows(4).any(|part| part == b"busy")
        || bytes.windows(7).any(|part| part == b"pending")
    {
        palette::warning()
    } else if bytes.starts_with(b"Saved") || bytes == b"Fighter edits saved" {
        palette::success()
    } else {
        palette::muted()
    }
}

fn row_group(row: kirby_assist_core::settings_menu::MenuRow) -> Option<&'static CStr> {
    use kirby_assist_core::settings_menu::MenuRow::*;
    match row {
        Neutral => Some(c"Opponent options"),
        XSequence => Some(c"Face buttons"),
        DpadUp => Some(c"Directional pad"),
        L3Sequence => Some(c"Stick clicks"),
        AutoReact => Some(c"Punish windows"),
        GrabDodge => Some(c"Defense"),
        HeldLedge => Some(c"Positioning"),
        AutoTech => Some(c"Survival"),
        ManualAssist => Some(c"Movement"),
        ComboAssist => Some(c"Fighter specific"),
        _ => None,
    }
}

unsafe fn draw_value_rows(view: &Snapshot, scale: f32) {
    if view.values.is_empty() {
        return;
    }
    let browsing = view.mode == 0;
    let visible = !browsing
        || begin_child(
            c"##menu_values",
            ImVec2_c { x: 0.0, y: (igGetContentRegionAvail().y - 4.0 * scale).max(1.0) },
            true,
        );
    if visible {
        for value in view.values.iter().filter(|v| browsing || v.row == view.row) {
            let row_start = igGetCursorScreenPos().y;
            if browsing {
                if let Some(title) = row_group(value.row) {
                    section(title, palette::value());
                }
            }
            let selected = browsing && value.row == view.row && view.focus.is_none();
            igPushID_Int(value.row as i32);
            style::choice(&value.label, &value.value, value.enabled, false, selected, scale, palette::action());
            igPopID();
            if selected { keep_focus_visible(row_start); }
        }
    }
    if browsing {
        igEndChild();
    }
}

unsafe fn widget_inset(view: &Snapshot, index: usize, scale: f32) -> f32 {
    match view.body_widgets.get(index) {
        Some(view::PanelWidget::Action { .. }) => igGetTextLineHeightWithSpacing() * 0.9 + 6.0 * scale,
        Some(view::PanelWidget::Choice { .. } | view::PanelWidget::Field { .. } | view::PanelWidget::Meter { .. }) => 0.0,
        _ => 6.0 * scale,
    }
}

unsafe fn body_row_height(view: &Snapshot, index: usize, width: f32, scale: f32) -> f32 {
    match view.body_widgets.get(index) {
        Some(view::PanelWidget::Action { label }) => return style::button_height(label, width, scale),
        Some(view::PanelWidget::Toggle { label, .. }) => return style::toggle_height(label, width),
        _ => {}
    }
    let line = &view.body[index];
    let mut row_height = measure_text(line, width).y;
    if measure_text(line, f32::MAX).x > width {
        if let Some(details) = view.body_details.get(index) {
            row_height = details.iter().map(|detail| {
                let value = measure_text(&detail.value, width);
                detail.label.as_ref().map_or(value.y, |label| {
                    let label = measure_text(label, width);
                    if label.x + value.x + 6.0 <= width { label.y.max(value.y) }
                    else { label.y + value.y + 2.0 * scale }
                }) + 2.0 * scale
            }).sum();
        }
    }
    row_height
}

/// Scroll follows controller focus, including the full height of wrapped widgets.
unsafe fn draw_recipe_body(view: &Snapshot, scale: f32, available: f32) {
    let size = igGetTextLineHeight();
    let notice = c"More below";
    let notice_height = if view.focus.is_none() && available > size * 4.0 {
        let height = measure_text(notice, igGetContentRegionAvail().x.max(1.0)).y;
        height + 3.0 * scale
    } else {
        0.0
    };
    let spacing = igGetTextLineHeightWithSpacing() - igGetTextLineHeight();
    let height = (available - spacing * 2.0 - notice_height).max(1.0);
    let mut overflow = false;
    let shown = begin_child(c"##recipe_actions", ImVec2_c { x: 0.0, y: height }, true);
    if shown {
        // Static forms scroll independently from the focused field list.
        let fitted = view.focus.is_none();
        if fitted {
            push_style_spacing(ImGuiStyleVar_ItemSpacing as _, 2.0 * scale, size * 0.12);
        }
        for (index, line) in view.body.iter().enumerate() {
            if view.training_category == MenuSelection::APPEARANCE_CATEGORY && !view.editor_workspace {
                let group = match index {
                    0 => Some(c"Theme and text"), 3 => Some(c"Panel size"), 5 => Some(c"Placement"),
                    10 => Some(c"Surface"), 12 => Some(c"Reset"), _ => None,
                };
                if let Some(title) = group { section(title, palette::value()); }
            }
            let focused = view.focus == Some(index);
            let row_start = igGetCursorScreenPos().y;
            igPushID_Int(index as i32);
            igPushStyleColor_Vec4(
                ImGuiCol_Text as _,
                if focused { palette::action() } else { palette::text() },
            );
            let widget = view.body_widgets.get(index);
            let inset = widget_inset(view, index, scale);
            let width = (igGetContentRegionAvail().x - inset).max(1.0);
            if !matches!(widget, Some(view::PanelWidget::Choice { .. } | view::PanelWidget::Field { .. } | view::PanelWidget::Meter { .. })) {
                style::surface(body_row_height(view, index, width, scale), scale, palette::action(), focused);
            }
            if inset > 0.0 { igIndent(6.0 * scale); }
            if matches!(widget, Some(view::PanelWidget::Action { .. })) {
                draw_icon(action_icon(line), scale, palette::action());
                igIndent(inset - 6.0 * scale);
            }
            match widget {
                Some(
                    view::PanelWidget::Choice { label, value } | view::PanelWidget::Field { label, value },
                ) => {
                    style::choice(label, value, None, false, focused, scale, palette::action());
                }
                Some(view::PanelWidget::Meter { label, value, fraction }) => {
                    style::meter(label, value, *fraction, focused, scale);
                }
                Some(view::PanelWidget::Action { label }) => {
                    style::button(label, focused, scale, palette::action());
                }
                Some(view::PanelWidget::Toggle { label, enabled }) => {
                    style::toggle(label, *enabled, width)
                }
                _ => {
                    if let Some(details) = view.body_details.get(index) {
                        let width = igGetContentRegionAvail().x.max(1.0);
                        let inline = measure_text(line, f32::MAX).x <= width;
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
            if inset > 0.0 { igUnindent(inset); }
            igPopStyleColor(1);
            if focused {
                keep_focus_visible(row_start);
            }
            igPopID();
        }
        if fitted {
            overflow = igGetCursorPosY() > height;
            igSetScrollY(igGetScrollMaxY().max(0.0) * f32::from(view.popup_scroll) / 8.0);
            igPopStyleVar(1);
        }
    }
    igEndChild();
    if overflow && notice_height > 0.0 {
        section(if view.popup_scroll == 8 { c"More above" } else { notice }, palette::warning());
    }
}

/// Draws and expires a pending master-switch toast within the current display.
pub(super) unsafe fn draw_master_toast(scale: f32, enabled: bool, display: ImVec2_c) {
    igSetNextWindowPos(
        ImVec2_c { x: display.x - 8.0 * scale, y: display.y - 6.0 * scale },
        ImGuiCond_Always as _,
        ImVec2_c { x: 1.0, y: 1.0 },
    );
    igPushFont(std::ptr::null_mut(), (13.0 * scale).round());
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 8.0 * scale);
    push_style_spacing(ImGuiStyleVar_WindowPadding as _, 12.0 * scale, 8.0 * scale);
    igPushStyleColor_Vec4(ImGuiCol_WindowBg as _, palette::surface(1.0));
    igPushStyleColor_Vec4(ImGuiCol_Text as _, if enabled { palette::success() } else { palette::muted() });
    if igBegin(c"##kirby_assist_master".as_ptr(), std::ptr::null_mut(), style::overlay_flags(true)) {
        card_text(if enabled { c"Kirby Assist ON" } else { c"Kirby Assist OFF" });
    }
    igEnd();
    igPopStyleColor(2);
    igPopStyleVar(2);
    igPopFont();
}
