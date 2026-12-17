use crate as core_api;
#[path = "mapper_model.rs"]
mod mapper_model;
use mapper_model::mapped_spacing_input;
use super::*;
use crate::fighters::native_states::status;

fn context(airborne: bool) -> GameplayContext {
    GameplayContext { gameplay: true, situation: if airborne { situation::AIR } else { situation::GROUND },
        status: if airborne { status::FALL } else { status::WAIT }, facing: 1.,
        can_tilt: true, can_down_tilt: true, can_air_attack: true, can_control: true,
        safe_ground: [true; 2], ..Default::default() }
}

fn config() -> Config {
    Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..Config::default() }
}

fn offset_in_range(cfg: Config, c: GameplayContext, direction: [f32; 2], offset: [f32; 2], _: bool) -> bool {
    inside_bounds(offset, attack_bounds(cfg, c.situation, direction))
}

fn attack_in_range(cfg: Config, c: GameplayContext, target: Opponent, direction: [f32; 2]) -> bool {
    attack_contact(cfg, c, target, direction).is_some()
}

fn enemy(x: f32, y: f32) -> Option<Opponent> {
    Some(Opponent { position: [x, y], ..opening() })
}

fn opening() -> Opponent {
    Opponent { vulnerable: true, vulnerable_in: Some(0.), actionable_in: Some(60.),
        attack_active: Some(false), ..Default::default() }
}

#[test]
fn ground_spacing_never_approaches_inside_minimum_gap_even_with_vertical_miss() {
    for side in [-1., 1.] {
        let cfg = Config { minimum_distance: 15., engagement_range: 20., engagement_height: 4., ..config() };
        let c = context(false);
        let target = enemy(side * 10., 12.);
        let mut spacing = Spacing::default();
        let out = spacing.sample(1, true, cfg, c, target);
        assert!(out.controller.stick.is_none_or(|s| s[0] * side <= 0.));
        let repeated = spacing.sample(1, true, cfg, c, target);
        assert!(repeated.controller.stick.is_none_or(|s| s[0] * side <= 0.));
    }
}

#[test]
fn missing_walk_data_never_chases_distant_or_fast_crossing_targets() {
    for airborne in [false, true] {
        for side in [-1., 1.] {
            let c = GameplayContext { can_air_attack: false, can_tilt: false,
                can_down_tilt: false, ..context(airborne) };
            let mut spacing = Spacing::default();
            for (tick, x, velocity) in [(1, side * 40., 0.), (2, side * 30., -side * 8.),
                (2, -side * 5., -side * 8.), (3, -side * 40., -side * 8.)] {
                let target = Opponent { position: [x, 0.], velocity: [velocity, 0.], ..opening() };
                let out = spacing.sample(tick, true, config(), c, Some(target));
                assert!(out.controller.stick.is_none_or(|s| s[0] * x <= 0.));
            }
        }
    }
}

#[test]
fn shared_contact_estimates_validate_deadlines_and_geometry_time() {
    use crate::shared::observations::gameplay::{ContactConfidence, ContactEstimate};
    let contact = ContactEstimate::new(4., ContactConfidence::Estimated).unwrap();
    assert!(contact.within_known_opening(Some(4.), Some(5.)));
    assert!(!contact.within_known_opening(Some(5.), None));
    assert!(!contact.within_known_opening(None, Some(4.)));
    assert!(!contact.within_known_opening(Some(0.), Some(4.)));
    assert!(!contact.within_known_opening(Some(4.01), Some(5.)));
    for invalid in [f32::NAN, f32::INFINITY, -1.] {
        assert!(!contact.within_known_opening(Some(invalid), Some(5.)));
        assert!(!contact.within_known_opening(Some(0.), Some(invalid)));
    }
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
        vulnerable_in: Some(30.), ..opening() };
    assert!(!Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    let vulnerable = Opponent { vulnerable: true, vulnerable_in: Some(0.), ..target };
    assert!(Spacing::default().sample(1, true, cfg, c, Some(vulnerable)).attack);
    assert!(!Spacing::default().sample(1, true, cfg,
        GameplayContext { shield_threat: true, ..c }, Some(vulnerable)).attack);
    assert!(!can_intercept(cfg, GameplayContext { shield_threat: true, ..c }, vulnerable));
}

#[test]
fn aerial_closing_momentum_retreats_before_current_gap_is_small() {
    use crate::fighters::fighter_tuning::Tuning;
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_engagement_range", "0").unwrap();
    tuning.set("auto_spacing_minimum_distance", "20").unwrap();
    let kind = crate::fighters::fighter_kinds::LUCINA;
    let cfg = tuning.auto_spacing(kind);
    let c = GameplayContext { velocity: [3., 0.], ..context(true) };
    let target = Opponent { position: [30., 0.], velocity: [-1., 0.], ..opening() };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(target)).controller.stick, Some([-1., 0.]));
    tuning.set("auto_spacing_retreat_forecast", "2").unwrap();
    let short = tuning.auto_spacing(kind);
    assert_eq!(Spacing::default().sample(1, true, short, c, Some(target)), Output::default());
    let separating = Opponent { velocity: [4., 0.], ..target };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(separating)), Output::default());
}

#[test]
fn vertical_separation_does_not_create_a_closing_retreat_warning() {
    let cfg = Config { engagement_range: 0., minimum_distance: 20., ..config() };
    let c = GameplayContext { velocity: [3., 0.], ..context(true) };
    let target = Opponent { position: [30., 20.], velocity: [-1., 3.], ..opening() };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(target)), Output::default());
    let crossing = Opponent { velocity: [-1., -10.], ..target };
    assert_eq!(Spacing::default().sample(1, true, cfg, c, Some(crossing)).controller.stick, Some([-1., 0.]));
}

#[test]
fn inactive_attack_interception_requires_known_startup_and_recovery_deadline() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_height: 0., ..config() };
    let c = context(true);
    let startup = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active.iter().map(|span| span.first).min().unwrap() as f32;
    let target = Opponent { status: status::ATTACK_AIR, position: [10., 0.], vulnerable: true,
        attack_active: Some(false), actionable_in: None, ..opening() };
    assert!(!can_intercept(cfg, c, target));
    assert!(!can_intercept(cfg, c, Opponent { actionable_in: Some(startup), ..target }));
    assert!(can_intercept(cfg, c, Opponent { actionable_in: Some(startup + 1.), ..target }));
    assert!(!can_intercept(Config { fighter_kind: -1, ..cfg }, c, Opponent { actionable_in: Some(30.), ..target }));
}

