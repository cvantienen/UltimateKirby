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

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[cfg(not(test))]
pub(super) fn init_counter() {
    use skyline::hooks::{getRegionAddress, Region};
    let mut version = nnsdk::nn::oe::DisplayVersion { name: [0; 16] };
    unsafe { nnsdk::nn::oe::GetDisplayVersion(&mut version); }
    let Some(end) = version.name.iter().position(|&v| v == 0) else { return; };
    let text = unsafe { getRegionAddress(Region::Text) } as usize;
    let Some(addr) = recorder::frame_clock::address(&version.name[..end], text) else { return; };
    // Horizon QueryMemory (libnx svc.h MemoryInfo, svc.s svcQueryMemory).
    // Startup only. Require a readable, writable, non-executable data mapping.
    let mut info = [0u64; 5];
    let result: usize;
    unsafe {
        core::arch::asm!("svc 0x6", inlateout("x0") info.as_mut_ptr() => result,
            lateout("x1") _, in("x2") addr, options(nostack));
    }
    if result as u32 == 0 && info[3] as u32 == 3 && info[0] > text as u64
        && info[0] <= addr as u64
        && info[0].checked_add(info[1]).is_some_and(|end| end.saturating_sub(addr as u64) >= 4)
    {
        COUNTER.store(addr as u64, Ordering::Release);
    }
}

pub(super) fn counter() -> Option<u32> {
    let addr = COUNTER.load(Ordering::Acquire) as usize;
    // Main executable data stays mapped throughout the plugin lifetime.
    (addr != 0).then(|| unsafe { std::ptr::with_exposed_provenance::<u32>(addr).read_volatile() })
}

struct Capture {
    clock: recorder::frame_clock::Clock,
    generation: u64,
    update: u64,
    active: Option<bool>,
    suspended: bool,
    result: Option<Option<super::recording::MatchResult>>,
    last_attempt: Option<Instant>,
    last_mapper: Option<Instant>,
}

static CAPTURE: Mutex<Capture> = Mutex::new(Capture {
    clock: recorder::frame_clock::Clock::new(),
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
pub(crate) unsafe fn pulse(from_mapper: bool) -> Option<(MatchSample, u32)> {
    if !recorder::enabled() {
        return None;
    }
    let Ok(mut capture) = CAPTURE.try_lock() else {
        return None;
    };
    let now = Instant::now();
    if from_mapper { capture.last_mapper = Some(now); }
    let tick = if capture.active == Some(true) {
        capture.clock.poll(counter(), now)
    } else { None };
    if let Some(value) = tick {
        if capture.clock.duplicate(value) { return None; }
    } else if (!from_mapper && capture.last_mapper
        .is_some_and(|last| now - last < FIGHTER_CALLBACK_FALLBACK))
        || capture.last_attempt.is_some_and(|last| now - last < BATTLE_LOG_INTERVAL)
    {
        return None;
    }
    capture.last_attempt = Some(now);

    if observations::recording_result() == Some(true) {
        capture.clock = recorder::frame_clock::Clock::new();
        capture.active = Some(false);
        ACTIVE_GENERATION.store(0, Ordering::Release);
        if matches!(capture.result, Some(Some(_))) {
            return None;
        }
        let result = observations::recording_match_result();
        // Keep retrying an unresolved result. Once the winner mask is verified,
        // only a new battle can make a subsequent result eligible.
        if capture.result.is_none() || result.is_some() {
            capture.result = Some(result);
            recorder::ended(result);
        }
        return None;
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
            capture.clock = recorder::frame_clock::Clock::new();
            ACTIVE_GENERATION.store(0, Ordering::Release);
            if capture.active != Some(false) {
                capture.active = Some(false);
                recorder::phase(false);
            }
            return None;
        }
        None => {
            ACTIVE_GENERATION.store(0, Ordering::Release);
            if capture.active == Some(true) {
                capture.update = capture.update.saturating_add(1);
            }
            return None;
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
        recorder::observe(sample, &[], 0, from_mapper, tick);
        if let Some(value) = tick { capture.clock.commit(value); }
        return None;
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
            return None;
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
    // Recheck after both fighters and objects have been read. Keep the roster
    // slot so a changed fighter is counted as missing, never paired with stale data.
    for slot in &mut sample.fighters {
        if slot.as_ref().is_some_and(|fighter| !super::baseline::recording_timing_matches(fighter)) {
            *slot = None;
        }
    }
    if observations::recording_active() != Some(true)
        || stage_id.is_some_and(|id| super::native::stage_id() != id)
    {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return None;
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

    // Reject a crossed boundary. An uncommitted tick remains eligible for retry.
    if tick.is_some() && counter() != tick { return None; }
    match recorder::observe(sample, &objects[..count], unresolved_entries, from_mapper, tick) {
        recorder::CaptureAction::Suspended => {
            // The rejected tick has already been counted. Other fighter and
            // mapper callbacks on this tick must not inflate the drop count.
            if let Some(value) = tick { capture.clock.commit(value); }
            capture.suspended = true;
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return None;
        }
        recorder::CaptureAction::Retry => return None,
        recorder::CaptureAction::Enrich => if let Some(value) = tick { capture.clock.commit(value); }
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
    if super::recording::detail_due(sample.update) {
        super::queries::capture_recording_details(&sample);
    }
    if tick.is_some() && counter() != tick {
        // The base record was coherent. Never attach later-frame details to it.
        recorder::enrich(sample, &[], &[], super::recording::Coverage {
            unavailable_queries: 1, ..Default::default()
        }, &[], Default::default());
        return None;
    }
    super::queries::finish(sample);
    // Only this mapper call may borrow the completed observation. No cached
    // sample survives into a later poll, even if the global tick is unchanged.
    if from_mapper && unresolved_entries == 0 && super::cached::complete() {
        tick.map(|value| (sample, value))
    } else {
        None
    }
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
