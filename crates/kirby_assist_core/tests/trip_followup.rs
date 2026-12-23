use kirby_assist_core::fighters::kirby::{TripContext, TripFollowup, TripTarget};
use kirby_assist_core::shared::native_input::MAPPER_A;


fn context(tilt: i32) -> TripContext {
    let mut targets = kirby_assist_core::fighters::kirby::TripTargets::default();
    targets[0] = Some(TripTarget {
        id: 2, status: 0x88, body_half_width: 0.,
        relative_position: [-8.0, 0.0], grounded: true, hit_confirmed: true,
    });
    TripContext {
        smash_buffer_open: true,
        object: 1, kirby: true, status: tilt, motion: 123, frame: 10.0,
        grounded: true, facing: -1.0, stopped: false, targets,
    }
}
fn baseline(c: TripContext) -> TripContext {
    let mut b = c;
    b.frame -= 1.0;
    b.targets[0].as_mut().unwrap().status = 0;
    b.targets[0].as_mut().unwrap().hit_confirmed = false;
    b
}
fn arm(tool: &mut TripFollowup, c: TripContext) {
    assert_eq!(tool.sample(true, baseline(c)).owned, 0);
    assert_ne!(tool.sample(true, c).owned, 0);
    assert!(tool.watching());
}
#[test]
fn active_slip_reach_includes_forward_travel_but_excludes_prone_wait() {
    use kirby_assist_core::fighters::native_states::status;
    for facing in [-1., 1.] {
        let mut c = context(status::ATTACK_LW3);
        c.facing = facing;
        for (distance, status, armed) in [
            (22., status::SLIP_DAMAGE, true), (24., status::SLIP_DAMAGE, true),
            (24.1, status::SLIP_DAMAGE, false), (-22., status::SLIP_DAMAGE, false),
            (22., status::SLIP_WAIT, false),
        ] {
            let t = c.targets[0].as_mut().unwrap();
            t.status = status;
            t.relative_position[0] = distance * facing;
            let mut tool = TripFollowup::default();
            tool.sample(true, baseline(c));
            tool.sample(true, c);
            assert_eq!(tool.watching(), armed);
        }
    }
}

#[test]
fn replay_kirby_donkey_kong_slip_keeps_target_until_reach_can_be_measured() {
    use kirby_assist_core::fighters::native_states::status;
    // 13.0.5 Training. During the initial invincible frames only the root
    // is available. Later the center and near edge move in opposite directions.
    for facing in [-1., 1.] {
        let mut c = context(status::ATTACK_LW3);
        c.facing = facing;
        c.frame = 3.;
        c.smash_buffer_open = false;
        let t = c.targets[0].as_mut().unwrap();
        t.status = status::SLIP_DAMAGE;
        t.relative_position[0] = facing * 21.7;
        let mut tool = TripFollowup::default();
        arm(&mut tool, c);
        for (frame, center, width) in [(7., 24.4, 0.), (8., 27.9, 12.5), (14., 25.4, 13.2),
                                        (22., 26.1, 10.7), (23., 28., 10.7)] {
            c.frame = frame;
            c.smash_buffer_open = frame == 23.;
            let t = c.targets[0].as_mut().unwrap();
            t.relative_position[0] = facing * center;
            t.body_half_width = width;
            let output = tool.sample(true, c);
            assert!(tool.watching());
            assert_eq!(output.requested, if frame == 23. { MAPPER_A } else { 0 });
        }
        let mut t = c.targets[0].unwrap();
        for width in [0., 9.9, f32::NAN, f32::INFINITY] {
            t.body_half_width = width;
            assert!(!t.nearby(facing));
        }
        t.body_half_width = 10.7;
        assert!(!t.nearby(-facing));
        t.status = status::SLIP_WAIT;
        assert!(!t.nearby(facing));
    }
}

#[test]
fn changing_victim_can_be_missing_during_hitstop_but_a_stale_baseline_expires() {
    use kirby_assist_core::fighters::native_states::status;
    for (id, frame, expected) in [(2, 3., true), (3, 3., false), (2, 6., false)] {
        let mut c = context(status::ATTACK_LW3);
        c.frame = 3.;
        let mut tool = TripFollowup::default();
        tool.sample(true, baseline(c));
        c.stopped = true;
        tool.sample(true, TripContext { targets: Default::default(), ..c });
        c.frame = frame;
        let t = c.targets[0].as_mut().unwrap();
        t.status = status::SLIP_DAMAGE;
        t.id = id;
        t.hit_confirmed = false;
        assert_eq!(tool.sample(true, c).owned, 0);
        c.targets[0].as_mut().unwrap().hit_confirmed = true;
        assert_eq!(tool.sample(true, c).requested, 0);
        assert_eq!(tool.watching(), expected);
    }
}

