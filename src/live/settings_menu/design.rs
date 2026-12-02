use super::{color, palette, value_tint};
use imgui_api::bindings::*;
use std::ffi::CStr;

#[path = "layout.rs"]
mod layout;

unsafe fn control_width() -> f32 {
    layout::control_width(igGetContentRegionAvail().x, igGetTextLineHeight())
}

pub(crate) unsafe fn compact_button(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let width = igGetContentRegionAvail().x.max(1.0);
    let start = igGetCursorPosY();
    let height = button_height(label, width, scale) - 8.0 * scale;
    igPushStyleColor_Vec4(ImGuiCol_Button as _, color(tint.x, tint.y, tint.z, if selected { 0.28 } else { 0.09 }));
    igButton(c"##compact".as_ptr(), ImVec2_c { x: width, y: height });
    let end = igGetCursorPosY();
    igSetCursorPosY(start + 2.0 * scale);
    igIndent(6.0 * scale);
    text(label, if selected { tint } else { palette::text() });
    igUnindent(6.0 * scale);
    finish_cursor(end);
    igPopStyleColor(1);
}

pub(super) unsafe fn text(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igPushTextWrapPos(0.0);
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
}

pub(crate) unsafe fn surface(height: f32, scale: f32, tint: ImVec4_c, selected: bool) {
    surface_width(height, igGetContentRegionAvail().x.max(1.0), scale, tint, selected);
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
            if selected { 0.18 } else { 0.055 },
        )),
        7.0 * scale,
        0 as _,
    );
    if selected {
        ImDrawList_AddRectFilled(
            draw,
            p,
            ImVec2_c {
                x: p.x + 3.0 * scale,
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
pub(crate) unsafe fn toggle(label: &CStr, enabled: bool) {
    text(label, palette::text());
    let tint = value_tint(Some(enabled), false);
    igPushStyleColor_Vec4(ImGuiCol_CheckMark as _, tint);
    let mut checked = enabled;
    igCheckbox(c"##toggle".as_ptr(), &mut checked);
    igSameLine(0.0, 8.0);
    text(if enabled { c"ON" } else { c"OFF" }, tint);
    igPopStyleColor(1);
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
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false, (width - 12.0 * scale).max(1.0)).y
        + 12.0 * scale
}

pub(crate) unsafe fn field_height(label: &CStr, value: &CStr, width: f32, scale: f32) -> f32 {
    let width = layout::control_width(width, igGetTextLineHeight());
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width.max(1.0)).y
        + igGetTextLineHeightWithSpacing() - igGetTextLineHeight()
        + igCalcTextSize(value.as_ptr(), std::ptr::null(), false, (width - 12.0 * scale).max(1.0)).y
        + 8.0 * scale
}

pub(crate) unsafe fn button(label: &CStr, selected: bool, scale: f32, tint: ImVec4_c) {
    let width = igGetContentRegionAvail().x.max(1.0);
    let padding = 6.0 * scale;
    let height = button_height(label, width, scale);
    let start = igGetCursorPosY();
    igPushStyleColor_Vec4(ImGuiCol_Button as _, color(tint.x, tint.y, tint.z, if selected { 0.28 } else { 0.09 }));
    igButton(c"##action".as_ptr(), ImVec2_c { x: width, y: height });
    let end = igGetCursorPosY();
    igSetCursorPosY(start + padding);
    igIndent(padding);
    text(label, if selected { tint } else { palette::text() });
    igUnindent(padding);
    finish_cursor(end);
    igPopStyleColor(1);
}

pub(crate) unsafe fn field(label: &CStr, value: &CStr, scale: f32) {
    text(label, palette::muted());
    let width = control_width();
    let height = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, (width - 12.0 * scale).max(1.0)).y;
    surface_width(height + 8.0 * scale, width, scale, palette::value(), false);
    igSetCursorPosY(igGetCursorPosY() + 4.0 * scale);
    igIndent(6.0 * scale);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::value());
    igPushTextWrapPos(igGetCursorPosX() + (width - 12.0 * scale).max(1.0));
    igTextUnformatted(value.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
    igUnindent(6.0 * scale);
    finish_cursor(igGetCursorPosY() + 4.0 * scale);
}

pub(crate) unsafe fn meter(label: &CStr, value: &CStr, fraction: f32, tint: ImVec4_c) {
    text(label, palette::text());
    text(value, palette::muted());
    let mut fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    igPushStyleColor_Vec4(ImGuiCol_SliderGrab as _, tint);
    igSetNextItemWidth(control_width());
    igSliderFloat(c"##value".as_ptr(), &mut fraction, 0.0, 1.0, c"".as_ptr(), ImGuiSliderFlags_NoInput as _);
    igPopStyleColor(1);
}

