use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
use kirby_assist_core::assistance::autopilot_guard::Hitbox;
use kirby_assist_core::fighters::fighter_profiles::presets::MenuPresets;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::fighters::fighter_tuning::{self, Tuning};
use kirby_assist_core::shared::native_input::{MAPPER_B, MAPPER_L};
use kirby_assist_core::fighters::game_and_watch::*;
use kirby_assist_core::settings_menu::{MenuRow, MenuSelection};
use kirby_assist_core::shared::timing::AnimationSample;
fn values() -> Tuning {
    let mut t = Tuning::default();
    t.set("reflect_default", "true").unwrap();
    t
}
fn config() -> Config {
    Config::for_fighter(GAMEWATCH, values()).unwrap()
}
fn own(frame: f32, status: i32) -> Context {
    Context {
        kind: GAMEWATCH,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        facing: 1.,
        can_special: true,
        gauge: 0.,
        stopped: false,
        animation: AnimationSample {
            object: 1,
            status,
            kind: 1,
            frame,
            auxiliary: 0.,
        },
    }
}
fn threat(id: u32, frames: f32, direction: f32) -> Option<Threat> {
    Some(Threat {
        id,
        generation: 0,
        in_frames: frames,
        direction,
    })
}
fn hit(x: f32, y: f32, vx: f32, vy: f32) -> Hitbox {
    Hitbox {
        start: [x, y, 0.],
        end: [x, y, 0.],
        radius: 1.,
        velocity: [vx, vy],
    }
}

#[test]
fn only_explicit_supported_fighter_configuration_enables_projectile_defense() {
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        if profiles.profile(kind).is_none() {
            continue;
        }
        assert!(Config::for_fighter(kind, Tuning::default()).is_none());
        assert_eq!(
            Config::for_fighter(kind, values()).is_some(),
            kind == GAMEWATCH
        );
        assert_eq!(
            Tuning::visible(kind, fighter_tuning::REFLECT_STARTUP),
            kind == GAMEWATCH
        );
        let mut menu = MenuSelection::new(&MenuPresets::default());
        menu.y_fighter_kind = kind;
        menu.show_modes();
        assert_eq!(menu.row_visible(MenuRow::AutoReflect), kind == GAMEWATCH);
        assert_eq!(menu.tuning_toggle(MenuRow::AutoReflect), Some(false));
        menu.tuning = values();
        assert_eq!(menu.row_visible(MenuRow::AutoReflect), kind == GAMEWATCH);
    }
    let mut bad = values();
    assert!(bad.set("reflect_startup", "5").is_err());
    assert!(bad.set("reflect_max_hold", "45").is_err());
}

#[test]
fn unavailable_reflector_has_no_toggle_action() {
    let presets = MenuPresets::default();
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = GAMEWATCH;
    menu.tuning = values();
    menu.show_modes();
    menu.row = MenuRow::AutoReflect;
    menu.reflect_unavailable = true;
    let was_enabled = menu.tuning_toggle(MenuRow::AutoReflect).unwrap();

    assert!(menu.row_visible(menu.row));
    assert!(!menu.menu_actions().contains(&"Change focused field"));
    menu.input(0, &presets);
    menu.input(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT, &presets);
    assert_eq!(menu.tuning_toggle(MenuRow::AutoReflect).unwrap(), was_enabled);
    assert!(!menu.cancel_pending);
}

