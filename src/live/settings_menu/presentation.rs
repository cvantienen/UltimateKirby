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

unsafe fn measure_text(text: &CStr, width: f32) -> ImVec2_c {
    igCalcTextSize(text.as_ptr(), std::ptr::null(), false, width)
}

unsafe fn push_style_spacing(slot: i32, x: f32, y: f32) {
    igPushStyleVar_Vec2(slot as _, ImVec2_c { x, y });
}

unsafe fn begin_child(label: &CStr, size: ImVec2_c, no_saved_settings: bool) -> bool {
    let mut flags =
        ImGuiWindowFlags_NoInputs | ImGuiWindowFlags_NoScrollbar | ImGuiWindowFlags_NoBackground;
    if no_saved_settings {
        flags |= ImGuiWindowFlags_NoSavedSettings;
    }
    igBeginChild_Str(label.as_ptr(), size, 0 as _, flags as _)
}

#[derive(Clone, Copy)]
pub(super) enum MenuIcon {
    Grid,
    Controller,
    Recipe,
    Settings,
    Logs,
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
        let a = ImVec2_c {
            x: p.x + x * size,
            y: p.y + y * size,
        };
        ImDrawList_AddRectFilled(
            draw,
            a,
            ImVec2_c {
                x: a.x + (w * size).max(stroke),
                y: a.y + (h * size).max(stroke),
            },
            packed,
            stroke * 0.5,
            0 as _,
        );
    };
    let dot = |x: f32, y: f32, radius: f32| {
        ImDrawList_AddCircleFilled(
            draw,
            ImVec2_c {
                x: p.x + x * size,
                y: p.y + y * size,
            },
            radius * size,
            packed,
            16,
        );
    };
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        let steps = (((x2 - x1).hypot(y2 - y1) * size / stroke) * 2.0)
            .ceil()
            .max(1.0) as usize;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            dot(x1 + (x2 - x1) * t, y1 + (y2 - y1) * t, stroke / size * 0.5);
        }
    };
    match icon {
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
                ImVec2_c {
                    x: p.x + size * 0.13,
                    y: p.y + size * 0.33,
                },
                ImVec2_c {
                    x: p.x + size * 0.87,
                    y: p.y + size * 0.67,
                },
                cutout,
                stroke,
                0 as _,
            );
            bar(0.2, 0.46, 0.25, 0.0);
            bar(0.28, 0.38, 0.0, 0.25);
            dot(0.68, 0.44, 0.06);
            dot(0.8, 0.56, 0.06);
        }
        MenuIcon::Settings | MenuIcon::Appearance => {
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
        MenuIcon::Recipe | MenuIcon::Logs | MenuIcon::Save => {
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
        _ => MenuIcon::Logs,
    }
}

