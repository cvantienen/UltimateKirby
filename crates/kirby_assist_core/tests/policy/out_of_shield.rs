//! Configured defensive responses: native events gate a shared input timeline.
use crate::support::{FIXTURE_KIND, FIXTURE_NAME};
use crate::support;

use kirby_assist_core::assistance::defense_response::Response;
use kirby_assist_core::fighters::fighter_tuning::Tuning;
use kirby_assist_core::shared::observations::gameplay::{GameplayContext, Opponent};
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::assistance::reaction_rules::Resolved;
use kirby_assist_core::sequence_config::{Catalog, toml_format::persist};
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::assistance::spot_dodge;
fn rules(trigger: &str, max: f32, _side: &str, actions: &str) -> Resolved {
    let source=format!("[{FIXTURE_NAME}.auto_react.response]\nstart_delay=0\ndefault=false\nreaction={trigger}:{max}:20\nactions={actions}\n");
    let c = Catalog::parse(&source).unwrap();
    support::auto_react_rules(c.entries()[0].sequence)
}
fn context(status: i32, frame: f32) -> GameplayContext {
    GameplayContext {
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        position: [0.; 2],
        ..support::actionable_context(frame, status)
    }
}
fn native(c: GameplayContext, ready: bool) -> kirby_assist_core::assistance::out_of_shield::Context {
    kirby_assist_core::assistance::out_of_shield::Context {
        object: 1,
        kind: FIXTURE_KIND,
        status: c.status,
        motion: c.motion_kind,
        frame: c.motion_frame,
        rate: c.motion_rate,
        stopped: c.stopped,
        grounded: c.situation == kirby_assist_core::fighters::native_states::situation::GROUND,
        position: c.position,
        facing: c.facing,
        shield_ready: ready,
        can_grab: false,
        can_jump: false,
        can_up_smash: false, can_up_special: false,
        threatened: false,
    }
}
fn enemy(x: f32, frame: f32) -> Opponent {
    Opponent {
        status: kirby_assist_core::fighters::native_states::status::ATTACK,
        ..support::timed_opponent(frame, [x, 0.])
    }
}
#[test]
fn automatic_grab_receipt_requires_final_native_catch_not_raw_or_stale_buttons() {
    let mut runtime = kirby_assist_core::assistance::out_of_shield::Runtime::new();
    let c = context(kirby_assist_core::fighters::native_states::GUARD, 0.);
    let mut native = native(c, true);
    native.can_grab = true;
    let opponent = Opponent { vulnerable: true, vulnerable_in: Some(0.),
        actionable_in: Some(20.), ..enemy(6., 0.) };
    runtime.evaluate(|policy| policy.sample_standing_grab_timed(
        true, native, c, [None; 8], Some(opponent), 12., Some(6.),
    ));
    assert_ne!(runtime.output().requested & MAPPER_R, 0);
    for buttons in [0, MAPPED_ATTACK, MAPPED_GUARD | MAPPED_GUARD_HOLD] {
        runtime.acknowledge_mapped_grab(1, opponent.id, buttons);
        assert!(!runtime.policy().grab_delivery_pending());
    }
    runtime.acknowledge_mapped_grab(1, opponent.id, MAPPED_CATCH | MAPPED_GUARD);
    assert!(runtime.policy().grab_delivery_pending());
}

