// This serializer harness does not exercise every loss reason used by the recorder.
#[allow(dead_code)]
#[path = "../../../src/game_reader/recording.rs"]
pub mod recording;
#[allow(dead_code)]
#[path = "../../../src/game_reader/sampling.rs"]
pub mod sampling;

use recording::{AppendOutcome, EndReason, Recording, RecordingError, HEADER_LEN};
use sampling::{
    AdditionalFighterFacts, FighterSample, JumpCounts, MatchSample, ShieldHealth, CAPACITY,
};
use std::time::{Duration, Instant};

#[allow(dead_code)]

#[test]
fn malformed_base_packet_details_are_rejected_without_mutating_recording() {
    let now = Instant::now();
    let first = sample(now);
    let mut buffer = Recording::with_limits(4096, 10).unwrap();
    buffer.begin_at(first.generation, now).unwrap();
    let before = buffer.as_bytes().to_vec();
    let object = sampling::ObjectSample { id: 0x10000001, ..Default::default() };
    assert!(matches!(buffer.append_with_objects(&first, &[object; 2]), Err(RecordingError::InvalidObservation)));
    assert!(matches!(buffer.append_with_objects(&first, &[sampling::ObjectSample {
        velocity: [f32::NAN, 0.], ..object
    }]), Err(RecordingError::InvalidObservation)));
    assert!(matches!(buffer.append_with_input(&first, Some(&recording::InputMetadata {
        controller_id: 8, ..Default::default()
    })), Err(RecordingError::InvalidObservation)));
    assert_eq!(buffer.as_bytes(), before);
    let objects: Vec<_> = (0..50).map(|index| sampling::ObjectSample {
        id: object.id + index, ..object
    }).collect();
    assert_eq!(buffer.append_with_objects(&first, &objects).unwrap(), AppendOutcome::Recorded);

    let mut small = Recording::with_limits(1024, 10).unwrap();
    small.begin_at(first.generation, now).unwrap();
    assert_eq!(small.append_with_objects(&first, &objects).unwrap(), AppendOutcome::Truncated);
    assert!(!small.is_active());
}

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
    packets.push(packet);
    packets.push(packet);
    let (copied, dropped) = packets.drain(Some((7, 1)), now);
    assert_eq!(copied.iter().flatten().count(), 2);
    assert_eq!(dropped, 0);
    for _ in 0..9 { packets.push(packet); }
    let (copied, dropped) = packets.drain(Some(packet.fence), now);
    assert_eq!(copied.iter().flatten().count(), 8);
    assert_eq!(dropped, 1);
    packets.push(packet);
    let (copied, dropped) = packets.drain(Some((8, 1)), now);
    assert!(copied.iter().all(Option::is_none));
    assert_eq!(dropped, 1);
    packets.push(packet);
    assert_eq!(packets.drain(Some((7, 2)), now).1, 1);
    for index in [-1, 8, i32::MAX] {
        packets.push(recording::LocalPacket {
            observation: recording::ControllerObservation { index, ..observation },
            ..packet
        });
    }
    packets.push(packet);
    let (copied, dropped) = packets.drain(Some(packet.fence), now + Duration::from_millis(250));
    assert_eq!(dropped, 3);
    assert_eq!(copied[0].unwrap().index, 7);
    packets.push(packet);
    assert_eq!(packets.drain(Some(packet.fence), now - Duration::from_millis(1)).1, 1);
    packets.push(packet);
    assert_eq!(packets.drain(Some((7, 1)), now + Duration::from_millis(251)).1, 1);
}

#[test]
fn detached_controller_timestamps_do_not_claim_sample_identity() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let origin = Instant::now() - Duration::from_millis(20);
    let first = sample(origin);
    let mut buffer = Recording::with_limits(4096, 10).unwrap();
    buffer.begin_at(first.generation, origin).unwrap();
    buffer.append(&first).unwrap();
    let mut next = first;
    next.update += 1;
    next.captured += Duration::from_millis(10);
    buffer.append(&next).unwrap();
    let packet = recording::ControllerObservation {
        detached: true, mapped_captured: Some(origin + Duration::from_millis(6)),
        index: 7, object: 0, update: 0, captured: origin + Duration::from_millis(5),
        current: false, physical: Some(recording::ControllerState::default()),
        mapped: Some(recording::ControllerState::default()),
    };
    assert!(buffer.accepts_local_packet(&packet, Instant::now()));
    let mut invalid = packet;
    invalid.captured = origin - Duration::from_millis(1);
    assert!(!buffer.accepts_local_packet(&invalid, Instant::now()));
    invalid = packet;
    invalid.object = first.local;
    assert!(matches!(buffer.attach_observations(next.generation, next.update, &[], &[invalid], Default::default()), Err(RecordingError::InvalidObservation)));
    buffer.attach_observations(next.generation, next.update, &[], &[packet], recording::Coverage { scope: 2, ..Default::default() }).unwrap();
    buffer.finish(EndReason::Ended).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = r#"
import sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]) / 'tools/workbench_app'))
from workbench_battle import decode
parsed = decode(sys.stdin.buffer.read())
c = parsed['records'][1]['controllers'][0]
assert c['object'] == 0 and c['update'] is None and not c['verified_current']
assert c['time_us'] == '5000' and c['mapped_time_us'] == '6000'
assert c['provenance'] == 'local_mapper_packet' and c['sample_association'] == 'unverified'
assert parsed['summary']['participants'][0]['effective_input_samples'] == 0
"#;
    let mut child = Command::new("python3").arg("-B").arg("-c").arg(script).arg(root)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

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
        context: Default::default(), stage_id: None,
        roster_ids,
        fighters,
    }
}
#[test]
fn duel_records_controller_packets_and_full_details_together() {
    let mut buffer = Recording::new(6 * 1024 * 1024).unwrap();
    let mut frame = sample(Instant::now());
    frame.local = recording::NO_LOCAL_FIGHTER;
    frame.fighters[2].as_mut().unwrap().situation = 0;
    frame.fighters[2].as_mut().unwrap().additional.battle = Some(Default::default());
    frame.fighters[3] = Some(FighterSample { id: 72, ..frame.fighters[2].unwrap() });
    frame.roster_ids[3] = Some(72);
    buffer.begin(&frame).unwrap();
    for update in 1..=500 {
        frame.update = update;
        frame.captured = Instant::now();
        assert_eq!(buffer.append(&frame).unwrap(), AppendOutcome::Recorded);
        let packets = [0, 1].map(|index| recording::ControllerObservation {
            index, detached: true, object: 0, update: 0, current: false,
            captured: frame.captured, mapped_captured: Some(frame.captured),
            physical: Some(Default::default()), mapped: Some(Default::default()),
        });
        let queries = [recording::QueryObservation {
            object: 71, update, captured: frame.captured, query: 4,
            value_type: 4, args: [0; 5], value: 0,
        }; 128];
        let details = &queries[..];
        assert_eq!(buffer.attach_observations(frame.generation, update, details, &packets,
            Default::default()).unwrap(), AppendOutcome::Recorded);
        buffer.record_tick(Some(update as u32));
    }
    assert_eq!(buffer.metrics().records, 500);
    assert_eq!(buffer.metrics().dropped_on_full, 0);
}

#[test]
fn workbench_decodes_native_recording_fields_without_loss() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let now = Instant::now();
    let mut first = sample(now);
    let fighter = first.fighters[2].as_mut().unwrap();
    fighter.situation = 0;
    fighter.team = u64::MAX;
    fighter.hitstop = Some(u64::MAX);
    fighter.reaction = Some(3.5);
    fighter.shield_stun = Some(12);
    fighter.stocks = Some(3);
    fighter.additional.shield = Some(ShieldHealth {
        current: 40.0,
        maximum: 50.0,
    });
    fighter.additional.jumps = Some(JumpCounts {
        used: 1,
        maximum: 2,
    });
    fighter.additional.hit_status = Some(4);
    fighter.additional.ground_contact = [true, false, true, false];
    fighter.additional.transitions = [true; 16];
    fighter.additional.battle = Some(sampling::BattleContext {
        entry_id: 2,
        position_z: -2.0,
        scale: 1.25,
        motion_end: 45.0,
        cancel_enabled: true,
        passable_ground: true,
        infliction_hit: true,
        active_attacks: 0x8001,
        capture_targets: [None, Some(99)],
        dead_area: 4,
    });
    fighter.additional.surfaces[2] = Some(sampling::SurfaceContact {
        position: [12.0, 30.0],
        normal: [-1.0, 0.0],
        material: u64::MAX,
    });
    let objects = [sampling::ObjectSample {
        id: 0x10000001,
        kind: 19,
        owner: u64::MAX,
        status: 4,
        position: [1.0, 2.0, 3.0],
        velocity: [-4.0, 5.0],
        active_attacks: 3,
    }];
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append_with_objects(&first, &objects).unwrap();
    recording
        .attach_details(
            first.generation,
            first.update,
            &[recording::QueryObservation {
                object: 71,
                update: first.update,
                captured: now,
                query: 20,
                value_type: 4,
                args: [55, 0, 0, 0, 0],
                value: u64::from(3.5f32.to_bits()),
            }],
            &[recording::ControllerObservation {
                detached: false, mapped_captured: None,
                index: 0,
                object: 71,
                update: first.update,
                captured: now,
                current: true,
                physical: Some(recording::ControllerState {
                    buttons: u64::MAX,
                    sticks: [0.0, 1.0, 0.0, 0.0],
                    triggers: [0.0, 0.5],
                }),
                mapped: Some(recording::ControllerState {
                    buttons: 32,
                    sticks: [-127.0, 127.0, 0.0, 0.0],
                    triggers: [0.0, 0.0],
                }),
            }],
            recording::Coverage {
                scope: 7,
                query_dropped: 2,
                controller_dropped: 0,
                unavailable_queries: 1,
            },
            &[recording::GeometryObservation { object: 71, update: first.update, captured: now,
                kind: 3, availability: 1, args: [0; 2], node: 0,
                floats: [1., 2., 3., 0., 0., 0., 0., 0., 0., 0., 0.], ints: [0; 4] },
              recording::GeometryObservation { object: 71, update: first.update, captured: now,
                kind: 4, availability: 1, args: [0; 2], node: 0x1234,
                floats: [0.; 11], ints: [1, 0, 0, 0] },
              recording::GeometryObservation { object: 71, update: first.update, captured: now,
                kind: 5, availability: 1, args: [0; 2], node: 0,
                floats: [0.; 11], ints: [2, 0, 0, 0] }],
            recording::GeometryCoverage { dropped: 2, deduplicated: 3, unavailable: 0 },
        )
        .unwrap();
    recording.note_loss(recording::LossObservation {
        reason: recording::LossReason::Contention,
        domain: 1,
        count: 2,
        generation: Some(first.generation),
        updates: Some((21, 22)),
        captured: None,
        queries: 0,
        controllers: 0,
        lower_bound: false,
    });
    recording.set_result(recording::MatchResult { winners: 4 });
    recording.finish(EndReason::Ended).unwrap();
    let script = r#"
import sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]) / 'tools/workbench_app'))
from workbench_battle import decode
parsed = decode(sys.stdin.buffer.read())
assert parsed['summary']['version'] == 9
assert parsed['records'][0]['geometry'][0]['values']['position'] == [1, 2, 3]
grab, hurt = parsed['records'][0]['geometry'][1:]
assert grab['kind'] == 'grab_slot' and grab['coordinate_space'] == 'not_geometry'
assert grab['values']['active'] is True and grab['values']['node'] == '0x1234'
assert hurt['kind'] == 'indexed_hurt_status' and hurt['values']['status'] == 2
assert 'not individual' in hurt['values']['scope']
assert parsed['records'][0]['geometry_coverage']['deduplicated'] == 3
assert parsed['summary']['winner_entries'] == [2]
row = parsed['records'][0]
assert row['roster'] == [{'slot': 2, 'id': 71}]
f = row['fighters'][0]
assert (f['slot'], f['id'], f['kind'], f['status'], f['previous_status'], f['situation']) == (2, 71, -2, 11, 10, 0)
assert f['team'] == f['hitstop'] == '18446744073709551615'
assert (f['motion'], f['frame'], f['rate'], f['x'], f['y'], f['facing'], f['vx'], f['vy'], f['damage']) == ('0x1234', 1.25, .75, -5., 6., -1., 2., -3., 44.5)
assert f['stopped'] and not f['damage_stop'] and f['captured']
assert f['capture_links'] == [False, True]
assert (f['reaction'], f['shield_stun'], f['shield'], f['jumps'], f['hit_status'], f['stocks']) == (3.5, 12, [40., 50.], [1, 2], 4, '3')
assert (f['ground_contact'], f['transitions']) == (5, 65535)
assert f['battle'] == {'entry': 2, 'z': -2., 'scale': 1.25, 'motion_end': 45., 'cancel_enabled': True, 'passable_ground': True, 'infliction_hit': True, 'active_attacks': 32769, 'capture_targets': [None, 99], 'dead_area': 4}
assert f['surfaces'] == [{'side': 'right', 'position': [12., 30.], 'normal': [-1., 0.], 'material': '18446744073709551615'}]
assert row['objects'] == [{'id': 268435457, 'kind': 19, 'owner': '18446744073709551615', 'status': 4, 'position': [1., 2., 3.], 'velocity': [-4., 5.], 'active_attacks': 3}]
q = row['queries'][0]
assert (q['object'], q['update'], q['query'], q['source'], q['value_type'], q['value']) == (71, '23', 20, 'native', 'f32', 3.5)
assert q['args'] == ['55', '0', '0', '0', '0']
c = row['controllers'][0]
assert (c['index'], c['object'], c['update'], c['verified_current']) == (0, 71, '23', True)
assert c['physical']['buttons'] == '0xffffffffffffffff'
assert c['physical']['triggers'] == [0., .5]
assert c['mapped']['sticks'] == [-127., 127., 0., 0.]
assert c['mapped']['triggers'] is None and not c['mapped']['triggers_available']
assert row['capture_coverage'] == {'scope': 7, 'query_dropped': 2, 'controller_dropped': 0, 'unavailable_queries': 1}
loss = next(loss for loss in row['losses'] if loss['reason'] == 1)
assert (loss['count'], loss['generation'], loss['from_update'], loss['to_update']) == ('2', '7', '21', '22')
assert loss['from_time_us'] is None and loss['to_time_us'] is None
assert any(event['type'] == 'loss' for event in parsed['events'])
"#;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(root)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(recording.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn all_four_collision_slots_survive_recording_and_workbench_decode() {
    use recording::{GeometryObservation, Query, QueryObservation};
    use std::io::Write;
    use std::process::{Command, Stdio};

    let now = Instant::now();
    let first = sample(now);
    let mut buffer = Recording::with_limits(16384, 1).unwrap();
    buffer.begin_at(first.generation, now).unwrap();
    buffer.append(&first).unwrap();
    let mut queries = Vec::new();
    let mut geometry = Vec::new();
    let mut record = |key: Query, args, value| {
        let query = key as u16;
        queries.push(QueryObservation {
            object: first.local, update: first.update, captured: now, query,
            value_type: recording::query_value_type(query).unwrap(), args, value,
        });
    };
    for (module, key, group, part, radius, scale) in [
        (0u8, Query::ShieldActive, 0, 0, 1f32, 6.1432),
        (1, Query::ReflectorActive, 3, 0, 10., 1.),
        (2, Query::AbsorberActive, 0, 0, 14., 1.),
        (3, Query::SearchActive, 0, 2, 3., 1.),
    ] {
        let mut detail = |kind, values: &[f32]| {
            let mut floats = [0.; 11];
            floats[..values.len()].copy_from_slice(values);
            geometry.push(GeometryObservation {
                object: first.local, update: first.update, captured: now,
                kind, availability: 1, args: [group, part], node: 0, floats, ints: [0; 4],
            });
        };
        if module == 3 {
            record(Query::CollisionLayout, [3, 6, 0x4c0310, 0x4c0400, 0xf94553533437460e],
                0x328 | 96 << 10 | 48 << 20 | 16 << 30 | 32 << 40);
            record(key, [part, 0, 0, 0, 0], 1);
            record(Query::SearchRadius, [part, 0, 0, 0, 0], radius.to_bits().into());
            detail(11, &[0., 7., 8., 0., 0., 0., radius]);
            detail(12, &[15., 31., 0., 15., 31., 0., radius]);
        } else {
            record(Query::CollisionLayout, [module.into(), 6, 0x4c6a80, 0x51e460, 0x3de6d7a25de0d813],
                0x18 | 52 << 10);
            record(key, [group, part, 0, 0, 0], 1);
            detail(16 + module, &[0., 6., 0., 0., 6., 0., radius]);
            detail(8 + module, &[4., 6., 0., 4., 6., 0., radius, scale, scale, scale]);
            detail(13 + module, &[0., 0., -scale, 0., scale, 0., scale, 0., 0.]);
        }
    }
    buffer.attach_details(first.generation, first.update, &queries, &[], recording::Coverage::default(),
        &geometry, recording::GeometryCoverage::default()).unwrap();
    buffer.finish(EndReason::Ended).unwrap();
    let script = r#"
