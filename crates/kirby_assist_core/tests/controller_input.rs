use kirby_assist_core::live_input::{LiveSettings, RawAutoControls};
use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput};
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::settings_menu::MenuSelection;
use kirby_assist_core::policies::ledge_trap::{InputTimeline, LedgeTrap, CLIFF_CLIMB};
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, MotionTiming, Opponent};
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::sequence_config::{Action, Catalog, persist};
use kirby_assist_core::config::settings::AssistSettings;
fn context(frame: f32, facing: f32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing,
        ..Default::default()
    }
}
fn airborne(frame: f32, facing: f32) -> GameplayContext {
    GameplayContext { situation: kirby_assist_core::fighters::native_states::situation::AIR, ..context(frame, facing) }
}

fn enemy(frame: f32, x: f32) -> Opponent {
    Opponent {
        id: 2,
        position: [x, 0.],
        motion: Some(MotionTiming {
            kind: 2,
            frame,
            rate: 1.,
            remaining: None,
        }),
        ..Default::default()
    }
}
fn sequence(action: &str) -> kirby_assist_core::sequence_config::Sequence {
    Catalog::parse(&format!(
        "[kirby.x.test]\nstart_delay=0\nactions={action}\n"
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
#[test]
fn buttons_and_both_sticks_are_sent_together_and_capture_their_own_reference() {
    let recipe = sequence("controller_input:a+b+x:0.5:-0.2:-0.75:0.4:4:facing:opponent");
    let mut timeline = InputTimeline::new(recipe, enemy(0., 10.));
    assert!(!timeline.inputs_only());
    let out = timeline.sample(
        AssistSettings::default(),
        context(0., -1.),
        Some(enemy(0., 10.)),
        None,
        0.,
    );
    assert_eq!(out.stick, Some([-0.5, -0.2]));
    assert_eq!(timeline.right_stick(), [-0.75, 0.4]);
    assert_eq!(
        out.requested,
        MAPPER_A | MAPPER_B | MAPPER_X | MAPPER_RIGHT_STICK_LEFT | MAPPER_RIGHT_STICK_UP
    );
    let next = timeline.sample(
        AssistSettings::default(),
        context(1., 1.),
        Some(enemy(1., -10.)),
        None,
        0.,
    );
    assert_eq!(next.stick, out.stick);
    assert_eq!(timeline.right_stick(), [-0.75, 0.4]);
    assert_eq!(next.requested, out.requested); // Turning/crossing cannot invert a held step.
    timeline.sample(AssistSettings::default(), context(2., 1.), None, None, 0.);
    assert!(timeline.finished());
}
#[test]
fn screen_relative_controller_does_not_require_an_enemy_or_move_readiness() {
    let recipe = sequence("controller_input:b:1:0:0:0:3");
    let mut timeline = InputTimeline::new(recipe, enemy(0., 10.));
    assert!(timeline.inputs_only());
    let out = timeline.sample(
        AssistSettings::default(),
        airborne(0., -1.),
        None,
        None,
        0.,
    );
    assert_eq!(out.requested, MAPPER_B);
    assert_eq!(out.stick, Some([1., 0.]));
}
#[test]
fn controller_save_roundtrip_preserves_all_fields_and_rejects_invalid_values() {
    let source = "[kirby.x.test]\nstart_delay=0\nactions=controller_input:a+b+x+y+l+r+zl+zr:0.5:-1:1:-0.5:255:opponent:facing\n";
    let entry = Catalog::parse(source).unwrap().entries()[0].clone();
    let saved =
        persist::update(source, 6, entry.slot, &entry.choice, entry.sequence, false).unwrap();
    assert_eq!(
        Catalog::parse(&saved).unwrap().entries()[0].sequence,
        entry.sequence
    );
    for bad in [
        "controller_input:a:2:0:0:0:4",
        "controller_input:a:0:0:0:0:0",
        "controller_input:a:0:0:0:NaN:4",
        "controller_input:a:0:0:0:0:4:ledge",
        "controller_input:plus:0:0:0:0:4",
    ] {
        assert!(
            Catalog::parse(&format!("[kirby.x.test]\nstart_delay=0\nactions={bad}\n")).is_err(),
            "{bad}"
        );
    }
    assert!(matches!(
        entry.sequence.actions()[0],
        Action::Controller { frames: 255, .. }
    ));
}


#[test]
fn replay_mash_pauses_without_repeating_and_stops_on_release() {
    let settings = LiveSettings { auto_mash: true, ..Default::default() };
    let mut mash = RawAutoControls::default();
    mash.update(settings, 1, 42, true);
    let first = mash.mash_stick().unwrap();
    mash.pause_inputs();
    mash.update(settings, 1, 42, true);
    assert_eq!(mash.mash_stick(), None);
    mash.update(settings, 2, 42, true);
    assert_ne!(mash.mash_stick().unwrap(), first);
    mash.update(settings, 2, 42, false);
    assert_eq!(mash.mash_stick(), None);
}

#[test]
fn bowser_defaults_deliver_mirrored_input_edges_without_a_facing_wait() {
    let source = "[bowser.dpad_left.reverse_fire_breath]\nstart_delay=0\ndefault=true\nactions=opponent_input:none:-1:0:1,input:b:0:0:1,opponent_input:none:1:0:2\n[bowser.dpad_right.reverse_flying_slam]\nstart_delay=0\ndefault=true\nactions=opponent_input:b:-1:0:1,opponent_input:none:1:0:2\n";
    let catalog = Catalog::parse(source).unwrap();
    let entries: Vec<_> = catalog
        .entries()
        .iter()
        .filter(|e| {
            e.fighter_kind == kirby_assist_core::fighters::fighter_kinds::BOWSER
                && matches!(
                    e.choice.as_str(),
                    "reverse_fire_breath" | "reverse_flying_slam"
                )
        })
        .collect();
    assert_eq!(entries.len(), 2);
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    for entry in entries {
        assert!(entry.default);
        let saved =
            persist::update(source, 15, entry.slot, &entry.choice, entry.sequence, false).unwrap();
        let parsed = Catalog::parse(&saved).unwrap();
        let saved = parsed.find(15, entry.slot, &entry.choice).unwrap();
        assert_eq!(saved.actions(), entry.sequence.actions());
        for side in [-1., 1.] {
            for facing in [-1., 1.] {
                let mut timeline = InputTimeline::new(entry.sequence, enemy(0., side * 10.));
                assert!(!timeline.inputs_only());
                let neutral = entry.choice == "reverse_fire_breath";
                for frame in 0..if neutral { 4 } else { 3 } {
                    let frame = frame as f32;
                    let pose = airborne(frame, facing);
                    let output = timeline.sample(
                        AssistSettings::default(),
                        pose,
                        Some(enemy(frame, side * 10.)),
                        None,
                        0.,
                    );
                    let (x, b) = if neutral {
                        if frame == 0. {
                            (-side, 0)
                        } else if frame == 1. {
                            (0., MAPPER_B)
                        } else {
                            (side, 0)
                        }
                    } else if frame == 0. {
                        (-side, MAPPER_B)
                    } else {
                        (side, 0)
                    };
                    assert_eq!(output.stick, Some([x, 0.]));
                    assert_eq!(output.requested, b);
                    assert_eq!(
                        timeline.sample(
                            AssistSettings::default(),
                            pose,
                            Some(enemy(frame, -side * 10.)),
                            None,
                            0.
                        ),
                        output
                    );
                }
            }
        }
    }
}
#[test]
fn opponent_input_cancels_when_the_target_disappears_and_rejects_bad_values() {
    let text = "[bowser.dpad_left.test]\nstart_delay=0\nactions=opponent_input:b:1:0:2\n";
    let sequence = Catalog::parse(text).unwrap().entries()[0].sequence;
    let mut timeline = InputTimeline::new(sequence, enemy(0., 10.));
    assert_eq!(
        timeline
            .sample(AssistSettings::default(), airborne(0., 1.), None, None, 0.)
            .requested,
        0
    );
    assert!(timeline.finished());
    assert!(Catalog::parse(&text.replace(":1:0:2", ":2:0:2")).is_err());
    assert!(Catalog::parse(&text.replace(":1:0:2", ":1:0:0")).is_err());
}

fn kirby_settings(source: &str, choice: Option<&str>) -> AssistSettings {
    let catalog = Catalog::parse(source).unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let profile = profiles.profile(6).unwrap();
    let presets = &profile.menu_options;
    let mut menu = MenuSelection::new(presets);
    if let Some(id) = choice {
        menu.choices[0] = presets.lists[0].options.iter().position(|option| option.id == id).unwrap();
    }
    menu.settings(presets, profile.apply(AssistSettings { enabled: true, ..Default::default() }))
}

fn ledge_pose(frame: f32, x: f32, facing: f32) -> GameplayContext {
    GameplayContext { position: [x, 0.], safe_ground: [true; 2], ..context(frame, facing) }
}

fn ledge_target() -> Opponent {
    Opponent { id: 2, status: CLIFF_CLIMB, position: [5., 0.], ..Default::default() }
}

#[test]
fn kirby_authored_nair_waits_exactly_five_frames_after_the_jump_input() {
    let settings = kirby_settings(include_str!("fixtures/legacy_sequences.txt"), Some("nair_wait"));
    let mut trap = LedgeTrap::default();
    let jump = trap.sample(settings, 0, ledge_pose(0.0, 0., 1.), Some(ledge_target()));
    assert_eq!(jump.requested, MAPPER_X);
    assert!(
        jump.native_short_hop,
        "a one-frame recipe jump must request native short-hop handling"
    );
    for frame in 1..=5 {
        assert_eq!(trap.sample(settings, frame, ledge_pose(frame as f32, 0., 1.), None).requested, 0);
    }
    assert_eq!(trap.sample(settings, 6, ledge_pose(6.0, 0., 1.), None).requested, MAPPER_A);
}
#[test]
fn changing_only_the_file_changes_the_start_and_each_inter_action_delay() {
    for (start, wait) in [(0, 0), (1, 1), (2, 2)] {
        let source = format!("[kirby.neutral.test]\nstart_delay={start}\nactions=short_hop,wait:{wait},neutral_air");
        let settings = kirby_settings(&source, None);
        let mut trap = LedgeTrap::default();
        for frame in 0..=start + wait + 2 {
            let out = trap.sample(settings, frame as i64, ledge_pose(frame as f32, 0., 1.), Some(ledge_target()));
            let expected = if frame == start {
                MAPPER_X
            } else if frame == start + 1 + wait {
                MAPPER_A
            } else {
                0
            };
            assert_eq!(
                out.requested, expected,
                "start={start}, wait={wait}, frame={frame}"
            );
        }
    }
}

#[test]
fn file_crossup_uses_authored_distance_then_observed_turn_before_one_grab() {
    let settings = kirby_settings(
        "[kirby.neutral.crossup_grab]\nstart_delay=0\ndefault=true\nactions=walk:facing:22:80%,face:opponent,input:r:0:0:1\n",
        Some("crossup_grab"),
    );
    let enemy = ledge_target();
    let mut trap = LedgeTrap::default();
    assert_eq!(
        trap.sample(settings, 0, ledge_pose(0.0, 0.0, 1.0), Some(enemy))
            .stick,
        Some([0.8, 0.0])
    );
    assert_eq!(
        trap.sample(settings, 1, ledge_pose(1.0, 21.0, 1.0), Some(enemy))
            .requested,
        0
    );
    assert_eq!(
        trap.sample(settings, 2, ledge_pose(2.0, 22.0, 1.0), Some(enemy))
            .stick,
        Some([-0.3, 0.0])
    );
    assert_eq!(
        trap.sample(settings, 3, ledge_pose(3.0, 22.0, -1.0), Some(enemy))
            .requested,
        MAPPER_R
    );
    assert_eq!(
        trap.sample(settings, 4, ledge_pose(4.0, 22.0, -1.0), None)
            .requested,
        0
    );
    assert!(trap.manual_after_response());
}

#[test]
fn one_native_history_releases_ledge_attack_and_creates_a_fresh_tech_edge() {
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_A | MAPPER_ZR,
        previous: MAPPER_A | MAPPER_ZR,
        ..ButtonTrace::default()
    };
    let mut report = |button| overlay.apply_controls(
        human, [0.; 2], TurboOutput::default(), 0, button, MAPPER_A | MAPPER_ZR,
    );
    assert_eq!(report(MAPPER_A).buttons.held, MAPPER_A);
    let tech = report(MAPPER_ZR);
    assert_eq!(tech.buttons.pressed & MAPPER_ZR, MAPPER_ZR);
    assert_eq!(tech.buttons.released & MAPPER_A, MAPPER_A);
    assert_eq!(tech.buttons.previous & MAPPER_ZR, 0);
}

#[test]
fn raw_scheduler_cancellation_wins_even_on_an_identical_native_tick() {
    let mut controls = RawAutoControls::default();
    let settings = LiveSettings {
        auto_mash: true,
        auto_tech: true,
        ..Default::default()
    };
    controls.update(settings, 1, 1, true);
    assert!(controls.mash_stick().is_some());
    controls.update(settings, 1, 1, false);
    assert!(controls.mash_stick().is_none());
    controls.update(settings, 1, 1, true);
    assert!(controls.mash_stick().is_none());
    controls.update(settings, 2, 1, true);
    assert_eq!(controls.mash_stick(), Some([1.0, 0.0]));
}

#[test]
fn additive_tech_request_is_applied_without_takeover_or_reserved_dpad() {
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_A,
        previous: MAPPER_A,
        ..ButtonTrace::default()
    };
    let press = overlay.apply_controls(human, [0.2, 0.0], TurboOutput::default(), 0, MAPPER_ZR, 0);
    assert_eq!(press.buttons.held, MAPPER_A | MAPPER_ZR);
    assert_eq!(press.buttons.pressed, MAPPER_ZR);
    let release = overlay.apply_controls(human, [0.2, 0.0], TurboOutput::default(), 0, 0, 0);
    assert_eq!(release.buttons.released, MAPPER_ZR);
    assert_eq!(release.buttons.held, MAPPER_A);
}
