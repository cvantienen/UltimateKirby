use super::*;
use crate::fighters::native_states::status;

fn context(airborne: bool) -> GameplayContext {
    GameplayContext { gameplay: true, situation: if airborne { situation::AIR } else { situation::GROUND },
        status: if airborne { status::FALL } else { status::WAIT }, facing: 1.,
        can_tilt: true, can_down_tilt: true, can_air_attack: true, can_control: true,
        safe_ground: [true; 2], ..Default::default() }
}

fn config() -> Config {
    Config::default()
}

fn enemy(x: f32, y: f32) -> Option<Opponent> {
    Some(Opponent { position: [x, y], ..Default::default() })
}

#[test]
fn shared_contact_estimates_validate_deadlines_and_geometry_time() {
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    let contact = ContactEstimate::new(4., ContactConfidence::Estimated).unwrap();
    assert!(contact.within_vulnerability_window(Some(4.), Some(5.)));
    assert!(!contact.within_vulnerability_window(Some(5.), None));
    assert!(!contact.within_vulnerability_window(None, Some(4.)));
    assert!(ContactEstimate::new(f32::NAN, ContactConfidence::Estimated).is_none());
    let observed = crate::policies::autopilot_guard::active_hitbox_contact(
        [0.; 3], [0.; 2], crate::policies::autopilot_guard::Hitbox {
            start: [12., 8., 0.], end: [12., 8., 0.], radius: 2., velocity: [-1., 0.],
        }, crate::policies::autopilot_guard::Envelope::default(),
    ).unwrap();
    assert_eq!(observed.confidence, ContactConfidence::ObservedGeometry);
    assert!((observed.in_frames - 4.).abs() < 0.001);
}

#[test]
fn spacing_rejects_known_invulnerability_but_allows_aggressive_interception() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = context(true);
    let motion = crate::shared::observations::gameplay::MotionTiming {
        kind: 1, frame: 1.0, rate: 1.0, remaining: Some(20.0),
    };
    let target = Opponent { position: [10., 0.], motion: Some(motion), vulnerable: false,
        vulnerable_in: Some(30.), ..Default::default() };
    assert!(!Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    let vulnerable = Opponent { vulnerable: true, vulnerable_in: Some(0.), ..target };
    assert!(Spacing::default().sample(1, true, cfg, c, Some(vulnerable)).attack);
    assert!(Spacing::default().sample(1, true, cfg,
        GameplayContext { shield_threat: true, ..c }, Some(vulnerable)).attack);
}

#[test]
fn aerial_closing_momentum_retreats_before_current_gap_is_small() {
    let cfg = Config { engagement_range: 0., minimum_distance: 20., ..config() };
    let c = GameplayContext { velocity: [3., 0.], ..context(true) };
    let target = Opponent { position: [30., 0.], velocity: [-1., 0.], ..Default::default() };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(target)).controller.stick, Some([-1., 0.]));
    let separating = Opponent { velocity: [4., 0.], ..target };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(separating)), Output::default());
}

#[test]
fn aerial_retreat_has_a_small_exit_deadband_without_delaying_interception() {
    let cfg = Config { engagement_range: 0., minimum_distance: 20., ..config() };
    let c = context(true);
    let mut spacing = Spacing::default();
    assert_eq!(spacing.sample(1, true, cfg, c, enemy(19., 0.)).controller.stick, Some([-1., 0.]));
    assert_eq!(spacing.sample(2, true, cfg, c, enemy(21., 0.)).controller.stick, Some([-1., 0.]));
    assert_eq!(spacing.sample(3, true, cfg, c, enemy(22., 0.)), Output::default());
}

#[test]
fn incoming_target_is_intercepted_before_current_attack_range() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = context(true);
    let startup = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active.iter().map(|span| span.first).min().unwrap() as f32;
    let target = Opponent { position: [cfg.engagement_range + startup - 1., 0.], velocity: [-1., 0.], ..Default::default() };
    assert!(Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    assert!(!Spacing::default().sample(1, true, cfg, c,
        Some(Opponent { velocity: [1., 0.], ..target })).attack);
}

