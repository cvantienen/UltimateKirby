use kirby_assist_core::shared::observations::observation::Fact;
use kirby_assist_core::shared::observations::observation::Field;
use kirby_assist_core::shared::observations::observation::GroundSupportSnapshot;
use kirby_assist_core::shared::observations::observation::ObservationSnapshot;
use kirby_assist_core::shared::timing::motion_elapsed;
use kirby_assist_core::shared::timing::motion_progress;
use kirby_assist_core::shared::timing::AnimationClock;
use kirby_assist_core::shared::timing::AnimationSample;
use kirby_assist_core::shared::timing::MotionProgress;
use kirby_assist_core::shared::timing::MotionStamp;
use std::cell::Cell;

#[test]
fn shared_snapshot_freshness_rejects_future_and_expired_captures() {
    use kirby_assist_core::shared::observations::observation::{SnapshotId, SnapshotStamp, SNAPSHOT_LIFETIME};
    let captured = std::time::Instant::now();
    let stamp = SnapshotStamp { id: SnapshotId { generation: 1, update: 2, local: 3 }, captured };
    assert!(stamp.fresh_at(captured));
    assert!(stamp.fresh_at(captured + SNAPSHOT_LIFETIME));
    assert!(!stamp.fresh_at(captured + SNAPSHOT_LIFETIME + std::time::Duration::from_nanos(1)));
    assert!(!stamp.fresh_at(captured - std::time::Duration::from_nanos(1)));
}

#[test]
fn opponent_information_preserves_missing_evidence_and_refreshes_per_observation() {
    use kirby_assist_core::shared::observations::observation::{ObservationSnapshotSized, OpponentInformation};
    use kirby_assist_core::shared::observations::gameplay::OpponentPredictions;
    let snapshot = ObservationSnapshotSized::<1>::default();
    let missing = OpponentInformation::default();
    assert_eq!(snapshot.opponent(1, || missing), missing);
    assert_eq!(snapshot.opponent(1, || panic!("missing evidence must be cached")), missing);
    let known = OpponentInformation { vulnerability: Some(false),
        predictions: OpponentPredictions { actionable_in: Some(0.), ..Default::default() } };
    assert_eq!(snapshot.opponent(2, || known), known);
    assert_eq!(snapshot.opponent(2, || missing), missing, "overflow reads through");
    assert_eq!(snapshot.opponent(1, || known), missing, "overflow must not evict");
    let fresh = ObservationSnapshotSized::<1>::default();
    assert_eq!(fresh.opponent(1, || {
        fresh.read(1, Field::Status, || Fact::Int(0));
        known
    }), known, "nested scalar reads are safe");
}

#[test]
fn observation_setup_rejects_settings_or_controller_changes_before_publication() {
    use kirby_assist_core::shared::observations::observation::observation_inputs_current;

    let (sequence, tick) = (7, 42);
    assert!(observation_inputs_current(sequence, 7, tick, 42));
    assert!(!observation_inputs_current(sequence, 8, tick, 42));
    assert!(!observation_inputs_current(sequence, 7, tick, 43));
    assert!(!observation_inputs_current(sequence, 8, tick, 43));
}

#[test]
fn repeated_command_callbacks_without_a_roster_upgrade_setup_only_once() {
    use kirby_assist_core::shared::observations::observation::ObservationSetup;
    let mut setup = ObservationSetup::new();
    let mut evaluations = 0;
    let mut upgrades = 0;
    for tick in 0..100 {
        let mut evaluated = false;
        // Mapper followed by repeated command-category queries. There is no
        // roster at all while all candidate policies are idle/unactionable.
        for discover in std::iter::once(false).chain(std::iter::repeat(true).take(100)) {
            if !setup.needed(tick, evaluated, discover) {
                continue;
            }
            setup.complete(tick, discover);
            if evaluated {
                upgrades += 1;
            } else {
                evaluations += 1;
                evaluated = true;
            }
        }
    }
    assert_eq!(evaluations, 100);
    assert_eq!(upgrades, 100);
    setup.clear();
    assert!(
        setup.needed(99, true, true),
        "new actor/session must not reuse old discovery"
    );
    assert!(
        setup.needed(100, false, false),
        "new input updates always refresh native facts"
    );
}