#[test]
fn grounded_spacing_neutralizes_unsafe_manual_input_without_reversing_it() {
    for side in [-1., 1.] {
        let mut runtime = Runtime::new();
        let c = GameplayContext {
            safe_ground: if side > 0. { [true, false] } else { [false, true] },
            ..context(false)
        };
        runtime.evaluate_manual(1, config(), c, enemy(side * 5., 0.), true, [side, 0.]);
        assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
        assert_eq!(runtime.output().controller.owned, LEFT_AXES);
        assert!(!runtime.output().attack);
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
    let target = Opponent { position: [cfg.engagement_range + startup - 1., 0.], velocity: [-1., 0.], ..opening() };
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
    assert_eq!(out.controller.stick, Some([-1., 0.]));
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
    let c = GameplayContext { air_physics: crate::shared::observations::gameplay::AirPhysics::new(0.1, 2.),
        ..context(true) };
    let target = Opponent { position: [10., 0.], ..opening() };
    let projected = projected_offset(c, target, 8.).unwrap();
    assert!(projected[1] > 0.);
}

#[test]
fn spacing_prediction_uses_selected_startup_delay_and_relative_velocity() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let startup = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active.iter().map(|span| span.first).min().unwrap() as f32;
    let c = GameplayContext { input_delay: 2., velocity: [0.5, 0.], ..context(true) };
    let target = Opponent { position: [18., 0.], velocity: [1., 0.], ..opening() };
    assert_eq!(projected_offset(c, target, startup + 2.), Some([18. + 0.5 * (startup + 2.), 0.]));
    assert!(!Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    let approaching = Opponent { position: [22., 0.], velocity: [0., 0.], ..target };
    assert!(Spacing::default().sample(1, true, cfg, c, Some(approaching)).attack);
    let invalid = Opponent { velocity: [f32::NAN, 0.], ..target };
    assert_eq!(projected_offset(c, invalid, startup + 2.), None);
}

#[test]
fn spacing_prediction_missing_timing_abstains_even_inside_range() {
    let c = context(true);
    let target = Opponent { position: [18., 0.], velocity: [100., 0.], ..opening() };
    let unknown = Config { fighter_kind: -1, ..config() };
    assert!(!Spacing::default().sample(1, true, unknown, c, Some(target)).attack);
}

#[test]
fn ultimate_defense_regression_same_tick_missing_target_cancels_attack() {
    for target in [None, Some(Opponent { id: 2, position: [18., 0.],
        ..opening() })] {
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
            assert_eq!(output.controller.stick, Some(if airborne { [-side, 0.] } else { [0.; 2] }));
            assert_eq!(spacing.sample(1, true, config(), GameplayContext { facing: side, ..c }, target), output);
            spacing.mapped(1);
            let release = spacing.sample(2, true, config(), c, target);
            assert!(!release.attack);
            assert_eq!(release.right_stick, [0.; 2]);
            assert_eq!(release.controller.stick, Some(if airborne { [-side, 0.] } else { [0.; 2] }));
        }
    }
}

#[test]
fn attack_rectangle_is_inclusive_but_native_readiness_is_required() {
    for airborne in [false, true] {
        let c = context(airborne);
        for (x, y, expected) in [(20., 12., true), (-20., -12., true),
            (20.01, 0., false), (0., 20., true), (0., 20.01, false),
            (0., -12.01, airborne)] {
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
fn aerial_pressure_repeats_on_each_native_ready_poll_against_a_neutral_opponent() {
    let mut spacing = Spacing::default();
    let ready = context(true);
    let recovery = GameplayContext { status: status::ATTACK_AIR, can_air_attack: false, ..ready };
    let target = Some(Opponent {
        status: status::FALL,
        situation: situation::AIR,
        position: [12., 0.],
        actionable_in: Some(0.),
        ..opening()
    });
    for tick in 1..=15 {
        let can_attack = tick % 3 == 1;
        let out = spacing.sample(tick, true, config(), if can_attack { ready } else { recovery }, target);
        assert_eq!(out.attack, can_attack, "poll {tick}");
        assert_eq!(out.right_stick, if can_attack { [1., 0.] } else { [0.; 2] });
        assert_eq!(out.controller.stick, Some([-1., 0.]));
        spacing.mapped(tick);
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
    assert_eq!(spacing.sample(7, true, config(), c, enemy(22., 0.)), Output::default());
    assert!(spacing.sample(8, true, config(), c, enemy(18., 0.)).attack);
}

#[test]
fn same_tick_aerial_drift_revalidates_direction_and_landing_clears_drift() {
    let cfg = Config { engagement_range: 0., minimum_distance: 30., ..config() };
    let mut spacing = Spacing::default();
    let air = context(true);
    assert_eq!(spacing.sample(1, true, cfg, air, enemy(25., 0.)).controller.stick, Some([-1., 0.]));
    assert_eq!(spacing.sample(1, true, cfg, air, enemy(-25., 0.)).controller.stick, Some([1., 0.]));
    assert_eq!(spacing.sample(1, true, cfg, context(false), enemy(-25., 0.)), Output::default());
}

#[test]
fn unknown_walk_thresholds_never_request_movement_even_on_duplicate_polls() {
    for support in [[true, false], [false, true], [true; 2], [false; 2]] {
        let c = GameplayContext { safe_ground: support, ..context(false) };
        let cfg = Config { engagement_range: 0., ..config() };
        let mut spacing = Spacing::default();
        for tick in [1, 1, 2, 2] {
            for side in [-1., 1.] {
                assert_eq!(spacing.sample(tick, true, cfg, c, enemy(side * 10., 0.)), Output::default());
            }
        }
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
    let target = Opponent { position: [cfg.engagement_range + f32::from(first) + 0.5, 0.], velocity: [-1., 0.], ..opening() };
    assert!(!offset_in_range(cfg, c, [1., 0.], projected_offset(c, target, f32::from(first)).unwrap(), true));
    assert!(attack_in_range(cfg, c, target, [1., 0.]));
    assert!(Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    assert!(!attack_in_range(cfg, c, Opponent { velocity: [1., 0.], ..target }, [1., 0.]));
}

#[test]
fn spacing_fast_crossings_between_frames_are_continuous_on_both_sides() {
    use crate::shared::observations::gameplay::ContactConfidence;
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 0., ..config() };
    let first = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active[0].first as f32;
    for side in [-1., 1.] {
        let c = GameplayContext { facing: side, input_delay: 0.25, ..context(true) };
        let crossing = first + c.input_delay + 0.5;
        let target = Opponent { position: [side * 400. * crossing, 0.],
            velocity: [-side * 400., 0.], ..opening() };
        for frame in [first, first + 1.] {
            assert!(!offset_in_range(cfg, c, [side, 0.],
                projected_offset(c, target, frame + c.input_delay).unwrap(), true));
        }
        let contact = attack_contact(cfg, c, target, [side, 0.]).unwrap();
        assert!(contact.in_frames >= crossing - 0.051 && contact.in_frames <= crossing);
        assert_eq!(contact.confidence, ContactConfidence::Estimated);
        assert!(Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    }
}

#[test]
fn spacing_continuous_contact_obeys_inclusive_start_and_exclusive_deadlines() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 0., ..config() };
    let c = context(true);
    let data = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap();
    let first = data.active[0].first as f32;
    let end = data.active.iter().map(|s| s.last).max().unwrap() as f32 + 1.;
    let target = Opponent { position: [10., 0.], vulnerable: true,
        attack_active: Some(false), actionable_in: Some(end + 2.), ..opening() };
    assert_eq!(attack_contact(cfg, c, target, [1., 0.]).unwrap().in_frames, first);
    let late = end - 0.25;
    assert_eq!(attack_contact(cfg, c, Opponent { vulnerable_in: Some(late), ..target },
        [1., 0.]).unwrap().in_frames, late);
    assert!(attack_contact(cfg, c, Opponent { vulnerable_in: Some(end), ..target }, [1., 0.]).is_none());
    assert!(attack_contact(cfg, c, Opponent { vulnerable_in: Some(late),
        actionable_in: Some(late), ..target }, [1., 0.]).is_none());
    let crossing = Opponent { position: [400. * (end + 0.5), 0.], velocity: [-400., 0.], ..target };
    assert!(attack_contact(cfg, c, crossing, [1., 0.]).is_none());
}

#[test]
fn spacing_narrow_realistic_speed_crossing_respects_vulnerability_window_end() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 0.125, engagement_height: 0.1, ..config() };
    let first = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active[0].first as f32;
    for side in [-1., 1.] {
        let c = GameplayContext { facing: side, input_delay: 0.25, ..context(true) };
        let crossing = first + c.input_delay + 0.5;
        let entry = crossing - cfg.engagement_range / 4.;
        let target = Opponent { position: [side * 4. * crossing, 0.],
            velocity: [-side * 4., 0.], vulnerable: true, attack_active: Some(false),
            vulnerable_in: Some(entry), actionable_in: Some(crossing), ..opening() };
        for frame in [first, first + 1.] {
            assert!(!offset_in_range(cfg, c, [side, 0.],
                projected_offset(c, target, frame + c.input_delay).unwrap(), true));
        }
        assert_eq!(attack_contact(cfg, c, target, [side, 0.]).unwrap().in_frames, entry);
        assert!(attack_contact(cfg, c, Opponent { actionable_in: Some(entry), ..target },
            [side, 0.]).is_none());
        assert!(attack_contact(cfg, c, Opponent { actionable_in: Some(entry - 0.01), ..target },
            [side, 0.]).is_none());
        assert_eq!(attack_contact(cfg, c, Opponent { actionable_in: Some(entry.next_up()), ..target },
            [side, 0.]).unwrap().in_frames, entry);
        assert!(attack_contact(cfg, c, Opponent { vulnerable_in: Some(crossing.next_up()),
            actionable_in: Some(crossing + 0.25), ..target }, [side, 0.]).is_none());
    }
}

#[test]
fn spacing_continuous_contact_requires_simultaneous_axes_and_attack_direction() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 0.1, ..config() };
    let c = context(true);
    let first = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active[0].first as f32;
    let crossing = first + 0.5;
    let target = Opponent { position: [400. * crossing, -10. * (crossing + 0.2)],
        velocity: [-400., 10.], ..opening() };
    assert!(attack_contact(cfg, c, target, [1., 0.]).is_none());
    let behind = Opponent { position: [-10., 0.], ..opening() };
    assert!(attack_contact(cfg, c, behind, [1., 0.]).is_none());
}

