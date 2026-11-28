use super::*;
use crate::native_states::status;

fn context(airborne: bool) -> GameplayContext {
    GameplayContext { gameplay: true, situation: if airborne { situation::AIR } else { situation::GROUND },
        status: if airborne { status::FALL } else { status::WAIT }, ..Default::default() }
}

fn config() -> Config {
    Config::default()
}

fn enemy(x: f32, y: f32) -> Option<Opponent> {
    Some(Opponent { position: [x, y], ..Default::default() })
}

#[test]
fn attack_rectangle_is_inclusive_and_independent_of_facing_readiness_or_target_protection() {
    for airborne in [false, true] {
        for facing in [-1., 1., 0., f32::NAN] {
            for status in [status::WAIT, status::ATTACK_AIR, status::DAMAGE_AIR, status::GUARD, status::LANDING_ATTACK_AIR] {
                let c = GameplayContext { status, facing, can_act: false, can_air_attack: false,
                    can_control: false, velocity: [f32::NAN; 2], ..context(airborne) };
                for (x, y, expected) in [(20., 12., true), (-20., -12., true),
                    (20.01, 0., false), (0., 12.01, false), (0., -12.01, false)] {
                    let out = Spacing::default().sample(1, true, config(), c, enemy(x, y));
                    assert_eq!(out.attack, expected);
                    if expected { assert_eq!(out.controller.stick, Some([0.; 2])); }
                }
            }
        }
    }
}

#[test]
fn delivered_attacks_alternate_with_releases_without_poll_or_state_delays() {
    for airborne in [false, true] {
        let mut spacing = Spacing::default();
        let c = GameplayContext { status: status::DAMAGE_AIR, ..context(airborne) };
        for tick in 1..=60 {
            let out = spacing.sample(tick, true, config(), c, enemy(18., 0.));
            assert_eq!(out.attack, tick % 2 == 1);
            for _ in 0..3 {
                assert_eq!(spacing.sample(tick, true, config(), c, enemy(18., 0.)), out);
            }
            if out.attack { spacing.mapped(tick); spacing.mapped(tick); }
        }
        assert_eq!(spacing.sample(61, false, config(), c, enemy(18., 0.)), Output::default());
        assert!(spacing.sample(62, true, config(), c, enemy(18., 0.)).attack);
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
    assert!(!spacing.sample(4, true, config(), c, enemy(18., 0.)).attack);
    assert!(spacing.sample(5, true, config(), c, enemy(18., 0.)).attack);
}

#[test]
fn retreat_is_immediate_direct_percentage_and_has_no_hysteresis_or_threat_gate() {
    for airborne in [false, true] {
        for strength in [0., 0.25, 0.5, 1.] {
            for side in [-1., 1.] {
                let cfg = Config { minimum_distance: 30., ground_retreat_stick: strength,
                    air_retreat_stick: strength, ..config() };
                let c = GameplayContext { safe_ground: [false; 2], can_control: false, ..context(airborne) };
                let mut spacing = Spacing::default();
                let out = spacing.sample(1, true, cfg, c, enemy(side * 29.99, 0.));
                assert!(!out.attack);
                assert_eq!(out.controller.stick, Some([-side * strength, 0.]));
                assert_eq!(out.controller.requested, 0);
                assert_eq!(spacing.sample(2, true, cfg, c, enemy(side * 30., 0.)).controller.stick, None);
                assert_eq!(spacing.sample(3, true, cfg, c, enemy(-side * 25., 0.)).controller.stick,
                    Some([side * strength, 0.]));
                assert_eq!(spacing.sample(4, true, cfg, c, None), Output::default());
            }
        }
    }
}

#[test]
fn attack_priority_holds_during_release_but_vertical_miss_or_zero_range_retreats() {
    let cfg = Config { minimum_distance: 30., ..config() };
    let mut spacing = Spacing::default();
    let c = context(false);
    assert!(spacing.sample(1, true, cfg, c, enemy(10., 0.)).attack);
    spacing.mapped(1);
    let release = spacing.sample(2, true, cfg, c, enemy(10., 0.));
    assert!(!release.attack);
    assert_eq!(release.controller.stick, Some([0.; 2]));
    assert_eq!(spacing.sample(3, true, cfg, c, enemy(10., 12.01)).controller.stick, Some([-1., 0.]));
    let disabled = Config { engagement_range: 0., ..cfg };
    assert_eq!(spacing.sample(4, true, disabled, c, enemy(10., 0.)).controller.stick, Some([-1., 0.]));
}

#[test]
fn root_vector_aims_diagonally_and_reuses_only_the_same_targets_last_direction() {
    let mut spacing = Spacing::default();
    let c = context(true);
    for (tick, x, y, expected) in [(1, 10., 5., [1., 0.5]),
        (2, -5., 10., [-0.5, 1.]), (3, 0., 0., [-0.5, 1.])] {
        let out = spacing.sample(tick, true, config(), c, enemy(x, y));
        assert!(out.attack);
        assert_eq!(out.right_stick, expected);
        assert_eq!(out.controller.stick, Some([0.; 2]));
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