#[test]
fn shared_sequence_supports_delays_holds_and_fresh_target_facing() {
    let r = rules("auto_shield_backup", 20., "any", "wait:2, face:opponent, press:a:3");
    let mut response = Response::default();
    assert!(response.start_sequence(r.rules[0].unwrap().sequence, context(0, 0.), enemy(-5., 0.)));
    for frame in 0..2 {
        assert_eq!(
            response
                .sample(
                    true,
                    AssistSettings::default(),
                    context(0, frame as f32),
                    Some(enemy(-5., frame as f32))
                )
                .requested,
            0
        );
    }
    let out = response.sample(
        true,
        AssistSettings::default(),
        context(0, 2.),
        Some(enemy(-5., 2.)),
    );
    assert_eq!(out.requested & MAPPER_A, 0);
    assert!(out.stick.unwrap()[0] < 0.);
    let mut turned = context(0, 3.);
    turned.facing = -1.;
    assert_eq!(
        response
            .sample(
                true,
                AssistSettings::default(),
                turned,
                Some(enemy(-5., 3.))
            )
            .requested
            & MAPPER_A,
        MAPPER_A
    );
    response.sample(
        true,
        AssistSettings::default(),
        context(kirby_assist_core::fighters::native_states::THROWN, 4.),
        Some(enemy(-5., 4.)),
    );
    assert_eq!(response.target(), None);
}
fn grab() -> spot_dodge::Target {
    spot_dodge::Target {
        id: 2,
        status: kirby_assist_core::fighters::native_states::CATCH,
        motion: 7,
        frame: 4.,
        rate: 1.,
        position: [4., 0.],
        velocity: [0.; 2],
        facing: -1.,
        forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(3.),
        first: 7,
        last: 9,
    }
}
fn dodge_context(status: i32, frame: f32) -> spot_dodge::Context {
    spot_dodge::Context {
        object: 1,
        status,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion: 1,
        frame,
        rate: 1.,
        stopped: false,
        can_spot_dodge: true,
        position: [0.; 2],
        velocity: [0.; 2],
    }
}
#[test]
fn ordinary_grab_defense_starts_from_controllable_ground_states() {
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::status::WALK,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::RUN,
        kirby_assist_core::fighters::native_states::status::TURN_DASH,
        kirby_assist_core::fighters::native_states::status::TURN_RUN,
        kirby_assist_core::fighters::native_states::status::LANDING_LIGHT,
        kirby_assist_core::fighters::native_states::GUARD_ON,
        kirby_assist_core::fighters::native_states::GUARD,
    ] {
        let mut s = spot_dodge::SpotDodge::default();
        let mut targets = [None; 8];
        targets[0] = Some(grab());
        let out = s.sample(true, dodge_context(status, 1.), targets);
        assert_eq!(out.requested & MAPPER_ZR, MAPPER_ZR, "status {status}");
        assert_eq!(out.stick, Some([0., -1.]), "status {status}");
    }
}
#[test]
fn jump_startup_cancels_a_ground_request_even_if_escape_stays_enabled() {
    let mut dodge = spot_dodge::SpotDodge::default();
    let mut targets = [None; 8];
    targets[0] = Some(grab());
    let standing = dodge_context(kirby_assist_core::fighters::native_states::status::WAIT, 0.);
    assert_eq!(dodge.sample(true, standing, targets).requested, MAPPER_ZR);
    let mut c = dodge_context(kirby_assist_core::fighters::native_states::status::JUMP_SQUAT, 1.);
    assert_eq!(dodge.sample(true, c, targets).owned, 0);
    assert!(dodge.target().is_none());
    c.can_spot_dodge = false;
    assert_eq!(dodge.sample(true, c, targets).requested, 0);
    c.can_spot_dodge = true;
    c.frame = 2.;
    assert_eq!(dodge.sample(true, c, targets).owned, 0);
    c.situation = kirby_assist_core::fighters::native_states::situation::AIR;
    assert_eq!(dodge.sample(true, c, targets).owned, 0);
}

