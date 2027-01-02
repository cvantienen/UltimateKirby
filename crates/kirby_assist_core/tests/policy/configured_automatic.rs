//! Configuration parity and safety for file-authored automatic responses.
use crate::support;
use support::FIXTURE_KIND;
use support::fighter_settings as settings;

use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::observations::gameplay::{
    GameplayContext, ObservedOpponent as Target, Opponent,
};
use kirby_assist_core::shared::native_input::{MAPPER_A, MAPPER_B, MAPPER_R, MAPPER_ZR};
use kirby_assist_core::assistance::out_of_shield::{AutomaticConfig, Context, OutOfShield};
use kirby_assist_core::assistance::reaction_rules::{Candidate, Resolved, Trigger};
use kirby_assist_core::sequence_config::{Catalog, Sequence};
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::assistance::spot_dodge::{Context as DodgeContext, SpotDodge, Target as GrabTarget};
use support::{auto_recipe as recipe, shield_context as own, shield_gameplay as lc};

fn sample_shield(
    policy: &mut OutOfShield,
    config: AutomaticConfig,
    shield: Context,
    targets: [Option<Target>; 8],
    follow: Option<Opponent>,
    startup: Option<f32>,
    settings: AssistSettings,
) -> kirby_assist_core::shared::observations::gameplay::ControllerOutput {
    policy.sample_automatic_configured(
        true, shield, lc(shield), targets, follow, true, 20., startup, settings, config,
    )
}

fn targets(status: i32, x: f32, y: f32) -> [Option<Target>; 8] {
    support::single_target(support::stationary_target(status, [x, y], 0.))
}
fn opponent(status: i32, x: f32, y: f32, frame: f32) -> Opponent {
    Opponent {
        status,
        vulnerable: true,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
        ..support::timed_opponent(frame, [x, y])
    }
}
fn config<'a>(_g: &'a Sequence, s: &'a Sequence, b: &'a Sequence) -> AutomaticConfig<'a> {
    AutomaticConfig {
        shield_grab: Some(s),
        backup: Some(b),
    }
}

#[test]
fn all_current_events_roundtrip_and_reject_duplicate_auto_react_recipes() {
    let mut rules = Resolved::default();
    for (i, t) in Trigger::AUTO_EVENTS.into_iter().enumerate() {
        let s = recipe(t.token(), 35., 12., "up_special:4");
        assert_eq!(s.reaction.trigger, t);
        assert_eq!(s.reaction.token(), format!("{}:35:12", t.token()));
        rules
            .add(Candidate {
                slot: PresetSlot::AutoReact as usize,
                index: i,
                sequence: s,
            })
            .unwrap();
        assert_eq!(rules.simple_sequence(i).unwrap().reaction, s.reaction);
        assert!(rules
            .add(Candidate {
                slot: PresetSlot::AutoReact as usize,
                index: 99,
                sequence: s
            })
            .is_err());
    }
    assert_eq!(rules.len, 6);
}

#[test]
fn shield_grab_acquisition_checks_copied_native_opponent_situation() {
    use kirby_assist_core::fighters::native_states::{situation, status};
    let kind = FIXTURE_KIND;
    for (native_situation, native_status) in [(situation::GROUND, status::WAIT), (situation::AIR, status::FALL)] {
        for (predicate, expected_situation) in [("enemy_grounded", situation::GROUND), ("enemy_airborne", situation::AIR)] {
            let sequence = recipe("auto_shield_grab", 20., 24., &format!("check:{predicate}:0,input:r:0:0:4"));
            let c = own(kind, status::GUARD, 0.);
            let mut target = targets(native_status, 8., 0.);
            let enemy = target[0].as_mut().unwrap();
            enemy.situation = native_situation;
            if native_situation == situation::AIR {
                enemy.air_physics = kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.04, 1.5);
            }
            let output = OutOfShield::new().sample_automatic_configured(
                true, c, lc(c), target, None, true, 20., Some(12.), settings(kind),
                AutomaticConfig { shield_grab: Some(&sequence), backup: None },
            );
            assert_eq!(output.requested & MAPPER_R != 0, native_situation == expected_situation,
                "situation {native_situation}, predicate {predicate}");
        }
    }
}

