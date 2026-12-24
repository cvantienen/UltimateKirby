use super::*;
use crate::config::button_bindings::{Activation, Mode};
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::{Catalog, persist};
fn setup(text: &str, kind: i32) -> (MenuPresets, MenuSelection) {
    let profiles = FighterProfiles::with_catalog(&Catalog::parse(text).unwrap());
    let p = profiles.profile(kind).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    m.y_fighter_kind = kind;
    (p, m)
}
fn tap(m: &mut MenuSelection, p: &MenuPresets, b: u32) {
    m.input(0, p);
    m.input(b, p);
}
#[test]
fn optional_native_modes_toggle_and_hold_bindings_release_as_expected() {
    use crate::config::button_bindings::Builtin;
    assert_eq!(
        Catalog::parse("[kirby.y.spacing]\nbuiltin=auto_spacing_toggle\ndefault=true\n")
            .unwrap_err(),
        "line 2: unknown built-in button action"
    );
    let (p, mut m) = setup("", 6);
    m.menu_hidden = true;
    let slot = PresetSlot::Y;
    m.choices[slot as usize] =
        p.list(slot).options.len() + Builtin::LModeSwap.visible_template_offset().unwrap();
    m.input(0, &p);
    m.input(slot.button(), &p);
    assert!(!m.auto_spacing_held());
    m.input(MAPPER_L, &p);
    assert!(m.auto_spacing_held());
    m.input(0, &p);
    assert!(!m.auto_spacing_held());
}

#[test]
fn only_lucinas_counter_hold_reserves_y_and_toggle_stays_retired() {
    use crate::config::button_bindings::Builtin;
    for profile in FighterProfiles::default().all_profiles() {
        let presets = &profile.menu_options;
        for helper in [Builtin::Counter, Builtin::CounterToggle] {
            let text = format!("[{}.y.old]\nbuiltin='{}'\ndefault=true\n", profile.name, helper.token());
            let saved = Catalog::parse_fighter_toml(&text, profile.name).unwrap();
            let mut menu = MenuSelection::new(presets);
            menu.load_saved_recipes(presets, &saved, profile.fighter_kind);
            let slot = PresetSlot::Y;
            let selected = menu.choices[slot as usize];
            if profile.name == "lucina" && helper == Builtin::Counter {
                assert_eq!(menu.choice_builtin(presets, slot, selected), Some(helper));
                menu.menu_hidden = true;
                menu.input(0, presets);
                assert_ne!(menu.input(MAPPER_Y, presets) & MAPPER_Y, 0);
                assert!(menu.counter_held());
                assert_eq!(menu.native_buttons(MAPPER_Y) & MAPPER_Y, 0);
                menu.input(0, presets);
                assert!(!menu.counter_held());
                continue;
            }
            assert_eq!(menu.choice_builtin(presets, slot, selected), Some(Builtin::Normal), "{}", profile.name);
            assert!(menu.visible_choice_labels(presets, slot).iter().all(|&(i, _)|
                menu.choice_builtin(presets, slot, i).is_none_or(Builtin::active)));
            menu.input(0, presets);
            assert_eq!(menu.input(MAPPER_Y, presets) & MAPPER_Y, 0, "{}", profile.name);
            assert_ne!(menu.native_buttons(MAPPER_Y) & MAPPER_Y, 0);
            assert!(menu.preview_slot.is_none());
        }
    }
}

#[test]
fn l3_and_up_default_to_normal_and_r3_swaps_l_without_starting_a_recipe() {
    use crate::config::button_bindings::Builtin;
    let (p, mut m) = setup("", 6);
    let index = m.choices[PresetSlot::L3 as usize];
    assert_eq!(
        m.choice(&p, PresetSlot::L3, index).unwrap().id,
        Builtin::Normal.choice_id()
    );
    m.menu_hidden = true;
    m.input(0, &p);
    assert_eq!(m.input(MENU_L3, &p) & MENU_L3, 0);
    assert!(!m.auto_spacing_held());
    m.input(0, &p);
    assert_eq!(m.input(DPAD_UP, &p) & DPAD_UP, 0);
    assert!(!m.l_spacing_selected());
    m.input(0, &p);
    assert_ne!(m.input(MENU_STICK_CLICK, &p) & MENU_STICK_CLICK, 0);
    m.input(MAPPER_L, &p);
    assert!(m.auto_spacing_held());
    assert_eq!(
        m.native_buttons(MENU_L3) & crate::manual_controls::TURBO_TRIGGER,
        0
    );
    m.input(0, &p);
    assert_eq!(m.input(DPAD_DOWN, &p) & DPAD_DOWN, 0);
    assert_eq!(
        m.native_buttons(DPAD_DOWN) & crate::manual_controls::TURBO_TRIGGER,
        0
    );
    assert!(m.preview_slot.is_none());
}

