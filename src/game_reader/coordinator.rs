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
    let recording_enabled = super::recorder::enabled();
    if recording_enabled {
        if observations::recording_result() == Some(true) {
            if let Some(result) = observations::recording_match_result() {
                super::recorder::result(result);
            }
            super::recorder::ended();
        }
        super::recorder::phase(observations::recording_active() == Some(true));
    }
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
    let recent = SAMPLER.try_lock().ok()?.recent(Instant::now());
    if let Some(sample) = recent {
        if observations::valid_local_route(sample.local, index)
            && local_in_play(sample.local)
            && sample.fighter(sample.local, Instant::now()).is_some_and(|fighter| {
                !matches!(fighter.status,
                    kirby_assist_core::fighters::native_states::status::DEAD
                        | kirby_assist_core::fighters::native_states::status::REBIRTH)
            })
        {
            return Some(sample);
        }
        suspend();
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
    let profile = super::capture_profile::INDEPENDENT;
    let mut source = NativeSource::with_surfaces(profile.surfaces || recording_enabled);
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
                if profile.stocks || config.battle_log_enabled {
                    record_stocks(&mut fighter, || observations::fighter_stock_count(id));
                }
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
    sampler.collect(local, ids, &mut CopiedSource(collected), captured);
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
        let object_samples = super::objects::collect_if_requested(profile.objects || config.battle_log_enabled);
        for object in object_samples.into_iter().flatten() {
            objects[count] = object;
            count += 1;
        }
        if controller::connected(controller) == 0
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
    let admitted = sample.filter(|sample| sample.fighter(local, Instant::now()).is_some_and(|fighter| {
        !matches!(fighter.status, kirby_assist_core::fighters::native_states::status::DEAD
            | kirby_assist_core::fighters::native_states::status::REBIRTH)
    }));
    if admitted.is_none() { suspend(); }
    admitted
}

unsafe fn local_in_play(id: u32) -> bool {
    use kirby_assist_core::fighters::native_states::status;
    let game = super::native::module_accessor(id);
    if !super::native::is_active(id) || !super::native::object_pointer_aligned(game)
        || super::native::battle_object_id(game) != id {
        return false;
    }
    let current = super::native::status_kind(game);
    !matches!(current, status::DEAD | status::REBIRTH | status::STANDBY)
        && !(status::ENTRY..=status::LOSE).contains(&current)
        && super::native::is_active(id)
        && super::native::module_accessor(id) == game
        && super::native::battle_object_id(game) == id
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
    (REVISION.load(Ordering::Acquire) == revision)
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
    let sample = SAMPLER.try_lock().ok()?.latest?;
    let fighter = sample.fighter(sample.local, Instant::now())?;
    if matches!(fighter.status, kirby_assist_core::fighters::native_states::status::DEAD
        | kirby_assist_core::fighters::native_states::status::REBIRTH) {
        return None;
    }
    Some(sample)
}

pub fn metrics() -> super::sampling::Metrics {
    SAMPLER.try_lock().map(|s| s.metrics).unwrap_or_default()
}
