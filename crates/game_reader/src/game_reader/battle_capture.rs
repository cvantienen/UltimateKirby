//! Acquire and publish a coherent snapshot inside a synchronous game callback.
use super::{frame_clock::counter, reader::Reader, recorder, sampling::{MatchSample, ObjectSample}, transport};
use crate::live::observations::{self, BattlePhase};
use std::{cell::{Cell, RefCell}, sync::atomic::{AtomicU64, Ordering}};

#[derive(Default)]
struct Capture {
    session: u64,
    generation: u64,
    accepted: Option<u32>,
    scene: Option<(i32, bool)>,
    phase_missing: bool,
    update: u64,
    objects: Vec<ObjectSample>,
    #[cfg(not(test))]
    items: Vec<u32>,
    #[cfg(not(test))]
    articles: Vec<super::articles::Article>,
    bytes: Vec<u8>,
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
    fn reset(&mut self) {
        FENCE.set(None);
        Reader::clear();
        super::objects::clear();
        recorder::clear_packets();
        self.generation = 0;
        self.accepted = None;
        self.scene = None;
        self.phase_missing = false;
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
            Some(BattlePhase::Playing) => capture.phase_missing = false,
            Some(phase) => {
                if capture.generation != 0 {
                    if capture.update != 0 {
                        let winners = match phase {
                            BattlePhase::Results => observations::recording_match_result().map(|r| r.winners),
                            _ => None,
                        };
                        recorder::ended(session, capture.generation, winners);
                    }
                    capture.reset();
                }
                return;
            }
            None => {
                FENCE.set(None);
                if !capture.phase_missing {
                    capture.phase_missing = true;
                    Reader::clear();
                    super::objects::clear();
                    recorder::clear_packets();
                    if capture.update != 0 { transport::read_failures(1); }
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
        FENCE.set(Some((capture.generation, session)));
        if capture.accepted == Some(tick) { return; }
        if !capture_pulse(&mut capture, from_mapper, reader, tick) {
            FENCE.set(None);
            Reader::clear();
            transport::read_failures(1);
        }
    });
}

unsafe fn capture_pulse(capture: &mut Capture, from_mapper: bool, reader: &mut Reader, tick: u32) -> bool {
    let Some(frame) = reader.read(None) else { return false };
    if packet_fence() != Some((capture.generation, capture.session))
        || counter() != Some(tick) || !scene_matches(&frame)
        || frame.stage_id.is_some_and(|id| super::native::stage_id() != id)
    {
        return false;
    }
    // A loading screen can pass without a single mapper or command callback.
    // Never attach the previous battle's inputs or objects to a new stage.
    if let Some(stage) = frame.stage_id {
        let scene = (stage, frame.context.training);
        if capture.scene.is_some_and(|previous| previous != scene) {
            if capture.update != 0 { recorder::ended(capture.session, capture.generation, None); }
            capture.reset();
            capture.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
            FENCE.set(Some((capture.generation, capture.session)));
        }
        capture.scene = Some(scene);
    }
    let mut sample = MatchSample { generation: capture.generation, update: capture.update + 1, ..frame };
    // Index items before sampling their properties so short-lived items appear
    // in the very observation that discovered them.
    #[cfg(not(test))]
    let item_ids = super::items::collect_bounded(&mut capture.items, super::objects::SOURCE_LIMIT).map(|()| capture.items.as_slice());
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
    if !scene_matches(&sample) || counter() != Some(tick)
        || sample.stage_id.is_some_and(|id| super::native::stage_id() != id) {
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
    if packet_fence() != Some((capture.generation, capture.session))
        || !scene_matches(&sample) || counter() != Some(tick)
        || sample.stage_id.is_some_and(|id| super::native::stage_id() != id) {
        return false;
    }
    // A full queue consumes this tick too: repeated callbacks must not retry it.
    capture.accepted = Some(tick);
    capture.update = sample.update;
    super::queries::finish(|details| {
        recorder::publish(capture.session, &sample, tick, from_mapper, &capture.objects, details, &mut capture.bytes);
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
    #[cfg(not(test))]
    if super::scene::current() != sample.context.mode { return false; }
    true
}
