//! Exercise the production snapshot builder and draw calls on the host.
//! Host fixtures supply ImGui, assist reports and TCP status without opening sockets.
#![allow(
    dead_code,
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    unexpected_cfgs
)]
extern crate self as imgui_api;
mod live {
    pub mod live_editor { pub fn status() -> String { "Off".into() } }
    pub mod master_switch {
        pub fn player() -> u32 { 0 }
    }
    pub fn assist_report() -> Option<kirby_assist_core::shared::reliability::AssistReport> {
        use kirby_assist_core::shared::reliability::{DecisionTrace, Latency, Rejection};
        let mut trace = DecisionTrace::<2>::new();
        trace.set_enabled(true);
        trace.note_wait(kirby_assist_core::assistance::controller::action_owner::Owner::Defense, "shield recovery");
        trace.skip(Rejection::Stale);
        let mut latency = Latency::default();
        latency.observe(100);
        latency.observe(800);
        Some(trace.report(latency))
    }
}
mod reader_client {
    pub mod transport {
        #[derive(Default)]
        pub struct Status {
            pub reader: bool, pub enabled: bool, pub connected: bool, pub error: bool,
            pub frames: u64, pub dropped: u64, pub read_failures: u64, pub queued: usize,
            pub bytes: u64, pub fps: u64, pub bytes_per_sec: u64,
        }
        pub fn status() -> Status { Status { reader: true, ..Default::default() } }
        pub fn reader_available() -> bool { true }
    }
}
use kirby_assist_core::fighters::fighter_profiles::{FighterProfile, FighterProfiles};
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::settings_menu::{MENU_STICK_CLICK, MenuRow, MenuSelection};
use kirby_assist_core::shared::native_input::*;
use std::{
    cell::RefCell,
    ffi::{c_char, c_void, CStr},
};
// Keep the production view without rerunning live_menu's embedded suites.
macro_rules! owned_menu_tests {
    ($suite:ident; $($items:item)*) => {};
}

#[path = "../../kirby_assist/src/live/settings_menu/view.rs"]
mod view;
use view::Snapshot;
#[path = "../../kirby_assist/src/live/settings_menu/style.rs"]
mod style;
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
        assert!(
            !self.cursor_explicit || self.y <= self.content_max_y,
            "ImGui cursor extends parent boundaries without an item: {} ({} > {})",
            self.name,
            self.y,
            self.content_max_y
        );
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
    style_vectors: Vec<(i32, [f32; 2])>,
    child_flags: Vec<(String, i32)>,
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
    windows: Vec<([f32; 2], [f32; 2])>,
    window_bounds: Vec<([f32; 2], [f32; 2])>,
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
include!("menu_render/bindings.rs");
mod full {
    mod diagnostics { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../kirby_assist/src/live/settings_menu/diagnostics.rs")); }
    use diagnostics::{draw_telemetry_report, telemetry_report, TelemetryReport};
    use super::*;
    use bindings::*;
    use std::sync::Mutex;
    use style::palette;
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
    static REPORT_TEST: Mutex<()> = Mutex::new(());
    unsafe fn card_text(value: &CStr) {
        igPushTextWrapPos(0.0);
        igTextUnformatted(value.as_ptr(), std::ptr::null());
        igPopTextWrapPos();
    }
    include!("../../kirby_assist/src/live/settings_menu/presentation.rs");
    #[test]
    fn telemetry_draw_only_borrows_reports_and_worker_retries_contention() {
        let _serial = REPORT_TEST.lock().unwrap();
        let source = include_str!("../../kirby_assist/src/live/settings_menu/diagnostics.rs");
        let draw = source.split("fn telemetry_report(").nth(1).unwrap()
            .split("pub(super) fn refresh_telemetry_report").next().unwrap();
        assert!(!draw.contains("build_report("));
        drop(telemetry_report(0));
        diagnostics::refresh_telemetry_report();
        let report = telemetry_report(0).unwrap();
        let pointer = &*report as *const TelemetryReport;
        assert!(telemetry_report(1).is_none(), "draw never waits for a busy report");
        diagnostics::refresh_telemetry_report();
        drop(report);
        assert_eq!(&*telemetry_report(0).unwrap() as *const TelemetryReport, pointer);
        drop(telemetry_report(1));
        diagnostics::refresh_telemetry_report();
        assert!(telemetry_report(1).is_some());
        assert!(telemetry_report(0).is_none(), "never draw the wrong page");
        diagnostics::deactivate_telemetry_report();
        diagnostics::refresh_telemetry_report();
        assert!(telemetry_report(1).is_some(), "inactive worker keeps the existing report");
        diagnostics::deactivate_telemetry_report();
        let refresh = source.split("fn refresh_telemetry_report()").nth(1).unwrap()
            .split("fn build_report(").next().unwrap();
        assert!(refresh.find("section == usize::MAX").unwrap()
            < refresh.find("build_report(section)").unwrap());
    }

