//! Typecheck the complete production observation/frame modules on the host.
//! Execute copied-ID snapshots and native adapters against local read-only stubs.
#![allow(dead_code, unexpected_cfgs, unused_imports)]
include!("support/native_observation_fixture.rs");
use kirby_assist_core::bridge::tech_types;
#[path = "../../kirby_assist/src/reader_client/adapters/tech.rs"]
mod tech;
use kirby_assist_core::assistance::autopilot_guard::{Envelope, IncomingAssessment};
use kirby_assist_core::assistance::survival::tech_input::{TechContext, TechInput};
use kirby_assist_core::shared::observations::projectile_geometry::{Body, BodyBounds};

fn measured_defender() -> Actor {
    let mut own = Actor::new(1);
    own.body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [6., 16., 3.] });
    own
}

fn guard_attack(reads: &frame::FrameReads, own: &mut Actor) -> bool {
    guard_assessment(reads, own).requires_guard()
}

fn guard_assessment(reads: &frame::FrameReads, own: &mut Actor) -> IncomingAssessment {
    unsafe {
        observations::incoming_fighter_assessment(
            reads, own.object(), 1, [0.; 2], [0.; 2], Envelope::default(),
        )
    }
}

fn grab_targets(reads: &frame::FrameReads, own: &mut Actor) -> kirby_assist_core::assistance::spot_dodge::GrabTargets {
    unsafe { observations::grab_targets(reads, own.object(), 1) }
}

mod scenario {
    use super::{game, native_abi::{Object, Vector2, Vector3}};
    pub unsafe fn motion_end_frame(_: *mut Object) -> f32 { 60. }
    pub unsafe fn cancel_frame(_: *mut Object, _: u64, _: bool) -> f32 { 45. }
    pub unsafe fn normal_hit_frame(_: *mut Object, _: u64, _: bool) -> f32 { 0. }
    pub unsafe fn cliff_position(_: *mut Object) -> Vector3 {
        Vector3 { x: 0., y: 0., z: 0. }
    }
    pub unsafe fn hit_status(object: *mut Object, _: i32) -> u64 {
        game::actor(object).whole_status as u64
    }
    pub unsafe fn ray_check(
        object: *mut Object,
        from: *const Vector2,
        delta: *const Vector2,
        passable: bool,
    ) -> u64 {
        if game::actor(object).narrow_platform {
            if !passable || (*delta).y >= 0. {
                return 0;
            }
            let t = (6. - (*from).y) / (*delta).y;
            let x = (*from).x + (*delta).x * t;
            return u64::from((0.0..=1.0).contains(&t) && (11.0..=12.0).contains(&x));
        }
        u64::from((*delta).y < 0. && (*from).y >= 0. && (*from).y + (*delta).y <= 0.)
    }
}

#[test]
fn spacing_ranks_by_position_independently_of_opponent_scale() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for scale in [0., f32::NAN, 20., 1.] {
        for near_first in [false, true] {
            let mut near = Actor::at(2, 3.);
            near.scale = scale;
            near.active = false;
            let mut far = Actor::at(3, 10.);
            far.active = false;
            set_sources(if near_first { [near, far] } else { [far, near] });
            let reads = source_reads();
            let target = spacing_target(&reads, &mut own).unwrap();
            assert_eq!(target.id, 2, "scale={scale}");
        }
    }
}

#[test]
fn grab_collector_retains_stopped_identity_and_requires_overlap_for_specials() {
    let _fixture = observation_test();
    use kirby_assist_core::assistance::spot_dodge::{contact, Context, SpotDodge};
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.status = kirby_assist_core::fighters::native_states::CATCH;
    own.body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [2., 6., 1.] });
    enemy.frame = 8.;
    enemy.position[0] = -5.;
    enemy.grab = Ok(Some(grabs::Grab {
        slot: 0, active: true, suppressed: false, bone: 1, target_status: 0,
        situation_mask: 1, geometry: Some(([1., 3., 0.], [1., 3., 0.], 1.)), source_collision: 0,
    }));
    set_sources([enemy]);
    let context = Context {
        object: 1, status: own.status, situation: own.situation, motion: 1, frame: 0.,
        rate: 1., stopped: false, can_spot_dodge: true, position: [0.; 2], velocity: [0.; 2],
    };
    let mut policy = SpotDodge::default();
    let reads = source_reads();
    let targets = grab_targets(&reads, &mut own);
    let observed = targets[0].expect("ordinary grab should be collected");
    let catalog = SEQUENCES.get_or_init(|| Mutex::new(SequenceLibrary::default()));
    let editing = catalog.lock().unwrap();
    let deferred = grab_targets(&reads, &mut own);
    drop(editing);
    assert_eq!(deferred[0].unwrap().forecast, observed.forecast);
    assert!(grab_targets(&reads, &mut own)[0].is_some());
    assert!(contact(context, observed).is_some());
    assert_ne!(policy.sample(true, context, targets).requested, 0);
    policy.mapped_dodge(0, 2);
    SOURCES.with_borrow_mut(|sources| sources[0].stopped = true);
    let reads = source_reads();
    let frozen = grab_targets(&reads, &mut own);
    let target = frozen[0].expect("stopped grabs retain identity");
    assert_eq!(target.rate, 0.);
    assert_eq!(target.forecast, observed.forecast);
    assert!(contact(context, target).is_some());
    assert_ne!(policy.sample(true, context, frozen).owned, 0);
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        sources[0].stopped = false;
        sources[0].status = status::SPECIAL_LW;
    });
    let reads = source_reads();
    let special = grab_targets(&reads, &mut own);
    assert_eq!(contact(context, special[0].unwrap()), Some(0.));
    assert_ne!(SpotDodge::default().sample(true, context, special).requested, 0);
    SOURCES.with_borrow_mut(|sources| {
        let enemy = &mut sources[0];
        enemy.grab.as_mut().unwrap().as_mut().unwrap().geometry = Some(([6., 3., 0.], [6., 3., 0.], 1.));
        enemy.velocity = [-3., 0.];
    });
    assert!(grab_targets(&source_reads(), &mut own).iter().all(Option::is_none));
}

#[test]
fn committed_follow_keeps_target_identity_without_a_running_hitstop_clock() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.stopped = true;
    enemy.velocity = [3., -2.];
    set_sources([enemy]);
    for watch_events in [false, true] {
        let (_, followed) = unsafe {
            observations::rule_targets(
                &source_reads(),
                own.object(),
                1,
                observations::RuleTargetQuery {
                    follow: Some(2),
                    watch_shield_punish: false,
                    watch_events,
                    sequence_follow: true,
                },
            )
        };
        let followed = followed.unwrap();
        assert_eq!(followed.id, 2);
        assert_eq!(followed.velocity, [0.; 2]);
        let motion = followed.motion.unwrap();
        assert_eq!(motion.rate, 0.);
        assert_eq!(motion.remaining, None);
        assert_eq!(followed.actionable_in, None);
    }
}

fn reaction_target(own: &mut Actor) -> kirby_assist_core::shared::observations::gameplay::ObservedOpponent {
    let query = observations::RuleTargetQuery {
        follow: None, watch_shield_punish: false, watch_events: true, sequence_follow: false,
    };
    let (targets, _) = unsafe { observations::rule_targets(&source_reads(), own.object(), 1, query) };
    targets.into_iter().flatten().next().unwrap()
}

#[test]
fn auto_react_observes_native_motion_and_recovery_on_the_first_poll() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.status = status::ESCAPE_F;
    enemy.motion = motion_hash("escape_f");
    enemy.dodge_clocks = [4, 10];
    enemy.position = [15., 0., 0.];
    enemy.velocity = [-1.5, 0.25];
    set_sources([enemy]);
    for stopped in [false, true] {
        SOURCES.with_borrow_mut(|sources| sources[0].stopped = stopped);
        let target = reaction_target(&mut own);
        assert_eq!(target.vulnerable_in, (!stopped).then_some(14.));
        assert_eq!(target.velocity, if stopped { [0.; 2] } else { [-1.5, 0.25] });
        assert_eq!(target.actionable_in.is_some(), !stopped);
    }
}

