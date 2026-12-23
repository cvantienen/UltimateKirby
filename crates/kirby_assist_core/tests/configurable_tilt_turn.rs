use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_tuning::Tuning;
use kirby_assist_core::fighters::fighter_tuning::TILT_TURN_DOWN;
use kirby_assist_core::fighters::fighter_tuning::TILT_TURN_FORWARD;
use kirby_assist_core::fighters::fighter_tuning::TILT_TURN_UP;
use kirby_assist_core::fighters::native_states::situation;
use kirby_assist_core::fighters::native_states::status;
use kirby_assist_core::manual_controls::ManualContext;
use kirby_assist_core::policies::posture::Posture;
use kirby_assist_core::policies::posture::TiltSettings;
use kirby_assist_core::policies::posture::TiltTurn;
use kirby_assist_core::policies::posture::TiltSideAliases;
use kirby_assist_core::sequence_config::persist;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::shared::controller::action_owner::ActionOwnership;
use kirby_assist_core::shared::controller::action_owner::Intent;
use kirby_assist_core::shared::controller::action_owner::Owner;
use kirby_assist_core::shared::native_input::ButtonTrace;
use kirby_assist_core::shared::native_input::MAPPER_A;
use kirby_assist_core::shared::native_input::MAPPER_B;
use kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_LEFT;
use kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_RIGHT;

fn context() -> ManualContext {
    ManualContext {
        status: status::WAIT,
        situation: situation::GROUND,
        motion: 1,
        frame: 0.0,
        rate: 1.0,
        stopped: false,
        facing: 1.0,
    }
}

#[test]
fn vertical_c_stick_tilts_stay_vertical_and_clear_side_aliases() {
    use kirby_assist_core::shared::native_input::mapped_stick_axis;
    use kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_DOWN;
    use kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_UP;
    let settings = TiltSettings {
        down: true,
        up: true,
        forward: true,
    };
    for facing in [-1.0, 1.0] {
        for toward in [-1.0, 1.0] {
            for y in [-1.0, 1.0] {
                let vertical = if y > 0.0 {
                    MAPPER_RIGHT_STICK_UP
                } else {
                    MAPPER_RIGHT_STICK_DOWN
                };
                let physical = ButtonTrace {
                    held: vertical | MAPPER_RIGHT_STICK_LEFT,
                    pressed: vertical | MAPPER_RIGHT_STICK_LEFT,
                    previous: vertical | MAPPER_RIGHT_STICK_RIGHT,
                    released: MAPPER_RIGHT_STICK_RIGHT,
                };
                for x in [-0.7, 0.0, 0.7] {
                    let left = [0.4, 0.0];
                    let c = ManualContext {
                        facing,
                        ..context()
                    };
                    let (movement, right) = Posture::configured_c_stick(
                        settings,
                        physical.held,
                        left,
                        [x, y],
                        Some(toward),
                        c,
                    )
                    .unwrap();
                    let horizontal = if y < 0.0 { 0.5 } else { 0.2 };
                    assert_eq!(movement, [toward * horizontal, left[1]]);
                    assert_eq!(right, [toward * horizontal, y * 0.8]);
                    assert!(mapped_stick_axis(right[0]).abs() < 64);
                    assert!(mapped_stick_axis(right[1]).abs() > 63);
                    let trace = TiltSideAliases::default().apply_vertical(physical);
                    assert_eq!(trace.held, vertical);
                    assert_eq!(trace.pressed, vertical);
                    assert_eq!(trace.previous, vertical);
                    assert_eq!(trace.released, 0);
                    let out = Posture::default().sample_configured(
                        true,
                        false,
                        true,
                        settings,
                        physical.held,
                        left,
                        [x, y],
                        Some(toward),
                        c,
                    );
                    assert_eq!(out.stick, Some(movement));
                    assert_eq!((out.owned, out.requested), (0, 0));
                }
            }
        }
    }
}

