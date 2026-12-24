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
    note: &'static CStr,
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
            b"Receiver" => section(c"Stream", palette::value()),
            b"Queued / dropped" => section(c"Health", palette::value()),
            _ => {}
        }
        style::choice(metric.label, &metric.value, None, metric.flagged, false, scale, palette::action());
    }
    if !report.note.to_bytes().is_empty() {
        section(report.note, palette::muted());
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

fn button_names(mut mask: u32, mapped: bool) -> String {
    use kirby_assist_core::shared::native_input::*;
    let names: &[(u32, &str)] = if mapped {
        &[(MAPPED_ATTACK, "Attack"), (MAPPED_SPECIAL, "Special"), (MAPPED_CATCH, "Grab"),
          (MAPPED_GUARD, "Shield"), (MAPPED_JUMP, "Jump"), (MAPPED_JUMP_MINI, "Short hop"),
          (MAPPED_ATTACK_RAW, "Raw attack"), (MAPPED_GUARD_HOLD, "Hold guard")]
    } else {
        &[(MAPPER_A, "A"), (MAPPER_B, "B"), (MAPPER_X, "X"), (MAPPER_Y, "Y"),
          (MAPPER_L, "L"), (MAPPER_R, "R"), (MAPPER_ZL, "ZL"), (MAPPER_ZR, "ZR")]
    };
    let mut parts = Vec::new();
    for &(bit, label) in names {
        if mask & bit != 0 { parts.push(label.to_owned()); mask &= !bit; }
    }
    if mask != 0 { parts.push(format!("0x{mask:X}")); }
    if parts.is_empty() { "None".into() } else { parts.join(" + ") }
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
    let assist = matches!(section, 1 | 2);
    let report = assist.then(crate::live::assist_report).flatten();
    use crate::reader_client::transport;
    let status = transport::status();
    let available = transport::reader_available();
    let enabled = available && transport::reader_enabled();
    let (headline, tint): (String, fn() -> ImVec4_c) = if assist {
        match report {
            None => ("Reading assist status".to_owned(), palette::muted),
            Some(report) if !report.enabled => ("Decision tracing inactive".to_owned(), palette::muted),
            Some(_) if section == 2 => ("Training diagnostics".to_owned(), palette::action),
            Some(report) if report.latency.samples == 0 => ("No timed polls".to_owned(), palette::muted),
            Some(_) => ("Assist decisions".to_owned(), palette::action),
        }
    } else if !enabled {
        ("TCP 42420 / Off / Unavailable".into(), palette::muted)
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
    let add_blocks = |add: &mut dyn FnMut(&'static CStr, String, bool), blocked: u16, grab: u16| {
        let rules = blocked & !grab;
        add(c"Blocked by rules", assist_names(rules), rules != 0);
        if grab != 0 { add(c"Waiting for grab", assist_names(grab), true); }
    };
    let note = match section {
        2 => {
            if let Some(r) = report.filter(|r| r.enabled) {
                add(c"Controller", r.binding_status.unwrap_or("Unknown").into(), false);
                add(c"Active assist", assist_name(r.active_owner).into(), false);
                let d = r.training;
                if let Some(event) = d.conflict {
                    add(c"Last conflict", format!("Poll {}", event.input_tick), false);
                    add(c"Selected", assist_name(event.owner).into(), false);
                    add_blocks(&mut add, event.blocked, event.grab_blocked);
                    add(c"Lost priority", assist_names(event.priority_lost()), false);
                    if let Some(reason) = event.rejection {
                        add(c"Reason", format!("{reason:?}"), true);
                    }
                } else {
                    add(c"Last conflict", "None observed".into(), false);
                }
                add(c"Turn assist", d.turn.unwrap_or("No request").into(), false);
                add(c"Last native tilt", d.tilt.unwrap_or("None observed").into(), false);
                add(c"Kirby trip", d.trip.unwrap_or("No tilt").into(), false);
                if let Some(contact) = d.trip_contact {
                    add(c"Slip evidence", contact.into(), false);
                }
                if let Some(frame) = d.buffer_frame {
                    add(c"Smash buffer", format!("Frame {frame}"), false);
                }
                add(c"Forward smash", d.smash.unwrap_or("None observed").into(), false);
            }
            c"Requests can precede startup"
        }
        1 => {
            if let Some(report) = report {
                let time = report.latency;
                if let Some(status) = report.binding_status {
                    add(c"Custom buttons", status.into(), status.starts_with("Waiting") || status == "New presses blocked");
                }
                add(c"Committed owner", assist_name(report.active_owner).into(), false);
                if let Some(reason) = report.mode_status {
                    add(c"Mode status", reason.into(), false);
                }
                if let Some(age) = report.sample_age_ms {
                    add(c"Request age", format!("{age} ms"), false);
                }
                if let Some(action) = report.pending_action {
                    add(c"Awaiting startup", format!("{action:?}"), false);
                }
                if let Some(last) = report.last {
                    let owner = assist_name(last.owner);
                    add(c"Last proposal", format!("{owner} / {:?}", last.phase), false);
                    add(c"Tick / target", format!("{} / {}", last.input_tick,
                        last.target.map_or_else(|| "-".into(), |id| id.to_string())), false);
                    add(c"Proposed", assist_names(last.proposed), false);
                    add_blocks(&mut add, last.blocked, last.grab_blocked);
                    if last.priority_lost() != 0 {
                        add(c"Lost priority", assist_names(last.priority_lost()), false);
                    }
                    add(c"Requested", button_names(last.requested, false), false);
                    if matches!(last.phase, kirby_assist_core::shared::reliability::ActionPhase::Selected
                        | kirby_assist_core::shared::reliability::ActionPhase::Submitted) {
                        add(c"Mapped", "Awaiting feedback".into(), false);
                    } else {
                        add(c"Mapped", button_names(last.observed, true), false);
                    }
                    add(c"Input masks", format!("{:X} / {:X}", last.requested, last.observed), false);
                }
                if let Some(reason) = report.rejected {
                    add(c"Recent rejection", format!("{reason:?}"), true);
                }
                if let Some(reason) = report.last_skip {
                    add(c"Skipped / last reason", format!("{} / {reason:?}", report.skipped), true);
                }
                if let Some((reason, count)) = report.common_rejection {
                    add(c"Frequent rejection", format!("{reason:?} ({count})"), true);
                }
                if report.last_outcome.is_some() {
                    let [confirmed, rejected, cancelled] = report.outcomes;
                    add(c"Confirmed / rejected / cancelled", format!("{confirmed} / {rejected} / {cancelled}"), false);
                    for event in report.recent.iter().flatten() {
                        add(c"Recent outcome", format!("{} / {} / {:?}", event.input_tick,
                            assist_name(event.owner), event.phase), false);
                    }
                }
                add(c"Polls / overwrites", format!("{} / {}", time.samples, report.overwritten), false);
                if let Some(mean) = time.total_us.checked_div(time.samples) {
                    add(c"Mean / max (us)", format!("{mean} / {}", time.maximum_us), false);
                    add(c"Over 250 / 750 us", format!("{} / {}", time.over_250_us, time.over_750_us),
                        time.over_750_us.saturating_mul(100) > time.samples);
                }
            }
            c"Recent trace / Timing excludes native mapping"
        }
        _ => {
            let reader = if !available { "Unavailable" } else if enabled { "On" } else { "Off" };
            add(c"Controller", format!("P{}", crate::live::master_switch::player() + 1), false);
            add(c"Native Reader", reader.into(), false);
            add(c"Live Editor 42421", crate::live::live_editor::status(), false);
            if available {
                let hint = if enabled { "L + R3: Editor, reader, TCP" } else { "L + R3: Enable reader for TCP" };
                add(c"Session only", hint.into(), false);
            }
            add(c"Receiver", "Private LAN / Send only".into(), false);
            add(c"Frames / bytes", format!("{} / {}", status.frames, status.bytes), false);
            add(c"FPS / bytes per sec", format!("{} / {}", status.fps, status.bytes_per_sec), false);
            add(c"Queued / dropped", format!("{} / {}", status.queued, status.dropped), status.dropped != 0);
            add(c"Read failures", status.read_failures.to_string(), status.read_failures != 0);
            c"Telemetry is read-only"
        }
    };
    TelemetryReport {
        icon: if assist { MenuIcon::Recipe } else { MenuIcon::Tcp },
        headline: CString::new(headline).unwrap_or_else(|_| c"Telemetry".to_owned()),
        tint,
        note,
        metrics,
    }
}
