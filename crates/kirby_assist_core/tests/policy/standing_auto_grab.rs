use crate::support::stationary_targets_at;
use crate::support::FIXTURE_KIND;
use crate::support;

use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::assistance::ledge_trap::SEQUENCE_BUTTONS;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::assistance::out_of_shield::{Context, OutOfShield};
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
fn c(frame: f32, status: i32) -> Context {
    Context {
        can_up_smash: false, can_up_special: false,
        ..support::shield_context(
            FIXTURE_KIND,
            status,
            frame,
        )
    }
}
fn lc(frame: f32, status: i32) -> GameplayContext {
    support::held_context(frame, status)
}

#[test]
fn shielding_vulnerable_front_targets_require_own_native_shield() {
    for own in [
        0,
        kirby_assist_core::fighters::native_states::GUARD_ON,
        kirby_assist_core::fighters::native_states::GUARD,
    ] {
        for enemy in [
            kirby_assist_core::fighters::native_states::GUARD_ON,
            kirby_assist_core::fighters::native_states::GUARD,
            kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        ] {
            let out = OutOfShield::new().sample_standing_grab(
                true,
                c(0., own),
                lc(0., own),
                stationary_targets_at(enemy, 22.),
                None,
                22.);
            if own == 0 {
                assert_eq!(out, kirby_assist_core::shared::observations::gameplay::ControllerOutput::NONE);
                continue;
            }
            assert_eq!(
                out.requested,
                if matches!(own, 0x1b | 0x1c) {
                    MAPPER_R | MAPPER_ZR
                } else {
                    MAPPER_R
                }
            );
            assert_eq!(out.stick, Some([0.; 2]));
            assert_eq!(out.owned, SEQUENCE_BUTTONS);
        }
    }
}
#[test]
fn out_of_range_behind_invulnerable_and_captured_targets_never_start_an_approach() {
    for (status, x, vulnerable) in [
        (0x1c, 22.01, true),
        (0x1c, -1., true),
        (0x1c, 10., false),
        (0x41, 10., true),
        (0x53, 10., true),
        (0x77, 10., true),
        (0xb5, 10., true),
    ] {
        let mut ts = stationary_targets_at(status, x);
        if !vulnerable {
            ts[0].as_mut().unwrap().vulnerable_in = None;
        }
        let out = OutOfShield::new().sample_standing_grab(
            true,
            c(0., kirby_assist_core::fighters::native_states::GUARD),
            lc(0., kirby_assist_core::fighters::native_states::GUARD),
            ts,
            None,
            22.);
        assert_eq!(out.owned, 0);
        assert!(out.stick.is_none());
    }
}
#[test]
fn shieldstun_does_not_queue_an_old_attacker_and_grabs_on_first_ready_sample() {
    let mut grab = OutOfShield::new();
    let out = grab.sample_standing_grab(
        true,
        Context {
            can_grab: false,
            shield_ready: false,
            stopped: true,
            ..c(0., kirby_assist_core::fighters::native_states::GUARD_DAMAGE)
        },
        GameplayContext {
            stopped: true,
            ..lc(0., kirby_assist_core::fighters::native_states::GUARD_DAMAGE)
        },
        stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 15.),
        None,
        22.);
    assert_eq!(out.owned, 0);
    assert!(grab.target().is_none());
    let out = grab.sample_standing_grab(
        true,
        c(1., kirby_assist_core::fighters::native_states::GUARD),
        lc(1., kirby_assist_core::fighters::native_states::GUARD),
        stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 15.),
        None,
        22.);
    assert_eq!(out.requested, MAPPER_R | MAPPER_ZR);
    assert_eq!(out.stick, Some([0.; 2]));
    let out = grab.sample_standing_grab(
        true,
        c(2., kirby_assist_core::fighters::native_states::CATCH),
        lc(2., kirby_assist_core::fighters::native_states::CATCH),
        stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 15.),
        None,
        22.);
    assert_eq!(out.requested, 0);
    assert!(grab.target().is_none());
}
#[test]
fn suspension_blocks_ordinary_followups_but_committed_owners_require_cancellation() {
    let automatic = [
        Owner::OutOfShield,
        Owner::AutoReact,
        Owner::GrabDodge,
        Owner::OptionRead,
        Owner::Trip,
        Owner::Fair,
    ];
    for current in automatic {
        let mut owner = ActionOwnership::new();
        owner.select(
            true,
            &[Intent {
                owner: current,
                present: true,
                committed: true,
            }],
        );
        owner.acknowledge_action(current);
        owner.set_automatic_suspended(true);
        assert_eq!(owner.current_owner(), Some(current));
        assert!(owner.allows(current));
        owner.release(current);
        assert!(owner.current_owner().is_none());
        assert!(
            !owner.ledge_priority(),
            "suspension does not need an acquired ledge"
        );
        for candidate in automatic {
            assert_eq!(owner.allows(candidate), candidate == Owner::GrabDodge);
        }
        for candidate in [
            Owner::Ledge,
            Owner::Safety,
            Owner::Turbo,
            Owner::Posture,
        ] {
            assert!(owner.allows(candidate));
        }
        owner.set_automatic_suspended(false);
        assert!(owner.allows(Owner::AutoReact));
        assert!(owner.allows(Owner::OutOfShield));
    }
}
#[test]
fn shield_hit_outranks_roll_regardless_of_which_acquired_first() {
    for (first, next) in [
        (Owner::OutOfShield, Owner::AutoReact),
        (Owner::AutoReact, Owner::OutOfShield),
    ] {
        let mut owner = ActionOwnership::new();
        owner.select(true, &[Intent::input_sequence(first, SEQUENCE_BUTTONS)]);
        assert_eq!(owner.allows(next), next == Owner::OutOfShield);
        assert_eq!(
            owner.select(
                true,
                &[
                    Intent::input_sequence(first, SEQUENCE_BUTTONS),
                    Intent::input_sequence(next, SEQUENCE_BUTTONS)
                ]
            ),
            Some(Owner::OutOfShield)
        );
    }
}
#[test]
fn uninterruptible_states_reject_grabs_while_native_guard_supplies_readiness() {
    for status in [
        kirby_assist_core::fighters::native_states::status::JUMP,
        kirby_assist_core::fighters::native_states::status::FALL,
        kirby_assist_core::fighters::native_states::status::LANDING_ATTACK_AIR,
        kirby_assist_core::fighters::native_states::status::LANDING_FALL_SPECIAL,
        kirby_assist_core::fighters::native_states::GUARD_OFF,
        kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        kirby_assist_core::fighters::native_states::status::ATTACK_LW3,
        kirby_assist_core::fighters::native_states::status::OTTOTTO,
        kirby_assist_core::fighters::native_states::status::OTTOTTO_WAIT,
    ] {
        let mut grab = OutOfShield::new();
        let out = grab.sample_standing_grab(
            true,
            c(0., status),
            lc(0., status),
            stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.),
            None,
            22.);
        assert_eq!(out.owned, 0, "{status:#x}");
        assert_eq!(out.stick, None);
        assert!(!kirby_assist_core::assistance::out_of_shield::ground_grab_state(status));
    }
    for ready in [false, true] {
        let mut grab = OutOfShield::new();
        let out = grab.sample_standing_grab(
            true,
            Context {
                can_grab: ready,
                ..c(0., kirby_assist_core::fighters::native_states::GUARD)
            },
            lc(0., kirby_assist_core::fighters::native_states::GUARD),
            stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.),
            None,
            22.);
        assert_eq!(out.requested, if ready { MAPPER_R | MAPPER_ZR } else { 0 });
        assert_eq!(out.owned != 0, ready, "native catch readiness gates shield grab");
        if !ready {
            assert_eq!(out, kirby_assist_core::shared::observations::gameplay::ControllerOutput::default());
        }
    }
}

