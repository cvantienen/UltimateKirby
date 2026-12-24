use crate::support::FIXTURE_KIND;
use kirby_assist_core::live_input::LiveConfig;
use kirby_assist_core::fighters::fighter_tuning::*;
use kirby_assist_core::assistance::autopilot_guard;
use kirby_assist_core::sequence_config::{Catalog, persist};
use kirby_assist_core::assistance::survival::tech_prediction;
use kirby_assist_core::assistance::survival::tech_prediction::Body;

#[test]
fn removed_roll_settings_are_rejected() {
    for key in ["punish_down_reach", "punish_forward_reach", "punish_height", "roll_smash_height", "roll_smash_watch", "roll_grab_height", "roll_grab_watch"] {
        assert!(Catalog::parse(&format!("[kirby.settings]\n{key}=1\n")).is_err(), "{key}");
    }
}
#[test]
fn grab_lookahead_round_trips_independently_of_shield_forecast() {
    let mut tuning = Tuning::default();
    tuning.set("grab_dodge_lookahead", "3.5").unwrap();
    assert_eq!(tuning.defense_envelope(FIXTURE_KIND).forecast, 5.);
    tuning.0[SHIELD_FORECAST] = Some(8.);
    let saved = persist::update_tuning("", FIXTURE_KIND, tuning).unwrap();
    let loaded = Catalog::parse(&saved).unwrap().tuning[&FIXTURE_KIND];
    assert_eq!(loaded.0[GRAB_DODGE_LOOKAHEAD], Some(3.5));
    assert_eq!(loaded.defense_envelope(FIXTURE_KIND).forecast, 8.);
}
#[test]
fn explicit_tech_offsets_apply_to_curved_and_linear_probes_without_more_rays() {
    let reference = Body {
        half_width: 2.5,
        floor_origin: 1.,
        wall: [1., 3.5, 7.],
        ceiling_padding: 1.,
        floor_padding: 1.5,
        ceiling_origin: 5.,
    };
    let mut body = Body { half_width: 10., floor_origin: 3., ..reference };
    body.wall[2] = 20.;
    let rays = tech_prediction::tech_probes_with_body(0., 0., 1., -1., 3., body);
    assert_eq!(rays[0].unwrap().origin, [-10., 3.]);
    assert_eq!(rays[5].unwrap().origin, [0., 20.]);
    assert_eq!(
        rays.iter().flatten().count(),
        tech_prediction::tech_probes_with_body(0., 0., 1., -1., 3., reference)
            .iter()
            .flatten()
            .count()
    );
    let mut configured = Vec::new();
    let mut baseline = Vec::new();
    assert!(tech_prediction::first_contact_with_body(
        0.,
        0.,
        0.,
        -1.,
        3.,
        -0.1,
        body,
        |r| {
            configured.push(r);
            false
        }
    )
    .is_none());
    tech_prediction::first_contact_with_body(0., 0., 0., -1., 3., -0.1, reference, |r| {
        baseline.push(r);
        false
    });
    assert_eq!(configured.len(), baseline.len());
    assert_eq!(configured[0].origin, [-10., 3.]);
}
#[test]
fn saved_values_round_trip_per_fighter_and_leave_recipe_inputs_unchanged() {
    let mut t = Tuning::default();
    let base = crate::support::fixture_settings();
    let defaults = Tuning::values(base);
    for (i, key) in KEYS.iter().enumerate() {
        let text = if Tuning::is_bool(i) {
            (defaults[i] == 1.).to_string()
        } else {
            defaults[i].to_string()
        };
        if matches!(i, TRIP_FOLLOWUP | FAIR_FOLLOWUP) {
            let source = format!("[kirby.settings]\n{key}={text}");
            let parsed = Catalog::parse_toml(&source).unwrap();
            assert_eq!(parsed.tuning[&6].0[i], Some(defaults[i]));
            assert!(Catalog::parse_toml(&source.replace("kirby", crate::support::FIXTURE_NAME)).is_err());
            continue;
        }
        t.set(key, &text).unwrap();
        let parsed = Catalog::parse(&format!("[{}.settings]\n{key}={text}", crate::support::FIXTURE_NAME)).unwrap();
        assert_eq!(parsed.tuning[&FIXTURE_KIND].0[i], t.0[i], "{key}");
    }
    let source = &format!("[{}.roll.grab]\nstart_delay=0\nactions=grab:4\n", crate::support::FIXTURE_NAME);
    let updated = persist::update_tuning(source, FIXTURE_KIND, t).unwrap();
    assert!(updated.starts_with(source));
    let c = Catalog::parse(&updated).unwrap();
    let expected = t;
    assert_eq!(c.tuning[&FIXTURE_KIND], expected);
    assert!(!c.tuning.contains_key(&6));
}
#[test]
fn zero_shield_tail_still_shields_an_actual_threat() {
    let mut hold = autopilot_guard::GuardHold::default();
    let c = autopilot_guard::GuardClock {
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        motion: 1,
        frame: 1.,
        rate: 1.,
        stopped: false,
    };
    assert!(hold.sample_with_duration(true, true, c, 0.));
    assert!(!hold.sample_with_duration(true, false, c, 0.));
    assert!(!KEYS.contains(&"shield_scan_x"));
    assert!(Tuning::visible(FIXTURE_KIND, SHIELD_FORECAST));
}