#[test]
fn floor_queries_are_shared_only_for_identical_inputs_within_one_observation() {
    let calls = Cell::new(0);
    let cache = GroundSupportSnapshot::default();
    let query = || {
        calls.set(calls.get() + 1);
        [true, false]
    };
    assert_eq!(cache.read(1, [4.0, 0.0], 0.5, query), [true, false]);
    for _ in 0..12 {
        assert_eq!(cache.read(1, [4.0, 0.0], 0.5, query), [true, false]);
    }
    assert_eq!(calls.get(), 1);
    cache.read(1, [4.0, 1.0], 0.5, query);
    cache.read(1, [4.0, 1.0], 0.8, query);
    cache.read(2, [4.0, 1.0], 0.8, query);
    assert_eq!(calls.get(), 4);
    // Moving platforms/geometry are queried again on the next callback, even
    // when the fighter's pose is identical to the preceding observation.
    assert_eq!(
        GroundSupportSnapshot::default().read(2, [4.0, 1.0], 0.8, || [false; 2]),
        [false; 2]
    );
}

#[test]
fn observations_read_once_per_field_and_identity_then_refresh_next_callback() {
    let calls = Cell::new(0);
    let read = || {
        calls.set(calls.get() + 1);
        Fact::Int(calls.get())
    };
    let snapshot = ObservationSnapshot::default();
    for _ in 0..20 {
        assert_eq!(snapshot.read(1, Field::Status, read), Fact::Int(1));
    }
    assert_eq!(calls.get(), 1);
    assert_eq!(snapshot.read(2, Field::Status, read), Fact::Int(2));
    assert_eq!(snapshot.read(1, Field::Situation, read), Fact::Int(3));
    // A new observation does not inherit a fighter's stale status.
    assert_eq!(
        ObservationSnapshot::default().read(1, Field::Status, read),
        Fact::Int(4)
    );
    // Re-entrant reads cannot hold a RefCell borrow or deadlock a mutex.
    assert_eq!(
        snapshot.read(1, Field::Frame, || {
            assert_eq!(snapshot.read(1, Field::Status, read), Fact::Int(1));
            Fact::Float(5.0)
        }),
        Fact::Float(5.0)
    );
}

#[test]
fn overflow_reads_through_without_evicting_valid_facts_or_allocating_new_slots() {
    let snapshot = ObservationSnapshot::default();
    for id in 0..8 {
        snapshot.read(id, Field::Status, || Fact::Int(id as i32));
    }
    assert_eq!(
        snapshot.read(99, Field::Status, || Fact::Int(10)),
        Fact::Int(10)
    );
    assert_eq!(
        snapshot.read(99, Field::Status, || Fact::Int(11)),
        Fact::Int(11)
    );
    assert_eq!(
        snapshot.read(0, Field::Status, || panic!("cached fact was evicted")),
        Fact::Int(0)
    );
}

#[test]
fn shared_progress_matches_existing_valid_sequence_timing_without_added_frames() {
    for rate in [0.25, 0.5, 1.0, 1.5, 2.0] {
        for frames in [0.0, 0.5, 1.0, 2.0, 4.0] {
            let old = (7, 11, 10.0, rate);
            let current = (7, 11, 10.0 + frames * rate, 1.0);
            // Use the previous interval's rate, even if this sample changes it.
            assert_eq!(motion_elapsed(Some(old), current, 0.0), frames);
            assert_eq!(motion_elapsed(Some(old), (8, 12, 0.0, rate), 0.0), 1.0);
        }
    }
    assert_eq!(motion_elapsed(None, (0, 1, 0.0, 1.0), 0.0), 0.0);
    assert_eq!(motion_elapsed(None, (0, 1, 0.0, 1.0), 1.0), 1.0);
    let stamp = MotionStamp::new(0, 1, 10.0, 1.0);
    assert_eq!(
        motion_progress(Some(stamp), stamp),
        MotionProgress::Duplicate
    );
    assert_eq!(
        motion_progress(
            Some(stamp),
            MotionStamp {
                frame: 0.0,
                ..stamp
            }
        ),
        MotionProgress::Rewind
    );
    assert_eq!(
        motion_progress(
            Some(stamp),
            MotionStamp {
                rate: f32::NAN,
                ..stamp
            }
        ),
        MotionProgress::Invalid
    );
}