import sys
sys.path.insert(0, sys.argv[1])
from workbench_battle import decode
result = decode(sys.stdin.buffer.read())
slots = result['summary']['native_state_validation']['collision_slots']
assert len(slots) == 4 and all(s['active'] == s['matched'] == 1 for s in slots.values()), slots
assert len(result['records'][0]['geometry']) == 11
"#;
    let decoder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/workbench_app");
    let mut child = Command::new("python3").arg("-B").arg("-c").arg(script).arg(decoder)
        .stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn every_query_schema_entry_round_trips_through_the_portable_decoder() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let now = Instant::now();
    let first = sample(now);
    let mut buffer = Recording::with_limits(64 * 1024, 1).unwrap();
    buffer.begin_at(first.generation, now).unwrap();
    let weapon = sampling::ObjectSample { id: 0x10000001, kind: 1, ..Default::default() };
    let bomb = sampling::ObjectSample { id: 0x10000002, kind: 128, status: 1, ..Default::default() };
    buffer.append_with_objects(&first, &[weapon, bomb]).unwrap();
    use recording::Query;
    let queries: Vec<_> = (1..=u16::MAX).map_while(|query| {
        let value_type = recording::query_value_type(query)?;
        let (object, args) = if query == Query::MapperDecision as u16 {
            (u32::MAX, [0, 0, 1, u64::from(u32::MAX), 0])
        } else if query == Query::TransitionMask as u16 {
            (first.local, [sampling::FIRST_TERM as u64, 64, 0, 0, 0])
        } else if (Query::DefenseAttackMultiplier as u16..=Query::DefenseLifeMultiplier as u16).contains(&query) {
            (first.local, [1, 0, 0, 0, 0])
        } else if query == Query::ContactLatched as u16 {
            (first.local, [4, 0, 0, 0, 0])
        } else if (Query::WeaponInstanceFloat as u16..=Query::WeaponInstanceFlag as u16).contains(&query) {
            let key = [3, 0x1000000a, 0x20000006][usize::from(query - Query::WeaponInstanceFloat as u16)];
            (weapon.id, [key, weapon.kind as u64, 0, 0, 0])
        } else if (Query::WeaponStatusFloat as u16..=Query::WeaponStatusFlag as u16).contains(&query) {
            let key = [0x1000000, 0x11000000, 0x21000000][usize::from(query - Query::WeaponStatusFloat as u16)];
            (bomb.id, [key, bomb.kind as u64, bomb.status as u64, 0, 0])
        } else {
            (first.local, [0; 5])
        };
        let value = if query == Query::AttackCommandSource as u16 { u64::from(first.local) }
            else if query == Query::CollisionVolumeError as u16 { 1 }
            else if query == Query::SearchRadius as u16 { u64::from(4f32.to_bits()) } else { 0 };
        Some(recording::QueryObservation {
            object, update: first.update, captured: now, query, value_type, args, value,
        })
    }).collect();
    buffer.attach_observations(first.generation, first.update, &queries, &[],
        recording::Coverage { scope: 1, ..Default::default() }).unwrap();
    buffer.finish(EndReason::Ended).unwrap();
    let script = r#"
import sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]) / 'tools/workbench_app'))
from workbench_battle import QUERY_SCHEMA, decode
queries = decode(sys.stdin.buffer.read())['records'][0]['queries']
assert [q['query'] for q in queries] == list(QUERY_SCHEMA)
decision, = [q for q in queries if q['name'] == 'mapper_decision']
assert decision['source'] == 'assistance' and not decision['flags']['sampled']
assert decision['owner'] is None and decision['arguments']['npad'] == 1
assert [q['field_names'] for q in queries if 'weapon' in q] == [['speed'], ['bound_count'], ['touch'], ['speed_y'], ['move_frame'], ['reflect']]
assert queries[1]['arguments'] == {'motion_hash': '0', 'alternate': False}
assert queries[17]['arguments'] == {'origin_x': 0., 'origin_y': 0., 'displacement_x': 0., 'displacement_y': 0., 'passable': False}
assert queries[20]['value'] == 0 and queries[28]['value'] == '0'
assert queries[41]['name'] == 'effective_button_on' and queries[49]['name'] == 'attack_status_contact_mask'
"#;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new("python3").arg("-B").arg("-c").arg(script).arg(root)
        .stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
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
    let bytes = recording.as_bytes();
    assert_eq!(&bytes[..8], b"KBRYREC\0");
    assert_eq!(u16_at(bytes, 8), 9);
    assert_eq!(u16_at(bytes, 10), HEADER_LEN as u16);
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
    let record_len = 41 + 4 + 74;
    let limit = HEADER_LEN + record_len;
    let mut recording = Recording::with_limits(limit, 10).unwrap();
    let capacity = recording.allocated_capacity();
    recording.begin_at(first.generation, first.captured).unwrap();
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
    recording.begin_at(first.generation, first.captured).unwrap();
    recording.append(&first).unwrap();
    recording.finish(EndReason::Ended).unwrap();
    assert_eq!(recording.allocated_capacity(), capacity);
    assert_eq!(recording.metrics().records, 1);
    assert_eq!(recording.finish_reason(), Some(EndReason::Ended));
}