#[test]
fn training_assist_toggle_operates_without_changing_other_punishes() {
    let presets = MenuPresets::default();
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = GAMEWATCH;
    menu.show_modes();
    menu.row = MenuRow::AutoReflect;
    let other = (
        menu.tuning_toggle(MenuRow::OutOfShield).unwrap(),
        menu.tuning_toggle(MenuRow::GrabDodge).unwrap(),
        menu.auto_react,
        menu.auto_tech,
    );
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    assert!(menu.tuning_toggle(MenuRow::AutoReflect).unwrap());
    assert!(Config::for_fighter(GAMEWATCH, menu.tuning).is_some());
    assert!(menu.menu_actions().contains(&"Save fighter settings"));
    menu.input(MAPPER_L, &presets);
    menu.input(MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    assert!(!menu.tuning_toggle(MenuRow::AutoReflect).unwrap());
    assert!(Config::for_fighter(GAMEWATCH, menu.tuning).is_none());
    assert_eq!(
        (
            menu.tuning_toggle(MenuRow::OutOfShield).unwrap(),
            menu.tuning_toggle(MenuRow::GrabDodge).unwrap(),
            menu.auto_react,
            menu.auto_tech
        ),
        other
    );
}

#[test]
fn swept_prediction_rejects_melee_outgoing_off_plane_and_invalid_geometry() {
    let cfg = config();
    let origin = [0.; 3];
    let velocity = [0.; 2];
    let p = predict(
        cfg,
        origin,
        velocity,
        1.,
        2,
        hit(41., 8., -5., 0.),
        true,
        false,
    )
    .unwrap();
    assert_eq!(p.in_frames, 7.);
    assert_eq!(p.direction, 1.);
    assert!(predict(
        cfg,
        origin,
        velocity,
        1.,
        2,
        hit(-41., 8., 5., 0.),
        true,
        false
    )
    .is_some());
    for (h, r, a) in [
        (hit(41., 8., -5., 0.), false, false),
        (hit(41., 8., 5., 0.), true, false),
        (hit(41., 40., -5., 0.), true, false),
        (hit(41., 8., f32::NAN, 0.), true, false),
    ] {
        assert!(predict(cfg, origin, velocity, 1., 2, h, r, a).is_none());
    }
    let mut off = hit(41., 8., -5., 0.);
    off.start[2] = 30.;
    off.end[2] = 30.;
    assert!(predict(cfg, origin, velocity, 1., 2, off, true, true).is_none());
    assert!(predict(
        cfg,
        origin,
        velocity,
        1.,
        2,
        hit(0., 52., 0., -5.),
        false,
        true
    )
    .is_some());
    // A player walking toward the shot closes the gap faster; no root-distance
    // threshold or coarse one-frame sampling may miss that contact.
    assert!(predict(
        cfg,
        origin,
        [2., 0.],
        1.,
        2,
        hit(55., 8., -5., 0.),
        true,
        false
    )
    .is_some());
    assert!(predict(
        cfg,
        origin,
        velocity,
        1.,
        2,
        hit(405., 8., -60., 0.),
        true,
        false
    )
    .is_some());
}

#[test]
fn first_legal_observation_emits_down_b_without_waiting_and_busy_states_emit_nothing() {
    for frames in [20., 100., f32::NAN] {
        let output =
            Reflector::new().sample(true, Some(config()), own(0., 0), threat(2, frames, 1.));
        assert_eq!(output.owned, 0);
        assert_eq!(output.stick, None);
    }
    for status in [
        kirby_assist_core::fighters::native_states::status::WAIT,
        kirby_assist_core::fighters::native_states::status::WALK,
        kirby_assist_core::fighters::native_states::status::DASH,
        kirby_assist_core::fighters::native_states::status::RUN,
        kirby_assist_core::fighters::native_states::status::RUN_BRAKE,
        kirby_assist_core::fighters::native_states::status::TURN_RUN_BRAKE,
        kirby_assist_core::fighters::native_states::status::SQUAT,
        kirby_assist_core::fighters::native_states::status::SQUAT_WAIT,
        kirby_assist_core::fighters::native_states::status::OTTOTTO,
    ] {
        let mut engine = Reflector::new();
        let output = engine.sample(true, Some(config()), own(0., status), threat(2, 7., 1.));
        assert_eq!(output.requested, MAPPER_B);
        assert_eq!(output.stick, Some([0., -1.]));
    }
    for status in [
        kirby_assist_core::fighters::native_states::status::GUARD_ON,
        kirby_assist_core::fighters::native_states::status::GUARD,
        kirby_assist_core::fighters::native_states::status::GUARD_DAMAGE,
        kirby_assist_core::fighters::native_states::status::ESCAPE,
        kirby_assist_core::fighters::native_states::status::ESCAPE_F,
        kirby_assist_core::fighters::native_states::status::ESCAPE_AIR,
        kirby_assist_core::fighters::native_states::status::ATTACK,
        kirby_assist_core::fighters::native_states::status::ATTACK_AIR,
        kirby_assist_core::fighters::native_states::status::CATCH,
        kirby_assist_core::fighters::native_states::status::CATCH_JUMP,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
        kirby_assist_core::fighters::native_states::status::DOWN,
        kirby_assist_core::fighters::native_states::status::CLIFF_CATCH_MOVE,
        kirby_assist_core::fighters::native_states::status::DEAD,
        kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_SHOOT,
    ] {
        let output =
            Reflector::new().sample(true, Some(config()), own(0., status), threat(2, 7., 1.));
        assert_eq!(output.owned, 0, "native status {status:#x}");
        assert_eq!(output.stick, None);
    }
    let mut c = own(0., 0);
    c.can_special = false;
    assert_eq!(
        Reflector::new()
            .sample(true, Some(config()), c, threat(2, 7., 1.))
            .owned,
        0
    );
}

#[test]
fn ground_turn_is_confirmed_before_bucket_and_air_does_not_fake_a_turn() {
    let mut engine = Reflector::new();
    let turn = engine.sample(true, Some(config()), own(0., 0), threat(2, 9., -1.));
    assert_eq!(turn.requested, 0);
    assert_eq!(turn.stick, Some([-0.6, 0.]));
    let c = Context {
        facing: -1.,
        ..own(1., 0x12)
    };
    assert_eq!(
        engine
            .sample(true, Some(config()), c, threat(2, 8., -1.))
            .requested,
        MAPPER_B
    );
    let air = Context {
        situation: kirby_assist_core::fighters::native_states::situation::AIR,
        ..own(0., 0xe)
    };
    assert_eq!(
        Reflector::new()
            .sample(true, Some(config()), air, threat(2, 7., 1.))
            .requested,
        MAPPER_B
    );
    assert_eq!(
        Reflector::new()
            .sample(true, Some(config()), air, threat(2, 9., -1.))
            .owned,
        0
    );
}

#[test]
fn full_bucket_catch_reflect_and_changed_native_move_never_select_an_oil_attack() {
    for next in [
        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_CATCH,
        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_REFLECT,
        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_SHOOT,
        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_END,
        kirby_assist_core::fighters::native_states::status::DAMAGE,
        kirby_assist_core::fighters::native_states::status::CATCH,
        kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
    ] {
        let mut engine = Reflector::new();
        engine.sample(true, Some(config()), own(0., 0), threat(2, 7., 1.));
        engine.mapped(1);
        assert_eq!(
            engine
                .sample(true, Some(config()), own(1., next), threat(2, 6., 1.))
                .requested,
            0
        );
        assert!(!engine.active());
    }
    for gauge in [3., 4., -1., f32::NAN] {
        let mut engine = Reflector::new();
        let c = Context {
            gauge,
            ..own(0., 0)
        };
        assert_eq!(
            engine
                .sample(true, Some(config()), c, threat(2, 7., 1.))
                .owned,
            0
        );
        assert!(!engine.active());
    }
    // An unrelated manual bucket is not evidence that our unselected input ran.
    let mut engine = Reflector::new();
    engine.sample(true, Some(config()), own(0., 0), threat(2, 7., 1.));
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                own(
                    1.,
                    kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT,
                ),
                threat(2, 6., 1.),
            )
            .owned,
        0
    );
}