#[test]
fn configured_shield_grabs_admit_immediately_and_keep_inert_delivery_receipts() {
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(profile) = profiles.profile(kind) else {
            continue;
        };
        let close = profile.grab.grab.standing_range;
        let sequence = recipe("auto_shield_grab", close, 24., "input:r:0:0:4");
        for status in [
            kirby_assist_core::fighters::native_states::GUARD_ON,
            kirby_assist_core::fighters::native_states::GUARD,
        ] {
            let mut tool = OutOfShield::new();
            let c = own(kind, status, 0.);
            let cfg = AutomaticConfig {
                shield_grab: Some(&sequence),
                backup: None,
            };
            let target = targets(0, close * 0.5, 0.);
            let first = tool.sample_automatic_configured(
                true,
                c,
                lc(c),
                target,
                None,
                true,
                close,
                Some(12.),
                settings(kind),
                cfg,
            );
            if close <= 0. {
                assert_eq!(first, Default::default());
                continue;
            }
            assert_eq!(
                first.requested,
                MAPPER_R | MAPPER_ZR,
                "kind {kind} status {status:#x}"
            );
            assert_eq!(first.stick, Some([0.; 2]));
            tool.mapped_grab(0, 2);
            for frame in 1..6 {
                let next = own(kind, status, frame as f32);
                let out = tool.sample_automatic_configured(
                    true,
                    next,
                    lc(next),
                    target,
                    None,
                    true,
                    close,
                    Some(12.),
                    settings(kind),
                    cfg,
                );
                assert_eq!(
                    out.requested, 0,
                    "delivered grab cannot queue another action"
                );
                assert!(tool.grab_delivery_pending());
                tool.delivery_tick(frame);
            }
            let caught = own(kind, kirby_assist_core::fighters::native_states::CATCH, 6.);
            assert_eq!(
                tool.sample_automatic_configured(
                    true,
                    caught,
                    lc(caught),
                    target,
                    None,
                    true,
                    close,
                    Some(12.),
                    settings(kind),
                    cfg
                ),
                Default::default()
            );
            assert!(tool.target().is_none());
        }
    }
}

#[test]
fn edited_grab_inputs_cannot_fall_through_to_a_throw_producing_follow_up() {
    let s = recipe("auto_shield_grab", 20., 24., "input:r:0:0:1,up_special:4");
    let mut o = OutOfShield::new();
    let cfg = AutomaticConfig {
        shield_grab: Some(&s),
        ..Default::default()
    };
    let c = own(FIXTURE_KIND, kirby_assist_core::fighters::native_states::GUARD, 0.);
    let out = sample_shield(&mut o, cfg, c, targets(kirby_assist_core::fighters::native_states::GUARD, 10., 0.), None, Some(12.), settings(FIXTURE_KIND));
    assert_eq!(out.requested, MAPPER_R | MAPPER_ZR);
    o.mapped_grab(0, 2);
    o.delivery_tick(0);
    for tick in 1..24 {
        let c = own(FIXTURE_KIND, kirby_assist_core::fighters::native_states::GUARD, tick as f32);
        let out = sample_shield(&mut o, cfg, c, targets(kirby_assist_core::fighters::native_states::GUARD, 10., 0.), None, Some(12.), settings(FIXTURE_KIND));
        assert_eq!(
            out.owned, 0,
            "no queued R retry/B after the configured grab step; tick {tick}"
        );
        assert!(o.grab_delivery_pending());
        o.delivery_tick(tick);
    }
    let c = own(FIXTURE_KIND, kirby_assist_core::fighters::native_states::CATCH, 24.);
    assert_eq!(
        sample_shield(&mut o, cfg, c, targets(kirby_assist_core::fighters::native_states::CAPTURE_PULLED, 10., 0.), None, Some(12.), settings(FIXTURE_KIND))
        .owned,
        0
    );
    assert!(o.target().is_none());
}