#[test]
fn punish_requires_an_accepted_dodge_and_waits_until_actionable_then_runs_once() {
    let r = rules("auto_grab_dodged", 12., "any", "up_special:4");
    let mut s = spot_dodge::SpotDodge::default();
    let mut targets = [None; 8];
    targets[0] = Some(grab());
    s.sample(true, dodge_context(0, 1.), targets);
    assert_eq!(
        s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 1.) },
            Some(enemy(4., 1.))
        )
        .owned,
        0
    );
    s.mapped_dodge(1, grab().id);
    s.sample(true, dodge_context(spot_dodge::ESCAPE, 1.), targets);
    assert_eq!(
        s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: false, ..context(spot_dodge::ESCAPE, 1.) },
            Some(enemy(4., 1.))
        )
        .owned,
        0
    );
    assert_ne!(
        s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 30.) },
            Some(enemy(4., 30.))
        )
        .requested
            & MAPPER_B,
        0
    );
    s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 34.) },
        Some(enemy(4., 34.)),
    );
    assert_eq!(
        s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 35.) },
            Some(enemy(4., 35.))
        )
        .owned,
        0
    );
}
#[test]
fn forecast_is_bounded_and_fighter_settings_round_trip_new_defaults_as_booleans() {
    assert!(spot_dodge::contact_with_lookahead(dodge_context(0, 1.), grab(), 2.).is_none());
    assert!(spot_dodge::contact_with_lookahead(dodge_context(0, 1.), grab(), 6.).is_some());
    for value in [f32::NAN, 0., 9.] {
        assert!(spot_dodge::contact_with_lookahead(dodge_context(0, 1.), grab(), value).is_none());
    }
    let mut t = Tuning::default();
    t.set("grab_dodge_default", "true").unwrap();
    t.set("out_of_shield_default", "false").unwrap();
    t.set("grab_dodge_lookahead", "3.5").unwrap();
    let output = persist::update_tuning("", FIXTURE_KIND, t).unwrap();
    assert!(output.contains("grab_dodge_lookahead = 3.5"));
    assert_eq!(Catalog::parse_toml(&output).unwrap().tuning[&FIXTURE_KIND], t);
    use kirby_assist_core::settings_menu::{MenuRow, MenuSelection};
    let mut menu = MenuSelection::default();
    menu.tuning = t;
    assert_eq!(menu.tuning_toggle(MenuRow::GrabDodge), Some(true));
    assert_eq!(menu.tuning_toggle(MenuRow::OutOfShield), Some(false));
    assert_eq!(t.dodge_lookahead(), 3.5);
}

#[test]
fn native_actionable_dodge_cancel_can_start_without_waiting_for_idle() {
    let r = rules("auto_grab_dodged", 12., "any", "up_special:4");
    let mut s = spot_dodge::SpotDodge::default();
    let mut targets = [None; 8];
    targets[0] = Some(grab());
    s.sample(true, dodge_context(0, 1.), targets);
    s.mapped_dodge(1, grab().id);
    s.sample(true, dodge_context(spot_dodge::ESCAPE, 1.), targets);
    let c = context(spot_dodge::ESCAPE, 18.);
    assert_ne!(
        s.punish_automatic(
            true,
            r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged),
            support::fixture_settings(),
            GameplayContext { can_act: true, ..c },
            Some(enemy(4., 18.))
        )
        .requested
            & MAPPER_B,
        0
    );
}

#[test]
fn only_a_reachable_new_grab_can_interrupt_a_running_dodge_followup() {
    let r = rules("auto_grab_dodged", 12., "any", "press:a:20");
    let mut s = spot_dodge::SpotDodge::default();
    let mut targets = [None; 8];
    targets[0] = Some(grab());
    s.sample(true, dodge_context(0, 1.), targets);
    s.mapped_dodge(1, grab().id);
    s.sample(true, dodge_context(spot_dodge::ESCAPE, 1.), targets);
    assert_ne!(
        s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 30.) },
            Some(enemy(4., 30.))
        )
        .requested
            & MAPPER_A,
        0
    );
    targets[0] = Some(spot_dodge::Target { id: 3, position: [100., 0.], forecast: spot_dodge::GrabForecast::NoContact, ..grab() });
    assert_eq!(
        s.sample(true, dodge_context(0, 31.), targets).requested & MAPPER_ZR,
        0
    );
    let old = s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 31.) },
        Some(enemy(4., 31.)),
    );
    assert_ne!(old.requested & MAPPER_A, 0);
    targets[0] = Some(spot_dodge::Target { id: 3, ..grab() });
    assert_eq!(s.sample(true, dodge_context(0, 32.), targets).requested, MAPPER_ZR);
    assert_eq!(s.target(), Some(3));
    assert_eq!(
        s.punish_automatic(true, r.automatic_sequence(kirby_assist_core::assistance::reaction_rules::AutomaticEvent::GrabDodged), support::fixture_settings(), GameplayContext { can_act: true, ..context(0, 32.) },
            Some(enemy(4., 32.))
        )
        .owned,
        0
    );
}

