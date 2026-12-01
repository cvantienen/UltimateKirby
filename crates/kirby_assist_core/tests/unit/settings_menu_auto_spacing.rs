use super::*;
use crate::button_bindings::Builtin;

fn menu_action(m: &mut MenuSelection, p: &MenuPresets, label: &str) -> u32 {
    let tap = |m: &mut MenuSelection, buttons| {
        m.input_with_editing(MAPPER_L, p, true);
        m.input_with_editing(MAPPER_L | buttons, p, true)
    };
    if m.navigation_focus.is_some() {
        tap(m, DPAD_DOWN);
    }
    tap(m, DPAD_LEFT | MENU_STICK_CLICK);
    let cursor = m.menu_action_labels().iter().position(|value| *value == label).unwrap();
    for _ in 0..cursor {
        tap(m, DPAD_DOWN);
    }
    tap(m, MENU_STICK_CLICK)
}

fn spacing_selection() -> (MenuSelection, MenuPresets) {
    let presets = MenuPresets::default();
    let mut selection = MenuSelection {
        menu_hidden: true,
        ..MenuSelection::default()
    };
    selection.choices[PresetSlot::DpadUp as usize] = presets.list(PresetSlot::DpadUp).options.len()
        + Builtin::LModeSwap.visible_template_offset().unwrap();
    selection.capture_binding_input(0, &presets);
    selection.input(DPAD_UP, &presets);
    selection.capture_binding_input(MAPPER_L, &presets);
    (selection, presets)
}

#[test]
fn unified_l_modifier_restores_gameplay_dpad_and_preserves_spacing_swap() {
    let presets = MenuPresets::default();
    let mut m = MenuSelection::new(&presets);
    m.unified = true;
    m.choices[PresetSlot::DpadUp as usize] = presets.list(PresetSlot::DpadUp).options.len()
        + Builtin::LModeSwap.visible_template_offset().unwrap();
    m.input_with_editing(0, &presets, false);
    m.input_with_editing(MAPPER_MINUS, &presets, false);
    assert!(!m.menu_hidden);
    m.input_with_editing(0, &presets, false);
    let row = m.row;
    let consumed = m.input_with_editing(DPAD_DOWN, &presets, false);
    assert_eq!(m.row, row);
    assert_eq!(consumed & DPAD_DOWN, 0, "unmodified D-pad belongs to gameplay");
    m.input_with_editing(0, &presets, false);
    let consumed = m.input_with_editing(MAPPER_L | DPAD_DOWN, &presets, false);
    assert_ne!(m.row, row);
    assert_ne!(consumed & DPAD_DOWN, 0);
    let row = m.row;
    let consumed = m.input_with_editing(DPAD_DOWN, &presets, false);
    assert_eq!(m.row, row);
    assert_eq!(consumed & DPAD_DOWN, 0, "held unbound D-pad resumes gameplay when L is released");
    m.input_with_editing(0, &presets, false);
    m.input_with_editing(0, &presets, false);
    assert_eq!(m.input_with_editing(DPAD_DOWN, &presets, false) & DPAD_DOWN, 0);
    m.input_with_editing(0, &presets, false);
    m.input_with_editing(DPAD_UP, &presets, false);
    assert!(m.l_spacing_selected(), "mode swap works while the menu is visible but inactive");
    m.input_with_editing(DPAD_UP, &presets, false);
    assert!(m.l_spacing_selected());
    m.input_with_editing(MAPPER_L, &presets, false);
    assert!(m.auto_spacing_held());
    m.input_with_editing(MAPPER_L | DPAD_DOWN, &presets, false);
    assert!(m.auto_spacing_held(), "navigation preserves L's spacing mode");
    m.input_with_editing(MAPPER_L, &presets, false);
    assert!(m.auto_spacing_held());
    m.input_with_editing(0, &presets, false);
    assert!(!m.auto_spacing_held());
    m.input_with_editing(DPAD_UP, &presets, false);
    assert!(!m.l_spacing_selected());
    m.input_with_editing(MAPPER_L, &presets, false);
    m.input_with_editing(MAPPER_L, &presets, false);
    assert!(m.ledge_held(MAPPER_L));
    m.input_with_editing(0, &presets, false);
    assert!(!m.ledge_held(0));
}

