use kirby_assist_core::shared::controller::action_owner::safety_output;
use kirby_assist_core::shared::survival::auto_di::choose_trajectory;
use kirby_assist_core::shared::survival::auto_di::predicted_launch;
use kirby_assist_core::shared::survival::auto_di::AutoDi;
use kirby_assist_core::shared::survival::auto_di::BlastZone;
use kirby_assist_core::shared::survival::auto_di::Context;
use kirby_assist_core::shared::survival::auto_di::Settings;
use kirby_assist_core::shared::survival::auto_di::Trajectory;
use kirby_assist_core::shared::survival::combat_assist::SdiContext;
use kirby_assist_core::shared::survival::combat_assist::SdiState;
use kirby_assist_core::shared::survival::tech_input::TechContext;
use kirby_assist_core::shared::survival::tech_input::TechInput;
use kirby_assist_core::shared::survival::tech_input::TechOutput;
use kirby_assist_core::shared::survival::tech_prediction::first_contact_swept;
use kirby_assist_core::shared::survival::tech_prediction::Body;
fn bounds() -> BlastZone {
    BlastZone {
        left: -240.,
        right: 240.,
        bottom: -140.,
        top: 180.,
    }
}
fn trajectory(position: [f32; 2]) -> Trajectory {
    Trajectory {
        position,
        blast: bounds(),
        hitstun: 60.,
        gravity: 0.08,
        fall_speed: 1.6,
    }
}
fn context(launch: [f32; 2], remaining: u64) -> Context {
    Context {
        object: 1,
        damage_stop: true,
        remaining,
        launch,
        outward: 0.,
    }
}
fn sdi_context(remaining: u64) -> SdiContext {
    SdiContext {
        object: 1,
        damage_stop: true,
        damage_percent: 0.0,
        remaining,
        input_delay: 0.,
        outward: 1.,
    }
}
fn tech_context() -> TechContext {
    TechContext {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::DAMAGE_FLY,
        motion: 1,
        frame: 0.,
        rate: 1.,
        stopped: false,
        remaining_stop: 0,
        contact_in: Some(3.),
        input_delay: 0.,
        previous_guard: false,
        prepare_guard: true,
    }
}
#[test]
fn native_death_query_recovers_translated_bounds_with_bounded_error_and_work() {
    let b = BlastZone {
        left: 320.,
        right: 800.,
        bottom: 100.,
        top: 420.,
    };
    let mut calls = 0;
    let observed = BlastZone::observe([600., 250.], |p| {
        calls += 1;
        if p[1] >= b.top {
            0
        } else if p[1] <= b.bottom {
            1
        } else if p[0] <= b.left {
            2
        } else if p[0] >= b.right {
            3
        } else {
            -1
        }
    })
    .unwrap();
    for (a, b) in [
        (observed.left, b.left),
        (observed.right, b.right),
        (observed.bottom, b.bottom),
        (observed.top, b.top),
    ] {
        assert!((a - b).abs() <= 0.25);
    }
    assert!(calls <= 90, "bounded per-hit query work: {calls}");
    assert!(BlastZone::observe([f32::NAN, 0.], |_| panic!("invalid position queried")).is_none());
    assert!(BlastZone::observe([0.; 2], |_| 0).is_none());
    assert!(
        BlastZone::observe([0.; 2], |_| -1).is_none(),
        "missing bounds must not create a stage"
    );
}
#[test]
fn stage_di_never_turns_a_predicted_survivor_into_a_predicted_ko() {
    for x in [-215., -100., 0., 100., 215.] {
        for y in [-110., 0., 150.] {
            for launch in [
                [4., 1.],
                [-4., 1.],
                [0., 5.],
                [0., -4.],
                [3., 3.],
                [-3., 3.],
                [4., -2.],
                [-4., -2.],
            ] {
                let t = trajectory([x, y]);
                let d = choose_trajectory(Settings::default(), context(launch, 3), t).unwrap();
                assert!(d.stick.iter().all(|v| v.is_finite()));
                assert!(d.stick[0].hypot(d.stick[1]) <= 1.00001);
                assert!(
                    t.score(predicted_launch(launch, d.stick)) + 0.001 >= t.score(launch),
                    "position {:?}, launch {launch:?}, stick {:?}",
                    t.position,
                    d.stick
                );
            }
        }
    }
}
#[test]
fn vertical_survival_uses_room_toward_stage_center_without_attacker_attribution() {
    for side in [-1., 1.] {
        let t = trajectory([side * 210., 100.]);
        let c = context([0., 5.], 3);
        let d = choose_trajectory(Settings::default(), c, t).unwrap();
        let launch = predicted_launch(c.launch, d.stick);
        assert!(
            launch[0] * side < 0.,
            "must flatten toward open space: {d:?}"
        );
        assert!(launch[1] < 5.);
    }
}
#[test]
fn final_di_refreshes_changed_geometry_and_releases_after_hitstop() {
    let mut di = AutoDi::default();
    let mut t = trajectory([210., 100.]);
    let settings = Settings::default();
    assert_eq!(
        di.sample_exclusive_with_trajectory(settings, context([0., 5.], 8), Some(t)),
        None
    );
    let first = di
        .sample_exclusive_with_trajectory(settings, context([0., 5.], 3), Some(t))
        .unwrap();
    t.position = [-210., 100.];
    let refreshed = di.sample_exclusive_with_trajectory(settings, context([0., 5.], 3), Some(t)).unwrap();
    assert!(refreshed[0] * first[0] < 0.);
    for remaining in [3, 2, 2, 1, 0, 0] {
        assert_eq!(
            di.sample_exclusive_with_trajectory(settings, context([0., 5.], remaining), Some(t)),
            Some(refreshed)
        );
    }
    assert_eq!(
        di.sample_exclusive_with_trajectory(
            settings,
            Context {
                damage_stop: false,
                ..context([0., 5.], 0)
            },
            Some(t)
        ),
        None
    );
    let next = di
        .sample_exclusive_with_trajectory(settings, context([0., 5.], 2), Some(t))
        .unwrap();
    assert!(next[0] * first[0] < 0.);
}
#[test]
fn launch_model_is_finite_mirrored_and_respects_vertical_lsi_exclusion() {
    assert_eq!(predicted_launch([0.; 2], [1., 1.]), [0.; 2]);
    for launch in [[4., 1.], [2., 4.], [4., -2.], [0., 5.]] {
        for stick in [[1., 0.], [0., -1.], [-0.70710677, 0.70710677]] {
            let right = predicted_launch(launch, stick);
            let left = predicted_launch([-launch[0], launch[1]], [-stick[0], stick[1]]);
            assert!((right[0] + left[0]).abs() < 0.00001 && (right[1] - left[1]).abs() < 0.00001);
        }
    }
    assert!((predicted_launch([0., 5.], [0., -1.])[1] - 5.).abs() < 0.00001);
    assert!((predicted_launch([4., 0.], [0., -1.])[0] - 3.68).abs() < 0.00001);
}
#[test]
fn sdi_uses_full_strength_flicks_every_four_native_frames_and_reuses_duplicate_polls() {
    let mut sdi = SdiState::default();
    for elapsed in 0..17 {
        let c = sdi_context(24 - elapsed);
        let expected = if elapsed % 4 == 0 {
            Some([1., 0.])
        } else {
            Some([0.; 2])
        };
        for _ in 0..12 {
            assert_eq!(sdi.sample_exclusive(true, c), expected);
        }
    }
    assert_eq!(
        sdi.sample_exclusive(
            true,
            SdiContext {
                damage_stop: false,
                ..sdi_context(8)
            }
        ),
        None
    );
    assert_eq!(sdi.sample_exclusive(true, sdi_context(8)), Some([1., 0.]));
}
#[test]
fn sdi_cannot_skip_its_neutral_rearm_or_replay_a_stale_flick_after_disable() {
    let mut sdi = SdiState::default();
    assert_eq!(sdi.sample_exclusive(true, sdi_context(20)), Some([1., 0.]));
    assert_eq!(sdi.sample_exclusive(true, sdi_context(15)), Some([0.; 2]));
    assert_eq!(sdi.sample_exclusive(true, sdi_context(14)), Some([1., 0.]));
    assert_eq!(sdi.sample_exclusive(false, sdi_context(13)), None);
    assert_eq!(sdi.sample_exclusive(true, sdi_context(13)), Some([1., 0.]));
}
#[test]
fn sdi_releases_an_already_held_game_visible_stick_before_the_first_and_next_hit() {
    let mut sdi = SdiState::default();
    for _ in 0..12 {
        assert_eq!(
            sdi.sample_exclusive_with_previous(true, sdi_context(20), Some(([0.; 2], bounds())), [1., 0.]),
            Some([0.; 2])
        );
    }
    assert_eq!(
        sdi.sample_exclusive_with_previous(true, sdi_context(19), Some(([0.; 2], bounds())), [0.; 2]),
        Some([1., 0.])
    );
    assert_eq!(
        sdi.sample_exclusive_with_previous(true, sdi_context(22), Some(([0.; 2], bounds())), [1., 0.]),
        Some([0.; 2]),
        "a new hit must not reuse the preceding held flick"
    );
    assert_eq!(
        sdi.sample_exclusive_with_previous(true, sdi_context(21), Some(([0.; 2], bounds())), [0.; 2]),
        Some([1., 0.])
    );
}
#[test]
fn sdi_bends_away_from_the_nearest_blast_zone() {
    let mut sdi = SdiState::default();
    let p = [238., 0.];
    let stick = sdi
        .sample_exclusive_with_geometry(true, sdi_context(20), Some((p, bounds())))
        .unwrap();
    assert!(
        stick[0] < 0.,
        "attacker separation must not SDI out of bounds: {stick:?}"
    );
    assert!(bounds().contains([p[0] + stick[0] * 8., p[1] + stick[1] * 8.]));
}
#[test]
fn every_safety_combination_emits_exactly_one_response_and_only_winning_tech_gets_acknowledged() {
    let tech = TechOutput {
        press: true,
        owns_guard: true,
    };
    for mask in 0..16 {
        let mash = (mask & 1 != 0).then_some([1., 0.]);
        let di = (mask & 2 != 0).then_some([0., 1.]);
        let sdi = (mask & 4 != 0).then_some([-1., 0.]);
        let tech = if mask & 8 != 0 {
            tech
        } else {
            TechOutput::default()
        };
        let (packet, ack) = safety_output(tech, mash, di, sdi);
        if mash.is_some() || di.is_some() {
            assert_eq!(packet.stick, mash.or(di));
            assert_eq!(packet.requested, 0);
            assert_eq!(ack, None);
        } else if tech.press {
            assert!(packet.requested != 0);
            assert_eq!(packet.stick, None);
            assert_eq!(ack, Some(tech));
        } else {
            assert_eq!(packet.stick, sdi);
            assert_eq!(packet.requested, 0);
        }
    }
}
#[test]
fn tech_window_and_lockout_follow_native_parameters_without_poll_or_transition_ticks() {
    let mut tech = TechInput::default();
    let c = TechContext {
        contact_in: Some(10.),
        ..tech_context()
    };
    assert!(
        !tech
            .sample_with_native_window(true, true, 28, c, None, 8)
            .press
    );
    assert!(
        tech.sample_with_native_window(true, true, 28, c, None, 14)
            .press
    );
    tech.mapped_press();
    assert_eq!(tech.cooldown_remaining(), 28.);
    for _ in 0..20 {
        tech.sample_with_native_window(true, true, 28, c, None, 14);
    }
    assert_eq!(tech.cooldown_remaining(), 28.);
    tech.sample_with_native_window(
        true,
        true,
        28,
        TechContext {
            motion: 2,
            status: kirby_assist_core::fighters::native_states::status::DAMAGE_FALL,
            frame: 0.,
            ..c
        },
        None,
        14,
    );
    assert_eq!(
        tech.cooldown_remaining(),
        28.,
        "a transition is not evidence of one elapsed frame"
    );
}
#[test]
fn disabling_tech_releases_ownership_without_erasing_a_delivered_native_lockout() {
    let mut tech = TechInput::default();
    let c = tech_context();
    assert!(
        tech.sample_with_native_window(true, true, 28, c, None, 12)
            .press
    );
    tech.mapped_press();
    assert_eq!(
        tech.sample_with_native_window(false, true, 28, c, None, 12),
        TechOutput::default()
    );
    assert_eq!(tech.cooldown_remaining(), 28.);
    assert!(
        !tech
            .sample_with_native_window(true, true, 28, c, None, 12)
            .press
    );
    tech.sample_with_native_window(false, true, 28, TechContext { frame: 1., ..c }, None, 12);
    assert_eq!(tech.cooldown_remaining(), 27.);
    assert!(
        !tech
            .sample_with_native_window(true, true, 28, TechContext { frame: 1., ..c }, None, 12)
            .press
    );
}
#[test]
fn tech_sweeps_cover_narrow_midflight_platforms_and_respect_surface_eligibility() {
    let platform = |r: kirby_assist_core::shared::survival::tech_prediction::CollisionRay| {
        if !r.passable || r.delta[1] >= 0. {
            return false;
        }
        let t = (6. - r.origin[1]) / r.delta[1];
        let x = r.origin[0] + r.delta[0] * t;
        (0.0..=1.).contains(&t) && (11.0..=12.).contains(&x)
    };
    let hit = first_contact_swept(
        0.,
        10.,
        5.,
        -2.,
        5.,
        0.,
        Body::default(),
        [true; 3],
        platform,
    );
    assert!(hit.is_some_and(|t| (1.0..=5.).contains(&t)), "{hit:?}");
    assert_eq!(
        first_contact_swept(
            0.,
            10.,
            5.,
            -2.,
            5.,
            0.,
            Body::default(),
            [false, true, true],
            platform
        ),
        None
    );
    for side in [-1., 1.] {
        assert!(first_contact_swept(
            0.,
            0.,
            side * 10.,
            0.,
            5.,
            0.,
            Body::default(),
            [false, true, false],
            |r| {
                let t = (side * 24. - r.origin[0]) / r.delta[0];
                (0.0..=1.).contains(&t)
            }
        )
        .is_some());
    }
    assert!(first_contact_swept(
        0.,
        0.,
        0.,
        5.,
        5.,
        0.,
        Body::default(),
        [false, false, true],
        |r| {
            let t = (18. - r.origin[1]) / r.delta[1];
            (0.0..=1.).contains(&t)
        }
    )
    .is_some());
}

