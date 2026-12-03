//! Exercise the production snapshot builder and draw calls on the host.
//! Only ImGui is replaced with a text/stack recorder; no Switch or mod build.
#![allow(
    dead_code,
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    unexpected_cfgs
)]
extern crate self as imgui_api;
use kirby_assist_core::{
    fighter_profiles::{FighterProfile, FighterProfiles},
    native_input::*,
    sequence_config::Catalog,
    settings_menu::{MenuRow, MenuSelection, MENU_STICK_CLICK},
};
use std::{
    cell::RefCell,
    ffi::{c_char, c_void, CStr},
};
#[path = "../../../src/live/settings_menu/view.rs"]
mod view;
use view::Snapshot;
#[path = "../../../src/live/settings_menu/lightweight.rs"]
mod lightweight;
unsafe fn draw_card(snapshot: &Snapshot, display: bindings::ImVec2_c, _: f32) {
    full::render(snapshot, display.x, display.y);
}
#[derive(Default, Clone)]
struct Region {
    name: String,
    width: f32,
    height: f32,
    y: f32,
    last_start: f32,
    last_end: f32,
    scroll: f32,
    cursor_explicit: bool,
    content_max_y: f32,
}
impl Region {
    fn check_cursor_boundary(&self) {
        assert!(!self.cursor_explicit || self.y <= self.content_max_y,
            "ImGui cursor extends parent boundaries without an item: {} ({} > {})",
            self.name, self.y, self.content_max_y);
    }
    fn submit_item(&mut self, end: f32) {
        self.content_max_y = self.content_max_y.max(end);
        self.cursor_explicit = false;
    }
}
#[derive(Default)]
struct Trace {
    regions: Vec<Region>,
    finished: Vec<Region>,
    table_layout: Vec<(f32, f32, f32, f32, i32)>,
    table_weights: Vec<Vec<f32>>,
    table_names: Vec<String>,
    column_widths: Vec<(String, usize, f32)>,
    font_sizes: Vec<f32>,
    smallest_font: f32,
    spacing: f32,
    spacing_stack: Vec<f32>,
    layout_text: Vec<(String, String, f32, f32)>,
    text: Vec<String>,
    colored_text: Vec<(String, [f32; 4])>,
    color_stack: Vec<(i32, bindings::ImVec4_c)>,
    join_text: bool,
    same_line: bool,
    colors: i32,
    vars: i32,
    fonts: i32,
    wraps: i32,
    begins: usize,
    ends: usize,
    children: i32,
    tables: i32,
    ids: i32,
    clip_children: bool,
    clip_tables: bool,
    rectangles: usize,
    surfaces: Vec<[f32; 4]>,
    widgets: Vec<&'static str>,
    item_widths: Vec<f32>,
    auto_resize_tables: bool,
    button_bounds: Vec<[f32; 3]>,
    window_size: [f32; 2],
    collapse: bool,
    flags: i32,
    width: f32,
    position: [f32; 2],
}
thread_local! {static TRACE:RefCell<Trace>=RefCell::new(Trace::default());}
fn record(f: impl FnOnce(&mut Trace)) {
    TRACE.with(|t| f(&mut t.borrow_mut()));
}
fn color(x: f32, y: f32, z: f32, w: f32) -> bindings::ImVec4_c {
    bindings::ImVec4_c { x, y, z, w }
}
pub mod bindings {
    use super::*;
    #[derive(Clone, Copy)]
    pub struct ImVec2_c {
        pub x: f32,
        pub y: f32,
    }
    #[derive(Clone, Copy)]
    pub struct ImVec4_c {
        pub x: f32,
        pub y: f32,
        pub z: f32,
        pub w: f32,
    }
    pub const ImGuiCond_Always: i32 = 1;
    pub const ImGuiStyleVar_WindowPadding: i32 = 0;
    pub const ImGuiCol_Text: i32 = 0;
    pub const ImGuiCol_WindowBg: i32 = 1;
    pub const ImGuiCol_Border: i32 = 2;
    pub const ImGuiCol_Separator: i32 = 3;
    pub const ImGuiCol_FrameBg: i32 = 4;
    pub const ImGuiCol_PlotHistogram: i32 = 5;
    pub const ImGuiCol_TableRowBgAlt: i32 = 6;
    pub const ImGuiCol_CheckMark: i32 = 7;
    pub const ImGuiCol_Button: i32 = 8;
    pub const ImGuiCol_Header: i32 = 9;
    pub const ImGuiCol_SliderGrab: i32 = 10;
    pub const ImGuiCol_PopupBg: i32 = 11;
    pub const ImGuiCol_TextDisabled: i32 = 12;
    pub const ImGuiSliderFlags_NoInput: i32 = 128;
    pub const ImGuiStyleVar_FrameRounding: i32 = 5;
    pub const ImGuiStyleVar_GrabRounding: i32 = 6;
    pub const ImGuiStyleVar_WindowRounding: i32 = 1;
    pub const ImGuiStyleVar_WindowBorderSize: i32 = 2;
    pub const ImGuiStyleVar_ItemSpacing: i32 = 3;
    pub const ImGuiStyleVar_FramePadding: i32 = 4;
    pub const ImGuiWindowFlags_NoBackground: i32 = 128;
    pub const ImGuiTableFlags_RowBg: i32 = 1;
    pub const ImGuiTableFlags_BordersInnerH: i32 = 2;
    pub const ImGuiTableFlags_BordersInnerV: i32 = 4;
    pub const ImGuiTableFlags_SizingStretchSame: i32 = 4 << 13;
    pub const ImGuiTableFlags_SizingStretchProp: i32 = 3 << 13;
    pub const ImGuiTableColumnFlags_WidthStretch: i32 = 1 << 3;
    pub unsafe fn igGetTextLineHeight() -> f32 {
        TRACE.with(|t| t.borrow().font_sizes.last().copied().unwrap_or(16.0))
    }
    pub unsafe fn igTableSetupColumn(_: *const c_char, _: i32, weight: f32, _: u32) {
        record(|t| t.table_weights.last_mut().unwrap().push(weight));
    }
    pub unsafe fn igPushStyleVar_Float(_: i32, _: f32) {
        record(|t| {
            t.vars += 1;
            t.spacing_stack.push(t.spacing);
        });
    }
    pub unsafe fn igSeparator() {
        record(|t| {
            let spacing = t.spacing;
            if let Some(r) = t.regions.last_mut() {
                r.y += spacing + 1.0;
            }
        });
    }
    pub unsafe fn igSpacing() {
        record(|t| {
            let spacing = t.spacing;
            if let Some(r) = t.regions.last_mut() {
                r.y += spacing;
            }
        });
    }
    pub unsafe fn igBullet() {}
    pub unsafe fn igIndent(_: f32) {}
    pub unsafe fn igUnindent(_: f32) {}
    pub unsafe fn igPushID_Int(_: i32) {
        record(|t| t.ids += 1);
    }
    pub unsafe fn igPopID() {
        record(|t| {
            t.ids -= 1;
            assert!(t.ids >= 0);
        });
    }
    pub unsafe fn igGetContentRegionAvail() -> ImVec2_c {
        TRACE.with(|t| {
            let t = t.borrow();
            t.regions
                .last()
                .map_or(ImVec2_c { x: 600.0, y: 400.0 }, |r| ImVec2_c {
                    x: r.width,
                    y: (r.height - r.y).max(0.0),
                })
        })
    }
    pub unsafe fn igGetCursorPosX() -> f32 { 0.0 }
    pub unsafe fn igSetCursorPosX(_: f32) {}
    pub unsafe fn igGetCursorScreenPos() -> ImVec2_c {
        ImVec2_c {
            x: 0.0,
            y: igGetCursorPosY(),
        }
    }
    pub unsafe fn igGetCursorPosY() -> f32 {
        TRACE.with(|t| t.borrow().regions.last().map_or(0.0, |r| r.y))
    }
    pub unsafe fn igGetScrollY() -> f32 {
        TRACE.with(|t| t.borrow().regions.last().map_or(0.0, |r| r.scroll))
    }
    pub unsafe fn igSetScrollY(y: f32) {
        record(|t| {
            if let Some(r) = t.regions.last_mut() {
                r.scroll = y;
            }
        });
    }
    pub unsafe fn igSetScrollHereY(_: f32) {
        record(|t| {
            if let Some(r) = t.regions.last_mut() {
                r.scroll = ((r.last_start + r.last_end - r.height) * 0.5).max(0.0);
            }
        });
    }
    pub unsafe fn igGetTextLineHeightWithSpacing() -> f32 {
        TRACE.with(|t| {
            let t = t.borrow();
            t.font_sizes.last().copied().unwrap_or(16.0) + t.spacing
        })
    }
    pub unsafe fn igGetFrameHeight() -> f32 {
        TRACE.with(|t| t.borrow().font_sizes.last().copied().unwrap_or(16.0) + 4.0)
    }
    pub unsafe fn igGetWindowPos() -> ImVec2_c {
        TRACE.with(|t| {
            let position = t.borrow().position;
            ImVec2_c { x: position[0], y: position[1] }
        })
    }
    pub unsafe fn igGetWindowHeight() -> f32 {
        TRACE.with(|t| {
            let t = t.borrow();
            t.regions.last().map_or(t.window_size[1], |region| region.height)
        })
    }
    pub unsafe fn igGetWindowDrawList() -> *mut c_void {
        std::ptr::null_mut()
    }
    pub unsafe fn igGetColorU32_Vec4(_: ImVec4_c) -> u32 {
        0
    }
    pub unsafe fn ImDrawList_AddCircleFilled(_: *mut c_void, center: ImVec2_c, radius: f32, _: u32, _: i32) {
        assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite() && radius > 0.0);
    }
    pub unsafe fn ImDrawList_AddRectFilled(
        _: *mut c_void,
        a: ImVec2_c,
        b: ImVec2_c,
        _: u32,
        _: f32,
        _: i32,
    ) {
        assert!(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite());
        assert!(b.x >= a.x && b.y >= a.y);
        record(|t| t.rectangles += 1);
    }
    pub unsafe fn igCalcTextSize(
        text: *const c_char,
        _: *const c_char,
        _: bool,
        wrap: f32,
    ) -> ImVec2_c {
        let size = TRACE.with(|t| t.borrow().font_sizes.last().copied().unwrap_or(16.0));
        let text = CStr::from_ptr(text).to_str().unwrap();
        let rows = text
            .lines()
            .map(|line| {
                (line.chars().count() as f32 * size * 0.55 / wrap.max(1.0))
                    .ceil()
                    .max(1.0)
            })
            .sum::<f32>()
            .max(1.0);
        ImVec2_c {
            x: (text.chars().count() as f32 * size * 0.55).min(wrap),
            y: rows * size,
        }
    }
    pub unsafe fn igBeginChild_Str(
        name: *const c_char,
        size: ImVec2_c,
        _: i32,
        flags: i32,
    ) -> bool {
        assert!(size.y >= 0.0 && size.y.is_finite());
        assert_ne!(flags & ImGuiWindowFlags_NoInputs, 0);
        let avail = igGetContentRegionAvail();
        let mut shown = false;
        record(|t| {
            t.children += 1;
            shown = !t.clip_children;
            t.regions.push(Region {
                name: CStr::from_ptr(name).to_str().unwrap().into(),
                width: if size.x > 0.0 { size.x } else { avail.x },
                height: if size.y > 0.0 { size.y } else { avail.y },
                ..Default::default()
            });
        });
        shown
    }
    pub unsafe fn igEndChild() {
        record(|t| {
            t.children -= 1;
            assert!(t.children >= 0);
            let child = t.regions.pop().unwrap();
            child.check_cursor_boundary();
            if let Some(parent) = t.regions.last_mut() {
                parent.submit_item(parent.y + child.height);
                parent.y += child.height + t.spacing;
            }
            t.finished.push(child);
        });
    }
    pub unsafe fn igBeginTable(
        name: *const c_char,
        columns: i32,
        flags: i32,
        _: ImVec2_c,
        _: f32,
    ) -> bool {
        let mut shown = false;
        record(|t| {
            shown = !t.clip_tables;
            if shown {
                t.tables += 1;
                // Auto-resizing windows default to content-sized columns. On the
                // first frame, a width-dependent widget has no measured width.
                let content_sized = t.auto_resize_tables
                    && t.flags & ImGuiWindowFlags_AlwaysAutoResize != 0
                    && flags & (7 << 13) == 0;
                t.table_weights.push(Vec::new());
                t.table_names.push(CStr::from_ptr(name).to_string_lossy().into_owned());
                let r = t.regions.last_mut().unwrap();
                let column_width = if content_sized { 1.0 } else { r.width / columns as f32 };
                t.table_layout
                    .push((r.y, r.y, r.width, column_width, 0));
                r.width = column_width;
            }
        });
        shown
    }
    pub unsafe fn igEndTable() {
        record(|t| {
            t.tables -= 1;
            assert!(t.tables >= 0);
            let (_, max, width, _, _) = t.table_layout.pop().unwrap();
            t.table_weights.pop();
            t.table_names.pop();
            let r = t.regions.last_mut().unwrap();
            r.check_cursor_boundary();
            r.y = r.y.max(max);
            r.submit_item(r.y);
            r.width = width;
        });
    }
    pub unsafe fn igTableNextRow(_: i32, _: f32) {
        record(|t| {
            if let Some((start, max, _, _, column)) = t.table_layout.last_mut() {
                let r = t.regions.last_mut().unwrap();
                r.check_cursor_boundary();
                *max = max.max(r.y);
                *start = *max;
                r.y = *start;
                *column = 0;
            }
        });
    }
    pub unsafe fn igTableNextColumn() -> bool {
        record(|t| {
            if let Some((start, max, width, default_width, column)) = t.table_layout.last_mut() {
                let r = t.regions.last_mut().unwrap();
                r.check_cursor_boundary();
                *max = max.max(r.y);
                if *column > 0 {
                    r.y = *start;
                }
                let weights = t.table_weights.last().unwrap();
                let index = *column as usize;
                r.width = if weights.is_empty() { *default_width } else {
                    *width * weights[index % weights.len()] / weights.iter().sum::<f32>()
                };
                t.column_widths.push((t.table_names.last().unwrap().clone(), index, r.width));
                *column += 1;
            }
        });
        true
    }
    pub unsafe fn igSetCursorPosY(y: f32) {
        record(|t| { if let Some(r) = t.regions.last_mut() { r.y = y; r.cursor_explicit = true; } });
    }
    pub unsafe fn igSetNextItemWidth(width: f32) {
        assert!(width.is_finite() && width > 0.0);
        record(|t| t.item_widths.push(width));
    }
    fn widget(kind: &'static str, height: f32) {
        record(|t| {
            t.widgets.push(kind);
            let spacing = t.spacing;
            if let Some(r) = t.regions.last_mut() {
                r.last_start = r.y;
                r.submit_item(r.y + height);
                r.y += height + spacing;
                r.last_end = r.y;
            }
        });
    }
    pub unsafe fn igDummy(size: ImVec2_c) {
        assert!(size.x.is_finite() && size.y.is_finite());
        widget("dummy", size.y);
    }
    pub unsafe fn igButton(_: *const c_char, size: ImVec2_c) -> bool {
        assert!(size.x > 0.0 && size.y > 0.0);
        record(|t| t.button_bounds.push([size.x, size.y, t.regions.last().map_or(0.0, |r| r.y)]));
        widget("button", size.y);
        false
    }
    pub unsafe fn igBeginCombo(_: *const c_char, preview: *const c_char, _: i32) -> bool {
        record(|t| t.widgets.push("combo"));
        igTextUnformatted(preview, std::ptr::null());
        false
    }
    pub unsafe fn igEndCombo() { panic!("read-only combo must not open without controller state"); }
    pub unsafe fn igBeginListBox(label: *const c_char, size: ImVec2_c) -> bool {
        record(|t| t.widgets.push("listbox"));
        let shown = igBeginChild_Str(label, size, 0, ImGuiWindowFlags_NoInputs);
        if !shown { igEndChild(); }
        shown
    }
    pub unsafe fn igEndListBox() { igEndChild(); }
    pub unsafe fn igSelectable_Bool(_: *const c_char, _: bool, _: i32, size: ImVec2_c) -> bool {
        widget("selectable", size.y);
        false
    }
    pub unsafe fn igSliderFloat(_: *const c_char, value: *mut f32, min: f32, max: f32, _: *const c_char, _: i32) -> bool {
        assert!((*value).is_finite() && (min..=max).contains(&*value));
        widget("slider", igGetTextLineHeightWithSpacing());
        false
    }
    pub unsafe fn igCheckbox(_: *const c_char, _: *mut bool) -> bool {
        widget("checkbox", igGetTextLineHeightWithSpacing());
        false
    }
    pub unsafe fn igProgressBar(fraction: f32, _: ImVec2_c, label: *const c_char) {
        assert!((0.0..=1.0).contains(&fraction));
        igTextUnformatted(label, std::ptr::null());
    }
    pub const ImGuiWindowFlags_NoDecoration: i32 = 1;
    pub const ImGuiWindowFlags_NoScrollbar: i32 = 2;
    pub const ImGuiWindowFlags_AlwaysAutoResize: i32 = 4;
    pub const ImGuiWindowFlags_NoSavedSettings: i32 = 8;
    pub const ImGuiWindowFlags_NoInputs: i32 = 16;
    pub const ImGuiWindowFlags_NoFocusOnAppearing: i32 = 32;
    pub const ImGuiWindowFlags_NoBringToFrontOnFocus: i32 = 64;
    pub unsafe fn igSetNextWindowPos(position: ImVec2_c, _: i32, _: ImVec2_c) {
        record(|t| t.position = [position.x, position.y]);
    }
    pub unsafe fn igSetNextWindowSize(size: ImVec2_c, _: i32) {
        record(|t| {
            t.width = size.x;
            t.window_size = [size.x, size.y];
        });
    }
    pub unsafe fn igSetNextWindowSizeConstraints(
        _: ImVec2_c,
        _: ImVec2_c,
        _: Option<unsafe extern "C" fn()>,
        _: *mut c_void,
    ) {
    }
    pub unsafe fn igPushStyleVar_Vec2(slot: i32, value: ImVec2_c) {
        record(|t| {
            t.vars += 1;
            t.spacing_stack.push(t.spacing);
            if slot == ImGuiStyleVar_ItemSpacing {
                t.spacing = value.y;
            }
        });
    }
    pub unsafe fn igPopStyleVar(n: i32) {
        record(|t| {
            t.vars -= n;
            for _ in 0..n {
                t.spacing = t.spacing_stack.pop().unwrap();
            }
            assert!(t.vars >= 0);
        });
    }
    pub unsafe fn igPushStyleColor_Vec4(slot: i32, color: ImVec4_c) {
        record(|t| {
            t.colors += 1;
            if slot == ImGuiCol_WindowBg {
                t.surfaces.push([color.x, color.y, color.z, color.w]);
            }
            t.color_stack.push((slot, color));
        });
    }
    pub unsafe fn igPopStyleColor(n: i32) {
        record(|t| {
            t.colors -= n;
            assert!(t.colors >= 0);
            for _ in 0..n {
                t.color_stack.pop().unwrap();
            }
        });
    }
    pub unsafe fn igPushFont(_: *mut c_void, size: f32) {
        record(|t| {
            t.fonts += 1;
            t.font_sizes.push(size);
            if t.smallest_font == 0.0 || size < t.smallest_font {
                t.smallest_font = size;
            }
        });
    }
    pub unsafe fn igPopFont() {
        record(|t| {
            t.fonts -= 1;
            t.font_sizes.pop();
            assert!(t.fonts >= 0);
        });
    }
    pub unsafe fn igPushTextWrapPos(_: f32) {
        record(|t| t.wraps += 1);
    }
    pub unsafe fn igPopTextWrapPos() {
        record(|t| {
            t.wraps -= 1;
            assert!(t.wraps >= 0);
        });
    }
    pub unsafe fn igBegin(name: *const c_char, _: *mut bool, flags: i32) -> bool {
        let mut open = false;
        record(|t| {
            t.begins += 1;
            t.regions.push(Region {
                name: CStr::from_ptr(name).to_str().unwrap().into(),
                width: if t.window_size[0] > 0.0 {
                    t.window_size[0] - 32.0
                } else {
                    600.0
                },
                height: if t.window_size[1] > 0.0 {
                    t.window_size[1] - 24.0
                } else {
                    600.0
                },
                ..Default::default()
            });
            t.flags = flags;
            open = !t.collapse;
        });
        open
    }
    pub unsafe fn igEnd() {
        record(|t| {
            t.ends += 1;
            if let Some(r) = t.regions.pop() {
                r.check_cursor_boundary();
                t.finished.push(r);
            }
        });
    }
    pub unsafe fn igSameLine(offset: f32, spacing: f32) {
        record(|t| {
            t.join_text = offset == 0.0 && spacing == 0.0;
            t.same_line = true;
        });
    }
    pub unsafe fn igTextUnformatted(text: *const c_char, end: *const c_char) {
        let s = if end.is_null() {
            CStr::from_ptr(text).to_str().unwrap().to_owned()
        } else {
            std::str::from_utf8(std::slice::from_raw_parts(
                text.cast(),
                end.offset_from(text) as usize,
            ))
            .unwrap()
            .to_owned()
        };
        record(|t| {
            let tint = t
                .color_stack
                .iter()
                .rev()
                .find(|(slot, _)| *slot == ImGuiCol_Text)
                .map(|(_, c)| [c.x, c.y, c.z, c.w])
                .unwrap_or([1.0; 4]);
            let font = t.font_sizes.last().copied().unwrap_or(16.0);
            if let Some(r) = t.regions.last_mut() {
                let rows = s
                    .lines()
                    .map(|line| {
                        (line.chars().count() as f32 * font * 0.55 / r.width.max(1.0))
                            .ceil()
                            .max(1.0)
                    })
                    .sum::<f32>()
                    .max(1.0);
                let height = rows * font;
                if t.same_line {
                    r.y = r.last_start;
                }
                r.last_start = r.y;
                r.last_end = r.y + height;
                r.submit_item(r.last_end);
                t.layout_text.push((r.name.clone(), s.clone(), r.y, height));
                if !t.join_text {
                    r.y += height + t.spacing;
                }
            }
            t.colored_text.push((s.clone(), tint));
            if t.join_text {
                t.text.last_mut().unwrap().push_str(&s);
            } else {
                t.text.push(s);
            }
            t.join_text = false;
            t.same_line = false;
        });
    }
}
mod logging {
    pub struct Page {
        pub events: Vec<std::ffi::CString>,
        pub first: usize,
        pub last: usize,
        pub total: usize,
        pub newer: u64,
        pub history: bool,
    }
    pub fn runtime_log_page(offset: usize, rows: usize) -> Option<Page> {
        let count = rows.min(128 - offset.min(127));
        Some(Page {
            events: (0..count).map(|_| std::ffi::CString::new("Host diagnostic entry").unwrap()).collect(),
            first: 128 - offset.min(127) - count + 1,
            last: 128 - offset.min(127),
            total: 128,
            newer: offset as u64,
            history: offset != 0,
        })
    }
}
mod full {
    use super::*;
    use bindings::*;
    use lightweight::palette;
    use std::sync::Mutex;
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct FocusKey {
        fighter: i32,
        row: MenuRow,
        choice: usize,
        mode: u8,
        action: Option<usize>,
        revision: u64,
    }
    static LAST_FOCUS: Mutex<Option<FocusKey>> = Mutex::new(None);
    unsafe fn card_text(value: &CStr) {
        igPushTextWrapPos(0.0);
        igTextUnformatted(value.as_ptr(), std::ptr::null());
        igPopTextWrapPos();
    }
    include!("../../../src/live/settings_menu/presentation.rs");
    pub unsafe fn detail(detail: &view::Detail) {
        igBegin(c"##detail_test".as_ptr(), std::ptr::null_mut(), ImGuiWindowFlags_NoInputs);
        draw_detail(detail);
        igEnd();
    }
    pub unsafe fn toast(enabled: bool) {
        draw_master_toast(
            1.0,
            enabled,
            ImVec2_c {
                x: 1280.0,
                y: 720.0,
            },
        );
    }
    pub unsafe fn render(snapshot: &Snapshot, width: f32, height: f32) {
        draw_card(
            snapshot,
            ImVec2_c {
                x: width,
                y: height,
            },
            (height / 720.0).clamp(0.65, 3.0) * snapshot.appearance.scale as f32 / 100.0,
        );
    }
}