    pub unsafe fn detail(detail: &view::Detail) {
        igBegin(
            c"##detail_test".as_ptr(),
            std::ptr::null_mut(),
            ImGuiWindowFlags_NoInputs,
        );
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
        let _serial = REPORT_TEST.lock().unwrap();
        // Simulate the independent menu worker before rendering a telemetry page.
        if snapshot.telemetry {
            drop(telemetry_report(snapshot.telemetry_section));
            diagnostics::refresh_telemetry_report();
        }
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

include!("menu_render/navigation.rs");
mod support;
use support::FIXTURE_KIND;

fn profiles() -> FighterProfiles {
    support::menu_profiles("First recipe")
}
fn input(m: &mut MenuSelection, p: &FighterProfile, buttons: u32, training: bool) {
    m.input_with_editing(buttons, &p.menu_options, training);
}

fn direct_command(m: &mut MenuSelection, p: &FighterProfile, label: &str, training: bool) {
    if matches!(label, "Undo appearance" | "Restore appearance defaults") {
        m.appearance_row = if label == "Undo appearance" { 13 } else { 12 };
        input(m, p, MAPPER_L, training);
        input(m, p, MAPPER_L | MENU_STICK_CLICK, training);
        input(m, p, MAPPER_L, training);
        if label == "Restore appearance defaults" {
            assert_eq!(m.dropdown_title(), Some("Confirm reset"));
            for key in [kirby_assist_core::manual_controls::DPAD_RIGHT, MENU_STICK_CLICK] {
                input(m, p, MAPPER_L | key, training);
                input(m, p, MAPPER_L, training);
            }
        }
        return;
    }
    if let Some(page) = match label {
        "Button bindings" => Some(1),
        "Assist settings" => Some(2),
        _ => None,
    } {
        for _ in 0..6 {
            if m.training_category == page { break; }
            input(m, p, MAPPER_L, training);
            input(m, p, MAPPER_L | MAPPER_ZR, training);
            input(m, p, MAPPER_L, training);
        }
        assert_eq!(m.training_category, page);
        return;
    }
    if label == "Pages" { return; }
    let label = match label {
        "Categories" => "Back",
        other => other,
    };
    input(m, p, 0, training);
    let controls = m.menu_actions();
    if !controls.contains(&label) {
        let (group, item) = match label {
            "Next step" => ("Navigate", label),
            "Steps" => ("Navigate", "Browse steps"),
            "Delete step" | "Duplicate step" => ("Edit steps", label),
            "Undo last edit" => ("History", "Undo"),
            "Use sequence or template" => ("Clipboard", "Load steps"),
            "Rename sequence" | "Delete sequence" => ("Sequence", label),
            "Set as default" => ("Sequence", "Set default"),
            _ => panic!("Missing {label} in {controls:?}"),
        };
        direct_command(m, p, group, training);
        let items = m.command_labels();
        let index = items.iter().position(|row| row == item || label == "Steps" && row == "Edit step fields")
            .unwrap_or_else(|| panic!("Missing {item} in {items:?}"));
        for _ in 0..index {
            input(m, p, MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT, training);
            input(m, p, MAPPER_L, training);
        }
        input(m, p, MAPPER_L | MENU_STICK_CLICK, training);
        input(m, p, MAPPER_L, training);
        return;
    }
    let cursor = controls.iter().position(|action| *action == label).unwrap();
    input(m, p, MAPPER_L | MENU_STICK_CLICK, training);
    input(m, p, MAPPER_L, training);
    if controls.len() == 1 { return; }
    for _ in 0..cursor {
        input(m, p, MAPPER_L | kirby_assist_core::manual_controls::DPAD_RIGHT, training);
        input(m, p, MAPPER_L, training);
    }
    assert_eq!(m.menu_action_cursor, Some(cursor));
    input(m, p, MAPPER_L | MENU_STICK_CLICK, training);
    input(m, p, MAPPER_L, training);
}

fn render_default(snapshot: &Snapshot, width: f32, height: f32) {
    TRACE.with(|trace| *trace.borrow_mut() = Trace::default());
    unsafe { full::render(snapshot, width, height); }
}

fn draw(snapshot: &Snapshot, collapse: bool) -> Vec<String> {
    TRACE.with(|t| {
        *t.borrow_mut() = Trace {
            collapse,
            ..Default::default()
        }
    });
    unsafe {
        full::render(snapshot, 1280., 720.);
    }
    TRACE.with(|t| {
        let t = t.borrow();
        assert_eq!((t.colors, t.vars, t.fonts, t.wraps), (0, 0, 0, 0));
        assert_eq!(t.begins, t.ends);
        t.text.clone()
    })
}

include!("menu_render/snapshots.rs");
include!("menu_render/publisher.rs");
include!("menu_render/widgets.rs");