#[test]
fn live_damage_sticks_abstain_and_reset_when_environment_is_missing_or_invalid() {
    let mut di = AutoDi::default();
    let c = context([4., 1.], 3);
    let settings = Settings::default();
    assert!(di.sample_exclusive_with_trajectory(settings, c, Some(trajectory([0.; 2]))).is_some());
    for t in [None, Some(Trajectory { gravity: f32::NAN, ..trajectory([0.; 2]) }), Some(trajectory([300., 0.]))] {
        assert_eq!(di.sample_exclusive_with_trajectory(settings, c, t), None);
        assert_eq!(di.decision(), None);
    }
    let mut sdi = SdiState::default();
    let c = sdi_context(20);
    assert!(sdi.sample_exclusive_with_previous(true, c, Some(([0.; 2], bounds())), [0.; 2]).is_some());
    for geometry in [None, Some(([300., 0.], bounds())), Some(([f32::NAN, 0.], bounds()))] {
        assert_eq!(sdi.sample_exclusive_with_previous(true, c, geometry, [1., 0.]), None);
        assert_eq!(sdi.sample_exclusive_with_geometry(true, c, geometry), None);
    }
    let tiny = BlastZone { left: -1., right: 1., top: 1., bottom: -1. };
    assert_eq!(sdi.sample_exclusive_with_geometry(true, c, Some(([0.; 2], tiny))), None);
}