#[test]
fn auto_resizing_menu_keeps_navigation_horizontal_and_content_visible() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    menu.set_training_category(3);
    for category_list in [false, true] {
        menu.training_tab_focus = category_list;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            TRACE.with(|t| *t.borrow_mut() = Trace { auto_resize_tables: true, ..Trace::default() });
            unsafe { full::render(&snapshot, width, height); }
            TRACE.with(|t| {
                let t = t.borrow();
                if !category_list {
                    let navigation: Vec<_> = t.layout_text.iter().filter(|(_, text, _, _)|
                        ["Back", "Categories", "Actions"].contains(&text.as_str())).collect();
                    assert!(navigation.is_empty(), "menu links appear only when focused");
                    for (_, _, y, text_height) in &navigation {
                        assert_eq!(*y, navigation[0].2, "navigation must stay in one row");
                        assert!(*text_height < height * 0.1);
                    }
                }
                let pane = if category_list { "##categories" } else { "##menu_values" };
                let region = t.finished.iter().find(|r| r.name == pane).unwrap();
                let visible = t.layout_text.iter().filter(|(name, _, y, text_height)| {
                    name == pane && *y >= region.scroll && y + text_height <= region.scroll + region.height
                }).count();
                assert!(visible >= 4, "only {visible} visible rows in {pane}");
                assert!(t.button_bounds.iter().all(|[w, h, _]| *w > 0.0 && *h < height * 0.15));
                assert_eq!((t.colors, t.vars, t.fonts, t.wraps, t.tables), (0, 0, 0, 0, 0));
            });
        }
    }
}