#[test]
fn aerial_move_selection_can_use_vertical_coverage_without_turning() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 8., ..config() };
    let c = GameplayContext { facing: -1., ..context(true) };
    let target = enemy(7., 9.);
    let out = Spacing::default().sample(1, true, cfg, c, target);
    assert!(out.attack);
    assert_eq!(out.controller.stick, Some([0., 1.]));
}

#[test]
fn observed_attack_recovery_allows_reengagement_without_forced_far_retreat() {
    let cfg = Config { minimum_distance: 10., engagement_range: 20., ..config() };
    let mut spacing = Spacing::default();
    let c = context(true);
    let target = enemy(20., 0.);
    assert!(spacing.sample(1, true, cfg, c, target).attack);
    spacing.mapped(1);
    let recovery = GameplayContext { can_air_attack: false, can_control: false, status: status::ATTACK_AIR, ..c };
    assert!(!spacing.sample(2, true, cfg, recovery, target).attack);
    spacing.mapped(2);
    let recovered = GameplayContext { hit_confirmed: true, ..c };
    assert!(spacing.sample(3, true, cfg, recovered, target).attack);
}

#[test]
fn known_vertical_move_uses_vertical_reach_not_horizontal_reach() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 8., ..config() };
    assert!(Spacing::default().sample(1, true, cfg, context(true), enemy(0., 18.)).attack);
    assert!(!Spacing::default().sample(1, true, cfg, context(true), enemy(10., 18.)).attack);
}

#[test]
fn spacing_air_projection_accounts_for_relative_gravity() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = GameplayContext { air_physics: crate::shared::observations::gameplay::AirPhysics::new(0.1, 2.),
        ..context(true) };
    let target = Opponent { position: [10., 0.], ..Default::default() };
    let projected = attack_offset(cfg, c, target, [1., 0.]).unwrap();
    assert!(projected[1] > 0.);
}

#[test]
fn spacing_prediction_uses_selected_startup_delay_and_relative_velocity() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let startup = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active.iter().map(|span| span.first).min().unwrap() as f32;
    let c = GameplayContext { input_delay: 2., velocity: [0.5, 0.], ..context(true) };
    let target = Opponent { position: [18., 0.], velocity: [1., 0.], ..Default::default() };
    assert_eq!(attack_offset(cfg, c, target, [1., 0.]), Some([18. + 0.5 * (startup + 2.), 0.]));
    assert!(!Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    let approaching = Opponent { position: [22., 0.], velocity: [0., 0.], ..target };
    assert!(Spacing::default().sample(1, true, cfg, c, Some(approaching)).attack);
    let invalid = Opponent { velocity: [f32::NAN, 0.], ..target };
    assert_eq!(attack_offset(cfg, c, invalid, [1., 0.]), None);
}

#[test]
fn spacing_prediction_missing_timing_preserves_position_only_selection() {
    let c = context(true);
    let target = Opponent { position: [18., 0.], velocity: [100., 0.], ..Default::default() };
    assert_eq!(attack_offset(config(), c, target, [1., 0.]), Some([18., 0.]));
    assert!(Spacing::default().sample(1, true, config(), c, Some(target)).attack);
}

#[test]
fn ultimate_defense_regression_same_tick_missing_target_cancels_attack() {
    for target in [None, Some(Opponent { id: 2, position: [18., 0.],
        ..Default::default() })] {
        let mut spacing = Spacing::default();
        let c = context(true);
        assert!(spacing.sample(1, true, config(), c, enemy(18., 0.)).attack);
        assert_eq!(spacing.sample(1, true, config(), c, target), Output::default());
    }
}

#[test]
fn same_tick_grounded_attack_rejects_changed_facing_without_spending_delivery() {
    for side in [-1., 1.] {
        let mut spacing = Spacing::default();
        let c = GameplayContext { facing: side, ..context(false) };
        let target = enemy(side * 18., 0.);
        assert!(!spacing.sample(1, true, config(), c, target).attack);
        spacing.mapped(1);
        assert!(spacing.sample(2, true, config(), c, target).attack);
        assert_eq!(spacing.sample(2, true, config(),
            GameplayContext { facing: -side, ..c }, target), Output::default());
        spacing.mapped(2);
        assert!(!spacing.sample(3, true, config(), c, target).attack);
        spacing.mapped(3);
        assert!(spacing.sample(4, true, config(), c, target).attack);

        let mut air_spacing = Spacing::default();
        let air = GameplayContext { facing: side, ..context(true) };
        let output = air_spacing.sample(1, true, config(), air, target);
        assert!(output.attack);
        assert_eq!(air_spacing.sample(1, true, config(),
            GameplayContext { facing: -side, ..air }, target), output);
    }
}

