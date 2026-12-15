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

pub unsafe fn sample_mapper(wrapper: *mut std::ffi::c_void, index: i32) -> Option<MatchSample> {
    let config = CONFIG.get()?;
    let recording_enabled = super::recorder::enabled();
    if recording_enabled {
        if observations::recording_result() == Some(true) {
            if let Some(result) = observations::recording_match_result() {
                super::recorder::result(result);
            }
            super::recorder::ended();
        }
        if let Some(active) = observations::recording_active() {
            super::recorder::phase(active);
        }
    }
    let Some(controller) = controller::selected_controller(wrapper, index, config.player_index)
    else {
        return None;
    };
    let ready_go = observations::battle_menu_ready_go();
    if (!recording_enabled && controller::connected(controller) == 0) || ready_go != Some(true)
    {
        invalidate();
        return None;
    }
    let Some(ids) = observations::fighter_ids() else {
        suspend();
        return None;
    };
    let local = ids
        .iter()
        .flatten()
        .copied()
        .find(|id| observations::valid_local_route(*id, index));
    let Some(local) = local else {
        suspend();
        return None;
    };
    let captured = Instant::now();
    let revision = REVISION.load(Ordering::Acquire);
    let generation = SAMPLER.try_lock().ok()?.generation();
    let mut collected = [None; CAPACITY];
    let profile = if recording_enabled {
        super::capture_profile::BATTLE_LOG
    } else {
        super::capture_profile::INDEPENDENT
    };
    let mut source = NativeSource::with_surfaces(profile.surfaces);
    // Read the selected fighter first so an invalid local route avoids an opponent scan.
    let slots = (0..CAPACITY).filter(|&slot| ids[slot] == Some(local))
        .chain((0..CAPACITY).filter(|&slot| ids[slot] != Some(local)));
    for slot in slots {
        let Some(id) = ids[slot] else { continue };
        if (!recording_enabled && controller::connected(controller) == 0)
            || observations::battle_menu_ready_go() != Some(true)
        {
            invalidate();
            return None;
        }
        if !ids[..slot].contains(&Some(id)) {
            collected[slot] = source.fighter(id).map(|mut fighter| {
                if profile.stocks {
                    record_stocks(&mut fighter, || observations::fighter_stock_count(id));
                }
                fighter
            });
            if id == local && !recording_enabled
                && !collected[slot].is_some_and(in_play)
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
    if (!recording_enabled && controller::connected(controller) == 0)
        || observations::battle_menu_ready_go() != Some(true)
    {
        invalidate();
        return None;
    }
    let connected = controller::connected(controller) != 0;
    let stage_id = super::native::stage_id();
    let mut sampler = SAMPLER.try_lock().ok()?;
    if sampler.generation() != generation || REVISION.load(Ordering::Acquire) != revision {
        return None;
    }
    sampler.collect(local, ids, &mut CopiedSource(collected), captured);
    if let Some(sample) = sampler.latest.as_mut() {
        sample.stage_id = (stage_id >= 0).then_some(stage_id);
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
    if (!recording_enabled && controller::connected(controller) == 0)
        || observations::battle_menu_ready_go() != Some(true)
    {
        invalidate();
        return None;
    }
    if !observations::valid_local_route(local, index) {
        suspend();
        return None;
    }
    if let Some(sample) = sample {
        let mut objects = [super::sampling::ObjectSample::default(); super::capture_profile::OBJECT_CAPACITY];
        let mut count = 0;
        let object_samples = super::objects::collect_if_requested(profile.objects);
        for object in object_samples.into_iter().flatten() {
            objects[count] = object;
            count += 1;
        }
        if (!recording_enabled && controller::connected(controller) == 0)
            || observations::battle_menu_ready_go() != Some(true) {
            invalidate();
            return None;
        }
        #[cfg(test)]
        super::objects::publish(&sample, object_samples);
        if recording_enabled {
            super::recorder::observe(sample, &objects[..count]);
        }
    }
    if REVISION.load(Ordering::Acquire) != revision { return None; }
    // Disconnected controllers may retain a verified fighter route. Their
    // samples belong only to the recorder, never to assistance or input leases.
    if !connected || controller::connected(controller) == 0 {
        suspend();
        return None;
    }
    let admitted = sample.filter(|sample| sample.fighter(local, Instant::now()).is_some_and(in_play));
    if admitted.is_none() { suspend(); }
    admitted
}

fn in_play(fighter: FighterSample) -> bool {
    use kirby_assist_core::fighters::native_states::status;
    !matches!(fighter.status, status::DEAD | status::REBIRTH | status::STANDBY)
        && !(status::ENTRY..=status::LOSE).contains(&fighter.status)
}

fn record_stocks(fighter: &mut FighterSample, read: impl FnOnce() -> Option<u64>) {
    if matches!(fighter.status, kirby_assist_core::fighters::native_states::status::DEAD
        | kirby_assist_core::fighters::native_states::status::REBIRTH) {
        return;
    }
    super::capture_profile::count_additional_read();
    fighter.stocks = read();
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
    super::objects::clear();
    REVISION.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut sampler) = SAMPLER.try_lock() {
        sampler.suspend();
    }
}

pub fn invalidate() {
    super::objects::clear();
    super::recorder::end();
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