#[test]
fn compact_menu_uses_one_pane_and_expands_readable_details_without_mutation() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        let before = (menu.choices, menu.revision, menu.row);
        let mut snapshot = view::build(p, &menu, false, 0).unwrap();
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { full::render(&snapshot, 1280.0, 720.0); }
        let compact = TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.window_size[0] <= 1280.0 * 0.85);
            assert!(t.window_size[1] <= 720.0 * 0.85);
            assert!(t.window_size[0] <= if category == MenuSelection::LOGS_CATEGORY as usize { 760.0 } else { 520.0 });
            assert!(t.window_size[1] <= 720.0 * if category == MenuSelection::LOGS_CATEGORY as usize { 0.82 } else { 0.72 });
            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
            assert!(t.smallest_font >= if category == MenuSelection::LOGS_CATEGORY as usize { 8.0 } else { 15.0 });
            t.window_size
        });
        snapshot.details_open = true;
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { full::render(&snapshot, 1280.0, 720.0); }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.window_size[0] >= compact[0]);
            if category != MenuSelection::LOGS_CATEGORY as usize { assert!(t.window_size[1] > compact[1]); }
            assert!(t.finished.iter().any(|r| r.name == "##page_details"));
            assert!(t.smallest_font >= 15.0);
        });
        assert_eq!(before, (menu.choices, menu.revision, menu.row));
    }
}

#[test]
fn explicit_same_line_columns_keep_separate_text_and_shared_vertical_position() {
    TRACE.with(|t| *t.borrow_mut() = Trace {
        regions: vec![Region { width: 400.0, height: 200.0, ..Region::default() }],
        ..Trace::default()
    });
    unsafe {
        bindings::igTextUnformatted(c"Binding".as_ptr(), std::ptr::null());
        bindings::igSameLine(200.0, 0.0);
        bindings::igTextUnformatted(c"Recipe".as_ptr(), std::ptr::null());
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.text, ["Binding", "Recipe"]);
        assert_eq!(t.layout_text[0].2, t.layout_text[1].2);
    });
}

#[test]
fn combined_menu_paths_scale_fonts_and_dimensions_together() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    for lightweight in [false, true] {
        let mut menu = MenuSelection::new(&p.menu_options);
        menu.unified = !lightweight;
        menu.lightweight = lightweight;
        menu.menu_hidden = false;
        if !lightweight { menu.set_training_category(3); }
        let mut measured = Vec::new();
        for scale in [50, 100] {
            menu.appearance.scale = scale;
            menu.appearance.text_size = 24;
            let snapshot = view::build(p, &menu, false, 0).unwrap();
            TRACE.with(|t| *t.borrow_mut() = Trace::default());
            unsafe {
                if lightweight { self::lightweight::draw(&snapshot, bindings::ImVec2_c { x: 1280.0, y: 720.0 }, 1.0); }
                else { full::render(&snapshot, 1280.0, 720.0); }
            }
            measured.push(TRACE.with(|t| {
                let t = t.borrow();
                assert!((t.smallest_font - menu.appearance.font_size(720.0)).abs() < 0.001);
                (t.window_size, t.smallest_font)
            }));
        }
        assert!((measured[1].1 / measured[0].1 - 2.0).abs() < 0.001);
        for axis in 0..2 {
            assert!((measured[1].0[axis] / measured[0].0[axis] - 2.0).abs() < 0.001);
        }
    }
}

#[test]
fn compact_controls_keep_labels_and_values_without_stretched_sliders() {
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        lightweight::design::toggle(c"Enable assistance", true);
        lightweight::design::meter(c"Text size", c"16 px", 0.5, color(1.0, 1.0, 1.0, 1.0));
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.item_widths.len(), 1);
        assert!(t.item_widths[0] > 0.0 && t.item_widths[0] <= 160.0);
        assert!(t.text.iter().any(|s| s == "Enable assistance"));
        assert!(t.text.iter().any(|s| s == "16 px"));
        assert!(t.text.iter().any(|s| s == "ON"));
        assert!(!t.widgets.contains(&"checkbox") && t.widgets.contains(&"slider"));
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn compact_menu_logs_render_fixed_indicators_and_clear_on_disable() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::LOGS_CATEGORY);
    if kirby_assist_core::menu_logs::enabled() { kirby_assist_core::menu_logs::toggle(); }
    for enabled in [false, true, false] {
        if kirby_assist_core::menu_logs::enabled() != enabled { kirby_assist_core::menu_logs::toggle(); }
        menu.logging_paused = !enabled;
        if enabled {
            kirby_assist_core::menu_logs::publish(kirby_assist_core::menu_logs::session(),
                kirby_assist_core::menu_logs::Indicators {
                    available: true, selected: Some(kirby_assist_core::action_owner::Owner::Counter),
                    delivered: true, ..Default::default()
                });
        }
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { full::render(&snapshot, 1280.0, 720.0); }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.text.iter().any(|text| text.starts_with(if enabled { "In-game logs: ON" } else { "In-game logs: OFF" })));
            assert_eq!(t.text.iter().any(|text| text == "Selected input owner"), enabled);
            assert!(!t.text.iter().any(|text| text.starts_with("LIVE | Events")));
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
        });
    }
}

#[test]
fn dense_pages_fit_options_and_height_aware_log_rows() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    for category in [3, MenuSelection::LOGS_CATEGORY] {
        menu.set_training_category(category);
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { full::render(&snapshot, 1280.0, 720.0); }
        TRACE.with(|t| {
            let t = t.borrow();
            let name = if category == MenuSelection::LOGS_CATEGORY { "##menu_indicators" } else { "##menu_values" };
            let region = t.finished.iter().find(|r| r.name == name).unwrap();
            let visible = t.layout_text.iter().filter(|(pane, _, y, height)| {
                pane == name && *y >= region.scroll && y + height <= region.scroll + region.height
            }).count();
            assert!(visible >= if category == MenuSelection::LOGS_CATEGORY { 2 } else { 4 }, "only {visible} visible rows in {name}");
            if category == MenuSelection::LOGS_CATEGORY {
                let drawn = t.layout_text.iter().filter(|(pane, _, _, _)| pane == name).count();
                assert_eq!(visible, drawn, "log rows must not overflow the viewport");
                assert!(t.text.iter().any(|text| text.starts_with("In-game logs:")));
                assert!(!t.text.iter().any(|text| text.starts_with("LIVE | Events")));
            }
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
        });
    }
}

#[test]
fn category_directions_choose_without_entering_and_r3_opens_every_page() {
    use kirby_assist_core::{ledge_trap::DPAD_DOWN, manual_controls::DPAD_UP};
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    input(&mut menu, p, 0, true);
    menu.set_training_category(0);
    menu.menu_hidden = false;
    menu.training_tab_focus = true;
    for category in 1..MenuSelection::TRAINING_CATEGORIES.len() as u8 {
        input(&mut menu, p, MAPPER_L, true);
        input(&mut menu, p, MAPPER_L | DPAD_DOWN, true);
        assert!(menu.training_tab_focus, "Down entered category {category}");
        assert_eq!(menu.training_category, category);
        input(&mut menu, p, MAPPER_L, true);
        input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
        assert!(!menu.training_tab_focus);
        assert!(menu.menu_actions.is_none());
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        assert!(!snapshot.training_tab_focus);
        menu_action(&mut menu, p, "Back", true);
        assert!(menu.training_tab_focus);
    }
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | DPAD_UP, true);
    assert_eq!(menu.training_category as usize, MenuSelection::TRAINING_CATEGORIES.len() - 2);
    assert!(menu.training_tab_focus);
}

#[test]
fn page_link_select_opens_directly_but_details_select_returns_to_page() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, true);
    menu.menu_hidden = false;
    menu.training_categories_active = false;
    menu.row = MenuRow::ButtonsPage;
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    assert!(menu.button_menu);
    assert!(menu.menu_actions.is_none());
    input(&mut menu, p, MAPPER_L, true);
    menu.row = MenuRow::LedgePage;
    menu.details_open = true;
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    assert!(!menu.details_open);
    assert!(menu.button_menu, "closing Details unexpectedly opened another page");
}

#[test]
fn categories_fit_content_and_highlighting_logs_does_not_expand_panel() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    input(&mut menu, p, 0, true);
    let mut sizes = Vec::new();
    for category in [0, MenuSelection::LOGS_CATEGORY] {
        menu.set_training_category(category);
        menu.training_tab_focus = true;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { full::render(&snapshot, 1280.0, 720.0); }
        TRACE.with(|t| {
            let t = t.borrow();
            sizes.push(t.window_size);
            assert!(t.window_size[1] <= 720.0 * 0.72);
            assert!(t.window_size[0] <= 1280.0 * 0.38, "category picker is unnecessarily wide");
            for category in &snapshot.categories {
                assert!(t.text.iter().any(|text| text == category.to_str().unwrap()));
            }
            assert!(!t.widgets.contains(&"button"), "categories remain controller-driven");
        });
    }
    assert_eq!(sizes[0], sizes[1]);
    menu.training_tab_focus = false;
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.window_size[0] <= 1280.0 * 0.90);
        assert!(t.window_size[1] <= 720.0 * 0.58);
        assert!(t.smallest_font >= 15.0);
    });
}

#[test]
fn directions_adjust_connection_settings_without_leaving_pages() {
    use kirby_assist_core::manual_controls::{DPAD_LEFT, DPAD_RIGHT, DPAD_UP};
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    input(&mut menu, p, 0, true);
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() as u8 {
        menu.set_training_category(category);
        for pad in [DPAD_LEFT, DPAD_RIGHT, DPAD_UP] {
            input(&mut menu, p, MAPPER_L, true);
            input(&mut menu, p, MAPPER_L | pad, true);
            assert_eq!(menu.training_category, category);
            assert!(!menu.training_tab_focus);
            if category != 5 { assert!(!menu.lan_toggle_requested && !menu.lan_receive_requested && !menu.telemetry_toggle_requested); }
        }
        menu.navigation_focus = None;
    }
    menu.set_training_category(6);
    menu.appearance_row = 7;
    let help = menu.appearance.show_help;
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | DPAD_RIGHT, true);
    assert_eq!(menu.appearance.show_help, help);
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    assert_ne!(menu.appearance.show_help, help);
    menu.appearance_row = 0;
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | DPAD_UP, true);
    assert_eq!(menu.navigation_focus, Some(0));
    assert!(!menu.training_tab_focus);
    input(&mut menu, p, MAPPER_L, true);
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    assert!(menu.training_tab_focus);
}

#[test]
fn refreshed_action_cards_keep_labels_and_one_context_hint() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    input(&mut menu, p, 0, true);
    menu.set_training_category(6);
    menu.appearance_row = 10;
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.text.iter().any(|text| text == "Save appearance"));
        assert!(t.text.iter().any(|text| text == "Restore defaults"));
        assert!(!t.text.iter().any(|text| text.contains("[L + R3] Save") || text.contains("[L + R3] Restore")));
        assert!(t.rectangles > snapshot.body.len() * 2, "icons were not drawn");
        assert_eq!(t.text.iter().filter(|text| text.starts_with("Hold L:") || text.starts_with("Hold L |")).count(), 1);
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn short_sequence_choice_list_does_not_reserve_a_third_of_the_workspace() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    input(&mut menu, p, 0, true);
    menu.set_training_category(0);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.values.retain(|value| value.row == snapshot.row);
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|t| {
        let t = t.borrow();
        let preview = t.finished.iter().find(|r| r.name == "##preview_choices").unwrap();
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(preview.height < workspace.height * 0.25);
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
    });
}