#[test]
fn saved_turbo_binding_survives_reload_without_changing_identity() {
    use crate::config::button_bindings::Builtin;
    use crate::sequence_config::Sequence;
    let saved = persist::update(
        "",
        6,
        PresetSlot::Y,
        "saved_turbo",
        Sequence {
            builtin: Some(Builtin::TurboTeabag),
            ..Sequence::default()
        },
        true,
    )
    .unwrap();
    let saved = persist::set_default(&saved, 6, PresetSlot::Y, "saved_turbo").unwrap();
    let (p, mut m) = setup(&saved, 6);
    m.load_saved_recipes(&p, &Catalog::parse(&saved).unwrap(), 6);
    assert_eq!(
        m.choice(&p, PresetSlot::Y, m.choices[PresetSlot::Y as usize])
            .unwrap()
            .id,
        "saved_turbo"
    );
    m.input(0, &p);
    assert_ne!(m.input(MAPPER_Y, &p) & MAPPER_Y, 0);
    assert_ne!(
        m.native_buttons(MAPPER_Y) & crate::manual_controls::TURBO_TRIGGER,
        0
    );
    assert!(m.preview_slot.is_none());
}

#[test]
fn supported_button_templates_resolve_uniquely_and_trump_runs_its_native_helper() {
    use crate::config::button_bindings::Builtin;
    for text in ["", "[kirby.x.saved]\nstart_delay=0\nactions=b:4\n"] {
        let (p, mut m) = setup(text, 6);
        for slot in PresetSlot::BUTTONS {
            let base = p.list(slot).options.len();
            let templates: Vec<_> = (base..base + slot.templates())
                .map(|index| m.choice(&p, slot, index).unwrap().id.to_owned())
                .collect();
            assert_eq!(
                templates,
                [
                    Builtin::Normal.choice_id(),
                    "menu_custom",
                    "universal_b_reverse",
                    Builtin::LedgeTrump.choice_id(),
                    Builtin::LModeSwap.choice_id(),
                ]
            );
            assert!(m.choice(&p, slot, base + slot.templates()).is_none());
            assert_eq!(
                m.choice(&p, slot, slot.default_index(base)).unwrap().id,
                Builtin::default_for(slot).choice_id()
            );
            m.choices[slot as usize] =
                base + Builtin::LedgeTrump.visible_template_offset().unwrap();
            m.input(0, &p);
            let consumed = m.input(slot.button(), &p);
            assert_ne!(consumed & slot.button(), 0);
            assert!(m.ledge_trump_held());
            assert!(m.preview_slot.is_none());
            m.choices[slot as usize] = slot.default_index(base);
            m.input(0, &p);
        }
    }
}