#[test]
fn a_grab_retry_cancels_if_target_leaves_range_or_becomes_invulnerable() {
    for (x, vulnerable) in [(23., true), (10., false), (-10., true)] {
        let mut grab = OutOfShield::new();
        assert_ne!(
            grab.sample_standing_grab(
                true,
                c(0., kirby_assist_core::fighters::native_states::GUARD),
                lc(0., kirby_assist_core::fighters::native_states::GUARD),
                stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.),
                None,
                22.)
            .requested,
            0
        );
        let mut enemy = stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, x);
        if !vulnerable {
            enemy[0].as_mut().unwrap().vulnerable_in = None;
        }
        let out = grab.sample_standing_grab(
            true,
            c(1., kirby_assist_core::fighters::native_states::GUARD),
            lc(1., kirby_assist_core::fighters::native_states::GUARD),
            enemy,
            None,
            22.);
        assert_eq!(out.owned, 0);
        assert!(grab.target().is_none());
    }
}

#[test]
fn grab_dodge_admits_controllable_ground_movement_but_not_shieldstun_or_attacks() {
    use kirby_assist_core::assistance::spot_dodge::{Context as DodgeContext, SpotDodge, Target as GrabTarget};
    let enemy = GrabTarget {
        id: 2,
        status: kirby_assist_core::fighters::native_states::CATCH,
        motion: 2,
        frame: 5.,
        rate: 1.,
        position: [10., 0.],
        velocity: [0.; 2],
        facing: -1.,
        forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(2.),
        first: 7,
        last: 8,
    };
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::GUARD_ON,
        kirby_assist_core::fighters::native_states::GUARD,
        kirby_assist_core::fighters::native_states::status::WALK,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::RUN,
        kirby_assist_core::fighters::native_states::GUARD_OFF,
        kirby_assist_core::fighters::native_states::GUARD_DAMAGE,
        kirby_assist_core::fighters::native_states::status::ATTACK_LW3,
    ] {
        let context = DodgeContext {
            object: 1,
            status,
            situation: kirby_assist_core::fighters::native_states::situation::GROUND,
            motion: 1,
            frame: 0.,
            rate: 1.,
            stopped: false,
            can_spot_dodge: true,
            position: [0.; 2],
            velocity: [0.; 2],
        };
        let out = SpotDodge::default().sample(
            true,
            context,
            [Some(enemy), None, None, None, None, None, None, None],
        );
        assert_eq!(
            out.owned != 0,
            matches!(
                status,
                kirby_assist_core::fighters::native_states::status::WAIT
                    | kirby_assist_core::fighters::native_states::GUARD_ON
                    | kirby_assist_core::fighters::native_states::GUARD
                    | kirby_assist_core::fighters::native_states::status::WALK
                    | kirby_assist_core::fighters::native_states::status::DASH
                    | kirby_assist_core::fighters::native_states::status::RUN
            ),
            "{status:#x}"
        );
    }
}