#[test]
fn frame_three_trip_preserves_the_flicks_until_down_tilt_recovery() {
    use kirby_assist_core::fighters::native_states::status;
    let mut c = context(status::ATTACK_LW3);
    c.frame = 3.;
    c.smash_buffer_open = false;
    c.targets[0].as_mut().unwrap().status = status::SLIP_DAMAGE;
    let mut tool = TripFollowup::default();
    arm(&mut tool, c);
    for frame in 4..=22 {
        c.frame = frame as f32;
        assert_eq!(tool.sample(true, c).requested, 0);
        assert!(tool.watching());
    }
    c.smash_buffer_open = true;
    c.frame = 23.;
    assert_eq!(tool.sample(true, c).requested, MAPPER_A);
    c.status = status::ATTACK_S4_START;
    c.frame = 0.;
    assert_eq!(tool.sample(true, c).requested, 0);
    assert!(!tool.watching());
}

#[test]
fn only_fresh_nearby_grounded_hit_confirmed_trip_during_either_tilt_arms() {
    for tilt in [0x2a, 0x2c] {
        let c = context(tilt);
        let mut tool = TripFollowup::default();
        assert_eq!(tool.sample(true, c).owned, 0, "existing trip is not attributable");
        arm(&mut tool, c);
        assert_eq!(tool.sample(true, c).requested, 0);
        let press = tool.sample(true, TripContext { frame: 11.0, ..c });
        assert_eq!(press.requested, MAPPER_A);
        assert_eq!(press.stick, Some([-1.0, 0.0]));
    }
    for case in 0..9 {
        let c = context(0x2c);
        let mut tool = TripFollowup::default();
        tool.sample(true, baseline(c));
        let mut rejected = c;
        match case {
            0 => rejected.targets[0].as_mut().unwrap().hit_confirmed = false,
            1 => rejected.targets[0].as_mut().unwrap().relative_position[0] = -19.0,
            2 => rejected.targets[0].as_mut().unwrap().relative_position[0] = 8.0,
            3 => rejected.targets[0].as_mut().unwrap().relative_position[1] = 9.0,
            4 => rejected.targets[0].as_mut().unwrap().relative_position[0] = f32::NAN,
            5 => rejected.targets[0].as_mut().unwrap().grounded = false,
            6 => rejected.grounded = false,
            7 => rejected.status = 0,
            _ => rejected.targets[0].as_mut().unwrap().status = 0x47,
        }
        assert_eq!(tool.sample(true, rejected).owned, 0, "case {case}");
        assert!(!tool.watching());
    }
}
#[test]
fn unknown_target_status_cannot_establish_a_trip_baseline() {
    let c = context(0x2c);
    let mut before = baseline(c);
    before.targets[0].as_mut().unwrap().status = -1;
    let mut tool = TripFollowup::default();
    tool.sample(true, before);
    assert_eq!(tool.sample(true, c).owned, 0);
    assert!(!tool.watching());
}

#[test]
fn a_new_tilt_discards_the_previous_smash_and_requires_its_own_trip() {
    let original = context(0x2c);
    for next in [
        TripContext { frame: 1., ..original },
        TripContext { motion: 124, ..original },
        TripContext { status: 0x2a, ..original },
    ] {
        let mut tool = TripFollowup::default();
        arm(&mut tool, original);
        assert_eq!(tool.sample(true, next).requested, 0);
        assert!(!tool.watching());
        let later = TripContext { frame: next.frame + 1., ..next };
        assert_eq!(tool.sample(true, later).owned, 0);
        let fresh = TripContext { frame: next.frame + 3., ..next };
        arm(&mut tool, fresh);
    }
}

#[test]
fn rewound_tilt_cannot_inherit_non_trip_evidence_even_in_hitstop() {
    let original = context(0x2c);
    let mut tool = TripFollowup::default();
    tool.sample(true, baseline(original));
    let restart = TripContext { frame: 1., stopped: true, ..original };
    assert_eq!(tool.sample(true, restart).owned, 0);
    assert!(!tool.watching());
    assert_eq!(tool.sample(true, TripContext { frame: 2., ..original }).owned, 0);
}

