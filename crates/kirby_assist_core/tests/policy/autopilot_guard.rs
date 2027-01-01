#[test]
fn guard_tail_bridges_gaps_in_native_frames_and_release_cancels_immediately() {
    use kirby_assist_core::assistance::autopilot_guard::{GuardClock, GuardHold};
    let clock = |frame| GuardClock {
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion: 123,
        frame,
        rate: 1.,
        stopped: false,
    };
    let mut hold = GuardHold::default();
    assert!(hold.sample(true, true, clock(0.)));
    for _ in 0..100 {
        assert!(hold.sample(true, false, clock(0.)));
    }
    assert!(hold.sample(true, false, clock(1.)));
    assert!(hold.sample(
        true,
        false,
        GuardClock {
            stopped: true,
            ..clock(1.)
        }
    ));
    assert!(hold.sample(true, false, clock(3.)));
    assert!(!hold.sample(true, false, clock(4.)));
    assert!(hold.sample(true, true, clock(5.)));
    assert!(
        !hold.sample(false, true, clock(5.)),
        "release/readiness/cancellation wins"
    );
    assert!(!hold.sample(true, false, clock(6.)));
}

#[test]
fn stationary_guard_and_enemy_cannot_renew_an_ended_threat() {
    use kirby_assist_core::assistance::autopilot_guard::{GuardClock, GuardHold};
    let own = GuardClock {
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion: 123,
        frame: 10.,
        rate: 0.,
        stopped: false,
    };
    let enemy = Some((
        7,
        GuardClock {
            status: kirby_assist_core::fighters::native_states::status::WAIT,
            motion: 456,
            rate: 1.,
            ..own
        },
    ));
    let mut hold = GuardHold::default();
    assert!(hold.sample_with_progress(true, true, own, 4., enemy));
    assert!(hold.sample_with_progress(true, true, own, 4., enemy));
    assert!(hold.sample_with_progress(true, false, own, 4., enemy));
    for frame in 11..14 {
        let progress = enemy.map(|(id, clock)| {
            (
                id,
                GuardClock {
                    frame: frame as f32,
                    ..clock
                },
            )
        });
        assert!(hold.sample_with_progress(true, false, own, 4., progress));
    }
    let expired = enemy.map(|(id, clock)| {
        (
            id,
            GuardClock {
                frame: 14.,
                ..clock
            },
        )
    });
    assert!(!hold.sample_with_progress(true, false, own, 4., expired));
    let stun = GuardClock {
        status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        ..own
    };
    assert!(hold.sample_with_progress(true, false, stun, 4., enemy));
    assert!(!hold.sample_with_progress(false, true, own, 4., enemy));
    assert!(!hold.sample_with_progress(true, false, own, 4., enemy));
}

#[test]
fn missing_guard_clock_only_bridges_progress_from_the_same_source() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::assistance::autopilot_guard::{GuardClock, GuardHold};
    let own = GuardClock { status: status::GUARD, motion: 1, frame: 3., rate: 1., stopped: false };
    let enemy = |id, frame| Some((id, GuardClock { status: status::ATTACK, frame, ..own }));
    for id in [7, 8] {
        let mut hold = GuardHold::new();
        assert!(hold.sample_with_progress(true, true, own, 4., enemy(7, 1.)));
        hold.begin_update();
        assert!(hold.sample_with_progress(true, false, own, 4., None));
        hold.begin_update();
        assert_eq!(hold.sample_with_progress(true, false, own, 4., enemy(id, 6.)), id != 7);
        if id == 7 {
            assert_eq!(hold.clock_source(), None);
        }
    }
}

#[test]
fn unknown_or_rewound_clocks_do_not_leave_a_shield_latched() {
    use kirby_assist_core::assistance::autopilot_guard::{GuardClock, GuardHold};
    let c = GuardClock {
        status: kirby_assist_core::fighters::native_states::GUARD,
        motion: 123,
        frame: 10.,
        rate: 1.,
        stopped: false,
    };
    let mut hold = GuardHold::default();
    assert!(hold.sample(true, true, c));
    assert!(!hold.sample(true, false, GuardClock { frame: 0., ..c }));
    assert!(hold.sample(true, true, c));
    assert!(!hold.sample(
        true,
        false,
        GuardClock {
            motion: kirby_assist_core::shared::timing::NO_MOTION_KIND,
            ..c
        }
    ));
}