#[test]
fn final_di_preserves_additive_releases_but_yields_to_owned_tech_preparation() {
    use kirby_assist_core::shared::controller::action_owner::safety_output_with_deadline;
    let di = Some([0.5, -0.5]);
    for urgent in [false, true] {
        for owns_guard in [false, true] {
            let prep = TechOutput {
                press: false,
                owns_guard,
            };
            let (packet, ack) = safety_output_with_deadline(prep, None, di, None, urgent);
            assert_eq!(packet.stick, if owns_guard { Some([0.; 2]) } else { di });
            assert_eq!(packet.requested, 0);
            assert_eq!(ack, if owns_guard { Some(prep) } else { None });
            let (packet, ack) =
                safety_output_with_deadline(prep, Some([1., 0.]), di, None, urgent);
            assert_eq!(packet.stick, Some([1., 0.]));
            assert_eq!(packet.requested, 0);
            assert_eq!(ack, None);
        }
        let press = TechOutput { press: true, owns_guard: true };
        let (packet, ack) = safety_output_with_deadline(press, None, di, None, urgent);
        assert_eq!(ack, urgent.then_some(press));
        assert_eq!(packet.stick, if urgent { Some([0.; 2]) } else { di });
        let (packet, ack) = safety_output_with_deadline(press, Some([1., 0.]), di, None, urgent);
        assert_eq!(packet.stick, Some([1., 0.]));
        assert_eq!(ack, None);
    }
}

