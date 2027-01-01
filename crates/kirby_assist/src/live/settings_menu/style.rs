//! Shared menu styling and the independent battle mode HUD.
use super::color;
use imgui_api::bindings::*;

use std::ffi::CStr;

/// Overlays never take focus, receive input or persist window settings.
pub(super) fn overlay_flags(auto_resize: bool) -> i32 {
    let mut flags = ImGuiWindowFlags_NoDecoration
        | ImGuiWindowFlags_NoScrollbar
        | ImGuiWindowFlags_NoSavedSettings
        | ImGuiWindowFlags_NoInputs
        | ImGuiWindowFlags_NoFocusOnAppearing
        | ImGuiWindowFlags_NoBringToFrontOnFocus;
    if auto_resize {
        flags |= ImGuiWindowFlags_AlwaysAutoResize;
    }
    flags as _
}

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
    pub(crate) fn row(selected: bool) -> ImVec4_c {
        tint(|scheme| if selected { scheme.selected } else { scheme.row }, 1.0)
    }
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
        ImVec2_c { x: display.x * (0.14 + 0.24 * player.min(3) as f32), y: display.y * 0.92 },
        ImGuiCond_Always as _,
        ImVec2_c { x: 0.0, y: 1.0 },
    );
    igSetNextWindowSize(ImVec2_c { x: 0.0, y: 0.0 }, ImGuiCond_Always as _);
    igPushStyleVar_Vec2(ImGuiStyleVar_WindowPadding as _, ImVec2_c { x: 5.0 * scale, y: 3.0 * scale });
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 6.0 * scale);
    igPushFont(std::ptr::null_mut(), (13.0 * scale).round());
    igPushStyleColor_Vec4(ImGuiCol_Text as _, color(rgb.0, rgb.1, rgb.2, 1.0));
    igPushStyleColor_Vec4(ImGuiCol_WindowBg as _, palette::surface(1.0));
    if igBegin(c"##battle_l_mode".as_ptr(), std::ptr::null_mut(), overlay_flags(true)) {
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
        use super::*;

        #[test]
        fn buttons_fit_labels_without_filling_the_panel() {
            assert_eq!(button_width(400.0, 80.0, 2.0), 84.0);
            assert_eq!(button_width(60.0, 80.0, 2.0), 60.0);
            assert_eq!(button_width(0.0, 80.0, 2.0), 1.0);
        }

        #[test]
        fn compact_rows_reserve_separate_label_and_value_columns() {
            let (label, value) = row_columns(300.0, 15.0, 8.0).unwrap();
            assert!((label + value + 8.0 - 300.0).abs() < 0.001);
            assert!(value > label);
            assert!(row_columns(180.0, 15.0, 8.0).is_none());
            assert!(row_columns(0.0, 15.0, 8.0).is_none());
            assert!(row_columns(300.0, 24.0, 8.0).is_none());
        }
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
    let width = igGetContentRegionAvail().x.max(1.0);
    let p = igGetCursorScreenPos();
    let draw = igGetWindowDrawList();
    let rect = |x, y, w, h, fill| ImDrawList_AddRectFilled(draw,
        ImVec2_c { x, y }, ImVec2_c { x: x + w, y: y + h },
        igGetColorU32_Vec4(fill), 0.0, 0 as _);
    let edge = scale.round().max(1.);
    rect(p.x, p.y, width, height, palette::row(selected));
    rect(p.x, p.y + height - edge, width, edge, if selected { tint } else { palette::surface(1.) });
    if selected {
        rect(p.x, p.y, (3. * scale).round(), height, tint);
        rect(p.x, p.y, width, edge, tint);
    }
}

// The mapper owns controller edits. Native widgets consume copies of its cached
// state inside NoInputs windows, never a second gamepad/mouse input path.
unsafe fn switch_width() -> f32 {
    igCalcTextSize(c"OFF".as_ptr(), std::ptr::null(), false, f32::MAX).x + igGetTextLineHeight() * 1.75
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
    let tint = if enabled { palette::success() } else { palette::muted() };
    let track = line * 1.45;
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(draw,
        ImVec2_c { x: pos.x, y: pos.y + line * 0.18 },
        ImVec2_c { x: pos.x + track, y: pos.y + line * 0.82 },
        igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, if enabled { 0.55 } else { 0.18 })), line * 0.32, 0 as _);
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
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false, (width - 4.0 * scale).max(1.0)).y + 4.0 * scale
}

#[cfg(test)]
pub(crate) use choice_height as field_height;

pub(crate) unsafe fn button(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let width = layout::button_width(igGetContentRegionAvail().x, label_width(label), 2.0 * scale);
    draw_button(c"##action", label, width, 2.0 * scale, selected, scale, tint);
}

