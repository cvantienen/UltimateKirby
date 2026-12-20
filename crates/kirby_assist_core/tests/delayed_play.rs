//! Deterministic mapper replay. A report sent on frame n can first change the
//! observed pose on n + delay + 1. A stall adds polls without native progress.
//! A skipped observation advances the pose without inventing any reports.
mod support;
use kirby_assist_core::{
    fighters::{
        fighter_kinds,
        fighter_tuning::Tuning,
        game_and_watch as gw, kirby, lucina,
        native_states::{
            situation::{AIR, GROUND},
            status,
        },
    },
    policies::{auto_spacing, counter, ledge_trump::LedgeTrump},
    shared::{
        native_input::{MAPPER_A, MAPPER_B},
        observations::gameplay::{GameplayContext, Opponent},
        timing::{AnimationSample, MOTION_ATTACK_AIR_F},
    },
};

#[path = "support/delay.rs"]
mod delay;
use delay::{links, Link};

impl Link {
    fn pose(self, frame: u8) -> GameplayContext {
        GameplayContext {
            input_delay: self.delay.into(),
            sequence_input_delay: self.delay.into(),
            can_control: true,
            can_tilt: true,
            can_down_tilt: true,
            situation: GROUND,
            ..support::actionable_context(frame.into(), status::WAIT)
        }
    }
}

fn animation(frame: u8, status: i32) -> AnimationSample {
    AnimationSample {
        object: 1,
        status,
        kind: 1,
        frame: frame.into(),
        auxiliary: 0.,
    }
}

#[test]
fn oil_panic_waits_for_delayed_turn_then_press_is_immediate_and_unique() {
    let mut tuning = Tuning::default();
    tuning.set("reflect_default", "true").unwrap();
    let base = gw::Config::for_fighter(gw::GAMEWATCH, tuning).unwrap();
    for link in links() {
        let cfg = base.with_input_delay(link.delay).unwrap();
        assert_eq!(cfg.with_input_delay(link.delay), Some(cfg));
        let mut policy = gw::Reflector::new();
        let mut pressed = false;
        for (tick, frame) in link.polls() {
            let facing = frame >= link.arrival();
            let c = gw::Context {
                kind: gw::GAMEWATCH,
                situation: GROUND,
                facing: if facing { -1. } else { 1. },
                can_special: true,
                gauge: 0.,
                stopped: false,
                animation: animation(frame, status::WAIT),
            };
            let shot = gw::Threat {
                id: 2,
                generation: 1,
                direction: -1.,
                in_frames: (cfg.horizon() - f32::from(frame)).max(0.),
            };
            let out = policy.sample(true, Some(cfg), c, Some(shot));
            assert_eq!(
                out.requested == MAPPER_B,
                facing && !pressed,
                "{link:?} frame {frame}"
            );
            if !facing {
                assert_eq!(out.stick, Some([-0.6, 0.]), "{link:?} frame {frame}");
            } else if !pressed {
                policy.mapped(tick);
                pressed = true;
            }
            policy.poll_receipt(tick);
        }
        assert!(pressed);
    }
}

#[test]
fn lucina_delayed_receipt_never_issues_a_second_special() {
    for link in links() {
        let mut cfg =
            lucina::Config::for_fighter(fighter_kinds::LUCINA, Tuning::default()).unwrap();
        cfg.input_delay = link.delay.into();
        let mut policy = lucina::Counter::new();
        for (tick, frame) in link.polls() {
            let started = frame >= link.arrival();
            let c = lucina::Context {
                kind: fighter_kinds::LUCINA,
                situation: GROUND,
                recovery_input: false,
                stopped: false,
                can_special: !started,
                animation: animation(
                    frame,
                    if started {
                        status::SPECIAL_LW
                    } else {
                        status::WAIT
                    },
                ),
            };
            let attack = counter::Threat {
                id: 2,
                motion: 2,
                status: status::ATTACK_AIR,
                frame: frame.into(),
                in_frames: (cfg.activation() - f32::from(frame)).max(0.),
            };
            let out = policy.sample(true, Some(cfg), c, Some(attack));
            assert_eq!(
                out.requested == MAPPER_B,
                tick == 0,
                "{link:?} frame {frame}"
            );
            if tick == 0 {
                policy.mapped();
            }
            policy.poll_receipt(tick);
            assert_eq!(
                policy.awaiting_receipt(),
                !started,
                "{link:?} frame {frame}"
            );
            if started {
                assert_eq!(policy.confirmed_target(), Some(2));
            }
        }
    }
}