#[test]
fn configurable_grab_and_backup_heights_keep_front_shield_and_vulnerability_gates() {
    let g = recipe("auto_shield_grab", 35., 2., "input:r:0:0:4");
    let s = recipe("auto_shield_grab", 10., 4., "input:r:0:0:4");
    let b = recipe("auto_shield_backup", 20., 3., crate::support::UP_B_WITH_DRIFT);
    for (shield, status, x, y, expected) in [
        (false, 0x1c, 10., 2., 0),
        (false, 0x1c, 10., 2.01, 0),
        (false, 0, 10., 0., 0),
        (false, 0x1c, -10., 0., 0),
        (true, 0x1c, 10., 4., MAPPER_R | MAPPER_ZR),
        (true, 0x1c, 10., 4.01, 0),
        (true, 0, -10., 3., MAPPER_B | MAPPER_ZR),
        (true, 0, -10., 3.01, 0),
    ] {
        let mut o = OutOfShield::new();
        let c = own(
            FIXTURE_KIND,
            if shield {
                kirby_assist_core::fighters::native_states::GUARD
            } else {
                3
            },
            0.,
        );
        let out = o.sample_automatic_configured(
            true,
            c,
            lc(c),
            targets(status, x, y),
            None,
            shield,
            22.,
            Some(8.),
            settings(FIXTURE_KIND),
            config(&g, &s, &b),
        );
        assert_eq!(
            out.requested, expected,
            "shield {shield} enemy {status} x {x} y {y}"
        );
    }
}

fn dodged() -> SpotDodge {
    let mut d = SpotDodge::default();
    let c = DodgeContext {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion: 1,
        frame: 0.,
        rate: 1.,
        stopped: false,
        can_spot_dodge: true,
        position: [0.; 2],
        velocity: [0.; 2],
    };
    let mut ts = [None; 8];
    ts[0] = Some(GrabTarget {
        id: 2,
        status: kirby_assist_core::fighters::native_states::CATCH,
        motion: 2,
        frame: 2.,
        rate: 1.,
        position: [10., 0.],
        velocity: [0.; 2],
        facing: -1.,
        forecast: kirby_assist_core::assistance::spot_dodge::GrabForecast::Contact(4.),
        first: 6,
        last: 7,
    });
    assert_eq!(d.sample(true, c, ts).requested, MAPPER_ZR);
    d.mapped_dodge(0, 2);
    assert_eq!(
        d.sample(
            true,
            DodgeContext {
                status: kirby_assist_core::fighters::native_states::ESCAPE,
                ..c
            },
            ts
        )
        .owned,
        0
    );
    d
}
fn follow(frame: f32, x: f32) -> Opponent {
    Opponent {
        status: kirby_assist_core::fighters::native_states::CATCH,
        ..support::timed_opponent(frame, [x, 0.])
    }
}
#[test]
fn grab_dodged_recipe_uses_its_own_actions_and_range_after_native_confirmation() {
    let s = recipe("auto_grab_dodged", 7., 2., "input:a:0:0:2");
    let mut too_far = dodged();
    assert_eq!(
        too_far
            .punish_automatic(
                true,
                Some(&s),
                settings(FIXTURE_KIND),
                lc(own(FIXTURE_KIND, 0, 0.)),
                Some(follow(0., 10.))
            )
            .owned,
        0
    );
    let mut d = dodged();
    let c = lc(own(FIXTURE_KIND, 0, 0.));
    let out = d.punish_automatic(true, Some(&s), settings(FIXTURE_KIND), c, Some(follow(0., 5.)));
    assert_eq!(out.requested, MAPPER_A);
    assert!(d.punish_committed());
    assert!(!d.direct_up_b());
    assert_eq!(
        d.punish_automatic(false, Some(&s), settings(FIXTURE_KIND), c, Some(follow(0., 5.)))
            .owned,
        0
    );
    assert!(!d.punish_committed());
}

#[test]
fn configured_grab_dodge_grab_keeps_a_zero_input_receipt_until_native_catch() {
    let s = recipe("auto_grab_dodged", 20., 12., "input:r:0:0:1,up_special:4");
    let mut d = dodged();
    let c = lc(own(FIXTURE_KIND, 0, 0.));
    assert_eq!(
        d.punish_automatic(true, Some(&s), settings(FIXTURE_KIND), c, Some(follow(0., 10.)))
            .requested,
        MAPPER_R
    );
    d.mapped_grab(0, 2);
    d.delivery_tick(0);
    assert_eq!(
        d.punish_automatic(
            true,
            Some(&s),
            settings(FIXTURE_KIND),
            lc(own(FIXTURE_KIND, 0, 1.)),
            Some(follow(1., 10.))
        )
        .owned,
        0
    );
    assert!(d.grab_delivery_pending());
    assert!(d.punish_committed());
    assert_eq!(
        d.punish_automatic(
            true,
            Some(&s),
            settings(FIXTURE_KIND),
            lc(own(FIXTURE_KIND, kirby_assist_core::fighters::native_states::CATCH, 2.)),
            Some(follow(2., 10.))
        )
        .owned,
        0
    );
    assert!(!d.grab_delivery_pending());
    assert!(!d.punish_committed());
}

