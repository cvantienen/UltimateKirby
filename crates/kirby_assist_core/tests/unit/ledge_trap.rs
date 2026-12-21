//! Host fixtures and regressions for file-only ledge recognition.
use super::*;
use crate::fighters::native_states::status::CLIFF_JUMP2;
use crate::shared::native_input::MAPPER_A;
use crate::shared::native_input::MAPPER_B;
use crate::shared::native_input::MAPPER_R;
use crate::shared::native_input::MAPPER_X;
use crate::shared::native_input::MAPPER_Y;
pub(super) fn context() -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        manual_input_epoch: 0,
        can_act: true,
        can_control: true,
        stopped: false,
        status: crate::fighters::native_states::status::WAIT,
        situation: crate::fighters::native_states::situation::GROUND,
        motion_frame: 0.0,
        motion_kind: crate::shared::timing::NO_MOTION_KIND,
        motion_rate: 1.0,
        position: [0.0, 0.0],
        velocity: [0.0, 0.0],
        ground_brake: Some(0.1),
        walk_stick: None,
        spacing_reach: None,
        facing: 1.0,
        previous_status: crate::fighters::native_states::status::WAIT,
        can_grab: true,
        can_tilt: true,
        can_forward_tilt: None,
        can_up_tilt: None,
        can_down_tilt: true,
        can_down_special: true,
        can_dash_attack: true,
        input_delay: 0.0,
        sequence_input_delay: 0.0,
        can_down_smash: true,
        can_jump: true,
        can_air_attack: true,
        air_physics: None,
        short_hop_speed: None,
        full_hop_speed: None,
        shield_stun_frames: None,
        shield_threat: false,
        shield_hit: false,
        shield_proximity: false,
        retreat_stick: None,
        shield_attacker: None,
        reaction_remaining: None,
        hit_confirmed: false,
        safe_ground: [true, true],
    }
}
pub(super) fn enemy(status: i32, vulnerable: bool) -> Opponent {
    Opponent {
        id: 2,
        status,
        previous_status: crate::fighters::native_states::status::WAIT,
        situation: crate::fighters::native_states::situation::GROUND,
        vulnerable,
        position: [5.0, 0.0],
        velocity: [0.0, 0.0],
        cliff_position: None,
        vulnerable_in: None,
        motion: None,
        attack_active: None,
        air_physics: None,
        actionable_in: None,
    }
}