#[test]
fn stick_plus_a_keeps_native_tilts_and_smash_flicks() {
    use kirby_assist_core::manual_controls::ManualOverlay;
    use kirby_assist_core::manual_controls::TurboOutput;
    use kirby_assist_core::shared::native_input::MAPPER_LEFT_STICK_DIRECTIONS;
    use kirby_assist_core::shared::native_input::MAPPER_RIGHT_STICK_DOWN;
    let settings = TiltSettings {
        down: true,
        up: true,
        forward: true,
    };
    for stick in [
        [0.0, -1.0],
        [0.0, 1.0],
        [-1.0, 0.0],
        [1.0, 0.0],
        [0.6, -0.8],
    ] {
        let buttons = MAPPER_A | MAPPER_LEFT_STICK_DIRECTIONS;
        let physical = ButtonTrace {
            held: buttons,
            pressed: buttons,
            ..Default::default()
        };
        let out = Posture::default().sample_configured(
            true,
            false,
            true,
            settings,
            buttons,
            stick,
            [0.0; 2],
            Some(-1.0),
            context(),
        );
        assert_eq!(out, Default::default());
        let frame = ManualOverlay::default().apply_controls(
            physical,
            stick,
            TurboOutput { stick: out.stick },
            0,
            out.requested,
            out.owned,
        );
        assert_eq!(frame.stick, stick);
        assert_eq!(frame.buttons.held, physical.held);
        assert_eq!(frame.buttons.pressed, physical.pressed);
        assert_eq!(
            Posture::configured_c_stick(
                settings,
                buttons | MAPPER_RIGHT_STICK_DOWN,
                stick,
                [0.0, -1.0],
                Some(-1.0),
                context()
            ),
            None
        );
    }
}

#[test]
fn forward_c_stick_correction_keeps_requested_tilt_height() {
    let settings = TiltSettings {
        down: true,
        up: true,
        forward: true,
    };
    for left in [[-1.0, 0.0], [0.2, -0.8], [0.0, 0.0], [1.0, 0.0]] {
        for y in [-0.4, 0.0, 0.4] {
            assert_eq!(
                Posture::configured_c_stick(settings, 0, left, [1.0, y], Some(-1.0), context()),
                Some(([-0.5, left[1]], [-1.0, y]))
            );
        }
    }
}

#[test]
fn defaults_and_settings_round_trip_for_each_fighter() {
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let defaults = Tuning::default().tilt_turn(kind);
        assert_eq!(
            defaults.down,
            matches!(
                kind,
                kirby_assist_core::fighters::fighter_kinds::KIRBY
                    | kirby_assist_core::fighters::fighter_kinds::YOSHI
                    | kirby_assist_core::fighters::fighter_kinds::LUCINA
            )
        );
        assert!(!defaults.up && !defaults.forward);
        let values = Tuning::values(AssistSettings {
            fighter_kind: kind,
            ..Default::default()
        });
        assert_eq!(values[TILT_TURN_DOWN] == 1.0, defaults.down);
        for i in [TILT_TURN_DOWN, TILT_TURN_FORWARD, TILT_TURN_UP] {
            assert!(!Tuning::visible(kind, i));
            assert!(Tuning::is_bool(i));
        }
    }
    let source = "[bowser.settings]\ntilt_turn_down = true\ntilt_turn_forward = true\ntilt_turn_up = false\n";
    let bowser = kirby_assist_core::fighters::fighter_kinds::BOWSER;
    let tuning = Catalog::parse(source).unwrap().tuning[&bowser];
    assert_eq!(
        tuning.tilt_turn(bowser),
        TiltSettings {
            down: true,
            forward: true,
            up: false
        }
    );
    let saved = persist::update_tuning(source, bowser, tuning).unwrap();
    assert_eq!(Catalog::parse(&saved).unwrap().tuning[&bowser], tuning);
    assert!(Tuning::default().set("tilt_turn_up", "1").is_err());
}

#[test]
fn fighter_tilt_settings_are_independent_of_ledge_recipes() {
    let catalog = Catalog::parse(
        "[kirby.settings]\ntilt_turn_down=true\ntilt_turn_forward=true\ntilt_turn_up=true\n\
         [kirby.neutral.down_tilt]\nstart_delay=1\nactions=walk_to_opponent:0.8:1:10, facing_input:a:0:0:50\n\
         [kirby.neutral.nair]\nstart_delay=0\nactions=short_hop_neutral_air:4\ndefault=true\n",
    )
    .unwrap();
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let expected = TiltSettings {
        down: true,
        forward: true,
        up: true,
    };
    assert_eq!(catalog.tuning[&kind].tilt_turn(kind), expected);
    let recipe = catalog
        .entries()
        .iter()
        .find(|entry| entry.choice == "down_tilt")
        .unwrap();
    assert!(!recipe.sequence.actions().is_empty());
    assert_eq!(catalog.tuning[&kind].tilt_turn(kind), expected);
    let neutral = catalog
        .entries()
        .iter()
        .find(|entry| entry.choice == "nair")
        .unwrap();
    assert!(neutral.default);
    assert_eq!(neutral.sequence.actions().len(), 1);
}