#[test]
fn native_grab_profiles_validate_with_optional_authored_responses() {
    let profiles = FighterProfiles::default();
    for (actions, event) in [("input:r:0:0:4", "auto_shield_grab"), ("up_special:4", "auto_shield_backup")] {
        let source = format!("[{}.auto_react.optional]\nstart_delay=0\nreaction={event}:20:12\nactions={actions}\n", support::FIXTURE_NAME);
        let catalog = Catalog::parse(&source).unwrap();
        catalog.validate(&profiles).unwrap();
        let library = kirby_assist_core::sequence_config::SequenceLibrary::from_catalog(catalog);
        for profile in profiles.all_profiles() {
            let entries = library.for_fighter(profile.fighter_kind);
            assert_eq!(entries.len(), usize::from(profile.fighter_kind == support::FIXTURE_KIND));
        }
    }
}

#[test]
fn editing_backup_drift_keeps_native_startup_handoff_and_uses_the_new_duration_and_strength() {
    let b = recipe(
        "auto_shield_backup",
        20.,
        24.,
        "up_special:3,drift:opponent:0.5:5",
    );
    let cfg = AutomaticConfig {
        backup: Some(&b),
        ..Default::default()
    };
    let mut o = OutOfShield::new();
    let c = own(FIXTURE_KIND, kirby_assist_core::fighters::native_states::GUARD, 0.);
    assert_eq!(
        sample_shield(&mut o, cfg, c, targets(0, -10., 0.), Some(opponent(0, -10., 0., 0.)), Some(12.), settings(FIXTURE_KIND))
        .requested,
        MAPPER_B | MAPPER_ZR
    );
    o.mapped_up_special(0, 2);
    for frame in 1..6 {
        let c = Context {
            status: kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
            frame: frame as f32,
            ..c
        };
        let x = if frame % 2 == 0 { 10. } else { -10. };
        let out = sample_shield(&mut o, cfg, c, targets(0, x, 0.), Some(opponent(0, x, 0., frame as f32)), Some(12.), settings(FIXTURE_KIND));
        assert_eq!(out.requested, 0, "native startup releases B immediately");
        assert_eq!(out.stick, Some([x.signum() * 0.5, 0.]), "frame {frame}");
    }
    let mut owned = u32::MAX;
    for frame in 6..=12 {
        let c = Context {
            status: kirby_assist_core::fighters::native_states::status::SPECIAL_HI,
            frame: frame as f32,
            ..c
        };
        let out = sample_shield(&mut o, cfg, c, targets(0, 10., 0.), Some(opponent(0, 10., 0., frame as f32)), Some(12.), settings(FIXTURE_KIND));
        if frame == 6 {
            assert_eq!(
                out.stick,
                Some([0., 0.]),
                "configured drift ends after five frames"
            );
        }
        owned = out.owned;
        if owned == 0 {
            break;
        }
    }
    assert_eq!(owned, 0);
}

#[test]
fn shield_backup_timeout_releases_control_before_the_authored_drift_ends() {
    use kirby_assist_core::fighters::native_states::status;
    for timeout in [8, 30] {
        let actions = format!("up_special:4,drift:opponent:1:{}", timeout + 10);
        let mut backup = recipe("auto_shield_backup", 20., 24., &actions);
        backup.timeout = timeout;
        let cfg = AutomaticConfig {
            backup: Some(&backup),
            ..Default::default()
        };
        let mut shield = OutOfShield::new();
        // The timeout is inclusive. The next sample releases the stick, then ownership ends.
        for frame in 0..=timeout + 2 {
            let state = if frame == 0 { status::GUARD } else { status::SPECIAL_HI };
            let c = own(FIXTURE_KIND, state, frame as f32);
            let out = sample_shield(
                &mut shield, cfg, c, targets(0, -10., 0.),
                Some(opponent(0, -10., 0., frame as f32)), Some(12.), settings(FIXTURE_KIND),
            );
            assert_eq!(out.owned != 0, frame <= timeout + 1, "frame {frame}, timeout {timeout}");
            if frame == timeout + 1 {
                assert_eq!(out.stick, Some([0.; 2]));
            }
            if frame == 0 {
                shield.mapped_up_special(0, 2);
            }
        }
    }
}

