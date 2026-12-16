use super::*;

#[test]
fn configured_delivery_allowance_reaches_forecasts_without_changing_motion() {
    use crate::shared::observations::gameplay::NativeFighterPose;
    let pose = NativeFighterPose { motion_frame: 12., motion_rate: 0.5, ..Default::default() };
    for delay in [0., 1., 6.] {
        let context = pose.gameplay_context(delay);
        assert_eq!(context.input_delay, delay);
        assert_eq!(context.sequence_input_delay, delay);
        assert_eq!(context.motion_frame, pose.motion_frame);
        assert_eq!(context.motion_rate, pose.motion_rate);
    }
}


#[test]
fn recovery_uses_known_cancel_or_end_without_treating_invalid_clocks_as_ready() {
    use crate::shared::observations::gameplay::recovery_frames;
    assert_eq!(recovery_frames(12., 10., 0., 1.), Some(0.));
    assert_eq!(recovery_frames(12., f32::NAN, 10., 1.), Some(0.));
    assert_eq!(recovery_frames(4., f32::NAN, 10., 2.), Some(3.));
    assert_eq!(recovery_frames(4., 20., 10., 2.), Some(3.));
    assert_eq!(recovery_frames(4., 10., 20., 2.), Some(3.));
    assert_eq!(recovery_frames(4., 0., f32::NAN, 1.), None);
    for rate in [0., -1., f32::NAN] {
        assert_eq!(recovery_frames(12., 10., 8., rate), None);
    }
    assert_eq!(recovery_frames(f32::NAN, 10., 8., 1.), None);
}

/// Regression test for `motion_event_continuation_does_not_accept_rewinds_or_nan`.
#[test]
fn motion_event_continuation_does_not_accept_rewinds_or_nan() {
    let previous = (7, 2, 3, 5.0);
    assert!(same_motion_event(previous, (7, 2, 3, 5.0)));
    assert!(same_motion_event(previous, (7, 2, 3, 6.0)));
    assert!(!same_motion_event(previous, (7, 2, 3, 4.0)));
    assert!(!same_motion_event(previous, (7, 2, 3, f32::NAN)));
    assert!(!same_motion_event((7, 2, 3, f32::NAN), previous));
    assert!(!same_motion_event(previous, (8, 2, 3, 6.0)));
    assert!(!same_motion_event(previous, (7, 4, 3, 6.0)));
    assert!(!same_motion_event(previous, (7, 2, 4, 6.0)));
}

/// Regression test for `clock_reuses_polls_freezes_in_stop_and_accepts_loops_and_identity_changes`.
#[test]
fn clock_reuses_polls_freezes_in_stop_and_accepts_loops_and_identity_changes() {
    let mut clock = AnimationClock::default();
    let sample = AnimationSample {
        object: 1,
        status: crate::fighters::native_states::status::WAIT,
        kind: 1,
        frame: 5.0,
        auxiliary: 0.0,
    };
    let first = clock.observe(sample, false);
    for _ in 0..20 {
        assert_eq!(clock.observe(sample, false), first);
    }
    assert_eq!(clock.observe(sample, true), None);
    assert_eq!(clock.observe(sample, false), first);
    assert_ne!(
        clock.observe(
            AnimationSample {
                frame: 0.0,
                ..sample
            },
            false
        ),
        first
    );
    let loop_tick = clock.observe(sample, false);
    assert_ne!(
        clock.observe(
            AnimationSample {
                object: 2,
                ..sample
            },
            false
        ),
        loop_tick
    );
    assert_eq!(
        clock.observe(
            AnimationSample {
                frame: f32::NAN,
                ..sample
            },
            false
        ),
        None
    );
}
/// Regression test for `native_timer_advances_mash_in_a_frozen_pose_without_counting_mapper_polls`.
#[test]
fn native_timer_advances_mash_in_a_frozen_pose_without_counting_mapper_polls() {
    let mut clock = AnimationClock::default();
    let sample = AnimationSample {
        object: 1,
        status: crate::fighters::native_states::status::WALK,
        kind: 1,
        frame: 0.0,
        auxiliary: 30.0,
    };
    let first = clock.observe(sample, false);
    assert_eq!(clock.observe(sample, false), first);
    assert_ne!(
        clock.observe(
            AnimationSample {
                auxiliary: 29.0,
                ..sample
            },
            false
        ),
        first
    );
    assert_eq!(
        clock.observe(
            AnimationSample {
                auxiliary: f32::NAN,
                ..sample
            },
            false
        ),
        None
    );
}