#[test]
fn endlag_clears_grab_attempt_and_cannot_replay_an_expired_grab_threat() {
    let mut grab = OutOfShield::new();
    assert_ne!(
        grab.sample_standing_grab(
            true,
            c(0., kirby_assist_core::fighters::native_states::GUARD),
            lc(0., kirby_assist_core::fighters::native_states::GUARD),
            stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.),
            None,
            22.)
        .requested,
        0
    );
    let endlag = Context {
        can_grab: false,
        ..c(1., 0x2f)
    };
    assert_eq!(
        grab.sample_standing_grab(
            true,
            endlag,
            lc(1., 0x2f),
            stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.),
            None,
            22.)
        .owned,
        0
    );
    assert!(grab.target().is_none());
    assert_eq!(
        grab.sample_standing_grab(
            true,
            c(2., kirby_assist_core::fighters::native_states::GUARD),
            lc(2., kirby_assist_core::fighters::native_states::GUARD),
            [None; 8],
            None,
            22.)
        .owned,
        0
    );
    use kirby_assist_core::assistance::spot_dodge::{Context as DodgeContext, SpotDodge, Target as GrabTarget};
    let enemy = GrabTarget {
        id: 2,
        status: kirby_assist_core::fighters::native_states::CATCH,
        motion: 2,
        frame: 5.,
        rate: 1.,
        position: [10., 0.],
        velocity: [0.; 2],
        facing: -1.,
        forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(2.),
        first: 7,
        last: 8,
    };
    let context = DodgeContext {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::ATTACK_S4,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion: 1,
        frame: 0.,
        rate: 1.,
        stopped: false,
        can_spot_dodge: false,
        position: [0.; 2],
        velocity: [0.; 2],
    };
    let mut dodge = SpotDodge::default();
    assert_eq!(
        dodge
            .sample(
                true,
                context,
                [Some(enemy), None, None, None, None, None, None, None]
            )
            .owned,
        0
    );
    let expired = GrabTarget { frame: 9., ..enemy };
    assert_eq!(
        dodge
            .sample(
                true,
                DodgeContext {
                    status: kirby_assist_core::fighters::native_states::status::WAIT,
                    frame: 1.,
                    can_spot_dodge: true,
                    ..context
                },
                [Some(expired), None, None, None, None, None, None, None]
            )
            .owned,
        0
    );
    assert!(dodge.target().is_none());
}

