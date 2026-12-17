//! Recorder acquisition from synchronous game callbacks.
use super::{
    baseline::NativeSource,
    capture_profile::{
        BATTLE_LOG, BATTLE_LOG_INTERVAL, FIGHTER_CALLBACK_FALLBACK, OBJECT_CAPACITY,
    },
    recorder,
    sampling::{MatchSample, ObjectSample, Source, CAPACITY},
};
use crate::live::observations;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
    time::Instant,
};

struct Capture {
    generation: u64,
    update: u64,
    active: Option<bool>,
    suspended: bool,
    result: Option<Option<super::recording::MatchResult>>,
    last_attempt: Option<Instant>,
    last_mapper: Option<Instant>,
}

static CAPTURE: Mutex<Capture> = Mutex::new(Capture {
    generation: 0,
    update: 0,
    active: None,
    suspended: false,
    result: None,
    last_attempt: None,
    last_mapper: None,
});
// Zero is the inactive fence. Publish only after validating the battle phase.
static ACTIVE_GENERATION: AtomicU64 = AtomicU64::new(0);

pub(crate) fn packet_fence() -> Option<(u64, u64)> {
    let generation = ACTIVE_GENERATION.load(Ordering::Acquire);
    (generation != 0).then_some((generation, 0))
}

/// Synchronous mapper calls are preferred. Valid fighter callbacks fill in when
/// the mapper stops running. Neither callback is a simulation-frame signal.
pub(crate) unsafe fn pulse(from_mapper: bool) {
    if !recorder::enabled() {
        return;
    }
    let Ok(mut capture) = CAPTURE.try_lock() else {
        return;
    };
    let now = Instant::now();
    if from_mapper {
        capture.last_mapper = Some(now);
    } else if capture
        .last_mapper
        .is_some_and(|last| now - last < FIGHTER_CALLBACK_FALLBACK)
    {
        return;
    }
    if capture
        .last_attempt
        .is_some_and(|last| now - last < BATTLE_LOG_INTERVAL)
    {
        return;
    }
    capture.last_attempt = Some(now);

    if observations::recording_result() == Some(true) {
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
            ACTIVE_GENERATION.store(0, Ordering::Release);
            if capture.active != Some(false) {
                capture.active = Some(false);
                recorder::phase(false);
            }
            return;
        }
        None => {
            ACTIVE_GENERATION.store(0, Ordering::Release);
            if capture.active == Some(true) {
                capture.update = capture.update.saturating_add(1);
            }
            return;
        }
    }

    capture.update = capture.update.saturating_add(1);
    let mut sample = MatchSample {
        generation: capture.generation,
        update: capture.update,
        captured: now,
        local: super::recording::NO_LOCAL_FIGHTER,
        stage_id: None,
        roster_ids: [None; CAPACITY],
        fighters: [None; CAPACITY],
    };
    if capture.suspended {
        // Full and skipped sessions cannot resume within this generation.
        // Keep accounting for missed updates without acquiring native data.
        recorder::observe(sample, &[], 0, from_mapper);
        return;
    }
    ACTIVE_GENERATION.store(capture.generation, Ordering::Release);
    let stage_id = super::native::stage_id();
    let stage_id = (stage_id >= 0).then_some(stage_id);
    let (roster_ids, unresolved_entries) =
        observations::roster_with_missing_entries().unwrap_or(([None; CAPACITY], 0));
    let mut source = NativeSource::for_recording();
    for (slot, id) in roster_ids.iter().copied().enumerate() {
        let Some(id) = id else {
            continue;
        };
        if observations::recording_active() != Some(true) {
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return;
        }
        sample.fighters[slot] = source.fighter(id).map(|mut fighter| {
            if BATTLE_LOG.stocks && fighter.has_combat_state() {
                super::capture_profile::count_additional_read();
                fighter.stocks = observations::fighter_stock_count(id);
            }
            fighter
        });
    }

    let object_samples = super::objects::collect_if_requested(BATTLE_LOG.objects);
    if observations::recording_active() != Some(true)
        || stage_id.is_some_and(|id| super::native::stage_id() != id)
    {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return;
    }
    sample.stage_id = stage_id;
    sample.roster_ids = roster_ids;
    let mut objects = [ObjectSample::default(); OBJECT_CAPACITY];
    let mut count = 0;
    for object in object_samples.into_iter().flatten() {
        objects[count] = object;
        count += 1;
    }
    #[cfg(test)]
    super::objects::publish(&sample, object_samples);

    match recorder::observe(sample, &objects[..count], unresolved_entries, from_mapper) {
        recorder::CaptureAction::Suspended => {
            capture.suspended = true;
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return;
        }
        recorder::CaptureAction::Retry => return,
        recorder::CaptureAction::Enrich => {}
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
    let _sample = super::cached::SampleLease::install(anchored);
    let _budget = super::queries::CaptureLease::acquire();
    super::queries::capture_recording_details(&sample);
    super::queries::finish(sample);
}

pub(super) unsafe fn current(sample: &MatchSample) -> bool {
    packet_fence().is_some_and(|(generation, _)| generation == sample.generation)
        && observations::recording_active() == Some(true)
        && sample
            .stage_id
            .is_some_and(|id| super::native::stage_id() == id)
}