fn action_icon(label: &CStr) -> MenuIcon {
    let text = label.to_bytes();
    if text.windows(4).any(|part| part == b"Save") {
        MenuIcon::Save
    } else if text.windows(4).any(|part| part == b"Back")
        || text.windows(6).any(|part| part == b"Return")
    {
        MenuIcon::Back
    } else if text.windows(4).any(|part| part == b"Test")
        || text.windows(6).any(|part| part == b"Record")
    {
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

unsafe fn section(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    card_text(label);
    igPopStyleColor(1);
}

unsafe fn page_strip(view: &Snapshot, scale: f32) -> ImVec2_c {
    let active = view.training_category as usize;
    let labels = [c"Ledge", c"Buttons", c"Assists", c"Fighter", c"Style", c"Logs"];
    let compact = [c"Ldg", c"Btn", c"Ast", c"Ftr", c"UI", c"Log"];
    let width = igGetContentRegionAvail().x;
    let required = labels.iter().chain([c"Actions"].iter())
        .map(|label| measure_text(label, 0.0).x + 8.0 * scale)
        .fold(0.0, f32::max) * 7.0;
    let labels = if width >= required { &labels } else { &compact };
    let mut anchor = igGetCursorScreenPos();
    let columns = if width >= igGetTextLineHeight() * 20.0 { 7 } else { 4 };
    if igBeginTable(c"##bookmarks".as_ptr(), columns, ImGuiTableFlags_SizingStretchProp as _,
        ImVec2_c { x: 0.0, y: 0.0 }, 0.0) {
        for _ in 0..columns {
            igTableSetupColumn(c"".as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 1.0, 0);
        }
        for (index, label) in labels.iter().enumerate() {
            if index % columns as usize == 0 { igTableNextRow(0 as _, 0.0); }
            igTableNextColumn();
            style::design::tab(label, active == index, scale, accent(view));
        }
        igTableNextColumn();
        anchor = igGetCursorScreenPos();
        style::design::tab(c"Actions", view.command_cursor.is_some(), scale, accent(view));
        igEndTable();
    }
    anchor.y += igGetTextLineHeightWithSpacing() + 4.0 * scale;
    anchor
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, _scale: f32) {
    // Keep padding and controls proportional to the selected font, not just the display.
    let _palette = palette::apply(view.appearance);
    let text_size = view.appearance.font_size(display.y);
    let scale = view.appearance.ui_scale(display.y);
    let gap = 4.0 * scale;
    let [width, height] = view.appearance.workspace_size(display.x, display.y, view.editor_workspace);
    igPushFont(std::ptr::null_mut(), text_size);
    let log = if view.battle_logs {
        recording_report(view.battle_log_section)
    } else {
        diagnostics::deactivate_recording_report();
        None
    };
    // Short pages fit their contents within the configured maximum height.
    let line = igGetTextLineHeightWithSpacing();
    let inside = (width - 12.0 * scale).max(1.0);
    let height = if view.editor_workspace { height } else if let Some(report) = log.as_ref() {
        let lines_per_row = if inside >= line * 16.0 { 1.6 } else { 3.0 };
        height.min(line * (10.0 + report.metric_count() as f32 * lines_per_row) + 24.0 * scale)
    } else if view.mode == 0 && view.focus.is_none() && !view.values.is_empty()
        && view.body.is_empty() && (view.training_category <= 1 || view.values.len() == 1)
    {
        let rows: f32 = view.values.iter().map(|value|
            value_row_height(value, inside, scale) + 2.0 * scale).sum();
        let status = view.status.as_ref().map_or(0.0, |status| measure_text(status, inside).y + 4.0 * scale);
        height.min(rows + line * 4.0 + status + 24.0 * scale)
    } else { height };
    for (slot, value) in [
        (ImGuiCol_WindowBg, {
            let (r, g, b) = view.appearance.surface();
            color(r, g, b, view.appearance.opacity as f32 / 100.0)
        }),
        (ImGuiCol_Border, palette::muted()),
        (ImGuiCol_Separator, color(accent(view).x, accent(view).y, accent(view).z, 0.28)),
        (ImGuiCol_Text, palette::text()),
        (ImGuiCol_FrameBg, palette::surface(1.0)),
        (ImGuiCol_ChildBg, color(0.0, 0.0, 0.0, 0.0)),
        (ImGuiCol_PlotHistogram, accent(view)),
        (ImGuiCol_TableRowBgAlt, color(0.5, 0.5, 0.55, 0.06)),
    ] {
        igPushStyleColor_Vec4(slot as _, value);
    }
    igPushStyleVar_Float(ImGuiStyleVar_WindowBorderSize as _, 1.0 * scale);
    igPushStyleVar_Float(
        ImGuiStyleVar_WindowRounding as _,
        view.appearance.rounding as f32 * scale,
    );
    push_style_spacing(ImGuiStyleVar_WindowPadding as _, 6.0 * scale, 5.0 * scale);
    push_style_spacing(ImGuiStyleVar_ItemSpacing as _, gap, 2.0 * scale);
    push_style_spacing(ImGuiStyleVar_FramePadding as _, 4.0 * scale, 2.0 * scale);
    style::design::push_theme(accent(view), scale);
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
        OVERLAY_FLAGS & !(ImGuiWindowFlags_AlwaysAutoResize as i32),
    ) {
        draw_card_contents(view, display, scale, log.as_deref());
    }
    igEnd();
    style::design::pop_theme();
    igPopStyleVar(5);
    igPopStyleColor(8);
    igPopFont();
}

unsafe fn value_row_height(value: &view::SavedChoice, width: f32, scale: f32) -> f32 {
    if value.enabled.is_some() {
        return style::design::toggle_height(&value.label, (width - 8.0 * scale).max(1.0));
    }
    style::design::choice_height(&value.label, &value.value, width, scale)
}

/// The compact heading and navigation leave the controller-focused list room to scroll.
unsafe fn draw_card_contents(view: &Snapshot, display: ImVec2_c, scale: f32, log: Option<&LogReport>) {
    let action_anchor = page_strip(view, scale);
    icon_label(&view.location, category_icon(view.training_category as usize), scale, accent(view));
    igSeparator();
    if let Some(status) = &view.status {
        icon_label(status, MenuIcon::Save, scale, message_tint(status));
    }
    let width = igGetContentRegionAvail().x.max(1.0);
    let line = igGetTextLineHeightWithSpacing();
    let controls = if measure_text(view.controls_strip, f32::MAX).x <= width {
        view.controls_strip
    } else if view.command_cursor.is_some() { c"R3 OK   L+Left Back" }
    else if view.mode == 3 && view.focus.is_some_and(|focus| matches!(view.body_widgets.get(focus), Some(view::PanelWidget::Action { .. }))) {
        c"R3 Expand/collapse"
    } else if view.mode == 3 { c"R3 Actions" }
    else { c"L+D-pad   R3   ZL/ZR" };
    let footer = if igGetContentRegionAvail().y >= line * 5.0 { line + 4.0 * scale } else { 0.0 };
    if let Some(summary) = &view.summary {
        if igGetContentRegionAvail().y >= line * 6.0 + measure_text(summary, width).y {
            section(summary, if view.editor_workspace { palette::warning() } else { palette::muted() });
        }
    }
    let height = (igGetContentRegionAvail().y - footer - 2.0 * scale).max(1.0);
    let shown = begin_child(c"##workspace", ImVec2_c { x: 0.0, y: height }, true);
    if shown {
        draw_workspace(view, display, scale, log);
    }
    igEndChild();
    if footer > 0.0 {
        igSeparator();
        style::design::inline_text(controls, width, palette::muted());
    }
    if view.command_cursor.is_some() {
        draw_commands(view, display, action_anchor, scale);
    }
}

/// Keep the selected item in view while choosing its command.
unsafe fn draw_commands(view: &Snapshot, display: ImVec2_c, anchor: ImVec2_c, scale: f32) {
    let line = igGetTextLineHeightWithSpacing();
    let width = (line * 17.0).min(display.x - 12.0 * scale).max(1.0);
    let height = (line * (view.commands.len() as f32 + 2.0))
        .min(display.y * 0.62).max(line * 2.0);
    let position = ImVec2_c {
        x: anchor.x.min((display.x - width - 6.0 * scale).max(0.0)),
        y: anchor.y.min((display.y - height - 6.0 * scale).max(0.0)),
    };
    igSetNextWindowPos(position, ImGuiCond_Always as _, ImVec2_c { x: 0.0, y: 0.0 });
    igSetNextWindowSize(ImVec2_c { x: width, y: height }, ImGuiCond_Always as _);
    igPushStyleColor_Vec4(ImGuiCol_WindowBg as _, palette::surface(0.99));
    if igBegin(c"##actions_dropdown".as_ptr(), std::ptr::null_mut(),
        OVERLAY_FLAGS & !(ImGuiWindowFlags_AlwaysAutoResize as i32)) {
        section(view.dropdown.as_deref().unwrap_or(c"Actions"), accent(view));
        if begin_child(c"##commands" , ImVec2_c { x: 0.0, y: 0.0 }, true) {
            for (index, label) in view.commands.iter().enumerate() {
                let focused = view.command_cursor == Some(index);
                let start = igGetCursorScreenPos().y;
                igPushID_Int(index as i32);
                style::design::list_item(label, focused, scale, accent(view));
                igPopID();
                if focused { keep_focus_visible(start); }
            }
        }
        igEndChild();
    }
    igEnd();
    igPopStyleColor(1);
}

unsafe fn draw_workspace(view: &Snapshot, display: ImVec2_c, scale: f32, log: Option<&LogReport>) {
    let region = igGetContentRegionAvail();
    let line = igGetTextLineHeightWithSpacing();
    let mut pane_height = region.y;
    if view.editor_workspace {
        if let Some(note) = &view.editor_note { section(note, palette::muted()); }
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
                    section(text, if selected { accent(view) } else { palette::muted() });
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
            draw_recipe_body(view, display, scale, igGetContentRegionAvail().y);
        } else {
            draw_page(view, display, scale, log);
        }
    }
    igEndChild();
}