#[test]
fn grab_startup_forecast_keeps_stationary_grabs_but_rejects_escape_and_crossing() {
    for (x, speed, should_grab) in [
        (22., 0., true),
        (20., 1., false),
        (5., -2., false),
        (10., 0.5, true),
        (10., -0.5, true),
    ] {
        let mut grab = OutOfShield::new();
        let mut ts = stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, x);
        ts[0].as_mut().unwrap().velocity[0] = speed;
        let out = grab.sample_standing_grab_timed(
            true,
            c(0., kirby_assist_core::fighters::native_states::GUARD),
            lc(0., kirby_assist_core::fighters::native_states::GUARD),
            ts,
            None,
            22.,
            Some(12.),
        );
        assert_eq!(out.requested != 0, should_grab, "x={x} speed={speed}");
        if !should_grab {
            assert_eq!(out.owned, 0);
            assert!(grab.target().is_none());
        }
    }
}

#[test]
fn automatic_grab_finishes_with_no_controller_or_target_left_reserved() {
    let mut grab = OutOfShield::new();
    let ts = stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.);
    for n in 0..4 {
        assert_ne!(
            grab.sample_standing_grab(
                true,
                c(n as f32, kirby_assist_core::fighters::native_states::GUARD),
                lc(n as f32, kirby_assist_core::fighters::native_states::GUARD),
                ts,
                None,
                22.)
            .requested,
            0
        );
    }
    let ended = grab.sample_standing_grab(
        true,
        c(4., kirby_assist_core::fighters::native_states::GUARD),
        lc(4., kirby_assist_core::fighters::native_states::GUARD),
        ts,
        None,
        22.);
    assert_eq!(ended.owned, 0);
    assert_eq!(ended.stick, None);
    assert!(grab.target().is_none());
}

