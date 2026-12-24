use kirby_assist_core::live_input::LiveConfig;
use kirby_assist_core::config::settings::AssistSettings;
use kirby_assist_core::fighters::fighter_tuning::*;
use kirby_assist_core::assistance::{autopilot_guard, spot_dodge};
use kirby_assist_core::assistance::autopilot_guard::Hitbox;
use kirby_assist_core::assistance::spot_dodge::{Context, Target};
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
fn defaults_preserve_geometry_and_per_fighter_references() {
    let t = Tuning::default();
    let body = t.tech_body();
    let rays = tech_prediction::tech_probes_with_body(0., 0., 1., -1., 3., body);
    let old = tech_prediction::tech_probes(0., 0., 1., -1., 3.);
    for (a, b) in rays.iter().zip(old) {
        assert_eq!(a.is_some(), b.is_some());
        if let (Some(a), Some(b)) = (a, b) {
            assert_eq!(a.origin, b.origin);
            assert_eq!(a.delta, b.delta);
            assert_eq!(a.passable, b.passable);
        }
    }
    assert_eq!(rays[0].unwrap().origin, [-2.5, 1.]);
    assert_eq!(rays[4].unwrap().origin, [0., 3.5]);
    let e = t.defense_envelope(6);
    assert_eq!(
        [
            e.warning_x,
            e.warning_y,
            e.half_width,
            e.height,
            e.half_depth,
            e.forecast,
            e.recovery_depth,
        ],
        [24., 28., 6., 18., 6., 5., 96.]
    );
}
#[test]
fn shared_body_changes_contact_without_modifying_hitboxes() {
    let mut t = Tuning::default();
    t.set("shield_body_half_width", "10").unwrap();
    let hit = Hitbox {
        start: [8., 5., 0.],
        end: [8., 5., 0.],
        radius: 1.,
        velocity: [0.; 2],
    };
    assert!(!autopilot_guard::active_hitbox_threat(
        [0.; 3], [0.; 2], hit
    ));
    assert!(autopilot_guard::active_hitbox_threat_with(
        [0.; 3],
        [0.; 2],
        hit,
        t.defense_envelope(6)
    ));
    assert!(autopilot_guard::approaching_active_attack(
        [0.; 2],
        [0.; 2],
        [20., 0.],
        [0.; 2]
    ));
    assert!(autopilot_guard::approaching_active_attack_with(
        [0.; 2],
        [0.; 2],
        [20., 0.],
        [0.; 2],
        t.defense_envelope(6)
    ));
    assert_eq!(hit.radius, 1.);
    assert_eq!(hit.start, [8., 5., 0.]);
}
#[test]
fn configured_tech_offsets_apply_to_curved_and_linear_probes_without_more_rays() {
    let mut t = Tuning::default();
    t.set("tech_half_width", "10").unwrap();
    t.set("tech_floor_origin", "3").unwrap();
    t.set("tech_wall_high", "20").unwrap();
    let rays = tech_prediction::tech_probes_with_body(0., 0., 1., -1., 3., t.tech_body());
    assert_eq!(rays[0].unwrap().origin, [-10., 3.]);
    assert_eq!(rays[5].unwrap().origin, [0., 20.]);
    assert_eq!(
        rays.iter().flatten().count(),
        tech_prediction::tech_probes(0., 0., 1., -1., 3.)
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
        t.tech_body(),
        |r| {
            configured.push(r);
            false
        }
    )
    .is_none());
    tech_prediction::first_contact_with_body(0., 0., 0., -1., 3., -0.1, Body::default(), |r| {
        baseline.push(r);
        false
    });
    assert_eq!(configured.len(), baseline.len());
    assert_eq!(configured[0].origin, [-10., 3.]);
}
fn own() -> Context {
    Context {
        object: 1,
        status: kirby_assist_core::fighters::native_states::status::WAIT,
        situation: kirby_assist_core::fighters::native_states::situation::GROUND,
        motion: 1,
        frame: 1.,
        rate: 1.,
        stopped: false,
        can_spot_dodge: true,
        position: [0.; 2],
        velocity: [0.; 2],
    }
}
fn enemy() -> Target {
    Target {
        id: 2,
        status: kirby_assist_core::fighters::native_states::CATCH,
        motion: 2,
        frame: 1.,
        rate: 1.,
        position: [9., 0.],
        velocity: [0.; 2],
        facing: -1.,
        forecast: Default::default(),
        first: 1,
        last: 8,
        reach: 6.,
    }
}
#[test]
fn grab_padding_and_height_are_independent_of_the_attackers_reach() {
    let c = own();
    let mut e = enemy();
    assert!(spot_dodge::contact(c, e).is_none());
    assert!(spot_dodge::contact_with_shape(c, e, 6., 4., 8.).is_some());
    e.position[1] = 10.;
    assert!(spot_dodge::contact_with_shape(c, e, 6., 4., 8.).is_none());
    // At the rounded reach corner, (3 / 4)^2 + (10 / 12)^2 exceeds one.
    assert!(spot_dodge::contact_with_shape(c, e, 6., 4., 12.).is_none());
    assert!(spot_dodge::contact_with_shape(c, e, 6., 4., 16.).is_some());
    assert_eq!(e.reach, 6.);
}
#[test]
fn native_scale_adjusts_only_fighter_local_geometry_and_preserves_saved_values() {
    let mut tuning = Tuning::default();
    tuning.set("auto_spacing_engagement_range", "16").unwrap();
    tuning.set("auto_spacing_engagement_height", "8").unwrap();
    tuning.set("auto_spacing_poke", "2").unwrap();
    tuning.set("auto_spacing_aerial", "1").unwrap();
    tuning.set("grab_dodge_padding", "4").unwrap();
    tuning.set("grab_dodge_height", "10").unwrap();
    let saved = tuning;
    for scale in [0.5, 1., 1.5, 2.] {
        let config = tuning.live_spacing(6, scale).unwrap();
        assert_eq!(config.engagement_range, 16. * scale);
        assert_eq!(config.engagement_height, 8. * scale);
        assert_eq!((config.poke, config.aerial), (2, 1));
        let [padding, height] = tuning.grab_dodge_body(scale).unwrap();
        assert_eq!([padding, height], [4. * scale, 10. * scale]);
        assert_eq!(spot_dodge::contact_with_shape(own(), enemy(), 6., padding, height).is_some(),
            scale >= 1.);
    }
    for scale in [0., -1., f32::NAN, f32::INFINITY, 10.1] {
        assert!(tuning.live_spacing(6, scale).is_none());
        assert!(tuning.grab_dodge_body(scale).is_none());
    }
    assert_eq!(tuning, saved);
    tuning.0[AUTO_SPACING_ENGAGEMENT_RANGE] = Some(0.);
    assert_eq!(tuning.live_spacing(6, 2.).unwrap().engagement_range, 0.);
}

