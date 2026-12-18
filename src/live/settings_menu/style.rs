//! Shared menu styling and the independent battle mode HUD.
use super::color;
use imgui_api::bindings::*;

#[path = "design.rs"]
pub(super) mod design;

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

