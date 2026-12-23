mod support;

use kirby_assist_core::shared::observations::gameplay::{GameplayContext, MotionTiming, Opponent};
use kirby_assist_core::policies::ledge_trap::{InputTimeline, SEQUENCE_BUTTONS};
use kirby_assist_core::manual_controls::{
    AssistGuardHandoff, ManualOverlay, TurboOutput, LEFT_STICK_DIRECTIONS,
};
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::sequence_config::{Catalog, persist};
use kirby_assist_core::config::settings::AssistSettings;
fn config(
    actions: &str,
    ground: bool,
    reaction: bool,
) -> kirby_assist_core::sequence_config::Sequence {
    Catalog::parse(&format!(
        "[bowser.{}.test]\nstart_delay=0\nground_only={ground}\n{}actions={actions}\n",
        if reaction { "auto_react" } else { "roll" },
        if reaction {
            "reaction=auto_roll:24:10\n"
        } else {
            ""
        }
    ))
    .unwrap()
    .entries()[0]
        .sequence
}
fn enemy(frame: f32) -> Opponent {
    Opponent {
        id: 2,
        status: kirby_assist_core::fighters::native_states::ESCAPE_F,
        position: [20., 0.],
        motion: Some(MotionTiming {
            kind: 2,
            frame,
            rate: 1.,
            remaining: Some(8.),
        }),
        ..Default::default()
    }
}
fn ctx(frame: f32) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        motion_kind: 1,
        motion_frame: frame,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}
#[test]
fn fresh_manual_intent_cannot_cancel_or_mix_into_ordinary_reaction_tape() {
    let s = config("up_special:3", true, true);
    let mut t = InputTimeline::new(s, enemy(0.));
    assert_eq!(
        t.sample(
            AssistSettings::default(),
            ctx(0.),
            Some(enemy(0.)),
            None,
            0.
        )
        .requested
            & MAPPER_B,
        MAPPER_B
    );
    let c = GameplayContext {
        manual_input_epoch: 1,
        ..ctx(0.)
    };
    assert_eq!(
        t.sample(AssistSettings::default(), c, Some(enemy(0.)), None, 0.)
            .owned,
        kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS
    );
    assert!(!t.finished());
}
#[test]
fn ground_only_prevents_aerial_up_b_after_leaving_floor() {
    let mut t = InputTimeline::new(config("run:opponent:6,up_special:3", true, true), enemy(0.));
    assert_eq!(
        t.sample(
            AssistSettings::default(),
            ctx(0.),
            Some(enemy(0.)),
            None,
            0.
        )
        .requested,
        0
    );
    let c = GameplayContext {
        situation: kirby_assist_core::fighters::native_states::situation::AIR,
        position: [7., 0.],
        ..ctx(1.)
    };
    assert_eq!(
        t.sample(AssistSettings::default(), c, Some(enemy(1.)), None, 0.)
            .owned,
        0
    );
    assert!(t.finished());
}
#[test]
fn existing_grounded_start_filters_do_not_cancel_aerial_sequences_without_opt_in() {
    let mut t = InputTimeline::new(config("short_hop:1,up_special:3", false, true), enemy(0.));
    t.sample(
        AssistSettings::default(),
        ctx(0.),
        Some(enemy(0.)),
        None,
        0.,
    );
    let c = GameplayContext {
        situation: kirby_assist_core::fighters::native_states::situation::AIR,
        ..ctx(1.)
    };
    assert_eq!(
        t.sample(AssistSettings::default(), c, Some(enemy(1.)), None, 0.)
            .requested
            & MAPPER_B,
        MAPPER_B
    );
    assert!(!t.finished());
    let mut literal = InputTimeline::new(config("up_special:3", false, false), enemy(0.));
    literal.sample(
        AssistSettings::default(),
        ctx(0.),
        Some(enemy(0.)),
        None,
        0.,
    );
    assert_ne!(
        literal
            .sample(
                AssistSettings::default(),
                GameplayContext {
                    manual_input_epoch: 1,
                    ..ctx(1.)
                },
                Some(enemy(1.)),
                None,
                0.
            )
            .owned,
        0
    );
}
#[test]
fn suppressed_held_shield_requires_a_real_release_and_does_not_gain_a_fresh_edge() {
    let mut h = AssistGuardHandoff::new();
    let mut overlay = ManualOverlay::default();
    let human = ButtonTrace {
        held: MAPPER_ZR,
        previous: MAPPER_ZR,
        ..Default::default()
    };
    let blocked = h.sample(true, human, MAPPER_ZR, MAPPER_ZR, 0);
    overlay.apply_controls(
        human,
        [1., 0.],
        TurboOutput {
            stick: Some([1., 0.]),
            ..Default::default()
        },
        0,
        0,
        blocked,
    );
    for _ in 0..4 {
        let blocked = h.sample(false, human, MAPPER_ZR, 0, 0);
        let out = overlay.apply_controls(human, [1., 0.], TurboOutput::default(), 0, 0, blocked);
        assert_eq!(out.buttons.held & MAPPER_ZR, 0);
        assert_eq!(out.buttons.pressed & MAPPER_ZR, 0);
    }
    let human = ButtonTrace::default();
    let blocked = h.sample(false, human, MAPPER_ZR, 0, 0);
    overlay.apply_controls(human, [0., 0.], TurboOutput::default(), 0, 0, blocked);
    let human = ButtonTrace {
        held: MAPPER_ZR,
        pressed: MAPPER_ZR,
        ..Default::default()
    };
    let blocked = h.sample(false, human, MAPPER_ZR, 0, 0);
    let out = overlay.apply_controls(human, [0., 0.], TurboOutput::default(), 0, 0, blocked);
    assert_eq!(out.buttons.pressed & MAPPER_ZR, MAPPER_ZR);
}
#[test]
fn ground_only_saves_roundtrip_without_duplicate_flags() {
    let source="[bowser.auto_react.test]\nstart_delay=0\nactions=up_special:3\nreaction=auto_roll:24:10\n";
    let entry = Catalog::parse(source).unwrap().entries()[0].clone();
    let mut s = entry.sequence;
    s.ground_only = true;
    let text = persist::update(source, 15, entry.slot, &entry.choice, s, false).unwrap();
    assert!(
        Catalog::parse(&text).unwrap().entries()[0]
            .sequence
            .ground_only
    );
    s.ground_only = false;
    let text = persist::update(&text, 15, entry.slot, &entry.choice, s, false).unwrap();
    assert!(!text.contains("ground_only"));
    assert!(Catalog::parse(&source.replace(
        "start_delay=0",
        "ground_only=true\nground_only=false\nstart_delay=0"
    ))
    .is_err());
}

