use crate::recording;
use std::time::{Duration, Instant};

#[test]
fn repeated_local_packets_are_bounded_and_fenced() {
    let now = Instant::now();
    let observation = recording::ControllerObservation {
        detached: true, mapped_captured: Some(now), index: 7, object: 0, update: 0,
        captured: now, current: false, physical: Some(recording::ControllerState::default()),
        mapped: Some(recording::ControllerState::default()),
    };
    let mut packets = recording::LocalPackets::new();
    let packet = recording::LocalPacket { fence: (7, 1), observation };
    for _ in 0..9 { packets.push(packet); }
    packets.drain(Some(packet.fence), now, |polls, dropped| {
        assert_eq!(polls.len(), 8);
        assert_eq!(dropped, 1);
    });
    packets.drain(Some(packet.fence), now, |polls, dropped| {
        assert!(polls.is_empty());
        assert_eq!(dropped, 0);
    });
    for (fence, time) in [((8, 1), now), ((7, 2), now),
        (packet.fence, now + Duration::from_millis(251)), (packet.fence, now - Duration::from_millis(1))] {
        packets.push(packet);
        packets.drain(Some(fence), time, |polls, dropped| {
            assert!(polls.is_empty());
            assert_eq!(dropped, 1);
        });
    }
    for index in [-1, 8, i32::MAX] {
        packets.push(recording::LocalPacket {
            observation: recording::ControllerObservation { index, ..observation },
            ..packet
        });
    }
    packets.push(packet);
    packets.drain(Some(packet.fence), now + Duration::from_millis(250), |polls, dropped| {
        assert_eq!(dropped, 3);
        assert_eq!(polls[0].index, 7);
    });
}