#[test]
fn native_reaction_collection_reports_each_configured_dodge_family() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for (status, situation, event) in [
        (status::ESCAPE_F, situation::GROUND, 0),
        (status::PASSIVE_FB, situation::GROUND, 0),
        (status::DOWN_STAND_FB, situation::GROUND, 0),
        (status::ESCAPE, situation::GROUND, 1),
        (status::ESCAPE_AIR, situation::AIR, 2),
        (status::ESCAPE_AIR_SLIDE, situation::AIR, 2),
    ] {
        let mut enemy = Actor::new(2);
        enemy.status = status;
        enemy.situation = situation;
        enemy.position = [10., 0., 0.];
        set_sources([enemy]);
        let target = reaction_target(&mut own);
        assert_eq!(kirby_assist_core::assistance::reaction_rules::simple_event_for_status(target.status), Some(event));
        assert_eq!(target.situation, situation);
    }
}

#[test]
fn posture_targets_the_side_after_an_imminent_cross_up() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::at(2, 2.);
    enemy.velocity = [-2., 0.];
    set_sources([enemy]);
    assert_eq!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3., false) }.0, Some([-4., 0.]));
    SOURCES.with_borrow_mut(|sources| sources[0].stopped = true);
    assert_eq!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3., false) }.0, Some([2., 0.]));
    SOURCES.with_borrow_mut(|sources| sources[0].body = Body::Measured(
        BodyBounds { origin: [-1., 4., 0.], dimensions: [1., 8., 1.] },
    ));
    assert_eq!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3., false) }.0, Some([-1., 0.]));
    SOURCES.with_borrow_mut(|sources| sources[0].body = Body::Unknown);
    assert!(unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 3., false) }.0.is_none());
}

#[test]
fn posture_skips_an_unmodeled_air_path_but_keeps_the_current_position() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::at(2, 5.);
    enemy.situation = situation::AIR;
    enemy.velocity = [-2., 0.];
    enemy.gravity = f32::NAN;
    set_sources([enemy]);
    let mut offset = |frames| unsafe {
        observations::posture_opponent(&source_reads(), own.object(), 1, frames, false).0
    };
    assert_eq!(offset(0.), Some([5., 0.]));
    assert_eq!(offset(3.), None);
}

#[test]
fn airborne_guard_forecast_requires_physics_but_current_overlap_does_not() {
    let _fixture = observation_test();
    for airborne_attacker in [true, false] {
        for (gravity, distance, expected) in [(0.08, 12., true), (f32::NAN, 12., false), (f32::NAN, 5., true)] {
            let mut own = measured_defender();
            let mut enemy = Actor::at(2, distance);
            enemy.velocity = [-2., 0.];
            if airborne_attacker {
                enemy.situation = situation::AIR;
                enemy.gravity = gravity;
            } else {
                own.situation = situation::AIR;
                own.gravity = gravity;
                enemy.geometry.situation = situation::ATTACK_AIR_MASK;
            }
            set_sources([enemy]);
            assert_eq!(guard_attack(&source_reads(), &mut own), expected, "{airborne_attacker} {gravity} {distance}");
        }
    }
}

#[test]
fn guard_and_counter_stop_projecting_at_the_native_end_of_a_catalog_hit() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    // This down tilt was measured on native frames 3–5 (chart 4–6).
    // Defender half-width 6, hit radius 2 and closing speed 1.
    for (frame, distance, expected) in [
        (5., 8.5, true), (5., 9., false), (5., 9.5, false),
        (5.5, 8.75, false), (6., 8.5, false), (6., 7.5, true),
    ] {
        let mut enemy = Actor::down_tilt(2);
        enemy.frame = frame;
        enemy.geometry.x = distance;
        set_sources([enemy]);
        let reads = source_reads();
        let guard = unsafe {
            observations::incoming_fighter_assessment(
                &reads, own.object(), 1, [0.; 2], [1., 0.], Envelope::default(),
            )
        };
        let counter = unsafe {
            observations::incoming_counter_assessment(
                &reads, own.object(), 1, [1., 0.], Envelope::default(),
            )
        };
        for estimate in [guard, counter] {
            assert_eq!(estimate.requires_guard(), expected, "{frame} {distance} {estimate:?}");
        }
    }
}

#[test]
fn angled_attacks_cannot_project_contact_after_their_last_active_frame() {
    use kirby_assist_core::fighters::fighter_kinds::MARIO;
    let _fixture = observation_test();
    let mut own = measured_defender();
    for (state, name, end) in [
        (status::ATTACK_S3, "attack_s3_hi", 7.),
        (status::ATTACK_S3, "attack_s3_lw", 7.),
        (status::ATTACK_S4, "attack_s4_hi", 17.),
        (status::ATTACK_S4, "attack_s4_lw", 17.),
    ] {
        for (remaining, distance, expected) in [(1., 8.5, true), (1., 9., false), (0.5, 8.75, false)] {
            let mut enemy = Actor::new(2);
            enemy.kind = MARIO;
            enemy.status = state;
            enemy.motion = motion_hash(name);
            enemy.frame = end - remaining;
            enemy.geometry.x = distance;
            set_sources([enemy]);
            let reads = source_reads();
            let estimates = unsafe { [
                observations::incoming_fighter_assessment(
                    &reads, own.object(), 1, [0.; 2], [1., 0.], Envelope::default(),
                ),
                observations::incoming_counter_assessment(
                    &reads, own.object(), 1, [1., 0.], Envelope::default(),
                ),
            ] };
            for estimate in estimates {
                assert_eq!(estimate.requires_guard(), expected, "{name} {distance} {estimate:?}");
            }
        }
    }
}

#[test]
fn live_guard_and_counter_stop_projecting_a_braking_defender_at_rest() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    own.status = status::RUN_BRAKE;
    // Starting at speed 1 with brake 0.1, the defender travels at most 5 units.
    // A closing attacker can still enter range after the defender slows down.
    for (speed, position, source_speed, expected) in [
        (1., 14., 0., false), (1., 12., 0., true), (-1., 11., -1., true),
    ] {
        let mut enemy = Actor::at(2, position);
        enemy.motion = motion_hash("special_s");
        enemy.velocity[0] = source_speed;
        set_sources([enemy]);
        own.velocity = [speed, 0.];
        let reads = source_reads();
        let guard = unsafe { observations::incoming_fighter_assessment(
            &reads, own.object(), 1, [0.; 2], own.velocity, Envelope::BASE,
        ) };
        let counter = unsafe { observations::incoming_counter_assessment(
            &reads, own.object(), 1, own.velocity, Envelope::BASE,
        ) };
        assert_eq!(guard.requires_guard(), expected, "{position} {guard:?}");
        assert_eq!(counter, guard);
    }
}

#[test]
fn guard_forecast_does_not_translate_a_hitbox_past_known_active_expiry() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let motion = motion_hash("attack_lw3");
    let last = kirby_assist_core::fighters::fighter_data::fighter(kind)
        .unwrap()
        .move_for_motion(motion)
        .unwrap()
        .last_active()
        .unwrap() as f32;
    for (at, expected) in [(last + 0.5, false), (last - 4., false), (last - 4.5, true)] {
        let mut enemy = Actor::new(2);
        enemy.motion = motion;
        enemy.frame = at;
        enemy.geometry.x = 12.;
        enemy.geometry.y = 8.;
        enemy.velocity = [-1., 0.];
        set_sources([enemy]);
        assert_eq!(guard_attack(&source_reads(), &mut own), expected);
    }
}

