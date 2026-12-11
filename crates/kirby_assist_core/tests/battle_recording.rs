#[path = "../../../src/game_reader/recording.rs"]
pub mod recording;
#[path = "../../../src/game_reader/sampling.rs"]
pub mod sampling;

use recording::{AppendOutcome, EndReason, Recording, RecordingBuffer, RecordingError, HEADER_LEN};
use sampling::{
    AdditionalFighterFacts, FighterSample, JumpCounts, MatchSample, ShieldHealth, CAPACITY,
};
use std::time::{Duration, Instant};

fn sample(now: Instant) -> MatchSample {
    let mut roster_ids = [None; CAPACITY];
    roster_ids[2] = Some(71);
    let mut fighters = [None; CAPACITY];
    fighters[2] = Some(FighterSample {
        id: 71,
        kind: -2,
        team: 9,
        status: 11,
        previous_status: 10,
        situation: -1,
        motion: 0x1234,
        frame: 1.25,
        rate: 0.75,
        position: [-5.0, 6.0],
        facing: -1.0,
        velocity: [2.0, -3.0],
        damage: 44.5,
        stopped: true,
        damage_stop: false,
        capture: true,
        capture_links: [false, true],
        hitstop: None,
        reaction: None,
        shield_stun: None,
        additional: AdditionalFighterFacts::default(),
        stocks: None,
    });
    MatchSample {
        generation: 7,
        update: 23,
        captured: now,
        local: 71,
        stage_id: None,
        roster_ids,
        fighters,
    }
}
fn u64_at(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}
fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}
fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

#[test]
fn records_actual_callback_timing_and_finalizes_versioned_metadata() {
    let now = Instant::now() - Duration::from_millis(15);
    let mut recording = Recording::new(4096).unwrap();
    let mut first = sample(now);
    recording.begin(&first).unwrap();
    recording.append(&first).unwrap();
    first.update = 91;
    first.captured += Duration::from_micros(12_345);
    recording.note_gap(Duration::from_micros(4_321), 3).unwrap();
    recording.append(&first).unwrap();
    recording.finish(EndReason::Interrupted).unwrap();
    let bytes = recording.bytes();
    assert_eq!(&bytes[..8], b"KBRYREC\0");
    assert_eq!(u16_at(bytes, 8), 3);
    assert_eq!(u16_at(bytes, 10), 128);
    assert_eq!(bytes[12], 1);
    assert_eq!(bytes[14], EndReason::Interrupted as u8);
    assert_eq!(u64_at(bytes, 40), 2);
    assert_eq!(u64_at(bytes, 48), bytes.len() as u64);
    assert_eq!(u64_at(bytes, 56), 3);
    assert_eq!(u64_at(bytes, 64), 1);
    assert_eq!(u64_at(bytes, 72), 4_321);
    assert_eq!(u64_at(bytes, 80), 23);
    assert_eq!(u64_at(bytes, 88), 91);
    let second = HEADER_LEN + u32_at(bytes, HEADER_LEN) as usize;
    assert_eq!(u64_at(bytes, second + 12), 91);
    assert_eq!(u64_at(bytes, second + 20), 12_345);
    assert_eq!(u64_at(bytes, 96), 12_345);
}

#[test]
fn bounded_saturation_is_atomic_and_recycles_the_same_allocation() {
    let mut first = sample(Instant::now());
    let record_len = 37 + 4 + 74;
    let limit = HEADER_LEN + record_len;
    let mut recording = RecordingBuffer::new(limit, 10).unwrap();
    let capacity = recording.allocated_capacity();
    recording.begin(first.generation, first.captured).unwrap();
    assert_eq!(recording.append(&first).unwrap(), AppendOutcome::Recorded);
    first.update += 1;
    assert_eq!(recording.append(&first).unwrap(), AppendOutcome::Truncated);
    assert_eq!(recording.as_bytes().len(), limit);
    assert_eq!(recording.allocated_capacity(), capacity);
    assert_eq!(recording.metrics().records, 1);
    assert_eq!(recording.metrics().dropped_on_full, 1);
    assert_eq!(recording.metrics().omitted_callbacks, 1);
    recording.finish(EndReason::Shutdown).unwrap();
    assert_eq!(recording.finish_reason(), Some(EndReason::Truncated));
    assert!(matches!(
        recording.append(&first),
        Err(RecordingError::Inactive)
    ));
    recording.reset();
    recording.begin(first.generation, first.captured).unwrap();
    recording.append(&first).unwrap();
    recording.finish(EndReason::Ended).unwrap();
    assert_eq!(recording.allocated_capacity(), capacity);
    assert_eq!(recording.metrics().records, 1);
    assert_eq!(recording.finish_reason(), Some(EndReason::Ended));
}