#[test]
fn browsing_every_category_preserves_held_helpers_and_unmodified_gameplay() {
    let presets = MenuPresets::default();
    for spacing in [false, true] {
        let mut m = MenuSelection::new(&presets);
        m.unified = true;
        m.menu_hidden = false;
        m.l_spacing_selected = spacing;
        m.input_with_editing(0, &presets, true);
        m.input_with_editing(MAPPER_L, &presets, true);
        for _ in 0..MenuSelection::TRAINING_CATEGORIES.len() {
            m.input_with_editing(MAPPER_L, &presets, true);
            menu_action(&mut m, &presets, "Categories");
            m.input_with_editing(MAPPER_L, &presets, true);
            let consumed = m.input_with_editing(MAPPER_L | DPAD_RIGHT, &presets, true);
            m.input_with_editing(MAPPER_L, &presets, true);
            m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &presets, true);
            assert!(!m.cancel_pending, "category {} cancelled helpers", m.training_category);
            assert_ne!(consumed & DPAD_RIGHT, 0);
            assert_eq!(m.auto_spacing_held(), spacing, "category {}", m.training_category);
            assert_eq!(m.ledge_held(MAPPER_L), !spacing, "category {}", m.training_category);
            m.input_with_editing(MAPPER_L, &presets, true);
            let consumed = m.input_with_editing(MAPPER_L | DPAD_DOWN, &presets, true);
            assert_ne!(consumed & DPAD_DOWN, 0);
            assert!(!m.cancel_pending, "cursor movement cancelled helpers");
            assert_eq!(m.auto_spacing_held(), spacing);
            assert_eq!(m.ledge_held(MAPPER_L), !spacing);
            m.input_with_editing(0, &presets, true);
            let row = m.row;
            let consumed = m.input_with_editing(MAPPER_A | MAPPER_B, &presets, true);
            assert_eq!(consumed & (MAPPER_A | MAPPER_B), 0, "viewing must not consume face buttons");
            assert_eq!(m.row, row);
            assert!(!m.cancel_pending);
        }
    }
}

#[test]
fn details_navigation_is_read_only_and_never_cancels_assists() {
    let presets = MenuPresets::default();
    for spacing in [false, true] {
        let mut m = MenuSelection::new(&presets);
        m.unified = true;
        m.menu_hidden = false;
        m.l_spacing_selected = spacing;
        m.set_training_category(0);
        m.input_with_editing(0, &presets, true);
        let choices = m.choices;
        let row = m.row;
        let revision = m.recipe_revision;
        m.input_with_editing(MAPPER_L | MAPPER_R, &presets, true);
        let consumed = menu_action(&mut m, &presets, "Details");
        assert!(m.details_open && !m.managing());
        assert_ne!(consumed & MENU_STICK_CLICK, 0);
        assert!(!m.cancel_pending);
        let session = m.details_session;
        for button in [DPAD_DOWN, DPAD_DOWN, DPAD_UP] {
            m.input_with_editing(MAPPER_L, &presets, true);
            m.input_with_editing(MAPPER_L | button, &presets, true);
            assert_eq!(m.auto_spacing_held(), spacing);
            assert_eq!(m.ledge_held(MAPPER_L), !spacing);
            assert!(!m.cancel_pending);
        }
        assert_eq!(m.details_scroll, 1);
        assert_eq!((m.choices, m.row, m.recipe_revision), (choices, row, revision));
        m.input_with_editing(0, &presets, true);
        let consumed = m.input_with_editing(MAPPER_A | MAPPER_B, &presets, true);
        assert_eq!(consumed & (MAPPER_A | MAPPER_B), 0);
        assert!(m.details_open);
        m.input_with_editing(MAPPER_L, &presets, true);
        menu_action(&mut m, &presets, "Back");
        assert!(!m.details_open && !m.managing());
        menu_action(&mut m, &presets, "Details");
        assert!(m.details_open && m.details_session != session && m.details_scroll == 0);
        m.input_with_editing(MAPPER_L | MAPPER_MINUS, &presets, true);
        assert!(!m.details_open && m.menu_hidden);
        assert!(!m.cancel_pending);
    }
}

