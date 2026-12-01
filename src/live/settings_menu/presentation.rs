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

#[derive(Clone, Copy)]
enum MenuIcon {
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
    let rows: [u8; 7] = match icon {
        MenuIcon::Grid => [0b11011, 0b11011, 0, 0b11011, 0b11011, 0, 0],
        MenuIcon::Controller => [0, 0b01110, 0b11111, 0b10101, 0b11111, 0b10001, 0],
        MenuIcon::Assist => [0b00100, 0b01110, 0b11111, 0b01110, 0b00100, 0, 0],
        MenuIcon::Recipe => [0b11111, 0b10001, 0b10101, 0b10001, 0b10101, 0b10001, 0b11111],
        MenuIcon::Settings => [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b01010],
        MenuIcon::Network => [0b00100, 0b01110, 0b00100, 0b11111, 0b10001, 0b11011, 0],
        MenuIcon::Logs => [0b11111, 0, 0b11110, 0, 0b11111, 0, 0b11100],
        MenuIcon::Appearance => [0b00100, 0b01110, 0b11111, 0b11111, 0b11111, 0b01110, 0],
        MenuIcon::Save => [0b11111, 0b10101, 0b11111, 0b10001, 0b10101, 0b10101, 0b11111],
        MenuIcon::Back => [0b00100, 0b01000, 0b11111, 0b01000, 0b00100, 0, 0],
        MenuIcon::Play => [0b10000, 0b11000, 0b11100, 0b11110, 0b11100, 0b11000, 0b10000],
        MenuIcon::Edit => [0b00011, 0b00110, 0b01100, 0b11000, 0b10000, 0, 0b11111],
        MenuIcon::Reset => [0b01110, 0b10001, 0b10000, 0b11100, 0b10001, 0b01110, 0],
        MenuIcon::Info => [0b00100, 0, 0b01100, 0b00100, 0b00100, 0b01110, 0],
    };
    let p = igGetCursorScreenPos();
    let pixel = (igGetTextLineHeightWithSpacing() / 9.0).max(scale);
    let draw = igGetWindowDrawList();
    for (y, row) in rows.iter().enumerate() {
        for x in 0..5 {
            if row & (1 << (4 - x)) != 0 {
                let a = ImVec2_c { x: p.x + x as f32 * pixel, y: p.y + y as f32 * pixel };
                ImDrawList_AddRectFilled(draw, a, ImVec2_c { x: a.x + pixel, y: a.y + pixel },
                    igGetColorU32_Vec4(tint), 0.0, 0 as _);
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

unsafe fn icon_label(label: &CStr, icon: MenuIcon, scale: f32, tint: ImVec4_c) {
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
unsafe fn draw_card(view: &Snapshot, display: ImVec2_c, scale: f32) {
    // Preserve the selected font size; bound the workspace and scroll its content.
    let scale = scale.min((display.y / 720.0).clamp(0.65, 3.0));
    let gap = 4.0 * scale;
    let [mut width, mut height] = view.appearance.panel_size(display.x, display.y);
    let logs = view.training_categories_active && view.training_category == MenuSelection::LOGS_CATEGORY
        && !view.training_tab_focus && !view.details_open && view.mode != 5;
    if logs {
        width = (display.x * 0.46).min(width);
        height = display.y * 0.82;
    }
    if view.details_open {
        width = (width * 1.35).min(display.x * 0.90);
        height = (height * 1.25).min(display.y * 0.90);
    }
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
    if !logs && !view.details_open {
        let content_width = (width - 12.0 * scale).max(1.0);
        let line = igGetTextLineHeightWithSpacing();
        let content = if view.training_tab_focus {
            view.categories.iter().map(|label| {
                igCalcTextSize(label.as_ptr(), std::ptr::null(), false, (content_width - line).max(1.0)).y + 2.0 * scale
            }).sum::<f32>()
        } else {
            let (start, end, _) = view.row_window();
            let rows = view.values[start..end].iter().filter(|value| view.mode == 0 || value.row == view.row)
                .map(|value| value_row_height(value, (content_width - 8.0 * scale).max(1.0), scale) + 2.0 * scale).sum::<f32>();
            let body = view.body.iter().enumerate().map(|(index, text)| {
                let width = (content_width - line).max(1.0);
                match view.body_widgets.get(index) {
                    Some(view::PanelWidget::Toggle { label, .. }) => toggle_height(label, width) + 2.0 * scale,
                    Some(view::PanelWidget::Meter { label, .. }) => igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y
                        + line + 2.0 * scale,
                    Some(view::PanelWidget::Action { label }) => igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y + 2.0 * scale,
                    _ => igCalcTextSize(text.as_ptr(), std::ptr::null(), false, width).y + 2.0 * scale,
                }
            }).sum::<f32>();
            rows + body + if view.row.slot().is_some() && !view.body.is_empty() { line * 3.0 } else { 0.0 }
        };
        let chrome = line * 4.0 + 20.0 * scale;
        height = height.min(content + chrome).max((line * 9.0 + 20.0 * scale).min(display.y * 0.85));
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
    igPopStyleVar(5);
    igPopStyleColor(7);
    igPopFont();
}

unsafe fn toggle_height(label: &CStr, width: f32) -> f32 {
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y
        + igGetTextLineHeightWithSpacing()
}

unsafe fn value_row_height(value: &view::SavedChoice, width: f32, scale: f32) -> f32 {
    let label = igCalcTextSize(value.label.as_ptr(), std::ptr::null(), false, width);
    if value.enabled.is_some() {
        return toggle_height(&value.label, width);
    }
    let value_size = igCalcTextSize(value.value.as_ptr(), std::ptr::null(), false, width);
    let label_width = igCalcTextSize(value.label.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    let value_width = igCalcTextSize(value.value.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    if label_width + value_width + 6.0 * scale <= width {
        label.y.max(value_size.y)
    } else {
        label.y + value_size.y + 2.0 * scale
    }
}

unsafe fn draw_toggle(label: &CStr, enabled: bool) {
    let height = igCalcTextSize(c"ON".as_ptr(), std::ptr::null(), false, f32::MAX).y;
    card_text(label);
    let p = igGetCursorScreenPos();
    let draw = igGetWindowDrawList();
    let tint = if enabled { palette::success() } else { palette::muted() };
    ImDrawList_AddRectFilled(
        draw, p, ImVec2_c { x: p.x + height * 2.0, y: p.y + height * 0.8 },
        igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, 0.35)), height * 0.4, 0 as _,
    );
    let x = p.x + if enabled { height * 1.2 } else { height * 0.1 };
    ImDrawList_AddRectFilled(
        draw, ImVec2_c { x, y: p.y + height * 0.1 },
        ImVec2_c { x: x + height * 0.7, y: p.y + height * 0.7 },
        igGetColorU32_Vec4(tint), height * 0.3, 0 as _,
    );
    igIndent(height * 2.3);
    section(if enabled { c"ON" } else { c"OFF" }, tint);
    igUnindent(height * 2.3);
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
    icon_label(
        if view.mode == 5 { c"MENU ACTIONS" } else { current.map_or(c"KIRBY ASSIST", |label| label.as_c_str()) },
        if view.mode == 5 { MenuIcon::Edit } else { category_icon(view.training_category as usize) },
        scale,
        accent(view),
    );
    igSpacing();
    for (index, label) in [c"Back", c"Categories", c"Actions"].iter().enumerate() {
        if index > 0 { igSameLine(0.0, 12.0 * scale); }
        section(label, if view.navigation_focus == Some(index) { accent(view) } else { palette::muted() });
    }
    igSpacing();
    let available = igGetContentRegionAvail();
    let line = igGetTextLineHeightWithSpacing();
    let footer = if view.navigation_focus.is_some() {
        c"Hold L | Left/Right Button | Down Content | R3 Activate"
    } else if view.details_open {
        c"L+D-pad Scroll | L+R3 Back"
    } else if view.training_categories_active && view.training_category == MenuSelection::LOGS_CATEGORY && !view.training_tab_focus {
        c"Hold L | Up/Down Older/Newer | Left Buttons | R3 Actions"
    } else if view.training_tab_focus {
        c"Hold L | D-pad Choose | R3 Open | - Close"
    } else if view.mode == 5 {
        c"Hold L | Up/Down Choose | R3 Run | - Close"
    } else {
        c"Hold L | Up/Down Move | Left/Right Value | R3 Select | Up at first: Buttons"
    };
    let footer_height = igCalcTextSize(
        footer.as_ptr(),
        std::ptr::null(),
        false,
        available.x.max(1.0),
    )
    .y;
    let status = view.details.iter().find(|detail| {
        let value = detail.value.to_bytes();
        value.starts_with(b"Unsaved") || value.starts_with(b"Saved") || value.starts_with(b"Save failed")
    });
    let status_height = status.map_or(0.0, |status| {
        igCalcTextSize(
            status.value.as_ptr(), std::ptr::null(), false,
            (available.x - igGetTextLineHeightWithSpacing() * 0.9).max(1.0),
        ).y + 2.0 * scale
    });
    let height = (available.y - footer_height - status_height - 6.0 * scale).max(line);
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
        if view.training_tab_focus {
            draw_categories(view, scale);
        } else if view.training_categories_active
            && view.training_category == MenuSelection::LOGS_CATEGORY
        {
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
                if let Some(value) = view.values.iter().find(|value| value.row == view.row) {
                    section(&value.line, accent(view));
                }
                section(c"SEQUENCE PREVIEW - L+Left/Right Choose | L+R3 Actions", palette::muted());
            }
            draw_recipe_body(view, display, scale);
        } else {
            draw_value_rows(view, scale);
        }
    }
    igEndChild();
    if let Some(status) = status {
        let tint = footer_tint(&status.value);
        tile((status_height - 2.0 * scale).max(line - 2.0 * scale), scale, tint, true);
        icon_label(&status.value, MenuIcon::Save, scale, tint);
    }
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
                (igGetContentRegionAvail().x - igGetTextLineHeightWithSpacing() * 0.9).max(1.0),
            )
            .y;
            tile(height, scale, accent(view), selected);
            icon_label(
                label,
                category_icon(index),
                scale,
                if selected { accent(view) } else { palette::muted() },
            );
            if selected {
                igSetScrollHereY(0.5);
            }
        }
    }
    igEndChild();
}

unsafe fn draw_logs(view: &Snapshot, scale: f32, display_height: f32) {
    section(
        if view.logging_paused { c"Recording paused - retained logs" } else { c"Recording - latest logs" },
        if view.logging_paused { palette::warning() } else { palette::success() },
    );
    igPushFont(std::ptr::null_mut(), (11.0 * display_height / 720.0).max(8.0));
    igPushStyleVar_Vec2(ImGuiStyleVar_ItemSpacing as _, ImVec2_c { x: 2.0 * scale, y: 2.0 * scale });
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
        if !crate::logging::with_runtime_logs(view.logs_offset, |line| {
            let bytes = line.to_bytes();
            let contains = |word: &[u8]| bytes.windows(word.len()).any(|part| part.eq_ignore_ascii_case(word));
            let tint = if contains(b"error") || contains(b"failed") { palette::error() }
                else if contains(b"warn") || contains(b"blocked") { palette::warning() }
                else if contains(b"saved") || contains(b"connected") { palette::success() }
                else if contains(b"input") || contains(b"frame") { palette::action() }
                else { palette::text() };
            section(line, tint);
        }) {
            card_text(c"No runtime logs available (or logger busy)");
        }
        igSetScrollHereY(1.0);
    }
    igEndChild();
    igPopStyleVar(1);
    igPopFont();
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
            let selected = value.row == view.row;
            let width = (igGetContentRegionAvail().x - 8.0 * scale).max(1.0);
            let label_size = igCalcTextSize(value.label.as_ptr(), std::ptr::null(), false, f32::MAX);
            let value_size = igCalcTextSize(value.value.as_ptr(), std::ptr::null(), false, f32::MAX);
            let inline = label_size.x + value_size.x + 6.0 * scale <= width;
            let height = value_row_height(value, width, scale);
            tile(height, scale, accent(view), selected);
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
                if inline {
                    igSameLine(0.0, 6.0 * scale);
                }
                igPushStyleColor_Vec4(
                    ImGuiCol_Text as _,
                    lightweight::value_tint(None, MenuSelection::page_link(value.row)),
                );
                card_text(&value.value);
                igPopStyleColor(1);
            }
            igPopStyleColor(1);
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
    let size = (view.appearance.text_size as f32 * (display.y / 720.0).clamp(0.65, 3.0)).max(8.0);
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
                Some(view::PanelWidget::Action { label }) => {
                    row_height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y;
                }
                Some(view::PanelWidget::Toggle { label, .. }) => {
                    row_height = toggle_height(label, width);
                }
                Some(view::PanelWidget::Meter { label, .. }) => {
                    row_height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y
                        + igGetTextLineHeightWithSpacing() + 4.0 * scale;
                }
                _ => {},
            }
            tile(row_height, scale, if action { palette::action() } else { accent(view) }, focused);
            if action {
                draw_icon(action_icon(line), scale, if focused { accent(view) } else { palette::action() });
                igIndent(inset);
            }
            match view.body_widgets.get(index) {
                Some(view::PanelWidget::Action { label }) => {
                    section(label, if focused { accent(view) } else { palette::action() });
                }
                Some(view::PanelWidget::Toggle { label, enabled }) => draw_toggle(label, *enabled),
                Some(view::PanelWidget::Meter {
                    label,
                    fraction,
                    value,
                }) => {
                    card_text(label);
                    section(value, palette::muted());
                    let p = igGetCursorScreenPos();
                    let width = igGetContentRegionAvail().x.max(1.0);
                    let thickness = (igGetTextLineHeightWithSpacing() * 0.18).max(2.0 * scale);
                    let draw = igGetWindowDrawList();
                    ImDrawList_AddRectFilled(draw, ImVec2_c { x: p.x, y: p.y - thickness },
                        ImVec2_c { x: p.x + width, y: p.y }, igGetColorU32_Vec4(palette::border()), thickness * 0.5, 0 as _);
                    ImDrawList_AddRectFilled(draw, ImVec2_c { x: p.x, y: p.y - thickness },
                        ImVec2_c { x: p.x + width * fraction.clamp(0.0, 1.0), y: p.y },
                        igGetColorU32_Vec4(accent(view)), thickness * 0.5, 0 as _);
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
                igSetScrollHereY(0.5);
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
