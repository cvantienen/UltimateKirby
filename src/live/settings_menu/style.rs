//! Shared menu styling and the independent battle mode HUD.
use super::color;
use imgui_api::bindings::*;

use std::ffi::CStr;

// The render-scoped copy never touches shared menu state or allocates.
pub(super) mod palette {
    use super::{color, ImVec4_c};
    use kirby_assist_core::settings_menu::{Appearance, ThemeScheme};
    use std::cell::Cell;

    thread_local! {
        static CURRENT: Cell<ThemeScheme> = Cell::new(Appearance::default().scheme());
    }

    pub(crate) struct Scope(ThemeScheme);
    impl Drop for Scope {
        fn drop(&mut self) {
            CURRENT.with(|current| current.set(self.0));
        }
    }
    pub(crate) fn apply(appearance: Appearance) -> Scope {
        Scope(CURRENT.with(|current| current.replace(appearance.scheme())))
    }
    fn tint(select: impl FnOnce(ThemeScheme) -> (f32, f32, f32), alpha: f32) -> ImVec4_c {
        let (r, g, b) = CURRENT.with(|current| select(current.get()));
        color(r, g, b, alpha)
    }
    pub(crate) fn surface(alpha: f32) -> ImVec4_c { tint(|scheme| scheme.surface, alpha) }
    pub(crate) fn text() -> ImVec4_c { tint(|scheme| scheme.text, 1.0) }
    pub(crate) fn muted() -> ImVec4_c { tint(|scheme| scheme.muted, 1.0) }
    #[cfg(test)]
    pub(crate) fn focus() -> ImVec4_c { tint(|scheme| scheme.accent, 1.0) }
    pub(crate) fn value() -> ImVec4_c { tint(|scheme| scheme.value, 1.0) }
    pub(crate) fn action() -> ImVec4_c { tint(|scheme| scheme.accent, 1.0) }
    pub(crate) fn success() -> ImVec4_c { tint(|scheme| scheme.success, 1.0) }
    pub(crate) fn warning() -> ImVec4_c { tint(|scheme| scheme.warning, 1.0) }
    pub(crate) fn error() -> ImVec4_c { tint(|scheme| scheme.error, 1.0) }
}

pub(crate) fn value_tint(enabled: Option<bool>, action: bool) -> ImVec4_c {
    match enabled {
        Some(true) => palette::success(),
        Some(false) => palette::muted(),
        None if action => palette::action(),
        None => palette::value(),
    }
}

/// Best-effort normalized placement by configured controller slot, not a native HUD anchor.
/// The game may reorder damage panels in teams or layouts with more than four players.
pub(super) unsafe fn draw_battle_hud(
    player: u32,
    label: &'static std::ffi::CStr,
    rgb: (f32, f32, f32),
    display: ImVec2_c,
    scale: f32,
) {
    igSetNextWindowPos(
        ImVec2_c {
            x: display.x * (0.14 + 0.24 * player.min(3) as f32),
            y: display.y * 0.92,
        },
        ImGuiCond_Always as _,
        ImVec2_c { x: 0.0, y: 1.0 },
    );
    igSetNextWindowSize(ImVec2_c { x: 0.0, y: 0.0 }, ImGuiCond_Always as _);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c {
            x: 5.0 * scale,
            y: 3.0 * scale,
        },
    );
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 6.0 * scale);
    igPushFont(std::ptr::null_mut(), 13.0 * scale);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, color(rgb.0, rgb.1, rgb.2, 1.0));
    igPushStyleColor_Vec4(ImGuiCol_WindowBg as _, palette::surface(0.90));
    let flags = ImGuiWindowFlags_NoDecoration
        | ImGuiWindowFlags_NoScrollbar
        | ImGuiWindowFlags_AlwaysAutoResize
        | ImGuiWindowFlags_NoSavedSettings
        | ImGuiWindowFlags_NoInputs
        | ImGuiWindowFlags_NoFocusOnAppearing
        | ImGuiWindowFlags_NoBringToFrontOnFocus;
    if igBegin(
        c"##battle_l_mode".as_ptr(),
        std::ptr::null_mut(),
        flags as _,
    ) {
        let height = igGetTextLineHeightWithSpacing();
        let p = igGetCursorScreenPos();
        ImDrawList_AddCircleFilled(igGetWindowDrawList(),
            ImVec2_c { x: p.x + height * 0.3, y: p.y + height * 0.4 },
            height * 0.18, igGetColorU32_Vec4(color(rgb.0, rgb.1, rgb.2, 1.0)), 20);
        surface(height, scale, color(rgb.0, rgb.1, rgb.2, 1.0), false);
        igIndent(height * 0.8);
        igTextUnformatted(label.as_ptr(), std::ptr::null());
        igUnindent(height * 0.8);
    }
    igEnd();
    igPopStyleColor(2);
    igPopStyleVar(2);
    igPopFont();
}


