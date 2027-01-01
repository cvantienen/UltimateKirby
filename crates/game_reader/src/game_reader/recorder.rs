//! Bridge synchronous copied observations to the nonblocking transport.
use super::{
    recording::{self, Details, FrameStamp, LocalPacket, LocalPackets},
    sampling::{MatchSample, ObjectSample},
    transport,
};
use std::{cell::RefCell, time::Instant};

thread_local! {
    // Keep the current copied observation until the tick closes. The mapper
    // returns after capture and there might never be another battle frame.
    static STAGED: RefCell<Box<Pending>> = RefCell::new(Box::default());
    static PACKETS: RefCell<LocalPackets> = const { RefCell::new(LocalPackets::new()) };
}

pub(crate) fn enabled() -> bool {
    transport::session() != 0
}

pub(super) fn clear_packets() {
    STAGED.with_borrow_mut(|frame| frame.snapshot = None);
    PACKETS.with(|packets| packets.borrow_mut().discard());
}

pub(crate) fn local_packet_dropped() {
    PACKETS.with(|packets| packets.borrow_mut().drop_one());
}

pub(crate) fn local_packet(packet: LocalPacket) {
    STAGED.with_borrow_mut(|frame| {
        let Some((sample, stamp)) = frame.snapshot.as_mut() else {
            transport::dropped();
            return;
        };
        let observation = packet.observation;
        let end = observation.mapped_captured.unwrap_or(observation.captured);
        if packet.fence != (sample.generation, transport::session())
            || end < observation.captured || end > Instant::now()
            || end.saturating_duration_since(sample.captured) > game_reader_api::SNAPSHOT_LIFETIME
        {
            local_packet_dropped();
            return;
        }
        stamp.completed = stamp.completed.max(end);
        PACKETS.with_borrow_mut(|packets| packets.push(packet));
    });
}

#[derive(Default)]
struct Pending {
    snapshot: Option<(MatchSample, FrameStamp)>,
    objects: Vec<ObjectSample>,
    queries: Vec<recording::QueryObservation>,
    controllers: Vec<recording::ControllerObservation>,
    geometry: Vec<recording::GeometryObservation>,
    coverage: recording::Coverage,
    geometry_coverage: recording::GeometryCoverage,
    #[cfg(not(test))]
    metadata: super::metadata::Metadata,
    extra: Vec<u8>,
}

impl transport::Frame for Pending {
    fn encode(&mut self, out: &mut Vec<u8>) -> bool {
        let Some((sample, stamp)) = &self.snapshot else {
            return false;
        };
        // Only collapse exact repeats within a run. Preserve transitions, distinct
        // observation times, signed zeroes and every mapper poll.
        let before = self.geometry.len();
        self.geometry.dedup_by(|a, b| {
            a.captured == b.captured
                && a.update == b.update
                && a.object == b.object
                && a.kind == b.kind
                && a.availability == b.availability
                && a.args == b.args
                && a.node == b.node
                && a.ints == b.ints
                && a.floats.map(f32::to_bits) == b.floats.map(f32::to_bits)
        });
        self.geometry_coverage.deduplicated = self
            .geometry_coverage
            .deduplicated
            .saturating_add((before - self.geometry.len()) as u32);
        let details = Details {
            queries: &self.queries,
            controllers: &self.controllers,
            coverage: self.coverage,
            geometry: &self.geometry,
            geometry_coverage: self.geometry_coverage,
        };
        #[cfg(not(test))]
        self.metadata.encode(sample, &mut self.extra);
        recording::encode_at(out, sample, *stamp, &self.objects, details, &self.extra)
        .is_ok()
    }
}

fn critical_failures(sample: &MatchSample) -> u64 {
    let missing = sample
        .roster_ids
        .iter()
        .zip(&sample.fighters)
        .filter(|(id, fighter)| id.is_some() && fighter.is_none())
        .count() as u64;
    missing + sample.context.unresolved_entries + u64::from(sample.stage_id.is_none())
}

pub(super) fn stage(
    session: u64,
    sample: &MatchSample,
    stamp: FrameStamp,
    objects: &[ObjectSample],
    details: Details<'_>,
) {
    if session == 0 || session != transport::session() {
        return;
    }
    STAGED.with_borrow_mut(|frame| {
        frame.snapshot = Some((*sample, stamp));
        objects.clone_into(&mut frame.objects);
        details.queries.clone_into(&mut frame.queries);
        details.geometry.clone_into(&mut frame.geometry);
        frame.coverage = details.coverage;
        frame.geometry_coverage = details.geometry_coverage;
    });
    let failures = critical_failures(sample);
    if failures != 0 {
        transport::read_failures(failures);
    }
}

/// Hand off exactly once, before any new tick, scene event or end marker.
/// No native reads here. Validate timestamps at observation time even on a pause.
pub(super) fn flush(session: u64) {
    STAGED.with_borrow_mut(|frame| {
        let Some((sample, stamp)) = &frame.snapshot else { return };
        let generation = sample.generation;
        let completed = stamp.completed;
        PACKETS.with_borrow_mut(|packets| {
            packets.drain(Some((generation, session)), completed, |controllers, dropped| {
                controllers.clone_into(&mut frame.controllers);
                frame.coverage.controller_dropped = frame.coverage.controller_dropped.saturating_add(dropped);
                if !controllers.is_empty() || dropped != 0 {
                    frame.coverage.scope |= 2;
                }
            });
        });
        #[cfg(not(test))]
        frame.metadata.capture(generation, session, completed);
        // Recycle the worker's buffers instead of copying the snapshot a second time.
        if !transport::defer(session, generation, |slot| std::mem::swap(slot, frame.as_mut())) {
            transport::dropped();
        }
        frame.snapshot = None;
    });
}

pub(super) fn ended(session: u64, generation: u64, winners: Option<u8>) -> bool {
    transport::publish(session, 3, generation, winners.as_slice())
}