#[test]
fn attack_rectangle_is_inclusive_but_native_readiness_is_required() {
    for airborne in [false, true] {
        let c = context(airborne);
        for (x, y, expected) in [(20., 12., true), (-20., -12., true),
            (20.01, 0., false), (0., 12.01, false), (0., -12.01, false)] {
            let mut spacing = Spacing::default();
            let first = spacing.sample(1, true, config(), c, enemy(x, y));
            spacing.mapped(1);
            let out = if airborne { first } else {
                spacing.sample(2, true, config(), GameplayContext { facing: x.signum(), ..c }, enemy(x, y))
            };
            assert_eq!(out.attack, expected);
        }
        for status in [status::DAMAGE_AIR, status::GUARD, status::LANDING_ATTACK_AIR, status::ATTACK_AIR] {
            let blocked = GameplayContext { status, can_tilt: false, can_down_tilt: false,
                can_air_attack: false, can_control: false, ..c };
            assert_eq!(Spacing::default().sample(1, true, config(), blocked, enemy(18., 0.)),
                Output::default());
        }
        assert!(!Spacing::default().sample(1, true, config(),
            GameplayContext { status: status::JUMP_SQUAT, ..c }, enemy(18., 0.)).attack);
    }
}

#[test]
fn delivered_attack_requires_retreat_before_another_engagement() {
    for airborne in [false, true] {
        for side in [-1., 1.] {
            let mut spacing = Spacing::default();
            let c = GameplayContext { facing: side, ..context(airborne) };
            let target = enemy(side * 18., 0.);
            let first = spacing.sample(1, true, config(), c, target);
            spacing.mapped(1);
            if !airborne {
                assert!(spacing.sample(2, true, config(), c, target).attack);
                spacing.mapped(2);
            } else {
                assert!(first.attack);
            }
            for tick in 3..=10 {
                let out = spacing.sample(tick, true, config(), c, target);
                assert!(!out.attack);
                assert_eq!(out.controller.requested, 0);
                assert_eq!(out.controller.stick, Some([-side, 0.]));
                assert_ne!(out.controller.owned & MAPPER_A, 0);
                assert_eq!(spacing.sample(tick, true, config(), c, target), out);
                spacing.mapped(tick);
            }
            assert_eq!(spacing.sample(11, true, config(), c, enemy(side * 21., 0.))
                .controller.stick, Some([-side, 0.]));
            assert_eq!(spacing.sample(12, true, config(), c, enemy(side * 22., 0.)),
                Output::default());
            let next = spacing.sample(13, true, config(), c, target);
            assert_eq!(next.attack, airborne);
            spacing.mapped(13);
            if !airborne {
                assert!(spacing.sample(14, true, config(), c, target).attack);
            }
            assert_eq!(spacing.sample(15, false, config(), c, target), Output::default());
            assert_eq!(spacing.sample(16, true, config(), c, target).attack, airborne);
        }
    }
}

#[test]
fn undelivered_presses_are_not_spent_and_hitstop_does_not_consume_release() {
    let mut spacing = Spacing::default();
    let c = context(true);
    assert!(spacing.sample(1, true, config(), c, enemy(18., 0.)).attack);
    assert!(spacing.sample(2, true, config(), c, enemy(18., 0.)).attack);
    spacing.mapped(2);
    assert!(!spacing.sample(3, true, config(), GameplayContext { stopped: true, ..c }, enemy(18., 0.)).attack);
    spacing.mapped(3);
    assert!(!spacing.sample(4, true, config(), c, enemy(18., 0.)).attack);
    assert!(!spacing.sample(5, true, config(), c, enemy(18., 0.)).attack);
    spacing.mapped(5);
    assert!(!spacing.sample(6, true, config(), c, enemy(18., 0.)).attack);
    assert_eq!(spacing.sample(7, true, config(), c, enemy(22., 0.)), Output::default());
    assert!(spacing.sample(8, true, config(), c, enemy(18., 0.)).attack);
}

