mod tests {
    use super::*;

    #[test]
    fn unavailable_stopped_pose_does_not_invent_an_update_on_thaw() {
        let mut clock = NativeAttempt::new();
        let mut c = GameplayContext {
            motion_kind: 123, motion_frame: 5., motion_rate: 1., ..Default::default()
        };
        clock.advance_pause(c, None, 60);
        clock.advance_pause(GameplayContext { stopped: true, motion_kind: 0, ..c }, None, 60);
        clock.advance_pause(c, None, 60);
        assert_eq!(clock.elapsed(), 0.);
        c.motion_frame += 1.;
        clock.advance_pause(c, None, 60);
        assert_eq!(clock.elapsed(), 1.);
    }

    #[test]
    fn moving_pose_rebases_after_hitstop_without_charging_the_observation_gap() {
        let mut clock = NativeAttempt::default();
        let mut ctx = GameplayContext {
            motion_kind: 123,
            motion_frame: 10.,
            motion_rate: 1.,
            ..GameplayContext { gameplay: true, held: true, can_act: true, can_control: true, facing: 1., safe_ground: [true; 2], ..Default::default() }
        };
        clock.advance_pause(ctx, None, 60);
        ctx.motion_frame = 11.;
        clock.advance_pause(ctx, None, 60);
        assert_eq!(clock.elapsed(), 1.);
        ctx.stopped = true;
        ctx.motion_frame = 14.;
        clock.advance_pause(ctx, None, 60);
        ctx.stopped = false;
        ctx.motion_frame = 14.;
        clock.advance_pause(ctx, None, 60);
        assert_eq!(clock.elapsed(), 1.);
        ctx.motion_frame = 15.;
        clock.advance_pause(ctx, None, 60);
        assert_eq!(clock.elapsed(), 2.);
        assert!(!clock.expired);
    }

    #[test]
    fn stationary_poses_use_opponent_frames_without_counting_duplicates_or_hitstop() {
        for status in [
            crate::fighters::native_states::status::WAIT,
            crate::fighters::native_states::GUARD_ON,
            crate::fighters::native_states::GUARD,
            crate::fighters::native_states::status::OTTOTTO,
            crate::fighters::native_states::status::OTTOTTO_WAIT,
        ] {
            let mut clock = NativeAttempt::default();
            let ctx = GameplayContext {
                status,
                motion_kind: 123,
                motion_frame: 20.0,
                motion_rate: 1.0,
                ..GameplayContext { gameplay: true, held: true, can_act: true, can_control: true, facing: 1., safe_ground: [true; 2], ..Default::default() }
            };
            let opponent = |frame| {
                Some(Opponent {
                    motion: Some(crate::shared::observations::gameplay::MotionTiming {
                        kind: 456,
                        frame,
                        rate: 1.0,
                        remaining: None,
                    }),
                    ..Opponent { id: 2, status: crate::fighters::native_states::status::CLIFF_CLIMB, position: [5., 0.], ..Default::default() }
                })
            };
            clock.advance_pause(ctx, opponent(0.0), 60);
            clock.advance_pause(ctx, opponent(1.0), 60);
            assert_eq!(clock.elapsed(), 1.0);
            for _ in 0..20 {
                clock.advance_pause(ctx, opponent(1.0), 60);
            }
            assert_eq!(clock.elapsed(), 1.0);
            clock.advance_pause(
                GameplayContext {
                    stopped: true,
                    ..ctx
                },
                opponent(5.0),
                60,
            );
            clock.advance_pause(ctx, opponent(5.0), 60);
            assert_eq!(clock.elapsed(), 1.0);
            clock.advance_pause(ctx, opponent(6.0), 60);
            assert_eq!(clock.elapsed(), 2.0);
            // Returning to a progressing pose must not add both clocks.
            clock.advance_pause(
                GameplayContext {
                    motion_frame: 21.0,
                    ..ctx
                },
                opponent(7.0),
                60,
            );
            assert_eq!(clock.elapsed(), 3.0);
            assert!(!clock.expired);
        }
        assert!(super::super::needs_opponent_clock(0, 0.0));
        assert!(super::super::needs_opponent_clock(0, 1.0));
        assert!(!super::super::needs_opponent_clock(
            crate::fighters::native_states::status::FALL,
            1.0
        ));
    }
}

#[cfg(test)]
mod relocation_regressions {
    use super::*;

    #[test]
    fn native_attempt_preserves_one_frame_rewind_and_transition_semantics() {
        let mut clock = NativeAttempt::new();
        let mut c = GameplayContext { status: 1, motion_kind: 123,
            motion_frame: 10., motion_rate: 1., ..Default::default() };
        clock.advance_pause(c, None, 60);
        c.motion_frame = 2.;
        clock.advance_pause(c, None, 60);
        assert_eq!(clock.elapsed(), 1.);
        c.motion_kind = 456;
        clock.advance_pause(c, None, 60);
        assert_eq!(clock.elapsed(), 2.);
        clock.advance_pause(c, None, 60);
        assert_eq!(clock.elapsed(), 2.);
    }
}