#[test]
fn record_count_limit_is_independent_of_byte_limit() {
    let mut first = sample(Instant::now());
    let mut recording = Recording::with_limits(4096, 1).unwrap();
    recording.begin_at(first.generation, first.captured).unwrap();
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
    let bytes = recording.as_bytes();
    let record = &bytes[HEADER_LEN..];
    assert_eq!(record[32], 0); // Neither stage nor input metadata.
    assert_eq!(u16_at(record, 33), (1 << 2) | (1 << 9));
    assert_eq!(u16_at(record, 35), 1 << 2);
    assert_eq!(u32_at(record, 41), 71);
    assert_eq!(u32_at(record, 45), 88);
    assert_eq!(u16_at(record, 49 + 72), 0); // All fighter optionals absent.
    assert_eq!(u32_at(record, 0) as usize, 41 + 8 + 74);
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
    let record = &recording.as_bytes()[HEADER_LEN..];
    assert_eq!(record[32], 3);
    assert_eq!(u32_at(record, 41) as i32, -9);
    let fighter = &record[49..];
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
fn input_controller_bytes_preserve_presence_order_and_float_bits() {
    let state = recording::ControllerState {
        buttons: u64::MAX,
        sticks: [-0.0, f32::from_bits(0x7fc01234), f32::INFINITY, -1.25],
        triggers: [f32::NEG_INFINITY, f32::from_bits(1)],
    };
    for (physical, mapped) in [(None, None), (Some(state), None), (None, Some(state)), (Some(state), Some(state))] {
        let first = sample(Instant::now());
        let input = recording::InputMetadata { controller_id: 4, physical, mapped };
        let mut recording = Recording::new(4096).unwrap();
        recording.begin(&first).unwrap();
        recording.append_with_input(&first, Some(&input)).unwrap();
        recording.finish(EndReason::Ended).unwrap();
        let mut expected = 4u32.to_le_bytes().to_vec();
        expected.push(u8::from(physical.is_some()) | (u8::from(mapped.is_some()) << 1));
        for state in [physical, mapped].into_iter().flatten() {
            expected.extend_from_slice(&state.buttons.to_le_bytes());
            for bits in [0x80000000u32, 0x7fc01234, 0x7f800000, (-1.25f32).to_bits(), 0xff800000, 1] {
                expected.extend_from_slice(&bits.to_le_bytes());
            }
        }
        let record = &recording.as_bytes()[HEADER_LEN..];
        assert_eq!(&record[41 + 4 + 74..], expected);
        assert_eq!(u32_at(record, 0) as usize, record.len());
    }
}

#[test]
fn battle_context_preserves_attack_slots_links_and_stage_contact() {
    for targets in [
        [None, None],
        [Some(88), None],
        [None, Some(99)],
        [Some(88), Some(99)],
    ] {
        let mut first = sample(Instant::now());
        first.fighters[2].as_mut().unwrap().additional.battle = Some(sampling::BattleContext {
            entry_id: 3,
            position_z: -2.5,
            scale: 1.25,
            motion_end: 45.5,
            cancel_enabled: true,
            passable_ground: false,
            infliction_hit: true,
            active_attacks: 0x8001,
            capture_targets: targets,
            dead_area: 4,
        });
        let mut recording = Recording::new(4096).unwrap();
        recording.begin(&first).unwrap();
        recording.append(&first).unwrap();
        recording.finish(EndReason::Ended).unwrap();
        let record = &recording.as_bytes()[HEADER_LEN..];
        let fighter = &record[45..];
        assert_eq!(u16_at(fighter, 72), 0x80);
        let context = &fighter[74..];
        assert_eq!(u32_at(context, 0), 3);
        for (offset, value) in [(4, -2.5_f32), (8, 1.25), (12, 45.5)] {
            assert_eq!(u32_at(context, offset), value.to_bits());
        }
        assert_eq!(context[16], 5);
        assert_eq!(u16_at(context, 17), 0x8001);
        assert_eq!(
            context[19],
            u8::from(targets[0].is_some()) | (u8::from(targets[1].is_some()) << 1)
        );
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
        position: [12.0, 30.0],
        normal: [-1.0, 0.0],
        material: 77,
    });
    let object = sampling::ObjectSample {
        id: 0x10000001,
        kind: 19,
        owner: 71,
        status: 4,
        position: [1.0, 2.0, 3.0],
        velocity: [-4.0, 5.0],
        active_attacks: 3,
    };
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append_with_objects(&first, &[object]).unwrap();
    recording.finish(EndReason::Ended).unwrap();
    let record = &recording.as_bytes()[HEADER_LEN..];
    assert_eq!(record[32], 4);
    let fighter = &record[45..];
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
    let mut bounded = Recording::new(recording.as_bytes().len() - 1).unwrap();
    bounded.begin(&first).unwrap();
    assert_eq!(
        bounded.append_with_objects(&first, &[object]).unwrap(),
        AppendOutcome::Truncated
    );
    assert_eq!(bounded.as_bytes().len(), HEADER_LEN);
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
    assert_eq!(recording.as_bytes().len(), HEADER_LEN);
    assert_eq!(recording.metrics().records, 0);
}

#[test]
fn generation_and_backwards_callbacks_are_rejected_without_partial_records() {
    let mut first = sample(Instant::now());
    let mut recording = Recording::new(4096).unwrap();
    recording.begin(&first).unwrap();
    recording.append(&first).unwrap();
    let length = recording.as_bytes().len();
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
    assert_eq!(recording.as_bytes().len(), length);
    assert_eq!(recording.metrics().records, 1);
}