unsafe fn draw_page(view: &Snapshot, display: ImVec2_c, scale: f32, log: Option<&LogReport>) {
    let line = igGetTextLineHeightWithSpacing();
    if let Some(report) = log {
        let height = (igGetContentRegionAvail().y - 4.0 * scale).max(1.0);
        if begin_child(c"##recording_report", ImVec2_c { x: 0.0, y: height }, true) {
            draw_log_report(report, scale);
            let fraction = f32::from(view.battle_log_scroll) / f32::from(MenuSelection::BATTLE_LOG_SCROLL_STEPS);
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
                        let (start, end, _) = view.row_window();
                        let rows: f32 = view.values[start..end]
                            .iter()
                            .map(|value| {
                                value_row_height(
                                    value,
                                    (available.x - 8.0 * scale).max(1.0),
                                    scale,
                                ) + 2.0 * scale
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
        draw_recipe_body(view, display, scale, igGetContentRegionAvail().y);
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
    section(label, palette::muted());
    let p = igGetCursorScreenPos();
    let width = igGetContentRegionAvail().x.max(1.0);
    let height = 5.0 * scale;
    // Variable checks and zero-frame actions need a visible marker, not a fake duration.
    let total: f32 = view
        .timing
        .iter()
        .map(|(frames, _)| (*frames).max(1) as f32)
        .sum();
    let mut offset = 0.0;
    for (index, (frames, variable)) in view.timing.iter().enumerate() {
        let segment = (*frames).max(1) as f32 / total * width;
        let tint = if *variable {
            palette::warning()
        } else if index == 0 {
            palette::muted()
        } else {
            accent(view)
        };
        ImDrawList_AddRectFilled(
            igGetWindowDrawList(),
            ImVec2_c {
                x: p.x + offset,
                y: p.y,
            },
            ImVec2_c {
                x: p.x + offset + segment - scale.min(segment * 0.15),
                y: p.y + height,
            },
            igGetColorU32_Vec4(tint),
            1.0 * scale,
            0 as _,
        );
        offset += segment;
    }
    igDummy(ImVec2_c {
        x: width,
        y: height + 3.0 * scale,
    });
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
        igTableSetupColumn(
            c"Label".as_ptr(),
            ImGuiTableColumnFlags_WidthStretch as _,
            2.0,
            0,
        );
        igTableSetupColumn(
            c"Value".as_ptr(),
            ImGuiTableColumnFlags_WidthStretch as _,
            3.0,
            0,
        );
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
    let tint = message_tint(&detail.value);
    if detail.label.is_some() && !detail.control {
        let p = igGetCursorScreenPos();
        let width = igGetContentRegionAvail().x.max(1.0);
        let size = measure_text(&detail.value, width);
        ImDrawList_AddRectFilled(
            igGetWindowDrawList(),
            p,
            ImVec2_c {
                x: p.x + size.x.min(width),
                y: p.y + size.y,
            },
            igGetColorU32_Vec4(color(0.03, 0.05, 0.09, 0.45)),
            4.0,
            0 as _,
        );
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

/// Controller focus owns the adjacent scrolling list. This reference region has
/// no independent input route; explicitly disclose overflow instead of shrinking.
/// Selects a message tint based on the cached line's status prefix.
pub(super) fn message_tint(line: &CStr) -> ImVec4_c {
    let bytes = line.to_bytes();
    if bytes.starts_with(b"Save failed")
        || bytes.starts_with(b"Appearance save failed")
        || bytes.starts_with(b"Cannot start appearance save")
    {
        palette::error()
    } else if bytes.starts_with(b"Saved") || bytes.starts_with(b"Appearance saved") {
        palette::success()
    } else if bytes.starts_with(b"Unsaved")
        || bytes.starts_with(b"Earlier appearance saved")
        || bytes.starts_with(b"Saving")
        || bytes.windows(4).any(|part| part == b"busy")
        || bytes.windows(7).any(|part| part == b"pending")
    {
        palette::warning()
    } else {
        palette::muted()
    }
}

fn row_group(row: kirby_assist_core::settings_menu::MenuRow) -> Option<&'static CStr> {
    use kirby_assist_core::settings_menu::MenuRow::*;
    match row {
        Neutral => Some(c"Ledge reactions"),
        XSequence => Some(c"Face buttons"),
        DpadUp => Some(c"Directional pad"),
        L3Sequence => Some(c"Stick clicks"),
        RollRules => Some(c"Reactions and shield punishes"),
        GrabDodge => Some(c"Defense"),
        HeldLedge => Some(c"Ledge and spacing"),
        AutoTech => Some(c"Damage and escape"),
        ComboAssist | ManualAssist => Some(c"Follow-ups and tools"),
        TiltTurn => Some(c"Movement and aim"),
        _ => None,
    }
}

unsafe fn draw_value_rows(view: &Snapshot, scale: f32) {
    let (start, end, _) = view.row_window();
    if view.values.is_empty() {
        return;
    }
    let scroll_rows = view.mode == 0;
    let visible = !scroll_rows
        || begin_child(
            c"##menu_values",
            ImVec2_c {
                x: 0.0,
                y: (igGetContentRegionAvail().y - 4.0 * scale).max(1.0),
            },
            true,
        );
    if visible {
        let browsing = view.mode == 0;
        let wide = browsing && view.training_category == 2
            && igGetContentRegionAvail().x >= igGetTextLineHeight() * 23.0;
        for group in view.values[start..end].chunk_by(|previous, next| {
            row_group(next.row).is_none() || row_group(previous.row) == row_group(next.row)
        }) {
            if browsing {
                if let Some(title) = row_group(group[0].row) {
                    section(title, palette::muted());
                }
            }
            igPushID_Int(group[0].row as i32);
            let grid = wide && group.len() > 1 && igBeginTable(
                c"##assist_group".as_ptr(), 2, ImGuiTableFlags_SizingStretchProp as _,
                ImVec2_c { x: 0.0, y: 0.0 }, 0.0,
            );
            if grid {
                for label in [c"Left", c"Right"] {
                    igTableSetupColumn(label.as_ptr(), ImGuiTableColumnFlags_WidthStretch as _, 1.0, 0);
                }
            }
            for (index, value) in group.iter().enumerate().filter(|(_, v)| view.mode == 0 || v.row == view.row) {
                if grid {
                    if index % 2 == 0 { igTableNextRow(0 as _, 0.0); }
                    igTableNextColumn();
                }
                let selected = browsing && value.row == view.row && view.focus.is_none();
                let row_start = igGetCursorScreenPos().y;
                igPushID_Int(value.row as i32);
                style::design::choice(
                    &value.label, &value.value, value.enabled,
                    false, selected, scale, accent(view),
                );
                igPopID();
                if selected { keep_focus_visible(row_start); }
            }
            if grid { igEndTable(); }
            igPopID();
        }
    }
    if scroll_rows {
        igEndChild();
    }
}

unsafe fn widget_inset(view: &Snapshot, index: usize, scale: f32) -> f32 {
    match view.body_widgets.get(index) {
        Some(view::PanelWidget::Action { .. }) => igGetTextLineHeightWithSpacing() * 0.9 + 6.0 * scale,
        Some(view::PanelWidget::Choice { .. } | view::PanelWidget::Field { .. }) => 0.0,
        _ => 6.0 * scale,
    }
}

unsafe fn body_row_height(view: &Snapshot, index: usize, width: f32, scale: f32) -> f32 {
    let line = &view.body[index];
    let inline = measure_text(line, f32::MAX).x <= width;
    let mut row_height = measure_text(line, width).y;
    if !inline {
        if let Some(details) = view.body_details.get(index) {
            row_height = details
                .iter()
                .map(|detail| {
                    let value = measure_text(&detail.value, width);
                    detail.label.as_ref().map_or(value.y, |label| {
                        let label = measure_text(label, width);
                        if label.x + value.x + 6.0 <= width {
                            label.y.max(value.y)
                        } else {
                            label.y + value.y + 2.0 * scale
                        }
                    }) + 2.0 * scale
                })
                .sum();
        }
    }
    match view.body_widgets.get(index) {
        Some(view::PanelWidget::Choice { label, value }) => {
            row_height = style::design::choice_height(label, value, width, scale);
        }
        Some(view::PanelWidget::Field { label, value }) => {
            row_height = style::design::field_height(label, value, width, scale);
        }
        Some(view::PanelWidget::Action { label }) => {
            row_height = style::design::button_height(label, width, scale);
        }
        Some(view::PanelWidget::Toggle { label, .. }) => {
            row_height = style::design::toggle_height(label, width);
        }
        _ => {}
    }
    row_height
}

/// Scroll follows controller focus, including the full height of wrapped widgets.
unsafe fn draw_recipe_body(view: &Snapshot, display: ImVec2_c, scale: f32, available: f32) {
    let size = view.appearance.font_size(display.y);
    let notice = c"More below";
    let notice_height = if view.focus.is_none() && available > size * 4.0 {
        igPushFont(std::ptr::null_mut(), size);
        let height = measure_text(notice, igGetContentRegionAvail().x.max(1.0)).y;
        igPopFont();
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
            igPushFont(std::ptr::null_mut(), size);
            push_style_spacing(ImGuiStyleVar_ItemSpacing as _, 2.0 * scale, size * 0.12);
        }
        for (index, line) in view.body.iter().enumerate() {
            let focused = view.focus == Some(index);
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
            let action = matches!(
                view.body_widgets.get(index),
                Some(view::PanelWidget::Action { .. })
            );
            let inset = widget_inset(view, index, scale);
            let width = (igGetContentRegionAvail().x - inset).max(1.0);
            let row_height = body_row_height(view, index, width, scale);
            if !matches!(
                view.body_widgets.get(index),
                Some(view::PanelWidget::Choice { .. } | view::PanelWidget::Field { .. })
            ) {
                style::design::surface(
                    row_height,
                    scale,
                    if action {
                        palette::action()
                    } else {
                        accent(view)
                    },
                    focused,
                );
            }
            if inset > 0.0 { igIndent(6.0 * scale); }
            if action {
                draw_icon(
                    action_icon(line),
                    scale,
                    if focused {
                        accent(view)
                    } else {
                        palette::action()
                    },
                );
                igIndent(inset - 6.0 * scale);
            }
            match view.body_widgets.get(index) {
                Some(
                    view::PanelWidget::Choice { label, value }
                    | view::PanelWidget::Field { label, value },
                ) => {
                    style::design::choice(label, value, None, false, focused, scale, accent(view));
                }
                Some(view::PanelWidget::Action { label }) => {
                    style::design::button(label, focused, scale, palette::action());
                }
                Some(view::PanelWidget::Toggle { label, enabled }) => {
                    style::design::toggle(label, *enabled, width)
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
            igPopFont();
        }
    }
    igEndChild();
    if overflow && notice_height > 0.0 {
        igPushFont(std::ptr::null_mut(), size);
        section(if view.popup_scroll == 8 { c"More above" } else { notice }, palette::warning());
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
    push_style_spacing(ImGuiStyleVar_WindowPadding as _, 12.0 * scale, 8.0 * scale);
    igPushStyleColor_Vec4(ImGuiCol_WindowBg as _, palette::surface(0.96));
    igPushStyleColor_Vec4(
        ImGuiCol_Text as _,
        if enabled {
            palette::success()
        } else {
            palette::muted()
        },
    );
    style::design::push_theme(palette::success(), scale);
    if igBegin(
        c"##kirby_assist_master".as_ptr(),
        std::ptr::null_mut(),
        OVERLAY_FLAGS,
    ) {
        card_text(if enabled {
            c"Kirby Assist ON"
        } else {
            c"Kirby Assist OFF"
        });
    }
    igEnd();
    style::design::pop_theme();
    igPopStyleColor(2);
    igPopStyleVar(2);
    igPopFont();
}
