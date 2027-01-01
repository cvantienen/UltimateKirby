use crate::support::FIXTURE_KIND;
use kirby_assist_core::live_input::LiveConfig;
use kirby_assist_core::fighters::fighter_tuning::*;
use kirby_assist_core::assistance::autopilot_guard;
use kirby_assist_core::sequence_config::{Catalog, toml_format::persist};

#[test]
fn grab_lookahead_round_trips_independently_of_shield_forecast() {
    let mut tuning = Tuning::default();
    tuning.set("grab_dodge_lookahead", "3.5").unwrap();
    assert_eq!(tuning.defense_envelope().forecast, 5.);
    tuning.0[SHIELD_FORECAST] = Some(8.);
    let saved = persist::update_tuning("", FIXTURE_KIND, tuning).unwrap();
    let loaded = Catalog::parse_toml(&saved).unwrap().tuning[&FIXTURE_KIND];
    assert_eq!(loaded.0[GRAB_DODGE_LOOKAHEAD], Some(3.5));
    assert_eq!(loaded.defense_envelope().forecast, 8.);
}
#[test]
fn movement_defaults_agree_with_runtime_and_saved_overrides() {
    let live = LiveConfig::default();
    let defaults = [live.auto_di.enabled, live.auto_sdi];
    assert_eq!(defaults, [true; 2]);
    let base = kirby_assist_core::config::fighter::Values::default();
    assert_eq!(DAMAGE_STICKS.map(|i| base[i] == 1.), defaults);
    let mut tuning = Tuning::default();
    tuning.set("auto_di_default", "false").unwrap();
    assert_eq!(tuning.damage_sticks(defaults), [false, true]);
}

#[test]
fn saved_values_round_trip_per_fighter_and_leave_recipe_inputs_unchanged() {
    let mut t = Tuning::default();
    let defaults = kirby_assist_core::config::fighter::Values::default();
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
        let parsed = Catalog::parse_toml(&format!("[{}.settings]\n{key}={text}", crate::support::FIXTURE_NAME)).unwrap();
        assert_eq!(parsed.tuning[&FIXTURE_KIND].0[i], t.0[i], "{key}");
    }
    let source = &format!("[{}.roll.grab]\nstart_delay=0\nactions='grab:4'\n", crate::support::FIXTURE_NAME);
    let updated = persist::update_tuning(source, FIXTURE_KIND, t).unwrap();
    let c = Catalog::parse_toml(&updated).unwrap();
    assert_eq!(c.entries(), Catalog::parse_toml(source).unwrap().entries());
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
fn followup_tuning_is_visible_only_on_supported_fighters() {
    use kirby_assist_core::fighters::{fighter_kinds::KIRBY, fighter_profiles::FighterProfiles};
    for profile in FighterProfiles::default().all_profiles() {
        let kind = profile.fighter_kind;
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
    m.tuning_values = Default::default();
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