#[test]
fn unified_editor_commands_require_l_and_dpad_gameplay_returns_on_release() {
    let presets = MenuPresets::default();
    let mut m = MenuSelection::new(&presets);
    m.unified = true;
    m.menu_hidden = false;
    m.choices[PresetSlot::DpadUp as usize] = presets.list(PresetSlot::DpadUp).options.len()
        + Builtin::LModeSwap.visible_template_offset().unwrap();
    m.set_training_category(0);
    m.input_with_editing(0, &presets, true);
    m.input_with_editing(MENU_STICK_CLICK, &presets, true);
    assert!(!m.recipe_editing);
    m.input_with_editing(0, &presets, true);
    let spacing_before = m.l_spacing_selected();
    menu_action(&mut m, &presets, "Edit sequence");
    assert!(m.recipe_editing);
    m.input_with_editing(MAPPER_L, &presets, true);
    m.input_with_editing(MAPPER_L | DPAD_UP, &presets, true);
    assert_eq!(m.l_spacing_selected(), spacing_before, "navigation must not dispatch a D-pad binding");
    m.input_with_editing(DPAD_UP, &presets, true);
    assert_ne!(m.l_spacing_selected(), spacing_before, "release L restores held D-pad gameplay even in an editor");
    m.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    m.input_with_editing(0, &presets, true);
    m.input_with_editing(MAPPER_Y, &presets, true);
    assert!(!m.appearance_save_requested);
    m.input_with_editing(0, &presets, true);
    let consumed = menu_action(&mut m, &presets, "Save appearance");
    assert!(m.appearance_save_requested, "Save appearance action remains reachable");
    assert_ne!(consumed & MENU_STICK_CLICK, 0);
}

#[test]
fn opening_and_browsing_recipe_tools_does_not_cancel_held_ledge_or_spacing() {
    let presets = MenuPresets::default();
    for spacing in [false, true] {
        let mut m = MenuSelection::new(&presets);
        m.unified = true;
        m.menu_hidden = false;
        m.l_spacing_selected = spacing;
        m.set_training_category(0);
        m.input_with_editing(0, &presets, true);
        m.input_with_editing(MAPPER_L, &presets, true);
        menu_action(&mut m, &presets, "Edit sequence");
        assert!(m.recipe_editing);
        assert!(!m.cancel_pending);
        assert_eq!(m.auto_spacing_held(), spacing);
        assert_eq!(m.ledge_held(MAPPER_L), !spacing);
        m.input_with_editing(MAPPER_L, &presets, true);
        m.input_with_editing(MAPPER_L | DPAD_DOWN, &presets, true);
        assert!(!m.cancel_pending);
        assert_eq!(m.auto_spacing_held(), spacing);
        assert_eq!(m.ledge_held(MAPPER_L), !spacing);
        m.show();
        m.recipe_editing = false;
        assert!(!m.cancel_pending);
        m.input_with_editing(MAPPER_L, &presets, true);
        menu_action(&mut m, &presets, "Manage recipe");
        assert!(m.managing());
        assert!(!m.cancel_pending);
        assert_eq!(m.auto_spacing_held(), spacing);
        assert_eq!(m.ledge_held(MAPPER_L), !spacing);
    }
}

