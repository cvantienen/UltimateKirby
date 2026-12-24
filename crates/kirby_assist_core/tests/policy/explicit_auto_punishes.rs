//! A missing fighter/event recipe is inert. Only ordinary grabs stay generic.
use crate::support;
use support::fighter_settings as settings;

use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::shared::observations::gameplay::GameplayContext;
use kirby_assist_core::shared::native_input::*;
use kirby_assist_core::assistance::out_of_shield::{AutomaticConfig, Context, OutOfShield};
use kirby_assist_core::assistance::reaction_rules::{AutomaticEvent, Engine, Resolved};
use kirby_assist_core::shared::observations::gameplay::ObservedOpponent as Target;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::settings_menu::MenuSelection;
fn own(kind: i32, status: i32) -> Context {
    Context {
        can_jump: true,
        ..support::shield_context(kind, status, 0.)
    }
}
fn lc(c: Context) -> GameplayContext {
    GameplayContext {
        position: c.position,
        ..support::actionable_context(c.frame, c.status)
    }
}
fn target(status: i32, x: f32) -> [Option<Target>; 8] {
    support::single_target(support::stationary_target(status, [x, 0.], 0.))
}
#[test]
fn every_fighter_uses_shared_escape_and_shield_rules_with_catalogued_timing() {
    use kirby_assist_core::fighters::native_states::status;
    use kirby_assist_core::assistance::out_of_shield::Runtime;
    let profiles = FighterProfiles::default();
    let mut missed = Vec::new();
    for profile in profiles.all_profiles() {
        let kind = profile.fighter_kind;
        let name = profile.name;
        let aerial = [("Neutral Air", "short_hop_neutral_air:4"), ("Up Air", "input:a+x:0:1:4"),
            ("Down Air", "input:a+x:0:-1:4")].into_iter().filter_map(|(motion, input)| {
            let data = kirby_assist_core::fighters::fighter_data::named_move(kind, motion)?;
            Some((data.active.iter().map(|window| window.first).min()?, input))
        }).min_by_key(|&(startup, _)| startup).map(|(_, input)| input).unwrap_or_else(|| panic!("{name}: missing aerial timing fixture"));
        let backup = if kirby_assist_core::fighters::fighter_data::named_move(kind, "Up Smash")
            .is_some_and(|data| !data.active.is_empty()) {
            "opponent_input:a:0:1:1"
        } else {
            "opponent_input:a+x:0:0:1"
        };
        let mut source = String::new();
        for (event, action) in [
            ("auto_roll", aerial), ("auto_spot_dodge", aerial), ("auto_air_dodge", aerial),
            ("auto_shield_grab", "input:r:0:0:4"), ("auto_shield_backup", backup),
        ] {
            source.push_str(&format!("[{name}.auto_react.{event}]\nstart_delay=0\nreaction='{event}:20:24'\nactions='{action}'\n"));
        }
        let catalog = Catalog::parse_fighter_toml(&source, name).unwrap();
        let mut rules = Resolved::default();
        for (index, entry) in catalog.entries().iter().enumerate() {
            rules.add(kirby_assist_core::assistance::reaction_rules::Candidate {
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
            let output = engine.sample_simple(true, &rules, assist, pose, targets, None);
            if output.requested & (MAPPER_A | MAPPER_B) == 0 {
                missed.push((profile.name, label, output.requested));
            }
        }
        for x in [4., -4.] {
            let mut runtime = Runtime::new();
            let c = own(kind, status::GUARD);
            let mut pose = lc(c);
            let targets = target(status::WALK, x);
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
    let saved = support::roster_catalog();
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
        let close = p.grab.grab.standing_range;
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
fn shield_limits_and_backup_are_resolved_only_from_the_current_fighter() {
    for (index, p) in FighterProfiles::default().all_profiles().enumerate() {
        let kind = p.fighter_kind;
        let name = p.name;
        let mut text = format!("[{name}.auto_react.grab]\nstart_delay=0\nreaction='auto_shield_grab:20:24'\nactions='input:r:0:0:4'\n");
        if index % 2 == 0 {
            text.push_str(&format!("[{name}.auto_react.backup]\nstart_delay=0\nreaction='auto_shield_backup:12:24'\nactions='short_hop_neutral_air:4'\n"));
        }
        let file = Catalog::parse_fighter_toml(&text, name).unwrap();
        let mut m = MenuSelection::new(&p.menu_options);
        m.load_saved_recipes(&p.menu_options, &file, kind);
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
                    == kirby_assist_core::assistance::reaction_rules::Trigger::AutoShieldBackup
        });
        assert_eq!(config.backup.copied(), authored.map(|e| e.sequence));
        let close = p.grab.grab.standing_range;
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
    use kirby_assist_core::fighters::fighter_kinds::BOWSER;
    let b = support::auto_recipe("auto_shield_backup", 25., 24., "up_special:4,drift:opponent:1:69");
    let mut o = OutOfShield::new();
    let c = own(BOWSER, kirby_assist_core::fighters::native_states::GUARD);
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
            settings(BOWSER),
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
        settings(BOWSER),
        AutomaticConfig::default(),
    );
    assert_eq!(out.owned, 0);
    assert!(!o.shield_up_b_pending());
}
