//! Compact match overlay for page context and selectable option rows.
//! Technical: Provides the bounded renderer for in-match lightweight pages.
//! Plain English: This module draws the smaller menu shown during a match.
use super::{color, Snapshot};
use imgui_api::bindings::*;

#[path = "design.rs"]
pub(super) mod design;

// Shared by the full card and compact renderer; keep status separate from focus.
pub(super) mod palette {
    use super::{color, ImVec4_c};
    pub(crate) fn surface(alpha: f32) -> ImVec4_c {
        color(0.035, 0.052, 0.085, alpha)
    }
    pub(crate) fn border() -> ImVec4_c {
        color(0.25, 0.36, 0.50, 0.70)
    }
    pub(crate) fn text() -> ImVec4_c {
        color(0.90, 0.93, 0.98, 1.0)
    }
    pub(crate) fn muted() -> ImVec4_c {
        color(0.66, 0.72, 0.82, 1.0)
    }
    #[cfg(test)]
    pub(crate) fn focus() -> ImVec4_c {
        color(1.0, 0.86, 0.92, 1.0)
    }
    pub(crate) fn value() -> ImVec4_c {
        color(0.98, 0.79, 0.51, 1.0)
    }
    pub(crate) fn action() -> ImVec4_c {
        color(0.80, 0.70, 1.0, 1.0)
    }
    pub(crate) fn success() -> ImVec4_c {
        color(0.53, 0.89, 0.68, 1.0)
    }
    pub(crate) fn warning() -> ImVec4_c {
        color(1.0, 0.74, 0.40, 1.0)
    }
    pub(crate) fn error() -> ImVec4_c {
        color(1.0, 0.57, 0.59, 1.0)
    }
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
        design::surface(height, scale, color(rgb.0, rgb.1, rgb.2, 1.0), false);
        igIndent(height * 0.8);
        igTextUnformatted(label.as_ptr(), std::ptr::null());
        igUnindent(height * 0.8);
    }
    igEnd();
    igPopStyleColor(2);
    igPopStyleVar(2);
    igPopFont();
}

/// Compatibility entry point; every menu uses the same bounded renderer.
pub(super) unsafe fn draw(view: &Snapshot, display: ImVec2_c, scale: f32) {
    if view.lightweight {
        super::draw_card(view, display, scale);
    }
}