#[test]
fn duplicated_polls_hitstop_failed_delivery_and_threat_loss_have_bounded_handoffs() {
    let mut engine = Reflector::new();
    let first = engine.sample(true, Some(config()), own(0., 0), threat(2, 7., 1.));
    for _ in 0..100 {
        assert_eq!(
            engine.sample(true, Some(config()), own(0., 0), threat(2, 7., 1.)),
            first
        );
    }
    engine.mapped(1);
    let stopped = Context {
        stopped: true,
        ..own(1., 0)
    };
    assert_eq!(engine.sample(true, Some(config()), stopped, None).owned, 0);
    assert!(engine.active());
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                own(
                    1.,
                    kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT_START,
                ),
                threat(2, 6., 1.),
            )
            .requested,
        0
    );
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                own(
                    2.,
                    kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT,
                ),
                None,
            )
            .owned,
        0
    );
    assert!(!engine.active());
    assert_eq!(
        engine
            .sample(true, Some(config()), own(3., 0), threat(2, 7., 1.))
            .owned,
        0,
        "never requeue a delivered stale projectile"
    );
    assert_eq!(
        engine
            .sample(true, Some(config()), own(4., 0), threat(3, 7., 1.))
            .requested,
        MAPPER_B
    );
    engine.cancel();
    for tick in 0..24 {
        engine.sample(true, Some(config()), own(4., 0), threat(4, 7., 1.));
        engine.mapped(tick);
    }
    assert_eq!(
        engine
            .sample(true, Some(config()), own(4., 0), threat(4, 7., 1.))
            .owned,
        0,
        "frozen startup delivery has an independent bound"
    );
}