#[test]
fn both_jump_buttons_signal_manual_takeover() {
    use kirby_assist_core::manual_controls::ManualTakeover;
    use kirby_assist_core::shared::native_input::{ControlLayout, MAPPER_X, MAPPER_ZL};
    let layout = ControlLayout::Default;
    let mut intent = ManualTakeover::new();
    intent.sample(layout.policy_buttons(0), [0.; 4]);
    assert_eq!(layout.policy_buttons(MAPPER_X), MAPPER_X);
    intent.sample(layout.policy_buttons(MAPPER_X), [0.; 4]);
    assert_eq!(intent.epoch(), 1);
    intent.sample(layout.policy_buttons(MAPPER_X | MAPPER_ZL), [0.; 4]);
    assert_eq!(intent.epoch(), 2);
}

#[test]
fn exclusive_tape_masks_all_physical_gameplay_buttons_through_wait_and_drift() {
    use kirby_assist_core::policies::ledge_trap::SEQUENCE_BUTTONS;
    use kirby_assist_core::shared::native_input::MAPPER_MENU;
    let mut tape = InputTimeline::new(
        config("wait:2,up_special:2,drift:opponent:1:3", false, true),
        enemy(0.),
    );
    let mut noisy = ManualOverlay::default();
    let mut clean = ManualOverlay::default();
    for overlay in [&mut noisy, &mut clean] {
        overlay.apply_controls(
            ButtonTrace::default(),
            [0.; 2],
            TurboOutput::default(),
            0,
            0,
            0,
        );
    }
    for frame in 0..7 {
        let c = GameplayContext {
            manual_input_epoch: frame as u64,
            ..ctx(frame as f32)
        };
        let out = tape.sample(
            AssistSettings::default(),
            c,
            Some(enemy(frame as f32)),
            None,
            0.,
        );
        assert_eq!(out.owned, SEQUENCE_BUTTONS);
        assert_eq!(tape.right_stick(), [0.; 2]);
        let buttons = SEQUENCE_BUTTONS;
        let human = ButtonTrace {
            held: buttons,
            previous: buttons,
            pressed: buttons,
            released: buttons,
        };
        let run = |overlay: &mut ManualOverlay, human, stick| {
            overlay.apply_controls(
                human,
                stick,
                TurboOutput {
                    stick: out.stick,
                    ..Default::default()
                },
                0,
                out.requested,
                out.owned,
            )
        };
        let a = run(&mut noisy, human, [-1., -1.]);
        let b = run(&mut clean, ButtonTrace::default(), [0.; 2]);
        assert_eq!(a.buttons, b.buttons, "frame {frame}");
        assert_eq!(a.stick, b.stick);
        assert_eq!(a.owned_buttons & buttons, buttons);
        assert_eq!(out.owned & MAPPER_MENU, 0);
    }
    assert!(!tape.finished());
    tape.sample(
        AssistSettings::default(),
        ctx(7.),
        Some(enemy(7.)),
        None,
        0.,
    );
    assert!(tape.finished());
    let handback = noisy.apply_controls(
        ButtonTrace {
            held: MAPPER_B,
            pressed: MAPPER_B,
            ..Default::default()
        },
        [-0.5, 0.],
        TurboOutput::default(),
        0,
        0,
        0,
    );
    assert_eq!(handback.buttons.held & MAPPER_B, MAPPER_B);
    assert_eq!(handback.stick, [-0.5, 0.]);
}