#[test]
fn spacing_continuous_contact_rejects_nonfinite_and_unknown_startup() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = context(true);
    let target = Opponent { position: [10., 0.], vulnerable: true,
        attack_active: Some(false), actionable_in: Some(60.), ..opening() };
    for value in [f32::NAN, f32::INFINITY, -1.] {
        assert!(attack_contact(cfg, c, Opponent { vulnerable_in: Some(value), ..target }, [1., 0.]).is_none());
        assert!(attack_contact(cfg, c, Opponent { actionable_in: Some(value), ..target }, [1., 0.]).is_none());
        assert!(attack_contact(cfg, GameplayContext { input_delay: value, ..c }, target, [1., 0.]).is_none());
    }
    assert!(attack_contact(cfg, c, Opponent { velocity: [f32::NAN, 0.], ..target }, [1., 0.]).is_none());
    assert!(attack_contact(cfg, c, Opponent { status: status::ATTACK_AIR, actionable_in: None, ..target }, [1., 0.]).is_none());
    assert!(attack_contact(cfg, c, Opponent { vulnerable: false, vulnerable_in: None, ..target }, [1., 0.]).is_none());
    let unknown = Config { fighter_kind: -1, ..cfg };
    let distant = Opponent { position: [100., 0.], velocity: [-400., 0.], ..opening() };
    assert!(attack_contact(unknown, c, distant, [1., 0.]).is_none());
    assert!(attack_contact(unknown, c, Opponent { position: [10., 0.], ..distant },
        [1., 0.]).is_none());
}

#[test]
fn spacing_continuous_gravity_contact_crosses_terminal_speed_and_range_roots() {
    use crate::shared::observations::gameplay::AirPhysics;
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA,
        engagement_range: 20., engagement_height: 0.1, ..config() };
    let c = context(true);
    let first = crate::fighters::fighter_data::named_move(cfg.fighter_kind, "Forward Air").unwrap()
        .active[0].first as f32;
    for air in [AirPhysics::new(0.1, 10.).unwrap(), AirPhysics::new(1., 2.).unwrap(),
        AirPhysics::new(1., first + 0.3).unwrap()] {
        let crossing = first + 0.5;
        let mut target = Opponent { position: [400. * crossing, 0.], velocity: [-400., 0.],
            situation: situation::AIR, air_physics: Some(air), ..opening() };
        target.position[1] = -projected_offset(c, target, crossing).unwrap()[1];
        assert!(attack_contact(cfg, c, target, [1., 0.]).is_some());
        assert!(attack_contact(cfg, c, Opponent { air_physics: None, ..target }, [1., 0.]).is_none());
        assert!(Spacing::default().sample(1, true, cfg, c, Some(target)).attack);
    }
}

#[test]
fn incoming_geometry_warning_prevents_approach_even_with_projected_attack_range() {
    let cfg = Config { fighter_kind: crate::fighters::fighter_kinds::LUCINA, ..config() };
    let c = context(true);
    let target = Opponent { position: [10., 0.], vulnerable: true, attack_active: Some(true), actionable_in: Some(60.), ..opening() };
    let mut runtime = Runtime::default();
    runtime.evaluate_emergency(1, cfg, c, Some(target), true);
    assert!(runtime.output().emergency_retreat);
    assert!(!runtime.output().attack);
    assert!(runtime.output().controller.stick.unwrap()[0] < 0.);
}

#[test]
fn same_tick_retreat_uses_current_cap_without_rearming_an_attack() {
    let mut spacing = Spacing::default();
    let c = context(true);
    let target = enemy(25., 0.);
    let initial = Config { minimum_distance: 30., ..config() };
    assert_eq!(spacing.sample(1, true, initial, c, target).controller.stick, Some([-1., 0.]));
    for strength in [0.25, 0., 0.5] {
        let changed = Config { air_retreat_stick: strength, ..initial };
        let output = spacing.sample(1, true, changed, c, target);
        assert_eq!(output.controller.stick, Some([-strength, 0.]));
        assert!(!output.attack);
    }
}

