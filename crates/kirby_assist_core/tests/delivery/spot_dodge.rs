use crate::support::{FIXTURE_KIND, FIXTURE_NAME};
use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput};
use kirby_assist_core::shared::native_input::{ButtonTrace, MAPPER_A, MAPPER_B, MAPPER_ZR};
use kirby_assist_core::assistance::spot_dodge::{Context, ESCAPE, GrabForecast, SpotDodge, Target, contact};
fn context(frame: f32) -> Context {
    Context {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion: 1,
        frame,
        rate: 1.0,
        stopped: false,
        can_spot_dodge: true,
        position: [0.0; 2],
        velocity: [0.0; 2],
    }
}
fn target() -> Target {
    Target {
        id: 2,
        status: kirby_assist_core::fighters::native_states::CATCH,
        motion: 2,
        frame: 2.0,
        rate: 1.0,
        position: [10.0, 0.0],
        velocity: [0.0; 2],
        facing: -1.0,
        forecast: GrabForecast::Contact(0.),
        first: 6,
        last: 7,
        reach: 12.0,
    }
}
fn roster(t: Target) -> [Option<Target>; 8] {
    let mut out = [None; 8];
    out[0] = Some(t);
    out
}

#[test]
fn grab_defense_considers_the_last_native_fighter_slot() {
    use kirby_assist_core::assistance::spot_dodge::GrabTargets;

    let mut targets: GrabTargets = std::array::from_fn(|slot| Some(Target {
        id: slot as u32 + 2,
        forecast: GrabForecast::NoContact,
        ..target()
    }));
    let last = targets.last_mut().unwrap().as_mut().unwrap();
    last.forecast = GrabForecast::Contact(1.);
    let mut dodge = SpotDodge::default();
    let report = dodge.sample_with_lookahead(true, context(0.), targets, 4.);
    assert_eq!(dodge.target(), Some(targets.last().unwrap().unwrap().id));
    assert_eq!(report.requested, MAPPER_ZR);
}
#[test]
fn spacing_yields_only_to_measured_grab_contact_and_resumes_after_dodge() {
    use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
    use kirby_assist_core::assistance::auto_spacing::{Config, Spacing};
    use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
    use kirby_assist_core::fighters::native_states::{situation, status};
    let mut ownership = ActionOwnership::new();
    ownership.set_l_mode_hold(Some(Owner::Spacing));
    ownership.set_automatic_suspended(true);
    let intent = |owner| Intent { owner, present: true, committed: true };
    assert_eq!(ownership.select(true, &[intent(Owner::Spacing)]), Some(Owner::Spacing));
    let mut spacing = Spacing::with_coverage(|_, _, _, _| Some([[0., 20.], [-12., 12.]]));
    let own = GameplayContext { gameplay: true, situation: situation::AIR, status: status::FALL,
        facing: 1., can_air_attack: true, can_control: true,
        air_physics: kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.08, 1.5),
        ..Default::default() };
    let enemy = Some(Opponent { id: 2, position: [10., 0.], vulnerable: true,
        vulnerable_in: Some(0.), actionable_in: Some(120.), attack_active: Some(false),
        ..Default::default() });
    let config = Config { fighter_kind: FIXTURE_KIND, ..Default::default() };
    let attack = spacing.sample(1, true, config, own, enemy);
    assert!(attack.attack);
    assert_eq!(attack.controller.requested, MAPPER_A);
    assert_eq!(attack.controller.stick, None, "preserve physical aerial drift");
    spacing.mapped(1);
    let mut dodge = SpotDodge::default();
    let estimate = Target { forecast: GrabForecast::Estimate, ..target() };
    let miss = dodge.sample(ownership.allows(Owner::GrabDodge), context(1.), roster(estimate));
    assert_eq!(miss, ControllerOutput::default());
    assert_eq!(dodge.target(), None);
    let out = dodge.sample(ownership.allows(Owner::GrabDodge), context(2.), roster(target()));
    assert_eq!(out.requested, MAPPER_ZR);
    assert_eq!(out.stick, Some([0., -1.]));
    assert_eq!(ownership.select(true, &[intent(Owner::Spacing), intent(Owner::GrabDodge)]),
        Some(Owner::GrabDodge));
    ownership.set_l_mode_hold(Some(Owner::Spacing));
    dodge.mapped_dodge(2, target().id);
    dodge.suspend_response();
    assert!(dodge.target().is_some(), "suspending punishes must retain the defensive request");
    assert_eq!(dodge.sample(true, Context { status: ESCAPE, ..context(3.) }, roster(target())),
        ControllerOutput::default());
    dodge.suspend_response();
    assert!(!dodge.punish_pending());
    ownership.release(Owner::GrabDodge);
    assert_eq!(ownership.select(true, &[intent(Owner::Spacing)]), Some(Owner::Spacing));
    let ground = GameplayContext {
        situation: situation::GROUND, status: status::WAIT, can_tilt: true,
        safe_ground: [true; 2], ..own
    };
    let resumed = spacing.sample(4, true, config, ground, enemy);
    assert!(!resumed.attack);
    assert_eq!(resumed.controller.stick, None, "release attack without moving");
    spacing.mapped(4);
    assert!(spacing.sample(5, true, config, ground, enemy).attack);
}

#[test]
fn catalog_reach_cannot_create_or_veto_measured_contact() {
    let distant = Target { position: [75., 0.], reach: 80., forecast: GrabForecast::Estimate, ..target() };
    assert_eq!(contact(context(0.), distant), None);
    let live = Target { reach: 0., forecast: GrabForecast::Contact(1.), ..distant };
    assert_eq!(contact(context(0.), live), Some(1.));
}

