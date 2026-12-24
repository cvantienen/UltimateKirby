use crate::support;

use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
use kirby_assist_core::assistance::ledge_trap::SEQUENCE_BUTTONS;
use kirby_assist_core::manual_controls::{ManualOverlay, ManualTakeover, TurboOutput};
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::assistance::out_of_shield::{Context, OutOfShield, automatic_grab_ready};
use kirby_assist_core::assistance::reaction_rules::Engine;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;
fn c(status: i32) -> Context {
    support::shield_context(
        kirby_assist_core::fighters::fighter_kinds::BOWSER,
        status,
        0.,
    )
}
fn lc(status: i32) -> GameplayContext {
    GameplayContext {
        can_act: true,
        ..support::held_context(0., status)
    }
}
fn targets(x: f32) -> [Option<Target>; 8] {
    support::single_target(support::stationary_target(
        kirby_assist_core::fighters::native_states::GUARD,
        [x, 0.],
        0.,
    ))
}

#[test]
fn horizontal_intent_allows_ground_offense_but_shield_rolls_and_manual_attacks_are_preserved() {
    let mut input = ManualTakeover::new();
    assert!(!input.grounded_grab_assist(0));
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::status::WALK,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::RUN,
        kirby_assist_core::fighters::native_states::status::LANDING,
    ] {
        for x in [-1., -0.5, 0.5, 1.] {
            input.sample(0, [x, 0., 0., 0.]);
            assert!(input.grounded_grab_assist(status));
        }
    }
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::GUARD_ON,
        kirby_assist_core::fighters::native_states::GUARD,
    ] {
        for x in [-1., 1.] {
            input.sample(MAPPER_ZR, [x, 0., 0., 0.]);
            assert!(
                !input.grounded_grab_assist(status),
                "manual shield roll is not an automatic grab"
            );
        }
    }
    for button in [MAPPER_A, MAPPER_B, MAPPER_R] {
        input.sample(button, [1., 0., 0., 0.]);
        assert!(!input.grounded_grab_assist(3));
    }
    for axes in [[1., 1., 0., 0.], [1., 0., 1., 0.], [f32::NAN, 0., 0., 0.]] {
        input.sample(0, axes);
        assert!(!input.grounded_grab_assist(3));
    }
}

#[test]
fn ground_up_b_admission_keeps_tracking_after_native_takeoff_without_starting_new_air_reactions() {
    let cat=Catalog::parse("[bowser.auto_react.up_b]\nstart_delay=0\nreaction=auto_roll:40:12\nactions=up_special:4,drift:opponent:1:30\n").unwrap();
    let rules = support::auto_react_rules(cat.entries()[0].sequence);
    for start in [0, 1, 3, 4, 0x16, 0x1c] {
        let mut e = Engine::default();
        let mut ts = targets(20.);
        ts[0].as_mut().unwrap().status = kirby_assist_core::fighters::native_states::ESCAPE_F;
        let out = e.sample_simple(true, &rules, AssistSettings {
            fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
            ..Default::default()
        }, lc(start), ts, None);
        assert_ne!(out.requested & MAPPER_B, 0, "grounded status {start:#x}");
        for frame in 1..=5 {
            let own = GameplayContext {
                status: kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
                situation: kirby_assist_core::fighters::native_states::situation::AIR,
                motion_frame: frame as f32,
                ..lc(start)
            };
            let follow = Opponent {
                status: kirby_assist_core::fighters::native_states::ESCAPE_F,
                ..support::timed_opponent(frame as f32, [if frame == 5 { -20. } else { 20. }, 0.])
            };
            let out = e.sample_simple(
                true,
                &rules,
                AssistSettings::default(),
                own,
                ts,
                Some(follow),
            );
            if frame >= 4 {
                assert_eq!(
                    out.stick,
                    Some([if frame == 5 { -1. } else { 1. }, 0.]),
                    "tracking follows a crossing target after native takeoff"
                );
            }
        }
        let mut fresh = Engine::default();
        assert_eq!(
            fresh
                .sample_simple(
                    true,
                    &rules,
                    AssistSettings::default(),
                    GameplayContext {
                        situation: kirby_assist_core::fighters::native_states::situation::AIR,
                        ..lc(start)
                    },
                    ts,
                    None
                )
                .owned,
            0
        );
    }
}