fn input_settings() -> AssistSettings {
    let catalog = crate::sequence_config::Catalog::parse("[kirby.neutral.n]\nstart_delay=0\nactions=a\n[kirby.jump.j]\nstart_delay=0\nactions=b\n[kirby.roll.r]\nstart_delay=0\nactions=x\n[kirby.attack.a]\nstart_delay=0\nactions=y\n[kirby.drop.d]\nstart_delay=0\nactions=r").unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let p = profiles.profile(6).unwrap();
    crate::settings_menu::MenuSelection::new(&p.menu_options).settings(
        &p.menu_options,
        p.apply(AssistSettings {
            enabled: true,
            ..AssistSettings::default()
        }),
    )
}
fn frame(n: f32) -> GameplayContext {
    GameplayContext {
        motion_kind: crate::shared::timing::motion_hash("wait"),
        motion_frame: n,
        ..context()
    }
}
#[test]
fn every_recognized_getup_selects_only_its_file_timeline() {
    for (status, situation, previous, expected) in [
        (
            CLIFF_CLIMB,
            crate::fighters::native_states::situation::GROUND,
            CLIFF_WAIT,
            MAPPER_A,
        ),
        (
            CLIFF_JUMP1,
            crate::fighters::native_states::situation::AIR,
            CLIFF_WAIT,
            MAPPER_B,
        ),
        (
            CLIFF_ESCAPE,
            crate::fighters::native_states::situation::GROUND,
            CLIFF_WAIT,
            MAPPER_X,
        ),
        (
            CLIFF_ATTACK,
            crate::fighters::native_states::situation::GROUND,
            CLIFF_WAIT,
            MAPPER_Y,
        ),
        (
            crate::fighters::native_states::status::FALL,
            crate::fighters::native_states::situation::AIR,
            CLIFF_WAIT,
            MAPPER_R,
        ),
    ] {
        let mut trap = LedgeTrap::default();
        let output = trap.sample(
            input_settings(),
            0,
            frame(0.0),
            Some(Opponent {
                situation,
                previous_status: previous,
                ..enemy(status, false)
            }),
        );
        assert_eq!(output.requested, expected, "status {status:#x}");
    }
}
#[test]
fn stationary_wait_advances_each_getup_recipe_from_the_tracked_native_clock() {
    use crate::shared::observations::gameplay::MotionTiming;
    for (status, slot, button) in [
        (CLIFF_CLIMB, PresetSlot::Neutral, MAPPER_A),
        (CLIFF_ESCAPE, PresetSlot::Roll, MAPPER_X),
        (CLIFF_ATTACK, PresetSlot::Attack, MAPPER_Y),
        (CLIFF_JUMP1, PresetSlot::Jump, MAPPER_B),
    ] {
        let mut settings = input_settings();
        settings.sequence_overrides[slot as usize].as_mut().unwrap().start_delay = 2;
        let mut trap = LedgeTrap::default();
        let mut visits = LedgeVisits::default();
        let own = frame(20.0);
        for n in 0..=3 {
            let target = Opponent {
                previous_status: CLIFF_WAIT,
                motion: Some(MotionTiming { kind: 456, frame: n as f32, rate: 1.0, remaining: None }),
                ..enemy(status, false)
            };
            let expected = if n == 2 { button } else { 0 };
            let out = trap.sample_with_visits(&mut visits, settings, n, own, Some(target));
            assert_eq!(out.requested, expected, "status {status:#x}, frame {n}");
            for _ in 0..5 {
                let repeated = trap.sample_with_visits(&mut visits, settings, n, own, Some(target));
                assert_eq!(repeated.requested, expected);
                if n < 3 {
                    assert_eq!(repeated, out);
                }
            }
        }
        assert!(trap.manual_after_response(), "status {status:#x}");
    }
}

#[test]
fn current_hang_blocks_every_previous_option_recipe() {
    for status in [CLIFF_CATCH_MOVE, CLIFF_WAIT] {
        for previous_status in [
            CLIFF_CLIMB, CLIFF_ESCAPE, CLIFF_ATTACK, CLIFF_JUMP1, CLIFF_JUMP2, CLIFF_JUMP3,
        ] {
            let mut trap = LedgeTrap::default();
            let out = trap.sample(
                input_settings(), 0, frame(0.0),
                Some(Opponent {
                    previous_status,
                    situation: crate::fighters::native_states::situation::AIR,
                    cliff_position: Some([5.0, 0.0]),
                    ..enemy(status, false)
                }),
            );
            assert_eq!(out, ControllerOutput::default(), "hang {status:#x}, previous {previous_status:#x}");
            assert!(!trap.file_timeline_active());
            assert_eq!(trap.slot, None);
        }
    }
}

#[test]
fn nonhanging_previous_options_still_select_their_recipes() {
    for (previous_status, expected) in [
        (CLIFF_CLIMB, MAPPER_A), (CLIFF_ESCAPE, MAPPER_X), (CLIFF_ATTACK, MAPPER_Y),
        (CLIFF_JUMP1, MAPPER_B), (CLIFF_JUMP2, MAPPER_B), (CLIFF_JUMP3, MAPPER_B),
    ] {
        let mut trap = LedgeTrap::default();
        let out = trap.sample(
            input_settings(), 0, frame(0.0),
            Some(Opponent { previous_status, ..enemy(0, true) }),
        );
        assert_eq!(out.requested, expected, "previous {previous_status:#x}");
    }
    let mut trap = LedgeTrap::default();
    let out = trap.sample(
        input_settings(), 0, frame(0.0),
        Some(Opponent { previous_status: CLIFF_CLIMB, ..enemy(CLIFF_ATTACK, true) }),
    );
    assert_eq!(out.requested, MAPPER_Y);
}