#[test]
fn grab_defense_requires_native_readiness_and_returns_to_spacing() {
    use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
    let mut ownership = ActionOwnership::new();
    let intent = |owner| Intent { owner, present: true, committed: true };
    ownership.set_automatic_suspended(true);
    ownership.select(true, &[intent(Owner::Spacing)]);
    let mut dodge = SpotDodge::default();
    assert_eq!(dodge.sample(ownership.allows(Owner::GrabDodge), Context {
        status: kirby_assist_core::fighters::native_states::status::SPECIAL_LW,
        can_spot_dodge: false, ..context(1.) }, roster(target())), ControllerOutput::default());
    let output = dodge.sample(ownership.allows(Owner::GrabDodge), context(2.), roster(target()));
    assert_eq!(output.requested, MAPPER_ZR);
    assert_eq!(output.stick, Some([0., -1.]));
    assert_eq!(ownership.select(true, &[intent(Owner::Spacing), intent(Owner::GrabDodge)]),
        Some(Owner::GrabDodge));
    dodge.suspend_response();
    assert!(dodge.target().is_some());
    dodge.sample(true, Context { status: ESCAPE, ..context(3.) }, roster(target()));
    dodge.suspend_response();
    assert!(!dodge.punish_pending());
    ownership.release(Owner::GrabDodge);
    assert_eq!(ownership.select(true, &[intent(Owner::Spacing)]), Some(Owner::Spacing));
}

#[test]
fn duplicate_delivery_poll_preserves_guard_until_native_progress() {
    use kirby_assist_core::assistance::spot_dodge::{delivery_lookahead, Runtime};
    for invalid in [f32::NAN, f32::INFINITY, -1., 9.] {
        let horizon = delivery_lookahead(invalid, 6);
        assert_eq!(SpotDodge::default().sample_with_lookahead(
            true, context(0.), roster(target()), horizon,
        ).owned, 0);
    }
    assert_eq!(delivery_lookahead(5., 2), 7.);
    assert_eq!(delivery_lookahead(6., 12), 8.);
    let mut runtime = Runtime::new();
    runtime.evaluate(|d| d.sample(true, context(0.), roster(target())));
    runtime.acknowledge_dodge(1, false, None, Some((1, target().id)));
    assert_eq!(runtime.output().requested, MAPPER_ZR);
    runtime.acknowledge_dodge(2, true, None, Some((2, target().id)));
    assert_eq!(runtime.output().requested, MAPPER_ZR);
    assert_eq!(runtime.output().stick, Some([0., -1.]));
    assert!(!runtime.policy().unwrap().punish_pending());
    runtime.evaluate(|d| d.sample(true, Context { status: ESCAPE, ..context(1.) }, roster(target())));
    assert!(runtime.policy().unwrap().punish_pending());
}

#[test]
fn new_grab_interrupts_a_pending_punish_only_when_it_can_be_dodged() {
    let mut tool = SpotDodge::default();
    tool.sample(true, context(1.), roster(target()));
    tool.mapped_dodge(1, target().id);
    tool.sample(true, Context { status: ESCAPE, ..context(2.) }, roster(target()));
    assert!(tool.punish_pending());

    let next = Target { id: 3, ..target() };
    let unavailable = Context { can_spot_dodge: false, ..context(3.) };
    assert_eq!(tool.sample(true, unavailable, roster(next)).requested, 0);
    assert!(tool.punish_pending());
    let out = tool.sample(true, context(4.), roster(next));
    assert_eq!(out.requested, MAPPER_ZR);
    assert_eq!(tool.target(), Some(next.id));
    assert!(!tool.punish_pending());
}

#[test]
fn unrelated_native_dodge_does_not_authorize_a_grab_punish() {
    let mut tool = SpotDodge::default();
    assert_eq!(tool.sample(true, context(1.), roster(target())).requested, MAPPER_ZR);
    tool.sample(true, Context { status: ESCAPE, ..context(2.) }, roster(target()));
    assert!(!tool.punish_pending());

    let mut delivered = SpotDodge::default();
    delivered.sample(true, context(1.), roster(target()));
    delivered.mapped_dodge(1, target().id);
    delivered.sample(true, Context { status: ESCAPE, ..context(2.) }, roster(target()));
    assert!(delivered.punish_pending());
}

#[test]
fn jump_startup_never_buffers_down_guard() {
    for ready in [false, true] {
        let mut tool = SpotDodge::default();
        let out = tool.sample(true, Context {
            status: kirby_assist_core::fighters::native_states::status::JUMP_SQUAT,
            can_spot_dodge: ready,
            ..context(0.0)
        }, roster(Target { frame: 5.0, ..target() }));
        assert_eq!(out, ControllerOutput::default());
    }
}

#[test]
fn released_dodge_never_reflicks_when_a_frozen_pose_returns() {
    for (stopped, rate) in [(false, 1.), (true, 1.), (true, 0.)] {
        let mut dodge = SpotDodge::default();
        let c = context(2.);
        let t = target();
        assert_eq!(dodge.sample(true, c, roster(t)).requested, MAPPER_ZR);
        dodge.mapped_dodge(1, t.id);
        let pause = Context { stopped, rate, can_spot_dodge: false, ..c };
        assert_eq!(dodge.sample(true, pause, roster(t)).requested, 0);
        assert_eq!(dodge.sample(true, c, roster(t)).requested, 0);
        assert_eq!(dodge.target(), Some(t.id));
    }
}

#[test]
fn first_legal_dodge_uses_the_current_threat_after_idle_or_a_target_change() {
    let mut dodge = SpotDodge::default();
    dodge.sample(true, context(1.), [None; 8]);
    let first = target();
    assert_eq!(dodge.sample(true, context(21.), roster(first)).requested, MAPPER_ZR);
    let second = Target { id: 3, ..first };
    assert_eq!(dodge.sample(true, context(22.), roster(second)).requested, MAPPER_ZR);
    assert_eq!(dodge.target(), Some(second.id));
    dodge.mapped_dodge(2, second.id);
    assert_eq!(dodge.sample(true, context(23.), roster(first)).requested, 0);
    assert_eq!(dodge.target(), Some(second.id));
}