#[test]
fn auto_spacing_choice_cycles_and_saved_default_reloads_by_identity() {
    use crate::{
        fighter_profiles::FighterProfiles,
        sequence_config::{persist, Catalog, Sequence},
    };
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(&Catalog::parse("").unwrap())
        .unwrap();
    let presets = profiles
        .profile(crate::fighter_kinds::KIRBY)
        .unwrap()
        .menu_options;
    let mut selection = MenuSelection::new(&presets);
    for slot in PresetSlot::BUTTONS {
        let base = presets.list(slot).options.len();
        let spacing = base + Builtin::LModeSwap.visible_template_offset().unwrap();
        let choices = selection.visible_choices(&presets, slot);
        assert!(choices.contains(&spacing));
        assert_eq!(
            selection.choice_end(&presets, slot),
            base + slot.templates()
        );
        assert_eq!(
            selection.choice(&presets, slot, spacing).unwrap().id,
            Builtin::LModeSwap.choice_id()
        );
        selection.choices[slot as usize] = spacing;
        assert_eq!(selection.cycle_choice(&presets, slot, true), spacing + 1);
        selection.quick_menu = true;
        let (position, count) = selection.choice_position(&presets, slot);
        assert_eq!(position + 2, count);
        selection.quick_menu = false;
    }
    let saved = persist::update(
        "",
        crate::fighter_kinds::KIRBY,
        PresetSlot::Y,
        "saved_spacing",
        Sequence {
            builtin: Some(Builtin::LModeSwap),
            ..Sequence::default()
        },
        true,
    )
    .unwrap();
    let catalog = Catalog::parse(&saved).unwrap();
    profiles.add_sequence_choices(&catalog).unwrap();
    let startup = profiles
        .profile(crate::fighter_kinds::KIRBY)
        .unwrap()
        .menu_options;
    let mut startup_selection = MenuSelection::new(&startup);
    selection.load_saved_recipes(&presets, &catalog, crate::fighter_kinds::KIRBY);
    for (menu, p) in [
        (&mut startup_selection, &startup),
        (&mut selection, &presets),
    ] {
        assert_eq!(
            menu.choice(p, PresetSlot::Y, menu.choices[PresetSlot::Y as usize])
                .unwrap()
                .id,
            "saved_spacing"
        );
        menu.menu_hidden = true;
        menu.input(0, p);
        menu.input(MAPPER_Y, p);
        assert!(menu.l_spacing_selected());
        menu.input(MAPPER_L, p);
        assert!(menu.auto_spacing_held());
    }
}

#[test]
fn counter_suppresses_spacing_even_when_binding_starts_are_blocked() {
    use crate::action_owner::Owner;
    let (mut selection, presets) = spacing_selection();
    selection.choices[PresetSlot::X as usize] = presets.list(PresetSlot::X).options.len()
        + Builtin::Counter.visible_template_offset().unwrap();
    selection.block_binding_starts(true);
    selection.capture_binding_input(MAPPER_X | MAPPER_L, &presets);
    assert_eq!(selection.defensive_owner(), Some(Owner::Counter));
    assert!(!selection.auto_spacing_held());
    assert!(selection.reserves_automatic_modes());
    selection.capture_binding_input(MAPPER_X, &presets);
    assert_eq!(selection.defensive_owner(), Some(Owner::Counter));
    assert!(!selection.auto_spacing_held());
    selection.capture_binding_input(0, &presets);
    assert_eq!(selection.defensive_owner(), None);
    assert!(!selection.reserves_automatic_modes());
}

#[test]
fn fresh_defensive_defaults_preserve_saved_legacy_bindings() {
    use crate::{
        fighter_profiles::FighterProfiles,
        sequence_config::{persist, Catalog, Sequence},
    };
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(&Catalog::parse("").unwrap())
        .unwrap();
    for kind in [crate::fighter_kinds::KIRBY, crate::fighter_kinds::LUCINA] {
        let presets = profiles.profile(kind).unwrap().menu_options;
        let selection = MenuSelection::new(&presets);
        for (slot, expected) in [
            (PresetSlot::L3, Builtin::Normal),
            (PresetSlot::DpadUp, Builtin::Normal),
            (PresetSlot::R3, Builtin::LModeSwap),
            (PresetSlot::DpadDown, Builtin::Normal),
        ] {
            assert_eq!(
                selection
                    .choice(&presets, slot, selection.choices[slot as usize])
                    .unwrap()
                    .id,
                expected.choice_id()
            );
        }
        let mut fresh = MenuSelection::new(&presets);
        fresh.load_saved_recipes(&presets, &Catalog::parse("").unwrap(), kind);
        let expected = if crate::auto_counter::supports(kind) {
            Builtin::Counter
        } else {
            Builtin::Normal
        };
        assert_eq!(
            fresh
                .choice(
                    &presets,
                    PresetSlot::Y,
                    fresh.choices[PresetSlot::Y as usize]
                )
                .unwrap()
                .id,
            expected.choice_id()
        );
        fresh.menu_hidden = true;
        fresh.capture_binding_input(PresetSlot::Y.button(), &presets);
        assert_eq!(fresh.counter_held(), crate::auto_counter::supports(kind));
        let saved = persist::update(
            "",
            kind,
            PresetSlot::L3,
            "saved_turbo",
            Sequence {
                builtin: Some(Builtin::TurboTeabag),
                ..Default::default()
            },
            true,
        )
        .unwrap();
        let catalog = Catalog::parse(&saved).unwrap();
        let mut selection = selection;
        selection.load_saved_recipes(&presets, &catalog, kind);
        assert_eq!(
            selection
                .choice(
                    &presets,
                    PresetSlot::L3,
                    selection.choices[PresetSlot::L3 as usize]
                )
                .unwrap()
                .id,
            "saved_turbo"
        );
    }
}

