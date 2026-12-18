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

fn assist_name(owner: Option<kirby_assist_core::shared::controller::action_owner::Owner>) -> &'static str {
    use kirby_assist_core::shared::controller::action_owner::Owner::*;
    match owner {
        Some(Safety) => "Safety", Some(GrabDodge) => "Grab dodge", Some(OptionRead) => "Dodge follow-up",
        Some(Trip) => "Trip follow-up", Some(Fair) => "Fair follow-up", Some(Trump) => "Ledge trump",
        Some(Ledge) => "Sequence", Some(RollRead) => "Reaction", Some(Defense) => "Defense",
        Some(Turbo) => "Turbo", Some(Posture) => "Posture", Some(OutOfShield) => "Out of shield",
        Some(Reflect) => "Reflect", Some(Counter) => "Counter", Some(Spacing) => "Spacing", None => "None",
    }
}

fn build_report(section: usize) -> LogReport {
    use crate::game_reader::recording::EndReason;
    let assist = section == 4;
    let report = assist.then(crate::live::assist_report).flatten();
    let status = crate::game_reader::recording_status();
    let (headline, tint) = if assist {
        match report {
            None => ("Reading assist status".to_owned(), palette::muted()),
            Some(r) if !r.enabled && r.latency.samples == 0 => ("Decision tracing inactive".to_owned(), palette::muted()),
            Some(r) if r.latency.samples == 0 => ("No timed polls".to_owned(), palette::muted()),
            Some(_) => ("Assist decisions".to_owned(), palette::action()),
        }
    } else if let Some(error) = status.startup_error {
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
            Some(EndReason::Truncated) => ("Last match · Buffer full".to_owned(), palette::warning()),
            Some(_) => ("Recording interrupted".to_owned(), palette::warning()),
            None => ("Recorder ready".to_owned(), palette::success()),
        }
    } else {
        ("Recorder ready".to_owned(), palette::success())
    };

    let mut metrics = Vec::with_capacity(if assist { 10 } else { 6 });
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
        4 => {
            if let Some(r) = report {
                let time = r.latency;
                if let Some(status) = r.binding_status {
                    add(c"Custom buttons", status.into(), status.starts_with("Waiting") || status == "New presses blocked");
                }
                add(c"Committed owner", assist_name(r.active_owner).into(), false);
                if let Some(age) = r.sample_age_ms {
                    add(c"Request age", format!("{age} ms"), false);
                }
                if let Some(action) = r.pending_action {
                    add(c"Awaiting startup", format!("{action:?}"), false);
                }
                if let Some(last) = r.last {
                    let owner = assist_name(last.owner);
                    add(c"Last proposal", format!("{owner} / {:?}", last.phase), false);
                    add(c"Tick / target", format!("{} / {}", last.input_tick,
                        last.target.map_or_else(|| "-".into(), |id| id.to_string())), false);
                    add(c"Proposed / blocked", format!("{:04X} / {:04X}", last.proposed, last.blocked), false);
                    add(c"Requested", button_names(last.requested, false), false);
                    if matches!(last.phase, kirby_assist_core::shared::reliability::ActionPhase::Selected
                        | kirby_assist_core::shared::reliability::ActionPhase::Submitted) {
                        add(c"Mapped", "Awaiting feedback".into(), false);
                    } else {
                        add(c"Mapped", button_names(last.observed, true), false);
                    }
                    add(c"Input masks", format!("{:X} / {:X}", last.requested, last.observed), false);
                }
                if let Some(reason) = r.rejected {
                    add(c"Recent rejection", format!("{reason:?}"), true);
                }
                if let Some(reason) = r.last_skip {
                    add(c"Skipped / last reason", format!("{} / {reason:?}", r.skipped), true);
                }
                if let Some((reason, count)) = r.common_rejection {
                    add(c"Frequent rejection", format!("{reason:?} ({count})"), true);
                }
                if r.last_outcome.is_some() {
                    let [confirmed, rejected, cancelled] = r.outcomes;
                    add(c"Confirmed / rejected / cancelled", format!("{confirmed} / {rejected} / {cancelled}"), false);
                    for event in r.recent.iter().flatten() {
                        add(c"Recent outcome", format!("{} · {} · {:?}", event.input_tick,
                            assist_name(event.owner), event.phase), false);
                    }
                }
                add(c"Polls / overwrites", format!("{} / {}", time.samples, r.overwritten), false);
                if time.samples > 0 {
                    add(c"Mean / max (us)", format!("{} / {}", time.total_us / time.samples, time.maximum_us), false);
                    add(c"Over 250 / 750 us", format!("{} / {}", time.over_250_us, time.over_750_us),
                        time.over_750_us.saturating_mul(100) > time.samples);
                }
            }
            c"Recent trace · Timing excludes native mapping"
        }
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
        note: if !assist && metrics.is_empty() && !status.busy {
            c"No match data"
        } else {
            note
        },
        metrics,
    }
}