#[test]
fn target_first_readiness_preserves_acquisition_hitstop_and_target_loss() {
    let mut reference = SpotDodge::default();
    let mut gated = SpotDodge::default();
    for tick in 0..8 {
        let targets = if matches!(tick, 1 | 2 | 5 | 6) {
            roster(target())
        } else {
            [None; 8]
        };
        let c = Context {
            stopped: tick == 2 || tick == 3,
            ..context(tick as f32)
        };
        let observed = Context {
            can_spot_dodge: targets.iter().any(Option::is_some) && c.can_spot_dodge,
            ..c
        };
        assert_eq!(
            gated.sample(true, observed, targets),
            reference.sample(true, c, targets),
            "tick={tick}"
        );
    }
}

#[test]
fn standing_dash_and_pivot_grabs_trigger_at_the_forecast_boundary() {
    for (status, first) in [
        (kirby_assist_core::fighters::native_states::CATCH, 6),
        (kirby_assist_core::fighters::native_states::CATCH_DASH, 9),
        (kirby_assist_core::fighters::native_states::CATCH_TURN, 10),
    ] {
        let mut tool = SpotDodge::default();
        let t = Target {
            status,
            first,
            last: first + 1,
            frame: f32::from(first),
            rate: 0.25,
            forecast: GrabForecast::Contact(6.25),
            ..target()
        };
        assert_eq!(
            tool.sample(true, context(0.0), roster(t)),
            ControllerOutput::default()
        );
        let out = tool.sample(
            true,
            context(1.0),
            roster(Target {
                frame: t.frame + 0.25,
                forecast: GrabForecast::Contact(6.),
                ..t
            }),
        );
        assert_eq!(out.requested, MAPPER_ZR);
        assert_eq!(out.stick, Some([0.0, -1.0]));
    }
}
#[test]
fn missing_expired_unknown_and_malformed_grabs_do_not_trigger() {
    for t in [
        Target { forecast: GrabForecast::Estimate, ..target() },
        Target { forecast: GrabForecast::NoContact, ..target() },
        Target { frame: 8., forecast: GrabForecast::Contact(0.1), ..target() },
        Target {
            status: kirby_assist_core::fighters::native_states::status::FINAL,
            ..target()
        },
        Target {
            motion: kirby_assist_core::shared::timing::NO_MOTION_KIND,
            ..target()
        },
        Target {
            frame: f32::NAN,
            ..target()
        },
        Target {
            forecast: GrabForecast::Contact(f32::INFINITY),
            ..target()
        },
    ] {
        assert_eq!(
            SpotDodge::default().sample(true, context(0.0), roster(t)),
            ControllerOutput::default()
        );
    }
}
#[test]
fn movement_is_projected_once_in_the_measured_grab_forecast() {
    let own = context(0.);
    let approaching = measured(own, [11., 4., 0.], [-2., 0.]);
    assert_eq!(contact(own, approaching), Some(4.));
    assert_eq!(contact(own, measured(own, [11., 4., 0.], [2., 0.])), None);
    let retreat = Context { velocity: [-3., 0.], ..own };
    assert_eq!(contact(retreat, measured(retreat, [11., 4., 0.], [-2., 0.])), None);
}

fn measured(own: Context, center: [f32; 3], velocity: [f32; 2]) -> Target {
    use kirby_assist_core::shared::observations::projectile_geometry::{Hitbox, body_contact};
    let hit = Hitbox { start: center, end: center, radius: 1., velocity };
    let origin = [own.position[0], own.position[1], 0.];
    let time = body_contact(hit, origin, own.velocity, [2., 8., 2.], 6., [None; 2]);
    Target {
        frame: 6.,
        last: 13,
        velocity,
        forecast: time.map_or(GrabForecast::NoContact, GrabForecast::Contact),
        ..target()
    }
}

#[test]
fn no_air_dodges_damage_recovery_cancels_or_forced_dodge_terms() {
    for c in [
        Context {
            situation: kirby_assist_core::fighters::native_states::situation::AIR,
            ..context(0.0)
        },
        Context {
            status: kirby_assist_core::fighters::native_states::status::DAMAGE,
            can_spot_dodge: false,
            ..context(0.0)
        },
        Context {
            status: kirby_assist_core::fighters::native_states::status::ATTACK,
            can_spot_dodge: false,
            ..context(0.0)
        },
        Context {
            status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
            can_spot_dodge: false,
            ..context(0.0)
        },
        Context {
            can_spot_dodge: false,
            ..context(0.0)
        },
        Context {
            stopped: true,
            ..context(0.0)
        },
    ] {
        assert_eq!(
            SpotDodge::default().sample(true, c, roster(target())),
            ControllerOutput::default()
        );
    }
}

#[test]
fn native_cancel_term_does_not_bypass_stationary_only_grab_defense() {
    let out = SpotDodge::default().sample(
        true,
        Context {
            status: kirby_assist_core::fighters::native_states::status::ATTACK_LW3,
            can_spot_dodge: true,
            ..context(0.0)
        },
        roster(target()),
    );
    assert_eq!(out.requested, 0);
    assert_eq!(out.owned, 0);
}