#[test]
fn confirmed_dodge_followup_keeps_ownership_through_recovery_and_ignores_manual_churn() {
    use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner, winning_output};
    let s = recipe("auto_grab_dodged", 20., 12., "input:a:0:0:2");
    let mut d = dodged();
    let mut owners = ActionOwnership::new();
    owners.observe_manual(0, [0.; 4]);
    owners.select(true, &[Intent::input_sequence(Owner::GrabDodge, 1)]);
    assert!(!owners.handoff(Owner::AutoReact, Owner::OptionRead));
    assert!(owners.handoff(Owner::GrabDodge, Owner::OptionRead));
    // Manual input churn alone is not a competing held mode.
    for frame in 0..8 {
        owners.observe_manual(
            if frame % 2 == 0 { MAPPER_A } else { MAPPER_R },
            [1., -1., 1., -1.],
        );
        let mut c = lc(own(
            FIXTURE_KIND,
            kirby_assist_core::fighters::native_states::ESCAPE,
            frame as f32,
        ));
        c.can_act = false;
        c.manual_input_epoch = owners.physical_inputs().epoch();
        let out = d.punish_automatic(
            true,
            Some(&s),
            settings(FIXTURE_KIND),
            c,
            Some(follow(frame as f32, 5.)),
        );
        assert_eq!(out.owned, 0);
        assert!(d.punish_pending());
        let winner = owners.select(
            true,
            &[
                Intent::committed(Owner::OptionRead, out.owned != 0 || d.punish_pending()),
                Intent::input_sequence(Owner::Ledge, 1),
            ],
        );
        assert_eq!(winner, Some(Owner::OptionRead));
        let packet = winning_output(winner, false, out);
        assert_eq!(packet.stick, Some([0.; 2]));
        assert_eq!(packet.requested, 0);
        assert!(!owners.policy_shield_held());
    }
    let out = d.punish_automatic(
        true,
        Some(&s),
        settings(FIXTURE_KIND),
        lc(own(FIXTURE_KIND, 0, 8.)),
        Some(follow(8., 5.)),
    );
    assert_eq!(
        out.requested, MAPPER_A,
        "the configured punish starts on native readiness"
    );
    assert!(d.punish_committed());
    d.punish_automatic(
        false,
        Some(&s),
        settings(FIXTURE_KIND),
        lc(own(FIXTURE_KIND, 0, 9.)),
        Some(follow(9., 5.)),
    );
    assert!(!d.punish_pending());
    owners.release(Owner::OptionRead);
    assert!(owners.allows(Owner::Ledge));
}
#[test]
fn configured_shield_recipes_cannot_enable_unshielded_native_automatic_inputs() {
    for actions in [
        "input:r:0.75:0.5:2",
        "input:a:0:0:2",
        "wait:10,input:r:0:0:4",
    ] {
        let authored = recipe("auto_shield_grab", 35., 24., actions);
        assert_eq!(authored.reaction.trigger, Trigger::AutoShieldGrab);
        for status in [0, 3, 4] {
            let mut tool = OutOfShield::new();
            let c = own(FIXTURE_KIND, status, 0.);
            let out = tool.sample_automatic_configured(
                true,
                c,
                lc(c),
                targets(kirby_assist_core::fighters::native_states::GUARD, 10., 0.),
                None,
                false,
                20.,
                Some(8.),
                settings(FIXTURE_KIND),
                AutomaticConfig {
                    shield_grab: Some(&authored),
                    backup: None,
                },
            );
            assert_eq!(out, Default::default());
            assert!(!tool.configured_committed());
            assert!(tool.target().is_none());
        }
    }
}

#[test]
fn shield_release_allows_known_immediate_punish_but_not_unknown_or_late_contact() {
    use kirby_assist_core::fighters::native_states::status;
    let kind = FIXTURE_KIND;
    let sequence = recipe("auto_shield_grab", 20., 24., "input:r:0:0:4");
    for (startup, deadline, ready, expected) in [
        (Some(6.), Some(7.), true, MAPPER_R),
        (Some(6.), Some(6.), true, 0),
        (None, Some(7.), true, 0),
        (Some(6.), None, true, 0),
        (Some(6.), Some(7.), false, 0),
    ] {
        let mut tool = OutOfShield::new();
        let mut c = own(kind, status::GUARD_DAMAGE, 0.);
        let config = AutomaticConfig { shield_grab: Some(&sequence), backup: None };
        sample_shield(&mut tool, config, c, [None; 8], None, startup, settings(kind));
        c.status = status::GUARD;
        c.frame = 1.;
        c.can_grab = ready;
        let mut enemy = opponent(status::ATTACK, 8., 0., 1.);
        enemy.actionable_in = deadline;
        enemy.vulnerable_in = Some(0.);
        let out = sample_shield(&mut tool, config, c, [None; 8], Some(enemy), startup, settings(kind));
        let guard = if deadline.is_none() || expected != 0 { MAPPER_ZR } else { 0 };
        assert_eq!(out.requested & (MAPPER_ZR | MAPPER_R | MAPPER_B), expected | guard,
            "startup {startup:?}, deadline {deadline:?}, ready {ready}");
    }
}