#[test]
fn spacing_release_does_not_rearm_before_delivery_or_skip_first_legal_poke() {
    for link in links() {
        let mut spacing = auto_spacing::Spacing::default();
        let config = auto_spacing::Config {
            fighter_kind: fighter_kinds::LUCINA,
            ..Default::default()
        };
        let enemy = Opponent {
            id: 2,
            status: status::WAIT,
            situation: GROUND,
            position: [18., 0.],
            vulnerable: true,
            vulnerable_in: Some(0.),
            actionable_in: Some(0.),
            attack_active: Some(false),
            ..Default::default()
        };
        for (tick, frame) in link.polls() {
            let out = spacing.sample(tick, true, config, link.pose(frame), Some(enemy));
            let due = tick > 1 && frame >= link.arrival();
            assert_eq!(out.attack, tick == 0 || due, "{link:?} frame {frame}");
            spacing.mapped(tick);
            if due {
                break;
            }
        }
    }
}

#[test]
fn frozen_landing_releases_the_first_kirby_smash_on_thaw() {
    for link in links() {
        let mut fair = kirby::FairFollowup::default();
        let hit = kirby::FairContext {
            object: 1,
            kirby: true,
            status: status::ATTACK_AIR,
            motion: MOTION_ATTACK_AIR_F,
            frame: 10.,
            rate: 1.,
            grounded: false,
            stopped: false,
            facing: 1.,
            hit_now: true,
        };
        fair.sample(true, hit);
        let landing = kirby::FairContext {
            grounded: true,
            status: status::LANDING_ATTACK_AIR,
            motion: 2,
            frame: link.skip.into(),
            hit_now: false,
            ..hit
        };
        for _ in 0..=link.stall {
            assert_eq!(
                fair.sample(
                    true,
                    kirby::FairContext {
                        stopped: true,
                        ..landing
                    }
                )
                .requested,
                0
            );
        }
        let press = fair.sample(true, landing);
        assert_eq!(press.requested, MAPPER_A, "{link:?}");
        assert_eq!(fair.sample(true, landing), press);
        let pause = kirby::FairContext {
            stopped: true,
            ..landing
        };
        assert_eq!(fair.sample(true, pause).requested, 0);
        assert_eq!(fair.sample(true, landing).requested, 0);
        let start = kirby::FairContext {
            status: status::ATTACK_S4_START,
            frame: link.delay.into(),
            ..landing
        };
        assert_eq!(fair.sample(true, start).requested, 0);
    }
}

#[test]
fn trump_releases_down_at_first_distinct_fall_pose_then_releases_on_catch() {
    for link in links() {
        let mut trump = LedgeTrump::default();
        let mut down = None;
        for (tick, frame) in link.polls() {
            let mut c = link.pose(frame);
            if frame >= link.arrival() {
                c.status = status::FALL;
                c.situation = AIR;
            }
            let stick = trump.sample(true, tick, true, c, Some([4., 0.])).stick;
            if c.situation == GROUND {
                assert!(stick.is_some_and(|s| s[0] > 0.));
            } else if down.is_none() || down == Some(frame) {
                assert_eq!(stick, Some([-1., -1.]));
                down = Some(frame);
            } else {
                assert_eq!(stick, Some([-1., 0.]));
                c.status = status::CLIFF_CATCH_MOVE;
                assert_eq!(trump.sample(true, tick, true, c, None).stick, None);
                break;
            }
        }
        assert!(down.is_some());
    }
}

