//! Game-thread lifecycle for baseline observation, separate from assistance state.
use super::{
    baseline::NativeSource,
    sampling::{FighterSample, MatchSample, Sampler, Source, CAPACITY},
};
use crate::live::{controller, observations, CONFIG};
use std::{sync::{atomic::{AtomicU64, Ordering}, Mutex}, time::Instant};

static SAMPLER: Mutex<Sampler> = Mutex::new(Sampler::new());
static REVISION: AtomicU64 = AtomicU64::new(0);
// A revocation can race a sampler lock. Retain the revision of the actual capture.
static PUBLISHED_REVISION: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
pub unsafe fn sample_mapper(wrapper: *mut std::ffi::c_void, index: i32) -> Option<MatchSample> {
    sample_mapper_with_capture(wrapper, index, None)
}

// Reuse copied poses only. Session identity, local ownership and update IDs
// always belong to the independent mapper sampler.
unsafe fn reusable(
    sample: &MatchSample, tick: u32, ids: &[Option<u32>; CAPACITY], now: Instant,
) -> bool {
    sample.stage_id.is_some_and(|stage| stage == super::native::stage_id())
        && sample.roster(now).as_ref() == Some(ids)
        && ids.iter().zip(&sample.fighters).all(|(id, fighter)| match (id, fighter) {
            (None, None) => true,
            (Some(id), Some(f)) => f.id == *id && f.has_combat_state()
                && super::baseline::recording_timing_matches(f),
            _ => false,
        })
        && super::battle_capture::counter() == Some(tick)
}

pub unsafe fn sample_mapper_with_capture(
    wrapper: *mut std::ffi::c_void, index: i32, capture: Option<&(MatchSample, u32)>,
) -> Option<MatchSample> {
    let config = CONFIG.get()?;
    let Some(controller) = controller::selected_controller(wrapper, index, config.player_index)
    else {
        return None;
    };
    let ready_go = observations::battle_menu_ready_go();
    if controller::connected(controller) == 0 || ready_go != Some(true)
    {
        invalidate();
        return None;
    }
    // Only a complete manager roster can establish opponents or a duel clock.
    let Some((mut ids, missing)) = observations::roster_with_missing_entries() else {
        suspend();
        return None;
    };
    let mut candidates = ids.iter().flatten().copied()
        .filter(|id| observations::valid_local_route(*id, index));
    let (Some(local), None) = (candidates.next(), candidates.next()) else {
        suspend();
        return None;
    };
    if missing != 0 {
        // A missing opponent must never turn a multi-player match into a duel.
        // Keep only the independently verified controller owner's own state.
        ids.fill(None);
        ids[0] = Some(local);
    }
    let revision = REVISION.load(Ordering::Acquire);
    let generation = SAMPLER.try_lock().ok()?.generation();
    let now = Instant::now();
    let shared = capture.filter(|(sample, tick)| reusable(sample, *tick, &ids, now));
    let captured = shared.map_or(now, |(sample, _)| sample.captured);
    let mut collected = [None; CAPACITY];
    let profile = super::capture_profile::INDEPENDENT;
    let mut source = NativeSource::with_surfaces(profile.surfaces);
    // Read the selected fighter first so an invalid local route avoids an opponent scan.
    let slots = (0..CAPACITY).filter(|&slot| ids[slot] == Some(local))
        .chain((0..CAPACITY).filter(|&slot| ids[slot] != Some(local)));
    for slot in slots {
        let Some(id) = ids[slot] else { continue };
        if controller::connected(controller) == 0
            || observations::battle_menu_ready_go() != Some(true)
        {
            invalidate();
            return None;
        }
        if !ids[..slot].contains(&Some(id)) {
            collected[slot] = match shared {
                Some((sample, _)) => sample.fighters[slot],
                None => source.fighter(id),
            };
            if id == local && !collected[slot].is_some_and(in_play)
            {
                suspend();
                return None;
            }
        }
    }
    struct CopiedSource([Option<FighterSample>; CAPACITY]);
    impl Source for CopiedSource {
        fn fighter(&mut self, id: u32) -> Option<FighterSample> {
            self.0.iter().flatten().find(|f| f.id == id).copied()
        }
    }
    if controller::connected(controller) == 0
        || observations::battle_menu_ready_go() != Some(true)
    {
        invalidate();
        return None;
    }
    let connected = controller::connected(controller) != 0;
    let stage_id = super::native::stage_id();
    if shared.is_some_and(|(sample, tick)| sample.stage_id != Some(stage_id)
        || super::battle_capture::counter() != Some(*tick)) {
        return sample_mapper_with_capture(wrapper, index, None);
    }
    let mut sampler = SAMPLER.try_lock().ok()?;
    if sampler.generation() != generation || REVISION.load(Ordering::Acquire) != revision {
        return None;
    }
    sampler.collect(local, ids, &mut CopiedSource(collected), captured);
    if let Some(sample) = sampler.latest.as_mut() {
        sample.stage_id = (stage_id >= 0).then_some(stage_id);
        if missing != 0 { sample.roster_ids.fill(None); }
    }
    let sample = sampler.latest;
    if REVISION.load(Ordering::Acquire) != revision {
        sampler.invalidate();
        return None;
    }
    if connected && sample.is_some_and(|s| s.fighter(local, captured).is_some_and(in_play)) {
        PUBLISHED_REVISION.store(revision, Ordering::Release);
    } else {
        sampler.latest = None;
    }
    drop(sampler);
    if controller::connected(controller) == 0
        || observations::battle_menu_ready_go() != Some(true)
    {
        invalidate();
        return None;
    }
    if !observations::valid_local_route(local, index) {
        suspend();
        return None;
    }
    if REVISION.load(Ordering::Acquire) != revision { return None; }
    if !connected || controller::connected(controller) == 0 {
        suspend();
        return None;
    }
    let admitted = sample.filter(|sample| sample.fighter(local, Instant::now()).is_some_and(in_play));
    if admitted.is_none() { suspend(); }
    admitted
}