#[test]
fn replay_escape_di_falls_back_to_survival_near_the_side_boundary() {
    use kirby_assist_core::shared::survival::auto_di::Mode;
    let flight = trajectory([225., 0.]);
    let settings = Settings { enabled: true, mode: Mode::Escape, ..Default::default() };
    let hit = Context { outward: 1., ..context([0., 3.], 1) };
    let mut di = AutoDi::default();
    let stick = di.sample_exclusive_with_trajectory(settings, hit, Some(flight)).unwrap();
    assert!(flight.score(predicted_launch(hit.launch, stick)) >= flight.score(hit.launch));
    assert_eq!(di.sample_exclusive_with_trajectory(settings, hit, Some(flight)), Some(stick));
    assert_eq!(di.sample_exclusive_with_trajectory(settings, hit, None), None);
}

#[test]
fn sdi_cannot_rearm_early_when_source_or_stage_data_disappears() {
    let geometry = Some(([0.; 2], bounds()));
    for missing_stage in [true, false] {
        let mut sdi = SdiState::default();
        let mut poll = |remaining, outward, stage| {
            let hit = SdiContext { outward, ..sdi_context(remaining) };
            sdi.sample_exclusive_with_previous(true, hit, stage, [0.; 2])
        };
        assert_eq!(poll(12, 1., geometry), Some([1., 0.]));
        let lost = if missing_stage { poll(11, 1., None) } else { poll(11, 0., geometry) };
        assert_eq!(lost, None);
        assert_eq!(poll(10, 1., geometry), Some([0.; 2]));
        assert_eq!(poll(9, 1., geometry), Some([0.; 2]));
        assert_eq!(poll(8, 1., geometry), Some([1., 0.]));
    }
}