#[test]
fn guard_bounds_ganondorf_down_tilt_on_its_first_observed_active_frame() {
    use kirby_assist_core::fighters::fighter_kinds::GANONDORF;

    let _fixture = observation_test();
    let mut own = measured_defender();
    // Four frames of travel must finish strictly before native frame 12.
    for (frame_number, expected) in [(7.5, true), (8., false), (9., false)] {
        let mut enemy = Actor::down_tilt(2);
        enemy.kind = GANONDORF;
        enemy.frame = frame_number;
        enemy.geometry.x = 12.;
        enemy.geometry.y = 8.;
        enemy.velocity = [-1., 0.];
        set_sources([enemy]);
        let incoming = guard_attack(&source_reads(), &mut own);
        assert_eq!(incoming, expected, "motion frame {frame_number}");
    }
}

#[test]
fn guard_detects_damaging_contact_and_ignores_invalid_power() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for power in [0., -1., f32::NAN, f32::INFINITY, 3.] {
        let mut enemy = Actor::down_tilt(2);
        enemy.geometry.power = power;
        set_sources([enemy]);
        let result = guard_assessment(&source_reads(), &mut own);
        assert_eq!(result.requires_guard(), power == 3., "power={power}");
    }
}

#[test]
fn nearby_hitboxes_use_geometry_and_situation_instead_of_root_or_startup() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for id in [2, 0x10000002, 0x40000002] {
        for (offset, mask, expected) in [
            ([0., 8., 0.], situation::ATTACK_GROUND_MASK, true),
            ([0., 8., 50.], situation::ATTACK_GROUND_MASK, false),
            ([0., 80., 0.], situation::ATTACK_GROUND_MASK, false),
            ([0., 8., 0.], situation::ATTACK_AIR_MASK, false),
        ] {
            let mut enemy = Actor::new(id);
            enemy.motion = 0;
            enemy.geometry.x = offset[0];
            enemy.geometry.y = offset[1];
            enemy.geometry.z = offset[2];
            enemy.geometry.situation = mask;
            set_sources([enemy]);
            assert_eq!(
                guard_attack(&source_reads(), &mut own),
                expected,
                "source={id:#x} offset={offset:?} mask={mask}"
            );
        }
    }
}

#[test]
fn distant_roots_do_not_hide_disjoint_fighter_weapon_or_item_hitboxes() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for id in [2, 0x10000002, 0x40000002] {
        let mut enemy = Actor::at(id, 200.);
        enemy.geometry.x = -200.;
        set_sources([enemy]);
        assert!(guard_attack(&source_reads(), &mut own));
    }
}

#[test]
fn incoming_assessment_reports_only_observed_geometry() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    let hit = IncomingAssessment::ObservedGeometry { source: Some(2), hit: true, time: Some(0.) };
    let miss = IncomingAssessment::ObservedGeometry { source: Some(2), hit: false, time: None };
    assert_eq!(miss.merge(IncomingAssessment::Unavailable), IncomingAssessment::Unavailable);
    assert_eq!(IncomingAssessment::Unavailable.merge(hit), hit);
    assert_eq!(hit.merge(IncomingAssessment::Unavailable), hit);
    for (active, offset, motion, status, expected) in [
        (true, 0., 0, status::WAIT, hit),
        (true, 80., motion_hash("attack_lw3"), status::SPECIAL_S, miss),
        (true, f32::NAN, 0, status::WAIT, IncomingAssessment::Unavailable),
        (false, 0., motion_hash("attack_lw3"), status::WAIT, IncomingAssessment::Clear),
        (false, 0., 0, status::SPECIAL_S, IncomingAssessment::Clear),
    ] {
        let mut enemy = Actor::new(2);
        enemy.active = active;
        enemy.geometry.y = offset + 8.;
        enemy.motion = motion;
        enemy.status = status;
        set_sources([enemy]);
        let reads = source_reads();
        let assessment = guard_assessment(&reads, &mut own);
        assert_eq!(assessment, expected, "active={active}, offset={offset}, status={status}");
        assert_eq!(assessment.requires_guard(), expected == hit);
        assert_eq!(assessment.contact().is_some(), expected == hit);
        assert_eq!(guard_attack(&reads, &mut own), assessment.requires_guard());
    }
}

#[test]
fn typed_guard_cache_preserves_evidence_for_boolean_consumers_without_rescanning() {
    let _fixture = observation_test();
    let reads = frame::FrameReads::default();
    let evidence = IncomingAssessment::ObservedGeometry { source: Some(2), time: Some(3.), hit: true };
    assert_eq!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || evidence), evidence);
    assert!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || panic!("cached boolean must not rescan")).requires_guard());
    assert_eq!(reads.guard_assessment(1, [0.; 2], [0.; 2], Envelope::default(), || panic!("cached evidence must not rescan")), evidence);
}

#[test]
fn repeated_guard_consumers_share_one_scan_but_changed_inputs_refresh_it() {
    let _fixture = observation_test();
    let reads = frame::FrameReads::default();
    let calls = std::cell::Cell::new(0);
    let scan = || {
        calls.set(calls.get() + 1);
        IncomingAssessment::ObservedGeometry { source: Some(2), time: Some(2.), hit: true }
    };
    let incoming = |reads: &frame::FrameReads, x, envelope| {
        reads.guard_assessment(1, [x, 0.], [0.; 2], envelope, scan)
    };
    assert!(incoming(&reads, 0., Envelope::default()).requires_guard());
    assert!(!incoming(&reads, 0., Envelope::default()).contact_within(0., 1.));
    assert_eq!(calls.get(), 1);
    assert!(incoming(&reads, 1., Envelope::default()).requires_guard());
    assert!(incoming(&reads, 1., Envelope { forecast: 2. }).requires_guard());
    assert_eq!(calls.get(), 3);
    let next = frame::FrameReads::default();
    assert_eq!(incoming(&next, 0., Envelope::default()).source(), Some(2));
    assert_eq!(calls.get(), 4);
}

#[test]
fn harmless_hitboxes_cannot_exhaust_guard_scan_and_latch_shield() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    set_sources((2..20).map(|id| {
        let mut enemy = Actor::new(id);
        enemy.position = [200., 100., 0.];
        enemy.motion = 0;
        enemy.status = status::WAIT;
        enemy
    }));
    assert!(!guard_attack(&source_reads(), &mut own));
}

#[test]
fn unreadable_hitbox_is_uncertain_at_any_distance() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for position in [[0.; 3], [200., 100., 0.]] {
        let mut enemy = Actor::new(2);
        enemy.position = position;
        enemy.geometry.x = f32::NAN;
        set_sources([enemy]);
        assert_eq!(guard_assessment(&source_reads(), &mut own), IncomingAssessment::Unavailable);
    }
}

#[test]
fn misaligned_attack_geometry_is_uncertainty_not_a_native_read() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    set_sources([Actor::new(2)]);
    MISALIGNED_GEOMETRY.with(|flag| flag.set(true));
    assert!(!guard_attack(&source_reads(), &mut own));
}

#[test]
fn misaligned_attack_accessor_is_rejected_before_identity_and_module_reads() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    set_sources([Actor::new(2)]);
    MISALIGNED_ACCESSOR.with(|flag| flag.set(true));
    let threat = guard_attack(&source_reads(), &mut own);
    assert!(!threat);
}

#[test]
fn stopped_defender_does_not_project_reserved_kinetic_speed() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    own.stopped = true;
    let enemy = Actor::at(2, 50.);
    set_sources([enemy]);
    assert!(!unsafe {
        observations::incoming_fighter_assessment(
            &source_reads(),
            own.object(),
            1,
            [0.; 2],
            [8., 0.],
            Envelope::default(),
        ).requires_guard()
    });
}

#[test]
fn attack_geometry_is_copied_before_the_next_native_call() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    set_sources([Actor::new(2)]);
    INVALIDATE_GEOMETRY_ON_SCALE.with(|flag| flag.set(true));
    let threat = guard_attack(&source_reads(), &mut own);
    assert!(threat);
}