#[test]
fn menu_rejects_other_buttons_and_requires_l_for_r3_on_every_category() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let forbidden = [MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_Y, MAPPER_R, MAPPER_ZL, MAPPER_ZR, kirby_assist_core::settings_menu::MENU_L3];
    for unified in [false, true] {
        for category in 0..MenuSelection::TRAINING_CATEGORIES.len() as u8 {
            for button in forbidden {
                let mut menu = MenuSelection::new(&p.menu_options);
                menu.unified = unified;
                menu.menu_hidden = false;
                menu.set_training_category(category);
                input(&mut menu, p, MAPPER_L, true);
                let before = (menu.row, menu.choices, menu.training_category, menu.appearance, menu.recipe_editing);
                let mask = menu.input_with_editing(MAPPER_L | button, &p.menu_options, true);
                assert_eq!(mask & button, 0, "menu consumed {button:#x} in category {category}");
                assert_eq!(before, (menu.row, menu.choices, menu.training_category, menu.appearance, menu.recipe_editing));
                assert!(menu.menu_actions.is_none() && !menu.details_open);
                assert!(!menu.appearance_save_requested && !menu.save_requested && !menu.logging_toggle_requested);
            }
        }
    }
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    input(&mut menu, p, 0, true);
    menu.input_with_editing(MENU_STICK_CLICK, &p.menu_options, true);
    assert!(menu.menu_actions.is_none() && !menu.recipe_editing);
    input(&mut menu, p, 0, true);
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    assert_eq!(menu.menu_actions, Some(0));
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert_eq!(snapshot.mode, 5);
    assert!(snapshot.body.iter().any(|line| line.to_string_lossy().contains("Details")));
    menu_action(&mut menu, p, "Details", true);
    assert!(menu.details_open);
    input(&mut menu, p, 0, true);
    input(&mut menu, p, MAPPER_L | MENU_STICK_CLICK, true);
    assert!(!menu.details_open);
    menu_action(&mut menu, p, "Categories", true);
    assert!(menu.training_tab_focus);
}

#[test]
fn editor_tools_confirm_and_back_use_only_l_dpad_and_r3() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    menu.set_training_category(0);
    menu_action(&mut menu, p, "Edit sequence", true);
    assert!(menu.recipe_editing);
    let before = menu.recipe_revision;
    input(&mut menu, p, MAPPER_L, true);
    for button in [MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_Y, MAPPER_R, MAPPER_ZL, MAPPER_ZR] {
        let mask = menu.input_with_editing(MAPPER_L | button, &p.menu_options, true);
        assert_eq!(mask & button, 0);
        assert!(menu.recipe_editing && menu.menu_actions.is_none());
        assert_eq!(menu.recipe_revision, before);
        input(&mut menu, p, MAPPER_L, true);
    }
    menu_action(&mut menu, p, "Step tools", true);
    assert!(menu.recipe_panel(&p.menu_options).header.iter().any(|line| line == "STEP TOOLS"));
    menu_action(&mut menu, p, "Back", true);
    assert!(!menu.recipe_panel(&p.menu_options).header.iter().any(|line| line == "STEP TOOLS"));
    assert!(menu.recipe_editing);
    menu_action(&mut menu, p, "Back", true);
    assert!(!menu.recipe_editing);
    menu_action(&mut menu, p, "Manage recipe", true);
    assert!(menu.managing());
    menu_action(&mut menu, p, "Back", true);
    assert!(!menu.managing());
}

#[test]
fn menu_actions_restore_and_save_appearance_without_face_button_shortcuts() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    input(&mut menu, p, 0, true);
    input(&mut menu, p, MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT, true);
    assert_eq!(menu.appearance.theme, 1);
    menu_action(&mut menu, p, "Restore appearance defaults", true);
    assert_eq!(menu.appearance.theme, 0);
    menu_action(&mut menu, p, "Save appearance", true);
    assert!(menu.appearance_save_requested);
    assert!(menu.appearance_status.as_ref().unwrap().contains("Defaults restored"));
    menu.appearance_row = 10;
    input(&mut menu, p, 0, true);
    let mask = menu.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p.menu_options, true);
    assert!(menu.appearance_save_requested);
    assert_eq!(mask & (MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_Y), 0);
    assert!(!menu.save_requested && menu.preview_slot.is_none());
}

#[test]
fn sequence_preview_publishes_steps_without_enabling_editing() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.row = MenuRow::XSequence;
    let before = (menu.choices, menu.revision, menu.recipe_editing);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert!(!snapshot.body.is_empty());
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.text.iter().any(|s| s.starts_with("SEQUENCE PREVIEW")));
        assert!(t.finished.iter().any(|r| r.name == "##recipe_actions"));
        assert!(t.rectangles >= snapshot.body.len());
    });
    assert_eq!(before, (menu.choices, menu.revision, menu.recipe_editing));
}

#[test]
fn cached_punctuation_has_font_safe_fallback_without_losing_user_text() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    let connection = MenuSelection::TRAINING_CATEGORIES.iter().position(|label| *label == "Connection").unwrap();
    menu.set_training_category(connection as u8);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert!(snapshot.navigation.as_ref().unwrap().to_str().unwrap().contains("Connection -"));
    assert!(!snapshot.details_reader.iter().any(|line| line.to_string_lossy().contains('·')));
}

#[test]
fn full_renderer_preserves_category_content_and_balances_all_clipping_paths() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        for tab_focus in [false, true] {
            menu.training_tab_focus = tab_focus;
            let snapshot = view::build(p, &menu, false, 0).unwrap();
            for (collapse, clip_children, clip_tables) in [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (false, false, true),
            ] {
                TRACE.with(|t| {
                    *t.borrow_mut() = Trace {
                        collapse,
                        clip_children,
                        clip_tables,
                        ..Default::default()
                    }
                });
                unsafe {
                    full::render(&snapshot, 1280.0, 720.0);
                }
                TRACE.with(|t| {
                    let t = t.borrow();
                    assert_eq!(
                        (t.colors, t.vars, t.fonts, t.wraps, t.ids, t.children, t.tables),
                        (0, 0, 0, 0, 0, 0, 0)
                    );
                    assert_eq!(t.begins, t.ends);
                    assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
                    if !collapse && !clip_children && !clip_tables {
                        if category != MenuSelection::LOGS_CATEGORY as usize {
                            assert!(t.rectangles > 0);
                        }
                        assert!(t
                            .text
                            .iter()
                            .any(|s| s == MenuSelection::TRAINING_CATEGORIES[category]));
                        if category != MenuSelection::LOGS_CATEGORY as usize || tab_focus {
                            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
                            assert!(!snapshot.details_document.is_empty());
                            if tab_focus || snapshot.focus.is_none() && !snapshot.values.is_empty()
                            {
                                return;
                            }
                            for (i, details) in snapshot.body_details.iter().enumerate() {
                                if matches!(
                                    snapshot.body_widgets.get(i),
                                    Some(view::PanelWidget::Text)
                                ) {
                                    for detail in details {
                                        assert!(t
                                            .text
                                            .iter()
                                            .any(|s| s == detail.value.to_str().unwrap()));
                                    }
                                }
                            }
                        }
                    }
                });
            }
        }
    }
}

#[test]
fn recipe_views_keep_focused_actions_and_save_status_visible_to_renderer() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    for mode in [1, 2, 3] {
        let mut snapshot = view::build(p, &menu, false, 0).unwrap();
        snapshot.mode = mode;
        snapshot.header = vec![std::ffi::CString::new("Recipe details").unwrap()];
        snapshot.body = vec![
            std::ffi::CString::new("01 First action").unwrap(),
            std::ffi::CString::new(
                "02 Selected action with a long description that wraps within the editor",
            )
            .unwrap(),
        ];
        snapshot.body_widgets = vec![view::PanelWidget::Text, view::PanelWidget::Text];
        snapshot.focus = Some(1);
        snapshot.footer = vec![std::ffi::CString::new("Unsaved changes").unwrap()];
        snapshot.status = Some(std::ffi::CString::new("Unsaved changes").unwrap());
        snapshot.details = vec![view::Detail {
            label: None,
            value: std::ffi::CString::new("Unsaved changes").unwrap(),
            control: false,
        }];
        snapshot.body_details.clear();
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            full::render(&snapshot, 1280.0, 720.0);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            for line in snapshot.body.iter().chain(&snapshot.footer) {
                assert!(t.text.iter().any(|text| text == line.to_str().unwrap()));
            }
            assert_eq!(
                (t.colors, t.vars, t.fonts, t.wraps, t.ids, t.children, t.tables),
                (0, 0, 0, 0, 0, 0, 0)
            );
        });
    }
}

#[test]
fn toast_balances_styles_and_appearance_changes_invalidate_compact_cache() {
    for enabled in [false, true] {
        for collapse in [false, true] {
            TRACE.with(|t| {
                *t.borrow_mut() = Trace {
                    collapse,
                    ..Default::default()
                }
            });
            unsafe {
                full::toast(enabled);
            }
            TRACE.with(|t| {
                let t = t.borrow();
                assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
                assert_eq!(t.begins, t.ends);
                if !collapse {
                    let label = if enabled { "Kirby Assist ON" } else { "Kirby Assist OFF" };
                    assert!(t.text.iter().any(|line| line == label));
                    assert!(!t.widgets.contains(&"checkbox"));
                }
            });
        }
    }
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, false);
    let mut cached = view::build(p, &menu, false, 0).unwrap();
    menu.appearance.theme = 2;
    assert!(!cached.refresh_cursor(p, &menu, false, 0));
    let saved = menu.appearance.to_json().unwrap();
    menu.appearance = kirby_assist_core::settings_menu::Appearance::parse(&saved).unwrap();
    let rebuilt = view::build(p, &menu, false, 0).unwrap();
    draw(&rebuilt, false);
    let (r, g, b) = menu.appearance.surface();
    TRACE.with(|t| {
        assert!(t
            .borrow()
            .surfaces
            .contains(&[r, g, b, menu.appearance.opacity as f32 / 100.0]))
    });
}

#[test]
fn both_renderers_apply_saved_theme_and_full_panel_stays_on_screen() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    input(&mut menu, p, 0, false);
    for theme in 0..5 {
        menu.appearance.theme = theme;
        menu.appearance.opacity = 75;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        draw(&snapshot, false);
        let (r, g, b) = menu.appearance.surface();
        TRACE.with(|t| assert!(t.borrow().surfaces.contains(&[r, g, b, 0.75])));
        for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0), (640.0, 360.0)] {
            for scale in [50, 100, 200] {
                let mut snapshot = view::build(p, &menu, false, 0).unwrap();
                snapshot.appearance.scale = scale;
                snapshot.appearance.text_size = 24;
                TRACE.with(|t| *t.borrow_mut() = Trace::default());
                unsafe {
                    full::render(&snapshot, width, height);
                }
                TRACE.with(|t| {
                    let t = t.borrow();
                    assert!(t.window_size[0] <= width && t.window_size[1] <= height);
                    assert!(t.position[0] >= 0.0 && t.position[0] + t.window_size[0] <= width);
                    assert!(t.position[1] >= t.window_size[1] && t.position[1] <= height);
                    assert!(t.surfaces.contains(&[r, g, b, 0.75]));
                    assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
                });
            }
        }
    }
}

fn profiles() -> FighterProfiles {
    let source=Catalog::parse("[bowser.neutral.first]\nname=First recipe\nstart_delay=0\nactions=grab:4\n[bowser.neutral.second]\nname=Second recipe\nstart_delay=0\nactions=up_b:4\n").unwrap();
    let mut p = FighterProfiles::default();
    p.add_sequence_choices(&source).unwrap();
    p
}
fn input(m: &mut MenuSelection, p: &FighterProfile, buttons: u32, training: bool) {
    m.input_with_editing(buttons, &p.menu_options, training);
}