#[test]
fn close_roll_up_b_is_chosen_before_new_grab_in_front_across_or_behind_shield() {
    use kirby_assist_core::assistance::reaction_rules::Engine;
    use kirby_assist_core::config::settings::AssistSettings;
    let rules = support::auto_react_rules(support::reaction_sequence(
        "auto_roll:40:12", "up_special:4,drift:opponent:1:30",
    ));
    for own in [0, kirby_assist_core::fighters::native_states::GUARD] {
        for x in [-20., 0., 20.] {
            for vulnerable in [false, true] {
                let mut engine = Engine::default();
                let mut grab = OutOfShield::new();
                let mut ts = stationary_targets_at(kirby_assist_core::fighters::native_states::ESCAPE_F, x);
                if !vulnerable {
                    ts[0].as_mut().unwrap().vulnerable_in = None;
                }
                let context = GameplayContext {
                    can_act: true,
                    ..lc(0., own)
                };
                let reaction = engine.sample_simple(
                    true,
                    &rules,
                    crate::support::fixture_settings(),
                    context,
                    ts,
                    None,
                );
                assert_ne!(reaction.requested & MAPPER_B, 0, "own={own:#x} x={x}");
                let fallback = grab.sample_standing_grab(
                    reaction.owned == 0,
                    c(0., own),
                    context,
                    ts,
                    None,
                    22.);
                assert_eq!(
                    fallback.owned, 0,
                    "a new grab cannot compete with the selected roll reaction"
                );
            }
        }
    }
    let mut engine = Engine::default();
    let mut grab = OutOfShield::new();
    let ts = stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.);
    let context = GameplayContext {
        can_act: true,
        ..lc(0., kirby_assist_core::fighters::native_states::GUARD)
    };
    let reaction = engine.sample_simple(true, &rules, AssistSettings::default(), context, ts, None);
    assert_eq!(reaction.owned, 0);
    assert_eq!(
        grab.sample_standing_grab(
            true,
            c(0., kirby_assist_core::fighters::native_states::GUARD),
            context,
            ts,
            None,
            22.)
        .requested,
        MAPPER_R | MAPPER_ZR,
        "stationary shield grabs stay unchanged"
    );
}

#[test]
fn a_failed_pending_grab_releases_for_a_same_observation_roll_fallback() {
    use kirby_assist_core::assistance::reaction_rules::Engine;
    let rules = support::auto_react_rules(support::reaction_sequence(
        "auto_roll:40:12", "up_special:4,drift:opponent:1:30",
    ));
    let mut owner = ActionOwnership::new();
    let mut grab = OutOfShield::new();
    let mut engine = Engine::default();
    let started = grab.sample_standing_grab(
        true,
        c(0., kirby_assist_core::fighters::native_states::GUARD),
        lc(0., kirby_assist_core::fighters::native_states::GUARD),
        stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.),
        None,
        22.);
    owner.select(
        true,
        &[Intent::input_sequence(Owner::OutOfShield, started.owned)],
    );
    let rolled = stationary_targets_at(kirby_assist_core::fighters::native_states::ESCAPE_F, -10.);
    let context = GameplayContext {
        can_act: true,
        ..lc(1., kirby_assist_core::fighters::native_states::GUARD)
    };
    let rejected = grab.sample_standing_grab(
        true,
        c(1., kirby_assist_core::fighters::native_states::GUARD),
        context,
        rolled,
        None,
        22.);
    assert_eq!(rejected.owned, 0);
    assert!(grab.target().is_none());
    owner.release(Owner::OutOfShield);
    let out = engine.sample_simple(
        owner.allows(Owner::AutoReact),
        &rules,
        crate::support::fixture_settings(),
        context,
        rolled,
        None,
    );
    assert_ne!(
        out.requested & MAPPER_B,
        0,
        "no extra frame between failed grab and usable Up-B"
    );
    assert_eq!(
        owner.select(true, &[Intent::input_sequence(Owner::AutoReact, out.owned)]),
        Some(Owner::AutoReact)
    );
}

#[test]
fn frozen_shields_cannot_hold_an_unaccepted_grab_forever_and_duplicate_polls_do_not_count() {
    let mut grab = OutOfShield::new();
    let mut shield = c(0., kirby_assist_core::fighters::native_states::GUARD);
    shield.rate = 0.;
    let context = GameplayContext {
        motion_rate: 0.,
        ..lc(0., kirby_assist_core::fighters::native_states::GUARD)
    };
    let mut ts = stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, 10.);
    ts[0].as_mut().unwrap().rate = 0.;
    for _ in 0..20 {
        assert_ne!(grab.sample_standing_grab(true, shield, context, ts, None, 22.).requested, 0);
    }
    grab.mapped_grab(0, 999);
    assert!(!grab.grab_delivery_pending());
    grab.mapped_grab(0, 2);
    grab.mapped_grab(0, 2);
    for _ in 0..20 {
        assert_eq!(grab.sample_standing_grab(true, shield, context, ts, None, 22.).requested, 0);
        assert!(grab.grab_delivery_pending());
    }
    let ended = grab.sample_standing_grab(true, shield, context, ts, None, 22.);
    assert_eq!(ended.owned, 0);
    assert_eq!(ended.stick, None);
    assert!(grab.grab_delivery_pending());
    for tick in 0..24 {
        grab.delivery_tick(tick);
        grab.delivery_tick(tick);
    }
    assert_eq!(
        grab.sample_standing_grab(true, shield, context, ts, None, 22.)
            .owned,
        0
    );
    assert!(grab.target().is_none());
}