#[test]
fn missing_guard_clocks_release_when_native_shieldstun_ends() {
    use kirby_assist_core::fighters::native_states::status;
    let kind = FIXTURE_KIND;
    let mut tool = OutOfShield::new();
    let mut c = own(kind, status::GUARD_DAMAGE, 0.);
    c.motion = kirby_assist_core::shared::timing::NO_MOTION_KIND;
    let config = AutomaticConfig::default();
    sample_shield(&mut tool, config, c, [None; 8], None, Some(6.), settings(kind));
    c.status = status::GUARD;
    for poll in 1..=24 {
        let out = sample_shield(&mut tool, config, c, [None; 8], None, Some(6.), settings(kind));
        assert_eq!(out.requested & MAPPER_ZR, 0, "poll {poll}");
    }
}

#[test]
fn shield_release_direct_up_b_uses_catalog_contact_and_never_retimes_delayed_recipe() {
    use kirby_assist_core::fighters::native_states::status;
    let mut checked = 0;
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        let Some(data) = profile.fighter_data() else { continue };
        let Some(startup) = data.move_for_motion(kirby_assist_core::shared::timing::motion_hash("special_hi"))
            .and_then(|m| m.active.iter().map(|span| f32::from(span.first)).min_by(f32::total_cmp))
            .or_else(|| match data.stat("outofshield.fastestmoves") {
                Some("Up B" | "UpB") => data.numeric_stat("outofshield.1"),
                _ => None,
            }) else { continue };
        checked += 1;
        for (delay, deadline, ready, expected) in [
            (0, startup + 1., true, MAPPER_B),
            (0, startup, true, 0),
            (0, startup + 1., false, 0),
            (1, startup + 1., true, 0),
        ] {
            let mut sequence = recipe("auto_shield_backup", 20., 24., "up_special:4");
            sequence.start_delay = delay;
            let config = AutomaticConfig { shield_grab: None, backup: Some(&sequence) };
            let mut tool = OutOfShield::new();
            let mut c = own(kind, status::GUARD_DAMAGE, 0.);
            c.can_grab = false;
            sample_shield(&mut tool, config, c, [None; 8], None, None, settings(kind));
            c.status = status::GUARD;
            c.frame = 1.;
            c.can_up_special = ready;
            let mut enemy = opponent(status::ATTACK, -8., 0., 1.);
            enemy.actionable_in = Some(deadline);
            enemy.vulnerable_in = Some(0.);
            let out = sample_shield(&mut tool, config, c, [None; 8], Some(enemy), None, settings(kind));
            assert_eq!(out.requested & (MAPPER_ZR | MAPPER_R | MAPPER_B), if expected == 0 { 0 } else { expected | MAPPER_ZR }, "fighter {kind}, delay {delay}, deadline {deadline}, ready {ready}");
        }
    }
    assert!(checked > 1, "expected multiple independent startup references");
}

#[test]
fn grab_dodge_followup_checks_relative_motion_at_attack_startup() {
    let sequence = recipe("auto_grab_dodged", 7., 2., "down_tilt:1");
    let startup = kirby_assist_core::fighters::fighter_data::named_move(FIXTURE_KIND, "Down Tilt")
        .unwrap().active.iter().map(|span| span.first).min().unwrap() as f32;
    for (distance, player_speed, target_speed, expected) in [
        (5., 0., 1., false), (5., 1., 1., true), (7. + startup * 0.5, 0., -0.5, true),
    ] {
        let mut context = lc(own(FIXTURE_KIND, 0, 0.));
        context.velocity[0] = player_speed;
        let mut enemy = follow(0., distance);
        enemy.velocity[0] = target_speed;
        let output = dodged().punish_automatic(true, Some(&sequence), settings(FIXTURE_KIND), context, Some(enemy));
        assert_eq!(output.requested & MAPPER_A != 0, expected);
    }
}