pub(crate) unsafe fn control(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let width = igGetContentRegionAvail().x.max(1.);
    let start = igGetCursorScreenPos();
    draw_button(c"##control", label, width, 5. * scale, selected, scale, tint);
    if selected {
        let end = ImVec2_c { x: start.x + (3. * scale).max(1.), y: igGetCursorScreenPos().y.max(start.y) };
        ImDrawList_AddRectFilled(igGetWindowDrawList(), start, end, igGetColorU32_Vec4(tint), 0., 0 as _);
    }
}

unsafe fn label_width(label: &CStr) -> f32 {
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false, f32::MAX).x
}

unsafe fn draw_button(id: &CStr, label: &CStr, width: f32, inset: f32, selected: bool, scale: f32, tint: ImVec4_c) {
    let height = button_height(label, width - 2. * (inset - 2. * scale), scale);
    let start = igGetCursorPosY();
    igPushStyleColor_Vec4(ImGuiCol_Button as _, palette::row(selected));
    igButton(id.as_ptr(), ImVec2_c { x: width, y: height });
    igPopStyleColor(1);
    let end = igGetCursorPosY();
    igSetCursorPosY(start + (2.0 * scale).round());
    if inset > 0. { igIndent(inset); }
    wrapped(label, (width - inset * 2.).max(1.), if selected { tint } else { palette::text() });
    if inset > 0. { igUnindent(inset); }
    finish_cursor(end.max(igGetCursorPosY()));
}

unsafe fn wrapped(label: &CStr, width: f32, tint: ImVec4_c) {
    igPushTextWrapPos(igGetCursorPosX() + width);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopStyleColor(1);
    igPopTextWrapPos();
}

pub(crate) unsafe fn inline_text(label: &CStr, width: f32, tint: ImVec4_c) {
    if !label.to_bytes().iter().any(|b| matches!(b, b'\r' | b'\n')) && label_width(label) <= width {
        igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
        igTextUnformatted(label.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        return;
    }
    let mut bytes = [0u8; 512];
    let mut length = 0;
    for character in label.to_str().unwrap_or_default().chars() {
        let character = match character {
            '\r' => continue,
            '\n' => ' ',
            other => other,
        };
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


unsafe fn choice_columns(label: &CStr, value: &CStr, width: f32, scale: f32) -> Option<(f32, f32)> {
    let gap = 8.0 * scale;
    let content = width - gap;
    let left = label_width(label);
    let right = label_width(value);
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
    flagged: bool,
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
        if selected { igPushStyleColor_Vec4(ImGuiCol_Text as _, accent); }
        toggle(label, enabled, (width - 8.0 * scale).max(1.0));
        if selected { igPopStyleColor(1); }
    } else {
        let width = (width - 8.0 * scale).max(1.0);
        let columns = choice_columns(label, value, width, scale);
        let x = igGetCursorPosX();
        let (label_width, _) = columns.unwrap_or((width, width));
        wrapped(label, label_width, if selected { accent } else { palette::text() });
        let label_end = igGetCursorPosY();
        if columns.is_some() {
            igSameLine(x + label_width + 8.0 * scale, 0.0);
        }
        let tint = if flagged { palette::warning() } else { palette::value() };
        wrapped(value, columns.map_or(width, |(_, span)| span.max(1.)), tint);
        finish_cursor(label_end.max(igGetCursorPosY()));
    }
    igUnindent(6.0 * scale);
    finish_cursor((start + height).max(igGetCursorPosY()));
}

/// Read-only slider: the controller remains the only source of edits.
pub(crate) unsafe fn meter(label: &CStr, value: &CStr, fraction: f32, focused: bool, scale: f32) {
    choice(label, value, None, false, focused, scale, palette::action());
    let width = (igGetContentRegionAvail().x - 12.0 * scale).max(1.0);
    let p = igGetCursorScreenPos();
    let x = p.x + 6.0 * scale;
    let h = (3.0 * scale).max(2.0);
    let draw = igGetWindowDrawList();
    let tint = if focused { palette::action() } else { palette::value() };
    let fill = width * fraction;
    for (span, color) in [(width, palette::row(true)), (fill, tint)] {
        if span > 0.0 {
            ImDrawList_AddRectFilled(draw, ImVec2_c { x, y: p.y }, ImVec2_c { x: x + span, y: p.y + h },
                igGetColorU32_Vec4(color), h * 0.5, 0 as _);
        }
    }
    if focused {
        ImDrawList_AddCircleFilled(draw, ImVec2_c { x: x + fill, y: p.y + h * 0.5 }, h, igGetColorU32_Vec4(tint), 12);
    }
    igDummy(ImVec2_c { x: width, y: h });
}
