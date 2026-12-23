//! Conditional actions use copied facts and continue on the satisfying sample.
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::observations::gameplay::MotionTiming;
use kirby_assist_core::shared::observations::gameplay::Opponent;
use kirby_assist_core::policies::ledge_trap::InputTimeline;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::policies::reaction_rules::Candidate;
use kirby_assist_core::policies::reaction_rules::Engine;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;
fn context() -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        can_act: true,
        motion_kind: 1,
        motion_frame: 10.,
        motion_rate: 1.,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}
fn enemy(x: f32) -> Opponent {
    Opponent {
        id: 2,
        position: [x, 0.],
        motion: Some(MotionTiming {
            kind: 2,
            frame: 10.,
            rate: 1.,
            remaining: None,
        }),
        ..Default::default()
    }
}
fn timeline(actions: &str, e: Opponent) -> InputTimeline {
    let catalog = Catalog::parse(&format!(
        "[bowser.roll.test]\nstart_delay=0\nactions={actions}\n"
    ))
    .unwrap();
    InputTimeline::new(catalog.entries()[0].sequence, e)
}
fn rules(event: &str, actions: &str) -> Resolved {
    let catalog = Catalog::parse(&format!(
        "[bowser.auto_react.test]\nstart_delay=0\nreaction={event}:40:20\nactions={actions}\n"
    ))
    .unwrap();
    let mut rules = Resolved::default();
    rules
        .add(Candidate {
            slot: PresetSlot::AutoReact as usize,
            index: 0,
            sequence: catalog.entries()[0].sequence,
        })
        .unwrap();
    rules
}
fn react(
    rules: &Resolved,
    status: i32,
    own_status: i32,
) -> kirby_assist_core::shared::observations::gameplay::ControllerOutput {
    let mut targets = [None; 8];
    targets[0] = Some(Target {
        id: 2,
        status,
        motion: 2,
        frame: 10.,
        rate: 1.,
        position: [10., 0.],
        situation: if matches!(status, kirby_assist_core::fighters::native_states::ESCAPE_AIR
            | kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE) {
            kirby_assist_core::fighters::native_states::situation::AIR
        } else {
            kirby_assist_core::fighters::native_states::situation::GROUND
        },
        velocity: [0.; 2],
        air_physics: matches!(status, kirby_assist_core::fighters::native_states::ESCAPE_AIR
            | kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE)
            .then(|| kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.04, 1.5)).flatten(),
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
    });
    Engine::default().sample_simple(
        true,
        rules,
        AssistSettings {
            fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
            ..Default::default()
        },
        GameplayContext {
            status: own_status,
            ..context()
        },
        targets,
        None,
    )
}
#[test]
fn satisfied_self_enemy_and_distance_checks_add_no_input_frame() {
    for (check, own_situation, other_situation, status, x) in [
        ("self_grounded:0", 0, 0, 0, 10.),
        ("self_airborne:0", 2, 0, 0, 10.),
        ("enemy_grounded:0", 0, 0, 0, 10.),
        ("enemy_airborne:0", 0, 2, 0x22, 10.),
        ("enemy_shielding:0", 0, 0, 0x1c, 10.),
        ("enemy_not_shielding:0", 0, 0, 0, 10.),
        ("enemy_in_front:0", 0, 0, 0, 10.),
        ("enemy_behind:0", 0, 0, 0, -10.),
        ("enemy_within:10:0", 0, 0, 0, 10.),
        ("enemy_outside:5:0", 0, 0, 0, 10.),
    ] {
        let other = Opponent {
            situation: other_situation,
            status,
            ..enemy(x)
        };
        let mut t = timeline(&format!("check:{check},up_special:4"), other);
        let out = t.sample(
            AssistSettings::default(),
            GameplayContext {
                situation: own_situation,
                ..context()
            },
            Some(other),
            None,
            0.,
        );
        assert_eq!(out.requested, MAPPER_B, "{check}");
        assert_eq!(out.stick, Some([0., 1.]));
    }
}
#[test]
fn satisfied_face_and_approach_keep_direct_out_of_shield_up_b_immediate() {
    for actions in [
        "face:opponent,up_special:4",
        "face:facing,check:enemy_within:20:0,up_special:4",
        "walk_to_opponent:50%:10:20,up_special:4",
        "chase_if_far:20:1:14,up_special:4",
    ] {
        let out = react(
            &rules("auto_roll", actions),
            kirby_assist_core::fighters::native_states::ESCAPE_F,
            kirby_assist_core::fighters::native_states::GUARD,
        );
        assert_eq!(out.requested, MAPPER_B | MAPPER_ZR, "{actions}");
        assert_eq!(out.stick, Some([0., 1.]));
    }
    // An actual turnaround or approach still must release shield normally.
    let other = enemy(-10.);
    let mut t = timeline("face:opponent,up_special:4", other);
    let out = t.sample(
        AssistSettings::default(),
        GameplayContext {
            status: kirby_assist_core::fighters::native_states::GUARD,
            ..context()
        },
        Some(other),
        None,
        0.,
    );
    assert_eq!(out.requested, 0);
    assert_eq!(out.stick, Some([0.; 2]));
}
#[test]
fn automatic_setup_requires_currently_satisfied_goals_and_known_contact() {
    for actions in [
        "face:backward,up_special:4",
        "check:enemy_outside:20:0,up_special:4",
        "wait:1,face:opponent,up_special:4",
    ] {
        let out = react(&rules("auto_roll", actions),
            kirby_assist_core::fighters::native_states::ESCAPE_F,
            kirby_assist_core::fighters::native_states::GUARD);
        assert_eq!(out.owned, 0, "{actions}");
    }
}

