//! Recorder acquisition from synchronous game callbacks.
use super::{
    reader::Reader,
    frame_clock::counter,
    recorder,
    sampling::{MatchSample, ObjectSample},
};
use crate::live::observations;
use std::{
    cell::RefCell,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

struct Capture {
    objects: Vec<ObjectSample>,
    #[cfg(not(test))]
    items: Vec<u32>,
    #[cfg(not(test))]
    articles: Vec<super::articles::Article>,
    accepted: Option<u32>,
    generation: u64,
    update: u64,
    submitted: u64,
    active: Option<bool>,
    suspended: bool,
    result: Option<Option<super::recording::MatchResult>>,
}

thread_local! {
    static CAPTURE: RefCell<Capture> = const { RefCell::new(Capture {
        objects: Vec::new(),
        #[cfg(not(test))]
        items: Vec::new(),
        #[cfg(not(test))]
        articles: Vec::new(),
        accepted: None,
        generation: 0,
        update: 0,
        submitted: 0,
        active: None,
        suspended: false,
        result: None,
    }) };
}
// Zero is the inactive fence. Publish only after validating the battle phase.
static ACTIVE_GENERATION: AtomicU64 = AtomicU64::new(0);

impl Capture {
    fn finish_reads(&mut self) {
        // A later accepted update would normally expose a failed read as a
        // discontinuity. At idle/result there may never be a later update.
        if self.active == Some(true) && self.submitted < self.update {
            recorder::unread_tail(self.generation, self.submitted + 1, self.update);
            self.submitted = self.update;
        }
    }
}

pub(crate) fn packet_fence() -> Option<(u64, u64)> {
    let generation = ACTIVE_GENERATION.load(Ordering::Acquire);
    (generation != 0).then_some((generation, 0))
}

/// Deduplicate settled ticks only. Without a verified tick, keep each valid callback.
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
    let tick = reader.tick;
    use observations::BattlePhase;
    match observations::battle_phase() {
        Some(BattlePhase::Results) => {
            capture.finish_reads();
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
        Some(BattlePhase::Playing) => {
            if tick.is_some() && capture.accepted == tick && capture.active == Some(true) {
                return;
            }
            capture.accepted = None;
            if capture.active != Some(true) {
                capture.generation = capture.generation.wrapping_add(1).max(1);
                capture.update = 0;
                capture.submitted = 0;
                capture.active = Some(true);
                capture.suspended = false;
                capture.result = None;
                recorder::phase(true);
            }
        }
        Some(BattlePhase::Idle) => {
            capture.finish_reads();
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
            capture.accepted = None;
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
        capture.submitted = capture.update;
        recorder::observe(empty, &[], from_mapper, tick, None);
        capture.accepted = tick;
        return;
    }
    ACTIVE_GENERATION.store(capture.generation, Ordering::Release);
    // Clock warm-up and timing jitter disable reuse, but the mapped native
    // word is still observable. Never use the raw value to skip a callback.
    let observed = tick.or_else(counter);
    let Some(frame) = reader.read(None) else {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return;
    };
    let mut sample = MatchSample { generation: capture.generation, update: capture.update, ..frame };
    // Index items before sampling their properties so short-lived items appear
    // in the very observation that discovered them.
    #[cfg(not(test))]
    let item_ids = super::items::collect(&mut capture.items).map(|()| capture.items.as_slice());
    #[cfg(not(test))]
    if let Ok(ids) = item_ids {
        for &id in ids {
            super::objects::remember_id(id);
        }
    }
    #[cfg(not(test))]
    {
        capture.articles.clear();
        super::articles::scan(&sample, |article| {
            if let Some(id) = article.weapon {
                super::objects::remember_id(id);
            }
            capture.articles.push(article);
        });
    }
    super::objects::collect(&mut capture.objects);
    // Recheck after both fighters and objects have been read. Keep the roster
    // slot so a changed fighter is counted as missing, never paired with stale data.
    for slot in &mut sample.fighters {
        if slot.as_ref().is_some_and(|fighter| !super::reader::timing_matches(fighter)) {
            *slot = None;
        }
    }
    if !scene_matches(&sample)
        || sample.stage_id.is_some_and(|id| super::native::stage_id() != id)
    {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return;
    }
    // Reject a crossed boundary. An uncommitted tick remains eligible for retry.
    if observed.is_some() && counter() != observed {
        ACTIVE_GENERATION.store(0, Ordering::Release);
        return;
    }
    capture.submitted = capture.update;
    match recorder::observe(sample, &capture.objects, from_mapper, tick, observed) {
        action @ (recorder::CaptureAction::Suspended | recorder::CaptureAction::Backpressure) => {
            // Do not count a dropped tick twice. Streaming can resume on the next tick.
            capture.accepted = tick;
            capture.suspended = matches!(action, recorder::CaptureAction::Suspended);
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return;
        }
        recorder::CaptureAction::RetryOpening => {
            // The recorder did not acquire state. Opening packets require update one.
            capture.update = 0;
            capture.submitted = 0;
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return;
        }
        recorder::CaptureAction::Retry => {
            ACTIVE_GENERATION.store(0, Ordering::Release);
            return;
        }
        recorder::CaptureAction::Enrich => {
            // The status bank can settle before the counter advances. Preserve
            // the transition and take a separate, timestamped sample on retry.
            capture.accepted = tick.filter(|_| !sample.fighters.iter().flatten().any(|fighter| {
                fighter.additional.readiness.status_changing == Some(true)
            }));
        }
    }

    // The scalar cache uses a live fighter as an identity anchor. The anchor
    // exists only inside this isolated lease and does not identify a local player.
    let anchored =
        sample.fighters.iter().flatten().find(|fighter| fighter.has_recording_pose()).map(|fighter| {
            let mut anchored = sample;
            anchored.local = fighter.id;
            anchored
        });
    let _recording = super::queries::RecordingCapture::enter();
    let _sample = super::reader::SampleLease::install(anchored);
    super::queries::capture_recording_details(&sample, #[cfg(not(test))] item_ids);
    #[cfg(not(test))]
    {
        super::queries::capture_commands(&sample);
        super::queries::capture_articles(&sample, &capture.articles);
        super::queries::capture_collision_details(&sample);
        super::queries::capture_object_attacks(&sample, &capture.objects);
    }
    if !current(&sample) || (observed.is_some() && counter() != observed) {
        // Preserve the accepted base but never attach another scene's details.
        ACTIVE_GENERATION.store(0, Ordering::Release);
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
        && scene_matches(sample)
        && sample.stage_id.is_some_and(|id| super::native::stage_id() == id)
}

unsafe fn scene_matches(sample: &MatchSample) -> bool {
    if observations::recording_active() != Some(true)
        || super::native::is_training_mode() != sample.context.training
    {
        return false;
    }
    #[cfg(not(test))]
    if super::scene::current() != sample.context.mode { return false; }
    true
}
