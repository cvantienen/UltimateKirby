use super::*;
use crate::fighters::native_states::status;

fn context(airborne: bool) -> GameplayContext {
    GameplayContext {
        gameplay: true,
        situation: if airborne {
            situation::AIR
        } else {
            situation::GROUND
        },
        status: if airborne { status::FALL } else { status::WAIT },
        facing: 1.,
        can_tilt: true,
        can_down_tilt: true,
        can_air_attack: true,
        can_control: true,
        safe_ground: [true; 2],
        ..Default::default()
    }
}

fn config() -> Config {
    Config::default()
}

fn enemy(x: f32, y: f32) -> Option<Opponent> {
    Some(Opponent {
        position: [x, y],
        ..Default::default()
    })
}

#[test]
fn retreat_only_inside_adjustable_distance_on_ground_and_in_air() {
    for airborne in [false, true] {
        for side in [-1., 1.] {
            let mut spacing = Spacing::default();
            let c = context(airborne);
            let cfg = Config {
                minimum_distance: 35.,
                ..config()
            };
            for tick in 1..=4 {
                let out = spacing.sample(tick, true, cfg, c, enemy(side * 34., 0.));
                assert_eq!(out.controller.stick, Some([-side, 0.]));
                assert_eq!(out.controller.requested, 0);
                assert!(!out.attack);
                spacing.mapped(tick);
            }
            assert_eq!(
                spacing.sample(5, true, cfg, c, enemy(side * 35., 0.)),
                Output::default()
            );
        }
    }
}

#[test]
fn incoming_threat_triggers_outer_warning_band_but_idle_opponent_does_not() {
    let mut spacing = Spacing::default();
    let c = context(false);
    assert_eq!(
        spacing.sample(1, true, config(), c, enemy(36., 0.)),
        Output::default()
    );
    let warning = GameplayContext {
        shield_threat: true,
        ..c
    };
    assert_eq!(
        spacing
            .sample(1, true, config(), warning, enemy(36., 0.))
            .controller
            .stick,
        Some([-1., 0.])
    );
    assert_eq!(
        spacing.sample(2, true, config(), warning, enemy(41., 0.)),
        Output::default()
    );
}

#[test]
fn fresh_same_tick_facts_change_escape_direction_and_cancel_unsafe_movement() {
    let mut spacing = Spacing::default();
    let c = context(false);
    assert_eq!(
        spacing
            .sample(1, true, config(), c, enemy(20., 0.))
            .controller
            .stick,
        Some([-1., 0.])
    );
    assert_eq!(
        spacing
            .sample(1, true, config(), c, enemy(-20., 0.))
            .controller
            .stick,
        Some([1., 0.])
    );
    let edge = GameplayContext {
        safe_ground: [false; 2],
        ..c
    };
    assert_eq!(
        spacing
            .sample(1, true, config(), edge, enemy(20., 0.))
            .controller
            .stick,
        Some([0.; 2])
    );
    assert_eq!(
        spacing.sample(1, true, config(), c, None),
        Output::default()
    );
    assert_eq!(
        spacing.sample(2, false, config(), c, enemy(20., 0.)),
        Output::default()
    );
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
fn unavailable_or_invalid_context_does_not_buffer_input() {
    let c = context(false);
    for blocked in [
        GameplayContext { stopped: true, ..c },
        GameplayContext {
            can_control: false,
            ..c
        },
        GameplayContext {
            gameplay: false,
            ..c
        },
        GameplayContext {
            velocity: [f32::NAN, 0.],
            ..c
        },
    ] {
        assert_eq!(
            Spacing::default().sample(1, true, config(), blocked, enemy(10., 0.)),
            Output::default()
        );
    }
    assert_eq!(
        Spacing::default().sample(
            1,
            true,
            Config {
                minimum_distance: -1.,
                ..config()
            },
            c,
            enemy(10., 0.)
        ),
        Output::default()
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