fn menu_action(m: &mut MenuSelection, p: &FighterProfile, label: &str, training: bool) {
    use kirby_assist_core::ledge_trap::DPAD_DOWN;
    input(m, p, 0, training);
    m.menu_actions = Some(0);
    m.navigation_focus = None;
    input(m, p, MAPPER_L, training);
    for _ in 0..20 {
        let panel = m.recipe_panel(&p.menu_options);
        if panel.body.get(panel.focus.unwrap()).is_some_and(|line| line == &format!("> {label}")) {
            input(m, p, MAPPER_L | MENU_STICK_CLICK, training);
            return;
        }
        input(m, p, MAPPER_L | DPAD_DOWN, training);
        input(m, p, MAPPER_L, training);
    }
    panic!("menu action unavailable: {label}");
}
fn is_context(snapshot: &Snapshot, text: &str) -> bool {
    matches!(
        text,
        "MATCH - [L + R3] Menu actions"
            | "Hold L + D-pad: select / change"
            | "Release L: gameplay | Minus: hide"
    ) || text.starts_with("Hold L") || snapshot
        .row_context
        .iter()
        .any(|line| line.to_str().unwrap() == text)
}
fn draw(snapshot: &Snapshot, collapse: bool) -> Vec<String> {
    TRACE.with(|t| {
        *t.borrow_mut() = Trace {
            collapse,
            ..Default::default()
        }
    });
    unsafe {
        lightweight::draw(snapshot, bindings::ImVec2_c { x: 1280., y: 720. }, 1.);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
        assert_eq!(t.begins, t.ends);
        t.text.clone()
    })
}
#[test]
fn actual_lightweight_renderer_emits_structured_option_fields_on_all_three_pages() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    m.begin_match();
    input(&mut m, p, 0, false);
    for page in 0..3 {
        if page != 0 {
            input(&mut m, p, 0, false);
            menu_action(&mut m, p, if page == 1 { "Button bindings" } else { "Assist settings" }, false);
        }
        assert!(!m.menu_hidden && m.lightweight);
        assert_eq!(m.button_menu, page == 1);
        assert_eq!(m.modes_menu, page == 2);
        assert!(m.quick_menu);
        let snapshot = view::build(p, &m, false, 0).unwrap();
        assert!(snapshot.navigation.is_none());
        let label = snapshot
            .lightweight_label
            .as_ref()
            .unwrap()
            .to_str()
            .unwrap();
        assert!(label.starts_with(match page {
            0 => "LEDGE TRAP",
            1 => "BUTTON BINDINGS",
            _ => "ASSIST SETTINGS",
        }));
        assert!(!label.contains("R3:"));
        assert!(label.contains("L: LEDGE TRAP"));
        assert!(
            snapshot.header.is_empty() && snapshot.body.is_empty() && snapshot.footer.is_empty()
        );
        let text = draw(&snapshot, false);
        assert!(!text.is_empty());
        assert!(text.contains(&label.to_owned()));
        for line in text
            .iter()
            .filter(|s| s.as_str() != ">" && !s.starts_with("<>") && s.as_str() != label && !s.starts_with("MATCH") && !is_context(&snapshot, s))
        {
            assert!(snapshot
                .values
                .iter()
                .any(|v| v.label.to_str().unwrap() == line || v.value.to_str().unwrap() == line
                    || v.row == snapshot.row && v.options.iter().any(|option| option.to_str().unwrap() == line)));
            assert!(
                !line.contains("Up/Down:")
                    && !line.contains("Minus:")
                    && !line.contains("L+D-pad")
                    && !line.contains("bowser /")
            );
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.width > 0.0 && t.width <= 1280.0 * 0.42);
            assert!(t.smallest_font >= 15.0);
            assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
        });
        assert!(
            draw(&snapshot, true).is_empty(),
            "collapsed windows still balance every ImGui stack"
        );
    }
}
#[test]
fn match_and_training_entry_points_share_layout_and_readable_text() {
    let profiles = profiles();
    let profile = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&profile.menu_options);
    input(&mut menu, profile, 0, false);
    menu.menu_hidden = false;
    let snapshot = view::build(profile, &menu, false, 0).unwrap();
    let compact_text = draw(&snapshot, false);
    let compact_size = TRACE.with(|trace| trace.borrow().window_size);
    TRACE.with(|trace| *trace.borrow_mut() = Trace::default());
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|trace| {
        let trace = trace.borrow();
        assert_eq!(trace.window_size, compact_size);
        assert_eq!(trace.text, compact_text);
        assert!(trace.smallest_font >= snapshot.appearance.font_size(720.0));
    });
}

#[test]
fn bounded_option_window_tracks_cursor_without_rebuilding_context() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, false);
    menu_action(&mut m, p, "Button bindings", false);
    let mut snapshot = view::build(p, &m, false, 0).unwrap();
    assert!(snapshot.values.len() > 7);
    let context_ptr = snapshot.row_context[0].as_ptr();
    snapshot.row = snapshot.values.last().unwrap().row;
    let (start, end, focus) = snapshot.row_window();
    assert_eq!(end - start, 7);
    assert_eq!(end, snapshot.values.len());
    assert_eq!(focus, end - 1);
    let text = draw(&snapshot, false);
    assert!(text.contains(&snapshot.row_context[focus].to_str().unwrap().to_owned()));
    assert!(text.contains(&snapshot.values[focus].label.to_str().unwrap().to_owned()));
    assert!(text.iter().any(|line| line.ends_with(snapshot.values[focus].value.to_str().unwrap())));
    assert!(!text.contains(&snapshot.values[0].label.to_str().unwrap().to_owned()));
    assert_eq!(snapshot.row_context[0].as_ptr(), context_ptr);
    assert_eq!(text.iter().filter(|s| s.starts_with("Hold L")).count(), 1);
}

#[test]
fn independent_battle_hud_draws_only_fixed_mode_text_and_balances_collapsed_windows() {
    for collapse in [false, true] {
        TRACE.with(|t| {
            *t.borrow_mut() = Trace {
                collapse,
                ..Default::default()
            }
        });
        unsafe {
            lightweight::draw_battle_hud(
                1,
                c"Spacing",
                (1.0, 0.73, 0.42),
                bindings::ImVec2_c { x: 1280., y: 720. },
                1.,
            );
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert_eq!(
                t.text,
                if collapse {
                    vec![]
                } else {
                    vec!["Spacing".to_owned()]
                }
            );
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
            assert_eq!((t.begins, t.ends), (1, 1));
            assert!((t.position[0] - 1280.0 * 0.38).abs() < 0.01);
            assert!((t.position[1] - 720.0 * 0.92).abs() < 0.01);
            assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
        });
    }
}

#[test]
fn unified_match_snapshots_use_full_layout_and_do_not_advertise_training_actions() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    m.unified = true;
    m.begin_match();
    input(&mut m, p, 0, false);
    assert!(m.menu_hidden);
    input(&mut m, p, MAPPER_MINUS, false);
    for category in [0, 1, 2, 3, 6] {
        m.set_training_category(category);
        let snapshot = view::build(p, &m, false, 0).unwrap();
        assert!(!snapshot.lightweight && !snapshot.editing_allowed);
        assert!(snapshot.navigation.is_some());
        assert_eq!(
            snapshot.categories.len(),
            MenuSelection::TRAINING_CATEGORIES.len()
        );
        assert!(snapshot
            .footer
            .iter()
            .any(|s| s.to_str().unwrap().contains("only in Training")));
        assert!(snapshot.footer.iter().any(|s| s
            .to_str()
            .unwrap()
            .contains("Left/Right: adjust")));
    }
    input(&mut m, p, 0, true);
    let snapshot = view::build(p, &m, false, 0).unwrap();
    assert!(snapshot.editing_allowed);
}

#[test]
fn training_help_is_present_once_without_losing_controls() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    input(&mut m, p, MAPPER_MINUS, true);
    m.set_training_category(2);
    m.quick_menu = false;
    m.modes_menu = false;
    m.row = MenuRow::AutoMash;
    m.appearance.show_help = true;
    let snapshot = view::build(p, &m, false, 0).unwrap();
    assert!(snapshot
        .body
        .iter()
        .any(|line| line.to_str().unwrap().contains("escape inputs")));
    assert!(!snapshot
        .header
        .iter()
        .any(|line| line.to_str().unwrap().starts_with("Help:")));
    assert!(snapshot
        .footer
        .iter()
        .any(|line| line.to_str().unwrap().contains("Minus: show/hide")));
    assert_eq!(
        snapshot.categories.len(),
        MenuSelection::TRAINING_CATEGORIES.len()
    );
}

#[test]
fn training_categories_publish_only_their_options_and_restore_after_tab_focus() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    input(&mut m, p, MAPPER_MINUS, true);
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() as u8 {
        m.set_training_category(category);
        let snapshot = view::build(p, &m, false, 0).unwrap();
        assert!(snapshot.training_categories_active && !snapshot.training_tab_focus);
        assert_eq!(snapshot.training_category, category);
        assert!(snapshot.lightweight_label.is_none());
        assert!(snapshot
            .navigation
            .as_ref()
            .unwrap()
            .to_str()
            .unwrap()
            .contains(if category == 4 {
                "FIGHTER SETTINGS"
            } else {
                MenuSelection::TRAINING_CATEGORIES[category as usize]
            }));
        if category >= 4 {
            assert!(snapshot.values.is_empty());
            assert!(!snapshot.body.is_empty());
            if category == 5 {
                assert_eq!(snapshot.body.len(), 4);
                assert!(matches!(
                    snapshot.body_widgets[1],
                    view::PanelWidget::Toggle { enabled: false, .. }
                ));
                assert_eq!(snapshot.focus, Some(0));
            }
        } else {
            assert!(!snapshot.values.is_empty());
            assert!(snapshot.values.iter().any(|value| value.row == m.row));
            assert!(snapshot.values.iter().all(|value| {
                m.display_rows().contains(&value.row) && !MenuSelection::page_link(value.row)
            }));
        }
        menu_action(&mut m, p, "Categories", true);
        let tabs = view::build(p, &m, false, 0).unwrap();
        assert!(tabs.training_tab_focus && tabs.values.is_empty());
        assert!(tabs
            .body
            .iter()
            .any(|line| line.to_str().unwrap().contains("category")));
        input(&mut m, p, 0, true);
        input(&mut m, p, MAPPER_L | MENU_STICK_CLICK, true);
        let restored = view::build(p, &m, false, 0).unwrap();
        assert!(!restored.training_tab_focus);
        assert_eq!(restored.values.len(), snapshot.values.len());
        assert_eq!(restored.mode, snapshot.mode);
    }
}

#[test]
fn reused_lightweight_state_starts_each_battle_visible_on_ledge_page_with_fresh_content() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, false);
    menu_action(&mut m, p, "Button bindings", false);
    assert!(m.button_menu);
    let old = view::build(p, &m, false, 0).unwrap();
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_MINUS, false);
    assert!(m.menu_hidden);
    let content = m.content_revision;
    m.begin_match();
    input(&mut m, p, 0, false);
    assert!(!m.menu_hidden && !m.button_menu && m.quick_menu && m.lightweight);
    assert_eq!(m.row, MenuRow::Neutral);
    assert_ne!(m.content_revision, content);
    assert!(
        !old.reusable(p, &m, false, 0),
        "a reused auxiliary snapshot cannot survive battle entry"
    );
    let snapshot = view::build(p, &m, false, 0).unwrap();
    assert_eq!(snapshot.values.len(), 5);
    assert!(!draw(&snapshot, false).is_empty());
    input(&mut m, p, MAPPER_MINUS, false);
    assert!(m.menu_hidden);
    input(&mut m, p, 0, false);
    assert!(
        m.menu_hidden,
        "the default must not undo an explicit hide during this battle"
    );
    input(&mut m, p, MAPPER_MINUS, false);
    assert!(!m.menu_hidden);
    m.begin_match();
    input(&mut m, p, MAPPER_MINUS, false);
    assert!(
        !m.menu_hidden,
        "held Minus across entry must not synthesize a fresh close"
    );
}
#[test]
fn training_hints_stay_in_training_and_cached_training_cards_cannot_match_lightweight() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, true);
    assert!(m.menu_hidden);
    input(&mut m, p, MAPPER_MINUS, true);
    let training = view::build(p, &m, false, 0).unwrap();
    assert!(training.navigation.is_some());
    assert!(training
        .footer
        .iter()
        .any(|s| s.to_str().unwrap().contains("Minus: show/hide")));
    assert!(m.waits_for_training_save(true, true));
    assert!(
        !m.waits_for_training_save(false, true),
        "save workers may not retain Training's input path outside Training"
    );
    input(&mut m, p, 0, false);
    assert!(m.lightweight && !m.menu_hidden);
    assert!(!training.matches_layout(true));
    assert!(draw(&training, false).is_empty());
    let light = view::build(p, &m, false, 0).unwrap();
    assert!(light.matches_layout(true));
    assert!(!light.matches_layout(false));
    m.begin_match();
    assert!(!m.waits_for_training_save(true, true));
    input(&mut m, p, 0, true);
    assert!(
        !m.lightweight && m.menu_hidden,
        "the next Training battle keeps its original hidden default"
    );
}
#[test]
fn row_navigation_reuses_text_but_page_mode_and_content_changes_invalidate_it() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    input(&mut m, p, 0, false);
    let mut snapshot = view::build(p, &m, false, 2).unwrap();
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::ledge_trap::DPAD_DOWN,
        false,
    );
    let pointer = snapshot.values[0].line.as_ptr();
    assert_eq!(m.row, MenuRow::Jump);
    assert!(snapshot.refresh_cursor(p, &m, false, 2));
    assert_eq!(snapshot.values[0].line.as_ptr(), pointer);
    assert_eq!(snapshot.row, MenuRow::Jump);
    assert!(snapshot.matches_request(true, p.fighter_kind, m.revision, 2));
    assert!(!snapshot.matches_request(true, 22, m.revision, 2));
    assert!(!snapshot.matches_request(false, p.fighter_kind, m.revision, 2));
    assert!(!snapshot.matches_request(true, p.fighter_kind, m.revision + 1, 2));
    assert!(!snapshot.matches_request(true, p.fighter_kind, m.revision, 3));
    assert!(!snapshot.reusable(p, &m, true, 2));
    assert!(!snapshot.reusable(p, &m, false, 3));
    m.button_menu = true;
    assert!(
        !snapshot.reusable(p, &m, false, 2),
        "page identity is checked even if a caller missed a content revision"
    );
    m.button_menu = false;
    input(&mut m, p, 0, false);
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::manual_controls::DPAD_UP,
        false,
    );
    assert_eq!(m.row, MenuRow::Neutral);
    input(&mut m, p, 0, false);
    input(
        &mut m,
        p,
        MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT,
        false,
    );
    assert!(
        !snapshot.reusable(p, &m, false, 2),
        "changed saved values rebuild cached text"
    );
    let changed = view::build(p, &m, false, 2).unwrap();
    assert!(draw(&changed, false)
        .iter()
        .any(|s| s.contains("Second recipe")));
}