#[test]
fn startup_tables_do_not_authorize_guard_without_active_geometry() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for (id, stopped) in [(2, false), (2, true), (0x10000002, false), (0x40000002, false)] {
        let mut enemy = Actor::new(id);
        enemy.active = false;
        enemy.stopped = stopped;
        set_sources([enemy]);
        assert!(!guard_attack(&source_reads(), &mut own));
    }
}

#[test]
fn counter_scans_damage_on_fighters_weapons_and_items_without_using_shield_filters() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for id in [2, 0x10000002, 0x40000002] {
        for case in 0..7 {
            let mut enemy = Actor::at(id, 50.);
            // A traveling hit with no catalog expiry. The fixture's default
            // down tilt expires before it could travel this far.
            enemy.motion = motion_hash("special_s");
            enemy.velocity[0] = -8.;
            enemy.geometry.shield = 0;
            match case {
                1 => enemy.geometry.power = 0.,
                2 => enemy.stopped = true,
                3 => enemy.geometry.situation = 0,
                4 => enemy.geometry.target_category = 0,
                5 => enemy.velocity[0] = 2.,
                6 => enemy.active = false,
                _ => {}
            }
            set_sources([enemy]);
            let reads = source_reads();
            assert!(!guard_attack(&reads, &mut own));
            let incoming = unsafe {
                observations::incoming_counter_assessment(&reads, own.object(), 1, [0.; 2], Envelope::default())
            };
            assert_eq!(incoming.requires_guard(), case == 0, "id {id}, case {case}: {incoming:?}");
            if case == 0 { assert_eq!(incoming.source(), Some(id)); }
        }
    }
}

#[test]
fn stopped_projectile_keeps_current_geometry_without_projecting_frozen_speed() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    for (x, stopped, expected) in [(50., false, true), (50., true, false), (0., true, true)] {
        let mut enemy = Actor::at(0x10000002, x);
        enemy.velocity[0] = -8.;
        enemy.stopped = stopped;
        set_sources([enemy]);
        assert_eq!(guard_attack(&source_reads(), &mut own), expected);
    }
}

#[test]
fn invalid_geometry_and_distant_projectiles_cannot_authorize_guard() {
    let _fixture = observation_test();
    for scenario in 0..8 {
        let mut own = measured_defender();
        let mut enemy = Actor::at(0x10000002, 200.);
        match scenario {
            0 => own.scale = 0.,
            1 => own.scale = f32::NAN,
            2 => own.scale = 11.,
            3 => own.position[2] = f32::NAN,
            4 => own.position[0] = f32::NAN,
            5 => { enemy.geometry.size = 101.; enemy.position[0] = 10.; },
            6 => own.scale = 0.5,
            _ => own.scale = 2.,
        }
        set_sources([enemy]);
        let position = [own.position[0], own.position[1]];
        let assessment = unsafe {
            observations::incoming_fighter_assessment(
                &source_reads(), own.object(), 1, position, [0.; 2], Envelope::default(),
            )
        };
        assert!(!assessment.requires_guard(), "scenario {scenario}: {assessment:?}");
    }
}

#[test]
fn ordinary_combat_states_never_enter_native_tech_prediction() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for current in [status::WAIT, status::ATTACK_LW3, status::ATTACK_AIR, status::SPECIAL_N] {
        own.status = current;
        let assessment = assess_native_tech(&mut own);

        assert_eq!(assessment.contact_in, None);
    }
}

#[test]
fn ordinary_air_damage_tracks_recovery_without_tech_guard_feedback() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_AIR;
    own.guard = 1 << 0x3;
    for remaining in [10., 9., 5., 15.] {
        own.reaction = remaining;
        let feedback = unsafe { tech::input_feedback(own.object(), own.status) };
        assert_eq!(feedback, (false, Some(remaining)));
    }
}

fn falling_fighter(height: f32) -> Actor {
    let mut own = Actor::new(1);
    own.status = status::DAMAGE_FLY;
    own.situation = situation::AIR;
    own.position[1] = height;
    own.velocity[1] = -2.;
    own
}

#[test]
fn native_tech_feedback_retains_delivery_and_advances_frozen_pose_lockout() {
    let _fixture = observation_test();
    let mut own = falling_fighter(0.);
    own.situation = situation::GROUND;
    let mut input = TechInput::default();
    let sample = |input: &mut TechInput, own: &mut Actor| {
        let assessment = assess_native_tech(own);
        let (guard, reaction) = unsafe { tech::input_feedback(own.object(), own.status) };
        input.sample_with_native_delivery(
            true,
            true,
            2,
            TechContext {
                object: 1,
                status: own.status,
                motion: 1,
                frame: 0.,
                rate: 0.,
                stopped: false,
                remaining_stop: 0,
                contact_in: assessment.contact_in,
                input_delay: tech::TECH_INPUT_DELAY_FRAMES,
                previous_guard: false,
                prepare_guard: assessment.contact_in.is_some(),
            },
            reaction,
            12,
            guard,
        )
    };
    assert!(sample(&mut input, &mut own).press);
    input.mapped_press();
    for _ in 0..10 {
        assert!(sample(&mut input, &mut own).press);
    }
    own.guard = 1 << 0x10;
    assert!(!sample(&mut input, &mut own).press);
    own.guard = 0;
    own.reaction -= 1.;
    assert!(!sample(&mut input, &mut own).press);
    own.reaction -= 1.;
    assert!(sample(&mut input, &mut own).press);
    own.air_escape = true;
    assert!(!sample(&mut input, &mut own).press);
    own.air_escape = false;
    own.passive_disabled = true;
    assert!(!sample(&mut input, &mut own).press);
}

#[test]
fn native_tech_requires_enabled_floor_contact_not_a_predicted_platform_crossing() {
    let _fixture = observation_test();
    let mut own = falling_fighter(10.);
    own.velocity[0] = 5.;
    own.narrow_platform = true;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
    own.situation = situation::GROUND;
    assert_eq!(assess_native_tech(&mut own).contact_in, Some(0.));
    own.floor_enabled = false;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
}

#[test]
fn launch_surface_is_not_a_tech_until_landing() {
    let _fixture = observation_test();
    let mut own = falling_fighter(0.);
    own.situation = situation::GROUND;
    for (stopped, vy) in [(true, 1.7), (true, 0.), (false, 1.3), (false, f32::NEG_INFINITY), (false, f32::NAN)] {
        own.velocity[1] = vy;
        own.stopped = stopped;
        assert_eq!(assess_native_tech(&mut own).contact_in, None);
    }
    own.velocity[1] = -2.;
    assert_eq!(assess_native_tech(&mut own).contact_in, Some(0.));
}

#[test]
fn tech_accepts_incoming_native_touch_before_situation_change() {
    let _fixture = observation_test();
    let mut own = falling_fighter(0.);
    own.contacts[0] = true;
    assert_eq!(assess_native_tech(&mut own).contact_in, Some(0.));
    own.velocity[1] = 2.;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
    own.velocity[1] = -2.;
    own.air_escape = true;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
    own.air_escape = false;
    own.floor_enabled = false;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
}

#[test]
fn measured_hurtboxes_and_scale_do_not_authorize_airborne_tech() {
    let _fixture = observation_test();
    let mut own = falling_fighter(2.);
    own.body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [2., 6., 1.] });
    for scale in [0.5, 1., 2.] {
        own.scale = scale;
        assert_eq!(assess_native_tech(&mut own).contact_in, None);
    }
}

