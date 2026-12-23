//! A missing fighter/event recipe is inert. Only ordinary grabs stay generic.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::policies::out_of_shield::AutomaticConfig;
use kirby_assist_core::policies::out_of_shield::Context;
use kirby_assist_core::policies::out_of_shield::OutOfShield;
use kirby_assist_core::policies::reaction_rules::AutomaticEvent;
use kirby_assist_core::policies::reaction_rules::Engine;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::settings_menu::MenuSelection;
fn own(kind: i32, status: i32) -> Context {
    Context {
        object: 1,
        kind,
        status,
        motion: 1,
        frame: 0.,
        rate: 1.,
        grounded: true,
        stopped: false,
        position: [0.; 2],
        facing: 1.,
        shield_ready: true,
        can_grab: true,
        can_jump: true,
        can_up_special: true,
        threatened: false,
    }
}
fn lc(c: Context) -> GameplayContext {
    GameplayContext {
        held: true,
        gameplay: true,
        can_act: true,
        status: c.status,
        motion_kind: 1,
        motion_frame: c.frame,
        motion_rate: 1.,
        position: c.position,
        facing: 1.,
        safe_ground: [true; 2],
        ..Default::default()
    }
}
fn target(status: i32, x: f32) -> [Option<Target>; 8] {
    let mut t = [None; 8];
    t[0] = Some(Target {
        id: 2,
        status,
        motion: 2,
        frame: 0.,
        rate: 1.,
        position: [x, 0.],
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        velocity: [0.; 2],
        air_physics: None,
        vulnerable_in: Some(0.),
        actionable_in: Some(120.),
    });
    t
}
fn settings(kind: i32) -> AssistSettings {
    AssistSettings {
        fighter_kind: kind,
        ..Default::default()
    }
}
#[test]
fn bundled_fighters_punish_escapes_and_answer_guard_proximity_on_both_sides() {
    use kirby_assist_core::fighters::{fighter_data, native_states::status};
    use kirby_assist_core::policies::out_of_shield::Runtime;
    let profiles = FighterProfiles::default();
    let mut missed = Vec::new();
    for fighter in fighter_data::all() {
        let kind = fighter.kind;
        let profile = profiles.profile(kind).unwrap();
        let path = format!("{}/../../deployment/ultimate/kirby_assist/fighters/{}.toml",
            env!("CARGO_MANIFEST_DIR"), profile.name);
        let catalog = Catalog::parse_toml(&std::fs::read_to_string(&path).expect(&path)).unwrap();
        let mut rules = Resolved::default();
        for (index, entry) in catalog.entries().iter().enumerate() {
            rules.add(kirby_assist_core::policies::reaction_rules::Candidate {
                slot: entry.slot as usize, index, sequence: entry.sequence,
            }).unwrap();
        }
        let config = AutomaticConfig {
            shield_grab: rules.automatic_sequence(AutomaticEvent::ShieldGrab),
            backup: rules.automatic_sequence(AutomaticEvent::ShieldBackup),
        };
        let assist = profile.apply(AssistSettings::default());
        let pose = GameplayContext { can_jump: true, ..lc(own(kind, status::WAIT)) };
        for (event, label) in [(status::ESCAPE_F, "roll"), (status::ESCAPE, "spot dodge"),
            (status::ESCAPE_AIR, "air dodge")] {
            let mut targets = target(event, 4.);
            if event == status::ESCAPE_AIR {
                let enemy = targets[0].as_mut().unwrap();
                enemy.situation = kirby_assist_core::fighters::native_states::situation::AIR;
                enemy.air_physics = kirby_assist_core::shared::observations::gameplay::AirPhysics::new(0.04, 1.5);
                enemy.position[1] = 5.;
            }
            let mut engine = Engine::default();
            let mut output = engine.sample_simple(true, &rules, assist, pose, targets, None);
            if kind == kirby_assist_core::fighters::fighter_kinds::KIRBY {
                // Reset the crouch stick before the smash flick.
                assert_eq!(output.requested, 0);
                assert_eq!(output.stick, Some([0.; 2]));
                targets[0].as_mut().unwrap().frame += 1.;
                let next = GameplayContext { motion_frame: pose.motion_frame + 1., ..pose };
                output = engine.sample_simple(true, &rules, assist, next, targets, None);
                let vertical = if event == status::ESCAPE_AIR { 1. } else { -1. };
                assert_eq!(output.stick, Some([0., vertical]));
                assert_eq!(output.requested, MAPPER_A);
            }
            if output.requested & (MAPPER_A | MAPPER_B) == 0 {
                missed.push((profile.name, label, output.requested));
            }
        }
        for x in [4., -4.] {
            let mut runtime = Runtime::new();
            let c = own(kind, status::GUARD);
            let mut pose = lc(c);
            let mut targets = target(status::WALK, x);
            targets[0].as_mut().unwrap().actionable_in = Some(0.);
            let allowed = runtime.admit_response(true, c.status, c, &mut pose);
            runtime.evaluate(|oos| oos.sample_automatic_configured(allowed, c, pose, targets,
                None, true, 0., Some(f32::from(assist.fighter.grab.shield_startup)), assist, config));
            let buttons = runtime.output().requested;
            if x > 0. && buttons != (MAPPER_R | MAPPER_ZR) {
                missed.push((profile.name, "front grab", buttons));
            } else if x < 0. && (buttons & MAPPER_R != 0 || buttons & (MAPPER_A | MAPPER_B) == 0) {
                missed.push((profile.name, "crossup", buttons));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn generic_templates_never_become_roll_dodge_or_grab_followups_and_fighter_grab_ranges_are_kept() {
    let saved = Catalog::parse(include_str!(
        "fixtures/legacy_sequences.txt"
    ))
    .unwrap();
    let templates_only =
        Catalog::parse("[template.spin]\nstart_delay=0\nactions=up_special:4\n").unwrap();
    for c in [saved, templates_only] {
        let mut profiles = FighterProfiles::default();
        profiles.add_sequence_choices(&c).unwrap();
        for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
            let Some(p) = profiles.profile(kind) else {
                continue;
            };
            let m = MenuSelection::new(&p.menu_options);
            let rules = m.resolve_reactions(&p.menu_options).unwrap();
            for event in AutomaticEvent::ALL {
                let event = event.index();
                let authored = c.entries().iter().find(|entry| {
                    entry.fighter_kind == kind
                        && entry.sequence.reaction.trigger.simple() == Some(event)
                });
                assert_eq!(
                    rules.simple_sequence(event).copied(),
                    authored.map(|entry| entry.sequence),
                    "fighter {kind}, event {event}"
                );
            }
            for (event, status) in [
                (0, kirby_assist_core::fighters::native_states::ESCAPE_F),
                (1, kirby_assist_core::fighters::native_states::ESCAPE),
                (2, 0x22),
            ] {
                if rules.simple_sequence(event).is_none() {
                    assert_eq!(
                        Engine::default()
                            .sample_simple(
                                true,
                                &rules,
                                settings(kind),
                                lc(own(kind, 0)),
                                target(status, 5.),
                                None
                            )
                            .owned,
                        0
                    );
                }
            }
        }
    }
}
#[test]
fn unconfigured_fighters_never_get_up_b_from_generic_grab_backup_even_with_empty_rules() {
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(p) = profiles.profile(kind) else {
            continue;
        };
        let close = kirby_assist_core::fighters::fighter_tuning::Tuning::default()
            .auto_grab_range(kind, p.grab.grab.standing_range);
        for enemy in [
            0,
            kirby_assist_core::fighters::native_states::ESCAPE,
            kirby_assist_core::fighters::native_states::ESCAPE_F,
            kirby_assist_core::fighters::native_states::ESCAPE_AIR,
        ] {
            for x in [-close * 0.5, 0., close + 1.] {
                let mut o = OutOfShield::new();
                let c = own(kind, kirby_assist_core::fighters::native_states::GUARD);
                let out = o.sample_automatic(
                    true,
                    c,
                    lc(c),
                    target(enemy, x),
                    None,
                    true,
                    close,
                    Some(8.),
                );
                assert_eq!(
                    out.requested & MAPPER_B,
                    0,
                    "fighter {kind}, enemy {enemy:#x}, x {x}"
                );
                assert!(!o.shield_up_b_pending());
            }
        }
        let mut o = OutOfShield::new();
        let c = own(kind, kirby_assist_core::fighters::native_states::GUARD);
        let grab = o
            .sample_automatic(
                true,
                c,
                lc(c),
                target(0, close * 0.5),
                None,
                true,
                close,
                Some(8.),
            )
            .requested
            & MAPPER_R;
        if close > 0.0 {
            assert_ne!(grab, 0, "front vulnerable shield grab, fighter {kind}");
        } else {
            assert_eq!(grab, 0, "missing reach disables grab, fighter {kind}");
        }
        let mut o = OutOfShield::new();
        let c = own(kind, 3);
        let grab = o
            .sample_automatic(
                true,
                c,
                lc(c),
                target(kirby_assist_core::fighters::native_states::GUARD, close * 0.5),
                None,
                false,
                close,
                Some(8.),
            )
            .requested
            & MAPPER_R;
        assert_eq!(
            grab, 0,
            "unshielded movement never starts an OOS grab, fighter {kind}"
        );
    }
    assert!(!Resolved::default().has_simple_events());
}
#[test]
fn yoshi_and_lucina_keep_saved_grab_limits_and_only_their_explicit_backup_metadata() {
    let file = Catalog::parse(include_str!(
        "fixtures/legacy_sequences.txt"
    ))
    .unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&file).unwrap();
    for kind in [5, 22] {
        let p = profiles.profile(kind).unwrap();
        let m = MenuSelection::new(&p.menu_options);
        let r = m.resolve_reactions(&p.menu_options).unwrap();
        let config = AutomaticConfig {
            shield_grab: r.automatic_sequence(AutomaticEvent::ShieldGrab),
            backup: r.automatic_sequence(AutomaticEvent::ShieldBackup),
        };
        for event in [AutomaticEvent::ShieldGrab, AutomaticEvent::GrabDodged] {
            let authored = file.entries().iter().find(|entry| {
                entry.fighter_kind == kind && entry.sequence.reaction.trigger == event.trigger()
            });
            assert_eq!(
                r.automatic_sequence(event).copied(),
                authored.map(|entry| entry.sequence)
            );
        }
        // A saved explicit backup remains fighter configuration; global templates
        // must never supply or replace it. Some imported catalogs already contain one.
        let authored = file.entries().iter().find(|e| {
            e.fighter_kind == kind
                && e.sequence.reaction.trigger
                    == kirby_assist_core::policies::reaction_rules::Trigger::AutoShieldBackup
        });
        assert_eq!(config.backup.copied(), authored.map(|e| e.sequence));
        let close = kirby_assist_core::fighters::fighter_tuning::Tuning::default()
            .auto_grab_range(kind, p.grab.grab.standing_range);
        let range = config.limits(close).close;
        for (distance, want_grab) in [(range * 0.5, range > 0.), (range + 0.1, false)] {
            let c = own(kind, kirby_assist_core::fighters::native_states::GUARD);
            let out = OutOfShield::new().sample_automatic_configured(
                true,
                c,
                lc(c),
                target(0, distance),
                None,
                true,
                close,
                Some(8.),
                settings(kind),
                config,
            );
            assert_eq!(
                out.requested & MAPPER_R != 0,
                want_grab,
                "fighter {kind}, distance {distance}"
            );
            assert_eq!(out.requested & MAPPER_B, 0);
        }
    }
}
#[test]
fn deleting_a_configured_backup_stops_its_active_spin_without_another_attack_or_grab() {
    let b=Catalog::parse("[bowser.auto_react.backup]\nstart_delay=0\nreaction=auto_shield_backup:25:24\nactions=up_special:4,drift:opponent:1:69\n").unwrap().entries()[0].sequence;
    let mut o = OutOfShield::new();
    let c = own(15, kirby_assist_core::fighters::native_states::GUARD);
    let ts = target(0, -5.);
    assert_ne!(
        o.sample_automatic_configured(
            true,
            c,
            lc(c),
            ts,
            None,
            true,
            25.,
            Some(8.),
            settings(15),
            AutomaticConfig {
                backup: Some(&b),
                ..Default::default()
            }
        )
        .requested
            & MAPPER_B,
        0
    );
    let c = Context {
        status: kirby_assist_core::fighters::native_states::fighter_status::KOOPA_SPECIAL_HI_G,
        frame: 1.,
        ..c
    };
    let out = o.sample_automatic_configured(
        true,
        c,
        lc(c),
        ts,
        None,
        false,
        25.,
        Some(8.),
        settings(15),
        AutomaticConfig::default(),
    );
    assert_eq!(out.owned, 0);
    assert!(!o.shield_up_b_pending());
}