#[test]
fn v4_extensions_preserve_typed_values_controller_provenance_and_atomic_limits() {
    use recording::{ControllerObservation, ControllerState, Coverage, QueryObservation};
    let now = Instant::now();
    let sample = MatchSample {
        fighters: [None; CAPACITY],
        roster_ids: [None; CAPACITY],
        ..sample(now)
    };
    let query = QueryObservation {
        object: 99,
        update: sample.update,
        captured: now,
        query: 4,
        value_type: 4,
        args: [u64::MAX, 42, 0, 0, 0],
        value: (-3.25f32).to_bits() as u64,
    };
    let controller = ControllerObservation {
        detached: false, mapped_captured: None,
        index: 3,
        object: sample.local,
        update: sample.update,
        captured: now,
        current: true,
        physical: Some(ControllerState {
            buttons: u64::MAX,
            sticks: [1., 2., 3., 4.],
            triggers: [0.5, 1.],
        }),
        mapped: Some(ControllerState {
            buttons: 7,
            sticks: [-127., 0., 63., 0.],
            triggers: [0.; 2],
        }),
    };
    let mut recording = Recording::with_limits(2048, 10).unwrap();
    recording.begin_at(sample.generation, now).unwrap();
    recording.append(&sample).unwrap();
    let capacity = recording.allocated_capacity();
    recording
        .attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[controller],
            Coverage {
                scope: 3,
                query_dropped: 2,
                controller_dropped: 1,
                unavailable_queries: 4,
            },
        )
        .unwrap();
    assert_eq!(recording.allocated_capacity(), capacity);
    let packet = &recording.as_bytes()[HEADER_LEN..];
    assert_eq!(packet[32], 8);
    assert_eq!(u32_at(packet, 0) as usize, packet.len());
    assert_eq!(u32_at(packet, 41), 46 + 95 + 22 + 18 + 70 + 70);
    assert_eq!(u16_at(packet, 45), 7);
    assert_eq!(u32_at(packet, 47), 40);
    assert_eq!(u32_at(packet, 51), 99);
    assert_eq!(u64_at(packet, 55), 0);
    assert_eq!(u16_at(packet, 63), 4);
    assert_eq!(&packet[65..67], &[4, 1]);
    assert_eq!(u64_at(packet, 67), query.value);
    assert_eq!(u64_at(packet, 75), u64::MAX);
    assert_eq!(u64_at(packet, 83), 42);
    assert_eq!(u16_at(packet, 91), 2);
    assert_eq!(u32_at(packet, 93), 89);
    assert_eq!(packet[121], 15);
    assert_eq!(u64_at(packet, 122), u64::MAX);
    assert_eq!(u64_at(packet, 154), 7);
    assert_eq!(u16_at(packet, 186), 3);
    assert_eq!(u32_at(packet, 192), 3);
    assert_eq!(u32_at(packet, 196), 2);
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::InvalidLimit)
    ));

    let mut limited = Recording::with_limits(HEADER_LEN + 41 + 4 + 22, 10).unwrap();
    limited.begin_at(sample.generation, now).unwrap();
    limited.append(&sample).unwrap();
    let before = limited.as_bytes()[HEADER_LEN..].to_vec();
    assert_eq!(
        limited
            .attach_observations(
                sample.generation,
                sample.update,
                &[query],
                &[],
                Coverage::default()
            )
            .unwrap(),
        AppendOutcome::Truncated
    );
    assert_eq!(&limited.as_bytes()[HEADER_LEN..], before);
    assert_eq!(limited.metrics().dropped_on_full, 1);
    assert!(matches!(
        Recording::with_limits(recording::MAX_PAYLOAD_LIMIT + 1, 1),
        Err(RecordingError::InvalidLimit)
    ));
}

#[test]
fn v4_rejects_bad_provenance_and_type_before_mutating_packet() {
    use recording::{Coverage, QueryObservation};
    let now = Instant::now();
    let sample = sample(now);
    let mut recording = Recording::with_limits(2048, 10).unwrap();
    recording.begin_at(sample.generation, now).unwrap();
    recording.append(&sample).unwrap();
    let mut query = QueryObservation {
        object: 71,
        update: sample.update + 1,
        captured: now,
        query: 5,
        value_type: 1,
        args: [0; 5],
        value: 1,
    };
    let original = recording.as_bytes().to_vec();
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::UpdateOutOfOrder)
    ));
    query.update = sample.update;
    query.captured = now - Duration::from_micros(1);
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::TimestampOutOfOrder)
    ));
    query.captured = Instant::now() + Duration::from_secs(1);
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::TimestampOutOfOrder)
    ));
    query.captured = now;
    query.value = 2;
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::InvalidObservation)
    ));
    query.value = 1;
    query.value_type = 3;
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::InvalidObservation)
    ));
    assert_eq!(recording.as_bytes(), original);
}