#[test]
fn auto_spacing_hold_releases_without_toggling_or_latching() {
    let (mut selection, presets) = spacing_selection();
    assert!(selection.auto_spacing_held());
    assert_ne!(selection.builtin_consumed & MAPPER_L, 0);
    selection.process_bindings(&presets, MAPPER_L, MAPPER_L, true, 0);
    assert!(selection.auto_spacing_held());
    assert_eq!(selection.button_latch & MAPPER_L, 0);
    selection.capture_binding_input(0, &presets);
    assert!(!selection.auto_spacing_held());
    selection.capture_binding_input(MAPPER_L, &presets);
    assert!(selection.auto_spacing_held());
    selection.input(MAPPER_L | DPAD_UP, &presets);
    assert!(!selection.auto_spacing_held());
    assert!(
        !selection.ledge_held(MAPPER_L),
        "swap cancels the previous owner for this sample"
    );
    selection.input(MAPPER_L, &presets);
    selection.input(MAPPER_L, &presets);
    assert!(selection.ledge_held(MAPPER_L));
    selection.input(MAPPER_L | DPAD_UP, &presets);
    assert!(
        !selection.auto_spacing_held(),
        "held mode transition cancels for one sample"
    );
    selection.input(MAPPER_L, &presets);
    assert!(selection.auto_spacing_held());
    assert!(!selection.ledge_held(MAPPER_L));
    selection.reset_inputs();
    selection.capture_binding_input(0, &presets);
    selection.capture_binding_input(MAPPER_L, &presets);
    assert!(!selection.auto_spacing_held());
    assert_eq!(selection.native_buttons(MAPPER_L) & MAPPER_L, MAPPER_L);
}

#[test]
fn physical_l_swap_works_in_both_layouts_without_special_or_double_activation() {
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        let (mut menu, presets) = spacing_selection();
        menu.reset_inputs();
        menu.menu_hidden = true;
        menu.set_binding_input(0, layout);
        menu.input(0, &presets);
        menu.set_binding_input(DPAD_UP, layout);
        menu.input(DPAD_UP, &presets);
        menu.set_binding_input(MAPPER_L, layout);
        menu.input(layout.policy_buttons(MAPPER_L), &presets);
        assert!(menu.auto_spacing_held());
        assert_eq!(
            menu.native_buttons(layout.policy_buttons(MAPPER_L)) & (MAPPER_B | MAPPER_L),
            0
        );
        menu.set_binding_input(MAPPER_L | MAPPER_B, layout);
        menu.input(layout.policy_buttons(MAPPER_L | MAPPER_B), &presets);
        assert_ne!(
            menu.native_buttons(layout.policy_buttons(MAPPER_L | MAPPER_B)) & MAPPER_B,
            0
        );
        menu.set_binding_input(MAPPER_L | DPAD_UP, layout);
        menu.input(layout.policy_buttons(MAPPER_L | DPAD_UP), &presets);
        assert!(!menu.auto_spacing_held());
        assert_eq!(
            menu.native_buttons(layout.policy_buttons(MAPPER_L)) & MAPPER_L,
            MAPPER_L
        );
    }
}