#[test]
fn ledge_options_keep_both_inputs_in_order_across_missing_release_frames() {
    use kirby_assist_core::{
        config::settings::AssistSettings,
        fighters::fighter_profiles::presets::PresetSlot,
        policies::ledge_trap::{LedgeTrap, LedgeVisits},
        sequence_config::Catalog,
    };
    let seq = Catalog::parse("[kirby.neutral.replay]\nstart_delay=0\nactions=a:2,wait:1,b:1")
        .unwrap()
        .entries()[0]
        .sequence;
    for link in links() {
        for (slot, option) in [
            (PresetSlot::Neutral, status::CLIFF_CLIMB),
            (PresetSlot::Roll, status::CLIFF_ESCAPE),
            (PresetSlot::Attack, status::CLIFF_ATTACK),
            (PresetSlot::Jump, status::CLIFF_JUMP1),
            (PresetSlot::Drop, status::FALL),
        ] {
            let mut settings = AssistSettings {
                enabled: true,
                drop_defense: true,
                ..Default::default()
            };
            settings.sequence_overrides[slot as usize] = Some(seq);
            let mut trap = LedgeTrap::default();
            let mut visits = LedgeVisits::new();
            let mut edges = Vec::new();
            let mut last = 0;
            for (tick, frame) in link.polls() {
                let enemy = Opponent {
                    previous_status: status::CLIFF_WAIT,
                    situation: if option == status::FALL { AIR } else { GROUND },
                    ..support::vulnerable_opponent(frame.into(), option)
                };
                let out = trap.sample_with_visits(
                    &mut visits,
                    settings,
                    tick,
                    link.pose(frame),
                    Some(enemy),
                );
                if last != out.requested {
                    edges.push(out.requested);
                    last = out.requested;
                }
            }
            assert_eq!(edges, [MAPPER_A, 0, MAPPER_B, 0], "{link:?} {slot:?}");
        }
    }
}

#[test]
fn grounded_assists_yield_on_the_first_delayed_takeoff_observation() {
    use kirby_assist_core::{
        manual_controls::{
            turbo_movement_allowed, DashPivotAssist, ManualContext, ManualJumpFence, TurboState,
        },
        policies::posture::Posture,
        shared::timing::AnimationClock,
    };
    for link in links() {
        let mut fence = ManualJumpFence::new();
        let mut clock = AnimationClock::new();
        let mut turbo = TurboState::default();
        let mut pivot = DashPivotAssist::default();
        let mut posture = Posture;
        for (tick, frame) in link.polls() {
            let air = frame >= link.arrival();
            let mut c = link.pose(frame);
            if air {
                c.situation = AIR;
                c.status = status::JUMP;
            }
            assert_eq!(
                fence.sample(1, 6, tick == 0, c),
                !air,
                "{link:?} frame {frame}"
            );
            let native = clock.observe(animation(frame, c.status), false).unwrap();
            let moving = turbo_movement_allowed(c.status, c.situation, false);
            let output = turbo.sample_teabag(Default::default(), tick, true, 1., true, moving);
            assert_eq!(output.stick.is_some(), !air);
            assert_eq!(
                turbo.sample_teabag(Default::default(), tick, true, 1., true, moving),
                output
            );
            let manual = ManualContext {
                status: c.status,
                situation: c.situation,
                motion: 1,
                frame: frame.into(),
                rate: 1.,
                stopped: false,
                facing: 1.,
            };
            assert_eq!(
                Posture::idle_crouch(0, [0.; 2], [0.; 2], manual)
                    .stick
                    .is_some(),
                !air
            );
            let tilt = posture.sample_controls(
                true,
                false,
                true,
                0,
                [0.; 2],
                [0., -1.],
                Some(-1.),
                manual,
            );
            assert_eq!(tilt.stick.is_some(), !air);
            let dash = if air { status::JUMP } else { status::DASH };
            let stick = if frame == 0 { [1., 0.] } else { [-1., 0.] };
            let turn = pivot.sample(native, dash, c.situation, false, stick);
            if air {
                assert_eq!(turn.stick, None);
            }
            assert_eq!(pivot.sample(native, dash, c.situation, false, stick), turn);
        }
    }
}