#[test]
fn fighter_air_parameter_cache_keeps_objects_regimes_and_observations_separate() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    FIGHTER_PARAM_READS.with(|count| count.set(0));
    let reads = frame::FrameReads::default();
    let normal = unsafe { reads.air_physics(own.object(), false) }.unwrap();
    let steep = unsafe { reads.air_physics(own.object(), true) }.unwrap();
    assert_ne!(normal, steep);
    assert_eq!(unsafe { reads.air_physics(own.object(), false) }, Some(normal));
    assert_eq!(unsafe { reads.air_physics(enemy.object(), false) }, Some(normal));
    assert_eq!(FIGHTER_PARAM_READS.with(std::cell::Cell::get), 6);
    let next = frame::FrameReads::default();
    assert_eq!(unsafe { next.air_physics(own.object(), false) }, Some(normal));
    assert_eq!(FIGHTER_PARAM_READS.with(std::cell::Cell::get), 8);
}

#[test]
fn native_floor_contact_delivers_guard_without_mode_holds() {
    let _fixture = observation_test();
    let mut own = falling_fighter(0.);
    own.situation = situation::GROUND;
    let assessment = assess_native_tech(&mut own);
    assert_eq!(assessment.contact_in, Some(0.));
    let context = TechContext {
        object: 1,
        status: own.status,
        motion: own.motion,
        frame: own.frame,
        rate: 1.,
        stopped: false,
        remaining_stop: 0,
        contact_in: assessment.contact_in,
        input_delay: tech::TECH_INPUT_DELAY_FRAMES,
        previous_guard: false,
        prepare_guard: true,
    };
    let mut input = TechInput::default();
    let sample = |input: &mut TechInput, own: &mut Actor| {
        let (guard, reaction) = unsafe { tech::input_feedback(own.object(), own.status) };
        input.sample_with_native_delivery(true, true, 28, context, reaction, 12, guard)
    };
    assert!(sample(&mut input, &mut own).press);
    input.mapped_press();
    assert!(sample(&mut input, &mut own).press);
    own.guard = 1 << 0x3;
    assert!(!sample(&mut input, &mut own).press);
    own.air_escape = true;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
    own.air_escape = false;
    own.passive_disabled = true;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
    own.passive_disabled = false;
    own.status = status::FALL;
    assert_eq!(assess_native_tech(&mut own).contact_in, None);
}

#[test]
fn frozen_airborne_pose_cannot_authorize_a_tech() {
    let _fixture = observation_test();
    let mut own = falling_fighter(2.);
    own.stopped = true;
    for stop in [5, 20] {
        own.remaining_stop = stop;
        assert_eq!(assess_native_tech(&mut own).contact_in, None);
    }
}

fn assess_native_tech(own: &mut Actor) -> tech::TechAssessment {
    unsafe {
        let stopped = own.stopped;
        tech::assess_tech(
            &source_reads(),
            own.object(),
            true,
            stopped,
        )
    }
}

#[test]
fn capture_states_do_not_request_tech() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for kind in [status::CATCHED_GANON, status::CATCHED_AIR_END_GANON,
        status::CATCHED_AIR_GANON, status::CATCHED_AIR_FALL_GANON] {
        own.status = kind;
        assert!(assess_native_tech(&mut own).contact_in.is_none());
    }
}

#[test]
fn native_tech_takeover_only_releases_guard_when_configured() {
    let _fixture = observation_test();
    let mut own = falling_fighter(0.);
    own.situation = situation::GROUND;
    let assessment = assess_native_tech(&mut own);
    for takeover in [false, true] {
        for previous_guard in [true, false] {
            let context = TechContext {
                object: 1,
                status: own.status,
                motion: 1,
                frame: 0.,
                rate: 1.,
                stopped: false,
                remaining_stop: 0,
                contact_in: assessment.contact_in,
                input_delay: 1.,
                previous_guard,
                prepare_guard: true,
            };
            let output = TechInput::default().sample_with_native_delivery(
                true, takeover, 2, context, Some(60.), 12, previous_guard,
            );
            assert_eq!(output.press, !previous_guard);
            assert_eq!(output.owns_guard, takeover);
        }
    }
}

#[test]
fn stopped_ledge_opponent_freezes_copied_clock_and_air_projection() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.status = status::CLIFF_JUMP3;
    enemy.situation = situation::AIR;
    enemy.velocity = [2., -1.];
    enemy.frame = 10.;
    enemy.stopped = true;
    let native_motion = enemy.motion;
    set_sources([enemy]);
    let stopped = unsafe {
        observations::nearest_ledge_opponent(&source_reads(), own.object(), 1, Default::default(), None, false)
    }.unwrap();
    assert_eq!(stopped.velocity, [0.; 2]);
    let motion = stopped.motion.unwrap();
    assert_eq!((motion.kind, motion.frame, motion.rate), (native_motion, 10., 0.));
    assert!(motion.remaining.is_none());
    assert!(stopped.air_physics.is_none());
    assert!(stopped.actionable_in.is_none());
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        let native = &mut sources[0];
        assert_eq!((native.motion, native.frame, native.velocity), (native_motion, 10., [2., -1.]));
        native.stopped = false;
    });
    let resumed = unsafe {
        observations::nearest_ledge_opponent(&source_reads(), own.object(), 1, Default::default(), None, false)
    }.unwrap();
    assert_eq!(resumed.velocity, [2., -1.]);
    assert_eq!(resumed.motion.unwrap().rate, 1.);
    assert!(resumed.air_physics.is_some());
    assert!(resumed.actionable_in.is_some());
}