mod layout {
    pub(super) fn button_width(available: f32, label_width: f32, padding: f32) -> f32 {
        available
            .max(1.0)
            .min((label_width + padding * 2.0).max(1.0))
    }

    pub(super) fn row_columns(available: f32, font_height: f32, gap: f32) -> Option<(f32, f32)> {
        let content = (available - gap).max(1.0);
        (content >= font_height * 14.0).then_some((content * 0.48, content * 0.52))
    }

    #[cfg(test)]
    mod tests {
        include!("../../../tests/unit/live/settings_menu/layout.rs");
    }
}


pub(super) unsafe fn text(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igPushTextWrapPos(0.0);
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
}

pub(crate) unsafe fn surface(height: f32, scale: f32, tint: ImVec4_c, selected: bool) {
    surface_width(
        height,
        igGetContentRegionAvail().x.max(1.0),
        scale,
        tint,
        selected,
    );
}

unsafe fn surface_width(height: f32, width: f32, scale: f32, tint: ImVec4_c, selected: bool) {
    let p = igGetCursorScreenPos();
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(
        draw,
        p,
        ImVec2_c {
            x: p.x + width,
            y: p.y + height,
        },
        igGetColorU32_Vec4(color(
            tint.x,
            tint.y,
            tint.z,
            if selected { 0.22 } else { 0.035 },
        )),
        2.0 * scale,
        0 as _,
    );
    // A consistent baseline separates consecutive controls at every text size.
    ImDrawList_AddRectFilled(draw,
        ImVec2_c { x: p.x, y: p.y + height - scale },
        ImVec2_c { x: p.x + width, y: p.y + height },
        igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, if selected { 0.65 } else { 0.18 })),
        0.0, 0 as _);
    if selected {
        ImDrawList_AddRectFilled(
            draw,
            p,
            ImVec2_c {
                x: p.x + 4.0 * scale,
                y: p.y + height,
            },
            igGetColorU32_Vec4(tint),
            1.5 * scale,
            0 as _,
        );
    }
}

// The mapper owns controller edits. Native widgets consume copies of its cached
// state inside NoInputs windows, never a second gamepad/mouse input path.
unsafe fn switch_width() -> f32 {
    igCalcTextSize(c"OFF".as_ptr(), std::ptr::null(), false, f32::MAX).x
        + igGetTextLineHeight() * 1.55
}

pub(crate) unsafe fn toggle_height(label: &CStr, width: f32) -> f32 {
    let line = igGetTextLineHeight();
    let space = width - switch_width() - line * 0.4;
    let stacked = space < line * 4.0;
    let label_width = if stacked { width } else { space };
    let height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, label_width.max(1.)).y;
    height.max(line) + if stacked { igGetTextLineHeightWithSpacing() } else { 0. }
}

pub(crate) unsafe fn toggle(label: &CStr, enabled: bool, width: f32) {
    let x = igGetCursorPosX();
    let line = igGetTextLineHeight();
    let switch = switch_width();
    let space = width - switch - line * 0.4;
    let stacked = space < line * 4.0;
    igPushTextWrapPos(x + if stacked { width } else { space }.max(1.));
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    let end = igGetCursorPosY();
    if !stacked {
        igSameLine(x + width - switch, 0.0);
    }
    let pos = igGetCursorScreenPos();
    let tint = value_tint(Some(enabled), false);
    let track = line * 1.25;
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(draw,
        ImVec2_c { x: pos.x, y: pos.y + line * 0.18 },
        ImVec2_c { x: pos.x + track, y: pos.y + line * 0.82 },
        igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, 0.32)), line * 0.32, 0 as _);
    let knob = pos.x + if enabled { track - line * 0.58 } else { line * 0.08 };
    ImDrawList_AddRectFilled(draw,
        ImVec2_c { x: knob, y: pos.y + line * 0.25 },
        ImVec2_c { x: knob + line * 0.5, y: pos.y + line * 0.75 },
        igGetColorU32_Vec4(tint), line * 0.25, 0 as _);
    igDummy(ImVec2_c { x: track, y: line });
    igSameLine(0., line * 0.3);
    text(if enabled { c"ON" } else { c"OFF" }, tint);
    finish_cursor(end.max(igGetCursorPosY()));
}