#[test]
fn grab_dodge_followup_respects_protection_and_the_exclusive_recovery_deadline() {
    let startup = kirby_assist_core::fighters::fighter_data::named_move(FIXTURE_KIND, "Down Tilt")
        .unwrap().active[0].first as f32;
    let mut context = lc(own(FIXTURE_KIND, 0, 0.));
    context.input_delay = 1.5;
    let eta = startup + context.input_delay;
    for (action, vulnerable, deadline, expected) in [
        ("down_tilt:1", eta, eta + 0.1, true),
        ("down_tilt:1", eta + 0.1, eta + 1., false),
        ("down_tilt:1", 0., eta, false),
        ("input:b:1:0:2", 0., 100., false),
    ] {
        let sequence = recipe("auto_grab_dodged", 7., 2., action);
        let target = Opponent { vulnerable_in: Some(vulnerable), actionable_in: Some(deadline), ..follow(0., 5.) };
        let output = dodged().punish_automatic(true, Some(&sequence), settings(FIXTURE_KIND), context, Some(target));
        assert_eq!(output.requested != 0, expected, "{action} {vulnerable} {deadline}");
    }
}

#[test]
fn oos_releases_on_first_clear_snapshot_but_never_during_hitstop() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::assistance::out_of_shield::Runtime;
    let kind = FIXTURE_KIND;
    let mut runtime = Runtime::new();
    let mut c = own(kind, status::GUARD_DAMAGE, 4.);
    c.shield_ready = false;
    c.rate = 0.;
    let enemy = opponent(status::WAIT, 60., 0., 8.);
    let step = |runtime: &mut Runtime, c: Context, stun| {
        let context = GameplayContext { shield_stun_frames: Some(stun), ..lc(c) };
        runtime.evaluate(|tool| tool.sample_automatic_configured(true, c, context, [None; 8],
            Some(enemy), true, 20., Some(6.), settings(kind), AutomaticConfig::default()));
        assert_eq!(runtime.passive_guard(), runtime.output().requested == MAPPER_ZR);
        runtime.output()
    };
    assert_eq!(step(&mut runtime, c, 2).requested, MAPPER_ZR);
    c.stopped = true;
    for _ in 0..20 {
        assert_eq!(step(&mut runtime, c, 1).requested, MAPPER_ZR);
    }
    c.stopped = false;
    // Zero stun can precede a status change, even without an available punish.
    assert_eq!(step(&mut runtime, c, 0).owned, 0);
    assert_eq!(runtime.output().owned, 0);
    c.status = status::GUARD;
    c.threatened = true;
    assert_eq!(step(&mut runtime, c, 0).requested, MAPPER_ZR);
    c.grounded = false;
    assert_eq!(step(&mut runtime, c, 0).owned, 0);
}

#[test]
fn dodge_punish_requires_mapped_catch_and_cannot_leak_a_later_special() {
    use kirby_assist_core::assistance::spot_dodge::Runtime;
    use kirby_assist_core::shared::native_input::{MAPPED_CATCH, MAPPED_GUARD};
    let sequence = recipe("auto_grab_dodged", 20., 12., "input:r:0:0:1,up_special:4");
    for buttons in [0, MAPPED_GUARD, MAPPED_CATCH | MAPPED_GUARD] {
        let mut runtime = Runtime::new();
        runtime.evaluate(|d| {
            *d = dodged();
            d.punish_automatic(true, Some(&sequence), settings(FIXTURE_KIND), lc(own(FIXTURE_KIND, 0, 0.)), Some(follow(0., 10.)))
        });
        assert_eq!(runtime.output().requested, MAPPER_R);
        runtime.acknowledge_dodge(0, false, Some((0, 2, buttons)), None);
        let delivered = buttons & MAPPED_CATCH != 0;
        assert_eq!(runtime.policy().unwrap().grab_delivery_pending(), delivered);
        assert_eq!(runtime.policy().unwrap().punish_committed(), delivered);
        runtime.evaluate(|d| d.punish_automatic(true, Some(&sequence), settings(FIXTURE_KIND),
            lc(own(FIXTURE_KIND, 0, 1.)), Some(follow(1., 10.))));
        assert_eq!(runtime.output().requested, 0);
    }
}