#[test]
fn absent_rules_preserve_prepared_reaction_storage_without_outputs() {
    use kirby_assist_core::policies::reaction_rules::{Runtime, sample_optional_simple};
    let mut runtime = Runtime::new();
    runtime.prepare();
    let before = runtime.policy().unwrap() as *const _;
    for _ in 0..3 {
        runtime.evaluate(|engine| sample_optional_simple(engine, true, None,
            AssistSettings::default(), ctx(0.), [None; 8], None, [true; 3]));
        assert_eq!(runtime.output().owned, 0);
        assert_eq!(runtime.policy().unwrap() as *const _, before);
    }
}

#[test]
fn reaction_runtime_reset_preserves_prepared_storage_but_clears_actions() {
    use kirby_assist_core::policies::reaction_rules::Runtime;
    use kirby_assist_core::shared::observations::gameplay::ControllerOutput;
    let mut runtime = Runtime::new();
    runtime.acquire_policy();
    runtime.evaluate(|_| ControllerOutput { requested: MAPPER_B, owned: MAPPER_B, ..Default::default() });
    runtime.cancel();
    assert_eq!(runtime.output(), ControllerOutput::NONE);
    assert!(runtime.policy().is_some());
    let before = runtime.policy().unwrap() as *const _;
    runtime.reset();
    assert_eq!(runtime.policy().unwrap() as *const _, before);
    assert_eq!(runtime.output(), ControllerOutput::NONE);
    assert!(runtime.policy().unwrap().target().is_none());
    assert!(!runtime.policy().unwrap().committed());
}