#[test]
fn spacing_blocks_custom_buttons_until_l_release_and_swap_respects_press_edges() {
    use crate::{fighter_profiles::FighterProfiles, sequence_config::Catalog};
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(
            &Catalog::parse("[kirby.y.manual]\nstart_delay=0\ndefault=true\nactions=fair:4\n")
                .unwrap(),
        )
        .unwrap();
    let presets = profiles
        .profile(crate::fighter_kinds::KIRBY)
        .unwrap()
        .menu_options;
    let mut menu = MenuSelection::new(&presets);
    menu.menu_hidden = true;
    menu.input(0, &presets);
    menu.input(MENU_STICK_CLICK, &presets);
    assert!(menu.l_spacing_selected());
    menu.input(MENU_STICK_CLICK, &presets);
    assert!(menu.l_spacing_selected());
    menu.input(MAPPER_L, &presets);
    assert!(menu.auto_spacing_held());
    menu.input(MAPPER_L | MAPPER_Y, &presets);
    assert!(menu.preview_slot.is_none(), "L reserves custom buttons in spacing mode");
    menu.input(0, &presets);
    menu.input(MAPPER_Y, &presets);
    assert_eq!(menu.preview_slot, Some(PresetSlot::Y), "custom buttons work after L release");
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    assert!(!menu.l_spacing_selected());
    assert!(menu.preview_slot.is_none());
    assert!(
        menu.cancel_pending,
        "switching while held cancels the previous owner"
    );
    menu.input(0, &presets);
    menu.input(MAPPER_MINUS, &presets);
    menu.input(0, &presets);
    menu.input(MENU_STICK_CLICK, &presets);
    assert!(
        !menu.l_spacing_selected(),
        "visible menu navigation cannot swap L"
    );
}

#[test]
fn l_modes_reserve_custom_buttons_in_both_layouts_and_menu_states() {
    use crate::{fighter_profiles::FighterProfiles, sequence_config::Catalog};
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&Catalog::parse(
        "[kirby.y.manual]\nstart_delay=0\ndefault=true\nactions=fair:4\n",
    ).unwrap()).unwrap();
    let presets = profiles.profile(crate::fighter_kinds::KIRBY).unwrap().menu_options;
    for layout in [ControlLayout::Default, ControlLayout::Brother] {
        for hidden in [false, true] {
            for spacing in [false, true] {
                let mut menu = MenuSelection::new(&presets);
                menu.unified = true;
                menu.menu_hidden = hidden;
                menu.l_spacing_selected = spacing;
                for physical in [0, MAPPER_L, MAPPER_L | MAPPER_Y] {
                    menu.set_binding_input(physical, layout);
                    menu.input_with_editing(layout.policy_buttons(physical), &presets, false);
                }
                assert!(menu.preview_slot.is_none(), "{layout:?}, hidden={hidden}, spacing={spacing}");
                assert_eq!(menu.auto_spacing_held(), spacing);
                for physical in [0, MAPPER_Y] {
                    menu.set_binding_input(physical, layout);
                    menu.input_with_editing(layout.policy_buttons(physical), &presets, false);
                }
                assert_eq!(menu.preview_slot, Some(PresetSlot::Y));
            }
        }
    }
}

#[test]
fn auto_spacing_respects_menu_cancel_and_quarantine() {
    let (mut selection, presets) = spacing_selection();
    selection.menu_hidden = false;
    assert!(selection.auto_spacing_held());
    selection.menu_hidden = true;
    selection.recipe_editing = true;
    assert!(selection.auto_spacing_held());
    selection.recipe_editing = false;
    selection.tuning_page = true;
    assert!(selection.auto_spacing_held());
    selection.tuning_page = false;
    selection.cancel_pending = true;
    assert!(!selection.auto_spacing_held());
    selection.cancel_pending = false;
    selection.pad_quarantine = MAPPER_L;
    assert!(!selection.auto_spacing_held());
    selection.pad_quarantine = 0;
    selection.block_binding_starts(true);
    selection.capture_binding_input(MAPPER_L, &presets);
    assert!(
        selection.auto_spacing_held(),
        "held spacing stays armed through hitstun"
    );
    selection.block_binding_starts(false);
    assert!(selection.auto_spacing_held());
    selection.observe_physical_passthrough(0, ControlLayout::Default);
    assert!(!selection.auto_spacing_held());
    selection.capture_binding_input(MAPPER_L, &presets);
    assert!(selection.auto_spacing_held());
}