#[test]
fn shared_event_clock_preserves_mash_slide_turbo_ticks_and_auxiliary_progress() {
    let mut clock = AnimationClock::default();
    let sample = AnimationSample {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        kind: 1,
        frame: 8.0,
        auxiliary: 0.0,
    };
    let first = clock.observe(sample, false).unwrap();
    for _ in 0..20 {
        assert_eq!(clock.observe(sample, false), Some(first));
    }
    assert_eq!(
        clock.observe(
            AnimationSample {
                frame: 9.0,
                ..sample
            },
            true
        ),
        None
    );
    assert_eq!(
        clock.observe(
            AnimationSample {
                frame: 9.0,
                ..sample
            },
            false
        ),
        Some(first + 1)
    );
    let frozen = AnimationSample {
        frame: 9.0,
        auxiliary: 5.0,
        ..sample
    };
    assert_eq!(clock.observe(frozen, false), Some(first + 2));
    assert_eq!(
        clock.observe(
            AnimationSample {
                frame: 0.0,
                auxiliary: 5.0,
                ..sample
            },
            false
        ),
        Some(first + 3)
    );
}

#[test]
fn identity_cursor_and_kind_cache_remain_correct_when_interleaved_reentrant_and_recreated() {
    let s = ObservationSnapshot::default();
    for id in 0..8 {
        assert_eq!(
            s.read(id, Field::Kind, || Fact::Int(id as i32)),
            Fact::Int(id as i32)
        );
    }
    for id in [7, 0, 6, 1, 5, 2, 4, 3, 0, 7] {
        assert_eq!(
            s.read(id, Field::Kind, || panic!("kind read repeated")),
            Fact::Int(id as i32)
        );
    }
    assert_eq!(
        s.read(1, Field::X, || {
            assert_eq!(
                s.read(7, Field::Kind, || panic!("reentrant cache miss")),
                Fact::Int(7)
            );
            Fact::Float(12.5)
        }),
        Fact::Float(12.5)
    );
    assert_eq!(
        s.read(1, Field::X, || panic!("outer slot overwritten")),
        Fact::Float(12.5)
    );
    assert_eq!(s.read(99, Field::Kind, || Fact::Int(10)), Fact::Int(10));
    assert_eq!(s.read(99, Field::Kind, || Fact::Int(11)), Fact::Int(11));
    assert_eq!(
        ObservationSnapshot::default().read(1, Field::Kind, || Fact::Int(55)),
        Fact::Int(55)
    );
}

#[test]
fn roster_reads_once_per_observation_including_unavailable_and_refreshes_next_time() {
    use kirby_assist_core::shared::observations::observation::RosterSnapshot;
    let calls = Cell::new(0);
    for roster in [
        None,
        Some([Some(1), Some(9), None, None, None, None, None, None]),
    ] {
        let snapshot = RosterSnapshot::default();
        for _ in 0..12 {
            assert_eq!(
                snapshot.read(|| {
                    calls.set(calls.get() + 1);
                    roster
                }),
                roster
            );
        }
    }
    assert_eq!(calls.get(), 2);
    let changed = Some([Some(3); 8]);
    assert_eq!(RosterSnapshot::default().read(|| changed), changed);
}

#[test]
fn copied_native_pose_combines_only_explicit_configuration_without_inventing_readiness() {
    use kirby_assist_core::shared::observations::gameplay::NativeFighterPose;
    let native = NativeFighterPose {
        status: 42, situation: 1, stopped: true, motion_frame: 3.5,
        motion_kind: 99, motion_rate: 0.5, shield_stun_frames: Some(7),
    };
    let context = native.gameplay_context(2.);
    assert_eq!((context.status, context.situation, context.stopped), (42, 1, true));
    assert_eq!((context.motion_kind, context.motion_frame, context.motion_rate), (99, 3.5, 0.5));
    assert_eq!(context.shield_stun_frames, Some(7));
    assert_eq!(context.sequence_input_delay, 2.);
    assert!(!context.can_act && !context.can_control && !context.can_tilt && !context.can_air_attack);
}

