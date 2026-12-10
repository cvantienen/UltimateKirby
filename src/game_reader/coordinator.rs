//! Game-thread lifecycle for baseline observation, separate from assistance state.
use super::{
    baseline::NativeSource,
    sampling::{FighterSample, MatchSample, Sampler, Source, CAPACITY},
};
use crate::live::{controller, observations, CONFIG};
use std::{sync::{atomic::{AtomicU64, Ordering}, Mutex}, time::Instant};

static SAMPLER: Mutex<Sampler> = Mutex::new(Sampler::new());
static REVISION: AtomicU64 = AtomicU64::new(0);

pub unsafe fn sample_mapper(wrapper: *mut std::ffi::c_void, index: i32) -> Option<MatchSample> {
    let config = CONFIG.get()?;
    let Some(controller) = controller::selected_controller(wrapper, index, config.player_index)
    else {
        return None;
    };
    if controller::connected(controller) == 0 || observations::battle_menu_ready_go() != Some(true)
    {
        invalidate();
        return None;
    }
    let Some(ids) = observations::fighter_ids() else {
        invalidate();
        return None;
    };
    let local = ids
        .iter()
        .flatten()
        .copied()
        .find(|id| observations::valid_local_route(*id, index));
    let Some(local) = local else {
        invalidate();
        return None;
    };
    let revision = REVISION.load(Ordering::Acquire);
    let generation = SAMPLER.try_lock().ok()?.generation();
    let mut collected = [None; CAPACITY];
    let mut source = NativeSource;
    for (slot, id) in ids.into_iter().enumerate() {
        let Some(id) = id else { continue };
        if controller::connected(controller) == 0
            || observations::battle_menu_ready_go() != Some(true)
        {
            invalidate();
            return None;
        }
        if !ids[..slot].contains(&Some(id)) {
            collected[slot] = source.fighter(id).map(|mut fighter| {
                fighter.stocks = observations::fighter_stock_count(id);
                fighter
            });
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
    let stage_id = super::native::stage_id();
    let mut sampler = SAMPLER.try_lock().ok()?;
    if sampler.generation() != generation || REVISION.load(Ordering::Acquire) != revision {
        return None;
    }
    sampler.collect(local, ids, &mut CopiedSource(collected), Instant::now());
    if let Some(sample) = sampler.latest.as_mut() {
        sample.stage_id = (stage_id >= 0).then_some(stage_id);
    }
    let sample = sampler.latest;
    if REVISION.load(Ordering::Acquire) != revision {
        sampler.invalidate();
        return None;
    }
    drop(sampler);
    if controller::connected(controller) == 0
        || observations::battle_menu_ready_go() != Some(true)
        || !observations::valid_local_route(local, index)
    {
        invalidate();
        return None;
    }
    sample
}

pub fn invalidate() {
    REVISION.fetch_add(1, Ordering::AcqRel);
    if let Ok(mut sampler) = SAMPLER.try_lock() {
        sampler.invalidate();
    }
}

pub fn latest() -> Option<MatchSample> {
    let sample = SAMPLER.try_lock().ok()?.latest?;
    sample.fighter(sample.local, Instant::now())?;
    Some(sample)
}

pub fn metrics() -> super::sampling::Metrics {
    SAMPLER.try_lock().map(|s| s.metrics).unwrap_or_default()
}
