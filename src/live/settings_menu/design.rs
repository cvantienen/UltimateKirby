use super::{color, palette, value_tint};
use imgui_api::bindings::*;
use std::ffi::CStr;

mod layout {
    pub(super) fn control_width(available: f32, font_height: f32) -> f32 {
        available.max(1.0).min((font_height * 8.0).max(1.0))
    }

    pub(super) fn button_width(available: f32, label_width: f32, padding: f32) -> f32 {
        available.max(1.0).min((label_width + padding * 2.0).max(1.0))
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

        #[test]
        fn sliders_remain_bounded_in_narrow_panels() {
            assert_eq!(control_width(400.0, 20.0), 160.0);
            assert_eq!(control_width(60.0, 20.0), 60.0);
            assert_eq!(control_width(0.0, 20.0), 1.0);
        }
    }
}


unsafe fn control_width() -> f32 {
    layout::control_width(igGetContentRegionAvail().x, igGetTextLineHeight())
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
pub(crate) unsafe fn toggle_height(label: &CStr, width: f32) -> f32 {
    let state_width = igCalcTextSize(c"OFF".as_ptr(), std::ptr::null(), false, f32::MAX).x;
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false,
        (width - state_width - 12.0).max(1.0)).y.max(igGetTextLineHeight())
}

pub(crate) unsafe fn toggle(label: &CStr, enabled: bool) {
    let x = igGetCursorPosX();
    let width = igGetContentRegionAvail().x.max(1.0);
    let state = if enabled { c"ON" } else { c"OFF" };
    let state_width = igCalcTextSize(c"OFF".as_ptr(), std::ptr::null(), false, f32::MAX).x;
    igPushTextWrapPos(x + (width - state_width - 12.0).max(1.0));
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    let end = igGetCursorPosY();
    igSameLine(x + (width - state_width).max(0.0), 0.0);
    text(state, value_tint(Some(enabled), false));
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
    igCalcTextSize(label.as_ptr(), std::ptr::null(), false, (width - 4.0 * scale).max(1.0)).y
        + 4.0 * scale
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
    igPushStyleColor_Vec4(ImGuiCol_Button as _, color(tint.x, tint.y, tint.z, if selected { 0.28 } else { 0.09 }));
    igButton(c"##action".as_ptr(), ImVec2_c { x: width, y: height });
    let end = igGetCursorPosY();
    igSetCursorPosY(start + padding);
    igIndent(padding);
    igPushStyleColor_Vec4(ImGuiCol_Text as _, if selected { tint } else { palette::text() });
    igPushTextWrapPos(igGetCursorPosX() + (width - padding * 2.0).max(1.0));
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
    igUnindent(padding);
    finish_cursor(end);
    igPopStyleColor(1);
}

pub(crate) unsafe fn meter(label: &CStr, value: &CStr, fraction: f32, tint: ImVec4_c) {
    text(label, palette::text());
    let width = igGetContentRegionAvail().x;
    let value_width = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, f32::MAX).x;
    let inline = control_width() + value_width + 6.0 <= width;
    if !inline { text(value, palette::muted()); }
    let mut fraction = if fraction.is_finite() { fraction.clamp(0.0, 1.0) } else { 0.0 };
    igPushStyleColor_Vec4(ImGuiCol_SliderGrab as _, tint);
    igSetNextItemWidth(control_width());
    igSliderFloat(c"##value".as_ptr(), &mut fraction, 0.0, 1.0, c"".as_ptr(), ImGuiSliderFlags_NoInput as _);
    if inline {
        igSameLine(0.0, 6.0);
        text(value, palette::muted());
    }
    igPopStyleColor(1);
}

pub(crate) unsafe fn meter_height(label: &CStr, value: &CStr, width: f32) -> f32 {
    let label_height = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, width.max(1.0)).y;
    let value_size = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, width.max(1.0));
    let inline = layout::control_width(width, igGetTextLineHeight()) + value_size.x + 6.0 <= width;
    label_height + igGetTextLineHeightWithSpacing() - igGetTextLineHeight()
        + igGetFrameHeight().max(if inline { value_size.y } else { 0.0 })
        + if inline { 0.0 } else { value_size.y + igGetTextLineHeightWithSpacing() - igGetTextLineHeight() }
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
    igPushStyleVar_Vec2(ImGuiStyleVar_FramePadding as _, ImVec2_c { x: 4.0 * scale, y: 1.0 * scale });
}

pub(crate) unsafe fn pop_theme() {
    igPopStyleVar(3);
    igPopStyleColor(7);
}

pub(crate) unsafe fn choice_height(label: &CStr, value: &CStr, width: f32, scale: f32) -> f32 {
    let width = (width - 8.0 * scale).max(1.0);
    let columns = layout::row_columns(width, igGetTextLineHeight(), 8.0 * scale);
    let (label_width, value_width) = columns.unwrap_or((width, width));
    let label = igCalcTextSize(label.as_ptr(), std::ptr::null(), false, label_width).y;
    let value = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, value_width).y;
    if columns.is_some() {
        label.max(value).max(igGetTextLineHeight()) + 4.0 * scale
    } else {
        label + igGetTextLineHeightWithSpacing() - igGetTextLineHeight()
            + value.max(igGetTextLineHeight()) + 4.0 * scale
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
        toggle_height(label, width)
    } else {
        choice_height(label, value, width, scale)
    };
    surface(height, scale, accent, selected);
    igIndent(4.0 * scale);
    if let Some(enabled) = enabled {
        toggle(label, enabled);
    } else {
        let width = (igGetContentRegionAvail().x - 4.0 * scale).max(1.0);
        let columns = layout::row_columns(width, igGetTextLineHeight(), 8.0 * scale);
        let x = igGetCursorPosX();
        let (label_width, value_width) = columns.unwrap_or((width, width));
        igPushTextWrapPos(x + label_width);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, if selected { accent } else { palette::text() });
        igTextUnformatted(label.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        igPopTextWrapPos();
        let label_end = igGetCursorPosY();
        if columns.is_some() {
            let natural = igCalcTextSize(value.as_ptr(), std::ptr::null(), false, f32::MAX).x;
            igSameLine(x + label_width + 8.0 * scale + (value_width - natural).max(0.0), 0.0);
        }
        igPushTextWrapPos(x + width);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, value_tint(None, action));
        igTextUnformatted(value.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        igPopTextWrapPos();
        finish_cursor(label_end.max(igGetCursorPosY()));
    }
    igUnindent(4.0 * scale);
    finish_cursor((start + height).max(igGetCursorPosY()));
}