fn in_play(fighter: FighterSample) -> bool {
    fighter.has_combat_state()
}

/// Re-establishes capture admission after the native mapper has returned.
/// # Safety
/// Call only from the synchronous mapper hook; never from the save worker.
pub(crate) unsafe fn capture_current(sample: &MatchSample, index: i32) -> bool {
    let revision = REVISION.load(Ordering::Acquire);
    if sample.fighter(sample.local, Instant::now()).is_none()
        || packet_fence() != Some((sample.generation, revision, sample.captured))
        || observations::battle_menu_ready_go() != Some(true)
        || !observations::valid_local_route(sample.local, index)
    {
        return false;
    }
    sample.stage_id.is_some_and(|stage| super::native::stage_id() == stage)
        && observations::battle_menu_ready_go() == Some(true)
        && packet_fence() == Some((sample.generation, revision, sample.captured))
}

/// Copied lifecycle fence only: this never samples additional fighters.
pub(crate) fn packet_fence() -> Option<(u64, u64, Instant)> {
    let revision = REVISION.load(Ordering::Acquire);
    let sampler = SAMPLER.try_lock().ok()?;
    let latest = sampler.latest?;
    (PUBLISHED_REVISION.load(Ordering::Acquire) == revision
        && REVISION.load(Ordering::Acquire) == revision)
        .then_some((sampler.generation(), revision, latest.captured))
}

fn suspend() {
    REVISION.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut sampler) = SAMPLER.try_lock() {
        sampler.suspend();
    }
}

pub fn invalidate() {
    REVISION.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut sampler) = SAMPLER.try_lock() {
        sampler.invalidate();
    }
}

pub fn latest() -> Option<MatchSample> {
    let sampler = SAMPLER.try_lock().ok()?;
    let revision = PUBLISHED_REVISION.load(Ordering::Acquire);
    if REVISION.load(Ordering::Acquire) != revision { return None; }
    let sample = sampler.latest?;
    let fighter = sample.fighter(sample.local, Instant::now())?;
    if matches!(fighter.status, kirby_assist_core::fighters::native_states::status::DEAD
        | kirby_assist_core::fighters::native_states::status::REBIRTH) {
        return None;
    }
    (REVISION.load(Ordering::Acquire) == revision).then_some(sample)
}

pub fn metrics() -> super::sampling::Metrics {
    SAMPLER.try_lock().map(|s| s.metrics).unwrap_or_default()
}