#[test]
fn priority_cancellation_does_not_consume_an_unaccepted_grab_attempt() {
    let mut tool = SpotDodge::default();
    let first = tool.sample(true, context(0.0), roster(target()));
    assert_eq!(first.requested, MAPPER_ZR);
    tool.cancel_pending();
    let retry = tool.sample(
        true,
        context(1.0),
        roster(Target {
            frame: 3.0,
            ..target()
        }),
    );
    assert_eq!(retry.requested, MAPPER_ZR);
}
#[test]
fn native_acceptance_releases_and_the_same_grab_cannot_retrigger_after_roster_reordering() {
    let mut tool = SpotDodge::default();
    let t = Target {
        last: 40,
        ..target()
    };
    assert_eq!(
        tool.sample(true, context(0.0), roster(t)).requested,
        MAPPER_ZR
    );
    assert_eq!(
        tool.sample(
            true,
            Context {
                status: ESCAPE,
                motion: 3,
                ..context(0.0)
            },
            roster(t)
        )
        .requested,
        0
    );
    tool.cancel_pending();
    let mut moved = [None; 8];
    moved[5] = Some(Target { frame: 4.0, ..t });
    assert_eq!(tool.sample(true, context(1.0), moved).requested, 0);
    // A same-id/status/motion rewind starts a fresh observed grab event.
    tool.cancel_response();
    assert_eq!(
        tool.sample(true, context(2.0), roster(Target { frame: 0., ..t }))
            .requested,
        MAPPER_ZR
    );
    tool.cancel_pending();
    // A positively observed end rearms the next real grab.
    tool.observe_statuses(&[Some((t.id, 0)), None, None, None, None, None, None, None]);
    assert_eq!(
        tool.sample(true, context(3.0), roster(Target { frame: 0., ..t }))
            .requested,
        MAPPER_ZR
    );
}
#[test]
fn duplicate_polls_and_stop_do_not_spend_delivery_lifetime_or_repeat_attempts() {
    let mut tool = SpotDodge::default();
    let out = tool.sample(true, context(0.0), roster(target()));
    for _ in 0..100 {
        assert_eq!(tool.sample(true, context(0.0), roster(target())), out);
    }
    for _ in 0..100 {
        assert_eq!(
            tool.sample(
                true,
                Context {
                    stopped: true,
                    ..context(0.0)
                },
                roster(target())
            ).requested,
            0
        );
    }
    let neutral = tool.sample(true, context(1.0), roster(target()));
    assert_eq!(neutral.requested, MAPPER_ZR);
    assert_eq!(neutral.stick, Some([0.0, -1.0]));
    assert_eq!(
        tool.sample(true, context(3.0), roster(target())).stick,
        Some([0.0, -1.0])
    );
    assert_eq!(
        tool.sample(true, context(4.0), roster(target())).requested,
        MAPPER_ZR
    );
}
#[test]
fn target_loss_disable_and_identity_change_have_bounded_behavior() {
    let mut tool = SpotDodge::default();
    tool.sample(true, context(0.0), roster(target()));
    assert_eq!(
        tool.sample(true, context(1.0), [None; 8]),
        ControllerOutput::default()
    );
    tool.sample(true, context(2.0), roster(target()));
    assert_eq!(
        tool.sample(false, context(3.0), roster(target())),
        ControllerOutput::default()
    );
    assert_eq!(
        tool.sample(
            true,
            Context {
                object: 3,
                ..context(0.0)
            },
            roster(target())
        )
        .requested,
        MAPPER_ZR
    );
}
#[test]
fn real_overlay_uses_down_guard_and_never_turns_physical_horizontal_into_a_roll() {
    let out = SpotDodge::default().sample(true, context(0.0), roster(target()));
    let mut overlay = ManualOverlay::default();
    let mapped = overlay.apply_controls(
        ButtonTrace {
            held: MAPPER_A | MAPPER_B | (1 << 21),
            ..Default::default()
        },
        [1.0, 0.0],
        TurboOutput { stick: out.stick },
        0,
        out.requested,
        out.owned,
    );
    assert_eq!(mapped.stick, [0.0, -1.0]);
    assert_eq!(
        mapped.buttons.held & (MAPPER_A | MAPPER_B | (1 << 21) | (1 << 23)),
        0
    );
    assert_eq!(mapped.buttons.held & MAPPER_ZR, MAPPER_ZR);
}
#[test]
fn constant_mode_defaults_on_and_can_be_disabled_in_config() {
    use kirby_assist_core::live_input::LiveConfig;
    assert!(LiveConfig::default().auto_spot_dodge);
    assert!(
        !LiveConfig::parse("auto_spot_dodge=false")
            .unwrap()
            .auto_spot_dodge
    );
    assert!(LiveConfig::parse("auto_spot_dodge=wrong").is_err());
}

#[test]
fn grab_clock_retries_a_delayed_dodge_while_own_idle_is_frozen() {
    let mut tool = SpotDodge::default();
    tool.sample(true, context(0.0), roster(target()));
    assert_eq!(
        tool.sample(
            true,
            context(0.0),
            roster(Target {
                frame: 5.0,
                ..target()
            })
        )
        .stick,
        Some([0.0, -1.0])
    );
    let retry = tool.sample(
        true,
        context(0.0),
        roster(Target {
            frame: 6.0,
            ..target()
        }),
    );
    assert_eq!(retry.requested, MAPPER_ZR);
    assert_eq!(
        tool.sample(
            true,
            context(0.0),
            roster(Target {
                frame: 6.0,
                ..target()
            })
        ),
        retry
    );
    assert_eq!(
        tool.sample(
            true,
            Context {
                status: ESCAPE,
                ..context(0.0)
            },
            roster(target())
        )
        .owned,
        0
    );
}

#[test]
fn fast_dash_grab_that_reaches_only_in_the_last_two_forecast_frames_is_seen() {
    let t = Target {
        first: 6,
        last: 13,
        frame: 6.0,
        status: kirby_assist_core::fighters::native_states::CATCH_DASH,
        ..measured(context(1.), [25., 4., 0.], [-4., 0.])
    };
    assert_eq!(contact(context(1.0), t), Some(5.5));
    let out = SpotDodge::default().sample(true, context(1.0), roster(t));
    assert_eq!(out.requested, MAPPER_ZR);
    assert_eq!(out.stick, Some([0.0, -1.0]));
}

#[test]
fn stationary_shield_can_request_grab_dodge_without_releasing_shield_first() {
    for status in [
        kirby_assist_core::fighters::native_states::GUARD_ON,
        kirby_assist_core::fighters::native_states::GUARD,
    ] {
        let c = Context {
            status,
            frame: 0.0,
            rate: 0.0,
            ..context(0.0)
        };
        let mut dodge = SpotDodge::default();
        let first = dodge.sample(true, c, roster(target()));
        assert_eq!(first.requested, MAPPER_ZR);
        assert_eq!(first.stick, Some([0.0, -1.0]));
        for _ in 0..10 {
            assert_eq!(dodge.sample(true, c, roster(target())), first);
        }
        let mut t = target();
        t.frame = 5.0; // Three advancing attacker frames, while shield stays frozen.
        let release = dodge.sample(true, c, roster(t));
        assert_eq!(release.requested, MAPPER_ZR);
        assert_eq!(release.stick, Some([0.0, -1.0]));
        t.frame = 6.0;
        assert_eq!(dodge.sample(true, c, roster(t)).requested, MAPPER_ZR);
        let accepted = Context {
            status: ESCAPE,
            rate: 1.0,
            ..c
        };
        assert_eq!(dodge.sample(true, accepted, roster(t)).owned, 0);
        assert_eq!(dodge.sample(true, c, roster(t)).owned, 0); // One accepted dodge per grab.
    }
}