#[test]
fn one_shield_hit_admits_one_ready_response_and_does_not_rearm_on_held_guard() {
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_DAMAGE};
    use kirby_assist_core::assistance::out_of_shield::Runtime;
    let mut runtime = Runtime::new();
    let ready = native(context(GUARD, 1.), true);
    let stun = native(context(GUARD_DAMAGE, 0.), false);
    assert!(!runtime.admit_hit(true, GUARD, ready));
    assert!(runtime.admit_hit(true, GUARD_DAMAGE, stun));
    assert!(runtime.admit_hit(true, GUARD_DAMAGE, ready));
    assert!(!runtime.admit_hit(true, GUARD_DAMAGE, ready));
    assert!(!runtime.admit_hit(true, GUARD, ready));
    assert!(runtime.admit_hit(true, GUARD_DAMAGE, stun));
    assert!(!runtime.admit_hit(false, GUARD, ready));
    assert!(!runtime.admit_hit(true, GUARD, ready));
}

#[test]
fn shield_hit_survives_temporary_ownership_blocking_until_the_ready_frame() {
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_DAMAGE};
    use kirby_assist_core::assistance::out_of_shield::Runtime;
    let mut runtime = Runtime::new();
    let stun = native(context(GUARD_DAMAGE, 0.), false);
    let ready = native(context(GUARD, 1.), true);
    assert!(!runtime.admit_hit(false, GUARD_DAMAGE, stun));
    assert!(runtime.admit_hit(true, GUARD, ready));
    assert!(!runtime.admit_hit(true, GUARD, ready));
    let mut blocked = Runtime::new();
    assert!(!blocked.admit_hit(false, GUARD_DAMAGE, stun));
    assert!(!blocked.admit_hit(false, GUARD, ready));
    assert!(!blocked.admit_hit(true, GUARD, ready));
}

#[test]
fn losing_output_cleanup_preserves_shield_contact_but_session_reset_discards_it() {
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_DAMAGE};
    use kirby_assist_core::assistance::out_of_shield::Runtime;
    let stun = native(context(GUARD_DAMAGE, 0.), false);
    let ready = native(context(GUARD, 1.), true);
    for (suspend, reset) in [(false, false), (true, false), (false, true)] {
        let mut runtime = Runtime::new();
        assert!(runtime.admit_hit(true, GUARD_DAMAGE, stun));
        if suspend { runtime.suspend_automatic(); } else { runtime.cancel_pending(); }
        assert_eq!(runtime.output().owned, 0);
        if reset { runtime.reset(); }
        assert_eq!(runtime.admit_hit(true, GUARD, ready), !reset);
        assert!(!runtime.admit_hit(true, GUARD, ready));
    }
}

#[test]
fn shield_hit_survives_guard_status_until_a_transition_is_ready() {
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_DAMAGE};
    use kirby_assist_core::assistance::out_of_shield::{Runtime, ShieldReadiness};
    let mut runtime = Runtime::new();
    let stun = native(context(GUARD_DAMAGE, 1.), false);
    assert!(!runtime.admit_hit(false, GUARD_DAMAGE, stun));
    let mut transitions = ShieldReadiness::default();
    let mut guard = native(context(GUARD, 0.), transitions.ready());
    for _ in 0..4 {
        assert!(runtime.admit_hit(true, GUARD, guard));
    }
    transitions.can_grab = true;
    guard.shield_ready = transitions.ready();
    guard.can_grab = transitions.can_grab;
    assert!(runtime.admit_hit(true, GUARD, guard));
    assert!(!runtime.admit_hit(true, GUARD, guard));
    assert!(ShieldReadiness { no_target: true, ..Default::default() }.ready());
    assert!(ShieldReadiness { can_jump: true, ..Default::default() }.ready());
    assert!(ShieldReadiness { can_up_special: true, ..Default::default() }.ready());
}