#[test]
fn same_tick_retreat_revalidates_target_direction_and_floor_support() {
    let cfg = Config { engagement_range: 0., minimum_distance: 30., ..config() };
    let c = context(false);
    for (changed, target) in [
        (c, None),
        (c, enemy(31., 0.)),
        (c, enemy(-25., 0.)),
        (GameplayContext { safe_ground: [false, true], ..c }, enemy(25., 0.)),
    ] {
        let mut spacing = Spacing::default();
        assert_eq!(spacing.sample(1, true, cfg, c, enemy(25., 0.)).controller.stick,
            Some([-1., 0.]));
        assert_eq!(spacing.sample(1, true, cfg, changed, target), Output::default());
    }
    let mut spacing = Spacing::default();
    let air = context(true);
    let first = spacing.sample(1, true, cfg, air, enemy(25., 0.));
    assert_eq!(spacing.sample(1, true, cfg,
        GameplayContext { safe_ground: [false; 2], ..air }, enemy(25., 0.)), first);
}

#[test]
fn same_tick_retreat_uses_current_cap_without_rearming_an_attack() {
    for airborne in [false, true] {
        let mut spacing = Spacing::default();
        let c = context(airborne);
        let target = enemy(25., 0.);
        let initial = Config { minimum_distance: 30., ..config() };
        assert_eq!(spacing.sample(1, true, initial, c, target).controller.stick, Some([-1., 0.]));
        for strength in [0.25, 0., 0.5] {
            let changed = Config {
                ground_retreat_stick: strength,
                air_retreat_stick: strength,
                ..initial
            };
            let output = spacing.sample(1, true, changed, c, target);
            assert_eq!(output.controller.stick, Some([-strength, 0.]));
            assert!(!output.attack);
        }
    }
}

#[test]
fn retreat_uses_direct_percentage_with_air_only_exit_deadband() {
    for airborne in [false, true] {
        for strength in [0., 0.25, 0.5, 1.] {
            for side in [-1., 1.] {
                let cfg = Config { minimum_distance: 30., ground_retreat_stick: strength,
                    air_retreat_stick: strength, ..config() };
                let c = context(airborne);
                let mut spacing = Spacing::default();
                let out = spacing.sample(1, true, cfg, c, enemy(side * 29.99, 0.));
                assert!(!out.attack);
                assert_eq!(out.controller.stick, Some([-side * strength, 0.]));
                assert_eq!(out.controller.requested, 0);
                assert_eq!(spacing.sample(2, true, cfg, c, enemy(side * 30., 0.)).controller.stick,
                    if airborne { Some([-side * strength, 0.]) } else { None });
                assert_eq!(spacing.sample(3, true, cfg, c, enemy(-side * 25., 0.)).controller.stick,
                    Some([side * strength, 0.]));
                assert_eq!(spacing.sample(4, true, cfg, c, None), Output::default());
            }
        }
    }
}

#[test]
fn retreat_overrides_attack_range_after_delivery_even_with_vertical_miss() {
    let cfg = Config { minimum_distance: 30., ..config() };
    let mut spacing = Spacing::default();
    let c = context(false);
    assert!(!spacing.sample(1, true, cfg, c, enemy(10., 0.)).attack);
    spacing.mapped(1);
    assert!(spacing.sample(2, true, cfg, c, enemy(10., 0.)).attack);
    spacing.mapped(2);
    let release = spacing.sample(3, true, cfg, c, enemy(10., 0.));
    assert!(!release.attack);
    assert_eq!(release.controller.stick, Some([-1., 0.]));
    assert_eq!(spacing.sample(4, true, cfg, c, enemy(10., 12.01)).controller.stick, Some([-1., 0.]));
    let disabled = Config { engagement_range: 0., ..cfg };
    assert_eq!(spacing.sample(5, true, disabled, c, enemy(10., 0.)).controller.stick, Some([-1., 0.]));
}