#[test]
fn reader_snapshot_supplies_roster_and_clocks_before_policy_reads() {
    let _fixture = observation_test();
    let stale_roster = std::array::from_fn(|i| (i == 0).then_some(99));
    let reads = frame::FrameReads::with_roster(stale_roster);
    assert_eq!(reads.roster(), Some(stale_roster));
    let fighter = sampling::FighterSample {
        id: 1,
        kind: 0,
        team: 0,
        status: status::WAIT,
        previous_status: 0,
        situation: 0,
        motion: 1,
        frame: 2.,
        rate: 1.,
        position: [0.; 2],
        facing: 1.,
        velocity: [0.; 2],
        damage: 0.,
        stopped: false,
        damage_stop: false,
        capture: false,
        capture_links: [false; 2],
        hitstop: None,
        reaction: None,
        shield_stun: None,
        additional: sampling::AdditionalFighterFacts {
            readiness: sampling::NativeReadiness { status_changing: Some(false), ..Default::default() },
            ..Default::default()
        },
        stocks: None,
    };
    let mut sample = sampling::MatchSample {
        generation: 1,
        update: 1,
        captured: std::time::Instant::now(),
        local: 1,
        context: Default::default(), stage_id: None,
        roster_ids: std::array::from_fn(|i| match i {
            0 => Some(1),
            1 => Some(2),
            _ => None,
        }),
        fighters: [None; 16],
    };
    sample.fighters[0] = Some(fighter);
    sample.fighters[1] = Some(sampling::FighterSample {
        id: 2,
        team: 1,
        stopped: true,
        ..fighter
    });
    assert!(sample.opponent_clock(None).is_none());
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let mut roster = [None; 16];
    roster[0] = Some(1);
    roster[1] = Some(2);
    assert_eq!(
        reads.roster(),
        Some(roster),
        "installed reader identities take precedence over fixture actors"
    );
    let statuses = reads.known_statuses();
    assert_eq!(statuses[0], Some((1, fighter.status)));
    assert_eq!(statuses[1], Some((2, fighter.status)));
    assert!(
        reads.known_guard_clock(1, Some(2)).is_none(),
        "stopped opponents cannot advance guard tails"
    );
    sample.fighters[1].as_mut().unwrap().stopped = false;
    assert_eq!(sample.opponent_clock(None).unwrap().id, 2);
    for changing in [Some(true), None] {
        let mut partial = sample;
        partial.fighters[1].as_mut().unwrap().additional.readiness.status_changing = changing;
        CURRENT_SAMPLE.with(|current| current.set(Some(partial)));
        let reads = frame::FrameReads::default();
        assert_eq!(reads.roster().unwrap()[1], None);
        assert!(reads.known_guard_clock(1, Some(2)).is_none());
        assert!(partial.opponent_clock(Some(2)).is_none());
        assert_eq!(reads.known_statuses()[1], Some((2, fighter.status)));
    }
    let mut incomplete_free_for_all = sample;
    incomplete_free_for_all.roster_ids[2] = Some(3);
    assert!(incomplete_free_for_all.opponent_clock(None).is_none());
    use kirby_assist_core::assistance::grab_handoff::GrabHandoff;
    let own = kirby_assist_core::shared::observations::gameplay::GameplayContext {
        status: fighter.status,
        situation: fighter.situation,
        motion_kind: fighter.motion,
        motion_frame: fighter.frame,
        motion_rate: fighter.rate,
        ..Default::default()
    };
    assert!(incomplete_free_for_all.opponent_clock(Some(3)).is_none());
    let mut bound = GrabHandoff::new();
    bound.observe_native(true, Some(own));
    bound.mapped_for(0, None, Some(2), true, true, true);
    bound.mapped_for(1, None, Some(3), true, true, true);
    assert_eq!(bound.target(), Some(2));
    for frame in 0..=30 {
        let mut unrelated = sample.opponent_clock(Some(2)).unwrap();
        unrelated.id = 3;
        unrelated.motion.as_mut().unwrap().frame = frame as f32;
        bound.observe_enemy_progress(own, Some(unrelated));
    }
    assert!(bound.pending());
    let mut missing_clock = GrabHandoff::new();
    let mut duel_clock = GrabHandoff::new();
    for handoff in [&mut missing_clock, &mut duel_clock] {
        handoff.observe_native(true, Some(own));
        handoff.mapped(0, None, false, true, true);
        assert!(handoff.pending());
    }
    for update in 0..=30 {
        sample.fighters[1].as_mut().unwrap().frame = update as f32;
        incomplete_free_for_all.fighters[1] = sample.fighters[1];
        bound.observe_enemy_progress(own, incomplete_free_for_all.opponent_clock(bound.target()));
        missing_clock.observe_enemy_progress(own, incomplete_free_for_all.opponent_clock(None));
        duel_clock.observe_enemy_progress(own, sample.opponent_clock(None));
    }
    assert!(!bound.pending());
    assert_eq!(bound.target(), None);
    assert!(missing_clock.pending(), "missing third fighter cannot expire the receipt");
    assert!(!duel_clock.pending(), "legitimate duel progress still expires the receipt");
    sample.fighters[1].as_mut().unwrap().frame = 2.;
    let mut missing_local_identity = sample;
    missing_local_identity.roster_ids[0] = None;
    assert!(missing_local_identity.opponent_clock(None).is_none());
    let mut duplicate_identity = sample;
    duplicate_identity.roster_ids[0] = Some(2);
    assert!(duplicate_identity.opponent_clock(None).is_none());
    let mut reversed_duel = sample;
    reversed_duel.roster_ids.swap(0, 1);
    assert_eq!(reversed_duel.opponent_clock(None).unwrap().id, 2);
    let mut teammate = sample;
    teammate.fighters[1].as_mut().unwrap().team = fighter.team;
    assert!(teammate.opponent_clock(None).is_none());
    assert!(teammate.opponent_clock(Some(2)).is_none());
    let mut stopped = sample;
    stopped.fighters[0].as_mut().unwrap().stopped = true;
    assert!(stopped.opponent_clock(Some(2)).is_none());
    let mut duplicate = sample;
    duplicate.roster_ids[2] = Some(2);
    assert!(duplicate.opponent_clock(Some(2)).is_none());
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let (id, clock) = reads.known_guard_clock(1, Some(2)).unwrap();
    assert_eq!(id, 2);
    assert_eq!(
        (clock.motion, clock.frame, clock.rate, clock.stopped),
        (1, 2., 1., false)
    );

    for (status, motion, rate) in [
        (status::GUARD, 1, 1.),
        (fighter.status, 0, 1.),
        (fighter.status, 1, f32::NAN),
    ] {
        sample.fighters[1] = Some(sampling::FighterSample {
            id: 2, team: 1, status, motion, rate, ..fighter
        });
        CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
        assert!(reads.known_guard_clock(1, Some(2)).is_none(),
            "a reused reader must not retain an old advancing clock");
    }
    let status = status::REBIRTH;
    sample.fighters[1] = Some(sampling::FighterSample::identity_only(2, fighter.kind, status));
    sample.roster_ids[2] = Some(3);
    sample.fighters[2] = Some(sampling::FighterSample { id: 3, ..fighter });
    sample.roster_ids[3] = Some(4);
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    let fresh = frame::FrameReads::default();
    assert_eq!(fresh.roster().unwrap()[..4], [Some(1), None, Some(3), None]);
    assert!(reads.known_statuses().contains(&Some((2, status))));
    assert!(reads.known_guard_clock(1, Some(2)).is_none());
    assert_eq!(fresh.known_guard_clock(1, Some(3)).unwrap().0, 3);
}

#[test]
fn baseline_facts_replace_lazy_native_values_without_surviving_the_lease() {
    let _fixture = observation_test();
    let mut actor = Actor::new(1);
    actor.status = status::RUN;
    actor.position = [91., 92., 0.];
    let object = actor.object();
    let reads = frame::FrameReads::default();
    assert_eq!(unsafe { reads.status_kind(object) }, status::RUN);
    assert_eq!(unsafe { reads.pos_x(object) }, 91.);

    let mut fighter = sampling::FighterSample::identity_only(1, 0, status::WAIT);
    fighter.situation = situation::GROUND;
    fighter.previous_status = status::DASH;
    fighter.motion = 1;
    fighter.frame = 4.;
    fighter.rate = 0.5;
    fighter.position = [3., 7.];
    fighter.velocity = [-2., 1.];
    fighter.team = 17;
    fighter.facing = -1.;
    fighter.stopped = true;
    fighter.capture_links = [false, true];
    let mut sample = sampling::MatchSample {
        generation: 1, update: 1, captured: std::time::Instant::now(), local: 1,
        context: Default::default(), stage_id: None,
        roster_ids: std::array::from_fn(|i| (i == 0).then_some(1)),
        fighters: std::array::from_fn(|i| (i == 0).then_some(fighter)),
    };
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    // Baseline reads need no state lock and take precedence over cached native facts.
    let _state = STATE.lock().unwrap();
    unsafe {
        assert_eq!(reads.status_kind(object), status::WAIT);
        assert_eq!(reads.previous_status(object, 0), status::DASH);
        assert_eq!(reads.situation_kind(object), situation::GROUND);
        assert_eq!((reads.motion_kind(object), reads.motion_frame(object), reads.motion_rate(object)), (1, 4., 0.5));
        assert_eq!((reads.pos_x(object), reads.pos_y(object)), (3., 7.));
        assert_eq!((reads.speed_x(object), reads.speed_y(object)), (-2., 1.));
        assert_eq!((reads.team(object), reads.facing(object)), (17, -1.));
        assert!(reads.is_stop(object));
        assert!(reads.capture_link(object));
        assert!(reads.scale(object).is_nan(), "missing optional geometry stays unknown");
        assert!(reads.motion_end_frame(object).is_nan());
    }
    assert!(!reads.shield_available(1));
    for (current, ready) in [(0., false), (12., true)] {
        sample.fighters[0].as_mut().unwrap().additional.shield =
            Some(sampling::ShieldHealth { current, maximum: 50. });
        CURRENT_SAMPLE.with(|active| active.set(Some(sample)));
        assert_eq!(reads.shield_available(1), ready);
    }
    sample.fighters[0].as_mut().unwrap().status = status::DASH;
    sample.fighters[0].as_mut().unwrap().position[0] = 9.;
    CURRENT_SAMPLE.with(|current| current.set(Some(sample)));
    assert_eq!(unsafe { reads.status_kind(object) }, status::DASH);
    assert_eq!(unsafe { reads.pos_x(object) }, 9.);
    assert_eq!(reads.known_statuses()[0], Some((1, status::DASH)));
    CURRENT_SAMPLE.with(|current| current.set(None));
    assert_eq!(unsafe { reads.status_kind(object) }, status::RUN);
    assert_eq!(unsafe { reads.pos_x(object) }, 91.);
}