#[test]
fn idle_gameplay_reuses_button_roles_and_configuration_changes_refresh_them() {
    let (p, mut m) = setup("[bowser.x.hop]\nstart_delay=0\nactions=short_hop\n", 15);
    m.input_with_editing(0, &p, false);
    let first = m.binding_roles_rebuilds;
    for _ in 0..600 {
        m.input_with_editing(0, &p, false);
    }
    assert_eq!(m.binding_roles_rebuilds, first);
    for change in 0..3 {
        match change {
            0 => m.choices[PresetSlot::X as usize] += 1,
            1 => m.recipe_revision += 1,
            _ => m.binding_safety_jump = true,
        }
        m.refresh_native_bindings(&p);
        assert_eq!(m.binding_roles_rebuilds, first + change + 1);
        m.refresh_native_bindings(&p);
        assert_eq!(m.binding_roles_rebuilds, first + change + 1);
    }
}
#[test]
fn dpad_sequences_use_each_authored_slot_and_do_not_repeat_when_held() {
    for (name, slot) in [
        ("dpad_up", PresetSlot::DpadUp),
        ("dpad_down", PresetSlot::DpadDown),
        ("dpad_left", PresetSlot::DpadLeft),
        ("dpad_right", PresetSlot::DpadRight),
    ] {
        let (p, mut m) = setup(
            &format!("[kirby.{name}.custom]\ndefault=true\nstart_delay=2\nactions=press:a:4\n"),
            6,
        );
        m.input(0, &p);
        let b = slot.button();
        assert_ne!(m.input(b, &p) & b, 0);
        assert_eq!(m.preview_slot, Some(slot));
        m.preview_slot = None;
        for _ in 0..5 {
            assert_ne!(m.input(b, &p) & b, 0);
            assert!(m.preview_slot.is_none());
        }
        tap(&mut m, &p, b);
        assert_eq!(m.preview_slot, Some(slot));
    }
}
#[test]
fn all_legacy_mode_bindings_load_as_normal_buttons_without_changing_modes() {
    for mode in Mode::ALL {
        let kind = crate::fighters::fighter_kinds::MARIO;
        for activation in ["hold", "toggle"] {
            for slot in PresetSlot::BUTTONS {
                let text = format!(
                    "[{}.{name}.old]\ndefault=true\nmode={}\nactivation={activation}\n",
                    crate::fighters::fighter_profiles::profile_name(kind).unwrap(),
                    mode.token(),
                    name = [
                        "x",
                        "y",
                        "dpad_up",
                        "dpad_down",
                        "dpad_left",
                        "dpad_right",
                        "l3",
                        "r3"
                    ][slot as usize - PresetSlot::X as usize]
                );
                let (p, mut m) = setup(&text, kind);
                assert!(p.list(slot).options.is_empty());
                assert_eq!(
                    m.choice(&p, slot, m.choices[slot as usize]).unwrap().id,
                    crate::config::button_bindings::Builtin::default_for(slot).choice_id()
                );
                m.input(0, &p);
                let consumed = m.input(slot.button(), &p);
                assert_eq!(
                    consumed & slot.button() != 0,
                    crate::config::button_bindings::Builtin::default_for(slot)
                        != crate::config::button_bindings::Builtin::Normal
                );
                assert!(m.preview_slot.is_none());
                assert!(!m.ledge_trump_held());
                assert!(m.tuning_toggle(MenuRow::OutOfShield).unwrap());
                assert!(!m.auto_tech);
            }
        }
    }
}
#[test]
fn legacy_mode_keeps_unselected_recipes_available_without_binding_them() {
    let text = "[yoshi.x.recipe]\ndefault=false\nstart_delay=0\nactions=short_hop_neutral_air:4\n\
        [yoshi.x.old_mode]\ndefault=true\nmode=out_of_shield\nactivation=toggle\n\
        [yoshi.x.old_ledge]\nmode=ledge_trap\nactivation=toggle\n";
    let (p, mut m) = setup(text, 5);
    assert_eq!(p.list(PresetSlot::X).options.len(), 1);
    assert_eq!(p.list(PresetSlot::X).options[0].id, "recipe");
    let normal = PresetSlot::X.default_index(1);
    assert_eq!(m.choices[PresetSlot::X as usize], normal);
    m.load_saved_recipes(&p, &Catalog::parse(text).unwrap(), 5);
    assert_eq!(m.choices[PresetSlot::X as usize], normal);
    assert_eq!(m.choice(&p, PresetSlot::X, 0).unwrap().id, "recipe");
    m.show_quick();
    m.button_menu = true;
    for slot in PresetSlot::BUTTONS {
        for index in 0..p.list(slot).options.len() + slot.templates() + 20 {
            if let Some(choice) = m.choice(&p, slot, index) {
                assert!(choice.sequence.mode.is_none());
            }
        }
    }
}
#[test]
fn mode_and_sequence_save_round_trip_and_nondefault_restart_are_valid() {
    let source = "[kirby.neutral.a]\nstart_delay=0\nactions=jab\n";
    for slot in PresetSlot::BUTTONS {
        let sequence = crate::sequence_config::Sequence {
            mode: Some(crate::config::button_bindings::ModeBinding {
                mode: Mode::AutoTech,
                activation: Activation::Toggle,
            }),
            ..Default::default()
        };
        let saved = persist::update_named(
            source,
            6,
            slot,
            "my_binding",
            sequence,
            true,
            Some("My mode"),
        )
        .unwrap();
        let c = Catalog::parse(&saved).unwrap();
        assert_eq!(c.entries()[1].sequence, sequence);
        assert!(!c.entries()[1].default);
        let profiles = FighterProfiles::with_catalog(&c);
        profiles.validate().unwrap();
        let actions = Catalog::parse("[kirby.x.actions]\nstart_delay=3\nactions=press:a:4\n")
            .unwrap()
            .entries()[0]
            .sequence;
        let changed = persist::update(&saved, 6, slot, "my_binding", actions, false).unwrap();
        assert!(!changed.contains("mode ="));
        assert!(changed.contains("actions ="));
    }
    for bad in [
        "[kirby.neutral.bad]\nmode=ledge_trump",
        "[kirby.x.bad]\nmode=safe_spacing",
        "[kirby.x.bad]\nmode=ledge_trump\nstart_delay=1",
        "[kirby.x.bad]\nmode=ledge_trump\nstart_delay=0\nactions=grab",
    ] {
        assert!(Catalog::parse(bad).is_err(), "{bad}");
    }
}
#[test]
fn button_pages_expose_only_normal_and_input_sequence_editing() {
    let (p, mut m) = setup("", 6);
    tap(&mut m, &p, MAPPER_MINUS);
    assert!(m.quick_menu && !m.button_menu && !m.modes_menu);
    assert!(MenuSelection::TRAINING_LEDGE_ROWS
        .iter()
        .filter(|r| r.slot().is_some())
        .all(|r| m.row_visible(*r)));
    assert!(!m.row_visible(MenuRow::XSequence));
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MAPPER_ZR, &p);
    m.input(MAPPER_L, &p);
    assert!(m.button_menu && m.current_page() == 1);
    assert!(MenuSelection::TRAINING_BUTTON_ROWS.iter().all(|r| m.row_visible(*r)));
    assert!(!m.row_visible(MenuRow::Neutral));
    m.row = MenuRow::DpadDown;
    assert_eq!(m.choice_position(&p, PresetSlot::DpadDown).1, 4);
    super::select_menu_action(&mut m, &p, "Edit sequence", true);
    assert!(m.recipe_editing);
    assert!(m
        .recipe_panel(&p)
        .header
        .iter()
        .all(|s| !s.contains("Mode")));
    super::select_menu_action(&mut m, &p, "Save sequence", true);
    assert!(m.save_requested);
    super::select_menu_action(&mut m, &p, "Back", true);
    assert!(m.button_menu && m.current_page() == 1);
    m.input(MAPPER_L, &p);
    m.input(MAPPER_L | MAPPER_ZR, &p);
    m.input(MAPPER_L, &p);
    assert!(m.modes_menu);
    tap(&mut m, &p, MAPPER_MINUS);
    assert!(m.menu_hidden);
}
#[test]
fn unassigned_dpad_has_no_builtin_mode_or_shortcut_reservation() {
    let (p, mut m) = setup("", 6);
    for slot in PresetSlot::BUTTONS.into_iter().filter(|s| {
        matches!(
            s,
            PresetSlot::DpadUp
                | PresetSlot::DpadDown
                | PresetSlot::DpadLeft
                | PresetSlot::DpadRight
        )
    }) {
        m.choices[slot as usize] = p.list(slot).options.len();
        m.input(0, &p);
        assert_eq!(m.input(slot.button(), &p) & slot.button(), 0);
        assert!(m.preview_slot.is_none());
        assert!(!m.ledge_trump_held());
    }
    assert_eq!(
        observation_buttons(
            DPAD_UP | DPAD_DOWN | MAPPER_Y,
            DPAD_UP | DPAD_DOWN | MAPPER_Y
        ),
        0
    );
}
#[test]
fn ledge_trump_runs_only_when_selected_for_a_button() {
    let (p, mut default) = setup("", 6);
    default.menu_hidden = true;
    default.input(DPAD_DOWN, &p);
    assert!(!default.ledge_trump_held());

    let (p, mut mapped) = setup("[kirby.l3.trump]\ndefault=true\nbuiltin=ledge_trump\n", 6);
    mapped.menu_hidden = true;
    mapped.input(0, &p);
    let consumed = mapped.input(PresetSlot::L3.button(), &p);
    assert_ne!(consumed & PresetSlot::L3.button(), 0);
    assert!(mapped.ledge_trump_held());
    mapped.input(0, &p);
    assert!(!mapped.ledge_trump_held());
}

#[test]
fn obsolete_defense_builtins_are_rejected_before_reload() {
    for token in [
        "auto_defense_hold",
        "auto_defense_toggle",
        "auto_spacing",
        "auto_spacing_toggle",
    ] {
        let text = format!("[kirby.y.retired]\nbuiltin={token}\ndefault=true\n");
        assert_eq!(
            Catalog::parse(&text).unwrap_err(),
            "line 2: unknown built-in button action"
        );
    }
}