#[test]
fn every_configured_fighter_renders_all_three_lightweight_pages_without_headers_hints_or_stack_errors(
) {
    let catalog = Catalog::parse(include_str!(
        "../../../deployment/ultimate/kirby_assist/assembled/sequences.txt"
    ))
    .unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let mut count = 0;
    for kind in 0..kirby_assist_core::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(p) = profiles.profile(kind) else {
            continue;
        };
        count += 1;
        let mut m = MenuSelection::new(&p.menu_options);
        m.y_fighter_kind = kind;
        m.simplified_reactions = true;
        m.begin_match();
        input(&mut m, p, 0, false);
        for page in 0..3 {
            if page != 0 {
                input(&mut m, p, 0, false);
                menu_action(&mut m, p, if page == 1 { "Button bindings" } else { "Assist settings" }, false);
            }
            assert_eq!(m.button_menu, page == 1);
            assert_eq!(m.modes_menu, page == 2);
            let snapshot = view::build(p, &m, false, 0).unwrap();
            assert!(snapshot.navigation.is_none());
            let label = snapshot
                .lightweight_label
                .as_ref()
                .unwrap()
                .to_str()
                .unwrap();
            assert!(label.starts_with(match page {
                0 => "LEDGE TRAP",
                1 => "BUTTON BINDINGS",
                _ => "ASSIST SETTINGS",
            }));
            assert!(!label.contains("R3:"));
            assert!(label.contains("L: LEDGE TRAP"));
            assert!(
                snapshot.header.is_empty()
                    && snapshot.body.is_empty()
                    && snapshot.footer.is_empty()
            );
            assert!(m.lightweight && !m.menu_hidden && !m.recipe_editing && !m.managing());
            let rendered = draw(&snapshot, false);
            assert!(rendered.contains(&label.to_owned()));
            for line in rendered
                .iter()
                .filter(|s| s.as_str() != ">" && !s.starts_with("<>") && *s != label && !is_context(&snapshot, s))
            {
                assert!(
                    snapshot
                        .values
                        .iter()
                        .any(|v| v.label.to_str().unwrap() == line || v.value.to_str().unwrap() == line
                            || v.row == snapshot.row && v.options.iter().any(|option| option.to_str().unwrap() == line)),
                    "unexpected text for {kind}: {line}"
                );
            }
        }
    }
    assert_eq!(count, 90);
}

// Compile the native publisher itself, including the logging-only branches.
mod save {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    };
    pub static BUSY: AtomicBool = AtomicBool::new(false);
    static GATE: Mutex<()> = Mutex::new(());
    pub fn busy() -> bool {
        BUSY.load(Ordering::Acquire)
    }
    pub fn try_ui_edit() -> Option<MutexGuard<'static, ()>> {
        if BUSY.load(Ordering::Acquire) {
            None
        } else {
            GATE.try_lock().ok()
        }
    }
}
mod publisher {
    use super::*;
    use std::sync::{
        atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
        Arc, Mutex,
    };
    static TEST: Mutex<()> = Mutex::new(());
    static BATTLE_HUD: view::BattleHud = view::BattleHud::new();
    static VIEW: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
    static VIEW_GENERATION: AtomicU64 = AtomicU64::new(0);
    static DEFERRED_CLEAR: AtomicBool = AtomicBool::new(false);
    static MENU_VISIBLE: AtomicBool = AtomicBool::new(false);
    static LIGHTWEIGHT_REQUESTED: AtomicBool = AtomicBool::new(true);
    static REQUESTED_FIGHTER: AtomicI32 = AtomicI32::new(-1);
    static REQUESTED_REVISION: AtomicU64 = AtomicU64::new(0);
    fn finish_deferred_clear() {
        let Some(_gate) = super::save::try_ui_edit() else {
            return;
        };
        if let Ok(mut view) = VIEW.try_lock() {
            view.take();
            DEFERRED_CLEAR.store(false, Ordering::Release);
        }
    }
    include!("../../../src/live/settings_menu/publish.rs");

    #[test]
    fn render_retains_complete_card_during_lock_contention_and_rejects_other_sessions() {
        let profiles = profiles();
        let p = profiles.profile(15).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        input(&mut m, p, 0, false);
        let original = Arc::new(view::build(p, &m, false, 7).unwrap());
        let published = Mutex::new(Some(original.clone()));
        let mut retained = None;
        assert!(Arc::ptr_eq(&render_snapshot(&published, &mut retained).unwrap(), &original));
        {
            let _lock = published.lock().unwrap();
            let rendered = render_snapshot(&published, &mut retained).unwrap();
            assert!(Arc::ptr_eq(&rendered, &original));
            assert!(rendered.matches_session(true, p.fighter_kind, 7));
            assert!(!rendered.matches_session(false, p.fighter_kind, 7));
            assert!(!rendered.matches_session(true, p.fighter_kind + 1, 7));
            assert!(!rendered.matches_session(true, p.fighter_kind, 8));
        }
        m.revision += 1;
        let updated = Arc::new(view::build(p, &m, false, 7).unwrap());
        *published.lock().unwrap() = Some(updated.clone());
        assert!(Arc::ptr_eq(&render_snapshot(&published, &mut retained).unwrap(), &updated));
        *published.lock().unwrap() = None;
        assert!(render_snapshot(&published, &mut retained).is_none());
    }

    #[test]
    fn hidden_mode_publication_does_not_wait_for_cached_menu_or_depend_on_l_hold() {
        let _test = TEST.lock().unwrap();
        use kirby_assist_core::{button_bindings::Builtin, fighter_profiles::presets::PresetSlot};
        let profiles = profiles();
        let p = profiles.profile(15).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        m.menu_hidden = true;
        m.choices[PresetSlot::DpadUp as usize] =
            p.menu_options.list(PresetSlot::DpadUp).options.len()
                + Builtin::LModeSwap.visible_template_offset().unwrap();
        m.input(0, &p.menu_options);
        let lock = VIEW.lock().unwrap();
        publish_hud(&m, 2);
        let (_, first, _) = BATTLE_HUD.current().unwrap();
        assert_eq!(first.to_str().unwrap(), "Ledge");
        m.input(kirby_assist_core::manual_controls::DPAD_UP, &p.menu_options);
        assert!(m.l_spacing_selected());
        publish_hud(&m, 2);
        let (player, label, _) = BATTLE_HUD.current().unwrap();
        assert_eq!(player, 2);
        assert_eq!(label.to_str().unwrap(), "Spacing");
        m.input(MAPPER_L, &p.menu_options);
        publish_hud(&m, 2);
        assert_eq!(BATTLE_HUD.current().unwrap().1.as_ptr(), label.as_ptr());
        m.input(0, &p.menu_options);
        publish_hud(&m, 2);
        assert_eq!(BATTLE_HUD.current().unwrap().1.as_ptr(), label.as_ptr());
        BATTLE_HUD.clear();
        assert!(BATTLE_HUD.current().is_none());
        let next = MenuSelection::new(&p.menu_options);
        publish_hud(&next, 0);
        assert_eq!(BATTLE_HUD.current().unwrap().0, 0);
        assert_eq!(BATTLE_HUD.current().unwrap().1.to_str().unwrap(), "Ledge");
        BATTLE_HUD.clear();
        drop(lock);
    }
    #[test]
    fn actual_publisher_builds_refreshes_and_retries_without_missing_scope_or_blocking() {
        let _test = TEST.lock().unwrap();
        let profiles = profiles();
        let p = profiles.profile(15).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        input(&mut m, p, 0, false);
        assert!(publish(p, &m, false));
        let pointer = VIEW.lock().unwrap().as_ref().unwrap().values[0]
            .line
            .as_ptr();
        super::save::BUSY.store(true, Ordering::Release);
        input(
            &mut m,
            p,
            MAPPER_L | kirby_assist_core::ledge_trap::DPAD_DOWN,
            false,
        );
        assert!(
            publish(p, &m, false),
            "cursor refresh must work without replacing strings while save is busy"
        );
        {
            let view = VIEW.lock().unwrap();
            let v = view.as_ref().unwrap();
            assert_eq!(v.values[0].line.as_ptr(), pointer);
            assert_eq!(v.row, m.row);
        }
        input(&mut m, p, 0, false);
        input(&mut m, p, MAPPER_L | MENU_STICK_CLICK, false);
        assert!(
            !publish(p, &m, false),
            "content replacement must respect the save gate"
        );
        {
            let view = VIEW.lock().unwrap();
            assert!(!view
                .as_ref()
                .unwrap()
                .matches_request(true, p.fighter_kind, m.revision, 0));
        }
        super::save::BUSY.store(false, Ordering::Release);
        assert!(publish(p, &m, false));
        {
            let locked = VIEW.lock().unwrap();
            assert!(
                !publish(p, &m, false),
                "a held snapshot lock must not block the input thread"
            );
            drop(locked);
        }
        assert!(publish(p, &m, false));
        input(&mut m, p, 0, false);
        input(&mut m, p, MAPPER_MINUS, false);
        assert!(publish(p, &m, false));
        assert!(!MENU_VISIBLE.load(Ordering::Acquire));
        assert!(VIEW.lock().unwrap().is_none());

        input(&mut m, p, 0, true);
        input(&mut m, p, MAPPER_MINUS, true);
        assert!(!m.lightweight && !m.menu_hidden);
        assert!(publish(p, &m, false));
        let published_revision = REQUESTED_REVISION.load(Ordering::Acquire);
        m.revision += 1;
        {
            let locked = VIEW.lock().unwrap();
            assert!(!publish(p, &m, false));
            assert_eq!(REQUESTED_REVISION.load(Ordering::Acquire), published_revision);
            assert!(locked.as_ref().unwrap().matches_session(false, p.fighter_kind, 0));
        }
        let rendered = VIEW.lock().unwrap().as_ref().unwrap().clone();
        assert!(publish(p, &m, false), "a retained render snapshot must not block replacement");
        assert_eq!(rendered.revision, published_revision);
        assert_eq!(REQUESTED_REVISION.load(Ordering::Acquire), m.revision);
        super::save::BUSY.store(true, Ordering::Release);
        m.save_status = Some("Saving now; keep Smash open until complete".into());
        m.revision += 1;
        assert!(!publish(p, &m, false));
        {
            let locked = VIEW.lock().unwrap();
            let v = locked.as_ref().unwrap();
            assert!(
                v.matches_request(
                    false,
                    REQUESTED_FIGHTER.load(Ordering::Acquire),
                    REQUESTED_REVISION.load(Ordering::Acquire),
                    VIEW_GENERATION.load(Ordering::Acquire),
                ),
                "an active Training save must retain its last published card"
            );
        }
        input(&mut m, p, 0, false);
        assert!(!publish(p, &m, false));
        {
            let locked = VIEW.lock().unwrap();
            assert!(
                !locked.as_ref().unwrap().matches_request(
                    true,
                    p.fighter_kind,
                    REQUESTED_REVISION.load(Ordering::Acquire),
                    0,
                ),
                "save-time retention must not leak Training cards into matches"
            );
        }
        super::save::BUSY.store(false, Ordering::Release);
        assert!(publish(p, &m, false));
    }
}

#[test]
fn damage_toggles_are_independent_persisted_and_invalidate_cached_rows() {
    use kirby_assist_core::{
        fighter_tuning::{AUTO_DI_DEFAULT, AUTO_SDI_DEFAULT},
        sequence_config::persist,
    };
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut m = MenuSelection::new(&p.menu_options);
    m.begin_match();
    input(&mut m, p, 0, false);
    menu_action(&mut m, p, "Assist settings", false);
    assert!(m.modes_menu);
    assert_eq!(m.damage_sticks(), [false; 2]);
    let before = view::build(p, &m, false, 0).unwrap();
    for row in [MenuRow::AutoDi, MenuRow::AutoSdi] {
        assert_eq!(
            before.values.iter().find(|v| v.row == row).unwrap().enabled,
            Some(false)
        );
    }
    m.row = MenuRow::AutoDi;
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT, false);
    assert_eq!(m.damage_sticks(), [true, false], "D-pad must toggle DI");
    input(&mut m, p, MAPPER_L, false);
    input(&mut m, p, MAPPER_L, false);
    assert_eq!(m.damage_sticks(), [true, false]);
    assert!(!before.reusable(p, &m, false, 0));
    let after = view::build(p, &m, false, 0).unwrap();
    assert_eq!(
        after
            .values
            .iter()
            .find(|v| v.row == MenuRow::AutoDi)
            .unwrap()
            .enabled,
        Some(true)
    );
    m.row = MenuRow::AutoSdi;
    input(&mut m, p, 0, false);
    input(&mut m, p, MAPPER_L | MENU_STICK_CLICK, false);
    assert_eq!(m.damage_sticks(), [true, true]);
    m.tuning.0[AUTO_DI_DEFAULT] = Some(0.);
    m.tuning_values[AUTO_DI_DEFAULT] = 1.;
    assert_eq!(
        m.damage_sticks(),
        [false, true],
        "saved OFF overrides startup ON"
    );
    let source = "[universal.settings]\nauto_di=true\n[bowser.neutral.keep]\nstart_delay=0\nactions=grab:4\n";
    let saved = persist::update_tuning(source, 15, m.tuning).unwrap();
    assert!(saved.contains("[universal.settings]\nauto_di=true"));
    assert!(saved.contains("[bowser.neutral.keep]\nstart_delay=0\nactions=grab:4"));
    let parsed = Catalog::parse(&saved).unwrap();
    let tuning = parsed.tuning.get(&15).unwrap();
    assert_eq!(tuning.0[AUTO_DI_DEFAULT], Some(0.));
    assert_eq!(tuning.0[AUTO_SDI_DEFAULT], Some(1.));
    assert!(Catalog::parse("[bowser.settings]\nauto_di_default=1\n").is_err());
}