#[test]
fn retreat_uses_direct_percentage_with_air_only_exit_deadband() {
    for airborne in [false, true] {
        for strength in [0., 0.25, 0.5, 1.] {
            for side in [-1., 1.] {
                let cfg = Config { minimum_distance: 30.,
                    air_retreat_stick: strength, ..config() };
                let c = context(airborne);
                let mut spacing = Spacing::default();
                let out = spacing.sample(1, true, cfg, c, enemy(side * 29.99, 0.));
                assert!(!out.attack);
                assert_eq!(out.controller.stick, airborne.then_some([-side * strength, 0.]));
                assert_eq!(out.controller.requested, 0);
                assert_eq!(spacing.sample(2, true, cfg, c, enemy(side * 30., 0.)).controller.stick,
                    if airborne { Some([-side * strength, 0.]) } else { None });
                assert_eq!(spacing.sample(3, true, cfg, c, enemy(-side * 25., 0.)).controller.stick,
                    airborne.then_some([side * strength, 0.]));
                assert_eq!(spacing.sample(4, true, cfg, c, None), Output::default());
            }
        }
    }
}

#[test]
fn grounded_attack_release_remains_neutral_if_target_leaves_range() {
    let mut spacing = Spacing::default();
    let c = context(false);
    assert!(spacing.sample(1, true, config(), c, enemy(10., 0.)).attack);
    spacing.mapped(1);
    let release = spacing.sample(2, true, config(), c, enemy(30., 30.));
    assert!(!release.attack);
    assert_eq!(release.controller.stick, Some([0.; 2]));
    assert_eq!(release.right_stick, [0.; 2]);
    spacing.mapped(2);
    assert_eq!(spacing.sample(3, true, config(), c, enemy(30., 30.)), Output::default());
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
        assert_eq!(out.controller.stick, Some([if x < 0. { 1. } else { -1. }, 0.]));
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
    assert_eq!(spacing.sample(4, true, config(), c, enemy(-22., 0.)), Output::default());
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
        assert_eq!(retreat.controller.stick, Some([if airborne { 1. } else { 0. }, 0.]));
        spacing.mapped(5);
        assert!(!spacing.sample(6, true, config(), danger, enemy(-18., 0.)).attack);
        assert!(spacing.sample(7, true, config(), c, enemy(-18., 0.)).attack);
    }
}