fn context(status: i32, frame: f32) -> GameplayContext {
    support::held_context(frame, status)
}
fn observed_target() -> Opponent {
    Opponent {
        id: 2,
        position: [20., 0.],
        ..Default::default()
    }
}
fn timeline() -> InputTimeline {
    let c = Catalog::parse("[bowser.roll.chase]\nstart_delay=0\nactions=drift:opponent:1:10,up_special:4,drift:opponent:1:65\n").unwrap();
    InputTimeline::new(c.entries()[0].sequence, observed_target())
}
#[test]
fn reaction_chase_preserves_a_held_direction_without_a_phantom_flick() {
    for (x, bit) in [(1., 1 << 21), (-1., 1 << 23)] {
        let physical = ButtonTrace {
            held: bit,
            previous: bit,
            ..Default::default()
        };
        let mut overlay = ManualOverlay::default();
        overlay.apply_controls(physical, [x, 0.], TurboOutput::default(), 0, 0, 0);
        let command = TurboOutput {
            stick: Some([x, 0.]),
            ..Default::default()
        };
        let first = overlay.apply_controls(physical, [x, 0.], command, 0, 0, SEQUENCE_BUTTONS);
        assert_eq!(first.buttons.pressed & bit, 0);
        assert_eq!(first.buttons.previous & bit, bit);
        assert_eq!(first.stick, [x, 0.]);
        assert_eq!(
            first.buttons.held & GAMEPLAY_BUTTONS,
            0,
            "no invented jump/guard/attack"
        );
        for _ in 0..8 {
            let next = overlay.apply_controls(physical, [x, 0.], command, 0, 0, SEQUENCE_BUTTONS);
            assert_eq!(
                next.buttons.pressed & bit,
                0,
                "held chase must not flick every poll"
            );
            assert_eq!(next.stick, [x, 0.]);
        }
    }
}
#[test]
fn partial_drift_and_non_reaction_grab_or_ledge_paths_keep_their_existing_history() {
    let bit = 1 << 21;
    let physical = ButtonTrace {
        held: bit,
        previous: bit,
        ..Default::default()
    };
    for (strength, buttons) in [(0.5, 0), (1., 0), (0., MAPPER_R)] {
        let mut overlay = ManualOverlay::default();
        overlay.apply_controls(physical, [1., 0.], TurboOutput::default(), 0, 0, 0);
        let out = overlay.apply_controls(
            physical,
            [1., 0.],
            TurboOutput {
                stick: Some([strength, 0.]),
                ..Default::default()
            },
            0,
            buttons,
            SEQUENCE_BUTTONS,
        );
        assert_eq!(out.buttons.pressed & bit, 0);
        if buttons != 0 {
            assert_eq!(out.buttons.held & MAPPER_R, MAPPER_R);
        }
    }
}
#[test]
fn shield_release_observation_gap_keeps_the_chase_and_its_entire_ten_frame_duration() {
    let mut t = timeline();
    t.allow_continuous_progress();
    for (status, frame) in [
        (kirby_assist_core::fighters::native_states::GUARD, 0.),
        (kirby_assist_core::fighters::native_states::GUARD_OFF, 0.),
        (kirby_assist_core::fighters::native_states::GUARD_OFF, 2.),
    ] {
        let out = t.sample(
            AssistSettings::default(),
            context(status, frame),
            Some(observed_target()),
            None,
            0.,
        );
        assert_eq!(out.requested, 0);
        assert_eq!(out.stick, Some([0.; 2]));
        assert!(!t.finished());
    }
    for frame in 0..10 {
        let out = t.sample(
            AssistSettings::default(),
            context(0, frame as f32),
            Some(observed_target()),
            None,
            0.,
        );
        assert_eq!(out.stick, Some([1., 0.]));
        assert_eq!(out.requested, 0, "chase frame {frame}");
    }
    let out = t.sample(
        AssistSettings::default(),
        context(0, 10.),
        Some(observed_target()),
        None,
        0.,
    );
    assert_eq!(out.requested, MAPPER_B);
    assert_eq!(out.stick, Some([0., 1.]));
}
#[test]
fn neutral_shield_release_still_suppresses_human_directions_before_chase_starts() {
    let physical = ButtonTrace {
        held: GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS,
        previous: GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS,
        ..Default::default()
    };
    let mut overlay = ManualOverlay::default();
    let mut t = timeline();
    t.allow_continuous_progress();
    let waiting = t.sample(
        AssistSettings::default(),
        context(kirby_assist_core::fighters::native_states::GUARD, 0.),
        Some(observed_target()),
        None,
        0.,
    );
    let out = overlay.apply_controls(
        physical,
        [1., -1.],
        TurboOutput {
            stick: waiting.stick,
            ..Default::default()
        },
        0,
        waiting.requested,
        waiting.owned,
    );
    assert_eq!(out.stick, [0.; 2]);
    assert_eq!(
        out.buttons.held & (GAMEPLAY_BUTTONS | LEFT_STICK_DIRECTIONS),
        0
    );
    let chase = t.sample(
        AssistSettings::default(),
        context(0, 0.),
        Some(observed_target()),
        None,
        0.,
    );
    let out = overlay.apply_controls(
        physical,
        [1., -1.],
        TurboOutput {
            stick: chase.stick,
            ..Default::default()
        },
        0,
        chase.requested,
        chase.owned,
    );
    assert_eq!(out.stick, [1., 0.]);
    assert_eq!(out.buttons.pressed & (1 << 21), 1 << 21);
    assert_eq!(out.buttons.held & GAMEPLAY_BUTTONS, 0);
}
