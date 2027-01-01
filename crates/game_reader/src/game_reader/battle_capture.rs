//! Acquire and publish a coherent snapshot inside a synchronous game callback.
use super::{
    frame_clock::counter, reader::Reader, recorder, recording::FrameStamp,
    sampling::{MatchSample, ObjectSample}, transport,
};
use std::time::Instant;
use crate::live::observations::{self, BattlePhase};
use std::{cell::{Cell, RefCell}, sync::atomic::{AtomicU64, Ordering}};

#[derive(Default)]
struct Capture {
    session: u64,
    generation: u64,
    accepted: Option<u32>,
    scene: Option<super::sampling::BattleScene>,
    phase_missing: bool,
    ending: Option<Instant>,
    winners: Option<u8>,
    update: u64,
    objects: Vec<ObjectSample>,
    #[cfg(not(test))]
    items: Vec<u32>,
    #[cfg(not(test))]
    articles: Vec<super::articles::Article>,
}

thread_local! {
    static CAPTURE: RefCell<Capture> = RefCell::new(Capture::default());
    static FENCE: Cell<Option<(u64, u64)>> = const { Cell::new(None) };
}
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

pub(crate) fn packet_fence() -> Option<(u64, u64)> {
    FENCE.get().filter(|&(_, session)| session == transport::session())
}

impl Capture {
    fn finish(&mut self, force: bool) {
        if self.update != 0 && !recorder::ended(self.session, self.generation, self.winners) {
            if !force { return; }
            transport::dropped();
        }
        self.reset();
    }

    fn reset(&mut self) {
        FENCE.set(None);
        Reader::clear();
        super::objects::clear();
        recorder::clear_packets();
        self.generation = 0;
        self.accepted = None;
        self.scene = None;
        self.phase_missing = false;
        self.ending = None;
        self.winners = None;
        #[cfg(not(test))]
        super::metadata::reset();
        self.update = 0;
    }
}

pub(crate) unsafe fn pulse(from_mapper: bool, reader: &mut Reader) {
    let session = transport::session();
    if session == 0 { return; }
    CAPTURE.with(|state| {
        let Ok(mut capture) = state.try_borrow_mut() else { return };
        if session != capture.session {
            capture.reset();
            capture.session = session;
        }
        #[cfg(not(test))]
        let mode = super::scene::current();
        let phase = observations::battle_phase();
        if capture.accepted != reader.tick || !matches!(phase, Some(BattlePhase::Playing)) {
            recorder::flush(session);
        }
        #[cfg(not(test))]
        if from_mapper || reader.tick.is_some() && reader.tick != capture.accepted {
            let code = match &phase {
                None => 0,
                Some(BattlePhase::Idle) => 1,
                Some(BattlePhase::Playing) => 2,
                Some(BattlePhase::Results) => 3,
            };
            let training = super::native::is_training_mode();
            super::screens::observe(session, code, training, mode);
        }
        match phase {
            Some(BattlePhase::Playing) => {
                if capture.ending.is_some() {
                    capture.finish(true);
                }
                capture.phase_missing = false;
            }
            Some(phase) => {
                FENCE.set(None);
                if capture.update == 0 {
                    if capture.generation != 0 { capture.reset(); }
                    return;
                }
                // Ready-Go often falls before the ranking table becomes readable.
                // Keep only copied state; retry on callbacks, never sleep in a hook.
                if capture.winners.is_none() && matches!(phase, BattlePhase::Results) {
                    capture.winners = observations::recording_match_result().map(|r| r.winners);
                }
                let elapsed = capture.ending.get_or_insert_with(Instant::now).elapsed();
                if capture.winners.is_some() || elapsed >= std::time::Duration::from_secs(3) {
                    capture.finish(false);
                }
                return;
            }
            None => {
                FENCE.set(None);
                if let Some(start) = capture.ending {
                    if capture.winners.is_some() || start.elapsed() >= std::time::Duration::from_secs(3) {
                        capture.finish(false);
                    }
                    return;
                }
                if !capture.phase_missing {
                    capture.phase_missing = true;
                    Reader::clear();
                    super::objects::clear();
                    recorder::clear_packets();
                    if capture.update != 0 {
                        #[cfg(not(test))]
                        super::metadata::failure(0);
                        transport::read_failures(1);
                    }
                }
                return;
            }
        }
        // A raw counter during clock warm-up, pause or jitter is not a tick.
        let Some(tick) = reader.tick else {
            FENCE.set(None);
            return;
        };
        if capture.generation == 0 {
            capture.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        }
        // A pause or missing scene can close an accepted tick before the clock advances.
        if capture.accepted == Some(tick) { return; }
        FENCE.set(Some((capture.generation, session)));
        if !capture_pulse(&mut capture, from_mapper, reader, tick) {
            FENCE.set(None);
            Reader::clear();
            transport::read_failures(1);
        }
    });
}

/// Check the same scene, tick, session and age before each capture phase.
/// The final successful check also timestamps the frame for the worker.
unsafe fn validate_capture(capture: &Capture, sample: &MatchSample, tick: u32) -> Option<Instant> {
    if packet_fence() != Some((capture.generation, capture.session))
        || counter() != Some(tick)
        || !scene_matches(sample)
        || sample.stage_id.is_some_and(|id| super::native::stage_id() != id)
    {
        return None;
    }
    let now = Instant::now();
    sample.stamp().fresh_at(now).then_some(now)
}

unsafe fn capture_pulse(capture: &mut Capture, from_mapper: bool, reader: &mut Reader, tick: u32) -> bool {
    let Some(frame) = reader.read(None) else {
        #[cfg(not(test))]
        super::metadata::failure(1);
        return false;
    };
    if validate_capture(capture, &frame, tick).is_none() {
        #[cfg(not(test))]
        super::metadata::failure(2);
        return false;
    }
    // A loading screen can pass without a single mapper or command callback.
    // Never attach the previous battle's inputs or objects to a new stage.
    if let Some((scene, changed)) = frame.battle_scene(capture.scene) {
        if changed {
            capture.finish(true);
            capture.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            FENCE.set(Some((capture.generation, capture.session)));
        }
        capture.scene = Some(scene);
    }
    let mut sample = MatchSample { generation: capture.generation, update: capture.update + 1, ..frame };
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
    if validate_capture(capture, &sample, tick).is_none() {
        #[cfg(not(test))]
        super::metadata::failure(3);
        return false;
    }
    // The scalar cache uses a live fighter as an identity anchor. The anchor
    // exists only inside this isolated lease and does not identify a local player.
    let anchored =
        sample.fighters.iter().flatten().find(|fighter| fighter.has_recording_pose()).map(|fighter| {
            let mut anchored = sample;
            anchored.local = fighter.id;
            anchored
        });
    #[cfg(not(test))]
    super::metadata::begin();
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
    let Some(completed) = validate_capture(capture, &sample, tick) else {
        #[cfg(not(test))]
        super::metadata::failure(3);
        return false;
    };
    let stamp = FrameStamp { tick, from_mapper, completed };
    #[cfg(not(test))]
    super::controller_capture::accept(&sample, tick, capture.session);
    // A full queue consumes this tick too: repeated callbacks must not retry it.
    capture.accepted = Some(tick);
    capture.update = sample.update;
    super::queries::finish(|details| {
        recorder::stage(capture.session, &sample, stamp, &capture.objects, details);
    });
    true
}

#[cfg(test)]
#[path = "../../tests/support/battle_capture.rs"]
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
    super::scene::current() == sample.context.mode
}
