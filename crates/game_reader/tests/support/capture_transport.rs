//! Deterministic transport boundary for game-thread capture transactions.
use std::cell::{Cell, RefCell};

thread_local! {
    pub static SESSION: Cell<u64> = const { Cell::new(1) };
    pub static FAILURES: Cell<u64> = const { Cell::new(0) };
    pub static DROPS: Cell<u64> = const { Cell::new(0) };
    pub static FULL: Cell<bool> = const { Cell::new(false) };
    pub static FRAMES: RefCell<Vec<(u64, u64, u64, u32)>> = const { RefCell::new(Vec::new()) };
    pub static ENDS: RefCell<Vec<(u64, u64, Option<u8>)>> = const { RefCell::new(Vec::new()) };
}

fn mapper_stamp(tick: u32) -> crate::recording::FrameStamp {
    crate::recording::FrameStamp { tick, from_mapper: true, completed: std::time::Instant::now() }
}

#[test]
fn worker_only_collapses_bit_identical_geometry_at_the_same_time() {
    use crate::{
        recorder,
        recording::{Details, GeometryObservation},
        sampling::MatchSample,
    };
    let now = std::time::Instant::now();
    let mut sample = MatchSample::empty(now - std::time::Duration::from_millis(1));
    sample.generation = 1;
    sample.update = 1;
    let row = GeometryObservation {
        object: 1,
        update: 1,
        captured: sample.captured,
        kind: 3,
        availability: 1,
        args: [0; 2],
        node: 0,
        floats: [0.; 11],
        ints: [0; 4],
    };
    let changed = GeometryObservation {
        floats: [-0.; 11],
        ..row
    };
    let later = GeometryObservation {
        captured: now,
        ..row
    };
    let geometry = [row, row, changed, row, later];
    let details = Details {
        geometry: &geometry,
        ..Default::default()
    };
    recorder::stage(1, &sample, mapper_stamp(3), &[], details);
    recorder::flush(1);
    let bytes = LAST_FRAME.take();
    let n = bytes.len();
    assert_eq!(
        u32::from_le_bytes(bytes[n - 8..n - 4].try_into().unwrap()),
        1
    );
    let mut expected = Vec::new();
    let mut distinct = Details {
        geometry: &[row, changed, row, later],
        ..details
    };
    distinct.geometry_coverage.deduplicated = 1;
    crate::recording::encode(&mut expected, &sample, 3, true, &[], distinct).unwrap();
    assert_eq!(bytes, expected);
}

#[test]
fn optional_observations_do_not_count_as_critical_read_failures() {
    use crate::{recorder, recording::Details, sampling::MatchSample};
    let mut sample = MatchSample::empty(std::time::Instant::now());
    sample.generation = 1;
    sample.update = 1;
    sample.stage_id = Some(1);
    let mut details = Details::default();
    details.coverage.unavailable_queries = 18;
    details.geometry_coverage.unavailable = 7;
    recorder::stage(1, &sample, mapper_stamp(3), &[], details);
    recorder::flush(1);
    let bytes = LAST_FRAME.take();
    assert_eq!(FAILURES.get(), 0);
    assert_eq!(u64::from_le_bytes(bytes[232..240].try_into().unwrap()), 18);
    assert_eq!(
        u32::from_le_bytes(bytes[bytes.len() - 4..].try_into().unwrap()),
        7
    );
    sample.stage_id = None;
    sample.roster_ids[0] = Some(1);
    recorder::stage(1, &sample, mapper_stamp(4), &[], details);
    recorder::flush(1);
    assert_eq!(FAILURES.get(), 2);
}

pub fn session() -> u64 {
    SESSION.get()
}
pub fn read_failures(n: u64) {
    FAILURES.set(FAILURES.get() + n);
}
pub fn dropped() {
    DROPS.set(DROPS.get() + 1);
}

pub(super) trait Frame: Send + std::any::Any {
    fn encode(&mut self, out: &mut Vec<u8>) -> bool;
}

thread_local! {
    pub static LAST_FRAME: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn defer<T: Frame + Default>(
    id: u64,
    generation: u64,
    copy: impl FnOnce(&mut T),
) -> bool {
    if FULL.get() || id != session() {
        return false;
    }
    let mut frame = T::default();
    copy(&mut frame);
    LAST_FRAME.with_borrow_mut(|bytes| frame.encode(bytes) && publish(id, 2, generation, bytes))
}

pub fn publish(session: u64, kind: u8, generation: u64, payload: &[u8]) -> bool {
    if FULL.get() || session != SESSION.get() {
        return false;
    }
    match kind {
        2 => {
            assert_eq!(&payload[..8], b"KBRYREC\0");
            assert_eq!(payload[14], 6);
            let word = |offset| u64::from_le_bytes(payload[offset..offset + 8].try_into().unwrap());
            assert_eq!(word(32), generation);
            assert_eq!(word(40), 1);
            assert_eq!(word(48), payload.len() as u64);
            assert_eq!(word(260), generation);
            assert_eq!(payload[288] & 48, 16);
            let tick = u32::from_le_bytes(payload[293..297].try_into().unwrap());
            FRAMES.with(|frames| {
                frames
                    .borrow_mut()
                    .push((session, generation, word(268), tick))
            });
        }
        3 => {
            assert!(payload.len() <= 1);
            ENDS.with(|ends| {
                ends.borrow_mut()
                    .push((session, generation, payload.first().copied()))
            });
        }
        _ => panic!("unexpected kind {kind}"),
    }
    true
}