#[test]
fn confirmed_bucket_releases_input_immediately_and_never_retries_the_same_projectile() {
    let mut engine = Reflector::new();
    engine.sample(true, Some(config()), own(0., 0), threat(2, 7., 1.));
    engine.mapped(1);
    for frame in 1..=45 {
        assert_eq!(
            engine
                .sample(
                    true,
                    Some(config()),
                    own(
                        frame as f32,
                        kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT,
                    ),
                    threat(2, 1., 1.)
                )
                .requested,
            0
        );
        assert!(!engine.active());
    }
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                own(
                    46.,
                    kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT,
                ),
                threat(2, 1., 1.),
            )
            .owned,
        0
    );
    assert!(!engine.active());
    assert_eq!(
        engine
            .sample(true, Some(config()), own(47., 0), threat(2, 7., 1.))
            .owned,
        0
    );
    assert_eq!(
        engine
            .sample(false, Some(config()), own(48., 0), threat(3, 7., 1.))
            .owned,
        0
    );
    assert_eq!(
        engine
            .sample(true, Some(config()), own(49., 0), threat(3, 7., 1.))
            .requested,
        MAPPER_B,
        "unselected observations do not consume a target"
    );
}

#[test]
fn suppressed_then_delivered_on_the_same_tick_does_not_spend_two_polls() {
    let mut engine = Reflector::new();
    engine.sample(true, Some(config()), own(0., 0), threat(3, 7., 1.));
    engine.poll_receipt(0);
    engine.mapped(0);
    for tick in 0..24 {
        engine.poll_receipt(tick);
    }
    assert!(engine.awaiting_receipt());
    engine.poll_receipt(24);
    assert!(!engine.active());
}

#[test]
fn delayed_native_receipt_does_not_hold_movement_or_allow_a_competing_grab() {
    let mut engine = Reflector::new();
    engine.sample(true, Some(config()), own(0., 0), threat(2, 7., 1.));
    engine.mapped(0);
    for frame in 2..12 {
        let output = engine.sample(true, Some(config()), own(frame as f32, 0), None);
        assert_eq!(output.owned, 0);
        assert_eq!(output.stick, None);
        assert!(engine.active());
    }
    let confirmed = engine.sample(
        true,
        Some(config()),
        own(
            12.,
            kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT_START,
        ),
        threat(2, 1., 1.),
    );
    assert_eq!(confirmed.requested, 0);
    assert!(!engine.active());
    engine = Reflector::new();
    engine.sample(true, Some(config()), own(0., 0), threat(3, 7., 1.));
    engine.mapped(0);
    for tick in 0..23 {
        engine.poll_receipt(tick);
        engine.poll_receipt(tick);
        assert!(engine.active());
    }
    engine.poll_receipt(23);
    assert!(
        !engine.active(),
        "a frozen native receipt cannot reserve input forever"
    );
    assert_eq!(
        engine
            .sample(true, Some(config()), own(1., 0), threat(3, 7., 1.))
            .owned,
        0
    );
}

#[test]
fn reflector_and_punishes_cannot_own_input_together_and_ledge_off_safety_win() {
    let input = |owner| Intent {
        owner,
        present: true,
        committed: true,
    };
    for current in [
        Owner::OutOfShield,
        Owner::AutoReact,
        Owner::OptionRead,
        Owner::GrabDodge,
        Owner::Trip,
        Owner::Fair,
        Owner::Ledge,
        Owner::Safety,
    ] {
        let mut ownership = ActionOwnership::new();
        ownership.select(true, &[input(current)]);
        assert!(!ownership.allows(Owner::Reflect));
        assert_eq!(
            ownership.select(true, &[input(current), input(Owner::Reflect)]),
            Some(current)
        );
    }
    let mut ownership = ActionOwnership::new();
    ownership.select(true, &[input(Owner::Reflect)]);
    for contender in [
        Owner::OutOfShield,
        Owner::AutoReact,
        Owner::OptionRead,
        Owner::GrabDodge,
    ] {
        assert_eq!(
            ownership.select(true, &[input(Owner::Reflect), input(contender)]),
            Some(contender)
        );
        assert_eq!(ownership.select(true, &[input(Owner::Reflect)]), Some(Owner::Reflect));
    }
    assert_eq!(
        ownership.select(true, &[input(Owner::Reflect), input(Owner::Safety)]),
        Some(Owner::Safety),
        "native safety must preempt committed automatic reactions"
    );
    ownership = ActionOwnership::new();
    ownership.select(true, &[input(Owner::Reflect)]);
    ownership.set_automatic_suspended(true);
    assert!(ownership.allows(Owner::Reflect));
    ownership.set_automatic_suspended(false);
    ownership.set_ledge_priority(true);
    assert!(ownership.allows(Owner::Reflect));
    assert_eq!(ownership.select(false, &[input(Owner::Reflect)]), None);
}