#[test]
fn record_count_limit_is_independent_of_byte_limit() {
    let mut first = sample(Instant::now());
    let mut recording = RecordingBuffer::new(4096, 1).unwrap();
    recording.begin(first.generation, first.captured).unwrap();
    recording.append(&first).unwrap();
    first.update += 1;
    assert_eq!(recording.append(&first).unwrap(), AppendOutcome::Truncated);
    assert!(recording.as_bytes().len() < 4096);
    assert_eq!(recording.metrics().records, 1);
}

#[test]
fn missing_values_preserve_roster_slots_without_inventing_facts() {
    let mut first = sample(Instant::now());
    first.roster_ids[9] = Some(88);
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append(&first).unwrap();
    recording.finish(EndReason::Gap).unwrap();
    let bytes = recording.bytes();
    let record = &bytes[HEADER_LEN..];
    assert_eq!(record[32], 0); // Neither stage nor input metadata.
    assert_eq!(u16_at(record, 33), (1 << 2) | (1 << 9));
    assert_eq!(u16_at(record, 35), 1 << 2);
    assert_eq!(u32_at(record, 37), 71);
    assert_eq!(u32_at(record, 41), 88);
    assert_eq!(u16_at(record, 45 + 72), 0); // All fighter optionals absent.
    assert_eq!(u32_at(record, 0) as usize, 37 + 8 + 74);
    assert_eq!(u64_at(bytes, 112), 1);
    assert_eq!(bytes[13] & 4, 4);
    assert!(!recording.truncated());
}

#[test]
fn all_raw_fighter_fields_and_optional_controller_values_are_encoded() {
    let mut first = sample(Instant::now());
    first.stage_id = Some(-9);
    let f = first.fighters[2].as_mut().unwrap();
    f.hitstop = Some(13);
    f.reaction = Some(-7.5);
    f.shield_stun = Some(-8);
    f.stocks = Some(3);
    f.additional.shield = Some(ShieldHealth {
        current: 12.5,
        maximum: 50.0,
    });
    f.additional.jumps = Some(JumpCounts {
        used: 2,
        maximum: 6,
    });
    f.additional.hit_status = Some(-4);
    f.additional.ground_contact = [true, false, true, false];
    f.additional.transitions[0] = true;
    f.additional.transitions[15] = true;
    let input = recording::InputMetadata {
        controller_id: 4,
        physical: Some(recording::ControllerState {
            buttons: 0x55,
            sticks: [1.0, -1.0, 0.5, -0.5],
            triggers: [0.25, 0.75],
        }),
        mapped: None,
    };
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append_with_input(&first, Some(&input)).unwrap();
    recording.finish(EndReason::Ended).unwrap();
    let record = &recording.bytes()[HEADER_LEN..];
    assert_eq!(record[32], 3);
    assert_eq!(u32_at(record, 37) as i32, -9);
    let fighter = &record[45..];
    assert_eq!(u32_at(fighter, 0), 71);
    assert_eq!(u32_at(fighter, 4) as i32, -2);
    assert_eq!(u64_at(fighter, 8), 9);
    for (offset, expected) in [(16, 11), (20, 10), (24, -1)] {
        assert_eq!(u32_at(fighter, offset) as i32, expected);
    }
    assert_eq!(u64_at(fighter, 28), 0x1234);
    for (i, expected) in [1.25_f32, 0.75, -5.0, 6.0, -1.0, 2.0, -3.0, 44.5]
        .into_iter()
        .enumerate()
    {
        assert_eq!(u32_at(fighter, 36 + i * 4), expected.to_bits());
    }
    assert_eq!(fighter[68], 0b10101);
    assert_eq!(fighter[69], 0b0101);
    assert_eq!(u16_at(fighter, 70), 0x8001);
    assert_eq!(u16_at(fighter, 72), 0x7f);
    assert_eq!(u64_at(fighter, 74), 13);
    assert_eq!(u32_at(fighter, 82), (-7.5_f32).to_bits());
    assert_eq!(u32_at(fighter, 86) as i32, -8);
    assert_eq!(u32_at(fighter, 90), 12.5_f32.to_bits());
    assert_eq!(u32_at(fighter, 94), 50.0_f32.to_bits());
    assert_eq!(u32_at(fighter, 98), 2);
    assert_eq!(u32_at(fighter, 102), 6);
    assert_eq!(u32_at(fighter, 106) as i32, -4);
    assert_eq!(u64_at(fighter, 110), 3);
    let controller = &fighter[118..];
    assert_eq!(u32_at(controller, 0), 4);
    assert_eq!(controller[4], 1);
    assert_eq!(u64_at(controller, 5), 0x55);
    for (i, expected) in [1.0_f32, -1.0, 0.5, -0.5, 0.25, 0.75]
        .into_iter()
        .enumerate()
    {
        assert_eq!(u32_at(controller, 13 + i * 4), expected.to_bits());
    }
    assert_eq!(u32_at(record, 0) as usize, record.len());
}