#[test]
fn stationary_shield_exception_does_not_allow_air_shieldstun_or_disabled_escape() {
    let shield = Context {
        status: kirby_assist_core::fighters::native_states::GUARD,
        frame: 0.0,
        rate: 0.0,
        ..context(0.0)
    };
    for c in [
        Context {
            situation: kirby_assist_core::fighters::native_states::situation::AIR,
            ..shield
        },
        Context {
            can_spot_dodge: false,
            ..shield
        },
        Context {
            status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
            ..shield
        },
        Context {
            status: kirby_assist_core::fighters::native_states::status::WAIT,
            ..shield
        },
        Context {
            rate: f32::NAN,
            ..shield
        },
        Context {
            rate: -1.0,
            ..shield
        },
    ] {
        assert_eq!(
            SpotDodge::default().sample(true, c, roster(target())),
            ControllerOutput::default()
        );
    }
    assert_eq!(
        SpotDodge::default().sample(false, shield, roster(target())),
        ControllerOutput::default()
    );
}

#[test]
fn pending_shield_dodge_holds_through_hitstop_but_releases_on_air() {
    let c = Context {
        status: kirby_assist_core::fighters::native_states::GUARD,
        frame: 0.0,
        rate: 0.0,
        ..context(0.0)
    };
    let mut dodge = SpotDodge::default();
    assert_eq!(dodge.sample(true, c, roster(target())).requested, MAPPER_ZR);
    for _ in 0..12 {
        let paused = dodge.sample(true, Context { stopped: true, ..c }, roster(target()));
        assert_eq!(paused.requested, 0);
        assert_eq!(dodge.target(), Some(target().id));
    }
    assert_eq!(
        dodge.sample(
            true,
            Context {
                situation: kirby_assist_core::fighters::native_states::situation::AIR,
                ..c
            },
            roster(target())
        ),
        ControllerOutput::default()
    );
}

#[test]
fn legacy_shape_arguments_cannot_create_or_suppress_measured_contact() {
    use kirby_assist_core::assistance::spot_dodge::contact_with_shape;
    let own = context(0.);
    let miss = measured(own, [2.8, 8.8, 0.], [0.; 2]);
    let hit = measured(own, [2.5, 8.5, 0.], [0.; 2]);
    assert_eq!(contact_with_shape(own, miss, 6., 20., 20.), None);
    assert_eq!(contact_with_shape(own, hit, 6., 0., 0.), Some(0.));
}

#[test]
fn fast_grab_crossing_between_half_frame_samples_is_detected() {
    let own = context(0.);
    let t = measured(own, [20., 4., 0.], [-50., 0.]);
    let at = contact(own, t).expect("contact between sample times");
    assert!((at - 0.34).abs() < 0.0001);
    let miss = measured(own, [20., 40., 0.], [-50., -50.]);
    assert_eq!(contact(own, miss), None);
}

#[test]
fn temporary_uncancelable_state_does_not_consume_an_unaccepted_dodge() {
    let mut tool = SpotDodge::default();
    assert_eq!(
        tool.sample(true, context(0.0), roster(target())).requested,
        MAPPER_ZR
    );
    assert_eq!(
        tool.sample(
            true,
            Context {
                status: kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
                can_spot_dodge: false,
                ..context(1.0)
            },
            roster(Target {
                frame: 3.0,
                ..target()
            })
        )
        .owned,
        0
    );
    assert_eq!(
        tool.sample(
            true,
            context(2.0),
            roster(Target {
                frame: 4.0,
                ..target()
            })
        )
        .requested,
        MAPPER_ZR
    );
}

#[test]
fn predicted_range_change_does_not_consume_an_unaccepted_dodge() {
    let mut tool = SpotDodge::default();
    assert_eq!(
        tool.sample(true, context(0.0), roster(target())).requested,
        MAPPER_ZR
    );
    assert_eq!(
        tool.sample(
            true,
            context(1.0),
            roster(Target {
                frame: 3.0,
                forecast: GrabForecast::NoContact,
                ..target()
            })
        )
        .owned,
        0
    );
    assert_eq!(
        tool.sample(
            true,
            context(2.0),
            roster(Target {
                frame: 4.0,
                ..target()
            })
        )
        .requested,
        MAPPER_ZR
    );
}

#[test]
fn dk_grabs_use_dk_windows_and_keep_guard_held_for_the_defenders_retry() {
    use kirby_assist_core::fighters::fighter_data;
    for (status, first, last) in [
        (kirby_assist_core::fighters::native_states::CATCH, 8, 10),
        (kirby_assist_core::fighters::native_states::CATCH_DASH, 11, 13),
        (kirby_assist_core::fighters::native_states::CATCH_TURN, 12, 14),
    ] {
        let facts = fighter_data::ordinary_grab(1, status).unwrap();
        assert_eq!((facts.first, facts.last), (first, last));
        for own_status in [
            0,
            kirby_assist_core::fighters::native_states::GUARD_ON,
            kirby_assist_core::fighters::native_states::GUARD,
        ] {
            let mut dodge = SpotDodge::default();
            let mut c = Context {
                status: own_status,
                ..context(0.0)
            };
            if own_status != 0 {
                c.rate = 0.0;
            }
            let t = Target {
                status,
                frame: f32::from(first),
                rate: 0.5,
                first,
                last,
                reach: facts.reach.unwrap_or_default(),
                position: [19.0, 0.0],
                ..target()
            };
            for age in 0..=4 {
                let out = dodge.sample_with_lookahead(
                    true,
                    c,
                    roster(Target {
                        frame: t.frame + age as f32 * t.rate,
                        ..t
                    }),
                    7.0,
                );
                assert_eq!(out.requested, MAPPER_ZR, "status={own_status:x} age={age}");
                assert_eq!(out.stick, Some([0.0, -1.0]));
                // Standstill can use its own clock; held shield uses DK's clock.
                if own_status == 0 {
                    c.frame += 1.0;
                }
            }
            assert_eq!(
                dodge
                    .sample(
                        true,
                        Context {
                            status: ESCAPE,
                            rate: 1.0,
                            ..c
                        },
                        roster(t)
                    )
                    .owned,
                0
            );
        }
    }
}

