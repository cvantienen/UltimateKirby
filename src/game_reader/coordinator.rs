//! Game-thread lifecycle for baseline observation, separate from assistance state.
use super::{
    baseline::NativeSource,
    sampling::{MatchSample, Sampler},
};
use crate::live::{controller, observations, CONFIG};
use std::{sync::Mutex, time::Instant};

static SAMPLER: Mutex<Sampler> = Mutex::new(Sampler::new());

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
    let mut sampler = SAMPLER.try_lock().ok()?;
    sampler.collect(local, ids, &mut NativeSource, Instant::now());
    let sample = sampler.latest;
    drop(sampler);
    if observations::battle_menu_ready_go() != Some(true)
        || !observations::valid_local_route(local, index)
    {
        invalidate();
        return None;
    }
    sample
}

pub fn invalidate() {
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