#[test]
fn v4_rejects_nonfinite_channels_and_preserves_omissions_after_truncation() {
    use recording::{ControllerObservation, ControllerState, Coverage, QueryObservation};
    // The valid query below is 13 µs after this sample, even on a fast host.
    let now = Instant::now() - Duration::from_micros(13);
    let sample = sample(now);
    let mut recording = Recording::with_limits(2048, 10).unwrap();
    recording.begin_at(sample.generation, now).unwrap();
    recording.append(&sample).unwrap();
    let mut query = QueryObservation {
        object: 71,
        update: sample.update,
        captured: now,
        query: 4,
        value_type: 4,
        args: [0; 5],
        value: f32::NAN.to_bits() as u64,
    };
    let mut controller = ControllerObservation {
        detached: false, mapped_captured: None,
        index: 8,
        object: 71,
        update: sample.update,
        captured: now,
        current: false,
        physical: None,
        mapped: None,
    };
    let original = recording.as_bytes().to_vec();
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        query.value = value.to_bits() as u64;
        assert!(matches!(
            recording.attach_observations(
                sample.generation,
                sample.update,
                &[query],
                &[],
                Coverage::default()
            ),
            Err(RecordingError::InvalidObservation)
        ));
    }
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[],
            &[controller],
            Coverage::default()
        ),
        Err(RecordingError::InvalidObservation)
    ));
    controller.index = 0;
    controller.mapped = Some(ControllerState {
        triggers: [f32::INFINITY, 0.0],
        ..Default::default()
    });
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[],
            &[controller],
            Coverage::default()
        ),
        Err(RecordingError::InvalidObservation)
    ));
    assert!(matches!(
        recording.attach_observations(
            sample.generation,
            sample.update,
            &[],
            &[],
            Coverage {
                scope: 8,
                ..Default::default()
            }
        ),
        Err(RecordingError::InvalidObservation)
    ));
    assert_eq!(recording.as_bytes(), original);
    query.value = 1f32.to_bits() as u64;
    query.captured += Duration::from_micros(13);
    recording
        .attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default(),
        )
        .unwrap();
    recording.finish(EndReason::Truncated).unwrap();
    assert_eq!(u64_at(recording.as_bytes(), 96), 13);
    recording.note_observation_omissions(
        70_000,
        2,
        Coverage {
            query_dropped: 3,
            controller_dropped: 4,
            unavailable_queries: 5,
            ..Default::default()
        },
    );
    assert_eq!(u16_at(recording.as_bytes(), 122), u16::MAX);
    assert_eq!(u16_at(recording.as_bytes(), 124), 6);
    assert_eq!(u16_at(recording.as_bytes(), 126), 5);
    assert_eq!(recording.as_bytes()[13] & 32, 32);
}

#[test]
fn v5_loss_ranges_are_optional_and_can_precede_observations() {
    use recording::{Coverage, LossObservation, LossReason};
    let now = Instant::now();
    let sample = MatchSample {
        fighters: [None; CAPACITY],
        roster_ids: [None; CAPACITY],
        ..sample(now)
    };
    let mut buffer = Recording::with_limits(2048, 10).unwrap();
    buffer.begin_at(sample.generation, now).unwrap();
    buffer.append(&sample).unwrap();
    let capacity = buffer.allocated_capacity();
    buffer.note_loss(LossObservation {
        reason: LossReason::Invalid,
        domain: 1,
        count: 1,
        generation: Some(sample.generation),
        updates: Some((23, 23)),
        captured: Some((now, now)),
        queries: 0,
        controllers: 0,
        lower_bound: false,
    });
    buffer
        .attach_observations(
            sample.generation,
            sample.update,
            &[],
            &[],
            Coverage::default(),
        )
        .unwrap();
    let packet = &buffer.as_bytes()[HEADER_LEN..];
    assert_eq!(u32_at(packet, 41) as usize, packet.len() - 45);
    assert_eq!(u16_at(packet, 45), 4);
    assert_eq!(u32_at(packet, 47), 64);
    assert_eq!(&packet[51..53], &[2, 1]);
    assert_eq!(u16_at(packet, 53), 7);
    assert_eq!(u64_at(packet, 67), sample.generation);
    assert_eq!(u64_at(packet, 75), 23);
    assert_eq!(u64_at(packet, 91), 0);
    assert_eq!(u16_at(packet, 115), 3);
    assert_eq!(u16_at(packet, 137), 6);
    assert_eq!(u16_at(packet, 155), 4);
    assert_eq!(packet[161], 6);
    assert_eq!(u16_at(packet, 163), 1);
    assert_eq!(u64_at(packet, 169), 0);
    assert_eq!(buffer.allocated_capacity(), capacity);
}

#[test]
fn v5_exhaustion_retains_header_reason_without_appending_or_inventing_times() {
    use recording::{Coverage, LossReason};
    let now = Instant::now();
    let sample = MatchSample {
        fighters: [None; CAPACITY],
        roster_ids: [None; CAPACITY],
        ..sample(now)
    };
    let mut buffer = Recording::with_limits(HEADER_LEN + 41, 10).unwrap();
    buffer.begin_at(sample.generation, now).unwrap();
    buffer.append(&sample).unwrap();
    let packet = buffer.as_bytes()[HEADER_LEN..].to_vec();
    buffer.finish(EndReason::Truncated).unwrap();
    buffer.note_omissions(1);
    buffer.note_full_drop();
    buffer.sample_loss(&sample, LossReason::BufferExhaustion, (23, 23), true);
    buffer.note_coverage_loss(
        sample.generation,
        Coverage {
            query_dropped: 3,
            ..Default::default()
        },
    );
    assert_eq!(&buffer.as_bytes()[HEADER_LEN..], packet);
    assert_eq!(buffer.as_bytes()[15] & 0b00111000, 0b00111000);
    assert_eq!(buffer.as_bytes()[121], 1 | 2 | 8);
    assert_ne!(buffer.as_bytes()[13] & 64, 0);
    assert_eq!(u64_at(buffer.as_bytes(), 96), 0);
    assert_eq!(buffer.metrics().omitted_callbacks, 1);
}

#[test]
fn v5_loss_detail_limit_keeps_counter_fallback_and_stale_auxiliary_is_rejected() {
    use recording::{Coverage, LossReason, QueryObservation};
    let now = Instant::now();
    let sample = MatchSample {
        fighters: [None; CAPACITY],
        roster_ids: [None; CAPACITY],
        ..sample(now)
    };
    let mut buffer = Recording::with_limits(8192, 10).unwrap();
    buffer.begin_at(sample.generation, now).unwrap();
    buffer.append(&sample).unwrap();
    for _ in 0..64 {
        buffer.sample_loss(&sample, LossReason::Invalid, (23, 23), true);
    }
    let length = buffer.as_bytes().len();
    buffer.note_omissions(1);
    buffer.sample_loss(&sample, LossReason::Invalid, (23, 23), true);
    assert_eq!(buffer.as_bytes().len(), length);
    assert_ne!(buffer.as_bytes()[13] & 64, 0);
    let query = QueryObservation {
        object: 1,
        update: sample.update,
        captured: now - sampling::FRESHNESS - Duration::from_millis(1),
        query: 38,
        value_type: 4,
        args: [0; 5],
        value: 0,
    };
    assert!(matches!(
        buffer.attach_observations(
            sample.generation,
            sample.update,
            &[query],
            &[],
            Coverage::default()
        ),
        Err(RecordingError::StaleSample)
    ));
    assert_eq!(buffer.as_bytes().len(), length);
}