#[test]
fn final_active_grab_frame_remains_live_at_fractional_motion_times() {
    let t = Target {
        first: 6,
        last: 7,
        frame: 7.5,
        ..target()
    };
    assert_eq!(contact(context(0.0), t), Some(0.0));
    assert_eq!(contact(context(0.0), Target { frame: 8.0, forecast: GrabForecast::NoContact, ..t }), None);
    // Contact precisely when the active window ends is already too late.
    assert_eq!(
        contact(
            context(0.0),
            Target {
                forecast: GrabForecast::Contact(0.5),
                ..t
            }
        ),
        None
    );
}

#[test]
fn one_delivered_dodge_releases_down_guard_and_waits_for_native_success_without_an_unconfigured_punish(
) {
    use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
    use kirby_assist_core::config::settings::AssistSettings;
    let mut tool = SpotDodge::default();
    let t = Target {
        last: 40,
        ..target()
    };
    assert_eq!(
        tool.sample(true, context(0.), roster(t)).requested,
        MAPPER_ZR
    );
    tool.mapped_dodge(0, t.id);
    for frame in 1..8 {
        let c = Context {
            status: if frame >= 3 { ESCAPE } else { 0 },
            ..context(frame as f32)
        };
        let out = tool.sample(true, c, roster(t));
        assert_eq!(out.requested, 0);
        if frame < 3 {
            assert_eq!(out.stick, Some([0.; 2]));
        }
        tool.delivery_tick(frame);
        let punish = tool.punish_automatic(
            true,
            None,
            AssistSettings::default(),
            GameplayContext {
                gameplay: true,
                can_act: true,
                status: c.status,
                motion_kind: 1,
                motion_rate: 1.,
                motion_frame: frame as f32,
                ..Default::default()
            },
            Some(Opponent {
                id: t.id,
                ..Default::default()
            }),
        );
        assert_eq!(punish.owned, 0);
        assert_eq!(punish.requested, 0);
    }
    assert_eq!(
        tool.sample(true, context(9.), roster(t)).requested,
        0
    );
}
#[test]
fn delivered_dodge_keeps_neutral_receipt_after_threat_or_readiness_disappears() {
    for missing_target in [false, true] {
        let mut tool = SpotDodge::default();
        let t = target();
        assert_eq!(tool.sample(true, context(0.), roster(t)).requested, MAPPER_ZR);
        tool.mapped_dodge(0, t.id);
        let targets = if missing_target {
            [None; 8]
        } else {
            roster(Target { frame: 8., forecast: GrabForecast::NoContact, ..t })
        };
        for tick in 1..=3 {
            let out = tool.sample(
                true,
                Context {
                    can_spot_dodge: !missing_target,
                    ..context(tick as f32)
                },
                targets,
            );
            assert_eq!(tool.target(), Some(t.id));
            assert_eq!(out.requested, 0);
            assert_ne!(out.owned, 0);
            assert_eq!(out.stick, Some([0.; 2]));
            tool.delivery_tick(tick);
        }
        let out = tool.sample(
            true,
            Context {
                status: ESCAPE,
                can_spot_dodge: false,
                ..context(4.)
            },
            targets,
        );
        assert_eq!(out.owned, 0);
        assert_eq!(tool.target(), None);
        assert!(tool.punish_pending());
        assert_eq!(tool.follow_target(), Some(t.id));
        let sequence = kirby_assist_core::sequence_config::Catalog::parse(
            &format!("[{FIXTURE_NAME}.auto_react.after]\nstart_delay=0\nreaction=auto_grab_dodged:25:10\nactions=input:a:0:0:2\n"),
        )
        .unwrap()
        .entries()[0]
            .sequence;
        let followup = tool.punish_automatic(
            true,
            Some(&sequence),
            kirby_assist_core::config::settings::AssistSettings::default(),
            kirby_assist_core::shared::observations::gameplay::GameplayContext {
                gameplay: true,
                can_act: true,
                status: kirby_assist_core::fighters::native_states::status::WAIT,
                situation: kirby_assist_core::fighters::native_states::situation::GROUND,
                motion_kind: 1,
                motion_frame: 5.,
                motion_rate: 1.,
                ..Default::default()
            },
            Some(kirby_assist_core::shared::observations::gameplay::Opponent {
                id: t.id,
                status: t.status,
                position: t.position,
                ..Default::default()
            }),
        );
        assert_eq!(followup.requested, MAPPER_A);
    }
}

#[test]
fn delivered_dodge_receipt_still_cancels_on_disabled_or_unsafe_scope() {
    for (enabled, c) in [
        (false, context(1.)),
        (
            true,
            Context {
                situation: kirby_assist_core::fighters::native_states::situation::AIR,
                ..context(1.)
            },
        ),
        (
            true,
            Context {
                status: kirby_assist_core::fighters::native_states::status::DAMAGE,
                ..context(1.)
            },
        ),
    ] {
        let mut tool = SpotDodge::default();
        let t = target();
        tool.sample(true, context(0.), roster(t));
        tool.mapped_dodge(0, t.id);
        assert_eq!(tool.sample(enabled, c, [None; 8]).owned, 0);
        assert_eq!(tool.target(), None);
        assert!(!tool.punish_pending());
    }
}

