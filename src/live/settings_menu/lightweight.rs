//! Compact match overlay for page context and selectable option rows.
//! Technical: Provides the bounded renderer for in-match lightweight pages.
//! Plain English: This module draws the smaller menu shown during a match.
use super::{color, Snapshot};
use imgui_api::bindings::*;
use kirby_assist_core::settings_menu::MenuSelection;
use std::ffi::CStr;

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
    pub(crate) fn focus() -> ImVec4_c {
        color(1.0, 0.86, 0.92, 1.0)
    }
    pub(crate) fn highlight() -> ImVec4_c {
        color(0.33, 0.28, 0.15, 0.65)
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

/// Draw label and cached value separately so focus never hides ON/OFF state.
pub(super) unsafe fn draw_option_line(
    line: &CStr,
    selected: bool,
    enabled: Option<bool>,
    action: bool,
) {
    let label_tint = if selected {
        palette::focus()
    } else {
        palette::text()
    };
    igPushStyleColor_Vec4(ImGuiCol_Text as _, label_tint);
    if let Some(split) = line.to_bytes().iter().position(|byte| *byte == b':') {
        let value = line.as_ptr().add(split + 1);
        igTextUnformatted(line.as_ptr(), value);
        igPopStyleColor(1);
        igSameLine(0.0, 0.0);
        igPushStyleColor_Vec4(ImGuiCol_Text as _, value_tint(enabled, action));
        igTextUnformatted(value, std::ptr::null());
    } else {
        igTextUnformatted(line.as_ptr(), std::ptr::null());
    }
    igPopStyleColor(1);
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

/// Cached controller-driven widgets; no per-frame string formatting or allocation.
pub(super) unsafe fn draw(view: &Snapshot, display: ImVec2_c, scale: f32) {
    if !view.lightweight {
        return;
    }
    let scale = scale.min((display.y / 720.0).clamp(0.65, 3.0));
    let text_size = (view.appearance.text_size as f32 * (display.y / 720.0).clamp(0.65, 3.0))
        .max(super::reference_font(display.y));
    let [width, _] = view.appearance.panel_size(display.x, display.y);
    let max_width = if view.details_open { width.min(display.x * 0.85) }
        else { width.min(text_size * 20.0 + 12.0 * scale) };
    let height = display.y * if view.details_open { 0.90 } else { 0.62 };
    let (mut position, pivot) = view.appearance.placement(display.x, display.y);
    position[0] = position[0].clamp(max_width * pivot[0], display.x - max_width * (1.0 - pivot[0]));
    position[1] = position[1].clamp(height * pivot[1], display.y - height * (1.0 - pivot[1]));
    igSetNextWindowPos(
        ImVec2_c { x: position[0], y: position[1] },
        ImGuiCond_Always as _,
        ImVec2_c { x: pivot[0], y: pivot[1] },
    );
    igSetNextWindowSize(
        ImVec2_c {
            x: max_width,
            y: height,
        },
        ImGuiCond_Always as _,
    );
    igSetNextWindowSizeConstraints(
        ImVec2_c { x: 0.0, y: 0.0 },
        ImVec2_c {
            x: max_width,
            y: display.y - 16.0 * scale,
        },
        None,
        std::ptr::null_mut(),
    );
    igPushStyleVar_Vec2(
        ImGuiStyleVar_WindowPadding as _,
        ImVec2_c {
            x: 8.0 * scale,
            y: 6.0 * scale,
        },
    );
    igPushStyleVar_Float(ImGuiStyleVar_WindowRounding as _, 10.0 * scale);
    igPushStyleVar_Float(ImGuiStyleVar_WindowBorderSize as _, 1.0 * scale);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c { x: 4.0 * scale, y: 2.0 * scale },
    );
    igPushFont(
        std::ptr::null_mut(),
        text_size,
    );
    igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::text());
    let (r, g, b) = view.appearance.surface();
    igPushStyleColor_Vec4(
        ImGuiCol_WindowBg as _,
        color(r, g, b, view.appearance.opacity as f32 / 100.0),
    );
    igPushStyleColor_Vec4(ImGuiCol_Border as _, palette::border());
    let flags = ImGuiWindowFlags_NoDecoration
        | ImGuiWindowFlags_NoScrollbar
        | ImGuiWindowFlags_AlwaysAutoResize
        | ImGuiWindowFlags_NoSavedSettings
        | ImGuiWindowFlags_NoInputs
        | ImGuiWindowFlags_NoFocusOnAppearing
        | ImGuiWindowFlags_NoBringToFrontOnFocus;
    let (r, g, b) = view.appearance.accent();
    design::push_theme(color(r, g, b, 1.0), scale);
    if igBegin(
        c"##match_selector".as_ptr(),
        std::ptr::null_mut(),
        flags as _,
    ) {
        igPushTextWrapPos(max_width - 16.0 * scale);
        let (r, g, b) = view.appearance.accent();
        igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
        igTextUnformatted(c"MATCH - [L + R3] Menu actions".as_ptr(), std::ptr::null());
        igPopStyleColor(1);
        if let Some(label) = &view.lightweight_label {
            let title = label.to_bytes();
            let icon = if view.mode == 5 { super::MenuIcon::Edit }
                else if title.windows(6).any(|part| part.eq_ignore_ascii_case(b"button")) { super::MenuIcon::Controller }
                else if title.windows(6).any(|part| part.eq_ignore_ascii_case(b"assist")) { super::MenuIcon::Assist }
                else { super::MenuIcon::Grid };
            super::icon_label(label, icon, scale, color(r, g, b, 1.0));
        }
        if view.mode == 5 {
            for (index, line) in view.body.iter().enumerate() {
                let selected = view.focus == Some(index);
                igPushID_Int(index as i32);
                design::button(line, selected, scale, color(r, g, b, 1.0));
                igPopID();
                if selected { igSetScrollHereY(0.5); }
            }
        } else if view.details_open {
            igTextUnformatted(c"DETAILS - Read only".as_ptr(), std::ptr::null());
            let help = c"[L + Up · Down] Scroll   [L + R3] Back";
            let footer = igCalcTextSize(
                help.as_ptr(),
                std::ptr::null(),
                false,
                igGetContentRegionAvail().x.max(1.0),
            )
            .y;
            draw_details(
                view,
                (igGetContentRegionAvail().y - footer - 12.0 * scale).max(1.0),
                display.y,
            );
            igTextUnformatted(help.as_ptr(), std::ptr::null());
        } else {
            if let Some(status) = &view.status {
                super::icon_label(status, super::MenuIcon::Save, scale, super::footer_tint(status));
            }
            let (start, end, focus) = view.row_window();
            if let Some(context) = view.row_context.get(focus) {
                igPushStyleColor_Vec4(ImGuiCol_Text as _, palette::muted());
                igTextUnformatted(context.as_ptr(), std::ptr::null());
                igPopStyleColor(1);
            }
            igSeparator();
            let shown = igBeginChild_Str(
                c"##compact_options".as_ptr(),
                ImVec2_c { x: 0.0, y: 0.0 },
                0 as _,
                (ImGuiWindowFlags_NoInputs
                    | ImGuiWindowFlags_NoScrollbar
                    | ImGuiWindowFlags_NoBackground) as _,
            );
            if shown {
                for value in &view.values[start..end] {
                    let selected = value.row == view.row;
                    igPushID_Int(value.row as i32);
                    design::choice(
                        &value.label, &value.value, value.enabled,
                        MenuSelection::page_link(value.row), selected, scale,
                        color(r, g, b, 1.0),
                    );
                    igPopID();
                    if selected {
                        igSetScrollHereY(0.5);
                    }
                }
            }
            igEndChild();
        }
        igPopTextWrapPos();
    }
    igEnd();
    design::pop_theme();
    igPopStyleColor(3);
    igPopStyleVar(4);
    igPopFont();
}