#[test]
fn tech_in_place_is_not_a_dodge_event_and_far_targets_do_not_own_grab_input() {
    let cat = Catalog::parse(
        "[bowser.auto_react.auto]\nstart_delay=0\nreaction=auto_roll:40:12\nactions=up_special:4\n",
    )
    .unwrap();
    let rules = support::auto_react_rules(cat.entries()[0].sequence);
    let mut tech = targets(80.);
    tech[0].as_mut().unwrap().status = kirby_assist_core::fighters::native_states::status::PASSIVE;
    let mut engine = Engine::default();
    assert_eq!(
        engine
            .sample_simple(true, &rules, AssistSettings::default(), lc(4), tech, None)
            .owned,
        0
    );
    let mut o = OutOfShield::new();
    assert_eq!(
        o.sample_automatic(true, c(4), lc(4), tech, None, false, 22., Some(8.))
            .owned,
        0
    );
    tech[0].as_mut().unwrap().position[0] = 30.;
    assert_eq!(
        o.sample_automatic(true, c(4), lc(4), tech, None, false, 22., Some(8.))
            .requested,
        0,
        "unshielded local status cannot authorize automatic grabs"
    );
}
#[test]
fn movement_landing_and_fresh_physical_shield_cannot_authorize_automatic_grabs() {
    use kirby_assist_core::fighters::native_states::status;
    for native in [
        status::WAIT,
        status::WALK,
        status::WALK_BRAKE,
        status::DASH,
        status::RUN,
        status::RUN_BRAKE,
        status::TURN,
        status::TURN_DASH,
        status::TURN_RUN,
        status::TURN_RUN_BRAKE,
        status::SQUAT,
        status::SQUAT_WAIT,
        status::LANDING,
        status::LANDING_LIGHT,
    ] {
        assert!(!automatic_grab_ready(native, |_| true));
        for shielded in [false, true] {
            for x in [15., 30.] {
                let mut tool = OutOfShield::new();
                let out = tool.sample_automatic(
                    true,
                    c(native),
                    lc(native),
                    targets(x),
                    None,
                    shielded,
                    22.,
                    Some(8.),
                );
                assert_eq!(
                    out,
                    Default::default(),
                    "native {native:#x} shielded {shielded} x {x}"
                );
                assert!(tool.target().is_none());
            }
        }
    }
}
#[test]
fn only_native_shield_states_use_standing_catch_readiness() {
    use kirby_assist_core::fighters::native_states::{status, transition_terms};
    assert!(!automatic_grab_ready(status::GUARD, |_| false));
    let mut guard_terms = Vec::new();
    assert!(automatic_grab_ready(status::GUARD, |term| {
        guard_terms.push(term);
        term == transition_terms::CONT_CATCH
    }));
    assert_eq!(guard_terms, [transition_terms::CONT_CATCH]);
    assert!(!automatic_grab_ready(status::GUARD, |term| term
        == transition_terms::CONT_CATCH_DASH));
    let mut seen = Vec::new();
    assert!(automatic_grab_ready(status::GUARD_ON, |term| {
        seen.push(term);
        term == transition_terms::CONT_CATCH
    }));
    assert_eq!(seen, [transition_terms::CONT_CATCH]);
    assert!(!automatic_grab_ready(status::GUARD_ON, |term| term
        == transition_terms::CONT_CATCH_DASH));
    assert!(
        !kirby_assist_core::assistance::out_of_shield::automatic_grab_ready_with_shield(
            status::GUARD,
            false,
            |_| true
        )
    );
}
#[test]
fn shield_grab_neutralizes_and_releases_on_catch_or_air_takeover() {
    let mut tool = OutOfShield::new();
    let guard = kirby_assist_core::fighters::native_states::GUARD;
    let out = tool.sample_automatic(
        true,
        c(guard),
        lc(guard),
        targets(15.),
        None,
        true,
        22.,
        Some(8.),
    );
    assert_eq!(out.requested, MAPPER_R | MAPPER_ZR);
    assert_eq!(out.owned, SEQUENCE_BUTTONS);
    let mapped = ManualOverlay::default().apply_controls(
        ButtonTrace {
            held: GAMEPLAY_BUTTONS,
            ..Default::default()
        },
        [0.65, -1.],
        TurboOutput { stick: out.stick },
        0,
        out.requested,
        out.owned,
    );
    assert_eq!(mapped.stick, [0.; 2]);
    assert_eq!(
        mapped.buttons.held & GAMEPLAY_BUTTONS,
        out.requested
    );
    tool.mapped_grab(0, 2);
    let caught = kirby_assist_core::fighters::native_states::CATCH;
    assert_eq!(
        tool.sample_automatic(
            true,
            c(caught),
            lc(caught),
            targets(15.),
            None,
            true,
            22.,
            Some(8.)
        ),
        Default::default()
    );
    assert!(tool.target().is_none());
    let mut tool = OutOfShield::new();
    let guard = kirby_assist_core::fighters::native_states::GUARD;
    assert_ne!(
        tool.sample_automatic(
            true,
            c(guard),
            lc(guard),
            targets(15.),
            None,
            true,
            22.,
            Some(8.)
        )
        .owned,
        0
    );
    assert_eq!(
        tool.sample_automatic(
            true,
            Context {
                grounded: false,
                ..c(guard)
            },
            GameplayContext {
                situation: kirby_assist_core::fighters::native_states::situation::AIR,
                ..lc(guard)
            },
            targets(15.),
            None,
            true,
            22.,
            Some(8.)
        ),
        Default::default()
    );
}

