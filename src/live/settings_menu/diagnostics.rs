// Recorder dashboard drawn entirely from copied recorder status.
use super::{icon_label, palette, section, style, MenuIcon};
use imgui_api::bindings::*;
use std::{
    ffi::{CStr, CString},
    ops::Deref,
    sync::{atomic::{AtomicUsize, Ordering}, Mutex, MutexGuard},
    time::{Duration, Instant},
};

struct LogMetric {
    label: &'static CStr,
    value: CString,
    tint: ImVec4_c,
}

pub(super) struct LogReport {
    headline: CString,
    tint: ImVec4_c,
    metrics: Vec<LogMetric>,
    note: &'static CStr,
    filename: Option<CString>,
}

impl LogReport {
    pub(super) fn metric_count(&self) -> usize {
        self.metrics.len()
    }
}

pub(super) unsafe fn draw_log_report(report: &LogReport, scale: f32) {
    icon_label(&report.headline, MenuIcon::Save, scale, report.tint);
    for metric in &report.metrics {
        style::design::choice(
            metric.label,
            &metric.value,
            None,
            false,
            false,
            scale,
            metric.tint,
        );
    }
    if !report.note.to_bytes().is_empty() {
        section(report.note, palette::muted());
    }
    if let Some(name) = &report.filename {
        section(c"Last saved file", palette::muted());
        section(name, palette::text());
    }
}

static REQUESTED_REPORT: AtomicUsize = AtomicUsize::new(usize::MAX);
static REPORT: Mutex<Option<(usize, Instant, LogReport)>> = Mutex::new(None);

