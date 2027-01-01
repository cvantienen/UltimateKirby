//! Compile the two shared modules without Skyline or any native adapter.
use kirby_assist_core::bridge::facts;
use kirby_assist_core::bridge::tech_types;
use facts::*;
use kirby_assist_core::{
    assistance::{
        autopilot_guard::{GuardClock, IncomingAssessment},
        survival::combat_assist::SdiContext,
    },
    bridge::{decode, encode, MAX_BYTES},
    live_input::LiveConfig,
    manual_controls::ManualContext,
    sequence_config::{Action, Sequence},
    shared::observations::gameplay::Opponent,
};

fn round_trip<T: serde::Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    let mut buf = [0; MAX_BYTES];
    let n = encode(value, &mut buf).unwrap();
    decode(&buf[..n]).unwrap()
}

#[test]
fn capture_options_preserve_slot_presence_without_transferring_recipes() {
    let mut config = LiveConfig::default();
    let mut seq = Sequence::default();
    seq.actions.fill(Action::Controller {
        buttons: 1,
        stick: [0.5, 0.],
        cstick: [0., 1.],
        frames: 2,
        reference: Default::default(),
        cstick_reference: Default::default(),
    });
    seq.len = seq.actions.len() as u8;
    config.assist.sequence_overrides.fill(Some(seq));
    let mut policy = ObservationPolicySnapshot::default();
    policy.analysis_settings.0.fill(Some(2.5));
    let needs = ObservationNeeds {
        find_trump_edge: false,
        observe_ledge: true,
        continue_ledge_response: false,
        literal_ledge_timeline: false,
        file_ledge_timeline: false,
        ground_ledge_timeline: false,
        observe_trump: false,
        observe_spacing: true,
        observe_guard: false,
        observe_counter: true,
        learn_counter: true,
    };
    let options = kirby_assist_core::bridge::api::CaptureOptions::from(&config);
    let (out, wants, snapshot) = round_trip(&(options, needs, policy));
    assert!(out.ledge.slots.into_iter().all(|slot| slot));
    config.assist.sequence_overrides[1] = None;
    let changed = kirby_assist_core::bridge::api::CaptureOptions::from(&config);
    assert!(changed.ledge.slots[0] && !changed.ledge.slots[1]);
    assert!(wants.observe_spacing && wants.observe_counter && wants.learn_counter);
    assert_eq!(snapshot.analysis_settings, policy.analysis_settings);
}

#[test]
fn copied_response_with_clocks_and_no_diagnostic_string() {
    let own = NativeObservationBasics::default();
    let facts = CapturedFacts {
        rule_observation: None,
        simple_readiness: [false; 3],
        ledge: LedgeFacts {
            observation: None,
            guard_ready: true,
            guard_threat: false,
            guard_assessment: IncomingAssessment::Clear,
            guard_context: Some(own.gameplay_context()),
        },
        combat: CombatFacts {
            strikes: [None; 8],
            targets: Default::default(),
            facing: 1.,
            recovery_frames: None,
            hit_now: None,
            outward: 1.,
        },
        posture: PostureFacts {
            target: Some(-1.),
            floor_safe: true,
        },
        manual_context: ManualContext {
            status: 0,
            situation: 0,
            motion: 1,
            frame: 4.,
            rate: 1.,
            stopped: false,
            facing: 1.,
        },
        combo_velocity_y: -2.,
        dodge_response_ready: false,
        spot_observation: None,
        damage: DamageFacts {
            sdi_context: SdiContext {
                object: 7,
                damage_stop: false,
                damage_percent: 25.,
                remaining: 0,
                input_delay: 0.,
                outward: -1.,
            },
            di_context: None,
            geometry: Some((7, u64::MAX, None)),
            safety: None,
            trajectory: None,
        },
        oos_context: None,
        spacing_observation: None,
    };
    let flags = AutomaticFlags {
        capture_link: true,
        scope: Default::default(),
        trip_kirby: false,
        trip_watch: false,
        fallback_grab_range: 10.,
    };
    let tech = TechObservation {
        assessment: tech_types::TechAssessment {
            status: 1,
            situation: 2,
            contact_in: Some(tech_types::TECH_INPUT_DELAY_FRAMES),
            remaining_stop: 3,

        },
        clatter_remaining: 0.,
        native_guard: true,
        reaction_remaining: None,
        clatter: false,
        tech: true,
        auto_tech_enabled: true,
    };
    let clocks = (
        [Some((7u32, -2i32)); 16],
        Some(Opponent {
            id: 4,
            ..Default::default()
        }),
        Some((
            4u32,
            GuardClock {
                status: -3,
                motion: u64::MAX,
                frame: 1.5,
                rate: 1.,
                stopped: true,
            },
        )),
    );
    let (_, flags, tech, facts, (statuses, opponent, guard)) =
        round_trip(&(own, flags, tech, facts, clocks));
    assert!(flags.capture_link);

    assert_eq!(tech.assessment.remaining_stop, 3);
    assert_eq!(facts.damage.geometry.unwrap().1, u64::MAX);
    assert_eq!(statuses, clocks.0);
    assert_eq!(opponent, clocks.1);
    assert_eq!(guard.unwrap().1.motion, u64::MAX);
}

#[test]
fn copied_roster_preserves_zero_ids_and_lifecycle_statuses_without_inventing_actors() {
    use game_reader_api::{Actor, Baseline};
    let mut frame = Baseline::default();
    frame.actors[0] = Actor { present: 1, pose_valid: 1, id: 0, status: 3, ..Actor::default() };
    frame.actors[4] = Actor { present: 1, id: 65536, status: 181, ..Actor::default() };
    let statuses = frame.statuses();
    assert_eq!(statuses[0], Some((0, 3)));
    assert_eq!(statuses[4], Some((65536, 181)));
    assert_eq!(statuses.iter().flatten().count(), 2);
}

#[test]
fn rejects_bad_versions_lengths_and_discriminants() {
    let mut bytes = [0; 8];
    let n = encode(&true, &mut bytes).unwrap();
    assert!(encode(&true, &mut bytes[..n - 1]).is_none());
    assert!(decode::<bool>(&bytes[..n - 1]).is_none());
    assert!(decode::<bool>(&bytes[..n + 1]).is_none());
    bytes[0] ^= 1;
    assert!(decode::<bool>(&bytes[..n]).is_none());
    bytes[0] ^= 1;
    bytes[n - 1] = 2;
    assert!(decode::<bool>(&bytes[..n]).is_none());
    let mut oversized = [0; MAX_BYTES + 16];
    assert!(encode(&&[0u8; MAX_BYTES][..], &mut oversized).is_none());
    assert!(decode::<bool>(&oversized).is_none());
}

#[test]
fn reader_order_survives_wrap_and_cannot_be_reset_by_a_fighter_swap() {
    use kirby_assist_core::bridge::api::SnapshotId;
    let last = SnapshotId { generation: u64::MAX, update: u64::MAX, local: 1 };
    assert!(!last.newer_than(last));
    assert!(!SnapshotId { local: 2, ..last }.newer_than(last));
    assert!(!SnapshotId { local: 2, update: last.update - 1, ..last }.newer_than(last));
    assert!(SnapshotId { local: 2, update: 0, ..last }.newer_than(last));
    let next = SnapshotId { generation: 0, update: 0, local: 1 };
    assert!(next.newer_than(last));
    assert!(!last.newer_than(next));
    assert!(!SnapshotId { update: 1 << 63, ..next }.newer_than(next));
}
