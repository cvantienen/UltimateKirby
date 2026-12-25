//! Rust/Python wire compatibility for independent telemetry frames.
#![allow(dead_code)]
#[path = "../src/game_reader/recording.rs"]
pub mod recording;
#[allow(dead_code)]
#[path = "../src/game_reader/sampling.rs"]
pub mod sampling;

use recording::{Details, encode};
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
        context: Default::default(), stage_id: None,
        roster_ids,
        fighters,
    }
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
    let mut recording = Vec::new();
    encode(&mut recording, &first, 123, false, &objects, Details {
            queries: &[recording::QueryObservation {
                object: 71,
                update: first.update,
                captured: now,
                query: 20,
                value_type: 4,
                args: [55, 0, 0, 0, 0],
                value: u64::from(3.5f32.to_bits()),
            }],
            controllers: &[recording::ControllerObservation {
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
            coverage: recording::Coverage {
                scope: 7,
                query_dropped: 2,
                controller_dropped: 0,
                unavailable_queries: 1,
            },
            geometry: &[recording::GeometryObservation { object: 71, update: first.update, captured: now,
                kind: 3, availability: 1, args: [0; 2], node: 0,
                floats: [1., 2., 3., 0., 0., 0., 0., 0., 0., 0., 0.], ints: [0; 4] },
              recording::GeometryObservation { object: 71, update: first.update, captured: now,
                kind: 4, availability: 1, args: [0; 2], node: 0x1234,
                floats: [0.; 11], ints: [1, 0, 0, 0] },
              recording::GeometryObservation { object: 71, update: first.update, captured: now,
                kind: 5, availability: 1, args: [0; 2], node: 0,
                floats: [0.; 11], ints: [2, 0, 0, 0] }],
            geometry_coverage: recording::GeometryCoverage { dropped: 2, deduplicated: 3, unavailable: 0 },
    }).unwrap();
    assert_eq!(recording[14], recording::FinishReason::Continued as u8);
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
assert len(parsed['records']) == 1
assert parsed['records'][0]['global_counter'] == 123 and parsed['records'][0]['counter_source'] == 'validated'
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
"#;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new("python3")
        .arg("-B")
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
        .write_all(&recording)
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
    let mut buffer = Vec::new();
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
    encode(&mut buffer, &first, 123, true, &[], Details {
        queries: &queries, geometry: &geometry, ..Default::default()
    }).unwrap();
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
    child.stdin.take().unwrap().write_all(&buffer).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn every_query_schema_entry_round_trips_through_the_portable_decoder() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let now = Instant::now();
    let first = sample(now);
    let mut buffer = Vec::new();
    let weapon = sampling::ObjectSample { id: 0x10000001, kind: 1, ..Default::default() };
    let bomb = sampling::ObjectSample { id: 0x10000002, kind: 128, status: 1, ..Default::default() };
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
    encode(&mut buffer, &first, 123, false, &[weapon, bomb], Details {
        queries: &queries, coverage: recording::Coverage { scope: 1, ..Default::default() }, ..Default::default()
    }).unwrap();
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
    child.stdin.take().unwrap().write_all(&buffer).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}


#[test]
fn consecutive_payloads_are_self_contained_and_account_for_saturated_omissions() {
    let mut bytes = Vec::new();
    let mut frame = sample(Instant::now());
    frame.roster_ids[4] = Some(81);
    frame.context.unresolved_entries = 2;
    let details = Details {
        coverage: recording::Coverage { scope: 5, query_dropped: 65537, controller_dropped: 4, unavailable_queries: 6 },
        ..Default::default()
    };
    encode(&mut bytes, &frame, u32::MAX, false, &[], details).unwrap();
    let quality = |bytes: &[u8], i: usize| u64::from_le_bytes(bytes[128+8*i..136+8*i].try_into().unwrap());
    assert_eq!(bytes[13] & 36, 36);
    assert_eq!(bytes[122..128], [255, 255, 4, 0, 6, 0]);
    assert_eq!([6, 8, 9, 11, 12, 13].map(|i| quality(&bytes, i)), [2, 1, 1, 65537, 4, 6]);
    let ptr = bytes.as_ptr();
    frame.generation += 1;
    frame.update = 1;
    frame.roster_ids[4] = None;
    frame.context.unresolved_entries = 0;
    encode(&mut bytes, &frame, 0, true, &[], Details::default()).unwrap();
    assert_eq!(bytes.as_ptr(), ptr);
    assert_eq!([6, 9, 11, 12, 13].map(|i| quality(&bytes, i)), [0; 5]);
    assert_eq!(bytes[13], 0);
    assert_eq!(u64::from_le_bytes(bytes[32..40].try_into().unwrap()), frame.generation);
    assert_eq!(u64::from_le_bytes(bytes[40..48].try_into().unwrap()), 1);
    assert_eq!(bytes[293..297], [0; 4]);
}

#[test]
fn stale_mismatched_and_cross_update_data_cannot_publish_partial_frames() {
    let mut bytes = Vec::new();
    let mut frame = sample(Instant::now());
    encode(&mut bytes, &frame, 7, true, &[], Details::default()).unwrap();
    let before = bytes.clone();
    let queries = [recording::QueryObservation {
        object: 71, update: frame.update + 1, captured: frame.captured, query: 20,
        value_type: 4, args: [0; 5], value: 0,
    }];
    assert!(encode(&mut bytes, &frame, 8, true, &[], Details { queries: &queries, ..Default::default() }).is_err());
    frame.roster_ids[2] = Some(72);
    assert!(encode(&mut bytes, &frame, 8, true, &[], Details::default()).is_err());
    frame.roster_ids[2] = Some(71);
    frame.captured -= Duration::from_secs(1);
    assert!(encode(&mut bytes, &frame, 8, true, &[], Details::default()).is_err());
    assert_eq!(bytes, before);
}

#[test]
fn detached_polls_precede_the_frame_without_claiming_its_counter() {
    let frame = sample(Instant::now());
    let poll = recording::ControllerObservation {
        detached: true, index: 2, object: 0, update: 0, current: false,
        captured: frame.captured - Duration::from_millis(12),
        mapped_captured: Some(frame.captured - Duration::from_millis(9)),
        physical: Some(recording::ControllerState { buttons: 11, ..Default::default() }),
        mapped: Some(recording::ControllerState { buttons: 7, ..Default::default() }),
    };
    let mut bytes = Vec::new();
    encode(&mut bytes, &frame, 21, true, &[], Details {
        controllers: &[poll], ..Default::default()
    }).unwrap();
    let word = |offset| u64::from_le_bytes(bytes[offset..offset+8].try_into().unwrap());
    assert_eq!(word(256 + 20), 12_000);
    assert_eq!(word(96), 12_000);
    let controller = bytes.len() - recording::wire::GEOMETRY_COVERAGE.encoded_len()
        - recording::wire::COVERAGE.encoded_len() - 72 - recording::wire::CONTROLLER.payload;
    assert_eq!(word(controller + 16), 0);
    assert_eq!(bytes[controller + 24] & 0xf0, 0x30);
    assert_eq!(word(controller + 25), 3_000);
    assert_eq!(word(controller + 33), 11);
    assert_eq!(word(controller + 65), 7);
}

#[test]
fn deferred_encoding_uses_capture_time_and_reserves_trailing_metadata() {
    let now = Instant::now() - Duration::from_secs(1);
    let frame = sample(now);
    let geometry = vec![recording::GeometryObservation {
        object: 71, update: frame.update, captured: now, kind: 3, availability: 1,
        args: [0; 2], node: 0, floats: [0.; 11], ints: [0; 4],
    }; 5000];
    let details = Details { geometry: &geometry, ..Default::default() };
    let mut bytes = Vec::new();
    assert!(encode(&mut bytes, &frame, 1, true, &[], details).is_err());
    let extra = [0xa5; 512];
    recording::encode_at(&mut bytes, &frame, 1, true, &[], details, now, &extra).unwrap();
    assert_eq!(u64::from_le_bytes(bytes[48..56].try_into().unwrap()), bytes.len() as u64);
    assert_eq!(u32::from_le_bytes(bytes[256..260].try_into().unwrap()) as usize, bytes.len() - 256);
    assert!(bytes.ends_with(&extra) && bytes.len() <= 524_288);
    let previous = bytes.clone();
    assert!(recording::encode_at(&mut bytes, &frame, 1, true, &[], details, now, &vec![0; 524_288]).is_err());
    assert_eq!(bytes, previous);
}

#[test]
fn oversized_geometry_preserves_complete_tlvs_and_reports_omissions() {
    let frame = sample(Instant::now());
    let geometry = vec![recording::GeometryObservation {
        object: 71, update: frame.update, captured: frame.captured, kind: 3, availability: 1,
        args: [0; 2], node: 0, floats: [0.; 11], ints: [0; 4],
    }; 5000];
    let mut bytes = Vec::new();
    encode(&mut bytes, &frame, 1, true, &[], Details { geometry: &geometry, ..Default::default() }).unwrap();
    let coverage = bytes.len() - recording::wire::GEOMETRY_COVERAGE.payload;
    let dropped = u32::from_le_bytes(bytes[coverage..coverage+4].try_into().unwrap()) as usize;
    assert!(dropped > 0 && dropped < geometry.len());
    assert!(bytes.len() <= 524_288);
    let mut full = Vec::new();
    encode(&mut full, &frame, 1, true, &[], Details {
        geometry: &geometry[..geometry.len() - dropped], ..Default::default()
    }).unwrap();
    assert_eq!(bytes.len(), full.len());
    assert_eq!(&bytes[..coverage], &full[..coverage]);
}