#[test]
fn stalled_clatter_and_guard_tail_only_advance_on_observed_progress() {
    use kirby_assist_core::{
        live_input::{LiveSettings, RawAutoControls},
        policies::autopilot_guard::{GuardClock, GuardHold, IncomingAssessment},
        shared::timing::AnimationClock,
    };
    let settings = LiveSettings {
        auto_mash: true,
        ..Default::default()
    };
    for link in links() {
        let mut mash = RawAutoControls::default();
        let mut clock = AnimationClock::new();
        let mut guard = GuardHold::new();
        let mut previous = None;
        for (_, frame) in link.polls() {
            let pose = AnimationSample {
                auxiliary: 40. - f32::from(frame),
                ..animation(0, status::BURY)
            };
            let native = clock.observe(pose, false).unwrap();
            mash.update(settings, native, 1, true);
            let direction = mash.mash_stick().unwrap();
            if let Some((prior, stick)) = previous {
                assert_eq!(stick == direction, prior == frame);
            }
            previous = Some((frame, direction));
            let frozen = GuardClock {
                status: status::GUARD,
                motion: 1,
                frame: 0.,
                rate: 0.,
                stopped: false,
            };
            let attacker = GuardClock {
                status: status::ATTACK,
                motion: 2,
                rate: 1.,
                frame: frame.into(),
                ..frozen
            };
            let incoming = IncomingAssessment::PredictedStrike {
                source: 2,
                time: f32::from(link.delay) + 4.,
            };
            let threat = frame == 0 && incoming.imminent(link.delay.into());
            assert_eq!(
                guard.sample_with_progress(true, threat, frozen, 4., Some((2, attacker))),
                frame < 4
            );
        }
    }
}

#[test]
fn delayed_grabs_block_competing_specials_but_never_block_safety() {
    use kirby_assist_core::{
        policies::grab_handoff::GrabHandoff,
        shared::controller::action_owner::{ActionOwnership, Intent, Owner},
    };
    let intent = |owner| Intent {
        owner,
        present: true,
        committed: true,
    };
    for link in links() {
        let mut wait = GrabHandoff::new();
        let mut control = ActionOwnership::new();
        for (tick, frame) in link.polls() {
            let mut c = link.pose(frame);
            let arrived = frame >= link.arrival();
            if arrived {
                c.status = status::CATCH;
            }
            wait.observe_native(true, Some(c));
            wait.mapped_for(
                tick,
                Some(Owner::OutOfShield),
                Some(2),
                tick == 0,
                false,
                true,
            );
            assert_eq!(wait.pending(), !arrived);
            control.set_grab_wait(wait.pending());
            if arrived {
                break;
            }
            assert_eq!(
                control.select(true, &[intent(Owner::Reflect), intent(Owner::RollRead)]),
                None
            );
            assert_eq!(
                control.select(true, &[intent(Owner::Safety), intent(Owner::RollRead)]),
                Some(Owner::Safety)
            );
        }
        assert_eq!(
            control.select(true, &[intent(Owner::RollRead)]),
            Some(Owner::RollRead)
        );
    }
}