#[test]
fn sdi_source_reversal_during_a_duplicate_poll_releases_the_old_direction() {
    let mut sdi = SdiState::default();
    let sample = |remaining| SdiContext { outward: -1., ..sdi_context(remaining) };
    assert_eq!(sdi.sample_exclusive(true, sdi_context(12)), Some([1., 0.]));
    assert_eq!(sdi.sample_exclusive(true, sample(12)), Some([0.; 2]));
    assert_eq!(sdi.sample_exclusive(true, sample(11)), Some([0.; 2]));
    assert_eq!(sdi.sample_exclusive(true, sample(8)), Some([-1., 0.]));
}

#[test]
fn replay_sdi_waits_for_a_mapped_neutral_even_after_skipped_hitstop() {
    let mut sdi = SdiState::default();
    let geometry = Some(([0., 0.], bounds()));
    for (remaining, previous, expected) in [
        (14, 0., 1.), (13, 1., 0.), (9, 1., 0.), (9, 0., 0.), (8, 0., 1.),
    ] {
        let stick = sdi.sample_exclusive_with_previous(true, sdi_context(remaining), geometry, [previous, 0.]);
        assert_eq!(stick, Some([expected, 0.]));
    }
}

#[test]
fn delayed_sdi_hands_off_to_launch_di_without_an_empty_poll() {
    let mut di = AutoDi::default();
    let mut sdi = SdiState::default();
    let flight = trajectory([0.; 2]);
    for remaining in [8, 7, 6, 6, 5, 4, 3, 2, 1, 0] {
        let hit = context([4., 1.], remaining);
        let early = sdi.sample_exclusive(true, SdiContext {
            input_delay: 5., ..sdi_context(remaining)
        });
        let launch = di.sample_launch(Settings::default(), hit, Some(flight), 5.);
        assert_eq!(early.is_some(), remaining > 6);
        assert_eq!(launch.is_some(), remaining <= 6);
    }
    for delay in [f32::NAN, -1., 13.] {
        assert_eq!(di.sample_launch(Settings::default(), context([4., 1.], 1), Some(flight), delay), None);
    }
}

#[path = "support/delay.rs"]
mod delay;

#[test]
fn delayed_hitstop_hands_off_sdi_to_di_and_consumes_only_one_tech_edge() {
    for link in delay::links() {
        let delay = f32::from(link.delay);
        let mut sdi = SdiState::default();
        let mut di = AutoDi::default();
        let mut tech = TechInput::default();
        for (_, frame) in link.polls() {
            let left = u64::from((link.delay + 8).saturating_sub(frame));
            let early = sdi.sample_exclusive(
                true,
                SdiContext {
                    input_delay: delay,
                    ..sdi_context(left)
                },
            );
            let launch = di.sample_launch(
                Settings::default(),
                context([4., 1.], left),
                Some(trajectory([0.; 2])),
                delay,
            );
            assert_eq!(early.is_some(), left > u64::from(link.arrival().max(3)));
            assert_eq!(launch.is_some(), early.is_none());
            let consumed = frame >= link.arrival();
            let ctx = TechContext {
                input_delay: delay,
                frame: frame.into(),
                contact_in: Some((delay + 1. - f32::from(frame)).max(0.)),
                ..tech_context()
            };
            let out = tech.sample_with_native_delivery(
                true,
                true,
                28,
                ctx,
                Some(40. - f32::from(frame)),
                12,
                consumed,
            );
            if frame == 0 {
                assert!(out.press, "{link:?}");
            }
            if consumed {
                assert!(!out.press, "{link:?} frame {frame}");
            }
            if out.press {
                tech.mapped_press();
            }
        }
    }
}
