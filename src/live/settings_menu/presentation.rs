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

fn legend(view: &Snapshot) -> &CStr {
    view.control_legend()
}

const PAGE_CONTROLS: &CStr = c"L + ZL/ZR: change page    Minus: close";

fn tab_columns(width: f32, required_width: f32) -> usize {
    [6, 3, 2, 1]
        .into_iter()
        .find(|columns| width / *columns as f32 >= required_width)
        .unwrap_or(1)
}

#[cfg(test)]
#[test]
fn tab_rail_uses_smaller_grids_as_text_takes_more_space() {
    assert_eq!(tab_columns(720.0, 110.0), 6);
    assert_eq!(tab_columns(520.0, 110.0), 3);
    assert_eq!(tab_columns(240.0, 110.0), 2);
    assert_eq!(tab_columns(240.0, 150.0), 1);
}

unsafe fn page_strip(view: &Snapshot, scale: f32) {
    let line = igGetTextLineHeight();
    let width = igGetContentRegionAvail().x.max(1.0);
    if view.editor_workspace {
        icon_label(&view.location, MenuIcon::Edit, scale, accent(view));
        return;
    }
    let active = (view.training_category as usize).min(view.categories.len() - 1);
    let tint = accent(view);
    let page = view.categories.get(active).map(|label| label.as_c_str()).unwrap_or(c"Kirby Assist");

    if width < line * 35.0 && igGetContentRegionAvail().y < line * 25.0 {
        let heading = if view.actions_open || matches!(view.mode, 1 | 2 | 4) { view.location.as_c_str() } else { page };
        icon_label(heading, category_icon(active), scale, tint);
        if measure_text(heading, f32::MAX).x + measure_text(&view.position, f32::MAX).x + line * 2.0 < width {
            igSameLine(0.0, line * 0.5);
            section(&view.position, palette::muted());
        }
        return;
    }

    let required = view.categories.iter().map(|label| measure_text(label, f32::MAX).x)
        .fold(0.0_f32, f32::max) + 16.0 * scale;
    let columns = tab_columns(width, required);
    let total_height = (line + 8.0 * scale) * view.categories.len().div_ceil(columns) as f32;
    if width >= line * 23.0 && columns > 1 && (columns == 6 || total_height + line * 10.0 <= igGetContentRegionAvail().y) {
        let origin = igGetCursorScreenPos();
        let cursor = igGetCursorPosX();
        let top = igGetCursorPosY();
        let cell = width / columns as f32;
        let row = line + 8.0 * scale;
        for (index, id) in kirby_assist_core::settings_menu::MenuSelection::PAGE_ORDER.into_iter().enumerate() {
            let label = &view.categories[id as usize];
            let offset_x = (index % columns) as f32 * cell;
            let offset_y = (index / columns) as f32 * row;
            let tab_start = ImVec2_c { x: origin.x + offset_x, y: origin.y + offset_y };
            let selected = id as usize == active;
            ImDrawList_AddRectFilled(igGetWindowDrawList(), tab_start,
                ImVec2_c { x: tab_start.x + cell - 4.0 * scale, y: tab_start.y + row - 4.0 * scale },
                igGetColorU32_Vec4(if selected { color(tint.x, tint.y, tint.z, 0.24) }
                    else { color(0.10, 0.15, 0.19, 0.65) }), 5.0 * scale, 0 as _);
            igSetCursorPosX(cursor + offset_x + 6.0 * scale);
            igSetCursorPosY(top + offset_y + 3.0 * scale);
            section(label, if selected { tint } else { palette::muted() });
        }
        igSetCursorPosX(cursor);
        igSetCursorPosY(top);
        igDummy(ImVec2_c { x: width, y: total_height });
    } else {
        icon_label(page, category_icon(active), scale, tint);
    }

    let badge_width = measure_text(&view.position, f32::MAX).x;
    if measure_text(&view.location, f32::MAX).x + badge_width + 16.0 * scale <= width {
        let start = igGetCursorPosX();
        section(&view.location, palette::text());
        igSameLine(start + width - badge_width, 0.0);
        section(&view.position, tint);
    } else {
        section(&view.location, palette::text());
        section(&view.position, tint);
    }
}