#[test]
fn safety_preempts_every_owner_at_first_observation_and_releases_cleanly() {
    use kirby_assist_core::shared::controller::action_owner::{ActionOwnership, Intent, Owner::*};
    let intent = |owner| Intent {
        owner,
        present: true,
        committed: true,
    };
    for owner in [
        GrabDodge,
        OptionRead,
        Trip,
        Fair,
        Trump,
        Ledge,
        RollRead,
        Defense,
        Turbo,
        Posture,
        OutOfShield,
        Reflect,
        Counter,
        Spacing,
    ] {
        for link in links() {
            let mut control = ActionOwnership::new();
            control.set_counter_watch(true);
            for (_, frame) in link.polls() {
                if frame < link.arrival() {
                    assert_eq!(control.select(true, &[intent(owner)]), Some(owner));
                } else {
                    assert_eq!(
                        control.select(true, &[intent(owner), intent(Safety)]),
                        Some(Safety)
                    );
                    assert_eq!(
                        control.select(true, &[intent(Safety), intent(owner)]),
                        Some(Safety)
                    );
                    assert_eq!(control.select(true, &[]), None);
                    assert_eq!(control.current_owner(), None);
                    break;
                }
            }
        }
    }
}

#[test]
fn rear_projectile_forecast_budgets_both_queued_reports_without_early_front_inputs() {
    use kirby_assist_core::shared::observations::projectile_geometry::Hitbox;
    let mut tuning = Tuning::default();
    tuning.set("reflect_default", "true").unwrap();
    let base = gw::Config::for_fighter(gw::GAMEWATCH, tuning).unwrap();
    for delay in 1..=12 {
        let cfg = base.with_input_delay(delay).unwrap();
        let time = cfg.horizon() + f32::from(delay) - 0.25;
        let predict = |facing, elapsed: f32| {
            let point = [-(cfg.half_width + 1. + time - elapsed), 6., 0.];
            let shot = Hitbox {
                start: point,
                end: point,
                radius: 1.,
                velocity: [1., 0.],
            };
            gw::predict(cfg, [0.; 3], [0.; 2], facing, 2, shot, true, false)
        };
        assert!(predict(-1., 0.).is_none());
        let mut policy = gw::Reflector::new();
        for frame in 0..=delay + 1 {
            let turned = frame > delay;
            let facing = if turned { -1. } else { 1. };
            let context = gw::Context {
                kind: gw::GAMEWATCH,
                situation: GROUND,
                facing,
                can_special: true,
                gauge: 0.,
                stopped: false,
                animation: animation(frame, status::WAIT),
            };
            let shot = predict(facing, frame.into());
            let report = policy.sample(true, Some(cfg), context, shot);
            if turned {
                assert_eq!(report.requested, MAPPER_B);
                assert!(shot.unwrap().in_frames >= cfg.startup + f32::from(delay));
            } else {
                assert_eq!(
                    report.stick,
                    Some([-0.6, 0.]),
                    "delay {delay}, frame {frame}"
                );
            }
        }
    }
}

#[test]
fn ledge_walk_brakes_for_reports_in_flight_and_always_permits_retreat() {
    use kirby_assist_core::{
        manual_controls::stop_walk_at_ledge_with_delay, policies::ledge_trap::LedgeSpot,
    };
    for link in links() {
        for inward in [-1., 1.] {
            let spot = LedgeSpot {
                edge: [0.; 2],
                inward,
            };
            let velocity = [-inward, 0.];
            for (_, frame) in link.polls() {
                let clearance = 15. + f32::from(link.delay) - f32::from(frame);
                let position = [inward * clearance, 0.];
                let walk = |x| {
                    stop_walk_at_ledge_with_delay([x, 0.], position, velocity, spot, 8., link.delay)
                };
                assert_eq!(walk(inward * 0.4), [inward * 0.4, 0.]);
                let expected = if frame >= 4 { 0. } else { -inward * 0.4 };
                assert_eq!(
                    walk(-inward * 0.4),
                    [expected, 0.],
                    "{link:?} frame {frame}"
                );
            }
        }
    }
}