#[test]
fn delivered_dodge_wait_has_a_mapper_budget_even_with_frozen_poses_and_never_repeats_a_guard_edge()
{
    let mut tool = SpotDodge::default();
    let t = Target {
        last: 40,
        ..target()
    };
    tool.sample(true, context(0.), roster(t));
    tool.mapped_dodge(1, t.id);
    for _ in 0..100 {
        tool.delivery_tick(1);
        let out = tool.sample(true, context(0.), roster(t));
        assert_eq!(out.requested, MAPPER_ZR);
        assert_ne!(out.owned, 0);
    }
    for tick in 2..=25 {
        tool.delivery_tick(tick);
        assert_eq!(
            tool.sample(
                true,
                Context {
                    can_spot_dodge: false,
                    ..context(0.)
                },
                [None; 8],
            )
            .requested,
            0
        );
        if tick < 24 {
            assert_eq!(tool.target(), Some(t.id));
        }
    }
    assert_eq!(tool.target(), None);
    assert_eq!(tool.sample(true, context(0.), roster(t)).owned, 0);
}

#[test]
fn rejected_guard_packets_are_bounded_without_falsely_confirming_a_dodge_or_a_punish() {
    use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::config::settings::AssistSettings;
    let mut tool = SpotDodge::default();
    let t = Target {
        last: 40,
        ..target()
    };
    for tick in 0..24 {
        assert_eq!(
            tool.sample(true, context(0.), roster(t)).requested,
            MAPPER_ZR
        );
        tool.attempted_dodge(tick, t.id);
    }
    assert_eq!(tool.sample(true, context(0.), roster(t)).owned, 0);
    let s = Catalog::parse(
        &format!("[{FIXTURE_NAME}.auto_react.after]\nstart_delay=0\nreaction=auto_grab_dodged:25:10\nactions=up_special:4\n"),
    )
    .unwrap()
    .entries()[0]
        .sequence;
    let p = tool.punish_automatic(
        true,
        Some(&s),
        AssistSettings::default(),
        GameplayContext {
            gameplay: true,
            can_act: true,
            motion_kind: 1,
            motion_rate: 1.,
            ..Default::default()
        },
        Some(Opponent {
            id: t.id,
            ..Default::default()
        }),
    );
    assert_eq!(p.owned, 0);
    assert!(!tool.punish_committed());
}

#[test]
fn native_collection_requires_ground_escape_and_rejects_jump_startup() {
    use kirby_assist_core::assistance::spot_dodge::{native_ready, observation_status};
    use kirby_assist_core::fighters::native_states::{status, GUARD, GUARD_ON};
    assert!(!observation_status(status::JUMP_SQUAT, false));
    assert!(!observation_status(ESCAPE, false));
    assert!(observation_status(ESCAPE, true));
    assert!(!observation_status(status::DAMAGE, true));
    for shield in [GUARD_ON, GUARD] {
        assert!(!native_ready(shield, false));
        assert!(native_ready(shield, true));
    }
    assert!(native_ready(status::WAIT, true));
    assert!(!native_ready(status::JUMP_SQUAT, true));
    assert!(!native_ready(status::WAIT, false));
}

#[test]
fn close_active_grabs_request_defense_without_claiming_dodge_startup() {
    for frame in [6., 7., 7.5] {
        let active = Target { frame, ..target() };
        assert_eq!(contact(context(0.), active), Some(0.));
        let mut policy = SpotDodge::default();
        assert_eq!(policy.sample_with_lookahead(true, context(0.), roster(active), 1.).requested, MAPPER_ZR);
        assert!(!policy.punish_pending());
    }
    assert!(contact(context(0.), Target { frame: 8., forecast: GrabForecast::NoContact, ..target() }).is_none());
}

#[test]
fn weak_down_roll_and_physical_jump_or_grab_packets_do_not_consume_the_warning() {
    use kirby_assist_core::shared::native_input::{
        mapped_spot_dodge_delivered, MAPPED_CATCH, MAPPED_GUARD, MAPPED_GUARD_HOLD,
        MAPPED_JUMP, MAPPED_JUMP_MINI,
    };
    for (buttons, x, y, delivered) in [
        (MAPPED_GUARD, 0, -127, true),
        (MAPPED_GUARD_HOLD, 0, -127, true),
        (MAPPED_GUARD, 0, -1, false),
        (MAPPED_GUARD, 127, -127, false),
        (MAPPED_GUARD, -127, -127, false),
        (MAPPED_GUARD | MAPPED_CATCH, 0, -127, false),
        (MAPPED_GUARD | MAPPED_JUMP, 0, -127, false),
        (MAPPED_GUARD | MAPPED_JUMP_MINI, 0, -127, false),
        (0, 0, -127, false),
    ] {
        let mut runtime = kirby_assist_core::assistance::spot_dodge::Runtime::new();
        runtime.evaluate(|spot| spot.sample(true, context(0.), roster(target())));
        runtime.acknowledge_dodge(
            0, mapped_spot_dodge_delivered(buttons, x, y), None, Some((0, target().id)),
        );
        runtime.evaluate(|spot| spot.sample(true, context(1.), roster(target())));
        assert_eq!(runtime.output().requested == 0, delivered);
        runtime.evaluate(|spot| spot.sample(true, Context { status: ESCAPE, ..context(2.) }, roster(target())));
        assert_eq!(runtime.policy().unwrap().punish_pending(), delivered);
    }
}

#[test]
fn a_known_grab_end_releases_the_old_receipt_before_a_late_first_sample() {
    let mut policy = SpotDodge::default();
    policy.sample(true, context(0.), roster(target()));
    policy.mapped_dodge(0, target().id);
    policy.observe_statuses(&[Some((target().id, -1))]);
    assert_eq!(policy.target(), Some(target().id));
    policy.observe_statuses(&[Some((target().id, 0))]);
    assert!(policy.target().is_none());
    let next = Target { frame: 5., ..target() };
    assert_eq!(policy.sample(true, context(1.), roster(next)).requested, MAPPER_ZR);
    policy.sample(true, Context { status: ESCAPE, ..context(2.) }, roster(next));
    assert!(!policy.punish_pending());
}