pub(super) struct ReportGuard(MutexGuard<'static, Option<(usize, Instant, LogReport)>>);

impl Deref for ReportGuard {
    type Target = LogReport;

    fn deref(&self) -> &LogReport {
        &self.0.as_ref().unwrap().2
    }
}

// Drawing only borrows a complete report. Construction and destruction stay
// on the menu worker, including when the renderer holds the previous report.
pub(super) fn recording_report(section: usize) -> Option<ReportGuard> {
    REQUESTED_REPORT.store(section, Ordering::Release);
    let cached = REPORT.try_lock().ok()?;
    cached.as_ref().filter(|(page, _, _)| *page == section)?;
    Some(ReportGuard(cached))
}

pub(super) fn deactivate_recording_report() {
    REQUESTED_REPORT.store(usize::MAX, Ordering::Release);
}

pub(super) fn refresh_recording_report() {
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

fn build_report(section: usize) -> LogReport {
    use crate::game_reader::recording::EndReason;
    let status = crate::game_reader::recording_status();
    let (headline, tint) = if let Some(error) = status.startup_error {
        (error.to_owned(), palette::error())
    } else if status.busy {
        ("Reading recorder status".to_owned(), palette::muted())
    } else if !status.enabled {
        ("Recording disabled".to_owned(), palette::muted())
    } else if let Some(error) = status.last_error {
        (
            format!("SD error {error:?} · Retry pending"),
            palette::error(),
        )
    } else if let Some(error) = status.capture_error {
        (error.to_owned(), palette::warning())
    } else if status.recording && status.pending {
        ("Recording match · Save queued".to_owned(), palette::action())
    } else if status.waiting_for_idle {
        ("Waiting for idle to save".to_owned(), palette::warning())
    } else if status.pending {
        ("Saving recording".to_owned(), palette::action())
    } else if status.recording {
        ("Recording match".to_owned(), palette::success())
    } else if let Some(quality) = status.quality {
        match quality.end_reason {
            Some(EndReason::Ended) => ("Match ended".to_owned(), palette::success()),
            Some(EndReason::Truncated) => ("Buffer full".to_owned(), palette::warning()),
            Some(_) => ("Recording interrupted".to_owned(), palette::warning()),
            None => ("Recorder ready".to_owned(), palette::success()),
        }
    } else {
        ("Recorder ready".to_owned(), palette::success())
    };

    let mut metrics = Vec::with_capacity(6);
    let mut add = |label, value: String, flagged| {
        if let Ok(value) = CString::new(value) {
            metrics.push(LogMetric {
                label,
                value,
                tint: if flagged {
                    palette::warning()
                } else {
                    palette::text()
                },
            });
        }
    };
    let note = match section {
        _ if status.busy => c"",
        1 => {
            if let Some(q) = status.quality {
                let m = q.metrics;
                add(c"Capture gaps", m.gaps.to_string(), m.gaps > 0);
                add(
                    c"Longest interval",
                    format!("{:.1} ms", q.longest_interval_us as f64 / 1000.0),
                    false,
                );
                add(
                    c"Missing fighter samples",
                    m.missing_fighters.to_string(),
                    m.missing_fighters > 0,
                );
                add(
                    c"Incomplete fighter states",
                    q.incomplete_fighters.to_string(),
                    q.incomplete_fighters > 0,
                );
                add(
                    c"Unresolved roster entries",
                    q.unresolved_roster_entries.to_string(),
                    q.unresolved_roster_entries > 0,
                );
                add(
                    c"Missing stage samples",
                    q.missing_stage_observations.to_string(),
                    q.missing_stage_observations > 0,
                );
            }
            c""
        }
        2 => {
            if let Some(q) = status.quality {
                let m = q.metrics;
                add(
                    c"Omitted captures",
                    m.omitted_callbacks.to_string(),
                    m.omitted_callbacks > 0,
                );
                add(
                    c"Omitted controller packets",
                    m.omitted_controllers.to_string(),
                    m.omitted_controllers > 0,
                );
                add(
                    c"Omitted queries",
                    m.omitted_queries.to_string(),
                    m.omitted_queries > 0,
                );
                add(
                    c"Unavailable queries",
                    m.omitted_unavailable_queries.to_string(),
                    m.omitted_unavailable_queries > 0,
                );
                add(
                    c"Stale or out-of-order",
                    q.stale.saturating_add(q.out_of_order).to_string(),
                    q.stale > 0 || q.out_of_order > 0,
                );
                add(
                    c"Duplicate IDs / buffer drops",
                    format!("{} / {}", q.duplicate_updates, m.dropped_on_full),
                    q.duplicate_updates > 0 || m.dropped_on_full > 0,
                );
            }
            c"Counts may overlap"
        }
        3 => {
            if let Some(q) = status.quality {
                let seconds = q.duration.as_secs();
                add(c"Match", q.generation.to_string(), false);
                add(
                    c"Stage ID",
                    q.stage
                        .map_or_else(|| "Unknown".into(), |id| id.to_string()),
                    false,
                );
                add(
                    c"Captured time",
                    format!("{}m {:02}s", seconds / 60, seconds % 60),
                    false,
                );
                add(
                    c"RAM used",
                    format!("{:.2} MiB", q.used_bytes as f64 / 1_048_576.0),
                    false,
                );
                add(
                    c"RAM limit",
                    format!("{:.2} MiB", q.capacity as f64 / 1_048_576.0),
                    false,
                );
                let percent = q
                    .used_bytes
                    .saturating_mul(100)
                    .checked_div(q.capacity)
                    .unwrap_or(0);
                add(c"Buffer used", format!("{percent}%"), percent >= 90);
            }
            c""
        }
        _ => {
            let records = status.quality.map_or(status.records, |q| q.metrics.records);
            add(c"Saved matches", status.saved.to_string(), false);
            add(
                c"Failed saves",
                status.failed.to_string(),
                status.failed > 0,
            );
            add(c"Retained observations", records.to_string(), false);
            add(c"Samples observed", status.samples.to_string(), false);
            add(
                c"Skipped captures",
                status.skipped.to_string(),
                status.skipped > 0,
            );
            c"SD: /ultimate/kirby_assist/battle_logs/"
        }
    };
    LogReport {
        filename: (section == 0)
            .then(|| {
                status
                    .last_filename
                    .as_deref()
                    .and_then(|s| CString::new(s).ok())
            })
            .flatten(),
        headline: CString::new(headline).unwrap_or_else(|_| c"Recorder status".to_owned()),
        tint,
        note: if metrics.is_empty() && !status.busy {
            c"No match data"
        } else {
            note
        },
        metrics,
    }
}
