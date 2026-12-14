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
fn spacing_rejects_known_invulnerability_and_prioritizes_incoming_threats() {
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
    assert!(can_intercept(cfg, GameplayContext { shield_threat: true, ..c }, vulnerable));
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
fn vertical_separation_does_not_create_a_closing_retreat_warning() {
    let cfg = Config { engagement_range: 0., minimum_distance: 20., ..config() };
    let c = GameplayContext { velocity: [3., 0.], ..context(true) };
    let target = Opponent { position: [30., 20.], velocity: [-1., 3.], ..Default::default() };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(target)), Output::default());
    let crossing = Opponent { velocity: [-1., -10.], ..target };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(crossing)).controller.stick, Some([-1., 0.]));
}

#[test]
fn active_attack_interception_requires_known_startup_and_recovery_deadline() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_height: 0., ..config() };
    let c = context(true);
    let startup = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active.iter().map(|span| span.first).min().unwrap() as f32;
    let target = Opponent { position: [10., 0.], vulnerable: true,
        attack_active: Some(true), ..Default::default() };
    assert!(!can_intercept(cfg, c, target));
    assert!(!can_intercept(cfg, c, Opponent { actionable_in: Some(startup), ..target }));
    assert!(can_intercept(cfg, c, Opponent { actionable_in: Some(startup + 1.), ..target }));
    assert!(!can_intercept(config(), c, Opponent { actionable_in: Some(30.), ..target }));
}

#[test]
fn ground_escape_accounts_for_braking_distance_and_opponent_advance() {
    let cfg = Config { ground_speed: 2., escape_frames: 0., ..config() };
    for side in [-1., 1.] {
        let c = GameplayContext { velocity: [side * 2., 0.], ground_brake: Some(1.), ..context(false) };
        let target = Opponent { position: [side * 25., 0.], ..Default::default() };
        assert_eq!(escape_velocity(cfg, c, target), Some([-side * 2., 0.]));
        assert_eq!(escape_velocity(cfg, GameplayContext { ground_brake: Some(0.1), ..c }, target), None);
        assert_eq!(escape_velocity(cfg, c, Opponent { position: [side * 18., 0.],
            velocity: [-side, 0.], ..target }), None);
        for ground_brake in [None, Some(0.), Some(-1.), Some(f32::NAN)] {
            assert_eq!(escape_velocity(cfg, GameplayContext { ground_brake, ..c }, target), None);
        }
    }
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
    assert_eq!(out.controller.stick, Some([0.; 2]));
    assert_eq!(out.right_stick, [0., 1.]);
}