#[test]
fn a_new_grab_rearms_even_while_the_previous_delivery_is_waiting() {
    for next in [
        Target { frame: 0., ..target() },
        Target { motion: 3, frame: 3., ..target() },
        Target { status: kirby_assist_core::fighters::native_states::CATCH_DASH, frame: 3., ..target() },
    ] {
        let mut tool = SpotDodge::default();
        assert_eq!(tool.sample(true, context(0.), roster(target())).requested, MAPPER_ZR);
        tool.mapped_dodge(0, target().id);
        let output = tool.sample(true, context(1.), roster(next));
        assert_eq!(output.requested, MAPPER_ZR, "a new native grab needs its own request");
        assert_eq!(output.stick, Some([0., -1.]));
        tool.sample(true, Context { status: ESCAPE, ..context(2.) }, roster(next));
        assert!(!tool.punish_pending(), "the old packet cannot confirm the new grab response");
    }
}

#[test]
fn runtime_held_defense_retains_request_but_full_preemption_clears_it() {
    use kirby_assist_core::assistance::spot_dodge::Runtime;
    let mut runtime = Runtime::new();
    runtime.evaluate(|policy| policy.sample(true, context(2.), roster(target())));
    let output = runtime.output();
    assert_eq!(output.requested, MAPPER_ZR);
    runtime.suspend_automatic(true);
    assert_eq!(runtime.output(), output);
    assert!(runtime.policy().unwrap().target().is_some());
    runtime.preempt(false);
    assert_eq!(runtime.output(), ControllerOutput::default());
    assert!(runtime.policy().unwrap().target().is_none());
    runtime.reset();
    assert!(runtime.policy().is_none());
}

#[test]
fn replay_recent_dodge_retains_full_warning_for_new_grab() {
    let mut dodge = SpotDodge::default();
    let mut c = context(0.);
    assert_eq!(dodge.sample(true, c, roster(target())).requested, MAPPER_ZR);
    dodge.mapped_dodge(1, target().id);
    c.status = ESCAPE;
    dodge.sample(true, c, roster(target()));
    dodge.cancel_response();
    let mut t = Target { id: 3, ..target() };
    assert_eq!(dodge.sample(true, context(1.), roster(t)).requested, MAPPER_ZR);
    t.frame = 5.;
    assert_ne!(dodge.sample(true, context(2.), roster(t)).requested & MAPPER_ZR, 0);
}

#[test]
fn measured_grabs_override_estimates_and_expire_at_the_active_window_end() {
    use kirby_assist_core::assistance::spot_dodge::GrabForecast::*;
    let mut grab = Target { frame: 6., forecast: NoContact, ..target() };
    assert_eq!(contact(context(1.), grab), None);
    grab.position = [200., 0.];
    grab.reach = 0.;
    grab.forecast = Contact(1.5);
    assert_eq!(contact(context(1.), grab), Some(1.5));
    for time in [2., -1., f32::NAN] {
        grab.forecast = Contact(time);
        assert_eq!(contact(context(1.), grab), None);
    }
}

#[test]
fn stationary_live_grab_overlap_needs_no_forward_projection() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::assistance::spot_dodge::GrabForecast;
    for status in [status::WAIT, status::GUARD_ON, status::GUARD] {
        let own = Context { status, ..context(1.) };
        let grab = Target { frame: 6., rate: 0., forecast: GrabForecast::Contact(0.), ..target() };
        let mut dodge = SpotDodge::default();
        assert_eq!(dodge.sample(true, own, roster(grab)).requested, MAPPER_ZR);
        assert_eq!(contact(own, Target { forecast: GrabForecast::Contact(1.), ..grab }), None);
        assert_eq!(contact(own, Target { forecast: GrabForecast::Estimate, ..grab }), None);
    }
}

#[test]
fn observed_grab_overlap_overrides_catalog_expiry_only_for_current_contact() {
    use kirby_assist_core::assistance::spot_dodge::GrabForecast::*;
    let mut grab = Target { frame: 8., forecast: Contact(0.), ..target() };
    let mut dodge = SpotDodge::default();
    assert_eq!(dodge.sample(true, context(1.), roster(grab)).requested, MAPPER_ZR);
    for forecast in [Contact(0.1), Estimate, NoContact] {
        grab.forecast = forecast;
        assert_eq!(contact(context(1.), grab), None);
    }
}

#[test]
fn unavailable_startup_geometry_never_masks_a_live_grab() {
    use kirby_assist_core::assistance::spot_dodge::{startup_geometry, GrabTargets};
    let mut targets = GrabTargets::default();
    targets[0] = Some(Target { forecast: GrabForecast::Estimate, ..target() });
    targets[1] = Some(Target { id: 3, ..target() });
    let mut player = context(0.);
    startup_geometry(&mut targets, &mut player.position, || panic!(), || panic!());
    assert_eq!(targets[0].unwrap().forecast, GrabForecast::NoContact);
    let mut dodge = SpotDodge::default();
    assert_eq!(dodge.sample_with_lookahead(true, player, targets, 4.).requested, MAPPER_ZR);
    assert_eq!(dodge.target(), Some(3));
}

use crate::delay;

#[test]
fn delayed_dodge_only_unlocks_the_punish_on_observed_escape() {
    use kirby_assist_core::assistance::spot_dodge::delivery_lookahead;
    for link in delay::links() {
        let mut dodge = SpotDodge::default();
        let mut released = false;
        for (tick, frame) in link.polls() {
            let mut own = context(frame.into());
            let confirmed = frame >= link.arrival();
            if confirmed {
                own.status = ESCAPE;
            }
            let grab = Target {
                frame: 2. + f32::from(frame),
                ..target()
            };
            let out = dodge.sample_with_lookahead(
                true,
                own,
                roster(grab),
                delivery_lookahead(6., link.delay),
            );
            assert_eq!(dodge.punish_pending(), confirmed, "{link:?} frame {frame}");
            if tick == 0 {
                assert_eq!(out.requested, MAPPER_ZR);
            }
            if out.requested != 0 {
                assert!(!released && !confirmed, "{link:?} frame {frame}");
                dodge.mapped_dodge(tick, grab.id);
            } else {
                released = true;
            }
            if confirmed {
                break;
            }
        }
    }
}