#[test]
fn geometry_details_are_bounded_provenanced_and_atomically_encoded() {
    use recording::{GeometryCoverage, GeometryObservation, Coverage};
    let now = Instant::now();
    let sample = sample(now);
    let mut buffer = Recording::with_limits(4096, 10).unwrap();
    buffer.begin_at(sample.generation, now).unwrap();
    buffer.append(&sample).unwrap();
    let mut detail = GeometryObservation { object: 71, update: sample.update, captured: now,
        kind: 3, availability: 1, args: [0; 2], node: 0,
        floats: [0.; 11], ints: [0; 4] };
    let before = buffer.as_bytes().to_vec();
    detail.floats[0] = f32::NAN;
    assert!(matches!(buffer.attach_details(sample.generation, sample.update, &[], &[], Coverage::default(),
        &[detail], GeometryCoverage::default()), Err(RecordingError::InvalidObservation)));
    detail.floats[0] = 0.; detail.kind = 4; detail.ints[0] = 2;
    assert!(matches!(buffer.attach_details(sample.generation, sample.update, &[], &[], Coverage::default(),
        &[detail], GeometryCoverage::default()), Err(RecordingError::InvalidObservation)));
    detail.kind = 5; detail.ints[0] = 4;
    assert!(matches!(buffer.attach_details(sample.generation, sample.update, &[], &[], Coverage::default(),
        &[detail], GeometryCoverage::default()), Err(RecordingError::InvalidObservation)));
    detail.kind = 3; detail.ints[0] = 0;
    detail.floats[0] = 1.; detail.update += 1;
    assert!(matches!(buffer.attach_details(sample.generation, sample.update, &[], &[], Coverage::default(),
        &[detail], GeometryCoverage::default()), Err(RecordingError::UpdateOutOfOrder)));
    assert_eq!(buffer.as_bytes(), before);
    detail.update = sample.update;
    buffer.attach_details(sample.generation, sample.update, &[], &[], Coverage::default(),
        &[detail], GeometryCoverage { dropped: 2, deduplicated: 3, unavailable: 0 }).unwrap();
    let packet = &buffer.as_bytes()[HEADER_LEN..];
    let detail_offset = before.len() - HEADER_LEN + 4 + 22;
    assert_eq!(u16_at(packet, detail_offset), 5);
    assert_eq!(u32_at(packet, detail_offset + 2), 112);
    assert_eq!(u32_at(packet, detail_offset + 6), 71);
    assert_eq!(u16_at(packet, detail_offset + 118), 6);
    assert_eq!(u32_at(packet, detail_offset + 124), 2);
}

#[test]
fn workbench_accepts_loss_only_record_when_enrichment_was_skipped() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let now = Instant::now();
    let first = sample(now);
    let mut buffer = Recording::with_limits(4096, 2).unwrap();
    buffer.begin_at(first.generation, now).unwrap();
    buffer.append(&first).unwrap();
    buffer.sample_loss(&first, recording::LossReason::Contention, (first.update, first.update), false);
    let second = MatchSample { update: first.update + 1, ..first };
    buffer.append(&second).unwrap();
    buffer.attach_observations(second.generation, second.update, &[], &[], Default::default()).unwrap();
    buffer.finish(EndReason::Ended).unwrap();
    let script = r#"
import sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]) / 'tools/workbench_app'))
from workbench_battle import decode
parsed = decode(sys.stdin.buffer.read())
first, second = parsed['records']
assert first['losses'][0]['reason'] == 1
assert first['capture_coverage'] is None and first['geometry_coverage'] is None
assert second['capture_coverage'] is not None
assert parsed['summary']['coverage']['capture_records'] == 1
"#;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new("python3").arg("-B").arg("-c").arg(script).arg(root)
        .stdin(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(buffer.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn effective_input_selectors_must_be_decodable_before_attachment() {
    let now = Instant::now();
    let first = sample(now);
    let mut buffer = Recording::with_limits(4096, 1).unwrap();
    buffer.begin_at(first.generation, now).unwrap();
    buffer.append(&first).unwrap();
    let original = buffer.as_bytes().to_vec();
    for (query, selector) in [(42, sampling::BUTTON_COUNT as u64), (43, 1), (44, 1), (45, 4)] {
        let invalid = recording::QueryObservation {
            object: first.local, update: first.update, captured: now, query,
            value_type: recording::query_value_type(query).unwrap(),
            args: [selector, 0, 0, 0, 0], value: 0,
        };
        assert!(matches!(buffer.attach_observations(first.generation, first.update,
            &[invalid], &[], Default::default()), Err(RecordingError::InvalidObservation)));
        assert_eq!(buffer.as_bytes(), original);
    }
}

#[test]
fn old_recording_intervals_are_rejected() {
    use kirby_assist_core::live_input::LiveConfig;
    for key in ["battle_log_detail_stride", "diagnostic_collision_stride"] {
        assert!(!LiveConfig::KEYS.contains(&key));
        assert!(LiveConfig::parse(&format!("{key} = 60")).is_err());
    }
}