#[test]
fn hanging_and_ordinary_airborne_movement_do_not_start_an_option() {
    for target in [
        enemy(CLIFF_WAIT, false),
        Opponent {
            situation: crate::fighters::native_states::situation::AIR,
            ..enemy(crate::fighters::native_states::status::FALL, false)
        },
        enemy(crate::fighters::native_states::status::DEAD, false),
    ] {
        let mut trap = LedgeTrap::default();
        assert_eq!(
            trap.sample(input_settings(), 0, frame(0.0), Some(target))
                .requested,
            0
        );
        assert!(!trap.file_timeline_active());
    }
}
#[test]
fn missing_selected_row_has_no_fallback_input_or_move_window() {
    let mut settings = input_settings();
    settings.sequence_overrides[0] = None;
    let mut trap = LedgeTrap::default();
    for n in 0..4 {
        assert_eq!(
            trap.sample(settings, n, frame(n as f32), Some(enemy(CLIFF_CLIMB, true)))
                .requested,
            0
        );
    }
    assert!(!trap.needs_response_observation());
    assert!(!trap.reserves_response(Some(enemy(CLIFF_CLIMB, true))));
    assert_eq!(trap.action_name(), "missing_sequence");
}
#[test]
fn disabling_releasing_or_leaving_gameplay_resets_the_timeline() {
    for changed in [
        GameplayContext {
            held: false,
            ..frame(1.0)
        },
        GameplayContext {
            gameplay: false,
            ..frame(1.0)
        },
    ] {
        let mut trap = LedgeTrap::default();
        let settings = input_settings();
        assert_eq!(
            trap.sample(settings, 0, frame(0.0), Some(enemy(CLIFF_CLIMB, false)))
                .requested,
            MAPPER_A
        );
        assert_eq!(
            trap.sample(settings, 1, changed, None),
            ControllerOutput::default()
        );
        assert!(!trap.file_timeline_active());
        assert_eq!(trap.target(), None);
    }
    let mut trap = LedgeTrap::default();
    let mut settings = input_settings();
    trap.sample(settings, 0, frame(0.0), Some(enemy(CLIFF_CLIMB, false)));
    settings.enabled = false;
    assert_eq!(
        trap.sample(settings, 1, frame(1.0), None),
        ControllerOutput::default()
    );
}
#[test]
fn mapper_clock_reversal_cancels_and_completed_inputs_do_not_repeat() {
    let mut trap = LedgeTrap::default();
    let settings = input_settings();
    let first = trap.sample(settings, 10, frame(0.0), Some(enemy(CLIFF_CLIMB, false)));
    assert_eq!(first.requested, MAPPER_A);
    assert_eq!(trap.sample(settings, 10, frame(0.0), None), first);
    assert_eq!(trap.sample(settings, 11, frame(1.0), None).requested, 0);
    assert!(trap.manual_after_response());
    assert_eq!(
        trap.sample(settings, 12, frame(2.0), Some(enemy(CLIFF_CLIMB, false))),
        ControllerOutput::default()
    );
    assert_eq!(
        trap.sample(settings, 1, frame(0.0), None),
        ControllerOutput::default()
    );
    assert!(!trap.manual_after_response());
}

#[test]
fn menu_preview_runs_selected_timeline_once_without_getup_recognition() {
    let mut trap = LedgeTrap::default();
    trap.request_preview(PresetSlot::Jump);
    assert!(trap.needs_response_observation());
    // Ordinary idle opponent, outside the regular ledge tracking box.
    let opponent = Opponent {
        position: [100.0, 0.0],
        ..enemy(0, true)
    };
    let out = trap.sample(input_settings(), 0, frame(0.0), Some(opponent));
    assert_eq!(out.requested, MAPPER_B);
    let duplicate = trap.sample(input_settings(), 0, frame(0.0), Some(opponent));
    assert_eq!(duplicate, out);
    trap.sample(input_settings(), 1, frame(1.0), Some(opponent));
    assert!(trap.manual_after_response());
    assert!(!trap.preview_active());
    assert_eq!(
        trap.sample(input_settings(), 2, frame(2.0), Some(opponent))
            .requested,
        0
    );
}
#[test]
fn menu_preview_cancels_without_target_or_gameplay_and_on_damage() {
    for (ctx, opponent) in [
        (frame(0.0), None),
        (
            GameplayContext {
                gameplay: false,
                ..frame(0.0)
            },
            Some(enemy(0, true)),
        ),
        (
            GameplayContext {
                held: false,
                ..frame(0.0)
            },
            Some(enemy(0, true)),
        ),
        (
            GameplayContext {
                status: crate::fighters::native_states::status::DAMAGE,
                ..frame(0.0)
            },
            Some(enemy(0, true)),
        ),
    ] {
        let mut trap = LedgeTrap::default();
        trap.request_preview(PresetSlot::Neutral);
        assert_eq!(trap.sample(input_settings(), 0, ctx, opponent).requested, 0);
        assert!(!trap.preview_active());
    }
}