#[test]
fn custom_widgets_register_terminal_cursor_before_ending_native_containers() {
    use bindings::*;
    for kind in ["button", "field", "options"] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            igPushStyleVar_Vec2(ImGuiStyleVar_ItemSpacing, ImVec2_c { x: 4.0, y: 8.0 });
            igBegin(c"##cursor_regression".as_ptr(), std::ptr::null_mut(), ImGuiWindowFlags_NoInputs);
            igBeginTable(c"##cell".as_ptr(), 1, 0, ImVec2_c { x: 0.0, y: 0.0 }, 0.0);
            igTableNextColumn();
            match kind {
                "button" => lightweight::design::button(c"Open", true, 1.0, lightweight::palette::focus()),
                "field" => lightweight::design::field(c"Name", c"Recipe / name", 1.0),
                _ => lightweight::design::options(&[c"First".to_owned(), c"Last".to_owned()], 1, 1.0),
            }
            igEndTable();
            igEnd();
            igPopStyleVar(1);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.widgets.contains(&"dummy"), "{kind} needs a registered cursor boundary");
            assert_eq!((t.tables, t.children, t.vars, t.colors, t.ids), (0, 0, 0, 0, 0));
        });
    }
}

#[test]
fn native_controls_follow_controller_state_without_a_second_input_owner() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.unified = true;
    menu.menu_hidden = false;
    for category in [4, 5, 6] {
        menu.set_training_category(category);
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        let before = (menu.revision, menu.choices, menu.appearance, menu.tuning.0);
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { full::render(&snapshot, 1280.0, 720.0); }
        TRACE.with(|t| {
            let t = t.borrow();
            match category {
                4 => assert!(t.widgets.contains(&"slider")),
                5 => {
                    for label in ["Editor reads (Training)", "Editor writes (Training)", "Raw telemetry", "Log stream"] {
                        assert!(t.text.iter().any(|text| text == label));
                    }
                    assert!(t.text.iter().any(|text| text == "OFF"));
                    assert!(!t.widgets.contains(&"checkbox"));
                }
                _ => assert!(t.text.iter().any(|text| text.contains("Theme"))),
            }
            assert_ne!(t.flags & bindings::ImGuiWindowFlags_NoInputs, 0);
        });
        assert_eq!(before, (menu.revision, menu.choices, menu.appearance, menu.tuning.0));
    }
}

#[test]
fn focused_option_list_bounds_draw_work_and_keeps_selected_source_visible() {
    let options: Vec<_> = (0..100).map(|index| std::ffi::CString::new(format!("Recipe / {index}")).unwrap()).collect();
    for selected in [0, 50, 99] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe { lightweight::design::options(&options, selected, 1.0); }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.widgets.contains(&"listbox"));
            assert_eq!(t.widgets.iter().filter(|widget| **widget == "selectable").count(), 7);
            assert!(t.text.iter().any(|text| text == options[selected].to_str().unwrap()));
            assert_eq!((t.children, t.ids, t.colors, t.wraps), (0, 0, 0, 0));
        });
    }
}

#[test]
fn numeric_rails_never_submit_nonfinite_geometry() {
    for fraction in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 2.0] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            lightweight::design::rail(fraction, 1.0, lightweight::palette::success());
            lightweight::design::meter(c"Timing", c"Inherited", fraction, lightweight::palette::success());
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert_eq!(t.rectangles, 2);
            assert!(t.widgets.contains(&"slider"));
            assert_eq!(t.colors, 0);
        });
    }
}

#[test]
fn field_and_button_measurements_match_wrapped_widget_height() {
    for width in [180.0, 500.0] {
        for scale in [0.65, 1.0, 1.5] {
            for field in [false, true] {
                TRACE.with(|t| *t.borrow_mut() = Trace {
                    spacing: 2.0,
                    regions: vec![Region { width, height: 600.0, ..Region::default() }],
                    ..Trace::default()
                });
                let label = c"Selected recipe with a long name that wraps on narrow pages";
                let measured = unsafe {
                    if field {
                        let height = lightweight::design::field_height(label, c"Input schedule and timing", width, scale);
                        lightweight::design::field(label, c"Input schedule and timing", scale);
                        height
                    } else {
                        let height = lightweight::design::button_height(label, width, scale);
                        lightweight::design::button(label, true, scale, lightweight::palette::focus());
                        height
                    }
                };
                TRACE.with(|t| {
                    let t = t.borrow();
                    let region = t.regions.last().unwrap();
                    assert!((region.y - measured - if field { 0.0 } else { 2.0 }).abs() < 0.01,
                        "widget measurement diverged: field={field}, {} versus {measured}", region.y);
                });
            }
        }
    }
}

#[test]
fn wrapped_choice_values_do_not_add_an_empty_control_above_the_text() {
    let value = c"A long saved recipe name with several words that must wrap in a narrow menu";
    TRACE.with(|t| *t.borrow_mut() = Trace {
        regions: vec![Region { width: 180.0, height: 400.0, ..Region::default() }],
        ..Trace::default()
    });
    unsafe {
        lightweight::design::choice(c"Binding", value, None, false, true, 1.0, lightweight::palette::focus());
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(!t.widgets.contains(&"combo"), "wrapped value must not have an empty combo");
        assert!(t.text.iter().any(|text| text == value.to_str().unwrap()));
        assert_eq!((t.colors, t.vars, t.wraps), (0, 0, 0));
    });
}

#[test]
fn studio_and_property_tables_prioritize_content_and_values() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.set_training_category(0);
    menu.training_tab_focus = false;
    menu.appearance.show_help = true;
    menu.appearance.scale = 200;
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.details.push(view::Detail {
        label: Some(std::ffi::CString::new("Schedule").unwrap()),
        value: std::ffi::CString::new("A longer value describing the selected input schedule").unwrap(),
        control: false,
    });
    TRACE.with(|t| *t.borrow_mut() = Trace { auto_resize_tables: true, ..Trace::default() });
    unsafe { full::render(&snapshot, 1280.0, 720.0); }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(!t.column_widths.iter().any(|(name, _, _)| name == "##studio_layout"),
            "compact workspace must not force a second pane");
        assert!(t.finished.iter().any(|region| region.name == "##workspace"));
        assert_eq!((t.colors, t.vars, t.fonts, t.tables), (0, 0, 0, 0));
    });
    TRACE.with(|t| *t.borrow_mut() = Trace { regions: vec![Region { width: 800.0, height: 500.0, ..Region::default() }], ..Trace::default() });
    unsafe { full::detail(snapshot.details.last().unwrap()); }
    TRACE.with(|t| {
        let t = t.borrow();
        for (table, ratio) in [("##property", 2.0 / 3.0)] {
            let widths: Vec<_> = t.column_widths.iter().filter(|(name, _, _)| name == table).collect();
            assert!(widths.len() >= 2, "missing {table}");
            assert!((widths[0].2 / widths[1].2 - ratio).abs() < 0.01);
            assert!(widths.iter().all(|(_, _, width)| *width > 100.0));
        }
        assert_eq!((t.colors, t.vars, t.fonts, t.tables), (0, 0, 0, 0));
    });
}

#[test]
fn shared_fields_keep_source_names_states_and_selection_unchanged() {
    for (value, enabled, action) in [
        (c"Folder / Recipe: Alpha", None, false),
        (c"ON", Some(true), false),
        (c"OFF", Some(false), false),
        (c"Open >", None, true),
    ] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            lightweight::design::choice(c"Binding", value, enabled, action, true, 1.0, lightweight::palette::focus());
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.text.iter().any(|line| line == "Binding"));
            if enabled.is_none() {
                assert!(t.text.iter().any(|line| line.ends_with(value.to_str().unwrap())));
            }
            if let Some(enabled) = enabled {
                assert!(t.text.iter().any(|line| line == if enabled { "ON" } else { "OFF" }));
            }
            assert!(!t.widgets.iter().any(|widget| ["checkbox", "button", "combo"].contains(widget)),
                "read-only fields must not introduce another input owner");
            assert!(t.rectangles > 0);
            assert_eq!((t.colors, t.vars, t.fonts, t.wraps, t.ids), (0, 0, 0, 0, 0));
            assert_eq!(t.begins, 0, "fields must not create an independent navigation surface");
        });
    }
}

#[test]
fn fighter_numeric_settings_use_cached_typed_rails_without_mutating_defaults() {
    use kirby_assist_core::fighter_tuning::{self, Tuning};
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.tuning_page = true;
    let original = (menu.tuning.0, menu.tuning_values.0, menu.revision, menu.tuning_row);
    let mut numeric = 0;
    let mut toggles = 0;
    for group in 0..MenuSelection::TUNING_GROUPS.len() {
        menu.tuning_group = group;
        let snapshot = view::build(p, &menu, false, 0).unwrap();
        for (line, widget) in snapshot.body.iter().zip(&snapshot.body_widgets) {
            let source = line.to_str().unwrap().trim().trim_start_matches("> ");
            let Some((label, _)) = source.split_once(": ") else { continue; };
            let Some(index) = fighter_tuning::LABELS.iter().position(|name| *name == label) else { continue; };
            let expected = menu.tuning.0[index].unwrap_or(menu.tuning_values[index]);
            match widget {
                view::PanelWidget::Toggle { label: cached, enabled } => {
                    assert!(Tuning::is_bool(index));
                    assert_eq!(cached.to_str().unwrap(), label);
                    assert_eq!(*enabled, expected == 1.0);
                    toggles += 1;
                }
                view::PanelWidget::Meter { label: cached, fraction, value } => {
                    let (min, max, _) = Tuning::bounds(index);
                    assert_eq!(cached.to_str().unwrap(), label);
                    assert_eq!(*fraction, if max > min && expected.is_finite() {
                        ((expected - min) / (max - min)).clamp(0.0, 1.0)
                    } else { 0.0 });
                    assert!(source.ends_with(value.to_str().unwrap()), "units and origin must remain visible");
                    numeric += 1;
                }
                _ => panic!("unconverted fighter setting: {label}"),
            }
        }
    }
    assert!(numeric > 0 && toggles > 0);
    assert_eq!(original, (menu.tuning.0, menu.tuning_values.0, menu.revision, menu.tuning_row));
}

#[test]
fn selected_options_keep_value_state_distinct_from_focus_and_balance_styles() {
    let rgba = |c: bindings::ImVec4_c| [c.x, c.y, c.z, c.w];
    for (line, enabled, action, expected) in [
        (
            c"Auto mash: ON",
            Some(true),
            false,
            lightweight::palette::success(),
        ),
        (
            c"Auto mash: OFF",
            Some(false),
            false,
            lightweight::palette::muted(),
        ),
        (c"Delay: 12", None, false, lightweight::palette::value()),
        (
            c"Recipes: Manage",
            None,
            true,
            lightweight::palette::action(),
        ),
    ] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            lightweight::draw_option_line(line, true, enabled, action);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert_eq!(t.text, [line.to_str().unwrap()]);
            assert_eq!(t.colored_text[0].1, rgba(lightweight::palette::focus()));
            assert_eq!(t.colored_text[1].1, rgba(expected));
            assert_ne!(t.colored_text[0].1, t.colored_text[1].1);
            assert_eq!(t.colors, 0);
            assert!(t.color_stack.is_empty());
        });
    }
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        lightweight::draw_option_line(c"No value", false, None, false);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!(t.text, ["No value"]);
        assert_eq!(t.colors, 0);
    });
}