#[test]
fn runtime_missing_observation_retains_delivered_reflection_receipt_until_reset() {
    let mut runtime = Runtime::new();
    runtime.evaluate(|policy| policy.sample(true, Some(config()), own(1., 0), threat(2, 7., 1.)));
    assert_eq!(runtime.output().requested, MAPPER_B);
    assert!(!runtime.acknowledge(1, true, Some(1)));
    assert!(runtime.policy().awaiting_receipt());
    runtime.missing_observation();
    assert_eq!(runtime.output(), Default::default());
    assert!(runtime.policy().awaiting_receipt());
    runtime.reset();
    assert!(!runtime.policy().active());
}

#[test]
fn replay_reflect_requires_projectile_capability() {
    assert!(predict(config(), [0.; 3], [0.; 2], 1., 8, hit(12., 4., -2., 0.), false, false).is_none());
}

#[test]
fn frozen_turn_and_rejected_special_release_without_repeating_the_same_shot() {
    for direction in [-1., 1.] {
        let mut runtime = Runtime::new();
        let sample = |r: &mut Runtime, id| {
            r.evaluate(|p| p.sample(true, Some(config()), own(1., 0), threat(id, 6., direction)));
        };
        sample(&mut runtime, 2);
        for tick in 0..23 {
            for _ in 0..3 {
                assert!(!runtime.acknowledge(tick, false, Some(tick)));
                assert!(runtime.policy().active());
            }
        }
        assert!(runtime.acknowledge(23, false, Some(23)));
        assert_eq!(runtime.output(), Default::default());
        sample(&mut runtime, 2);
        assert!(!runtime.policy().active());
        sample(&mut runtime, 3);
        assert!(runtime.policy().active());
    }
}

#[test]
fn reflector_clears_delivered_pulse_and_rechecks_contact_before_committing() {
    let mut runtime = Runtime::new();
    runtime.evaluate(|p| p.sample(true, Some(config()), own(1., 0), threat(2, 6., 1.)));
    assert_eq!(runtime.output().requested, MAPPER_B);
    runtime.acknowledge(1, true, Some(1));
    assert_eq!(runtime.output(), Default::default());
    assert!(runtime.policy().awaiting_receipt());
    runtime.reset();
    runtime.evaluate(|p| p.sample(true, Some(config()), own(1., 0), threat(3, 6., -1.)));
    assert!(runtime.policy().active());
    runtime.evaluate(|p| p.sample(true, Some(config()), own(2., 0), threat(3, 80., 1.)));
    assert_eq!(runtime.output(), Default::default());
    assert!(!runtime.policy().active());
}

const SHOT: u32 = 0x10000021;

fn rearm_context(status: i32, gauge: f32) -> Context {
    let mut context = own(0., status);
    context.gauge = gauge;
    context.animation.kind = status as u64 + 1;
    context
}

fn incoming(key: ProjectileKey) -> Option<Threat> {
    Some(Threat {
        id: key.id,
        generation: key.generation,
        in_frames: 7.,
        direction: 1.,
    })
}
fn shot(sources: &Sources) -> ProjectileKey {
    sources.remember(SHOT);
    sources.iter().find(|key| key.id == SHOT).unwrap()
}
fn complete(engine: &mut Reflector, key: ProjectileKey, status: i32, gauge: f32) {
    engine.mapped(i64::from(key.generation));
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                rearm_context(
                    kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT_START,
                    gauge,
                ),
                incoming(key),
            )
            .requested,
        0
    );
    assert!(!engine.active());
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                rearm_context(status, gauge),
                incoming(key)
            )
            .owned,
        0
    );
    assert!(!engine.active());
}