#[test]
fn confirmed_hit_rearms_after_native_recovery_and_release() {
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
    let attack = spacing.sample(3, true, cfg, recovered, target);
    assert!(attack.attack);
    assert_eq!(attack.right_stick, [1., 0.]);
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
fn cstick_attack_does_not_require_turning_or_change_with_same_tick_facing() {
    for airborne in [false, true] {
        for side in [-1., 1.] {
            let mut spacing = Spacing::default();
            let c = GameplayContext { facing: -side, ..context(airborne) };
            let target = enemy(side * 18., 0.);
            let output = spacing.sample(1, true, config(), c, target);
            assert!(output.attack);
            assert_eq!(output.right_stick, [side, 0.]);
            assert_eq!(output.controller.stick, Some([0.; 2]));
            assert_eq!(spacing.sample(1, true, config(), GameplayContext { facing: side, ..c }, target), output);
            spacing.mapped(1);
            let release = spacing.sample(2, true, config(), c, target);
            assert!(!release.attack);
            assert_eq!(release.right_stick, [0.; 2]);
            assert_eq!(release.controller.stick, Some([-side, 0.]));
        }
    }
}

#[test]
fn attack_rectangle_is_inclusive_but_native_readiness_is_required() {
    for airborne in [false, true] {
        let c = context(airborne);
        for (x, y, expected) in [(20., 12., true), (-20., -12., true),
            (20.01, 0., false), (0., 12.01, false), (0., -12.01, false)] {
            let mut spacing = Spacing::default();
            let out = spacing.sample(1, true, config(), c, enemy(x, y));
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
fn delivered_cstick_attacks_repeat_with_clean_releases_in_range() {
    for airborne in [false, true] {
        for side in [-1., 1.] {
            let mut spacing = Spacing::default();
            let c = GameplayContext { facing: -side, ..context(airborne) };
            let target = enemy(side * 18., 0.);
            for tick in 1..=8 {
                let out = spacing.sample(tick, true, config(), c, target);
                assert_eq!(out.attack, tick % 2 == 1);
                assert_eq!(out.right_stick, if out.attack { [side, 0.] } else { [0.; 2] });
                assert_eq!(out.controller.requested, if out.attack { MAPPER_A } else { 0 });
                assert_eq!(spacing.sample(tick, true, config(), c, target), out);
                spacing.mapped(tick);
            }
            assert_eq!(spacing.sample(9, false, config(), c, target), Output::default());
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
    assert!(spacing.sample(6, true, config(), c, enemy(18., 0.)).attack);
    assert_eq!(spacing.sample(7, true, config(), c, enemy(22., 0.)).controller.stick, Some([1., 0.]));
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
fn duplicate_blocked_neutral_retreat_never_enters_unsupported_ground() {
    for (x, support) in [(-10., [true, false]), (10., [false, true])] {
        let mut spacing = Spacing::default();
        let cfg = Config { engagement_range: 0., ..config() };
        let c = GameplayContext { safe_ground: support, ..context(false) };
        assert_eq!(spacing.sample(1, true, cfg, c, enemy(x, 0.)).controller.stick, Some([0.; 2]));
        let repeated = spacing.sample(1, true, cfg, c, enemy(x, 0.));
        assert!(repeated.controller.stick.is_none_or(|stick| stick[0] == 0.));
        let changed = spacing.sample(1, true, cfg, GameplayContext { safe_ground: [true; 2], ..c }, enemy(x, 0.));
        assert!(changed.controller.stick.is_none_or(|stick| stick[0] * x <= 0.));
    }
}

#[test]
fn moving_target_enters_later_active_frame_without_waiting_for_current_range() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = context(true);
    let data = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap();
    let first = data.active.iter().map(|span| span.first).min().unwrap();
    let last = data.active.iter().map(|span| span.last).max().unwrap();
    assert!(last > first);
    let target = Opponent { position: [cfg.engagement_range + f32::from(first) + 0.5, 0.], velocity: [-1., 0.], ..Default::default() };
    assert!(!offset_in_range(cfg, c, [1., 0.], projected_offset(c, target, f32::from(first)).unwrap(), true));
    assert!(attack_in_range(cfg, c, target, [1., 0.]));
    assert!(Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    assert!(!attack_in_range(cfg, c, Opponent { velocity: [1., 0.], ..target }, [1., 0.]));
}

#[test]
fn incoming_geometry_warning_prevents_approach_even_with_projected_attack_range() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = context(true);
    let target = Opponent { position: [10., 0.], vulnerable: true, attack_active: Some(true), actionable_in: Some(60.), ..Default::default() };
    let mut runtime = Runtime::default();
    runtime.evaluate_emergency(1, cfg, c, Some(target), true);
    assert!(runtime.output().emergency_retreat);
    assert!(!runtime.output().attack);
    assert!(runtime.output().controller.stick.unwrap()[0] < 0.);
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
                    if airborne { Some([-side * strength, 0.]) } else { Some([side * cfg.ground_approach_stick, 0.]) });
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
    assert!(spacing.sample(1, true, cfg, c, enemy(10., 0.)).attack);
    spacing.mapped(1);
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
        assert_eq!(out.right_stick, expected);
        assert_eq!(out.controller.stick, Some([0.; 2]));
        assert_eq!(out.controller.owned & SEQUENCE_JUMP_BUTTONS, 0);
    }
    let other = Some(Opponent { id: 2, ..enemy(0., 0.).unwrap() });
    let neutral = spacing.sample(4, true, config(), c, other);
    assert!(neutral.attack);
    assert_eq!(neutral.right_stick, [1., 0.]);
    assert_eq!(neutral.controller.requested, MAPPER_A);
    spacing.sample(5, false, config(), c, other);
    assert_eq!(spacing.sample(6, true, config(), c, enemy(0., 0.)).controller.requested, MAPPER_A);
}

#[test]
fn grounded_cstick_attack_rearms_in_range_without_turning() {
    let mut spacing = Spacing::default();
    let c = context(false);
    let attack = spacing.sample(1, true, config(), c, enemy(-18., 0.));
    assert!(attack.attack);
    assert_eq!(attack.right_stick, [-1., 0.]);
    assert_eq!(attack.controller.stick, Some([0.; 2]));
    spacing.mapped(1);
    let release = spacing.sample(2, true, config(), c, enemy(-18., 0.));
    spacing.mapped(2);
    assert_eq!(spacing.sample(2, true, config(), c, enemy(-18., 0.)), release);
    assert!(spacing.sample(3, true, config(), c, enemy(-18., 0.)).attack);
    assert_eq!(spacing.sample(4, true, config(), c, enemy(-22., 0.)).controller.stick, Some([-config().ground_approach_stick, 0.]));
    assert!(spacing.sample(5, true, config(), c, enemy(-18., 0.)).attack);
}

#[test]
fn repeat_attacks_wait_for_native_recovery_and_retreat_when_unsafe() {
    for airborne in [false, true] {
        let mut spacing = Spacing::default();
        let c = context(airborne);
        assert!(spacing.sample(1, true, config(), c, enemy(18., 0.)).attack);
        spacing.mapped(1);
        let recovery = GameplayContext { can_control: false, can_tilt: false,
            can_down_tilt: false, can_air_attack: false,
            status: if airborne { status::ATTACK_AIR } else { status::ATTACK_S3 }, ..c };
        let release = spacing.sample(2, true, config(), recovery, enemy(18., 0.));
        assert!(!release.attack);
        assert_eq!(release.right_stick, [0.; 2]);
        assert_eq!(release.controller.stick, Some([0.; 2]));
        spacing.mapped(2);
        assert!(!spacing.sample(3, true, config(), recovery, enemy(18., 0.)).attack);
        let attack = spacing.sample(4, true, config(), c, enemy(-18., 0.));
        assert!(attack.attack);
        assert_eq!(attack.right_stick, [-1., 0.]);
        spacing.mapped(4);
        let danger = GameplayContext { shield_threat: true, ..c };
        let retreat = spacing.sample(5, true, config(), danger, enemy(-18., 0.));
        assert!(!retreat.attack);
        assert_eq!(retreat.controller.stick, Some([1., 0.]));
        spacing.mapped(5);
        assert!(spacing.sample(6, true, config(), danger, enemy(-18., 0.)).attack);
        assert!(spacing.sample(7, true, config(), c, enemy(-18., 0.)).attack);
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
    assert!(spacing.sample(1, true, config(), c, enemy(10., 0.)).attack);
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
fn spacing_approaches_out_of_range_targets_without_a_defensive_shield_veto() {
    for airborne in [false, true] {
        let c = GameplayContext { shield_threat: true, ..context(airborne) };
        let out = Spacing::default().sample(1, true, config(), c, enemy(30., 0.));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, Some([movement_strength(config(), airborne, true), 0.]));
    }
}

#[test]
fn grounded_closing_momentum_retreats_before_the_safety_boundary() {
    let cfg = Config { minimum_distance: 20., engagement_range: 0., ..config() };
    let c = GameplayContext { velocity: [3., 0.], ..context(false) };
    let target = Opponent { position: [30., 0.], velocity: [-1., 0.], ..Default::default() };
    let output = Spacing::default().sample(1, true, cfg, c, Some(target));
    assert!(!output.attack);
    assert_eq!(output.controller.stick, Some([-1., 0.]));
    assert_eq!(Spacing::default().sample(1, true, cfg, c,
        Some(Opponent { velocity: [4., 0.], ..target })), Output::default());
}

#[test]
fn aggressive_spacing_attacks_in_range_despite_closing_momentum() {
    for airborne in [false, true] {
        let c = context(airborne);
        let target = Opponent { position: [18., 0.], velocity: [-2., 0.], ..Default::default() };
        let output = Spacing::default().sample(1, true, config(), c, Some(target));
        assert!(output.attack);
        assert_eq!(output.right_stick, [1., 0.]);
    }
}

#[test]
fn incoming_threat_does_not_disable_aggressive_spacing_attacks() {
    let mut spacing = Spacing::default();
    let c = context(false);
    let target = enemy(18., 0.);
    let first = spacing.sample(1, true, config(), c, target);
    assert!(first.attack);
    assert_eq!(spacing.sample(1, true, config(), GameplayContext { shield_threat: true, ..c }, target), first);
    spacing.mapped(1);
    let release = spacing.sample(2, true, config(), c, target);
    assert!(!release.attack);
    assert_eq!(release.controller.stick, Some([-1., 0.]));
}

#[test]
fn selected_cstick_direction_survives_native_spacing_packet() {
    for airborne in [false, true] {
        let c = context(airborne);
        let output = Spacing::default().sample(1, true, config(), c, enemy(-18., 0.));
        let (buttons, left, right) = crate::shared::native_input::mapped_spacing_input(
            0, output.attack, output.controller.stick.unwrap(), output.right_stick);
        assert_ne!(buttons & crate::shared::native_input::MAPPED_ATTACK_HOLD_BITS, 0);
        assert_eq!(left, [-0.5, 0.]);
        assert_eq!(right, [-1., 0.]);
    }
}

#[test]
fn late_airborne_damage_accepts_spacing_without_a_manual_status_change() {
    let kind = crate::fighters::fighter_kinds::KIRBY;
    for status in [status::DAMAGE_AIR, status::DAMAGE_FLY, status::DAMAGE_FALL] {
        assert!(!input_available(kind, status, situation::AIR, Some(10.)));
        assert!(input_available(kind, status, situation::AIR, Some(9.)));
        assert!(input_available(kind, status, situation::AIR, Some(0.)));
        for remaining in [None, Some(f32::NAN), Some(f32::INFINITY)] {
            assert!(!input_available(kind, status, situation::AIR, remaining));
        }
        let mut spacing = Spacing::default();
        let blocked = GameplayContext { status, can_air_attack: false, can_control: false, ..context(true) };
        assert_eq!(spacing.sample(1, true, config(), blocked, enemy(18., 0.)), Output::default());
        let recovered = GameplayContext { can_air_attack: true, can_control: true, ..blocked };
        let attack = spacing.sample(2, true, config(), recovered, enemy(-18., 0.));
        assert!(attack.attack);
        assert_eq!(attack.right_stick, [-1., 0.]);
        let drift_only = GameplayContext { can_air_attack: false, ..recovered };
        let retreat = Spacing::default().sample(1, true, config(), drift_only, enemy(18., 0.));
        assert!(!retreat.attack);
        assert_eq!(retreat.controller.stick, Some([-1., 0.]));
    }
}

#[test]
fn spacing_recovery_keeps_grounded_damage_capture_and_hitstop_locked_out() {
    let kind = crate::fighters::fighter_kinds::KIRBY;
    for status in [status::DAMAGE, status::CAPTURE_PULLED, status::THROWN, status::DOWN_WAIT] {
        assert!(!input_available(kind, status, situation::AIR, Some(0.)));
        assert!(!input_available(kind, status, situation::GROUND, Some(0.)));
    }
    let stopped = GameplayContext { status: status::DAMAGE_AIR, stopped: true, ..context(true) };
    assert_eq!(Spacing::default().sample(1, true, config(), stopped, enemy(18., 0.)), Output::default());
}

#[test]
fn spacing_approach_respects_ground_edges_and_disabled_attack_range() {
    let edge = GameplayContext { safe_ground: [true, false], ..context(false) };
    assert_eq!(Spacing::default().sample(1, true, config(), edge, enemy(40., 0.)).controller.stick, Some([0.; 2]));
    let disabled = Config { engagement_range: 0., ..config() };
    assert_eq!(Spacing::default().sample(1, true, disabled, context(false), enemy(40., 0.)), Output::default());
}

#[test]
fn directional_spacing_packets_never_fall_back_to_neutral_attack_axes() {
    for direction in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
        let (_, left, right) = crate::shared::native_input::mapped_spacing_input(0, true, [0.; 2], direction);
        assert_eq!(left, [direction[0] * 0.5, direction[1] * 0.5]);
        assert_eq!(right, direction);
        let (_, release_left, release_right) = crate::shared::native_input::mapped_spacing_input(0, false, [-1., 0.], [0.; 2]);
        assert_eq!(release_left, [-1., 0.]);
        assert_eq!(release_right, [0.; 2]);
    }
}

#[test]
fn shielded_and_rolling_enemies_trigger_retreat_not_spacing_attacks() {
    for state in [status::GUARD_ON, status::GUARD, status::GUARD_DAMAGE,
        status::ESCAPE, status::ESCAPE_F, status::ESCAPE_B, status::ESCAPE_AIR] {
        let c = context(false);
        let target = Opponent { status: state, position: [18., 0.], velocity: [-2., 0.], ..Default::default() };
        let out = Spacing::default().sample(1, true, config(), c, Some(target));
        assert!(!out.attack, "state {state}");
        assert_eq!(out.right_stick, [0.; 2]);
        assert_eq!(out.controller.stick, Some([-1., 0.]));
    }
}

#[test]
fn reliability_final_direction_checks_its_own_transition() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 8., ..config() };
    let c = GameplayContext { can_tilt: true, can_forward_tilt: Some(false),
        can_up_tilt: Some(true), ..context(false) };
    let out = Spacing::default().sample(1, true, cfg, c, enemy(7., 9.));
    assert!(out.attack);
    assert_eq!(out.right_stick, [0., 1.]);
    let blocked = GameplayContext { can_up_tilt: Some(false), ..c };
    assert!(!Spacing::default().sample(1, true, cfg, blocked, enemy(7., 9.)).attack);
    let forward = GameplayContext { can_forward_tilt: Some(true), ..blocked };
    assert!(Spacing::default().sample(1, true, cfg, forward, enemy(10., 0.)).attack);
}

#[test]
fn reliability_close_horizontal_gap_requires_relevant_height() {
    let cfg = Config { engagement_range: 0., ..config() };
    assert_eq!(Spacing::default().sample(1, true, cfg, context(true), enemy(2., 100.)), Output::default());
}

#[test]
fn reliability_approach_caps_do_not_limit_retreat() {
    let cfg = Config { ground_approach_stick: 0.2, air_approach_stick: 0.3,
        ground_retreat_stick: 0.8, air_retreat_stick: 0.9, ..config() };
    for (air, approach, retreat) in [(false, 0.2, 0.8), (true, 0.3, 0.9)] {
        assert_eq!(Spacing::default().sample(1, true, cfg, context(air), enemy(40., 0.)).controller.stick, Some([approach, 0.]));
        let mut spacing = Spacing::default();
        spacing.sample(1, true, cfg, context(air), enemy(10., 0.));
        spacing.mapped(1);
        assert_eq!(spacing.sample(2, true, cfg, context(air), enemy(10., 0.)).controller.stick, Some([-retreat, 0.]));
    }
}

#[test]
fn reliability_emergency_requires_contact_or_native_floor_evidence() {
    let mut runtime = Runtime::new();
    runtime.evaluate_emergency(1, config(), context(false), enemy(1., 0.), false);
    assert!(!runtime.output().emergency_retreat);
    runtime.evaluate_emergency(2, config(), context(false), enemy(1., 0.), true);
    assert!(runtime.output().emergency_retreat);
    assert!(!runtime.output().attack);
    assert_eq!(runtime.output().controller.stick, Some([-1., 0.]));
    runtime.evaluate_manual(3, config(), GameplayContext { safe_ground: [false, true], ..context(false) }, enemy(10., 0.), false, [-1., 0.]);
    assert_eq!(runtime.output().controller.stick, Some([1., 0.]));
    assert!(runtime.output().emergency_retreat);
}

#[test]
fn reliability_manual_suspend_keeps_attack_release_obligation() {
    let mut runtime = Runtime::new();
    runtime.evaluate(1, config(), context(false), enemy(10., 0.));
    runtime.acknowledge(1, crate::shared::native_input::MAPPED_ATTACK);
    runtime.suspend_for_manual();
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate(2, config(), context(false), enemy(10., 0.));
    assert!(!runtime.output().attack);
    runtime.acknowledge(2, 0);
    runtime.evaluate(3, config(), context(false), enemy(10., 0.));
    assert!(runtime.output().attack);
}

#[test]
fn reliability_emergency_contact_never_retreats_into_unsupported_ground() {
    let mut runtime = Runtime::default();
    let c = GameplayContext { safe_ground: [false, true], ..context(false) };
    runtime.evaluate_manual(1, config(), c, enemy(10., 0.), true, [1., 0.]);
    assert!(runtime.output().emergency_retreat);
    assert!(runtime.output().controller.stick.unwrap()[0] > 0.);
    runtime.evaluate_manual(2, config(), GameplayContext { safe_ground: [false; 2], ..c }, enemy(10., 0.), true, [1., 0.]);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
}

#[test]
fn reliability_manual_safe_inward_movement_is_not_overridden_near_edge() {
    let mut runtime = Runtime::new();
    let c = GameplayContext { safe_ground: [false, true], ..context(false) };
    runtime.evaluate_manual(1, config(), c, enemy(1., 0.), false, [1., 0.]);
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_manual(2, config(), c, enemy(1., 0.), false, [0., 0.]);
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_manual(3, config(), c, enemy(1., 0.), false, [-1., 0.]);
    assert!(runtime.output().emergency_retreat);
    assert_eq!(runtime.output().controller.stick, Some([1., 0.]));
}