#[test]
fn ordinary_auto_grab_requires_own_shield_even_against_a_shielding_opponent() {
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::GUARD_ON,
        kirby_assist_core::fighters::native_states::status::GUARD,
        kirby_assist_core::fighters::native_states::status::GUARD_OFF,
        kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE,
        kirby_assist_core::fighters::native_states::status::ESCAPE,
        kirby_assist_core::fighters::native_states::status::ESCAPE_F,
        kirby_assist_core::fighters::native_states::status::ESCAPE_B,
        kirby_assist_core::fighters::native_states::status::ESCAPE_AIR,
        kirby_assist_core::fighters::native_states::status::ESCAPE_AIR_SLIDE,
        kirby_assist_core::fighters::native_states::status::ATTACK_LW3,
        kirby_assist_core::fighters::native_states::status::CATCH,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
    ] {
        for shielding in [false, true] {
            for vulnerable in [false, true] {
                for side in [-1., 1.] {
                    let mut grab = OutOfShield::new();
                    let own = if shielding { 0x1c } else { 0 };
                    let context = GameplayContext {
                        safe_ground: [true; 2],
                        ..lc(0., own)
                    };
                    let mut ts = stationary_targets_at(status, side * 10.);
                    if !vulnerable {
                        ts[0].as_mut().unwrap().vulnerable_in = None;
                    }
                    let out = grab.sample_automatic(
                        true,
                        c(0., own),
                        context,
                        ts,
                        None,
                        shielding,
                        22.,
                        Some(12.),
                    );
                    assert_eq!(out.owned!=0,vulnerable && side > 0. && shielding && matches!(status, 0 | 3 | 0x1b | 0x1c | 0x1d | 0x1e | 0x1f | 0x20 | 0x21 | 0x22 | 0x23 | 0x2c | 0x37 | 0x47),"enemy={status:#x} self-shield={shielding} vulnerable={vulnerable} side={side}");
                }
            }
        }
    }
    for status in [
        -kirby_assist_core::fighters::native_states::status::WALK,
        kirby_assist_core::fighters::native_states::status::CAPTURE_PULLED,
        kirby_assist_core::fighters::native_states::status::CAPTURE_WAIT,
        kirby_assist_core::fighters::native_states::status::THROWN,
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::DOWN_WAIT,
        kirby_assist_core::fighters::native_states::status::DOWN_EAT,
        kirby_assist_core::fighters::native_states::status::CLIFF_CATCH_MOVE,
        kirby_assist_core::fighters::native_states::status::CLIFF_WAIT,
        kirby_assist_core::fighters::native_states::status::CLIFF_CLIMB,
        kirby_assist_core::fighters::native_states::status::CLIFF_JUMP3,
        kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::REBIRTH,
        kirby_assist_core::fighters::native_states::status::ENTRY,
        0x1da,
        kirby_assist_core::fighters::native_states::status::LOSE,
    ] {
        let mut grab = OutOfShield::new();
        let out = grab.sample_automatic(
            true,
            c(0., 0),
            GameplayContext {
                safe_ground: [true; 2],
                ..lc(0., 0)
            },
            stationary_targets_at(status, 10.),
            None,
            false,
            22.,
            Some(12.),
        );
        assert_eq!(out.owned, 0, "nongrabbable state {status:#x}");
    }
}