#[test]
fn selected_c_stick_tilts_aim_without_creating_attack_buttons() {
    for facing in [-1.0, 1.0] {
        let c = ManualContext {
            facing,
            ..context()
        };
        for (settings, right, expected_right) in [
            (
                TiltSettings {
                    up: true,
                    ..Default::default()
                },
                [0.0, 1.0],
                [-facing * 0.2, 0.8],
            ),
            (
                TiltSettings {
                    forward: true,
                    ..Default::default()
                },
                [facing, 0.0],
                [-facing, 0.0],
            ),
        ] {
            let mut posture = Posture::default();
            let out = posture.sample_configured(
                true,
                false,
                true,
                settings,
                0,
                [0.0; 2],
                right,
                Some(-facing),
                c,
            );
            assert_eq!(out.stick, Some([-facing * if settings.up { 0.2 } else { 0.5 }, 0.0]));
            assert_eq!((out.requested, out.owned), (0, 0));
            assert_eq!(
                Posture::configured_c_stick(settings, 0, [0.0; 2], right, Some(-facing), c)
                    .unwrap()
                    .1,
                expected_right
            );
            assert_eq!(
                posture
                    .sample_configured(
                        true,
                        false,
                        false,
                        settings,
                        0,
                        [0.0; 2],
                        right,
                        Some(-facing),
                        c
                    )
                    .stick,
                None
            );
            assert_eq!(
                posture
                    .sample_configured(
                        true,
                        false,
                        true,
                        TiltSettings::default(),
                        0,
                        [0.0; 2],
                        right,
                        Some(-facing),
                        c
                    )
                    .stick,
                None
            );
            assert_eq!(
                posture
                    .sample_configured(
                        false,
                        false,
                        true,
                        settings,
                        0,
                        [0.0; 2],
                        right,
                        Some(-facing),
                        c
                    )
                    .stick,
                None
            );
        }
    }
}

#[test]
fn configured_tilts_yield_to_other_inputs_and_invalid_observations() {
    let settings = TiltSettings {
        down: false,
        forward: true,
        up: true,
    };
    for (buttons, left, right, target, c) in [
        (MAPPER_A, [0.0, 1.0], [0.0, 0.0], Some(-1.0), context()),
        (MAPPER_B, [0.0, 0.0], [1.0, 0.0], Some(-1.0), context()),
        (0, [0.0, 0.0], [f32::NAN, 1.0], Some(-1.0), context()),
        (0, [0.0, 0.0], [0.0, 0.0], Some(-1.0), context()),
        (
            MAPPER_RIGHT_STICK_LEFT,
            [0.0, 0.0],
            [0.0, 0.0],
            Some(-1.0),
            context(),
        ),
        (0, [0.0, 0.0], [1.0, 0.0], None, context()),
        (
            0,
            [0.0, 0.0],
            [1.0, 0.0],
            Some(-1.0),
            ManualContext {
                situation: situation::AIR,
                ..context()
            },
        ),
        (
            0,
            [0.0, 0.0],
            [1.0, 0.0],
            Some(-1.0),
            ManualContext {
                stopped: true,
                ..context()
            },
        ),
        (
            0,
            [0.0, 0.0],
            [1.0, 0.0],
            Some(-1.0),
            ManualContext {
                status: status::DAMAGE,
                ..context()
            },
        ),
    ] {
        assert_eq!(
            Posture::configured_c_stick(settings, buttons, left, right, target, c),
            None
        );
    }
    for status in [status::ATTACK_HI3, status::ATTACK_S3] {
        let c = ManualContext {
            status,
            stopped: true,
            ..context()
        };
        assert!(
            Posture::configured_c_stick(settings, 0, [0.0; 2], [1.0, 0.0], Some(-1.0), c).is_some()
        );
        assert!(Posture::needs_configured_target(
            status,
            situation::GROUND,
            true
        ));
    }
}

#[test]
fn side_aliases_const_constructor_matches_default() {
    const INITIAL: TiltSideAliases = TiltSideAliases::new();
    let mut from_const = INITIAL;
    let mut from_default = TiltSideAliases::default();
    for (trace, direction) in [
        (
            ButtonTrace {
                held: MAPPER_RIGHT_STICK_RIGHT,
                pressed: MAPPER_RIGHT_STICK_RIGHT,
                ..Default::default()
            },
            Some(-1.0),
        ),
        (
            ButtonTrace {
                previous: MAPPER_RIGHT_STICK_RIGHT,
                released: MAPPER_RIGHT_STICK_RIGHT,
                ..Default::default()
            },
            None,
        ),
    ] {
        assert_eq!(
            from_const.apply(trace, direction),
            from_default.apply(trace, direction)
        );
    }
}