#[test]
fn capture_stop_link_is_protected_but_partner_tether_does_not_look_like_a_capture() {
    let _fixture = observation_test();
    for (links, captured) in [(0, false), (1, true), (1 << 2, true), (1 << 12, false)] {
        LINKS.with(|v| v.set(links));
        LINK_READS.with(|v| v.set(0));
        let mut header = [0u64, 1];
        let object = header.as_mut_ptr().cast::<game::Object>();
        let reads = frame::FrameReads::default();
        for _ in 0..100 {
            assert_eq!(unsafe { reads.capture_link(object) }, captured);
        }
        assert!(
            LINK_READS.with(|v| v.get()) <= 2,
            "same observation caches both capture-link checks"
        );
    }
}

#[export_name = "\u{1}_ZN3app7fighter20get_fighter_entry_idEj"]
unsafe extern "C" fn trip_entry_id(id: u32) -> i32 {
    id as i32 - 1
}

#[test]
fn trip_snapshot_requires_victim_attacker_match_as_well_as_global_hit() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    own.hit_now = true;
    let mut enemy = Actor::new(2);
    enemy.status = status::SLIP;
    enemy.position = [8.0, 3.0, 0.0];
    enemy.attacker_entry = 7;
    set_sources([enemy]);
    let snapshot = |own: &mut Actor| unsafe {
        let reads = if CURRENT_SAMPLE.with(|s| s.get().is_some()) {
            frame::FrameReads::default()
        } else {
            source_reads()
        };
        observations::combat_targets(&reads, own.object(), 1, true, false).0[0].unwrap()
    };
    let target = snapshot(&mut own);
    assert!(
        !target.hit_confirmed,
        "global HIT is not victim attribution"
    );
    assert_eq!(target.relative_position, [8.0, 3.0]);
    assert!(target.grounded);
    SOURCES.with_borrow_mut(|sources| sources[0].attacker_entry = 0);
    assert!(snapshot(&mut own).hit_confirmed);
    for side in [-1., 1.] {
        SOURCES.with_borrow_mut(|sources| sources[0].body = Body::Measured(BodyBounds {
            origin: [side * 20., 0., 0.], dimensions: [4., 8., 2.],
        }));
        assert_eq!(snapshot(&mut own).relative_position, [side * 20., 3.]);
    }
    SOURCES.with_borrow_mut(|sources| sources[0].body = Body::Unsupported);
    own.hit_now = false;
    assert!(
        !snapshot(&mut own).hit_confirmed,
        "last attacker alone can be stale"
    );
    own.hit_latched = true;
    assert!(!snapshot(&mut own).hit_confirmed);
    own.status = status::ATTACK_LW3;
    assert!(snapshot(&mut own).hit_confirmed);
    SOURCES.with_borrow_mut(|sources| sources[0].attacker_entry = 1);
    assert!(!snapshot(&mut own).hit_confirmed, "no verified duel");
    let mut sample = sampling::MatchSample {
        generation: 1, update: 1, captured: std::time::Instant::now(), local: 1,
        context: Default::default(), stage_id: None,
        roster_ids: std::array::from_fn(|i| (i < 2).then_some(i as u32 + 1)),
        fighters: [None; 16],
    };
    for (idx, status) in [status::ATTACK_LW3, 135].into_iter().enumerate() {
        let mut f = sampling::FighterSample::identity_only(idx as u32 + 1, 0, status);
        f.team = idx as u64;
        f.additional.readiness.status_changing = Some(false);
        f.situation = 0;
        f.motion = 1;
        f.rate = 1.;
        f.frame = 3.;
        f.facing = 1.;
        f.position = [idx as f32 * 7., 0.];
        f.velocity = [0.; 2];
        sample.fighters[idx] = Some(f);
    }
    CURRENT_SAMPLE.with(|s| s.set(Some(sample)));
    assert!(snapshot(&mut own).hit_confirmed, "13.0.5 duel slip with self entry");
    own.hit_latched = false;
    assert!(!snapshot(&mut own).hit_confirmed);
    own.hit_latched = true;
    sample.context.unresolved_entries = 1;
    CURRENT_SAMPLE.with(|s| s.set(Some(sample)));
    assert!(!snapshot(&mut own).hit_confirmed);
    sample.context.unresolved_entries = 0;
    sample.roster_ids[2] = Some(3);
    CURRENT_SAMPLE.with(|s| s.set(Some(sample)));
    assert!(!snapshot(&mut own).hit_confirmed);
    CURRENT_SAMPLE.with(|s| s.set(None));
    SOURCES.with_borrow_mut(|sources| sources[0].attacker_entry = 7);
    assert!(!snapshot(&mut own).hit_confirmed);
}

#[test]
fn incoming_scan_keeps_measured_contact_after_an_inactive_source() {
    let _fixture = observation_test();
    let mut own = measured_defender();
    let mut warning = Actor::new(2);
    warning.active = false;
    warning.status = status::SPECIAL_S;
    warning.motion = 0;
    let mut contact = Actor::at(3, 200.);
    contact.geometry.x = -200.;
    set_sources([warning, contact]);
    let assessment = guard_assessment(&source_reads(), &mut own);
    assert!(matches!(assessment, IncomingAssessment::ObservedGeometry {
        source: Some(3), time: Some(0.), hit: true,
    }));
}

#[test]
fn posture_braking_prediction_stops_at_rest_instead_of_crossing_the_player() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.status = status::RUN_BRAKE;
    enemy.position = [0.5, 0., 0.];
    enemy.velocity = [-0.2, 0.];
    set_sources([enemy]);
    let offset = unsafe { observations::posture_opponent(&source_reads(), own.object(), 1, 4., false) }.0.unwrap();
    assert!((offset[0] - 0.3).abs() < 0.001);
}

#[test]
fn projectile_base_information_and_source_scope_are_shared_only_in_one_observation() {
    let _fixture = observation_test();
    let id = 0x10000001;
    let mut projectile = Actor::new(id);
    projectile.position = [10., 8., 0.];
    projectile.velocity = [-2., 0.];
    set_sources([projectile]);
    let reads = frame::FrameReads::default();
    let key = reads.projectile_sources()[0];
    let first = unsafe { reads.projectile_information(key) }.unwrap();
    SOURCES.with(|sources| {
        let mut sources = sources.borrow_mut();
        sources[0].position[0] = 50.;
        sources[0].velocity[0] = -8.;
        sources[0].stopped = true;
        sources.push(Box::new(Actor::new(0x40000002)));
    });
    assert_eq!(unsafe { reads.projectile_information(key) }, Some(first));
    assert_eq!(reads.projectile_sources().len(), 1);
    let next = frame::FrameReads::default();
    assert_eq!(next.projectile_sources().len(), 2);
    let changed = unsafe { next.projectile_information(key) }.unwrap();
    assert_eq!(changed.position, [50., 8.]);
    assert_eq!(changed.velocity, [-8., 0.]);
    assert!(changed.stopped);
    assert!(changed.hostile_to(0));
    assert!(!changed.hostile_to(u64::MAX));
}

#[test]
fn unreadable_projectile_information_is_unknown_until_a_new_observation() {
    let _fixture = observation_test();
    let id = 0x10000001;
    let mut projectile = Actor::new(id);
    projectile.velocity[0] = f32::NAN;
    set_sources([projectile]);
    let reads = frame::FrameReads::default();
    let key = reads.projectile_sources()[0];
    assert_eq!(unsafe { reads.projectile_information(key) }, None);
    SOURCES.with_borrow_mut(|sources| sources[0].velocity[0] = -1.);
    assert_eq!(unsafe { reads.projectile_information(key) }, None);
    assert!(unsafe { frame::FrameReads::default().projectile_information(key) }.is_some());
}