#[test]
fn battle_context_preserves_attack_slots_links_and_stage_contact() {
    for targets in [[None, None], [Some(88), None], [None, Some(99)], [Some(88), Some(99)]] {
        let mut first = sample(Instant::now());
        first.fighters[2].as_mut().unwrap().additional.battle = Some(sampling::BattleContext {
            entry_id: 3, position_z: -2.5, scale: 1.25, motion_end: 45.5,
            cancel_enabled: true, passable_ground: false, infliction_hit: true,
            active_attacks: 0x8001, capture_targets: targets, dead_area: 4,
        });
        let mut recording = Recording::new(4096).unwrap();
        recording.begin(&first).unwrap();
        recording.append(&first).unwrap();
        recording.finish(EndReason::Ended).unwrap();
        let record = &recording.bytes()[HEADER_LEN..];
        let fighter = &record[41..];
        assert_eq!(u16_at(fighter, 72), 0x80);
        let context = &fighter[74..];
        assert_eq!(u32_at(context, 0), 3);
        for (offset, value) in [(4, -2.5_f32), (8, 1.25), (12, 45.5)] {
            assert_eq!(u32_at(context, offset), value.to_bits());
        }
        assert_eq!(context[16], 5);
        assert_eq!(u16_at(context, 17), 0x8001);
        assert_eq!(context[19], u8::from(targets[0].is_some()) | (u8::from(targets[1].is_some()) << 1));
        let mut offset = 20;
        for target in targets.into_iter().flatten() {
            assert_eq!(u32_at(context, offset), target);
            offset += 4;
        }
        assert_eq!(u32_at(context, offset), 4);
        assert_eq!(context.len(), offset + 4);
        assert_eq!(u32_at(record, 0) as usize, record.len());
    }
}

#[test]
fn surface_contacts_and_projectile_states_are_saved_in_slot_order() {
    let mut first = sample(Instant::now());
    first.fighters[2].as_mut().unwrap().additional.surfaces[2] = Some(sampling::SurfaceContact {
        position: [12.0, 30.0], normal: [-1.0, 0.0], material: 77,
    });
    let object = sampling::ObjectSample {
        id: 0x10000001, kind: 19, owner: 71, status: 4,
        position: [1.0, 2.0, 3.0], velocity: [-4.0, 5.0], active_attacks: 3,
    };
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append_with_objects(&first, &[object]).unwrap();
    recording.finish(EndReason::Ended).unwrap();
    let record = &recording.bytes()[HEADER_LEN..];
    assert_eq!(record[32], 4);
    let fighter = &record[41..];
    assert_eq!(u16_at(fighter, 72), 0x100);
    assert_eq!(fighter[74], 4);
    for (i, value) in [12.0_f32, 30.0, -1.0, 0.0].into_iter().enumerate() {
        assert_eq!(u32_at(fighter, 75 + i * 4), value.to_bits());
    }
    assert_eq!(u64_at(fighter, 91), 77);
    let objects = &fighter[99..];
    assert_eq!(u32_at(objects, 0), 1);
    assert_eq!(u32_at(objects, 4), object.id);
    assert_eq!(u32_at(objects, 8), 19);
    assert_eq!(u64_at(objects, 12), 71);
    assert_eq!(u32_at(objects, 20), 4);
    for (i, value) in [1.0_f32, 2.0, 3.0, -4.0, 5.0].into_iter().enumerate() {
        assert_eq!(u32_at(objects, 24 + i * 4), value.to_bits());
    }
    assert_eq!(u16_at(objects, 44), 3);
    assert_eq!(u32_at(record, 0) as usize, record.len());
    let mut bounded = Recording::new(recording.bytes().len() - 1).unwrap();
    bounded.begin(&first).unwrap();
    assert_eq!(bounded.append_with_objects(&first, &[object]).unwrap(), AppendOutcome::Truncated);
    assert_eq!(bounded.bytes().len(), HEADER_LEN);
}

#[test]
fn stale_samples_are_rejected_using_monotonic_age() {
    let stale = sample(Instant::now() - Duration::from_secs(1));
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&stale).unwrap();
    assert!(matches!(
        recording.append(&stale),
        Err(RecordingError::StaleSample)
    ));
    assert_eq!(recording.bytes().len(), HEADER_LEN);
    assert_eq!(recording.metrics().records, 0);
}

#[test]
fn generation_and_backwards_callbacks_are_rejected_without_partial_records() {
    let mut first = sample(Instant::now());
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append(&first).unwrap();
    let length = recording.bytes().len();
    first.generation += 1;
    assert!(matches!(
        recording.append(&first),
        Err(RecordingError::GenerationChanged)
    ));
    first.generation -= 1;
    assert!(matches!(
        recording.append(&first),
        Err(RecordingError::UpdateOutOfOrder)
    ));
    first.update += 1;
    first.captured -= Duration::from_micros(1);
    assert!(matches!(
        recording.append(&first),
        Err(RecordingError::TimestampOutOfOrder)
    ));
    assert_eq!(recording.bytes().len(), length);
    assert_eq!(recording.metrics().records, 1);
}