// SetCursorPos alone does not register an item. Ending a table cell/child
// after restoring trailing spacing otherwise trips ImGui's boundary assertion.
unsafe fn finish_cursor(y: f32) {
    igSetCursorPosY(y);
    igPushStyleVar_Vec2(ImGuiStyleVar_ItemSpacing as _, ImVec2_c { x: 0.0, y: 0.0 });
    igDummy(ImVec2_c { x: 0.0, y: 0.0 });
    igPopStyleVar(1);
}

pub(crate) unsafe fn button_height(label: &CStr, width: f32, scale: f32) -> f32 {
    igCalcTextSize(
        label.as_ptr(),
        std::ptr::null(),
        false,
        (width - 4.0 * scale).max(1.0),
    )
    .y + 4.0 * scale
}

pub(crate) unsafe fn field_height(label: &CStr, value: &CStr, width: f32, scale: f32) -> f32 {
    choice_height(label, value, width, scale)
}

pub(crate) unsafe fn button(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let padding = 2.0 * scale;
    let label_width = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    let width = layout::button_width(igGetContentRegionAvail().x, label_width, padding);
    let height = button_height(label, width, scale);
    let start = igGetCursorPosY();
    igPushStyleColor_Vec4(
        ImGuiCol_Button as _,
        color(tint.x, tint.y, tint.z, if selected { 0.28 } else { 0.09 }),
    );
    igButton(
        c"##action".as_ptr(),
        ImVec2_c {
            x: width,
            y: height,
        },
    );
    let end = igGetCursorPosY();
    igSetCursorPosY(start + padding);
    igIndent(padding);
    igPushStyleColor_Vec4(
        ImGuiCol_Text as _,
        if selected { tint } else { palette::text() },
    );
    igPushTextWrapPos(igGetCursorPosX() + (width - padding * 2.0).max(1.0));
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
    igUnindent(padding);
    finish_cursor(end);
    igPopStyleColor(1);
}

pub(crate) unsafe fn inline_text(label: &CStr, width: f32, tint: ImVec4_c) {
    let mut bytes = [0u8; 512];
    let mut length = 0;
    for character in label.to_str().unwrap_or_default().chars() {
        let mut encoded = [0; 4];
        let encoded = character.encode_utf8(&mut encoded).as_bytes();
        if length + encoded.len() >= bytes.len() { break; }
        bytes[length..length + encoded.len()].copy_from_slice(encoded);
        let next = length + encoded.len();
        bytes[next] = 0;
        if igCalcTextSize(bytes.as_ptr().cast(), std::ptr::null(), false, f32::MAX).x > width.max(1.0) {
            bytes[length] = 0;
            break;
        }
        length = next;
    }
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igTextUnformatted(bytes.as_ptr().cast(), std::ptr::null());
    igPopStyleColor(1);
}

pub(crate) unsafe fn list_item(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let inset = 6.0 * scale;
    let width = (igGetContentRegionAvail().x - inset * 2.0).max(1.0);
    let height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y;
    let start = igGetCursorPosY();
    surface(height + 2.0 * scale, scale, tint, selected);
    igIndent(inset);
    igPushTextWrapPos(igGetCursorPosX() + width);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, if selected { tint } else { palette::text() });
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopStyleColor(1);
    igPopTextWrapPos();
    igUnindent(inset);
    finish_cursor((start + height + 2.0 * scale).max(igGetCursorPosY()));
}

pub(crate) unsafe fn tab(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let width = igGetContentRegionAvail().x.max(1.0);
    let padding = 2.0 * scale;
    let height = button_height(label, width, scale);
    let start = igGetCursorPosY();
    igPushStyleColor_Vec4(ImGuiCol_Button as _, color(tint.x, tint.y, tint.z, if selected { 0.28 } else { 0.09 }));
    igButton(c"##tab".as_ptr(), ImVec2_c { x: width, y: height });
    let end = igGetCursorPosY();
    let text_width = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    igSetCursorPosY(start + padding);
    let inset = ((width - text_width) * 0.5).max(0.0);
    igIndent(inset);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, if selected { tint } else { palette::text() });
    igPushTextWrapPos(igGetCursorPosX() + (width - inset).max(1.0));
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
    igUnindent(inset);
    finish_cursor(end);
    igPopStyleColor(1);
}