#[test]
fn idle_crouch_is_opt_in_for_every_fighter_and_followups_are_kirby_only() {
    use kirby_assist_core::fighters::{fighter_kinds::KIRBY, fighter_profiles::FighterProfiles};
    use kirby_assist_core::settings_menu::{MenuRow, MenuSelection};
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        let mut menu = MenuSelection::new(&profile.menu_options);
        menu.y_fighter_kind = kind;
        menu.show_modes();
        assert!(menu.row_visible(MenuRow::IdleCrouch), "kind {kind}");
        assert_eq!(menu.mode_enabled(MenuRow::IdleCrouch), Some(false));
        assert_eq!(menu.row_visible(MenuRow::ComboAssist), kind == KIRBY);
        for index in [TRIP_FOLLOWUP, FAIR_FOLLOWUP] {
            assert_eq!(Tuning::visible(kind, index), kind == KIRBY);
        }
    }
}

#[test]
fn filtered_settings_navigation_and_focus_match_the_visible_rows() {
    use kirby_assist_core::fighters::fighter_profiles::presets::MenuPresets;
    use kirby_assist_core::settings_menu::{MenuRow, MenuSelection};
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    m.y_fighter_kind = FIXTURE_KIND;
    m.menu_hidden = false;
    m.set_training_category(3);
    assert_eq!(m.row, MenuRow::FighterSettings);
    m.tuning_values = Tuning::values(crate::support::fixture_settings());
    let shield_section = MenuSelection::tuning_section_index(SHIELD_FORECAST);
    m.tuning_row = COUNT + shield_section;
    m.input(kirby_assist_core::shared::native_input::MAPPER_L, &p);
    m.input(kirby_assist_core::shared::native_input::MAPPER_L
        | kirby_assist_core::settings_menu::MENU_STICK_CLICK, &p);
    m.input(kirby_assist_core::shared::native_input::MAPPER_L, &p);
    assert!(m.tuning_section_expanded(shield_section));
    m.tuning_row = SHIELD_FORECAST;
    let panel = m.recipe_panel(&p);
    assert!(
        panel.body[panel.focus.unwrap()].contains(LABELS[SHIELD_FORECAST]),
        "{:?} / {:?}",
        panel.body,
        panel.focus
    );
    m.tuning_row = usize::MAX;
    let panel = m.recipe_panel(&p);
    assert!(
        panel.focus.unwrap() < panel.body.len(),
        "retired/invalid focus cannot address past the visible rows"
    );
    m.tuning_row = usize::MAX;
    m.input(kirby_assist_core::shared::native_input::MAPPER_L, &p);
    assert!(m.tuning_rows().any(|row| row == m.tuning_row));
}

#[test]
fn every_supported_fighter_uses_its_own_reference_grab_defaults() {
    use kirby_assist_core::fighters::fighter_data;
    use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
    let profiles = FighterProfiles::default();
    for reference in fighter_data::all() {
        let Some(profile) = profiles.profile(reference.kind) else {
            continue;
        };
        for status in [
            kirby_assist_core::fighters::native_states::CATCH,
            kirby_assist_core::fighters::native_states::CATCH_DASH,
            kirby_assist_core::fighters::native_states::CATCH_TURN,
        ] {
            let Some(g) = fighter_data::ordinary_grab(reference.kind, status) else {
                continue;
            };
            let actual = profile.grab.grab;
            match status {
                0x37 => {
                    assert_eq!(actual.standing_startup, g.first);
                    assert_eq!(actual.standing_range, g.reach.unwrap_or(0.0));
                    assert_eq!(actual.standing_active_frames, g.last - g.first + 1);
                }
                0x39 => assert_eq!(actual.dash_startup, g.first),
                _ => assert_eq!(actual.pivot_startup, g.first),
            }
        }
        if let Some(frame) = reference
            .stat("outofshield.grabpostshieldstun")
            .and_then(|s| s.parse::<u8>().ok())
            .filter(|f| (1..=120).contains(f))
        {
            assert_eq!(profile.grab.grab.shield_startup, frame);
        }
    }
    assert_eq!(profiles.profile(1).unwrap().grab.grab.standing_range, 19.5);
}

#[test]
fn spacing_attack_defaults_are_shared_across_registered_fighters() {
    use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
    let shared = Tuning::default().auto_spacing(FIXTURE_KIND);
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
        let spacing = Tuning::default().auto_spacing(kind);
        assert_eq!((spacing.poke, spacing.aerial), (shared.poke, shared.aerial), "kind {kind}");
    }
}

#[test]
fn retired_movement_settings_are_rejected() {
    for entry in ["auto_walk=true", "ledge_stand_distance=10", "auto_walk_ledge_percent=35"] {
        assert!(LiveConfig::from_toml_table(&entry.parse().unwrap()).is_err());
    }
    for key in ["stand_distance", "auto_walk_default", "auto_walk_ledge_percent"] {
        assert!(Tuning::default().set(key, "1").is_err());
    }
}
