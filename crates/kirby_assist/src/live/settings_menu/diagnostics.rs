// Dashboard drawn entirely from copied status.
use super::{icon_label, palette, section, style, MenuIcon};
use imgui_api::bindings::*;
use std::{
    ffi::{CStr, CString},
    ops::Deref,
    sync::{atomic::{AtomicUsize, Ordering}, Mutex, MutexGuard},
    time::{Duration, Instant},
};

struct Metric {
    label: &'static CStr,
    value: CString,
    flagged: bool,
}

pub(super) struct TelemetryReport {
    headline: CString,
    icon: MenuIcon,
    tint: fn() -> ImVec4_c,
    metrics: Vec<Metric>,
}

impl TelemetryReport {
    pub(super) fn metric_count(&self) -> usize {
        self.metrics.len()
    }
}

pub(super) unsafe fn draw_telemetry_report(report: &TelemetryReport, scale: f32) {
    icon_label(&report.headline, report.icon, scale, (report.tint)());
    for metric in &report.metrics {
        match metric.label.to_bytes() {
            b"Frames / bytes" => section(c"Stream", palette::value()),
            b"Queued / dropped" => section(c"Health", palette::value()),
            _ => {}
        }
        style::choice(metric.label, &metric.value, None, metric.flagged, false, scale, palette::action());
    }
}

static REQUESTED_REPORT: AtomicUsize = AtomicUsize::new(usize::MAX);
static REPORT: Mutex<Option<(usize, Instant, TelemetryReport)>> = Mutex::new(None);

pub(super) struct ReportGuard(MutexGuard<'static, Option<(usize, Instant, TelemetryReport)>>);

impl Deref for ReportGuard {
    type Target = TelemetryReport;

    fn deref(&self) -> &TelemetryReport {
        &self.0.as_ref().unwrap().2
    }
}

// Drawing only borrows a complete report. Construction and destruction stay
// on the menu worker, including when the renderer holds the previous report.
pub(super) fn telemetry_report(section: usize) -> Option<ReportGuard> {
    REQUESTED_REPORT.store(section, Ordering::Release);
    let cached = REPORT.try_lock().ok()?;
    cached.as_ref().filter(|(page, _, _)| *page == section)?;
    Some(ReportGuard(cached))
}

pub(super) fn deactivate_telemetry_report() {
    REQUESTED_REPORT.store(usize::MAX, Ordering::Release);
}

pub(super) fn refresh_telemetry_report() {
    let section = REQUESTED_REPORT.load(Ordering::Acquire);
    if section == usize::MAX {
        return;
    }
    let Ok(cached) = REPORT.try_lock() else {
        return;
    };
    if cached.as_ref().is_some_and(|(page, updated, _)| {
        *page == section && updated.elapsed() < Duration::from_millis(250)
    }) {
        return;
    }
    drop(cached);
    let report = build_report(section);
    if REQUESTED_REPORT.load(Ordering::Acquire) != section {
        return;
    }
    if let Ok(mut cached) = REPORT.try_lock() {
        let retired = cached.replace((section, Instant::now(), report));
        drop(cached);
        drop(retired);
    }
}


fn assist_name(owner: Option<kirby_assist_core::assistance::controller::action_owner::Owner>) -> &'static str {
    owner.map_or("None", kirby_assist_core::assistance::controller::action_owner::Owner::label)
}

fn assist_names(mask: u16) -> String {
    use kirby_assist_core::assistance::controller::action_owner::Owner;
    if mask == 0 { return "None".into(); }
    Owner::ALL.into_iter().filter(|&o| mask & (1 << o as u8) != 0)
        .map(|o| assist_name(Some(o))).collect::<Vec<_>>().join(", ")
}

