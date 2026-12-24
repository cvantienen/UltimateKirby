//! Bridge synchronous copied observations to the nonblocking transport.
use super::{
    recording::{self, Details, LocalPacket, LocalPackets},
    sampling::{MatchSample, ObjectSample}, transport,
};
use std::{cell::RefCell, time::Instant};

thread_local! {
    static PACKETS: RefCell<LocalPackets> = const { RefCell::new(LocalPackets::new()) };
}

pub(crate) fn enabled() -> bool { transport::session() != 0 }

pub(super) fn clear_packets() {
    PACKETS.with(|packets| packets.borrow_mut().discard());
}

pub(crate) fn local_packet_dropped() {
    PACKETS.with(|packets| packets.borrow_mut().drop_one());
}

pub(crate) fn local_packet(packet: LocalPacket, _counter: Option<u32>) {
    // The mapper returns after the pulse. Keep both timestamps, but do not
    // claim the poll belongs to the next snapshot's fighter or counter.
    PACKETS.with(|packets| packets.borrow_mut().push(packet));
}

pub(super) fn publish(session: u64, sample: &MatchSample, tick: u32, from_mapper: bool,
    objects: &[ObjectSample], details: Details<'_>, bytes: &mut Vec<u8>) {
    if session != transport::session() { return; }
    let encoded = PACKETS.with(|packets| {
        packets.borrow_mut().drain(Some((sample.generation, session)), Instant::now(), |controllers, dropped| {
            let mut coverage = details.coverage;
            coverage.controller_dropped = coverage.controller_dropped.saturating_add(dropped);
            if !controllers.is_empty() || dropped != 0 { coverage.scope |= 2; }
            let details = Details { controllers, coverage, ..details };
            recording::encode(bytes, sample, tick, from_mapper, objects, details)
        })
    });
    let missing = sample.roster_ids.iter().zip(&sample.fighters)
        .filter(|(id, fighter)| id.is_some() && fighter.is_none()).count() as u64;
    let failures = u64::from(details.coverage.unavailable_queries)
        + u64::from(details.geometry_coverage.unavailable) + missing
        + sample.context.unresolved_entries + u64::from(sample.stage_id.is_none());
    if failures != 0 { transport::read_failures(failures); }
    if encoded.is_err() || !transport::publish(session, 2, sample.generation, bytes) {
        transport::dropped();
    }
}

pub(super) fn ended(session: u64, generation: u64, winners: Option<u8>) {
    if !transport::publish(session, 3, generation, winners.as_slice()) {
        transport::dropped();
    }
}