#[test]
fn unavailable_attack_drifts_inside_engagement_range_only_in_air() {
    for airborne in [false, true] {
        let c = GameplayContext { can_tilt: false, can_down_tilt: false,
            can_air_attack: false, ..context(airborne) };
        let mut spacing = Spacing::default();
        let out = spacing.sample(1, true, config(), c, enemy(18., 0.));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, airborne.then_some([-1., 0.]));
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
fn aerial_drift_respects_native_control_and_hitstop() {
    let cfg = Config { engagement_range: 0., ..config() };
    for side in [-1., 1.] {
        let c = context(true);
        assert_eq!(Spacing::default().sample(1, true, cfg, c, enemy(side * 10., 0.)).controller.stick, Some([-side, 0.]));
        for c in [GameplayContext { stopped: true, ..c }, GameplayContext { can_control: false, ..c }] {
            assert_eq!(Spacing::default().sample(1, true, cfg, c, enemy(side * 10., 0.)), Output::default());
        }
    }
}

#[test]
fn spacing_packet_preserves_direction_and_does_not_shorten_manual_jump() {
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
        Config { air_retreat_stick: 1.01, ..config() },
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
fn proximity_uses_simultaneous_axes_and_relative_gravity() {
    let own = context(false);
    let crossing = Opponent {
        position: [21., 30.], velocity: [-5., -2.], ..opening()
    };
    assert_eq!(proximity_entry(own, crossing, 12., [8., 8.]), None);
    let falling = Opponent {
        position: [15., 20.], velocity: [-2., 0.],
        situation: situation::AIR,
        air_physics: crate::shared::observations::gameplay::AirPhysics::new(1., 4.),
        ..opening()
    };
    assert!(proximity_entry(own, falling, 6., [8., 8.]).is_some());
    assert_eq!(proximity_entry(own, Opponent { air_physics: None, ..falling }, 6., [8., 8.]), None);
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
    runtime.suspend_for_manual();
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate(2, config(), c, target);
    assert!(!runtime.output().attack);
    assert_eq!(runtime.output().controller.stick, Some([-1., 0.]));
    runtime.reset();
    runtime.evaluate(3, config(), c, target);
    assert!(runtime.output().attack);
}

#[test]
fn runtime_does_not_rearm_until_attack_release_reaches_the_mapper() {
    use crate::shared::native_input::MAPPED_ATTACK;
    let mut runtime = Runtime::new();
    let c = context(true);
    let target = enemy(10., 0.);
    runtime.evaluate(1, config(), c, target);
    runtime.acknowledge(1, MAPPED_ATTACK);
    runtime.evaluate(2, config(), c, target);
    runtime.acknowledge(2, MAPPED_ATTACK);
    runtime.evaluate(3, config(), c, target);
    assert!(!runtime.output().attack);
    runtime.acknowledge(3, 0);
    runtime.evaluate(4, config(), c, target);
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
fn spacing_does_not_approach_out_of_range_targets_during_a_threat() {
    for airborne in [false, true] {
        let c = GameplayContext { shield_threat: true, ..context(airborne) };
        let out = Spacing::default().sample(1, true, config(), c, enemy(30., 0.));
        assert!(!out.attack);
        assert_eq!(out, Output::default());
    }
}

#[test]
fn grounded_spacing_attacks_an_approaching_target_before_current_range() {
    let c = context(false);
    let approaching = Opponent { position: [26., 0.], velocity: [-1.2, 0.], ..opening() };
    let out = Spacing::default().sample(1, true, config(), c, Some(approaching));
    assert!(out.attack);
    assert_eq!(out.controller.stick, Some([0.; 2]));
    assert!(!Spacing::default().sample(1, true, config(), c,
        Some(Opponent { velocity: [1.2, 0.], ..approaching })).attack);
}

#[test]
fn aggressive_spacing_attacks_in_range_despite_closing_momentum() {
    for airborne in [false, true] {
        let c = context(airborne);
        let target = Opponent { position: [18., 0.], velocity: [-2., 0.], ..opening() };
        let output = Spacing::default().sample(1, true, config(), c, Some(target));
        assert!(output.attack);
        // Lucina's down tilt connects sooner during this timed opening.
        assert_eq!(output.right_stick, if airborne { [1., 0.] } else { [0., -1.] });
    }
}

#[test]
fn incoming_threat_cancels_same_tick_spacing_attack() {
    let mut spacing = Spacing::default();
    let c = context(false);
    let target = enemy(18., 0.);
    let first = spacing.sample(1, true, config(), c, target);
    assert!(first.attack);
    assert!(!spacing.sample(1, true, config(), GameplayContext { shield_threat: true, ..c }, target).attack);
    spacing.mapped(1);
    assert!(spacing.sample(2, true, config(), c, target).attack);
    spacing.mapped(2);
    let release = spacing.sample(3, true, config(), c, target);
    assert!(!release.attack);
    assert_eq!(release.controller.stick, Some([0.; 2]));
}

#[test]
fn selected_cstick_direction_survives_native_spacing_packet() {
    for airborne in [false, true] {
        let c = context(airborne);
        let output = Spacing::default().sample(1, true, config(), c, enemy(-18., 0.));
        let (buttons, left, right) = mapped_spacing_input(
            0, output.attack, output.controller.stick.unwrap(), output.right_stick);
        assert_ne!(buttons & crate::shared::native_input::MAPPED_ATTACK_HOLD_BITS, 0);
        assert_eq!(left, [if airborne { 1. } else { 0. }, 0.]);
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
fn spacing_stays_put_at_unsafe_edge_or_without_walk_data() {
    let edge = GameplayContext { safe_ground: [true, false], ..context(false) };
    assert_eq!(Spacing::default().sample(1, true, config(), edge, enemy(40., 0.)), Output::default());
    let disabled = Config { engagement_range: 0., ..config() };
    assert_eq!(Spacing::default().sample(1, true, disabled, context(false), enemy(40., 0.)), Output::default());
}

#[test]
fn directional_spacing_packets_never_fall_back_to_neutral_attack_axes() {
    for direction in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
        let (_, left, right) = mapped_spacing_input(0, true, [0.; 2], direction);
        assert_eq!(left, [0.; 2]);
        assert_eq!(right, direction);
        let (_, release_left, release_right) = mapped_spacing_input(0, false, [-1., 0.], [0.; 2]);
        assert_eq!(release_left, [-1., 0.]);
        assert_eq!(release_right, [0.; 2]);
    }
}

#[test]
fn spacing_holds_ground_against_shielded_and_rolling_enemies() {
    for state in [status::GUARD_ON, status::GUARD, status::GUARD_DAMAGE,
        status::ESCAPE, status::ESCAPE_F, status::ESCAPE_B, status::ESCAPE_AIR] {
        let c = context(false);
        let target = Opponent { status: state, position: [18., 0.], velocity: [-2., 0.], ..opening() };
        let out = Spacing::default().sample(1, true, config(), c, Some(target));
        assert!(!out.attack, "state {state}");
        assert_eq!(out.right_stick, [0.; 2]);
        assert_eq!(out.controller.stick, None);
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
fn retreat_caps_do_not_enable_chasing() {
    let cfg = Config { air_retreat_stick: 0.9, ..config() };
    for (air, retreat) in [(false, 0.), (true, 0.9)] {
        assert_eq!(Spacing::default().sample(1, true, cfg, context(air), enemy(40., 0.)), Output::default());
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
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_emergency(3, config(), context(true), enemy(1., 0.), true);
    assert!(runtime.output().emergency_retreat);
    assert_eq!(runtime.output().controller.stick, Some([-1., 0.]));
    runtime.evaluate_manual(4, config(), GameplayContext { safe_ground: [false, true], ..context(false) }, enemy(10., 0.), false, [-1., 0.]);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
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
fn reliability_emergency_contact_preserves_safe_ground_input() {
    let mut runtime = Runtime::default();
    let c = GameplayContext { safe_ground: [false, true], ..context(false) };
    runtime.evaluate_manual(1, config(), c, enemy(10., 0.), true, [1., 0.]);
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_manual(2, config(), GameplayContext { safe_ground: [false; 2], ..c }, enemy(10., 0.), true, [1., 0.]);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
}

#[test]
fn manual_input_without_brake_data_keeps_floor_protection() {
    let mut runtime = Runtime::new();
    let c = GameplayContext { safe_ground: [false, true], ..context(false) };
    runtime.evaluate_manual(1, config(), c, enemy(1., 0.), false, [1., 0.]);
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_manual(2, config(), c, enemy(1., 0.), false, [0., 0.]);
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_manual(3, config(), c, enemy(1., 0.), false, [-1., 0.]);
    assert!(runtime.output().emergency_retreat);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
}

#[test]
fn spacing_abstains_without_vulnerability_or_during_live_threat() {
    let c = context(true);
    let target = enemy(10., 0.).unwrap();
    assert!(Spacing::default().sample(1, true, config(), c, Some(target)).attack);
    for rejected in [
        Opponent { vulnerable: false, ..target },
        Opponent { vulnerable_in: None, ..target },
        Opponent { status: status::ATTACK, actionable_in: None, ..target },
        Opponent { attack_active: Some(true), ..target },
    ] {
        assert!(attack_contact(config(), c, rejected, [1., 0.]).is_none());
        assert!(!Spacing::default().sample(1, true, config(), c, Some(rejected)).attack);
    }
    let threatened = GameplayContext { shield_threat: true, ..c };
    assert!(!Spacing::default().sample(1, true, config(), threatened, Some(target)).attack);
    let unknown = Config { fighter_kind: -1, ..config() };
    assert!(!Spacing::default().sample(1, true, unknown, c, Some(target)).attack);
}

#[test]
fn wall_out_intercepts_approaches_without_claiming_a_safe_punish() {
    for airborne in [false, true] {
        let c = if airborne { context(true) } else { walking() };
        for state in [status::WAIT, status::WALK, status::DASH, status::FALL] {
            for deadline in [None, Some(0.)] {
                let target = Opponent { status: state, actionable_in: deadline,
                    position: [18., 0.], velocity: [-0.2, 0.], ..opening() };
                assert_eq!(
                    Spacing::default().sample(1, true, config(), c, Some(target)).attack,
                    deadline == Some(0.),
                    "state {state}, actionable deadline {deadline:?}",
                );
                assert!(!can_intercept(config(), c, target));
                assert!(!Spacing::default().sample(1, true, config(),
                    GameplayContext { shield_threat: true, ..c }, Some(target)).attack);
                assert!(!Spacing::default().sample(1, true, config(), c,
                    Some(Opponent { attack_active: None, ..target })).attack);
            }
        }
    }
}

#[test]
fn same_tick_opening_loss_cancels_undelivered_attack_without_spending_press() {
    let c = context(true);
    let target = enemy(10., 0.).unwrap();
    for rejected in [Opponent { vulnerable_in: None, ..target },
        Opponent { status: status::ATTACK, actionable_in: None, ..target },
        Opponent { attack_active: Some(true), ..target }] {
        let mut spacing = Spacing::default();
        assert!(spacing.sample(1, true, config(), c, Some(target)).attack);
        assert!(!spacing.sample(1, true, config(), c, Some(rejected)).attack);
        spacing.mapped(1);
        assert!(spacing.sample(2, true, config(), c, Some(target)).attack);
    }
}

#[test]
fn replay_spacing_withdraws_attack_on_same_tick_threat_and_unsafe_ground() {
    let mut spacing = Spacing::default();
    let mut c = context(false);
    let mut e = enemy(8., 0.).unwrap();
    assert!(spacing.sample(1, true, config(), c, Some(e)).attack);
    e.attack_active = Some(true);
    c.safe_ground = [false; 2];
    for tick in [1, 2, 2] {
        let result = spacing.sample(tick, true, config(), c, Some(e));
        assert!(!result.attack);
        assert_eq!(result.controller.stick.unwrap_or_default()[0], 0.);
    }
}

#[test]
fn repeated_aerial_attack_poll_refreshes_drift_without_changing_attack_direction() {
    let mut spacing = Spacing::default();
    let c = context(true);
    let target = enemy(10., 0.);
    let first = spacing.sample(1, true, config(), c, target);
    assert!(first.attack);
    for (control, strength, expected) in [(true, 0.25, -0.25), (false, 1., 0.)] {
        let next = spacing.sample(1, true,
            Config { air_retreat_stick: strength, ..config() },
            GameplayContext { can_control: control, ..c }, target);
        assert_eq!(next.controller.stick, Some([expected, 0.]));
        assert_eq!(next.right_stick, first.right_stick);
        assert_eq!(next.controller.requested, first.controller.requested);
    }
}

fn walking() -> GameplayContext {
    GameplayContext { walk_stick: Some(0.72), ground_brake: Some(0.1), ..context(false) }
}

fn neutral(x: f32, vx: f32) -> Opponent {
    Opponent { status: status::WAIT, situation: situation::GROUND, velocity: [vx, 0.],
        position: [x, 0.], actionable_in: Some(0.), ..opening() }
}

#[test]
fn replay_close_poke_release_retreat_and_follow_both_sides() {
    for side in [-1., 1.] {
        let mut spacing = Spacing::default();
        let c = GameplayContext { facing: side, ..walking() };
        let cfg = config();
        let mut step = |tick, x, vx| {
            let target = Some(neutral(side * x, side * vx));
            let out = spacing.sample(tick, true, cfg, c, target);
            assert_eq!(spacing.sample(tick, true, cfg, c, target), out);
            spacing.mapped(tick);
            out
        };
        let approach = step(1, 30., 0.);
        assert_eq!(approach.controller.owned, LEFT_AXES);
        assert_eq!(approach.controller.stick, Some([side * cfg.approach, 0.]));
        let poke = step(2, 19., -0.2);
        assert!(poke.attack);
        assert_eq!(poke.right_stick, [side, 0.]);
        let release = step(3, 18., -2.);
        assert!(!release.attack);
        assert_eq!(release.controller.stick, Some([-side * 0.72, 0.]));
        assert_eq!(release.right_stick, [0.; 2]);
        assert_eq!(step(4, 22., -2.).controller.stick, Some([-side * 0.72, 0.]));
        assert_eq!(step(5, 25., 1.).controller.stick, approach.controller.stick);
    }
}

#[test]
fn whiff_does_not_lower_safe_distance_and_anti_air_never_walks_underneath() {
    use crate::shared::native_input::{ControlLayout, spacing_controls};
    let cfg = Config { threat_reach: Some(25.), ..config() };
    let c = walking();
    let mut spacing = Spacing::default();
    let whiff = Opponent { status: status::ATTACK_LW3, actionable_in: Some(24.),
        ..neutral(23., 0.) };
    let step = spacing.sample(1, true, cfg, c, Some(whiff));
    assert!(step.controller.stick.unwrap()[0] < 0.);
    let late = Opponent { actionable_in: Some(2.), ..whiff };
    assert!(spacing.sample(2, true, cfg, c, Some(late)).controller.stick.unwrap()[0] < 0.);
    let above = Opponent { status: status::FALL, situation: situation::AIR,
        position: [4., 14.], ..neutral(4., 0.) };
    let intercept = spacing.sample(3, true, cfg, c, Some(above));
    assert_eq!(intercept.right_stick, [0., 1.]);
    assert_eq!(intercept.controller.stick, Some([0.; 2]));
    let retreat = [-0.7, 0.];
    let layout = ControlLayout::default();
    assert_eq!(spacing_controls(layout, 0, MAPPER_A, retreat, [1., 0.]).1, [0.; 2]);
    assert_eq!(spacing_controls(layout, 0, 0, retreat, [0.; 2]).1, retreat);
}

#[test]
fn movement_respects_floor_braking_delay_manual_drift_and_unknown_evidence() {
    let cfg = Config { minimum_distance: 21., ..config() };
    let mut runtime = Runtime::new();
    let c = GameplayContext { velocity: [1., 0.], input_delay: 2., ..walking() };
    let threat = Some(neutral(27., 0.));
    runtime.evaluate(1, cfg, c, threat);
    assert_eq!(runtime.output().controller.stick, Some([-0.72, 0.]));
    runtime.evaluate_manual(2, cfg, c, threat, false, [1., 0.1]);
    assert_eq!(runtime.output().controller.stick, Some([-0.72, 0.1]));
    runtime.evaluate_manual(3, cfg, c, threat, false, [-1., 0.]);
    assert_eq!(runtime.output(), Output::default());
    let edge = GameplayContext { safe_ground: [false, true], ..c };
    runtime.evaluate(4, cfg, edge, threat);
    assert_eq!(runtime.output().controller.stick, Some([0.; 2]));
    runtime.evaluate(5, cfg, edge, Some(neutral(-40., 0.)));
    assert_eq!(runtime.output(), Output::default());
    runtime.evaluate_manual(6, cfg, context(true), Some(neutral(18., 0.)), false, [0.8, 0.2]);
    assert_eq!(runtime.output().controller.stick, Some([-1., 0.2]));
    for target in [None, Some(Opponent { attack_active: None, ..neutral(40., 0.) }),
        Some(Opponent { situation: situation::AIR, ..neutral(40., 0.) }),
        Some(Opponent { actionable_in: None, ..neutral(40., 0.) })] {
        runtime.evaluate(7, cfg, c, target);
        assert_eq!(runtime.output(), Output::default());
    }
}

#[test]
fn reactions_take_priority_and_no_walk_chases_dodges_or_live_strikes() {
    for status in [status::ESCAPE, status::ESCAPE_F, status::ESCAPE_B,
                   status::ESCAPE_AIR, status::ESCAPE_AIR_SLIDE] {
        let target = Opponent { status, ..neutral(13., -2.) };
        assert_eq!(Spacing::default().sample(1, true, config(), walking(), Some(target)), Output::default());
    }
    let c = walking();
    let mut spacing = Spacing::default();
    let shield = Opponent { status: status::GUARD, ..neutral(28., 0.) };
    let follow = spacing.sample(1, true, config(), c, Some(shield));
    assert!(!follow.attack && follow.controller.stick.unwrap()[0] > 0.);
    let threat = Opponent { attack_active: Some(true), ..neutral(14., 0.) };
    let retreat = spacing.sample(2, true, config(), c, Some(threat));
    assert!(!retreat.attack && retreat.controller.stick.unwrap()[0] < 0.);
    let warned = GameplayContext { shield_threat: true, ..c };
    let retreat = spacing.sample(3, true, config(), warned, Some(threat));
    assert_eq!(retreat.controller.owned, LEFT_AXES);
    assert!(retreat.controller.stick.unwrap()[0] < 0.);
    let uncertain = Opponent { attack_active: None, ..threat };
    assert_eq!(spacing.sample(4, true, config(), warned, Some(uncertain)), Output::default());
}

#[test]
fn fighter_pokes_and_pressure_do_not_disable_verified_punishes() {
    let c = walking();
    let kirby = Config { fighter_kind: crate::fighters::fighter_kinds::KIRBY, ..config() };
    for (cfg, direction) in [(kirby, [0., -1.]), (Config { poke: 1, ..kirby }, [1., 0.]),
        (Config { poke: 2, ..config() }, [0., -1.])] {
        let output = Spacing::default().sample(1, true, cfg, c, Some(neutral(18., -0.2)));
        assert!(output.attack);
        assert_eq!(output.right_stick, direction);
    }
    let passive = Config { pressure: 0., ..config() };
    let mut spacing = Spacing::default();
    for (tick, x) in [(1, 30.), (2, 18.)] {
        assert_eq!(spacing.sample(tick, true, passive, c, Some(neutral(x, 0.))), Output::default());
    }
    assert!(spacing.sample(3, true, passive, c, enemy(18., 0.)).attack);
}

#[test]
fn spacing_retreats_from_close_shields_even_with_grab_available() {
    let cfg = Config { threat_reach: Some(22.), ..config() };
    let c = GameplayContext { can_grab: true, ..walking() };
    for x in [-18., -10., 10., 18.] {
        let shield = Opponent { status: status::GUARD, ..neutral(x, 0.) };
        let out = Spacing::default().sample(1, true, cfg, c, Some(shield));
        assert_eq!(out.controller.requested, 0);
        assert!(out.controller.stick.unwrap()[0] * x < 0.);
    }
}

#[test]
fn fixed_spacing_wall_rearms_on_release_and_never_substitutes_a_punish() {
    let cfg = Config { poke: 2, aerial: 1, bait_interval: 0., ..config() };
    for facing in [-1., 1.] {
        let c = GameplayContext { facing, ..walking() };
        let mut spacing = Spacing::default();
        let enemy = neutral(facing * 18., -facing * 0.2);
        for tick in 1..=6 {
            let out = spacing.sample(tick, true, cfg, c, Some(enemy));
            assert_eq!(out.attack, tick % 2 == 1);
            assert_eq!(out.right_stick, if out.attack { [0., -1.] } else { [0.; 2] });
            spacing.mapped(tick);
            assert_eq!(spacing.sample(tick, true, cfg, c, Some(enemy)), out);
        }
        let recovery = Opponent { status: status::ATTACK_LW3, actionable_in: Some(25.), ..enemy };
        let blocked = GameplayContext { can_down_tilt: false, ..c };
        assert!(!can_intercept(cfg, blocked, recovery));
        assert!(!spacing.sample(7, true, cfg, blocked, Some(recovery)).attack);
        assert_eq!(spacing.sample(8, true, cfg, c, Some(recovery)).right_stick, [0., -1.]);
        let above = Opponent { status: status::FALL, situation: situation::AIR,
            position: [facing * 4., 14.], ..enemy };
        assert!(!spacing.sample(9, true, cfg, c, Some(above)).attack);
        let behind = neutral(-facing * 16., 0.);
        let turn = spacing.sample(10, true, cfg, c, Some(behind));
        assert_eq!(turn, Output::default());
        for side in [facing, -facing] {
            let air = GameplayContext { facing, ..context(true) };
            let foe = Some(neutral(side * 18., 0.));
            let out = Spacing::default().sample(1, true, cfg, air, foe);
            assert_eq!(out.right_stick, [side, 0.]);
            assert_eq!(move_name(air, out.right_stick), if side == facing { "Forward Air" } else { "Back Air" });
            let wrong_side = Config { aerial: if side == facing { 3 } else { 2 }, ..cfg };
            assert!(!Spacing::default().sample(1, true, wrong_side, air, foe).attack);
        }
    }
}

#[test]
fn spacing_scales_walk_and_only_dashes_away_from_a_rush_with_long_floor_support() {
    let cfg = Config { walk_min: 0.3, dash_safe: true, minimum_distance: 22., ..config() };
    for side in [-1., 1.] {
        let step = |cfg, c, x, v| {
            let target = neutral(x * side, v * side);
            Spacing::default().sample(1, true, cfg, c, Some(target)).controller.stick.unwrap()[0] * side
        };
        let c = walking();
        let small = step(cfg, c, 21.8, 0.);
        assert!(small <= -0.3 && small > step(cfg, c, 19., 0.));
        assert!(step(cfg, c, 24., 0.) < step(cfg, c, 32., 0.));
        assert!(step(cfg, c, 29., -2.) > -1.);
        assert_eq!(step(cfg, c, 25., -2.), -1.);
        assert_eq!(step(Config { dash_safe: false, ..cfg }, c, 25., -2.), -0.72);
        assert_eq!(step(cfg, GameplayContext { safe_ground: [false; 2], ..c }, 25., -2.), 0.);
        assert_eq!(step(cfg, c, 12., 0.), -0.72);
    }
}

#[test]
fn adaptive_baits_follow_native_progress_and_expire_on_target_change() {
    let cfg = Config { bait_interval: 8., threat_reach: Some(20.), ..config() };
    let mut spacing = Spacing::default();
    let target = neutral(22., 0.);
    let pose = |frame| GameplayContext { motion_kind: 1, motion_rate: 1., motion_frame: frame,
        ..walking() };
    for poll in 0..25 {
        let out = spacing.sample(poll, true, cfg, pose(1.), Some(target));
        assert_eq!(out, Output::default());
    }
    for frame in 2..=9 {
        let step = spacing.sample(25 + frame, true, cfg, pose(frame as f32), Some(target));
        assert_eq!(step.controller.stick.is_some(), frame == 9);
        if frame == 9 { assert!(step.controller.stick.unwrap()[0] < 0.); }
    }
    let next = Opponent { id: 42, ..target };
    assert_eq!(spacing.sample(35, true, cfg, pose(10.), Some(next)), Output::default());
    let mut history = Pressure::default();
    let mut base = cfg;
    for status in [status::DASH, status::RUN, status::WAIT, status::DASH] {
        history.observe(1, &mut base, pose(1.), Opponent { status, ..target });
    }
    assert_eq!(base.margin, cfg.margin + 1.);
    let mut fixed = Config { adaptive: false, ..cfg };
    history.observe(1, &mut fixed, pose(1.), target);
    assert_eq!(fixed.margin, cfg.margin);
}

#[test]
fn roster_replay_checks_every_pair_and_never_claims_late_contact() {
    use crate::fighters::fighter_data;
    use crate::fighters::fighter_tuning::Tuning;
    let c = GameplayContext { input_delay: 2., can_grab: true, ..walking() };
    let mut attempts = 0;
    for fighter in fighter_data::all() {
        let mut cfg = Tuning::default().live_spacing(fighter.kind, 1.).unwrap();
        for foe in fighter_data::all() {
            cfg.threat_reach = Some(fighter_data::spacing_reach(foe.kind, status::ATTACK_LW3, true));
            let duration = fighter_data::named_move(foe.kind, "Down Tilt")
                .and_then(|data| data.total?.checked_sub(data.last_active()? + 1)).map(f32::from);
            let target = Opponent { status: status::ATTACK_LW3, actionable_in: duration,
                ..neutral(8., 0.) };
            let out = Spacing::default().sample(1, true, cfg, c, Some(target));
            if out.attack {
                let hit = attack_contact(cfg, c, target, out.right_stick).unwrap();
                assert!(hit.in_frames < duration.unwrap());
                attempts += 1;
                for direction in [[0., 1.], [0., -1.], [1., 0.], [-1., 0.]] {
                    if let Some(other) = attack_contact(cfg, c, target, direction) {
                        assert!(hit.in_frames <= other.in_frames);
                    }
                }
            }
            assert_eq!(out.controller.requested & crate::shared::native_input::SEQUENCE_GRAB_BUTTONS, 0);
            let blocked = GameplayContext { shield_threat: true, ..c };
            assert_eq!(Spacing::default().sample(1, true, cfg, blocked, Some(target)), Output::default());
        }
    }
    assert!(attempts > fighter_data::all().len());
}

#[test]
fn aerial_punish_brakes_existing_inward_momentum() {
    let cfg = config();
    let c = GameplayContext { velocity: [2., 0.], ..context(true) };
    let foe = Opponent { status: status::ATTACK_LW3, actionable_in: Some(25.), ..neutral(5., 0.) };
    let out = Spacing::default().sample(1, true, cfg, c, Some(foe));
    assert!(out.attack);
    assert_eq!(out.controller.stick, Some([-1., 0.]));
    for unsafe_foe in [Opponent { attack_active: Some(true), ..foe },
        Opponent { actionable_in: None, ..foe }] {
        let out = Spacing::default().sample(2, true, cfg, c, Some(unsafe_foe));
        assert!(!out.attack);
        assert_eq!(out.controller.stick, Some([-1., 0.]));
    }
}

#[test]
fn descending_target_never_draws_a_walk_under_an_unconfirmed_landing() {
    use crate::shared::observations::gameplay::AirPhysics;
    let target = Opponent { status: status::FALL, situation: situation::AIR,
        position: [32., 7.], velocity: [-1., -2.], air_physics: AirPhysics::new(0.1, 2.),
        ..neutral(32., 0.) };
    let c = walking();
    let cfg = Config { threat_reach: Some(20.), ..config() };
    let out = Spacing::default().sample(1, true, cfg, c, Some(target));
    assert_eq!(out, Output::default());
    let edge = GameplayContext { safe_ground: [true, false], ..c };
    assert_eq!(Spacing::default().sample(1, true, cfg, edge, Some(target)), Output::default());
    let crossing = Opponent { velocity: [-5., -2.], ..target };
    let out = Spacing::default().sample(1, true, cfg, c, Some(crossing));
    assert!(out.controller.stick.is_none_or(|s| s[0] <= 0.));
}

#[test]
fn replay_idle_spacing_settles_after_retreat_and_ignores_small_range_noise() {
    let cfg = Config { threat_reach: Some(20.), ..config() };
    assert_eq!(cfg.bait_interval, 0.);
    for side in [-1., 1.] {
        let mut spacing = Spacing::default();
        let mut sample = |tick: i64, distance: f32, vx: f32| {
            let c = GameplayContext { facing: side, motion_kind: 1, motion_rate: 1.,
                motion_frame: tick as f32, velocity: [side * vx, 0.], ..walking() };
            let target = Some(neutral(distance * side, 0.));
            let out = spacing.sample(tick, true, cfg, c, target);
            assert_eq!(spacing.sample(tick, true, cfg, c, target), out);
            out
        };
        assert!(sample(1, 20., 0.).controller.stick.unwrap()[0] * side < 0.);
        assert_eq!(sample(2, 23.5, -0.4), Output::default());
        for tick in 3..=180 {
            let distance = if tick % 2 == 0 { 22.6 } else { 23.2 };
            assert_eq!(sample(tick, distance, 0.), Output::default());
        }
        assert!(sample(181, 28., 0.).controller.stick.unwrap()[0] * side > 0.);
        // At 0.4 units/frame the walk stops in 0.8 units. Coasting is safe.
        assert_eq!(sample(182, 22.2, 0.4), Output::default());
        assert!(sample(183, 20., 0.).controller.stick.unwrap()[0] * side < 0.);
    }
}

#[test]
fn replay_hold_intercept_withdraw_then_punish_only_before_recovery() {
    for side in [-1., 1.] {
        let mut spacing = Spacing::default();
        let cfg = Config { threat_reach: Some(15.), ..config() };
        let c = GameplayContext { facing: side, ..walking() };
        let sample = |spacing: &mut Spacing, tick, foe| spacing.sample(tick, true, cfg, c, Some(foe));
        let idle = neutral(side * 17., 0.);
        assert_eq!(sample(&mut spacing, 1, idle), Output::default());
        let approaching = neutral(side * 19., -side * 0.2);
        assert!(sample(&mut spacing, 2, approaching).attack);
        let rush = neutral(side * 19., -side);
        let out = sample(&mut spacing, 3, rush);
        assert!(!out.attack && out.controller.stick.unwrap()[0] * side < 0.);
        let strike = Opponent { status: status::ATTACK_S3, attack_active: Some(true),
            actionable_in: None, ..neutral(side * 14., 0.) };
        let out = sample(&mut spacing, 4, strike);
        assert!(!out.attack && out.controller.stick.unwrap()[0] * side < 0.);
        let whiff = Opponent { attack_active: Some(false), ..strike };
        assert!(!sample(&mut spacing, 5, whiff).attack);
        assert!(!sample(&mut spacing, 6, Opponent { actionable_in: Some(2.), ..whiff }).attack);
        assert!(sample(&mut spacing, 7, Opponent { actionable_in: Some(22.), ..whiff }).attack);
    }
}

#[test]
fn mapped_release_cannot_rebuffer_on_stale_pose_or_during_input_delay() {
    let mut runtime = Runtime::new();
    let pose = |frame| GameplayContext { motion_frame: frame, motion_kind: 1, motion_rate: 1.,
        input_delay: 2., ..walking() };
    let target = enemy(12., 0.);
    for _ in 0..2 {
        runtime.evaluate(1, config(), pose(1.), target);
        assert!(runtime.output().attack);
    }
    runtime.acknowledge(1, crate::shared::native_input::MAPPED_ATTACK);
    runtime.suspend_for_manual();
    runtime.evaluate(2, config(), pose(1.), target);
    assert!(!runtime.output().attack);
    assert_ne!(runtime.output().controller.owned & MAPPER_A, 0);
    runtime.acknowledge(2, 0);
    for (tick, frame) in [(3, 1.), (4, 1.), (5, 2.), (6, 3.), (7, 4.)] {
        runtime.evaluate(tick, config(), pose(frame), target);
        assert_eq!(runtime.output().attack, tick == 7);
    }
}

#[test]
fn fresh_manual_actions_cancel_unsubmitted_spacing_attacks() {
    use crate::shared::native_input::*;
    let mut manual = crate::manual_controls::ManualTakeover::new();
    assert!(!manual.spacing_attack_clear(status::WAIT));
    for buttons in [MAPPER_A, MAPPER_B, MAPPER_X, MAPPER_ZL, MAPPER_ZR, MAPPER_R] {
        manual.sample(buttons, [0.; 4]);
        assert!(!manual.spacing_attack_clear(status::WAIT));
    }
    for axis in 0..4 {
        let mut sticks = [0.; 4];
        sticks[axis] = -0.5;
        manual.sample(0, sticks);
        assert!(!manual.spacing_attack_clear(status::WAIT));
    }
    manual.sample(0, [0.; 4]);
    assert!(manual.spacing_attack_clear(status::WAIT));
}