fn build_report(section: usize) -> TelemetryReport {
    let assist = section == 1;
    let report = assist.then(crate::live::assist_report).flatten();
    use crate::reader_client::transport;
    let status = transport::status();
    let available = transport::reader_available();
    let enabled = available && status.reader;
    let (headline, tint): (String, fn() -> ImVec4_c) = if assist {
        match report {
            None => ("Reading assist status".to_owned(), palette::muted),
            Some(_) => ("Assistance status".to_owned(), palette::action),
        }
    } else if !available {
        ("Menu only / Reader unavailable".into(), palette::muted)
    } else if !status.enabled && status.error {
        ("TCP 42420 / Off / Network error".into(), palette::error)
    } else if !status.enabled {
        ("TCP 42420 / Off".into(), palette::muted)
    } else if status.error {
        ("TCP 42420 / On / Network error".into(), palette::error)
    } else if status.connected {
        ("TCP 42420 / Connected".into(), palette::success)
    } else {
        ("TCP 42420 / Waiting for receiver".into(), palette::action)
    };

    let mut metrics = Vec::with_capacity(if assist { 10 } else { 7 });
    let mut add = |label, value: String, flagged| {
        if let Ok(value) = CString::new(value) {
            metrics.push(Metric { label, value, flagged });
        }
    };
    match section {
        1 => {
            if let Some(r) = report {
                if let Some(mode) = r.mode_status {
                    add(c"Mode", mode.into(), false);
                }
                if let Some(status) = r.binding_status.filter(|s| Some(*s) != r.mode_status) {
                    add(c"Custom buttons", status.into(), status.starts_with("Waiting") || status == "New presses blocked");
                }
                add(c"Active assist", assist_name(r.active_owner).into(), false);
                if let Some(action) = r.pending_action {
                    add(c"Awaiting startup", format!("{action:?}"), false);
                }
                if r.enabled {
                    if let Some(reason) = r.last_skip {
                        add(c"Last skip", format!("{reason:?}"), true);
                        add(c"Skipped polls", r.skipped.to_string(), false);
                    }
                    if let Some(result) = r.last_outcome {
                        let detail = result.rejection.map_or_else(
                            || format!("{:?}", result.phase), |reason| format!("{reason:?}"));
                        add(c"Last result", format!("{} / {detail}", assist_name(result.owner)), result.rejection.is_some());
                    } else if let Some(reason) = r.rejected {
                        add(c"Last rejection", format!("{reason:?}"), true);
                    }
                    if let Some(last) = r.last {
                        add(c"Last request", format!("{} / {:?}", assist_name(last.owner), last.phase), false);
                        add(c"Poll / update", format!("{} / {}", last.input_tick, last.snapshot.update), false);
                        if let Some(target) = last.target {
                            add(c"Target ID", target.to_string(), false);
                        }
                    }
                    if let Some(average) = r.latency.total_us.checked_div(r.latency.samples) {
                        add(c"Mapper avg / max", format!("{average} / {} us", r.latency.maximum_us), false);
                    }
                    if r.outcomes != [0; 3] {
                        let [confirmed, rejected, cancelled] = r.outcomes;
                        add(c"OK / reject / cancel", format!("{confirmed} / {rejected} / {cancelled}"), false);
                    }
                    let d = r.training;
                    for (owner, reason) in d.waits.iter().flatten() {
                        add(c"Recent wait", format!("{} / {reason}", owner.label()), false);
                    }
                    if let Some(event) = d.conflict {
                        add(c"Last conflict", assist_names(event.proposed), false);
                        add(c"Selected", assist_name(event.owner).into(), false);
                        let rules = event.blocked & !event.grab_blocked;
                        if rules != 0 { add(c"Blocked by rules", assist_names(rules), true); }
                        if event.grab_blocked != 0 { add(c"Waiting for grab", assist_names(event.grab_blocked), true); }
                        if event.priority_lost() != 0 { add(c"Lost priority", assist_names(event.priority_lost()), false); }
                    } else {
                        add(c"Last conflict", "None observed".into(), false);
                    }
                    for (label, value) in [(c"Turn assist", d.turn), (c"Kirby trip", d.trip), (c"Forward smash", d.smash)] {
                        if let Some(value) = value { add(label, value.into(), false); }
                    }
                } else {
                    add(c"Decision history", "Tracing off".into(), false);
                }
            }
        }
        _ => {
            let reader = if !available { "Unavailable" } else if enabled { "On" } else { "Off" };
            add(c"Assist sampling", reader.into(), false);
            add(c"Live Editor 42421", crate::live::live_editor::status(), false);
            add(c"Frames / bytes", format!("{} / {}", status.frames, status.bytes), false);
            add(c"FPS / bytes per sec", format!("{} / {}", status.fps, status.bytes_per_sec), false);
            add(c"Queued / dropped", format!("{} / {}", status.queued, status.dropped), status.dropped != 0);
            add(c"Read failures", status.read_failures.to_string(), status.read_failures != 0);
        }
    };
    TelemetryReport {
        icon: if assist { MenuIcon::Recipe } else { MenuIcon::Tcp },
        headline: CString::new(headline).unwrap_or_else(|_| c"Telemetry".to_owned()),
        tint,
        metrics,
    }
}
