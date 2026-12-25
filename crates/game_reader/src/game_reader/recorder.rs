//! Bridge synchronous copied observations to the nonblocking transport.
use super::{
    recording::{self, Details, LocalPacket, LocalPackets},
    sampling::{MatchSample, ObjectSample},
    transport,
};
use std::{cell::RefCell, time::Instant};

thread_local! {
    static PACKETS: RefCell<LocalPackets> = const { RefCell::new(LocalPackets::new()) };
}

pub(crate) fn enabled() -> bool {
    transport::session() != 0
}

pub(super) fn clear_packets() {
    PACKETS.with(|packets| packets.borrow_mut().discard());
}

pub(crate) fn local_packet_dropped() {
    PACKETS.with(|packets| packets.borrow_mut().drop_one());
}

pub(crate) fn local_packet(packet: LocalPacket) {
    // The mapper returns after the pulse. Keep both timestamps, but do not
    // claim the poll belongs to the next snapshot's fighter or counter.
    PACKETS.with(|packets| packets.borrow_mut().push(packet));
}

#[derive(Default)]
struct Pending {
    snapshot: Option<(MatchSample, u32, bool, Instant)>,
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
        let Some((sample, tick, from_mapper, now)) = &self.snapshot else {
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
        recording::encode_at(
            out,
            sample,
            *tick,
            *from_mapper,
            &self.objects,
            details,
            *now,
            &self.extra,
        )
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

pub(super) fn publish(
    session: u64,
    sample: &MatchSample,
    tick: u32,
    from_mapper: bool,
    objects: &[ObjectSample],
    details: Details<'_>,
) {
    if session == 0 || session != transport::session() {
        return;
    }
    let now = Instant::now();
    let queued = PACKETS.with(|packets| {
        packets.borrow_mut().drain(
            Some((sample.generation, session)),
            now,
            |controllers, dropped| {
                let mut coverage = details.coverage;
                coverage.controller_dropped = coverage.controller_dropped.saturating_add(dropped);
                if !controllers.is_empty() || dropped != 0 {
                    coverage.scope |= 2;
                }
                transport::defer(session, sample.generation, |frame: &mut Pending| {
                    frame.snapshot = Some((*sample, tick, from_mapper, now));
                    objects.clone_into(&mut frame.objects);
                    details.queries.clone_into(&mut frame.queries);
                    controllers.clone_into(&mut frame.controllers);
                    details.geometry.clone_into(&mut frame.geometry);
                    frame.coverage = coverage;
                    frame.geometry_coverage = details.geometry_coverage;
                    #[cfg(not(test))]
                    frame.metadata.capture(sample.generation, session);
                })
            },
        )
    });
    let failures = critical_failures(sample);
    if failures != 0 {
        transport::read_failures(failures);
    }
    if !queued {
        transport::dropped();
    }
}

pub(super) fn ended(session: u64, generation: u64, winners: Option<u8>) -> bool {
    transport::publish(session, 3, generation, winners.as_slice())
}