#[test]
fn sequence_walk_input_preserves_sub_eighty_percent_strength_in_both_facing_directions() {
    use crate::manual_controls::{ManualOverlay, TurboOutput, LEFT_STICK_DIRECTIONS};
    use crate::shared::native_input::mapped_stick_axis;
    use crate::shared::native_input::ButtonTrace;
    use crate::sequence_config::Catalog;
    for facing in [-1.0, 1.0] {
        for strength in [0.3, 0.4, 0.5, 0.6, 0.79, 0.8] {
            let catalog = Catalog::parse(&format!(
                "[yoshi.neutral.walk]\nstart_delay=0\nactions=walk:facing:8:{strength}, grab"
            ))
            .unwrap();
            let mut settings = input_settings();
            settings.sequence_overrides[0] = Some(catalog.entries()[0].sequence);
            let mut trap = LedgeTrap::default();
            trap.request_preview(PresetSlot::Neutral);
            let ctx = GameplayContext {
                facing,
                ..frame(0.0)
            };
            let output = trap.sample(settings, 0, ctx, Some(enemy(0, true)));
            let stick = trap.requested_walk_stick().unwrap();
            assert_eq!(stick, [facing * strength, 0.0]);
            let mut overlay = ManualOverlay::default();
            let applied = overlay.apply_controls(
                ButtonTrace::default(),
                [0.0; 2],
                TurboOutput {
                    stick: output.stick,
                },
                (1 << 21) | (1 << 23),
                0,
                output.owned,
            );
            assert_eq!(applied.stick, stick);
            assert_eq!(applied.buttons.held & LEFT_STICK_DIRECTIONS, 0);
            assert_eq!(
                mapped_stick_axis(applied.stick[0]),
                (facing * strength * 127.0) as i8
            );
            assert_ne!(mapped_stick_axis(applied.stick[0]), 0);
            // Completion releases the walking override before delivering Grab.
            let next = GameplayContext {
                position: [facing * 8.0, 0.0],
                facing,
                ..frame(1.0)
            };
            assert_eq!(
                trap.sample(settings, 1, next, Some(enemy(0, true)))
                    .requested,
                MAPPER_R
            );
            assert!(trap.requested_walk_stick().is_none());
        }
    }
}

#[test]
fn walk_to_opponent_preserves_low_strength_until_its_explicit_frame_limit() {
    use crate::shared::native_input::mapped_stick_axis;
    use crate::sequence_config::Catalog;
    for direction in [-1.0, 1.0] {
        for strength in [0.3, 0.4, 0.5, 0.6, 0.79, 0.8] {
            let catalog = Catalog::parse(&format!("[yoshi.neutral.walk]\nstart_delay=0\nactions=walk_to_opponent:{strength}:2:0, grab")).unwrap();
            let mut settings = input_settings();
            settings.sequence_overrides[0] = Some(catalog.entries()[0].sequence);
            let mut trap = LedgeTrap::default();
            trap.request_preview(PresetSlot::Neutral);
            let opponent = Opponent {
                position: [direction * 5.0, 0.0],
                ..enemy(0, true)
            };
            for tick in 0..2 {
                let ctx = GameplayContext {
                    facing: direction,
                    ..frame(tick as f32)
                };
                trap.sample(settings, tick, ctx, Some(opponent));
                let stick = trap.requested_walk_stick().unwrap();
                assert_eq!(stick, [direction * strength, 0.0]);
                assert_eq!(
                    mapped_stick_axis(stick[0]),
                    (direction * strength * 127.0) as i8
                );
            }
            let out = trap.sample(
                settings,
                2,
                GameplayContext {
                    facing: direction,
                    ..frame(2.0)
                },
                Some(opponent),
            );
            assert_eq!(out.requested, MAPPER_R);
            assert!(trap.requested_walk_stick().is_none());
        }
    }
}