pub(crate) unsafe fn push_theme(accent: ImVec4_c, scale: f32) {
    for (slot, tint) in [
        (ImGuiCol_FrameBg, color(accent.x, accent.y, accent.z, 0.13)),
        (ImGuiCol_Button, palette::surface(1.0)),
        (ImGuiCol_Header, color(accent.x, accent.y, accent.z, 0.22)),
        (ImGuiCol_CheckMark, palette::success()),
        (ImGuiCol_SliderGrab, accent),
        (ImGuiCol_PopupBg, palette::surface(0.99)),
        (ImGuiCol_TextDisabled, palette::muted()),
    ] {
        igPushStyleColor_Vec4(slot as _, tint);
    }
    igPushStyleVar_Float(ImGuiStyleVar_FrameRounding as _, 3.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_GrabRounding as _, 3.0 * scale);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_FramePadding as _,
        ImVec2_c {
            x: 4.0 * scale,
            y: 2.0 * scale,
        },
    );
}

pub(crate) unsafe fn pop_theme() {
    igPopStyleVar(3);
    igPopStyleColor(7);
}

unsafe fn choice_columns(label: &CStr, value: &CStr, width: f32, scale: f32) -> Option<(f32, f32)> {
    let gap = 8.0 * scale;
    let content = width - gap;
    let left = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    let right = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    if left + right + scale <= content {
        return Some((content - right, right));
    }
    let (first, second) = layout::row_columns(width, igGetTextLineHeight(), gap)?;
    let label_width = if left < first { left + scale } else if right < second { content - right - scale } else { first };
    Some((label_width, content - label_width))
}

pub(crate) unsafe fn choice_height(label: &CStr, value: &CStr, width: f32, scale: f32) -> f32 {
    let width = (width - 8.0 * scale).max(1.0);
    let columns = choice_columns(label, value, width, scale);
    let (label_width, value_width) = columns.unwrap_or((width, width));
    let label = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, label_width).y;
    let value = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, value_width).y;
    if columns.is_some() {
        label.max(value).max(igGetTextLineHeight()) + 4.0 * scale
    } else {
        label + igGetTextLineHeightWithSpacing() - igGetTextLineHeight()
            + value.max(igGetTextLineHeight())
            + 4.0 * scale
    }
}

// Fields are presentation only: the mapper remains the sole owner of edits and focus.
pub(crate) unsafe fn choice(
    label: &CStr,
    value: &CStr,
    enabled: Option<bool>,
    action: bool,
    selected: bool,
    scale: f32,
    accent: ImVec4_c,
) {
    let width = igGetContentRegionAvail().x.max(1.0);
    let start = igGetCursorPosY();
    let height = if enabled.is_some() {
        toggle_height(label, (width - 8.0 * scale).max(1.0))
    } else {
        choice_height(label, value, width, scale)
    };
    surface(height, scale, accent, selected);
    igIndent(6.0 * scale);
    if let Some(enabled) = enabled {
        toggle(label, enabled, (width - 8.0 * scale).max(1.0));
    } else {
        let width = (width - 8.0 * scale).max(1.0);
        let columns = choice_columns(label, value, width, scale);
        let x = igGetCursorPosX();
        let (label_width, _) = columns.unwrap_or((width, width));
        igPushTextWrapPos(x + label_width);
        igPushStyleColor_Vec4(
            ImGuiCol_Text as _,
            if selected { accent } else { palette::text() },
        );
        igTextUnformatted(label.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        igPopTextWrapPos();
        let label_end = igGetCursorPosY();
        if columns.is_some() {
            igSameLine(x + label_width + 8.0 * scale, 0.0);
        }
        let tint = value_tint(None, action);
        if let Some((_, span)) = columns {
            let p = igGetCursorScreenPos();
            let size = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, span.max(1.0));
            if size.x > 0.0 {
                ImDrawList_AddRectFilled(
                    igGetWindowDrawList(),
                    ImVec2_c { x: p.x - 3.0 * scale, y: p.y },
                    ImVec2_c { x: p.x + size.x.min(span) + 2.0 * scale, y: p.y + size.y },
                    igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, if selected { 0.16 } else { 0.08 })),
                    3.0 * scale, 0 as _,
                );
            }
        }
        igPushTextWrapPos(x + width);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
        igTextUnformatted(value.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        igPopTextWrapPos();
        finish_cursor(label_end.max(igGetCursorPosY()));
    }
    igUnindent(6.0 * scale);
    finish_cursor((start + height).max(igGetCursorPosY()));
}