#[test]
fn attack_direction_snaps_to_one_axis_and_never_defaults_to_neutral() {
    let mut spacing = Spacing::default();
    let c = context(true);
    for (tick, x, y, expected) in [(1, 10., 5., [1., 0.]),
        (2, -5., 10., [0., 1.]), (3, 0., 0., [1., 0.])] {
        let out = spacing.sample(tick, true, config(), c, enemy(x, y));
        assert!(out.attack);
        assert_eq!(out.right_stick, [0.; 2]);
        assert_eq!(out.controller.stick, Some(expected));
        assert_eq!(out.controller.owned & SEQUENCE_JUMP_BUTTONS, 0);
    }
    let other = Some(Opponent { id: 2, ..enemy(0., 0.).unwrap() });
    let neutral = spacing.sample(4, true, config(), c, other);
    assert!(neutral.attack);
    assert_eq!(neutral.right_stick, [0.; 2]);
    assert_eq!(neutral.controller.requested, MAPPER_A);
    spacing.sample(5, false, config(), c, other);
    assert_eq!(spacing.sample(6, true, config(), c, enemy(0., 0.)).controller.requested, MAPPER_A);
}

#[test]
fn ground_direction_requires_mapped_preparation_and_observed_facing() {
    let mut spacing = Spacing::default();
    let c = context(false);
    assert!(!spacing.sample(1, true, config(), c, enemy(-18., 0.)).attack);
    assert!(!spacing.sample(2, true, config(), c, enemy(-18., 0.)).attack);
    spacing.mapped(2);
    assert!(!spacing.sample(3, true, config(), c, enemy(-18., 0.)).attack);
    spacing.mapped(3);
    let turned = GameplayContext { facing: -1., ..c };
    let attack = spacing.sample(4, true, config(), turned, enemy(-18., 0.));
    assert!(attack.attack);
    assert_eq!(attack.controller.stick, Some([-0.5, 0.]));
    spacing.mapped(4);
    let release = spacing.sample(5, true, config(), turned, enemy(-18., 0.));
    spacing.mapped(5);
    assert_eq!(spacing.sample(5, true, config(), turned, enemy(-18., 0.)), release);
    assert!(!spacing.sample(6, true, config(), turned, enemy(-18., 0.)).attack);
    assert_eq!(spacing.sample(7, true, config(), turned, enemy(-22., 0.)), Output::default());
    assert!(!spacing.sample(8, true, config(), turned, enemy(-18., 0.)).attack);
    spacing.mapped(8);
    assert!(spacing.sample(9, true, config(), turned, enemy(-18., 0.)).attack);
}

#[test]
fn retreat_waits_for_native_recovery_without_buffering_another_attack() {
    for airborne in [false, true] {
        let mut spacing = Spacing::default();
        let c = context(airborne);
        spacing.sample(1, true, config(), c, enemy(18., 0.));
        spacing.mapped(1);
        if !airborne {
            assert!(spacing.sample(2, true, config(), c, enemy(18., 0.)).attack);
            spacing.mapped(2);
        }
        let recovery = GameplayContext { can_control: false, can_tilt: false,
            can_down_tilt: false, can_air_attack: false,
            status: if airborne { status::ATTACK_AIR } else { status::ATTACK_S3 }, ..c };
        let release = spacing.sample(3, true, config(), recovery, enemy(18., 0.));
        assert!(!release.attack);
        assert_eq!(release.controller.requested, 0);
        assert_eq!(release.controller.stick, Some([0.; 2]));
        assert_ne!(release.controller.owned & MAPPER_A, 0);
        assert_eq!(spacing.sample(3, true, config(), recovery, enemy(18., 0.)), release);
        spacing.mapped(3);
        assert_eq!(spacing.sample(4, true, config(), c, enemy(18., 0.))
            .controller.stick, Some([-1., 0.]));
        assert_eq!(spacing.sample(5, true, config(), c, None), Output::default());
        assert!(!spacing.sample(6, true, config(), c, enemy(18., 0.)).attack);
        let edge = GameplayContext { safe_ground: [false; 2], ..c };
        assert_eq!(spacing.sample(7, true, config(), edge, enemy(18., 0.))
            .controller.stick, Some(if airborne { [-1., 0.] } else { [0.; 2] }));
    }
}

#[test]
fn unavailable_attack_escapes_inside_engagement_range_without_prior_attack() {
    for airborne in [false, true] {
        let c = GameplayContext { can_tilt: false, can_down_tilt: false,
            can_air_attack: false, ..context(airborne) };
        let mut spacing = Spacing::default();
        let out = spacing.sample(1, true, config(), c, enemy(18., 0.));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, Some([-1., 0.]));
        assert_eq!(spacing.sample(1, true, config(), c, enemy(18., 0.)), out);
    }
}

