use super::{color, palette, value_tint};
use imgui_api::bindings::*;
use std::ffi::CStr;

pub(super) unsafe fn text(label: &CStr, tint: ImVec4_c) {
    igPushStyleColor_Vec4(ImGuiCol_Text as _, tint);
    igPushTextWrapPos(0.0);
    igTextUnformatted(label.as_ptr(), std::ptr::null());
    igPopTextWrapPos();
    igPopStyleColor(1);
}

pub(crate) unsafe fn surface(height: f32, scale: f32, tint: ImVec4_c, selected: bool) {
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

pub(crate) unsafe fn toggle(label: &CStr, enabled: bool) {
    text(label, palette::text());
    let height = igGetTextLineHeightWithSpacing() * 0.8;
    let p = igGetCursorScreenPos();
    let tint = value_tint(Some(enabled), false);
    let draw = igGetWindowDrawList();
    ImDrawList_AddRectFilled(
        draw,
        p,
        ImVec2_c {
            x: p.x + height * 2.0,
            y: p.y + height,
        },
        igGetColorU32_Vec4(color(tint.x, tint.y, tint.z, 0.3)),
        height * 0.5,
        0 as _,
    );
    let x = p.x + if enabled { height * 1.1 } else { height * 0.1 };
    ImDrawList_AddRectFilled(
        draw,
        ImVec2_c {
            x,
            y: p.y + height * 0.1,
        },
        ImVec2_c {
            x: x + height * 0.8,
            y: p.y + height * 0.9,
        },
        igGetColorU32_Vec4(tint),
        height * 0.4,
        0 as _,
    );
    igIndent(height * 2.4);
    text(if enabled { c"ON" } else { c"OFF" }, tint);
    igUnindent(height * 2.4);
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
    label + value + 2.0 * scale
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
    let height = choice_height(label, value, width, scale);
    surface(height, scale, accent, selected);
    igIndent(6.0 * scale);
    if let Some(enabled) = enabled {
        toggle(label, enabled);
    } else {
        text(label, if selected { accent } else { palette::muted() });
        let p = igGetCursorScreenPos();
        let available = igGetContentRegionAvail().x.max(1.0);
        let value_height = igCalcTextSize(
            value.as_ptr(),
            std::ptr::null(),
            false,
            (available - 24.0 * scale).max(1.0),
        )
        .y;
        ImDrawList_AddRectFilled(
            igGetWindowDrawList(),
            p,
            ImVec2_c {
                x: p.x + available,
                y: p.y + value_height,
            },
            igGetColorU32_Vec4(color(0.03, 0.05, 0.09, 0.45)),
            4.0 * scale,
            0 as _,
        );
        let arrow = if action { c">" } else { c"<>" };
        text(arrow, if selected { accent } else { palette::muted() });
        igSameLine(0.0, 4.0 * scale);
        igIndent(20.0 * scale);
        igPushTextWrapPos((igGetCursorPosX() + available - 24.0 * scale).max(1.0));
        igPushStyleColor_Vec4(ImGuiCol_Text as _, value_tint(None, action));
        igTextUnformatted(value.as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        igPopTextWrapPos();
        igUnindent(20.0 * scale);
    }
    igUnindent(6.0 * scale);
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