#[test]
fn derived_attack_radius_scales_native_size_without_changing_world_endpoints() {
    use kirby_assist_core::shared::observations::NativeAttackWorldFacts;
    let facts = NativeAttackWorldFacts {
        start: [1., 2., 3.], end: [4., 5., 6.], unscaled_radius: 2., scale: 1.5, velocity: [0.5, -1.],
    };
    let hitbox = facts.derived_hitbox().unwrap();
    assert_eq!(hitbox.radius, 3.);
    assert_eq!((hitbox.start, hitbox.end, hitbox.velocity), (facts.start, facts.end, facts.velocity));
    assert!(NativeAttackWorldFacts { scale: 0., ..facts }.derived_hitbox().is_none());
    assert!(NativeAttackWorldFacts { unscaled_radius: -2., scale: -1.5, ..facts }.derived_hitbox().is_none());
    for scale in [-1., f32::NAN, f32::INFINITY, 10.01] {
        assert!(NativeAttackWorldFacts { scale, ..facts }.derived_hitbox().is_none());
    }
    for velocity in [[f32::NAN, 0.], [0., f32::INFINITY]] {
        assert!(NativeAttackWorldFacts { velocity, ..facts }.derived_hitbox().is_none());
    }
    assert!(NativeAttackWorldFacts { unscaled_radius: 101., scale: 1., ..facts }.derived_hitbox().is_none());
}

#[test]
fn opponent_predictions_do_not_replace_copied_identity_position_or_velocity() {
    use kirby_assist_core::shared::observations::gameplay::{Opponent, OpponentPredictions};
    let native = Opponent { id: 7, status: 42, position: [1., 2.], velocity: [3., 4.], ..Default::default() };
    let interpreted = native.with_predictions(OpponentPredictions {
        vulnerable_in: Some(3.), actionable_in: Some(5.), ..Default::default()
    });
    assert_eq!((interpreted.id, interpreted.status, interpreted.position, interpreted.velocity),
        (native.id, native.status, native.position, native.velocity));
    assert_eq!((interpreted.vulnerable_in, interpreted.actionable_in), (Some(3.), Some(5.)));
}

#[test]
fn punish_opportunity_preserves_contact_time_and_cancels_changed_events() {
    use kirby_assist_core::shared::observations::gameplay::{
        ContactConfidence, ContactEstimate, MotionTiming, Opponent, PunishOpportunity,
    };
    let enemy = Opponent {
        id: 7, status: 32, vulnerable_in: Some(2.), actionable_in: Some(8.),
        motion: Some(MotionTiming { kind: 99, frame: 4., rate: 1., remaining: Some(8.) }),
        ..Default::default()
    };
    let contact = ContactEstimate::new(6., ContactConfidence::Estimated).unwrap();
    let opportunity = PunishOpportunity::from_opponent(enemy, contact, 3.);
    assert!(opportunity.within_known_opening());
    assert_eq!(opportunity.contact.in_frames, 6.);
    let mut blocked = opportunity;
    blocked.ready = false;
    assert!(!blocked.within_known_opening());
    for changed in [Opponent { id: 8, ..enemy }, Opponent { status: 33, ..enemy },
        Opponent { motion: Some(MotionTiming { frame: 3., ..enemy.motion.unwrap() }), ..enemy }] {
        let mut cancelled = opportunity;
        cancelled.cancel_unless_current(changed, true);
        assert!(!cancelled.within_known_opening());
    }
    let mut cancelled = opportunity;
    cancelled.cancel_unless_current(enemy, false);
    assert!(!cancelled.within_known_opening());
    let mut invalid = opportunity;
    invalid.delivery_allowance = f32::NAN;
    assert!(!invalid.within_known_opening());
}

#[test]
fn recovery_opening_requires_both_deadlines_and_rejects_equal_or_unknown_end() {
    use kirby_assist_core::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    let contact = ContactEstimate::new(5., ContactConfidence::Estimated).unwrap();
    assert!(contact.within_known_opening(Some(5.), Some(6.)));
    for (first, last) in [(None, Some(6.)), (Some(0.), None), (Some(0.), Some(5.)),
        (Some(6.), Some(10.)), (Some(f32::NAN), Some(10.)), (Some(0.), Some(f32::INFINITY))] {
        assert!(!contact.within_known_opening(first, last));
    }
}