#[test]
fn button_slots_execute_authored_delays_and_holds_without_a_ledge_or_move_readiness() {
    let c = crate::sequence_config::Catalog::parse("[kirby.x.route]\ndefault=true\nstart_delay=2\nactions=hold:a:3\n[kirby.y.route]\ndefault=true\nstart_delay=0\nactions=hold:b:2\n").unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&c).unwrap();
    let p = profiles.profile(6).unwrap();
    let s = crate::settings_menu::MenuSelection::new(&p.menu_options).settings(
        &p.menu_options,
        AssistSettings {
            enabled: true,
            ..Default::default()
        },
    );
    for (slot, expected) in [
        (
            PresetSlot::X,
            [
                0,
                0,
                crate::shared::native_input::MAPPER_A,
                crate::shared::native_input::MAPPER_A,
                crate::shared::native_input::MAPPER_A,
                0,
            ],
        ),
        (
            PresetSlot::Y,
            [
                crate::shared::native_input::MAPPER_B,
                crate::shared::native_input::MAPPER_B,
                0,
                0,
                0,
                0,
            ],
        ),
    ] {
        let mut trap = LedgeTrap::default();
        trap.request_preview(slot);
        for (n, buttons) in expected.into_iter().enumerate() {
            let ctx = GameplayContext {
                can_act: false,
                can_control: false,
                situation: crate::fighters::native_states::situation::AIR,
                motion_frame: n as f32,
                motion_kind: 123,
                ..context()
            };
            assert_eq!(
                trap.sample(s, n as i64, ctx, Some(enemy(0, true)))
                    .requested,
                buttons
            );
        }
    }
}

#[test]
fn ness_can_execute_first_neutral_recipe_without_other_ledge_entries() {
    use crate::fighters::fighter_profiles::FighterProfiles;
    use crate::shared::native_input::*;
    use crate::settings_menu::MenuSelection;
    let mut profiles = FighterProfiles::default();
    let catalog = crate::sequence_config::Catalog::parse(
        "[ness.neutral.first]\ndefault=true\nstart_delay=0\nactions=x\n",
    ).unwrap();
    profiles.add_sequence_choices(&catalog).unwrap();
    let profile = profiles.profile(10).unwrap();
    let p = &profile.menu_options;
    let base = profile.apply(AssistSettings {
        enabled: true,
        ..AssistSettings::default()
    });
    let settings = MenuSelection::new(p).settings(p, base);
    assert!(settings.enabled);
    assert!(settings.sequence_overrides[0].is_some());
    assert!(settings.sequence_overrides[1..5]
        .iter()
        .all(Option::is_none));
    let mut trap = LedgeTrap::default();
    trap.sample(settings, 0, frame(0.), Some(enemy(CLIFF_WAIT, false)));
    assert_eq!(
        trap.sample(settings, 1, frame(1.), Some(enemy(CLIFF_CLIMB, true)))
            .requested,
        MAPPER_X
    );
    assert!(
        !profile
            .apply(AssistSettings {
                enabled: false,
                ..base
            })
            .enabled
    );
}

#[test]
fn replay_sticky_ledge_option_cannot_follow_damage_or_respawn() {
    use crate::fighters::native_states::status;
    for status in [
        status::DAMAGE_FLY, status::DEAD, status::REBIRTH, status::CAPTURE_PULLED,
        status::THROWN, status::CLIFF_ROBBED, -1,
    ] {
        let mut e = enemy(status, false);
        e.previous_status = CLIFF_ESCAPE;
        assert_eq!(response_slot(e, true), None);
    }
}

#[test]
fn an_observation_gap_cannot_transfer_an_anchor_to_another_fighter() {
    let mut trap = LedgeTrap::default();
    let hanging = Opponent { cliff_position: Some([20., 0.]), ..enemy(CLIFF_WAIT, false) };
    trap.sample(input_settings(), 0, frame(0.), Some(hanging));
    assert!(trap.anchor.is_some());
    trap.sample(input_settings(), 1, frame(1.), None);
    let other = Opponent { id: 3, cliff_position: None, ..hanging };
    trap.sample(input_settings(), 2, frame(2.), Some(other));
    assert_eq!(trap.anchor, None);
    assert_eq!(trap.inward, 0.);
}