#[test]
fn ledge_hanger_cannot_mask_a_ground_spacing_target() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut hanging = Actor::new(2);
    hanging.situation = situation::CLIFF;
    hanging.status = status::CLIFF_WAIT;
    hanging.position[0] = 2.;
    let standing = Actor::at(3, 14.);
    set_sources([hanging, standing]);
    let reads = source_reads();
    let selected = spacing_target(&reads, &mut own);
    assert_eq!(selected.unwrap().id, 3);
}

#[test]
fn measured_grab_contact_overrides_reach_and_unknown_active_slots_never_estimate() {
    let _fixture = observation_test();
    use kirby_assist_core::fighters::native_states::CATCH;
    use kirby_assist_core::assistance::spot_dodge::GrabForecast::*;
    let mut own = Actor::new(1);
    own.body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [2., 6., 1.] });
    let active = grabs::Grab {
        slot: 0, active: true, suppressed: false, bone: 1, target_status: 0,
        situation_mask: 1, geometry: Some(([1., 3., 0.], [1., 3., 0.], 1.)), source_collision: 0,
    };
    for (frame, grab, expected) in [
        (1., Ok(None), NoContact),
        (1., Err(grabs::ReadError::Changed), NoContact),
        (8., Err(grabs::ReadError::UnsupportedLayout), NoContact),
        (8., Ok(None), NoContact),
        (8., Ok(Some(active)), Contact(0.)),
        (8., Ok(Some(grabs::Grab { suppressed: true, ..active })), NoContact),
        (8., Ok(Some(grabs::Grab { situation_mask: 2, ..active })), NoContact),
    ] {
        let mut enemy = Actor::new(2);
        enemy.status = CATCH;
        enemy.frame = frame;
        enemy.position[0] = 100.;
        enemy.grab = grab;
        set_sources([enemy]);
        let targets = grab_targets(&source_reads(), &mut own);
        assert_eq!(targets[0].unwrap().forecast, expected);
    }
}

#[test]
fn grab_startup_uses_relative_motion_before_native_activation_only() {
    let _fixture = observation_test();
    use kirby_assist_core::assistance::spot_dodge::{GrabForecast::*, SpotDodge, Context};
    use kirby_assist_core::fighters::fighter_data;
    use kirby_assist_core::shared::native_input::MAPPER_ZR;
    let inactive = grabs::Grab {
        slot: 0, active: false, suppressed: false, bone: 1, target_status: 0,
        situation_mask: 1, geometry: None, source_collision: 0,
    };
    let mut own = measured_defender();
    own.velocity = [-1., 0.];
    for status in [status::CATCH, status::CATCH_DASH, status::CATCH_TURN] {
        let mut enemy = Actor::new(2);
        let data = fighter_data::ordinary_grab(enemy.kind, status).unwrap();
        let limit = data.reach.unwrap_or(14.);
        let first = f32::from(data.first) - 1.;
        enemy.status = status;
        enemy.frame = first - 3.;
        enemy.grab = Ok(Some(inactive));
        enemy.position[0] = -limit - 6.;
        enemy.body = Body::Measured(BodyBounds {
            origin: [enemy.position[0], 0., 0.], dimensions: [4., 8., 2.],
        });
        enemy.velocity[0] = 1.;
        let read = |actor: Actor, own: &mut Actor| {
            set_sources([actor]);
            grab_targets(&source_reads(), own)
        };
        let targets = read(Actor { ..enemy }, &mut own);
        assert_eq!(targets[0].unwrap().forecast, Contact(3.));
        let context = Context { object: 1, status: status::WAIT, situation: situation::GROUND,
            motion: 1, frame: 1., rate: 1., stopped: false, can_spot_dodge: true,
            position: [0.; 2], velocity: own.velocity };
        assert_eq!(SpotDodge::default().sample(true, context, targets).requested, MAPPER_ZR);
        for missed in [
            Actor { velocity: [-1., 0.], ..enemy },
            Actor { stopped: true, ..enemy },
            Actor { frame: first, ..enemy },
            Actor { body: Body::Unknown, ..enemy },
            Actor { grab: Err(grabs::ReadError::Changed), ..enemy },
            Actor { grab: Ok(Some(grabs::Grab { suppressed: true, ..inactive })), ..enemy },
            Actor { grab: Ok(Some(grabs::Grab { active: true,
                geometry: Some(([-50., 0., 0.], [-48., 0., 0.], 1.)), ..inactive })), ..enemy },
        ] {
            assert_eq!(read(missed, &mut own)[0].unwrap().forecast, NoContact);
        }
    }
}

#[test]
fn ordinary_grab_forecast_requires_grounded_attacker() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    for situation in [situation::AIR, situation::CLIFF, -1] {
        let mut enemy = Actor::new(2);
        enemy.status = status::CATCH;
        enemy.situation = situation;
        set_sources([enemy]);
        let targets = grab_targets(&source_reads(), &mut own);
        assert!(targets.iter().all(Option::is_none));
    }
}


#[test]
fn guard_uses_the_live_bubble_only_while_shielding() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    use kirby_assist_core::shared::observations::projectile_geometry::GuardBubble;
    own.shield_bubble = Some(GuardBubble { center: [11., 6., 0.], radius: 4. });
    let mut enemy = Actor::new(2);
    enemy.geometry.x = 13.;
    set_sources([enemy]);
    let body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [2., 12., 3.] });
    for (state, defender, expected) in [
        (status::WAIT, body, false), (status::GUARD, body, true), (status::GUARD, Body::Inactive, true),
    ] {
        own.status = state;
        let reads = source_reads();
        reads.set_defender(1, defender);
        let threat = guard_assessment(&reads, &mut own);
        assert_eq!(threat.requires_guard(), expected, "{state}, {defender:?}");
    }
}

#[test]
fn guard_uses_measured_body_and_rejects_partial_reads() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let mut enemy = Actor::new(2);
    enemy.geometry.x = 22.;
    enemy.geometry.y = 5.;
    enemy.geometry.power = 3.;
    enemy.status = status::ATTACK_LW3;
    set_sources([enemy]);
    for (body, expected) in [
        (Body::Measured(BodyBounds { origin: [22., 0., 0.], dimensions: [3., 8., 2.] }), true),
        (Body::Unsupported, false), (Body::Inactive, false), (Body::Unknown, false),
    ] {
        let reads = source_reads();
        reads.set_defender(1, body);
        let threat = guard_assessment(&reads, &mut own);
        assert_eq!(threat.requires_guard(), expected, "{body:?}");
    }
}

#[test]
fn shield_requires_observed_contact_even_for_facing_strikes() {
    let _fixture = observation_test();
    let mut own = Actor::new(1);
    let body = Body::Measured(BodyBounds { origin: [0.; 3], dimensions: [3., 12., 3.] });
    for (x, frame, active, defender, expected) in [
        (-9., 1., false, body, false),
        (9., 1., false, body, false),
        (-9., 1., false, Body::Unknown, false),
        (-9., 1., false, Body::Inactive, false),
        (-9., 4., false, body, false),
        (-9., 1., true, body, false),
        (0., 1., true, body, true),
    ] {
        let mut enemy = Actor::at(2, x);
        enemy.status = status::ATTACK_LW3;
        enemy.motion = motion_hash("attack_lw3");
        enemy.frame = frame;
        enemy.active = active;
        enemy.geometry.y = 8.;
        set_sources([enemy]);
        let reads = source_reads();
        reads.set_defender(1, defender);
        let threat = guard_assessment(&reads, &mut own);
        assert_eq!(threat.requires_guard(), expected, "{threat:?}");
        if expected {
            assert_eq!(threat, IncomingAssessment::ObservedGeometry { source: Some(2), time: Some(0.), hit: true });
            assert!(threat.contact_within(0., 4.));
        }
    }
}