#[test]
fn target_loss_recovery_replacement_range_and_facing_changes_cancel_without_resumption() {
    for case in 0..7 {
        let c = context(0x2c);
        let mut tool = TripFollowup::default();
        arm(&mut tool, c);
        let pressed = TripContext { frame: 11.0, ..c };
        assert_eq!(tool.sample(true, pressed).requested, MAPPER_A);
        let mut invalid = pressed;
        match case {
            0 => invalid.targets = Default::default(),
            1 => invalid.targets[0].as_mut().unwrap().status = 0,
            2 => invalid.targets[0].as_mut().unwrap().id = 3,
            3 => invalid.targets[0].as_mut().unwrap().relative_position[0] = -30.0,
            4 => invalid.facing = 1.0,
            5 => invalid.facing = f32::NAN,
            _ => invalid.targets[0].as_mut().unwrap().grounded = false,
        }
        assert_eq!(tool.sample(true, invalid).requested, 0);
        assert!(!tool.watching());
        for frame in 12..16 {
            assert_eq!(tool.sample(true, TripContext { frame: frame as f32, ..c }).owned, 0);
        }
    }
}
#[test]
fn retries_are_bounded_by_native_progress_and_release_permanently_for_spent_tilt() {
    let c = context(0x2c);
    let mut tool = TripFollowup::default();
    arm(&mut tool, c);
    let mut presses = 0;
    for frame in 11..40 {
        let next = TripContext { frame: frame as f32, ..c };
        let output = tool.sample(true, next);
        presses += usize::from(output.requested == MAPPER_A);
        assert_eq!(tool.sample(true, next), output);
        let stopped = TripContext { stopped: true, ..next };
        let paused = tool.sample(true, stopped);
        assert_eq!(paused.requested, 0);
        assert_eq!(paused.owned, output.owned);
        if tool.watching() {
            assert_eq!(paused.stick, Some([0.; 2]));
        }
        // Target evidence changes do not manufacture another native frame.
        let mut evidence = stopped;
        evidence.targets[0].as_mut().unwrap().hit_confirmed = false;
        assert_eq!(tool.sample(true, evidence), paused);
    }
    assert_eq!(presses, 6);
    assert!(!tool.watching());
    assert_eq!(tool.sample(true, TripContext { frame: 41.0, ..c }).owned, 0);
    // A genuinely new tilt may arm only after new non-trip -> trip evidence.
    tool.sample(true, TripContext { status: 0, frame: 0.0, ..c });
    arm(&mut tool, c);
}
#[test]
fn smash_startup_releases_and_damage_does_not_arm() {
    let c = context(0x2c);
    let mut tool = TripFollowup::default();
    arm(&mut tool, c);
    tool.sample(true, TripContext { frame: 11.0, ..c });
    let startup = TripContext {
        status: kirby_assist_core::fighters::native_states::status::ATTACK_S4_START, frame: 0.0, ..c
    };
    assert_eq!(tool.sample(true, startup).requested, 0);
    assert!(!tool.watching());
    assert_eq!(tool.sample(true, TripContext { frame: 1.0, ..startup }).owned, 0);
    let mut damage = c;
    damage.targets[0].as_mut().unwrap().status = 0x47;
    assert_eq!(TripFollowup::default().sample(true, damage).owned, 0);
}

#[path = "support/delay.rs"]
mod delay;

#[test]
fn delayed_trip_repeats_only_on_distinct_poses_and_releases_at_smash_startup() {
    use kirby_assist_core::fighters::native_states::status;
    for link in delay::links() {
        for tilt in [status::ATTACK_S3, status::ATTACK_LW3] {
            let c = context(tilt);
            let mut tool = TripFollowup::default();
            arm(&mut tool, c);
            let mut first = None;
            let mut previous = None;
            for (_, frame) in link.polls() {
                let started = first.is_some_and(|sent| frame >= sent + link.arrival());
                let pose = TripContext {
                    status: if started {
                        status::ATTACK_S4_START
                    } else {
                        tilt
                    },
                    frame: c.frame + f32::from(frame),
                    ..c
                };
                let out = tool.sample(true, pose);
                if started {
                    assert_eq!(out.requested, 0);
                    assert!(!tool.watching());
                    break;
                }
                if let Some((last_frame, last)) = previous {
                    if frame == last_frame {
                        assert_eq!(out, last);
                    }
                }
                if out.requested == MAPPER_A {
                    first.get_or_insert(frame);
                }
                previous = Some((frame, out));
            }
            assert_eq!(first, link.polls().map(|(_, n)| n).find(|&n| n > 0));
        }
    }
}

#[test]
fn confirmed_trip_can_cross_one_missing_victim_sample_before_the_buffer() {
    use kirby_assist_core::fighters::native_states::status;
    let mut c = context(status::ATTACK_LW3);
    c.smash_buffer_open = false;
    c.targets[0].as_mut().unwrap().status = status::SLIP_DAMAGE;
    for (missing, frame, id, expected) in [
        (1, 13., 2, MAPPER_A), (2, 13., 2, 0), (1, 14., 2, 0), (1, 13., 3, 0),
    ] {
        let mut tool = TripFollowup::default();
        arm(&mut tool, c);
        for frame in 1..=missing {
            let gap = TripContext { frame: c.frame + frame as f32, targets: Default::default(), ..c };
            assert_eq!(tool.sample(true, gap).requested, 0);
        }
        let mut ready = TripContext { frame, smash_buffer_open: true, ..c };
        ready.targets[0].as_mut().unwrap().id = id;
        assert_eq!(tool.sample(true, ready).requested, expected);
    }
}

#[test]
fn changing_victim_can_enter_slip_before_slip_damage() {
    use kirby_assist_core::fighters::native_states::status;
    let mut c = context(status::ATTACK_LW3);
    c.targets[0].as_mut().unwrap().status = status::SLIP;
    let mut tool = TripFollowup::default();
    tool.sample(true, baseline(c));
    tool.sample(true, TripContext { stopped: true, targets: Default::default(), ..c });
    assert_eq!(tool.sample(true, c).requested, 0);
    assert!(tool.watching());
    assert_eq!(tool.sample(true, TripContext { frame: 11., ..c }).requested, MAPPER_A);
}
