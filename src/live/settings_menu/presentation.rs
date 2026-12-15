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

// Keep the controller legend pinned even at the smallest saved panel width.
fn legend(view: &Snapshot, width: f32, line: f32) -> &CStr {
    if width < line * 22.0 || view.focus.is_some() {
        if view.actions_open {
            c"Hold L: Up/Down select | Right activate | R3 close actions | ZL/ZR pages | Minus close"
        } else if view.battle_logs {
            c"Hold L: ZL/ZR pages | Minus close"
        } else if view.focus.is_some() {
            c"Hold L: Up/Down select | Left/Right adjust | R3 actions | ZL/ZR pages | Minus close"
        } else {
            c"Hold L: D-pad adjust | R3 actions | ZL/ZR pages | Minus close"
        }
    } else {
        view.direct_controls.as_deref().unwrap_or(c"Hold L: D-pad adjust | R3 actions | ZL/ZR pages | Minus close")
    }
}

unsafe fn page_strip(view: &Snapshot, scale: f32) {
    let width = igGetContentRegionAvail().x.max(1.0);
    let line = igGetTextLineHeight();
    let count = view.categories.len();
    if count == 0 { return; }
    let active = (view.training_category as usize).min(count - 1);
    let gap = 12.0 * scale;
    let labels: f32 = view.categories.iter().map(|s| measure_text(s, f32::MAX).x).sum();
    let p = igGetCursorScreenPos();
    let draw = igGetWindowDrawList();
    let tint = accent(view);
    let full = labels + gap * count as f32 <= width && !view.training_tab_focus;
    if full {
        let space = (width - labels) / count as f32;
        let mut offset = 0.0;
        for (i, label) in view.categories.iter().enumerate() {
            let span = measure_text(label, f32::MAX).x + space;
            if i == active {
                ImDrawList_AddRectFilled(draw, ImVec2_c { x: p.x + offset, y: p.y },
                    ImVec2_c { x: p.x + offset + span, y: p.y + line },
                    igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, 0.16)), 3.0 * scale, 0 as _);
            }
            if i == 0 { igSetCursorPosX(igGetCursorPosX() + space * 0.5); }
            else { igSameLine(0.0, space); }
            section(label, if i == active { tint } else { palette::muted() });
            offset += span;
        }
    } else {
        icon_label(&view.categories[active], category_icon(active), scale, tint);
    }
    // A six-segment page index survives even when only the active title fits.
    let p = igGetCursorScreenPos();
    let span = width / count as f32;
    for i in 0..count {
        ImDrawList_AddRectFilled(draw,
            ImVec2_c { x: p.x + i as f32 * span, y: p.y },
            ImVec2_c { x: p.x + (i + 1) as f32 * span - (2.0 * scale).min(span * 0.2), y: p.y + 2.0 * scale },
            igGetColorU32_Vec4(if i == active { tint } else { color(0.45, 0.55, 0.68, 0.28) }),
            scale, 0 as _);
    }
    igDummy(ImVec2_c { x: width, y: 2.0 * scale });
    let position = measure_text(&view.position, f32::MAX).x;
    let location = measure_text(&view.location, f32::MAX).x;
    if location + position + gap + line * 1.2 <= width {
        icon_label(&view.location, category_icon(active), scale, palette::text());
        igSameLine(igGetCursorPosX() + width - position, 0.0);
        section(&view.position, tint);
    } else if view.actions_open {
        section(c"Actions", palette::action());
        if measure_text(c"Actions", f32::MAX).x + gap + position <= width {
            igSameLine(igGetCursorPosX() + width - position, 0.0);
            section(&view.position, tint);
        }
    } else if position <= width {
        section(&view.position, tint);
    }
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, _scale: f32) {
    // Keep padding and controls proportional to the selected font, not just the display.
    let text_size = view.appearance.font_size(display.y);
    let scale = text_size / 15.0;
    let gap = 6.0 * scale;
    let [width, max_height] = view.appearance.panel_size(display.x, display.y);
    igPushFont(std::ptr::null_mut(), text_size);
    let content_width = (width - (12.0 * scale).max(32.0)).max(1.0);
    let footer = legend(view, content_width, text_size);
    let log = (view.battle_logs && !view.actions_open).then(recording_lines);
    let status_height = view.status.as_ref().map_or(0.0, |text| {
        measure_text(text, (content_width - text_size * 1.2).max(1.0)).y + 4.0 * scale
    });
    let height = if let Some(rows) = &log {
        let body: f32 = rows.iter().map(|(text, _)| measure_text(text, content_width).y + 3.0 * scale).sum();
        (body + status_height + measure_text(footer, content_width).y + 2.0 * text_size + 34.0 * scale + 26.0).min(max_height)
    } else if view.mode == 1 {
        max_height
    } else {
        let rows: f32 = if view.focus.is_some() || !view.body.is_empty() {
            view.body
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let inset = widget_inset(view, index, scale);
                    body_row_height(view, index, (content_width - inset).max(1.0), scale)
                        + igGetTextLineHeightWithSpacing()
                        - igGetTextLineHeight()
                        + 4.0 * scale
                })
                .sum()
        } else {
            view.values
                .iter()
                .map(|value| value_row_height(value, content_width, scale) + 3.0 * scale
                    + if row_break(value.row) { 1.0 + 3.0 * scale } else { 0.0 })
                .sum()
        };
        (rows
            + status_height
            + igGetTextLineHeightWithSpacing()
            + measure_text(footer, content_width).y
            + 45.0 * scale + 16.0)
            .min(max_height)
    };
    for (slot, value) in [
        (ImGuiCol_WindowBg, {
            let (r, g, b) = view.appearance.surface();
            color(r, g, b, view.appearance.opacity as f32 / 100.0)
        }),
        (ImGuiCol_Border, color(0.40, 0.51, 0.65, 0.48)),
        (ImGuiCol_Separator, color(0.40, 0.51, 0.65, 0.28)),
        (ImGuiCol_Text, color(0.91, 0.94, 0.98, 1.0)),
        (ImGuiCol_FrameBg, color(0.09, 0.10, 0.12, 1.0)),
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
    push_style_spacing(ImGuiStyleVar_ItemSpacing as _, gap, 3.0 * scale);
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
unsafe fn draw_card_contents(view: &Snapshot, display: ImVec2_c, scale: f32, log: Option<&[LogLine]>) {
    page_strip(view, scale);
    if view.training_category == 2 && view.mode == 0 && view.appearance.show_help {
        use kirby_assist_core::settings_menu::MenuRow::*;
        let hint = match view.row {
            RollRules => c"R3 opens reaction rules",
            OutOfShield => c"Enables shield punishes",
            AutoGrab => c"Requires Out of shield and a target in front",
            ShieldBackup => c"Uses the configured shield backup",
            FastestPunish => c"Prefer faster Up-B during known recovery",
            GrabDodge => c"Uses predicted grab contact",
            AutoShield => c"Ledge defense has its own setting",
            AutoParry => c"Requires Auto-shield. Manual guard stays held.",
            AutoCounter => c"Uses the assigned counter binding",
            AutoReflect => c"Requires verified projectile flags",
            AutoLedge => c"Watch ledge without holding L",
            HeldLedge | AutoSpacing => c"Use the L mode swap binding to select",
            AutoTech => c"Waits for a predicted collision",
            AutoDi => c"Steers launch near the end of hitstop",
            AutoSdi => c"Flicks during early hitstop through 60%",
            AutoMash => c"Stops when the capture ends",
            ComboAssist => c"Allows configured fair and trip follow-ups",
            ManualAssist => c"Enables movement and posture tools",
            _ => c"",
        };
        if !view.actions_open && !hint.to_bytes().is_empty()
            && igGetContentRegionAvail().y > igGetTextLineHeightWithSpacing() * 7.0 {
            section(hint, palette::muted());
        }
    }
    igSeparator();
    let line = igGetTextLineHeightWithSpacing();
    let available = igGetContentRegionAvail();
    let footer = legend(view, available.x, igGetTextLineHeight());
    let footer_height = measure_text(footer, available.x.max(1.0)).y;
    let status = view.status.as_ref();
    let status_height = status.map_or(0.0, |status| {
        measure_text(
            status,
            (available.x - igGetTextLineHeightWithSpacing() * 0.9).max(1.0),
        )
        .y + 2.0 * scale
    });
    let height = (available.y - footer_height - status_height - 12.0 * scale).max(1.0);
    let shown = begin_child(c"##workspace", ImVec2_c { x: 0.0, y: height }, true);
    if shown {
        if let Some(rows) = log {
            let inner = (height - (line - igGetTextLineHeight())).max(1.0);
            if begin_child(c"##log_metrics", ImVec2_c { x: 0.0, y: inner }, true) {
                for (index, (text, tint)) in rows.iter().enumerate() {
                    if index == 0 || (index == 3 && rows.len() > 4) {
                        style::design::surface(measure_text(text, igGetContentRegionAvail().x.max(1.)).y, scale, *tint, false);
                    }
                    section(text, *tint);
                }
                follow_log_overflow(inner);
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
                section(c"SEQUENCE PREVIEW", palette::muted());
            }
            if !view.actions_open { draw_timing_preview(view, scale); }
            draw_recipe_body(view, display, scale);
        } else {
            draw_value_rows(view, scale);
        }
    }
    igEndChild();
    igSeparator();
    if let Some(status) = status {
        icon_label(status, MenuIcon::Save, scale, footer_tint(status));
    }
    section(footer, palette::muted());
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
        section(&detail.value, footer_tint(&detail.value));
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
    let tint = footer_tint(&detail.value);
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

// These dividers have no cursor index or input behavior.
fn row_break(row: kirby_assist_core::settings_menu::MenuRow) -> bool {
    use kirby_assist_core::settings_menu::MenuRow::*;
    matches!(row, DpadUp | L3Sequence | GrabDodge | AutoLedge | AutoTech | ComboAssist | TiltTurn)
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
        // Slight breaks mark related bindings without introducing selectable headers.
        for value in view.values[start..end]
            .iter()
            .filter(|v| view.mode == 0 || v.row == view.row)
        {
            if view.mode == 0 && !view.training_tab_focus && row_break(value.row) {
                igSeparator();
            }
            let selected = value.row == view.row
                && view.focus.is_none()
                && !view.training_tab_focus
                && view.mode == 0;
            let row_start = igGetCursorScreenPos().y;
            igPushID_Int(value.row as i32);
            style::design::choice(
                &value.label,
                &value.value,
                value.enabled,
                MenuSelection::page_link(value.row),
                selected,
                scale,
                accent(view),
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
        Some(view::PanelWidget::Meter { label, value, .. }) => {
            row_height = style::design::meter_height(label, value, width);
        }
        _ => {}
    }
    row_height
}

/// Scroll follows controller focus, including the full height of wrapped widgets.
unsafe fn draw_recipe_body(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let size = view.appearance.font_size(display.y);
    let notice = c"More content below; select an option to edit";
    let notice_height = if view.focus.is_none() && igGetContentRegionAvail().y > size * 4.0 {
        igPushFont(std::ptr::null_mut(), size);
        let height = measure_text(notice, igGetContentRegionAvail().x.max(1.0)).y;
        igPopFont();
        height + 3.0 * scale
    } else {
        0.0
    };
    let spacing = igGetTextLineHeightWithSpacing() - igGetTextLineHeight();
    let height = (igGetContentRegionAvail().y - spacing * 2.0 - notice_height).max(1.0);
    let mut overflow = false;
    let shown = begin_child(c"##recipe_actions", ImVec2_c { x: 0.0, y: height }, true);
    if shown {
        // These forms have no controller cursor. Keep their text readable; do
        // not imply that an inaccessible overflow can be scrolled with a mouse.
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
                Some(view::PanelWidget::Meter {
                    label,
                    fraction,
                    value,
                }) => {
                    style::design::meter(label, value, *fraction, accent(view));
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
            igSetScrollY(0.0);
            igPopStyleVar(1);
            igPopFont();
        }
    }
    igEndChild();
    if overflow && notice_height > 0.0 {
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

// The diagnostics page has no input cursor. At extreme font sizes show
// successive, slightly overlapping sections without claiming another button.
unsafe fn follow_log_overflow(height: f32) {
    use std::time::Instant;
    std::thread_local! {
        static CLOCK: std::cell::Cell<Option<(Instant, Instant)>> = const { std::cell::Cell::new(None) };
    }
    let content = igGetCursorPosY();
    let step = (height - igGetTextLineHeightWithSpacing()).max(height * 0.5);
    let overflow = (content - height).max(0.0);
    if overflow < 1.0 {
        igSetScrollY(0.0);
        CLOCK.with(|clock| clock.set(None));
        return;
    }
    let now = Instant::now();
    let page = CLOCK.with(|clock| {
        let start = clock.get().filter(|(_, previous)| now.duration_since(*previous).as_millis() < 500)
            .map_or(now, |(start, _)| start);
        clock.set(Some((start, now)));
        now.duration_since(start).as_secs() / 6
    });
    let count = (overflow / step).ceil() as u64 + 1;
    igSetScrollY(((page % count) as f32 * step).min(overflow));
}

type LogLine = (std::ffi::CString, ImVec4_c);

// Take one coherent recorder snapshot for measurement and drawing.
fn recording_lines() -> Vec<LogLine> {
    use crate::game_reader::recording::EndReason;
    let status = crate::game_reader::recording_status();
    let mut rows = Vec::with_capacity(10);
    let mut push = |text: String, tint| {
        if let Ok(text) = std::ffi::CString::new(text) { rows.push((text, tint)); }
    };
    let (message, tint) = if let Some(error) = status.startup_error {
        (error.to_owned(), palette::error())
    } else if !status.enabled {
        ("Recording disabled".to_owned(), palette::muted())
    } else if let Some(error) = status.last_error {
        (format!("SD error {error:?} ({:?}) / Retry pending", status.last_os_error), palette::error())
    } else if let Some(error) = status.capture_error {
        (error.to_owned(), palette::warning())
    } else if status.waiting_for_idle {
        ("Waiting for idle to save".to_owned(), palette::warning())
    } else if status.pending {
        ("Save pending".to_owned(), palette::action())
    } else if status.recording {
        ("Recording".to_owned(), palette::success())
    } else {
        ("Ready".to_owned(), palette::success())
    };
    push(message, tint);
    let records = status.quality.map_or(status.records, |q| q.metrics.records);
    push(format!("Saved: {}    Failed: {}    Skipped callbacks: {}", status.saved, status.failed, status.skipped), palette::text());
    push(format!("Records: {records}    Samples observed: {}", status.samples), palette::text());
    if let Some(q) = status.quality {
        let m = q.metrics;
        let (phase, tint) = match q.end_reason {
            Some(EndReason::Ended) => ("Match ended", palette::success()),
            Some(EndReason::Truncated) => ("Buffer full", palette::error()),
            Some(_) => ("Interrupted", palette::warning()),
            None => ("Current match", palette::action()),
        };
        let health = |bad| if bad { palette::warning() } else { palette::text() };
        push(format!("{phase}    Gaps {}    Longest interval {:.1} ms", m.gaps, q.longest_interval_us as f64 / 1000.0), tint);
        push(format!("Fighter samples missing {}    Incomplete {}", m.missing_fighters, q.incomplete_fighters),
            health(m.missing_fighters > 0 || q.incomplete_fighters > 0));
        push(format!("Stale {}    Duplicate {}    Out of order {}", q.stale, q.duplicate_updates, q.out_of_order),
            health(q.stale > 0 || q.duplicate_updates > 0 || q.out_of_order > 0));
        push(format!("Omitted callbacks {}    Inputs {}    Queries {}", m.omitted_callbacks, m.omitted_controllers, m.omitted_queries),
            health(m.omitted_callbacks > 0 || m.omitted_controllers > 0 || m.omitted_queries > 0));
        push(format!("Unavailable queries {}    Full buffer drops {}", m.omitted_unavailable_queries, m.dropped_on_full),
            health(m.omitted_unavailable_queries > 0 || m.dropped_on_full > 0));
    }
    push("SD: /ultimate/kirby_assist/battle_logs/".to_owned(), palette::muted());
    rows
}