fn sample(
    o: &mut OutOfShield,
    kind: i32,
    status: i32,
    x: f32,
) -> kirby_assist_core::shared::observations::gameplay::ControllerOutput {
    o.sample_automatic(
        true,
        Context {
            can_up_special: false,
            ..support::shield_context(kind, status, 0.)
        },
        GameplayContext {
            safe_ground: [true; 2],
            ..support::held_context(0., status)
        },
        targets(x),
        None,
        false,
        22.,
        Some(8.),
    )
}
#[test]
fn automatic_grabs_never_start_runs_or_unshielded_inputs_for_any_fighter() {
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let mut tool = OutOfShield::new();
        for status in [0, 1, 3, 4] {
            for x in [10., 30.] {
                for tick in 0..100 {
                    assert_eq!(
                        sample(&mut tool, kind, status, x),
                        Default::default(),
                        "kind {kind} status {status} tick {tick}"
                    );
                    tool.delivery_tick(tick);
                    assert!(tool.target().is_none());
                }
            }
        }
    }
}
#[test]
fn shield_grab_does_not_leave_run_input_after_native_catch_or_actor_replacement() {
    let mut tool = OutOfShield::new();
    let guard = kirby_assist_core::fighters::native_states::GUARD;
    let out = sample(&mut tool, 15, guard, 10.);
    assert_eq!(
        out.requested,
        MAPPER_R | kirby_assist_core::shared::native_input::MAPPER_ZR
    );
    assert_eq!(out.stick, Some([0.; 2]));
    tool.mapped_grab(0, 2);
    assert_eq!(
        sample(
            &mut tool,
            15,
            kirby_assist_core::fighters::native_states::CATCH,
            10.
        ),
        Default::default()
    );
    assert_eq!(sample(&mut tool, 22, 0, 10.), Default::default());
    assert!(tool.target().is_none());
}
#[test]
fn default_grab_calculations_use_each_fighters_references_and_saved_reach() {
    use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
    use kirby_assist_core::fighters::fighter_tuning::Tuning;
    let profiles = FighterProfiles::default();
    let t = Tuning::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(p) = profiles.profile(kind) else {
            continue;
        };
        let range = p.grab.grab.standing_range;
        for scale in [0.5, 1., 1.5] {
            let requested = range * scale;
            assert_eq!(
                t.auto_grab_range(kind, requested),
                requested,
                "own standing reference {kind}"
            );
        }
    }
    assert_eq!(
        t.auto_grab_range(15, 9.),
        9.,
        "Bowser no longer forces a 22-unit fallback"
    );
    assert_eq!(
        t.auto_grab_range(999, 0.),
        0.,
        "unknown fighter data does not authorize an automatic grab range"
    );
}

#[test]
fn pivot_cleanup_never_replays_full_run_after_new_manual_direction_or_strength() {
    use kirby_assist_core::manual_controls::DashPivotAssist;
    for same_tick in [true, false] {
        for physical in [[-0.2, 0.], [0.9, 0.]] {
            let mut pivot = DashPivotAssist::default();
            pivot.sample(1, 3, 0, false, [1., 0.]);
            assert_eq!(
                pivot.sample(2, 3, 0, false, [-0.9, 0.]).stick,
                Some([-1., 0.])
            );
            let out = pivot.sample(if same_tick { 2 } else { 3 }, 3, 0, false, physical);
            if let Some(stick) = out.stick {
                assert!(stick[0] * physical[0] >= 0.);
                if physical[0].abs() < 0.8 {
                    assert!(stick[0].abs() < 0.8);
                }
            }
        }
    }
    let mut pivot = DashPivotAssist::default();
    pivot.sample(1, 3, 0, false, [1., 0.]);
    pivot.sample(2, 3, 0, false, [0.2, 0.]);
    assert_eq!(
        pivot.sample(2, 3, 0, false, [1., 0.]).stick,
        None,
        "an old walk cap cannot swallow a fresh full run input"
    );
}