#[derive(Clone, Copy, Default)]
struct DetailsScroll {
    identity: Option<(u64, u64, i32)>,
    counter: i32,
    pixels: f32,
}
impl DetailsScroll {
    fn update(&mut self, identity: (u64, u64, i32), counter: i32, line: f32, maximum: f32) -> f32 {
        if self.identity != Some(identity) {
            *self = Self {
                identity: Some(identity),
                ..Self::default()
            };
        }
        let delta = counter.wrapping_sub(self.counter);
        self.counter = counter;
        self.pixels = (self.pixels.min(maximum) + delta as f32 * line).clamp(0.0, maximum);
        self.pixels
    }
}
#[cfg(not(test))]
static DETAILS_SCROLL: std::sync::Mutex<DetailsScroll> = std::sync::Mutex::new(DetailsScroll {
    identity: None,
    counter: 0,
    pixels: 0.0,
});

// Host tests model independent ImGui contexts on separate worker threads.
// Keep their viewport state with the thread-local recorder, not process-global.
#[cfg(test)]
std::thread_local! {
    static DETAILS_SCROLL: std::sync::Mutex<DetailsScroll> = std::sync::Mutex::new(DetailsScroll::default());
}

fn details_scroll_position(
    identity: (u64, u64, i32),
    counter: i32,
    line: f32,
    maximum: f32,
) -> Option<f32> {
    let update = |state: &std::sync::Mutex<DetailsScroll>| {
        state
            .try_lock()
            .ok()
            .map(|mut scroll| scroll.update(identity, counter, line, maximum))
    };
    #[cfg(test)]
    {
        DETAILS_SCROLL.with(update)
    }
    #[cfg(not(test))]
    {
        update(&DETAILS_SCROLL)
    }
}