#[test]
fn measured_workspace_keeps_controller_focus_and_frame_inside_extreme_panels() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        for help in [false, true] {
            menu.appearance.show_help = help;
            for (width, height) in [(640.0, 360.0), (1280.0, 720.0), (1920.0, 1080.0)] {
                for scale in [50, 200] {
                    for text in [12, 24] {
                        menu.appearance.scale = scale;
                        menu.appearance.text_size = text;
                        let snapshot = view::build(p, &menu, false, 0).unwrap();
                        TRACE.with(|t| *t.borrow_mut() = Trace { auto_resize_tables: true, ..Trace::default() });
                        unsafe {
                            full::render(&snapshot, width, height);
                        }
                        TRACE.with(|t| {
                            let t = t.borrow();
                            assert!(
                                t.smallest_font >= menu.appearance.font_size(height) - 0.001,
                                "unreadable font {} category {category}",
                                t.smallest_font
                            );
                            let frame = t
                                .finished
                                .iter()
                                .find(|r| r.name == "##saved_options")
                                .unwrap();
                            assert!(
                                frame.y <= frame.height + 1.0,
                                "frame overflow category {category}: {} > {}",
                                frame.y,
                                frame.height
                            );
                            let workspace =
                                t.finished.iter().find(|r| r.name == "##workspace").unwrap();
                            assert!(
                                workspace.height >= (12.0_f32 * height / 720.0).max(8.0),
                                "workspace collapsed"
                            );
                            assert!(
                                workspace.y <= workspace.height + 4.0,
                                "inspector overflow category {category}: {} > {}",
                                workspace.y,
                                workspace.height
                            );
                            for region in t.finished.iter().filter(|r| {
                                matches!(r.name.as_str(), "##menu_values" | "##recipe_actions")
                            }) {
                                assert!(region.height > 0.0);
                                if snapshot.focus.is_some() || !snapshot.values.is_empty() {
                                    assert!(t
                                        .layout_text
                                        .iter()
                                        .any(|(name, _, y, h)| name == &region.name
                                            && *y + *h > region.scroll
                                            && *y < region.scroll + region.height));
                                }
                            }
                        });
                    }
                }
            }
        }
    }
}

#[test]
fn real_editor_and_library_routes_keep_focus_visible_without_mutating_cached_content() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.unified = true;
    menu.set_training_category(0);
    input(&mut menu, p, 0, true);
    menu_action(&mut menu, p, "Edit sequence", true);
    assert!(menu.recipe_editing);
    let mut modes = Vec::new();
    for button in [
        0,
        MAPPER_L | kirby_assist_core::ledge_trap::DPAD_DOWN,
        MAPPER_L | MAPPER_A,
        MAPPER_L | MAPPER_B,
        MAPPER_L | MAPPER_Y,
    ] {
        input(&mut menu, p, 0, true);
        input(&mut menu, p, button, true);
        menu.appearance.show_help = true;
        let mut snapshot = view::build(p, &menu, false, 0).unwrap();
        modes.push(snapshot.mode);
        let before = (
            menu.revision,
            menu.content_revision,
            menu.row,
            menu.recipe_editing,
            menu.managing(),
        );
        let pointers: Vec<_> = snapshot.body.iter().map(|line| line.as_ptr()).collect();
        for (width, height) in [(640.0, 360.0), (1280.0, 720.0)] {
            snapshot.appearance.text_size = 24;
            snapshot.appearance.scale = 200;
            for _ in 0..2 {
                TRACE.with(|t| *t.borrow_mut() = Trace::default());
                unsafe {
                    full::render(&snapshot, width, height);
                }
                TRACE.with(|t| {
                    let t = t.borrow();
                    let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
                    assert!(
                        workspace.y <= workspace.height + 4.0,
                        "editor reference overflow"
                    );
                    assert!(
                        t.smallest_font >= (12.0_f32 * height / 720.0).max(8.0),
                        "editor font {}",
                        t.smallest_font
                    );
                    if let Some(focus) = snapshot.focus {
                        if let Some(detail) =
                            snapshot.body_details.get(focus).and_then(|row| row.last())
                        {
                            let r = t
                                .finished
                                .iter()
                                .find(|r| r.name == "##recipe_actions")
                                .unwrap();
                            let expected = match snapshot.body_widgets.get(focus) {
                                Some(view::PanelWidget::Choice { value, .. }) | Some(view::PanelWidget::Field { value, .. }) => value.as_c_str(),
                                Some(view::PanelWidget::Action { label }) => label.as_c_str(),
                                Some(view::PanelWidget::Toggle { enabled, .. }) => if *enabled { c"ON" } else { c"OFF" },
                                Some(view::PanelWidget::Meter { value, .. }) => value.as_c_str(),
                                _ => detail.value.as_c_str(),
                            };
                            let (_, _, y, h) = t
                                .layout_text
                                .iter()
                                .find(|(name, text, _, _)| {
                                    name == &r.name && text == expected.to_str().unwrap()
                                })
                                .unwrap_or_else(|| panic!("missing focused value {expected:?}"));
                            assert!(
                                *y + *h > r.scroll && *y < r.scroll + r.height,
                                "focused field clipped: {width}x{height}, mode={}, y={y}, h={h}, scroll={}, height={}, value={expected:?}", snapshot.mode, r.scroll, r.height
                            );
                        }
                    }
                });
            }
        }
        assert_eq!(
            before,
            (
                menu.revision,
                menu.content_revision,
                menu.row,
                menu.recipe_editing,
                menu.managing()
            )
        );
        assert_eq!(
            pointers,
            snapshot
                .body
                .iter()
                .map(|line| line.as_ptr())
                .collect::<Vec<_>>()
        );
    }
    assert!(modes.contains(&1));
    menu.set_training_category(1);
    input(&mut menu, p, 0, true);
    menu_action(&mut menu, p, "Manage recipe", true);
    let snapshot = view::build(p, &menu, false, 0).unwrap();
    assert_eq!(snapshot.mode, 2, "builtin library route");
    input(&mut menu, p, 0, true);
    menu_action(&mut menu, p, "Confirm selected item / erase character", true);
    let rename = view::build(p, &menu, false, 0).unwrap();
    assert!(rename.focus.is_none());
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&rename, 640.0, 360.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        let form = t
            .finished
            .iter()
            .find(|r| r.name == "##recipe_actions")
            .unwrap();
        assert!(form.height > 0.0);
        if form.y > form.height {
            assert!(t.text.iter().any(|text| text == "Hold L, then choose Actions > Details"));
        }
    });
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 640.0, 360.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(workspace.y <= workspace.height + 4.0);
    });
}

#[test]
fn overflowing_static_context_is_disclosed_without_shrinking_or_claiming_scroll_controls() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.details=(0..50).map(|_| view::Detail {
        label:None, value:std::ffi::CString::new("Long static reference explanation with no independent controller navigation route.").unwrap(), control:false,
    }).collect();
    for (width, height) in [(640.0, 360.0), (1280.0, 720.0)] {
        TRACE.with(|t| *t.borrow_mut() = Trace::default());
        unsafe {
            full::render(&snapshot, width, height);
        }
        TRACE.with(|t| {
            let t = t.borrow();
            assert!(t.smallest_font >= (12.0_f32 * height / 720.0).max(8.0));
            assert!(t.text.iter().any(|text| text == "Hold L: D-pad Move/Adjust | R3 Select | Minus Show/Hide"));
            assert!(!t.finished.iter().any(|r| r.name == "##reference"));
            let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
            assert!(workspace.y <= workspace.height + 4.0);
        });
    }
}

#[test]
fn oversized_unfocused_form_discloses_unreachable_text_at_readable_size() {
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let menu = MenuSelection::new(&p.menu_options);
    let mut snapshot = view::build(p, &menu, false, 0).unwrap();
    snapshot.mode = 2;
    snapshot.focus = None;
    snapshot.body = (0..40)
        .map(|_| {
            std::ffi::CString::new("Long source-owned form text without a controller cursor")
                .unwrap()
        })
        .collect();
    snapshot.body_widgets.clear();
    snapshot.body_details.clear();
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        full::render(&snapshot, 640.0, 360.0);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert!(t.smallest_font >= 8.0);
        assert!(t
            .text
            .iter()
            .any(|text| text == "Hold L, then choose Actions > Details"));
        let workspace = t.finished.iter().find(|r| r.name == "##workspace").unwrap();
        assert!(workspace.y <= workspace.height + 4.0);
    });
}

#[test]
fn details_document_preserves_every_category_and_manual_scroll_reaches_both_ends() {
    lightweight::reset_details_scroll();
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.unified = true;
    for category in 0..MenuSelection::TRAINING_CATEGORIES.len() {
        menu.set_training_category(category as u8);
        menu.appearance.show_help = false;
        menu.details_open = true;
        menu.details_session = 1000 + category as u64;
        let original = menu.recipe_panel(&p.menu_options);
        let mut snapshot = view::build(p, &menu, false, category as u64).unwrap();
        for source in original
            .header
            .iter()
            .chain(&original.body)
            .chain(&original.footer)
        {
            let expected = source.replace(['·', '•', '–', '—'], "-").replace('→', ">").replace('←', "<");
            assert!(snapshot
                .details_document
                .iter()
                .any(|line| line.to_str().unwrap() == expected));
        }
        snapshot
            .details_document
            .insert(0, std::ffi::CString::new("DOCUMENT START").unwrap());
        snapshot.details_document.extend((0..40).map(|i| {
            std::ffi::CString::new(format!("Reference line {i} with readable body text")).unwrap()
        }));
        snapshot
            .details_document
            .push(std::ffi::CString::new("DOCUMENT END").unwrap());
        snapshot.details_reader = snapshot.details_document.clone();
        let mut last_scroll = 0.0;
        for counter in [0, 10000, 9999] {
            snapshot.details_scroll = counter;
            TRACE.with(|t| *t.borrow_mut() = Trace::default());
            unsafe {
                full::render(&snapshot, 640.0, 360.0);
            }
            TRACE.with(|t| {
                let t = t.borrow();
                assert!(t.smallest_font >= 8.0);
                let r = t
                    .finished
                    .iter()
                    .find(|r| r.name == "##page_details")
                    .unwrap();
                if counter == 0 {
                    assert_eq!(r.scroll, 0.0);
                }
                if counter == 10000 {
                    let (_, _, y, h) = t
                        .layout_text
                        .iter()
                        .find(|(_, text, _, _)| text == "DOCUMENT END")
                        .unwrap();
                    assert!(
                        *y >= r.scroll && *y + *h <= r.scroll + r.height + 1.0,
                        "document end inaccessible"
                    );
                    last_scroll = r.scroll;
                }
                if counter == 9999 {
                    assert!(r.scroll < last_scroll, "overscroll did not reverse");
                }
                for text in &snapshot.details_document {
                    assert!(t.text.iter().any(|line| line == text.to_str().unwrap()));
                }
            });
        }
    }
}

#[test]
fn details_cache_preserves_editor_library_and_rename_data_and_compact_cursor_updates() {
    lightweight::reset_details_scroll();
    let profiles = profiles();
    let p = profiles.profile(15).unwrap();
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.menu_hidden = false;
    menu.unified = true;
    menu.set_training_category(1);
    for button in [
        MAPPER_L | MENU_STICK_CLICK,
        MAPPER_L | MAPPER_B,
        MAPPER_L | MAPPER_A,
    ] {
        input(&mut menu, p, 0, true);
        input(&mut menu, p, button, true);
        menu.details_open = true;
        menu.details_session = menu.details_session.wrapping_add(1);
        let snapshot = view::build(p, &menu, false, 700).unwrap();
        let original = menu.recipe_panel(&p.menu_options);
        for source in original
            .header
            .iter()
            .chain(&original.body)
            .chain(&original.footer)
        {
            assert!(snapshot
                .details_document
                .iter()
                .any(|line| line.to_str().unwrap() == source));
        }
        menu.details_open = false;
    }
    let mut menu = MenuSelection::new(&p.menu_options);
    menu.begin_match();
    input(&mut menu, p, 0, false);
    menu.details_open = true;
    menu.details_session = 9000;
    let mut snapshot = view::build(p, &menu, false, 901).unwrap();
    let pointers: Vec<_> = snapshot
        .details_document
        .iter()
        .map(|line| line.as_ptr())
        .collect();
    menu.details_scroll = 10;
    assert!(snapshot.refresh_cursor(p, &menu, false, 901));
    assert_eq!(snapshot.details_scroll, 10);
    assert_eq!(
        pointers,
        snapshot
            .details_document
            .iter()
            .map(|line| line.as_ptr())
            .collect::<Vec<_>>()
    );
    TRACE.with(|t| *t.borrow_mut() = Trace::default());
    unsafe {
        lightweight::draw(
            &snapshot,
            bindings::ImVec2_c {
                x: 1280.0,
                y: 720.0,
            },
            1.0,
        );
    }
    TRACE.with(|t| {
        assert!(t
            .borrow()
            .finished
            .iter()
            .any(|r| r.name == "##page_details"))
    });
    menu.details_session += 1;
    assert!(!snapshot.refresh_cursor(p, &menu, false, 901));
}