#[test]
fn distant_targets_never_start_an_approach_or_grab() {
    for status in [0, 1, 3, 4, kirby_assist_core::fighters::native_states::GUARD] {
        for shielded in [false, true] {
            for distance in [-30., 30.] {
                for safe in [false, true] {
                    let mut grab = OutOfShield::new();
                    for tick in 0..6 {
                        let out = grab.sample_automatic(
                            true,
                            c(tick as f32, status),
                            GameplayContext {
                                safe_ground: [safe; 2],
                                ..lc(tick as f32, status)
                            },
                            stationary_targets_at(kirby_assist_core::fighters::native_states::GUARD, distance),
                            None,
                            shielded,
                            22.,
                            Some(8.),
                        );
                        assert_eq!(out, kirby_assist_core::shared::observations::gameplay::ControllerOutput::NONE);
                        assert!(grab.target().is_none());
                        assert!(!grab.grab_delivery_pending());
                    }
                }
            }
        }
    }
}

#[test]
fn roll_does_not_replace_a_shield_response_or_its_neutral_receipt() {
    use kirby_assist_core::assistance::reaction_rules::Engine;
    use kirby_assist_core::fighters::native_states::status;
    let rules = support::auto_react_rules(support::reaction_sequence(
        "auto_roll:40:12", "up_special:4,drift:opponent:1:30",
    ));
    for delivered in [false, true] {
        for other_target in [false, true] {
            let context = GameplayContext {
                can_act: true, safe_ground: [true; 2], ..lc(0., status::GUARD)
            };
            let mut grab = OutOfShield::new();
            let mut report = grab.sample_automatic(
                true, c(0., status::GUARD), context, stationary_targets_at(status::GUARD, 10.),
                None, true, 22., Some(8.),
            );
            assert_ne!(report.requested & MAPPER_R, 0);
            if delivered {
                grab.mapped_grab(0, 2);
                report = Default::default();
            }
            let mut ts = stationary_targets_at(status::ESCAPE_F, 10.);
            if other_target {
                ts[1] = ts[0].map(|t| Target { id: 3, position: [-20., 0.], ..t });
                ts[0].as_mut().unwrap().status = status::WAIT;
            }
            let mut engine = Engine::default();
            let settings = crate::support::fixture_settings();
            let roll = engine.sample_simple(!grab.reserves_input(report), &rules, settings, context, ts, None);
            assert_eq!(roll.owned, 0);
            assert_eq!(grab.target(), Some(2));
            assert_eq!(grab.grab_delivery_pending(), delivered);
            // The same roll remains usable after the competing request ends.
            grab.cancel_pending();
            assert!(!grab.reserves_input(Default::default()));
            let roll = engine.sample_simple(true, &rules, settings, context, ts, None);
            assert_eq!(roll.requested & (MAPPER_R | MAPPER_B), MAPPER_B);
            assert_eq!(roll.stick, Some([0., 1.]));
        }
    }
}

#[test]
fn a_delivered_shield_grab_retains_ownership_across_competing_modes() {
    for (ledge, suspended, safety) in [(true, false, false), (false, true, false), (false, false, true)] {
        let mut owner = ActionOwnership::new();
        owner.select(true, &[Intent::input_sequence(Owner::OutOfShield, SEQUENCE_BUTTONS)]);
        owner.acknowledge_action(Owner::OutOfShield);
        owner.set_ledge_priority(ledge);
        owner.set_automatic_suspended(suspended);
        let selected = owner.select(true, &[
            Intent::input_sequence(Owner::OutOfShield, SEQUENCE_BUTTONS),
            Intent::input_sequence(Owner::AutoReact, SEQUENCE_BUTTONS),
            Intent::input_sequence(Owner::Safety, if safety { SEQUENCE_BUTTONS } else { 0 }),
        ]);
        assert_eq!(selected, Some(Owner::OutOfShield));
    }
}