#[test]
fn copied_conditions_refresh_during_a_duplicate_own_animation_sample() {
    let c = context();
    let e = enemy(10.);
    let mut drift = timeline("drift:opponent:1:4,up_special:4", e);
    assert_eq!(
        drift
            .sample(AssistSettings::default(), c, Some(e), None, 0.)
            .stick,
        Some([1., 0.])
    );
    assert_eq!(
        drift
            .sample(AssistSettings::default(), c, Some(enemy(-10.)), None, 0.)
            .stick,
        Some([-1., 0.])
    );
    let mut face = timeline("face:opponent,up_special:4", enemy(-10.));
    assert_eq!(
        face.sample(AssistSettings::default(), c, Some(enemy(-10.)), None, 0.)
            .requested,
        0
    );
    assert_eq!(
        face.sample(AssistSettings::default(), c, Some(e), None, 0.)
            .requested,
        MAPPER_B
    );
    let mut approach = timeline("walk_to_opponent:50%:10:5,up_special:4", e);
    assert_eq!(
        approach
            .sample(AssistSettings::default(), c, Some(e), None, 0.)
            .stick,
        Some([0.5, 0.])
    );
    assert_eq!(
        approach
            .sample(AssistSettings::default(), c, Some(enemy(4.)), None, 0.)
            .requested,
        MAPPER_B
    );
    let mut check = timeline("check:enemy_within:5:10,up_special:4", e);
    assert_eq!(
        check
            .sample(AssistSettings::default(), c, Some(e), None, 0.)
            .requested,
        0
    );
    assert_eq!(
        check
            .sample(AssistSettings::default(), c, Some(enemy(4.)), None, 0.)
            .requested,
        MAPPER_B
    );
}
#[test]
fn first_air_dodge_observation_has_airborne_data_before_any_follow_sample() {
    let r = rules("auto_air_dodge", "check:enemy_airborne:0,up_special:4");
    for status in [
        kirby_assist_core::fighters::native_states::ESCAPE_AIR,
        kirby_assist_core::fighters::native_states::ESCAPE_AIR_SLIDE,
    ] {
        assert_eq!(
            react(&r, status, kirby_assist_core::fighters::native_states::status::WAIT).requested,
            MAPPER_B
        );
    }
    let ground = rules("auto_roll", "check:enemy_grounded:0,up_special:4");
    for status in [
        kirby_assist_core::fighters::native_states::ESCAPE_F,
        kirby_assist_core::fighters::native_states::ESCAPE_B,
    ] {
        assert_eq!(
            react(
                &ground,
                status,
                kirby_assist_core::fighters::native_states::status::WAIT
            )
            .requested,
            MAPPER_B
        );
    }
}
#[test]
fn cstick_up_smash_retains_guard_without_an_added_shield_drop() {
    let out = react(
        &rules("auto_roll", "cstick:0:1:4"),
        kirby_assist_core::fighters::native_states::ESCAPE_F,
        kirby_assist_core::fighters::native_states::GUARD,
    );
    assert_eq!(out.requested, MAPPER_RIGHT_STICK_UP | MAPPER_ZR);
}

#[test]
fn canonical_zl_is_an_out_of_shield_jump_not_a_shield_or_unrequested_jump() {
    let out = react(
        &rules("auto_roll", "input:zl:0:0:1"),
        kirby_assist_core::fighters::native_states::ESCAPE_F,
        kirby_assist_core::fighters::native_states::GUARD,
    );
    assert_eq!(out.requested, MAPPER_ZL | MAPPER_ZR);
}

#[test]
fn distance_checks_use_the_selected_axis_and_both_velocities() {
    for (check, x, vx, expected) in [
        ("enemy_within", 10., -3., false),
        ("enemy_y_within", 10., -3., true),
        ("enemy_y_outside", 10., -3., true),
        ("enemy_next_x_within", 10., -3., true),
        ("enemy_next_x_outside", 10., -3., true),
        ("enemy_next_x_within", 4., 5., false),
        ("enemy_next_x_within", -10., 7., true),
        ("enemy_next_x_within", 2., -7., false),
        ("enemy_next_x_outside", 10., f32::INFINITY, false),
        ("enemy_next_x_within", 1., f32::NAN, false),
    ] {
        let own = GameplayContext { position: [0., 3.], velocity: [2., 0.], ..context() };
        let target = Opponent { position: [x, -2.], velocity: [vx, 0.], ..enemy(x) };
        let mut t = timeline(&format!("check:{check}:5:0,up_special:4"), target);
        let out = t.sample(AssistSettings::default(), own, Some(target), None, 0.);
        assert_eq!(out.requested == MAPPER_B, expected, "{check}: {x}, {vx}");
    }
}

#[test]
fn chase_stops_on_the_first_observation_inside_the_gap() {
    let mut t = timeline("chase_if_far:5:1:14,up_special:4", enemy(12.));
    for (x, expected) in [(12., 0), (5., MAPPER_B)] {
        let out = t.sample(AssistSettings::default(), context(), Some(enemy(x)), None, 0.);
        assert_eq!(out.requested, expected);
        if x > 5. {
            assert_eq!(out.stick, Some([1., 0.]));
        }
    }
}

#[test]
fn failed_or_ambiguous_conditions_never_send_the_following_input() {
    for check in [
        "enemy_airborne", "self_airborne", "enemy_shielding", "enemy_not_shielding",
        "enemy_in_front", "enemy_behind", "enemy_within:4", "enemy_outside:6",
    ] {
        let own = GameplayContext { facing: 0.1, ..context() };
        let target = Opponent { status: -1, ..enemy(5.) };
        let mut t = timeline(&format!("check:{check}:0,up_special:4"), target);
        assert_eq!(t.sample(AssistSettings::default(), own, Some(target), None, 0.).requested, 0, "{check}");
    }
}