#[test]
fn other_modes_up_b_cannot_spend_a_block_while_grab_is_recovering() {
    use kirby_assist_core::assistance::out_of_shield::{Runtime, ShieldReadiness};
    use kirby_assist_core::fighters::native_states::{GUARD, GUARD_DAMAGE, transition_terms::*};
    let transitions = |grab, special| ShieldReadiness {
        can_grab: grab, can_up_special: special, ..Default::default()
    };
    for backup in [None, Some(CONT_ATTACK_HI4_START), Some(CONT_JUMP_SQUAT_BUTTON)] {
        let mut runtime = Runtime::new();
        let mut gameplay = context(GUARD, 0.);
        for (frame, status) in [GUARD_DAMAGE, GUARD, GUARD].into_iter().enumerate() {
            let ready = transitions(frame > 0, true).for_recipes(false, backup);
            assert!(!ready.can_up_special);
            let mut shield = native(gameplay, ready.ready());
            shield.can_grab = ready.can_grab;
            runtime.admit_response(true, status, shield, &mut gameplay);
            assert_eq!(gameplay.shield_hit, frame < 2);
        }
    }
    assert!(transitions(false, true).for_recipes(false, Some(CONT_SPECIAL_HI)).ready());
    for grab in [false, true] {
        for special in [false, true] {
            let custom = transitions(grab, special).for_recipes(true, None);
            assert_eq!(custom.ready(), grab && special);
        }
    }
}

#[test]
fn shield_hit_admission_rearms_when_the_controlled_object_changes_in_damage() {
    use kirby_assist_core::fighters::native_states::GUARD_DAMAGE;
    use kirby_assist_core::assistance::out_of_shield::Runtime;
    let mut runtime = Runtime::new();
    let ready = native(context(GUARD_DAMAGE, 1.), true);
    assert!(runtime.admit_hit(true, GUARD_DAMAGE, ready));
    assert!(!runtime.admit_hit(true, GUARD_DAMAGE, ready));
    let next = kirby_assist_core::assistance::out_of_shield::Context {
        object: ready.object + 1, ..ready
    };
    assert!(runtime.admit_hit(true, GUARD_DAMAGE, next));
    assert!(!runtime.admit_hit(true, GUARD_DAMAGE, next));
}

#[test]
fn shield_admission_rejects_invalid_times_misses_and_unavailable_sources() {
    use kirby_assist_core::assistance::autopilot_guard::{Envelope, IncomingAssessment::*};
    let scan = Envelope { forecast: 6. };
    assert!(!scan.includes(Unavailable));
    assert!(!scan.includes(ObservedGeometry { source: Some(2), time: Some(0.), hit: false }));
    for time in [None, Some(-1.), Some(f32::NAN), Some(f32::INFINITY), Some(6.01)] {
        assert!(!scan.includes(ObservedGeometry { source: Some(2), time, hit: true }));
    }
    assert!(scan.includes(ObservedGeometry { source: Some(2), time: Some(6.), hit: true }));
}

#[test]
fn released_dodge_punish_rechecks_the_original_target_before_a_one_frame_special() {
    use kirby_assist_core::assistance::reaction_rules::AutomaticEvent;
    let rules = rules("auto_grab_dodged", 12., "any", "up_special:1");
    let recipe = rules.automatic_sequence(AutomaticEvent::GrabDodged);
    for distance in [4., 100.] {
        let mut runtime = spot_dodge::Runtime::new();
        let mut targets = [None; 8];
        targets[0] = Some(grab());
        runtime.evaluate(|policy| {
            policy.sample(true, dodge_context(0, 1.), targets);
            policy.mapped_dodge(1, grab().id);
            policy.sample(true, dodge_context(spot_dodge::ESCAPE, 1.), targets)
        });
        for (frame, x) in [(30., 4.), (31., distance)] {
            runtime.clear_output();
            runtime.evaluate_punish(|policy| policy.punish_automatic(true, recipe, support::fixture_settings(),
                GameplayContext { can_act: true, ..context(0, frame) }, Some(enemy(x, frame))));
            assert_eq!(runtime.output().requested & MAPPER_B != 0, x == 4.);
            if frame == 30. {
                assert!(runtime.defer_initial_press());
                assert_eq!(runtime.output().requested, 0);
            }
        }
    }
}