#[test]
fn earliest_observed_contact_survives_catalog_warnings_and_unrelated_misses() {
    use kirby_assist_core::policies::autopilot_guard::IncomingAssessment as A;
    let far = A::ObservedGeometry { source: Some(1), time: Some(5.), hit: true };
    let near = A::ObservedGeometry { source: Some(2), time: Some(2.), hit: true };
    let warning = A::WarningOnly { source: Some(3), requires_guard: true };
    let miss = A::ObservedGeometry { source: Some(4), time: None, hit: false };
    for sequence in [[far, warning, near, miss], [warning, miss, near, far]] {
        let best = sequence.into_iter().fold(A::Clear, A::merge);
        assert_eq!(best, near);
        assert_eq!(best.contact().unwrap().in_frames, 2.);
    }
    assert_eq!(miss.merge(warning), warning);
}

#[test]
fn shared_projectiles_cache_unknowns_and_separate_attack_generations() {
    use kirby_assist_core::shared::observations::projectiles::*;
    let snapshot = ProjectileSnapshot::<1>::default();
    let key = ProjectileKey { id: 0x10000001, generation: 1 };
    assert_eq!(snapshot.read(key, || None), None);
    assert_eq!(snapshot.read(key, || panic!("unknown is cached")), None);
    let next = ProjectileKey { generation: 2, ..key };
    let value = ProjectileInformation {
        key: next, kind: 0, status: 0, team: 2, stopped: false,
        position: [1., 2.], velocity: [3., 4.],
    };
    assert_eq!(snapshot.read(next, || Some(value)), Some(value));
    assert_eq!(snapshot.read(next, || None), None, "overflow reads through");
    assert!(value.hostile_to(1));
    assert!(!value.hostile_to(u64::MAX));
    assert!(!ProjectileInformation { team: u64::MAX, ..value }.hostile_to(1));
    assert!(value.projectile());
    let fresh = ProjectileSnapshot::<1>::default();
    assert_eq!(fresh.read(next, || Some(ProjectileInformation {
        velocity: [f32::NAN, 0.], ..value
    })), None);
    assert_eq!(fresh.read(next, || panic!("invalid evidence is cached")), None);
    let fresh = ProjectileSnapshot::<1>::default();
    assert_eq!(fresh.read(key, || Some(value)), None, "wrong identity is unknown");
    let mut sources = [None; SOURCE_CAPACITY];
    sources[0] = Some(next);
    assert_eq!(fresh.sources(|| sources), sources);
    assert_eq!(fresh.sources(|| panic!("source scope shared")), sources);
}

#[test]
fn shared_projectile_tracker_is_bounded_and_keeps_generation_after_clear() {
    use kirby_assist_core::shared::observations::projectiles::*;
    let sources = Sources::new();
    sources.remember(1);
    assert!(sources.snapshot().iter().all(Option::is_none));
    for index in 0..SOURCE_CAPACITY as u32 + 1 { sources.remember(0x10000000 + index); }
    let full = sources.snapshot();
    assert_eq!(full.iter().flatten().count(), SOURCE_CAPACITY);
    let key = full.into_iter().flatten().next().unwrap();
    sources.remember(key.id);
    let renewed = sources.snapshot().into_iter().flatten().find(|value| value.id == key.id).unwrap();
    assert_ne!(renewed.generation, key.generation);
    sources.forget(key.id);
    assert!(!sources.snapshot().iter().flatten().any(|value| value.id == key.id));
    sources.clear();
    assert!(sources.snapshot().iter().all(Option::is_none));
    sources.remember(key.id);
    assert_ne!(sources.snapshot()[0].unwrap().generation, renewed.generation);
}

#[test]
fn progressing_opponent_clock_requires_observed_nonstop() {
    let snapshot = ObservationSnapshot::default();
    for (field, value) in [
        (Field::Status, Fact::Int(1)),
        (Field::Motion, Fact::Motion(1)),
        (Field::Frame, Fact::Float(2.)),
        (Field::Rate, Fact::Float(1.)),
    ] {
        snapshot.read(2, field, || value);
    }
    assert_eq!(snapshot.known_progress_clock_for(1, Some(2)), None);
    snapshot.read(2, Field::Stop, || Fact::Bool(false));
    assert!(snapshot.known_progress_clock_for(1, Some(2)).is_some());
    assert_eq!(snapshot.known_progress_clock_for(1, Some(3)), None);
}