#[test]
fn same_tick_native_lockout_overrides_cached_spacing_attack() {
    let mut spacing = Spacing::default();
    let c = context(true);
    assert!(spacing.sample(1, true, config(), c, enemy(18., 0.)).attack);
    let blocked = GameplayContext { can_air_attack: false, status: status::DAMAGE_AIR, ..c };
    assert_eq!(spacing.sample(1, true, config(), blocked, enemy(18., 0.)), Output::default());
    spacing.mapped(1);
    assert!(spacing.sample(2, true, config(), c, enemy(18., 0.)).attack);
}

#[test]
fn retreat_respects_ground_support_and_control() {
    let cfg = Config { engagement_range: 0., ..config() };
    for x in [-10., 10.] {
        let c = GameplayContext { safe_ground: [false; 2], ..context(false) };
        assert_eq!(Spacing::default().sample(1, true, cfg, c, enemy(x, 0.)).controller.stick,
            Some([0.; 2]));
        for c in [GameplayContext { stopped: true, ..context(false) },
            GameplayContext { can_control: false, ..context(false) }] {
            assert_eq!(Spacing::default().sample(1, true, cfg, c, enemy(x, 0.)), Output::default());
        }
    }
}

#[test]
fn spacing_packet_preserves_direction_and_does_not_shorten_manual_jump() {
    use crate::shared::native_input::mapped_spacing_input;
    use crate::shared::native_input::MAPPED_ATTACK_HOLD_BITS;
    use crate::shared::native_input::MAPPED_JUMP;
    let (buttons, left, right) = mapped_spacing_input(0, true, [-1., 0.], [0.; 2]);
    assert_ne!(buttons & MAPPED_ATTACK_HOLD_BITS, 0);
    assert_eq!(left, [-1., 0.]);
    assert_eq!(right, [0.; 2]);
    let (buttons, _, _) = mapped_spacing_input(MAPPED_JUMP, true, [1., 0.], [0.; 2]);
    assert_ne!(buttons & MAPPED_JUMP, 0);
    assert_eq!(buttons & MAPPED_ATTACK_HOLD_BITS, 0);
}

#[test]
fn invalid_geometry_or_configuration_and_leaving_gameplay_clear_output() {
    let c = context(false);
    for cfg in [Config { engagement_height: f32::NAN, ..config() },
        Config { ground_retreat_stick: 1.01, ..config() },
        Config { minimum_distance: -1., ..config() }] {
        assert_eq!(Spacing::default().sample(1, true, cfg, c, enemy(10., 0.)), Output::default());
    }
    let mut spacing = Spacing::default();
    assert!(!spacing.sample(1, true, config(), c, enemy(10., 0.)).attack);
    assert_eq!(spacing.sample(2, true, config(), c, enemy(f32::NAN, 0.)), Output::default());
    assert_eq!(spacing.sample(3, true, config(), GameplayContext { gameplay: false, ..c }, enemy(10., 0.)), Output::default());
    let cfg = Config { engagement_range: 0., minimum_distance: 0., ..config() };
    assert_eq!(spacing.sample(4, true, cfg, c, enemy(0., 0.)), Output::default());
}

#[test]
fn escape_timing_rejects_close_fast_closing_edge_and_zero_speed() {
    let c = context(false);
    let cfg = Config {
        ground_speed: 2.,
        ..config()
    };
    let stationary = enemy(25., 0.).unwrap();
    assert_eq!(escape_velocity(cfg, c, stationary), Some([-2., 0.]));
    assert_eq!(
        escape_velocity(
            cfg,
            c,
            Opponent {
                position: [8., 0.],
                ..stationary
            }
        ),
        None
    );
    assert_eq!(
        escape_velocity(
            cfg,
            c,
            Opponent {
                velocity: [-4., 0.],
                ..stationary
            }
        ),
        None
    );
    assert_eq!(
        escape_velocity(
            cfg,
            GameplayContext {
                safe_ground: [false; 2],
                ..c
            },
            stationary
        ),
        None
    );
    assert_eq!(
        escape_velocity(
            Config {
                ground_retreat_stick: 0.,
                ..cfg
            },
            c,
            stationary
        ),
        None
    );
    assert_eq!(
        escape_velocity(
            cfg,
            c,
            Opponent {
                velocity: [f32::NAN, 0.],
                ..stationary
            }
        ),
        None
    );
    assert_eq!(
        escape_velocity(
            cfg,
            GameplayContext {
                input_delay: 10.,
                ..c
            },
            Opponent {
                velocity: [-1.5, 0.],
                ..stationary
            }
        ),
        None
    );
}


