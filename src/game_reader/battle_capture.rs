//! Recorder acquisition from synchronous game callbacks.
use super::{
    reader::Reader,
    frame_clock::counter,
    recorder,
    sampling::{MatchSample, ObjectSample, OBJECT_CAPACITY},
};
use crate::live::observations;
use std::{
    cell::RefCell,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

// Pace native reads by elapsed time, independently of controller poll frequency.
const BATTLE_LOG_INTERVAL: std::time::Duration = std::time::Duration::from_millis(12);
const FIGHTER_CALLBACK_FALLBACK: std::time::Duration = std::time::Duration::from_millis(32);

struct Capture {
    accepted: Option<u32>,
    generation: u64,
    update: u64,
    active: Option<bool>,
    suspended: bool,
    result: Option<Option<super::recording::MatchResult>>,
    last_attempt: Option<Instant>,
    last_mapper: Option<Instant>,
}

thread_local! {
    static CAPTURE: RefCell<Capture> = const { RefCell::new(Capture {
        accepted: None,
        generation: 0,
        update: 0,
        active: None,
        suspended: false,
        result: None,
        last_attempt: None,
        last_mapper: None,
    }) };
}
// Zero is the inactive fence. Publish only after validating the battle phase.
static ACTIVE_GENERATION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn packet_fence() -> Option<(u64, u64)> {
    let generation = ACTIVE_GENERATION.load(Ordering::Acquire);
    (generation != 0).then_some((generation, 0))
}

/// Synchronous mapper calls are preferred. Valid fighter callbacks fill in when
/// the mapper stops running. Neither callback is a simulation-frame signal.
pub(crate) unsafe fn pulse(from_mapper: bool, reader: &mut Reader) {
    if !recorder::enabled() {
        return;
    }
    CAPTURE.with(|state| {
        if let Ok(mut capture) = state.try_borrow_mut() {
            capture_pulse(&mut capture, from_mapper, reader);
        }
    });
}

unsafe fn capture_pulse(capture: &mut Capture, from_mapper: bool, reader: &mut Reader) {
    let now = Instant::now();
    if from_mapper { capture.last_mapper = Some(now); }
    let tick = reader.tick;
    if tick.is_none() { capture.accepted = None; }
    if let Some(value) = tick {
        if capture.accepted == Some(value) && capture.active == Some(true)
            && observations::recording_active() == Some(true) { return; }
    } else if (!from_mapper && capture.last_mapper
        .is_some_and(|last| now - last < FIGHTER_CALLBACK_FALLBACK))
        || capture.last_attempt.is_some_and(|last| now - last < BATTLE_LOG_INTERVAL)
    {
        return;
    }
    capture.last_attempt = Some(now);

    if observations::recording_result() == Some(true) {
        Reader::clear();
        capture.accepted = None;
        capture.active = Some(false);
        ACTIVE_GENERATION.store(0, Ordering::Release);
        if matches!(capture.result, Some(Some(_))) {
            return;
        }
        let result = observations::recording_match_result();
        // Keep retrying an unresolved result. Once the winner mask is verified,
        // only a new battle can make a subsequent result eligible.
        if capture.result.is_none() || result.is_some() {
            capture.result = Some(result);
            recorder::ended(result);
        }
        return;
    }
    match observations::recording_active() {
        Some(true) => {
            if capture.active != Some(true) {
                capture.generation = capture.generation.wrapping_add(1).max(1);
                capture.update = 0;
                capture.active = Some(true);
                capture.suspended = false;
                capture.result = None;
                recorder::phase(true);
            }
        }
        Some(false) => {
            Reader::clear();
            capture.accepted = None;
            ACTIVE_GENERATION.store(0, Ordering::Release);
            if capture.active != Some(false) {
                capture.active = Some(false);
                recorder::phase(false);
            }
            return;
        }
        None => {
            Reader::clear();
            ACTIVE_GENERATION.store(0, Ordering::Release);
            if capture.active == Some(true) {
                capture.update = capture.update.saturating_add(1);
            }
            return;
        }
    }

    capture.update = capture.update.saturating_add(1);
    if capture.suspended {
        // Full and skipped sessions cannot resume within this generation.
        // Keep accounting for missed updates without acquiring native data.
        let empty = MatchSample { generation: capture.generation, update: capture.update, ..MatchSample::empty(now) };
        recorder::observe(empty, &[], 0, from_mapper, tick);
        capture.accepted = tick;
        return;
    }
    ACTIVE_GENERATION.store(capture.generation, Ordering::Release);
    let Some((frame, unresolved_entries)) = reader.read(None) else {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return;
    };
    let mut sample = MatchSample { generation: capture.generation, update: capture.update, ..frame };
    for fighter in sample.fighters.iter_mut().flatten() {
        super::reader::recording_fields(fighter);
    }
    let object_samples = super::objects::collect();
    // Recheck after both fighters and objects have been read. Keep the roster
    // slot so a changed fighter is counted as missing, never paired with stale data.
    for slot in &mut sample.fighters {
        if slot.as_ref().is_some_and(|fighter| !super::reader::timing_matches(fighter)) {
            *slot = None;
        }
    }
    if observations::recording_active() != Some(true)
        || sample.stage_id.is_some_and(|id| super::native::stage_id() != id)
    {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return;
    }
    let mut objects = [ObjectSample::default(); OBJECT_CAPACITY];
    let mut count = 0;
    for object in object_samples.into_iter().flatten() {
        objects[count] = object;
        count += 1;
    }

    // Reject a crossed boundary. An uncommitted tick remains eligible for retry.
    if tick.is_some() && counter() != tick { return; }
    match recorder::observe(sample, &objects[..count], unresolved_entries, from_mapper, tick) {
        recorder::CaptureAction::Suspended => {
            // The rejected tick has already been counted. Other fighter and
            // mapper callbacks on this tick must not inflate the drop count.
            capture.accepted = tick;
            capture.suspended = true;
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return;
        }
        recorder::CaptureAction::Retry => return,
        recorder::CaptureAction::Enrich => capture.accepted = tick,
    }

    // The scalar cache uses a live fighter as an identity anchor. The anchor
    // exists only inside this isolated lease and does not identify a local player.
    let anchored = sample.fighters
        .iter()
        .flatten()
        .find(|fighter| fighter.has_combat_state())
        .map(|fighter| {
            let mut anchored = sample;
            anchored.local = fighter.id;
            anchored
        });
    let _recording = super::queries::RecordingCapture::enter();
    let _sample = super::reader::SampleLease::install(anchored);
    let _budget = super::queries::CaptureLease::acquire();
    if super::recording::detail_due(sample.update, super::detail_stride()) {
        super::queries::capture_recording_details(&sample);
    }
    #[cfg(all(not(test), feature = "diagnostic"))]
    if super::recording::detail_due(sample.update, super::collision_stride()) {
        super::queries::capture_collision_details(&sample);
    }
    if tick.is_some() && counter() != tick {
        // The base record was coherent. Never attach later-frame details to it.
        recorder::enrich(sample, &[], &[], super::recording::Coverage {
            unavailable_queries: 1, ..Default::default()
        }, &[], Default::default());
        return;
    }
    super::queries::finish(sample);

}

#[cfg(test)]
#[path = "../../tests/unit/game_reader/battle_capture.rs"]
mod tests;

pub(super) unsafe fn current(sample: &MatchSample) -> bool {
    packet_fence().is_some_and(|(generation, _)| generation == sample.generation)
        && observations::recording_active() == Some(true)
        && sample
            .stage_id
            .is_some_and(|id| super::native::stage_id() == id)
}