#[test]
fn saved_values_round_trip_per_fighter_and_leave_recipe_inputs_unchanged() {
    let mut t = Tuning::default();
    let base = AssistSettings {
        fighter_kind: kirby_assist_core::fighters::fighter_kinds::YOSHI,
        ..Default::default()
    };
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
            assert!(Catalog::parse_toml(&source.replace("kirby", "yoshi")).is_err());
            continue;
        }
        t.set(key, &text).unwrap();
        let parsed = Catalog::parse(&format!("[yoshi.settings]\n{key}={text}")).unwrap();
        assert_eq!(parsed.tuning[&5].0[i], t.0[i], "{key}");
    }
    let source = "[yoshi.roll.grab]\nstart_delay=0\nactions=grab:4\n";
    let updated = persist::update_tuning(source, 5, t).unwrap();
    assert!(updated.starts_with(source));
    let c = Catalog::parse(&updated).unwrap();
    let expected = t;
    assert_eq!(c.tuning[&5], expected);
    assert!(!c.tuning.contains_key(&6));
    let mut custom = Tuning::default();
    custom.set("grab_range", "30").unwrap();
    assert_eq!(
        custom.apply(base).sequence_overrides,
        base.sequence_overrides
    );
}
#[test]
fn zero_shield_tail_still_shields_an_actual_threat_and_specialist_rows_are_filtered() {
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
    assert!(Tuning::visible(6, CROUCH_RANGE));
    assert!(!Tuning::visible(15, CROUCH_RANGE));
    assert!(!KEYS.contains(&"shield_scan_x"));
    assert!(Tuning::visible(15, SHIELD_FORECAST));
    for key in ["shield_body_half_width", "tech_floor_origin"] {
        assert!(Tuning::default().set(key, "NaN").is_err());
    }
}