pub(crate) unsafe fn push_theme(accent: ImVec4_c, scale: f32) {
    for (slot, tint) in [
        (ImGuiCol_FrameBg, color(0.12, 0.15, 0.21, 1.0)),
        (ImGuiCol_Button, color(accent.x, accent.y, accent.z, 0.14)),
        (ImGuiCol_Header, color(accent.x, accent.y, accent.z, 0.22)),
        (ImGuiCol_CheckMark, palette::success()),
        (ImGuiCol_SliderGrab, accent),
        (ImGuiCol_PopupBg, palette::surface(0.99)),
        (ImGuiCol_TextDisabled, palette::muted()),
    ] {
        igPushStyleColor_Vec4(slot as _, tint);
    }
    igPushStyleVar_Float(ImGuiStyleVar_FrameRounding as _, 6.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_GrabRounding as _, 6.0 * scale);
    igPushStyleVar_Vec2(ImGuiStyleVar_FramePadding as _, ImVec2_c { x: 8.0 * scale, y: 4.0 * scale });
}

pub(crate) unsafe fn pop_theme() {
    igPopStyleVar(3);
    igPopStyleColor(7);
}

pub(crate) unsafe fn options(options: &[std::ffi::CString], selected: usize, scale: f32) {
    if options.len() < 2 { return; }
    let line = igGetTextLineHeightWithSpacing();
    let height = line * (options.len().min(4) as f32) + 8.0 * scale;
    if igGetContentRegionAvail().y < height + line { return; }
    igPushStyleColor_Vec4(ImGuiCol_Header as _, color(0.25, 0.30, 0.38, 0.25));
    if igBeginListBox(c"##options".as_ptr(), ImVec2_c { x: -1.0, y: height }) {
        let start = selected.saturating_sub(3).min(options.len().saturating_sub(7));
        for (index, option) in options.iter().enumerate().skip(start).take(7) {
            igPushID_Int(index as i32);
            let width = igGetContentRegionAvail().x.max(1.0);
            let row_height = igCalcTextSize(option.as_ptr(), std::ptr::null(), false, width).y;
            let start = igGetCursorPosY();
            igSelectable_Bool(c"##option".as_ptr(), index == selected, 0 as _, ImVec2_c { x: 0.0, y: row_height });
            let end = igGetCursorPosY();
            igSetCursorPosY(start);
            text(option, if index == selected { palette::value() } else { palette::muted() });
            // Scroll to the text item before the zero-height boundary marker.
            if index == selected { igSetScrollHereY(0.5); }
            finish_cursor(end);
            igPopID();
        }
        igEndListBox();
    }
    igPopStyleColor(1);
}

pub(crate) unsafe fn choice_height(label: &CStr, value: &CStr, width: f32, scale: f32) -> f32 {
    let label = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width.max(1.0)).y;
    let value = igCalcTextSize(
        value.as_ptr(),
        std::ptr::null(),
        false,
        (width - 24.0 * scale).max(1.0),
    )
    .y;
    label + value.max(igGetFrameHeight()) + 12.0 * scale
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
    let width = (igGetContentRegionAvail().x - 12.0 * scale).max(1.0);
    let start = igGetCursorPosY();
    let height = if enabled.is_some() {
        igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width).y
            + igGetFrameHeight() + 12.0 * scale
    } else {
        choice_height(label, value, width, scale)
    };
    surface(height, scale, accent, selected);
    igPushStyleColor_Vec4(ImGuiCol_FrameBg as _, if selected {
        color(accent.x, accent.y, accent.z, 0.20)
    } else {
        color(0.12, 0.15, 0.21, 1.0)
    });
    igIndent(6.0 * scale);
    if let Some(enabled) = enabled {
        toggle(label, enabled);
    } else {
        text(label, if selected { accent } else { palette::muted() });
        if action {
            button(value, selected, scale, accent);
        } else {
            let width = igGetContentRegionAvail().x.max(1.0);
            let fits = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, f32::MAX).x
                <= width - igGetTextLineHeightWithSpacing() * 2.0;
            if fits {
                let value_width = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, f32::MAX).x
                    + igGetFrameHeight() + 12.0 * scale;
                igSetNextItemWidth(value_width.min(width).max(1.0));
                if igBeginCombo(c"##choice".as_ptr(), value.as_ptr(), 0 as _) {
                    igEndCombo();
                }
            } else {
                text(value, value_tint(None, false));
            }
        }
    }
    igUnindent(6.0 * scale);
    igPopStyleColor(1);
    finish_cursor((start + height).max(igGetCursorPosY()));
}

pub(crate) unsafe fn rail(fraction: f32, scale: f32, tint: ImVec4_c) {
    let p = igGetCursorScreenPos();
    let width = igGetContentRegionAvail().x.max(1.0);
    let thickness = (igGetTextLineHeightWithSpacing() * 0.18).max(2.0 * scale);
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(
        draw,
        ImVec2_c {
            x: p.x,
            y: p.y - thickness,
        },
        ImVec2_c {
            x: p.x + width,
            y: p.y,
        },
        igGetColorU32_Vec4(palette::border()),
        thickness * 0.5,
        0 as _,
    );
    let fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    let end = p.x + width * fraction;
    ImDrawList_AddRectFilled(
        draw,
        ImVec2_c {
            x: p.x,
            y: p.y - thickness,
        },
        ImVec2_c { x: end, y: p.y },
        igGetColorU32_Vec4(tint),
        thickness * 0.5,
        0 as _,
    );
}