#[test]
fn spacing_defense_and_grab_interrupt_retreat_without_enabling_other_attacks() {
    use crate::shared::controller::action_owner::Owner;
    use crate::shared::controller::mode_rules::ModeRules;
    let rules = ModeRules {
        spacing_held: true,
        automatic_suspended: true,
        ..Default::default()
    };
    for owner in [Owner::Defense, Owner::OutOfShield, Owner::GrabDodge] {
        assert!(rules.allows(owner, Some(Owner::Spacing)));
        assert!(rules.selection_priority(owner) > rules.selection_priority(Owner::Spacing));
        assert!(!ModeRules::l_hold_displaces(Some(Owner::Spacing), owner));
    }
    assert!(!rules.admits(Owner::RollRead));
    assert!(!rules.admits(Owner::Fair));
    use crate::shared::controller::action_owner::{ActionOwnership, Intent};
    let mut ownership = ActionOwnership::default();
    ownership.set_l_mode_hold(Some(Owner::Spacing));
    ownership.set_automatic_suspended(true);
    let retreat = Intent {
        owner: Owner::Spacing,
        present: true,
        committed: true,
    };
    assert_eq!(ownership.select(true, &[retreat]), Some(Owner::Spacing));
    let shield = Intent {
        owner: Owner::Defense,
        present: true,
        committed: false,
    };
    assert_eq!(
        ownership.select(true, &[retreat, shield]),
        Some(Owner::Defense)
    );
    let grab = Intent {
        owner: Owner::OutOfShield,
        present: true,
        committed: true,
    };
    assert_eq!(
        ownership.select(true, &[retreat, grab]),
        Some(Owner::OutOfShield)
    );
    ownership.set_l_mode_hold(Some(Owner::Spacing));
    assert_eq!(ownership.current_owner(), Some(Owner::OutOfShield));
    assert_eq!(ownership.select(true, &[retreat]), Some(Owner::Spacing));
}

#[test]
fn runtime_dodge_handoff_preserves_delivered_attack_history_but_reset_rearms() {
    let mut runtime = Runtime::new();
    let c = context(true);
    let target = enemy(10., 0.);
    runtime.evaluate(1, config(), c, target);
    assert!(runtime.output().attack);
    runtime.acknowledge(1, crate::shared::native_input::MAPPED_ATTACK);
    runtime.suspend_for_dodge();
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate(2, config(), c, target);
    assert!(!runtime.output().attack);
    assert_eq!(runtime.output().controller.stick, Some([-1., 0.]));
    runtime.reset();
    runtime.evaluate(3, config(), c, target);
    assert!(runtime.output().attack);
}

#[test]
fn runtime_does_not_spend_an_attack_until_it_is_mapped() {
    let mut runtime = Runtime::new();
    let c = context(true);
    runtime.evaluate(1, config(), c, enemy(10., 0.));
    runtime.acknowledge(1, 0);
    runtime.evaluate(2, config(), c, enemy(10., 0.));
    assert!(runtime.output().attack);
    runtime.acknowledge(2, crate::shared::native_input::MAPPED_ATTACK);
    runtime.evaluate(3, config(), c, enemy(10., 0.));
    assert!(!runtime.output().attack);
}

#[test]
fn warning_retreat_remains_available_outside_attack_range() {
    let c = GameplayContext { shield_threat: true, ..context(false) };
    let out = Spacing::default().sample(1, true, config(), c, enemy(30., 0.));
    assert!(!out.attack);
    assert_eq!(out.controller.stick, Some([-1., 0.]));
    assert_eq!(Spacing::default().sample(1, true, config(), context(false), enemy(30., 0.)),
        Output::default());
}