/// Draws the cached panel frame, heading, content, and status within display bounds.
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, _scale: f32) {
    // Keep padding and controls proportional to the selected font, not just the display.
    let text_size = view.appearance.font_size(display.y);
    let scale = text_size / 15.0;
    let gap = 5.0 * scale;
    let [width, height] = if view.editor_workspace {
        [display.x * 0.97, display.y * 0.96]
    } else {
        view.appearance.panel_size(display.x, display.y)
    };
    igPushFont(std::ptr::null_mut(), text_size);
    let log = (view.battle_logs && !view.training_tab_focus).then(|| recording_report(view.battle_log_section));
    // Short pages fit their contents within the configured maximum height.
    let line = igGetTextLineHeightWithSpacing();
    let inside = (width - 12.0 * scale).max(1.0);
    let height = if let Some(report) = log.as_ref() {
        let lines_per_row = if inside >= line * 16.0 { 1.6 } else { 3.0 };
        height.min(line * (10.0 + report.metric_count() as f32 * lines_per_row) + 24.0 * scale)
    } else if view.mode == 0 && view.focus.is_none() && view.values.len() == 1 {
        let row = value_row_height(&view.values[0], inside, scale);
        height.min(row + line * (10.0 + view.body.len().min(8) as f32) + 24.0 * scale)
    } else { height };
    for (slot, value) in [
        (ImGuiCol_WindowBg, {
            let (r, g, b) = view.appearance.surface();
            color(r, g, b, view.appearance.opacity as f32 / 100.0)
        }),
        (ImGuiCol_Border, color(0.40, 0.55, 0.70, 0.74)),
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
    push_style_spacing(ImGuiStyleVar_ItemSpacing as _, gap, 2.0 * scale);
    push_style_spacing(ImGuiStyleVar_FramePadding as _, 4.0 * scale, 2.0 * scale);
    style::design::push_theme(accent(view), scale);
    let (mut position, pivot) = if view.editor_workspace {
        ([display.x * 0.5, display.y * 0.5], [0.5, 0.5])
    } else {
        view.appearance.placement(display.x, display.y)
    };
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
    page_strip(view, scale);
    igSeparator();
    let line = igGetTextLineHeightWithSpacing();
    let available = igGetContentRegionAvail();
    let footer = legend(view);
    let footer_height = measure_text(footer, available.x.max(1.0)).y
        + measure_text(PAGE_CONTROLS, available.x.max(1.0)).y + 4.0 * scale;
    let status = view.status.as_ref();
    let status_height = status.map_or(0.0, |status| {
        measure_text(
            status,
            (available.x - igGetTextLineHeightWithSpacing() * 0.9).max(1.0),
        )
        .y + 2.0 * scale
    });
    let item_gap = (line - igGetTextLineHeight()).max(0.0);
    let footer_gaps = item_gap * if status.is_some() { 5.0 } else { 4.0 };
    let height = (available.y - footer_height - status_height - footer_gaps - 2.0 * scale).max(1.0);
    let shown = begin_child(c"##workspace", ImVec2_c { x: 0.0, y: height }, true);
    if shown {
        draw_workspace(view, display, scale, log);
    }
    igEndChild();
    igSeparator();
    if let Some(status) = status {
        icon_label(status, MenuIcon::Save, scale, footer_tint(status));
    }
    section(footer, palette::text());
    section(PAGE_CONTROLS, palette::muted());
}

/// The command list is part of the page. R3 only transfers controller focus.
unsafe fn draw_commands(
    view: &Snapshot,
    scale: f32,
    range: std::ops::Range<usize>,
    heading: &CStr,
) {
    let tint = if view.actions_open { accent(view) } else { palette::muted() };
    section(heading, tint);
    for index in range {
        let label = &view.commands[index];
        let focused = view.command_cursor == Some(index);
        let start = igGetCursorScreenPos().y;
        igPushID_Int(index as i32);
        style::design::button(label, focused, scale, accent(view));
        igPopID();
        if focused { keep_focus_visible(start); }
    }
    if !view.actions_open { igSetScrollY(0.0); }
}

unsafe fn draw_workspace(view: &Snapshot, display: ImVec2_c, scale: f32, log: Option<&LogReport>) {
    let space = igGetContentRegionAvail();
    let line = igGetTextLineHeightWithSpacing();
    let gap = 6.0 * scale;
    let wide = space.x >= line * 26.0;
    let stacked = !wide && space.y >= line * 7.0;
    if view.training_tab_focus || view.commands.is_empty() || (!wide && !stacked && !view.actions_open) {
        draw_page(view, display, scale, log);
        return;
    }
    let target = view.commands.iter().map(|label| measure_text(label, f32::MAX).x)
        .fold(line * 8.0, f32::max) + 12.0 * scale;
    let split = view.step_start.filter(|_| wide && space.x >= 42.0 * line);
    let column = if split.is_some() { target.min(space.x * 0.24) }
        else if wide { target.min(space.x * 0.38) } else { space.x };
    let rail = if split.is_some() { column * 2.0 + gap } else { column };
    let height = if stacked {
        if view.actions_open { space.y * 0.54 } else { (line * 3.0).min(space.y * 0.36) }
    } else { space.y };
    if wide || stacked {
        let size = ImVec2_c {
            x: if wide { (space.x - gap - rail).max(1.0) } else { space.x },
            y: if wide { space.y } else { (space.y - gap - height).max(1.0) },
        };
        if begin_child(c"##page_content", size, true) {
            draw_page(view, display, scale, log);
        }
        igEndChild();
        if wide { igSameLine(0.0, gap); }
    }
    let size = ImVec2_c { x: column, y: height.max(1.0) };
    let count = view.commands.len();
    if begin_child(c"##page_commands", size, true) {
        let heading = if split.is_some() { c"Sequence" }
            else if view.actions_open { c"Commands" } else { c"R3 · Commands" };
        draw_commands(view, scale, 0..split.unwrap_or(count), heading);
    }
    igEndChild();
    if let Some(start) = split {
        igSameLine(0.0, gap);
        if begin_child(c"##step_commands", size, true) {
            draw_commands(view, scale, start..count, c"Selected step");
        }
        igEndChild();
    }
}

unsafe fn draw_page(view: &Snapshot, display: ImVec2_c, scale: f32, log: Option<&LogReport>) {
    let available = igGetContentRegionAvail();
    let height = available.y;
    let line = igGetTextLineHeightWithSpacing();
    if view.editor_workspace {
        if let Some(note) = &view.editor_note {
            section(note, palette::muted());
        }
        draw_timing_preview(view, scale);
        let space = igGetContentRegionAvail();
        if !view.draft.is_empty() && space.x >= line * 22.0 {
            let width = space.x * 0.46;
            let gap = 6.0 * scale;
            if begin_child(c"##sequence_draft", ImVec2_c { x: width, y: space.y.max(1.0) }, true) {
                section(c"Current sequence", palette::muted());
                for (index, text) in view.draft.iter().enumerate() {
                    let start = igGetCursorScreenPos().y;
                    let focused = view.draft_focus == Some(index);
                    section(text, if focused { accent(view) } else { palette::text() });
                    if focused { keep_focus_visible(start); }
                }
            }
            igEndChild();
            igSameLine(0.0, gap);
            if begin_child(c"##inline_tool", ImVec2_c { x: (space.x - width - gap).max(1.0), y: space.y.max(1.0) }, true) {
                draw_recipe_body(view, display, scale);
            }
            igEndChild();
        } else {
            draw_recipe_body(view, display, scale);
        }
        return;
    }
    if let Some(report) = log {
        let height = (igGetContentRegionAvail().y - 4.0 * scale).max(1.0);
        if begin_child(c"##recording_report", ImVec2_c { x: 0.0, y: height }, true) {
            draw_log_report(report, scale);
            let fraction = f32::from(view.battle_log_scroll) / f32::from(MenuSelection::BATTLE_LOG_SCROLL_STEPS);
            igSetScrollY(igGetScrollMaxY().max(0.0) * fraction.min(1.0));
        }
        igEndChild();
    } else if view.mode == 0
        && view.focus.is_none()
        && view.row.slot().is_some()
        && !view.body.is_empty()
        && available.x >= line * 28.0
        && height >= line * 8.0
    {
        draw_split_sequence(view, display, scale);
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
        draw_recipe_body(view, display, scale);
    } else {
        draw_value_rows(view, scale);
    }
}

/// Keeps the binding list and the selected sequence visible together.
unsafe fn draw_split_sequence(view: &Snapshot, display: ImVec2_c, scale: f32) {
    let width = igGetContentRegionAvail().x.max(1.0);
    let left = (width * 0.46).max(1.0);
    let gap = 10.0 * scale;
    let size = igGetContentRegionAvail().y.max(1.0);
    if begin_child(c"##page_bindings", ImVec2_c { x: left, y: size }, true) {
        draw_value_rows(view, scale);
    }
    igEndChild();
    igSameLine(0.0, gap);
    if begin_child(c"##page_sequence", ImVec2_c { x: (width - left - gap).max(1.0), y: size }, true) {
        icon_label(c"Sequence preview", MenuIcon::Edit, scale, accent(view));
        draw_timing_preview(view, scale);
        draw_recipe_body(view, display, scale);
    }
    igEndChild();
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
        let browsing = view.mode == 0 && !view.training_tab_focus;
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
                    MenuSelection::page_link(value.row), selected, scale, accent(view),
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
    let notice = c"More below";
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