#[test]
fn filtered_settings_navigation_and_focus_match_the_visible_rows() {
    use kirby_assist_core::fighters::fighter_profiles::presets::MenuPresets;
    use kirby_assist_core::settings_menu::{MenuRow, MenuSelection};
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    m.y_fighter_kind = 15;
    m.menu_hidden = false;
    m.set_training_category(3);
    assert_eq!(m.row, MenuRow::FighterSettings);
    m.tuning_values = Tuning::values(AssistSettings {
        fighter_kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        ..Default::default()
    });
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
fn every_supported_fighter_uses_its_own_reference_grab_defaults_before_saved_overrides() {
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
    let mut t = Tuning::default();
    t.set("grab_range", "15").unwrap();
    let bowser = t.apply(
        profiles
            .profile(15)
            .unwrap()
            .apply(AssistSettings::default()),
    );
    assert_eq!(bowser.fighter.grab.standing_range, 15.0);
    assert_eq!(profiles.profile(1).unwrap().grab.grab.standing_range, 19.5);
}

#[test]
fn menu_automatic_grab_values_match_full_defaults_for_every_registered_fighter() {
    use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
    let profiles = FighterProfiles::default();
    for kind in 0..kirby_assist_core::fighters::fighter_kinds::PLAYABLE_KIND_COUNT {
        let Some(profile) = profiles.profile(kind) else {
            continue;
        };
        let base = profile.apply(AssistSettings::default());
        let values = Tuning::values(base);
        let default = Tuning::default();
        assert_eq!(default.auto_grab_range(kind, profile.grab.grab.standing_range), values[AUTO_GRAB_CLOSE]);
        for close in [None, Some(40.), Some(9.)] {
            let mut tuning = Tuning::default();
            tuning.0[AUTO_GRAB_CLOSE] = close;
            assert_eq!(tuning.auto_grab_range(kind, profile.grab.grab.standing_range),
                close.unwrap_or(values[AUTO_GRAB_CLOSE]));
        }
    }
}

#[test]
fn automatic_grab_scales_fighter_reach_and_keeps_explicit_world_limit() {
    use kirby_assist_core::fighters::fighter_kinds::BOWSER;
    let mut tuning = Tuning::default();
    assert_eq!(tuning.live_auto_grab_range(BOWSER, 12., 1.5), 18.);
    assert_eq!(tuning.live_auto_grab_range(BOWSER, 12., f32::NAN), 0.);
    assert!(tuning.live_auto_grab_range(BOWSER, 0., 1.) > 0.);
    assert_eq!(tuning.live_auto_grab_range(-1, 0., 1.), 0.);
    tuning.set("grab_range", "10").unwrap();
    assert_eq!(tuning.auto_grab_range(BOWSER, 12.), 10.);
    assert_eq!(tuning.live_auto_grab_range(BOWSER, 12., 0.5), 5.);
    tuning.set("auto_grab_close_range", "7").unwrap();
    assert_eq!(tuning.live_auto_grab_range(BOWSER, 12., 2.), 7.);
}

#[test]
fn specialist_defenses_use_shared_body_settings() {
    use kirby_assist_core::fighters::{fighter_kinds::*, lucina, game_and_watch};
    use kirby_assist_core::sequence_config::toml_format;
    for (kind, name, prefix) in [(LUCINA, "lucina", "counter"), (MR_GAME_AND_WATCH, "mr_game_and_watch", "reflect")] {
        let obsolete = format!("[{name}.settings]\n{prefix}_half_width = 12\n");
        assert!(Catalog::parse_toml(&obsolete).is_err());
        let source = format!("[{name}.settings]\nshield_body_half_width = 8\nshield_body_height = 17\nshield_body_half_depth = 4\nreflect_default = false\n");
        let tuning = Catalog::parse_toml(&source).unwrap().tuning[&kind];
        assert_eq!(Catalog::parse(&source).unwrap().tuning[&kind], tuning);
        let body = tuning.defense_envelope(kind);
        let dimensions = [body.half_width, body.height, body.half_depth];
        assert_eq!(dimensions, [8., 17., 4.]);
        if kind == LUCINA {
            let cfg = lucina::Config::for_fighter(kind, tuning).unwrap();
            assert_eq!([cfg.half_width, cfg.height, cfg.half_depth], dimensions);
        } else {
            assert!(game_and_watch::Config::for_fighter(kind, tuning).is_none());
            let mut enabled = tuning;
            enabled.0[REFLECT_DEFAULT] = Some(1.);
            let cfg = game_and_watch::Config::for_fighter(kind, enabled).unwrap();
            assert_eq!([cfg.half_width, cfg.height, cfg.half_depth], dimensions);
        }
        let saved = toml_format::persist::update_tuning(&source, kind, tuning).unwrap();
        assert!(!saved.contains(&format!("{prefix}_half_width")));
        assert_eq!(Catalog::parse_toml(&saved).unwrap().tuning[&kind], tuning);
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