#[test]
fn side_aliases_keep_physical_press_and_release_without_extra_attack_edges() {
    let mut aliases = TiltSideAliases::default();
    let physical = ButtonTrace {
        held: MAPPER_RIGHT_STICK_RIGHT,
        pressed: MAPPER_RIGHT_STICK_RIGHT,
        ..Default::default()
    };
    let first = aliases.apply(physical, Some(-1.0));
    assert_eq!(first.held, MAPPER_RIGHT_STICK_LEFT);
    assert_eq!(first.pressed, MAPPER_RIGHT_STICK_LEFT);
    let held = ButtonTrace {
        held: MAPPER_RIGHT_STICK_RIGHT,
        previous: MAPPER_RIGHT_STICK_RIGHT,
        ..Default::default()
    };
    let changed = aliases.apply(held, Some(1.0));
    assert_eq!(changed.previous, MAPPER_RIGHT_STICK_LEFT);
    assert_eq!(changed.held, MAPPER_RIGHT_STICK_RIGHT);
    assert_eq!(changed.pressed, 0);
    let release = ButtonTrace {
        previous: MAPPER_RIGHT_STICK_RIGHT,
        released: MAPPER_RIGHT_STICK_RIGHT,
        ..Default::default()
    };
    assert_eq!(
        aliases.apply(release, None).released,
        MAPPER_RIGHT_STICK_RIGHT
    );
    let mut aliases = TiltSideAliases::default();
    aliases.apply(physical, Some(-1.0));
    let released = aliases.apply(release, None);
    assert_eq!(
        (released.previous, released.released),
        (MAPPER_RIGHT_STICK_LEFT, MAPPER_RIGHT_STICK_LEFT)
    );
    assert_eq!(released.pressed, 0);
}

#[test]
fn down_setting_converts_to_c_stick_and_can_be_disabled() {
    let mut posture = Posture::default();
    let down = TiltSettings {
        down: true,
        ..Default::default()
    };
    let enabled = posture.sample_configured(
        true,
        false,
        true,
        down,
        MAPPER_A,
        [0.0, -1.0],
        [0.0; 2],
        Some(-1.0),
        context(),
    );
    assert_eq!(enabled.stick, None);
    assert_eq!(enabled.requested, 0);
    let disabled = posture.sample_configured(
        true,
        false,
        true,
        TiltSettings::default(),
        MAPPER_A,
        [0.0, -1.0],
        [0.0; 2],
        Some(-1.0),
        context(),
    );
    assert_eq!(disabled.stick, None);
}

#[test]
fn consumed_attacks_and_disabled_turns_cannot_replay() {
    let away = ManualContext { facing: -1., ..context() };
    let mut turn = TiltTurn::new();
    let mut modes = TiltSettings { down: true, up: true, forward: false };
    let consumed = ButtonTrace { pressed: MAPPER_A, ..Default::default() };
    assert!(turn.sample(0, modes, true, consumed, [0., -0.6], [0.; 2], Some(1.), away).is_none());
    let toward = turn.sample(1, modes, true, Default::default(), [0.; 2], [0., -1.], Some(1.), away);
    assert_eq!(toward.unwrap().stick, Some([0.62, 0.]));
    modes.down = false;
    let turned = ManualContext { facing: 1., status: status::TURN, ..away };
    let release = turn.sample(2, modes, true, Default::default(), [0.; 2], [0.; 2], Some(1.), turned);
    assert_eq!(release.unwrap().requested, 0);
    modes.down = true;
    assert!(turn.sample(3, modes, true, Default::default(), [0.; 2], [0.; 2], Some(1.), turned).is_none());
}