#[test]
fn repeated_samus_missile_articles_rearm_on_the_first_legal_observation_without_cooldown() {
    let sources = Sources::new();
    let mut engine = Reflector::new();
    for _ in 0..80 {
        let key = shot(&sources);
        assert_eq!(
            sources.iter().count(),
            1,
            "repeated attack does not fill/rotate the source ring"
        );
        let output = engine.sample(true, Some(config()), rearm_context(0, 0.), incoming(key));
        assert_eq!(
            output.requested, MAPPER_B,
            "fresh shot {} must not wait for 32 other IDs",
            key.generation
        );
        assert_eq!(output.stick, Some([0., -1.]));
        complete(
            &mut engine,
            key,
            kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_REFLECT,
            0.,
        );
        assert_eq!(
            engine
                .sample(true, Some(config()), rearm_context(0, 0.), incoming(key))
                .owned,
            0,
            "a duplicate of the already reflected attack remains blocked"
        );
    }
}

#[test]
fn successive_charge_shots_rearm_with_partial_gauge_and_full_bucket_never_dumps_oil() {
    let sources = Sources::new();
    let mut engine = Reflector::new();
    for gauge in [0., 1., 2.] {
        let key = shot(&sources);
        let mut recovery = rearm_context(0, gauge);
        recovery.can_special = false;
        assert_eq!(
            engine
                .sample(true, Some(config()), recovery, incoming(key))
                .owned,
            0
        );
        assert_eq!(
            engine
                .sample(true, Some(config()), rearm_context(0, gauge), incoming(key))
                .requested,
            MAPPER_B,
            "no extra rearm frame once the game's transition is legal"
        );
        complete(
            &mut engine,
            key,
            kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_CATCH,
            gauge,
        );
    }
    let key = shot(&sources);
    assert_eq!(
        engine
            .sample(true, Some(config()), rearm_context(0, 3.), incoming(key))
            .owned,
        0
    );
    assert_eq!(
        engine
            .sample(true, Some(config()), rearm_context(0, 0.), incoming(key))
            .requested,
        MAPPER_B,
        "manually emptying Bucket makes the untouched new shot immediately eligible"
    );
}

#[test]
fn tracker_retirement_and_reuse_have_fresh_generations_without_static_history_collisions() {
    let sources = Sources::new();
    let first = shot(&sources);
    sources.forget(SHOT);
    assert!(sources.iter().next().is_none());
    let second = shot(&sources);
    assert_ne!(first, second);
    sources.clear();
    let third = shot(&sources);
    assert_ne!(second, third);
    sources.remember(1);
    assert_eq!(sources.iter().count(), 1, "melee cannot enter the ring");
    for index in 0..50 {
        sources.remember(0x10000100 + index);
    }
    let old: Vec<_> = sources.iter().collect();
    assert_eq!(old.len(), 51);
    sources.forget(old[10].id);
    sources.remember(0x40000100);
    let current: Vec<_> = sources.iter().collect();
    assert_eq!(current.len(), 51);
    assert!(old
        .iter()
        .filter(|key| key.id != old[10].id)
        .all(|key| current.contains(key)));
}

#[test]
fn a_fresh_attack_on_the_tracked_object_does_not_restart_an_inflight_bucket() {
    let sources = Sources::new();
    let mut engine = Reflector::new();
    let first = shot(&sources);
    engine.sample(true, Some(config()), rearm_context(0, 0.), incoming(first));
    engine.mapped(1);
    let next = shot(&sources);
    assert_eq!(
        engine
            .sample(
                true,
                Some(config()),
                rearm_context(
                    kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_WAIT_START,
                    0.,
                ),
                incoming(next),
            )
            .requested,
        0
    );
    assert!(!engine.active());
    assert_eq!(engine.target(), None);
    assert!(!engine.awaiting_receipt());
    engine.sample(
        true,
        Some(config()),
        rearm_context(
            kirby_assist_core::fighters::native_states::fighter_status::GAMEWATCH_SPECIAL_LW_REFLECT,
            0.,
        ),
        incoming(next),
    );
    assert_eq!(
        engine
            .sample(true, Some(config()), rearm_context(0, 0.), incoming(first))
            .owned,
        0
    );
    assert_eq!(
        engine
            .sample(true, Some(config()), rearm_context(0, 0.), incoming(next))
            .requested,
        MAPPER_B
    );
}