#[cfg(test)]
pub(super) fn reset_details_scroll() {
    DETAILS_SCROLL.with(|state| {
        *state.try_lock().expect("test viewport is not rendering") = DetailsScroll::default()
    });
}

/// Read-only document: manual controller offset, never mouse input or menu mutation.
pub(super) unsafe fn draw_details(view: &Snapshot, height: f32, display_height: f32) {
    let font = (view.appearance.text_size as f32 * (display_height / 720.0).clamp(0.65, 3.0)).max(8.0);
    igPushFont(std::ptr::null_mut(), font);
    igPushStyleVar_Vec2(
        ImGuiStyleVar_ItemSpacing as _,
        ImVec2_c {
            x: 2.0,
            y: font * 0.2,
        },
    );
    let shown = igBeginChild_Str(
        c"##page_details".as_ptr(),
        ImVec2_c {
            x: 0.0,
            y: height.max(font),
        },
        0 as _,
        (ImGuiWindowFlags_NoInputs
            | ImGuiWindowFlags_NoScrollbar
            | ImGuiWindowFlags_NoBackground
            | ImGuiWindowFlags_NoSavedSettings) as _,
    );
    if shown {
        igPushTextWrapPos(0.0);
        let start = igGetCursorPosY();
        igTextUnformatted(
            c"Read only. Page commands below apply after leaving Details.".as_ptr(),
            std::ptr::null(),
        );
        for line in &view.details_reader {
            let bytes = line.to_bytes();
            let command = bytes.starts_with(b"[") && bytes.ends_with(b"]");
            let heading = !bytes.is_empty() && bytes.iter().any(u8::is_ascii_alphabetic)
                && !bytes.iter().any(u8::is_ascii_lowercase);
            let (r, g, b) = view.appearance.accent();
            let tint = if command { palette::action() }
                else if heading { color(r, g, b, 1.0) }
                else { palette::text() };
            if heading || command {
                let height = igCalcTextSize(line.as_ptr(), std::ptr::null(), false, igGetContentRegionAvail().x.max(1.0)).y;
                design::surface(height, display_height / 720.0, tint, false);
            }
            design::text(line, tint);
        }
        let content = (igGetCursorPosY() - start).max(0.0);
        let maximum = (content - (height - start * 2.0).max(font)).max(0.0);
        if let Some(pixels) = details_scroll_position(
            (view.generation, view.details_session, view.fighter),
            view.details_scroll,
            igGetTextLineHeightWithSpacing(),
            maximum,
        ) {
            igSetScrollY(pixels);
        }
        igPopTextWrapPos();
    }
    igEndChild();
    igPopStyleVar(1);
    igPopFont();
}

#[cfg(test)]
mod details_scroll_tests {
    use super::{details_scroll_position, reset_details_scroll, DetailsScroll};
    #[test]
    fn independent_host_contexts_do_not_reset_each_others_scroll() {
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let workers: Vec<_> = (0..2)
            .map(|worker| {
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    reset_details_scroll();
                    let identity = (1, 1, 15);
                    let counter = if worker == 0 { 1000 } else { -1000 };
                    assert_eq!(
                        details_scroll_position(identity, counter, 12.0, 100.0),
                        Some(if worker == 0 { 100.0 } else { 0.0 })
                    );
                    barrier.wait();
                    let next = counter + if worker == 0 { -1 } else { 1 };
                    assert_eq!(
                        details_scroll_position(identity, next, 12.0, 100.0),
                        Some(if worker == 0 { 88.0 } else { 12.0 })
                    );
                })
            })
            .collect();
        for worker in workers {
            worker.join().unwrap();
        }
    }
    #[test]
    fn overscroll_reverses_immediately_and_reopen_resets_without_closed_draw() {
        let mut scroll = DetailsScroll::default();
        let id = (3, 4, 15);
        assert_eq!(scroll.update(id, 0, 12.0, 100.0), 0.0);
        assert_eq!(scroll.update(id, 1000, 12.0, 100.0), 100.0);
        assert_eq!(scroll.update(id, 999, 12.0, 100.0), 88.0);
        assert_eq!(scroll.update(id, -1000, 12.0, 100.0), 0.0);
        assert_eq!(scroll.update(id, -999, 12.0, 100.0), 12.0);
        assert_eq!(scroll.update((3, 5, 15), 0, 12.0, 100.0), 0.0);
        scroll.counter = i32::MAX;
        assert_eq!(scroll.update((3, 5, 15), i32::MIN, 12.0, 100.0), 12.0);
    }
}