#[test]
fn tap_waits_for_facing_even_after_the_physical_attack_was_released() {
    use kirby_assist_core::fighters::fighter_kinds::{KIRBY, LUCINA};
    for kind in [KIRBY, LUCINA] {
        let settings = Tuning::default().tilt_turn(kind);
        for side in [-1., 1.] {
            for c in [true, false] {
                let mut turn = TiltTurn::new();
                let away = ManualContext { facing: -side, status: status::SQUAT_WAIT, ..context() };
                let attack = ButtonTrace { held: MAPPER_A, pressed: MAPPER_A, ..Default::default() };
                let (buttons, left, right) = if c {
                    (ButtonTrace::default(), [0.; 2], [0., -1.])
                } else {
                    (attack, [0., -0.6], [0.; 2])
                };
                let first = turn.sample(0, settings, true, buttons, left, right, Some(side), away).unwrap();
                assert_eq!(first.stick, Some([side * 0.62, 0.]));
                assert_eq!(first.requested, 0);
                assert_ne!(first.owned & MAPPER_A, 0);
                let mut poll = |tick, pose| turn.sample(tick, settings, true, Default::default(),
                    [0.; 2], [0.; 2], Some(side), pose);
                for tick in 1..7 {
                    assert_eq!(poll(tick, away), Some(first));
                }
                let ready = ManualContext { facing: side, status: status::TURN, ..away };
                let press = poll(7, ready).unwrap();
                assert_eq!(press.requested, MAPPER_A);
                assert_eq!(press.stick, Some([0., -0.6]));
                assert_eq!(poll(8, ready), None);
            }
        }
    }
}

#[test]
fn held_tilt_only_attacks_once_and_stale_or_interrupted_turns_never_fire() {
    let settings = TiltSettings { down: true, ..Default::default() };
    let ready = ManualContext { facing: 1., status: status::WAIT, ..context() };
    let away = ManualContext { facing: -1., ..ready };
    let mut turn = TiltTurn::new();
    for tick in 0..20 {
        let packet = turn.sample(tick, settings, true, Default::default(), [0.; 2], [0., -1.],
            Some(1.), ready).unwrap();
        assert_eq!(packet.requested, if tick == 0 { MAPPER_A } else { 0 });
    }
    for (tick, target, pose) in [
        (1, None, ready), (1, Some(-1.), ready), (17, Some(1.), ready),
        (1, Some(1.), ManualContext { situation: situation::AIR, ..ready }),
        (1, Some(1.), ManualContext { stopped: true, ..ready }),
    ] {
        let mut turn = TiltTurn::new();
        assert_eq!(turn.sample(0, settings, true, Default::default(), [0.; 2], [0., -1.],
            Some(1.), away).unwrap().requested, 0);
        assert_eq!(turn.sample(tick, settings, true, Default::default(), [0.; 2], [0.; 2],
            target, pose).unwrap().requested, 0);
        assert!(turn.sample(tick + 1, settings, true, Default::default(), [0.; 2], [0.; 2],
            Some(1.), ready).is_none());
    }
}

#[test]
fn lucina_and_kirby_down_tilt_aim_before_startup_in_both_directions() {
    use kirby_assist_core::fighters::fighter_kinds::{KIRBY, LUCINA};
    use kirby_assist_core::live_input::LiveConfig;
    let mut config = LiveConfig::default();
    config.auto_turn_tilts_c_stick_tilt_mapping = true;
    for kind in [KIRBY, LUCINA] {
        let mut tuning = Tuning::default();
        tuning.set("tilt_turn_down", "true").unwrap();
        let settings = tuning.tilt_turn(kind);
        for side in [-1., 1.] {
            let ctx = ManualContext { facing: -side, ..context() };
            let packet = Posture::aim_tilt(settings, config.auto_turn_tilts_c_stick_tilt_mapping,
                ButtonTrace::default(), [0.; 2], [0., -1.], Some(side), ctx).unwrap();
            assert_eq!(packet.left[0].signum(), side);
            let right = packet.right.unwrap();
            assert!(right[1] < -right[0].abs());
            assert_eq!(right[0].signum(), side);
            let a = ButtonTrace { held: MAPPER_A, pressed: MAPPER_A, ..Default::default() };
            assert!(Posture::aim_tilt(settings, true, a, [0., -1.], [0.; 2], Some(side), ctx).is_none());
            let tilt = Posture::aim_tilt(settings, true, a, [0., -0.6], [0.; 2], Some(side), ctx).unwrap();
            assert_eq!(tilt.left[0].signum(), side);
        }
    }
}

#[test]
fn turnaround_remains_passive_against_committed_actions_and_safety() {
    for owner in [
        Owner::Ledge,
        Owner::AutoReact,
        Owner::Trip,
        Owner::Fair,
        Owner::Safety,
    ] {
        let mut ownership = ActionOwnership::new();
        let intents = [
            Intent {
                owner: Owner::Posture,
                present: true,
                committed: false,
            },
            Intent {
                owner,
                present: true,
                committed: owner != Owner::Safety,
            },
        ];
        assert_eq!(ownership.select(true, &intents), Some(owner));
        assert_eq!(ownership.select(false, &intents), None);
    }
}
