#[test]
fn l_stays_reserved_and_armed_hidden_compact_navigation_and_page_switches() {
    use crate::manual_controls::{ManualOverlay, TurboOutput};
    for allow_editing in [false, true] {
        let p = configured();
        let mut m = MenuSelection::new(&p);
        let mut overlay = ManualOverlay::default();
        m.input_with_editing(0, &p, allow_editing);
        for (step, buttons) in [
            MAPPER_L,
            MAPPER_L | MAPPER_MINUS,
            MAPPER_L,
            MAPPER_L | DPAD_DOWN,
            MAPPER_L,
            MAPPER_L | MAPPER_MINUS,
            MAPPER_L,
        ]
        .into_iter()
        .enumerate()
        {
            let consumed = m.input_with_editing(buttons, &p, allow_editing);
            assert_ne!(
                consumed & MAPPER_L,
                0,
                "L leaked with editing={allow_editing}, buttons={buttons:x}"
            );
            let out = overlay.apply_controls(
                ButtonTrace {
                    held: buttons,
                    pressed: buttons,
                    released: 0,
                    previous: 0,
                },
                [0.; 2],
                TurboOutput::default(),
                consumed,
                0,
                0,
            );
            assert_eq!(out.buttons.held & MAPPER_L, 0);
            assert_eq!(out.buttons.pressed & MAPPER_L, 0);
            if buttons == MAPPER_L && step > 0 {
                assert!(m.ledge_held(buttons));
            }
        }
        if !allow_editing {
            m.menu_hidden = false;
            m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, false);
            m.input_with_editing(MAPPER_L, &p, false);
            m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, false);
            m.input_with_editing(MAPPER_L, &p, false);
            let consumed = m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
            assert_ne!(
                consumed & MAPPER_L,
                0,
                "L leaked on auxiliary-page transition"
            );
            let consumed = m.input_with_editing(MAPPER_L, &p, false);
            assert_ne!(consumed & MAPPER_L, 0);
            assert!(
                m.ledge_held(MAPPER_L),
                "cancel={}, ready={:x}, hidden={}, native={:x}, preview={:?}",
                m.cancel_pending,
                m.trigger_ready,
                m.menu_hidden,
                m.native_buttons(MAPPER_L),
                m.preview_slot
            );
        }
    }
}

#[test]
fn full_editor_reserves_native_l_but_preserves_ledge_helper() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    action(&mut m, &p, "Edit sequence", true);
    m.input(0, &p);
    let consumed = m.input(MAPPER_L, &p);
    assert!(m.recipe_editing);
    assert_ne!(consumed & MAPPER_L, 0);
    assert!(m.ledge_held(MAPPER_L));
}

#[test]
fn editor_back_keeps_owned_buttons_quarantined_until_their_release() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.input(MAPPER_MINUS, &p);
    m.input(0, &p);
    action(&mut m, &p, "Edit sequence", true);
    m.input(0, &p);
    assert!(m.recipe_editing);
    action(&mut m, &p, "Test / stop sequence", true);
    action(&mut m, &p, "Back", true);
    assert!(m.quick_menu && !m.recipe_editing);
    assert_ne!(
        m.input(MAPPER_L | MENU_STICK_CLICK, &p) & MENU_STICK_CLICK,
        0,
        "held confirmation stays menu-owned"
    );
    assert_eq!(
        m.input(MAPPER_X, &p) & MAPPER_X,
        0,
        "the action menu does not capture gameplay face buttons"
    );
    m.input(0, &p);
    assert_eq!(m.input(MAPPER_X, &p) & MAPPER_X, 0);
}

#[test]
fn l_press_does_not_cancel_or_reset_when_autopilot_is_already_on() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input(0, &p);
    m.auto_ledge = true;
    m.menu_hidden = false;
    let consumed = m.input(MAPPER_L, &p);
    assert!(!m.cancel_pending);
    assert!(m.ledge_mode());
    assert!(m.ledge_held(MAPPER_L));
    assert_ne!(consumed & MAPPER_L, 0);
    m.input(0, &p);
    assert!(!m.cancel_pending && m.ledge_mode());
    assert!(!m.ledge_held(0));
    m.auto_ledge = false;
    m.input(MAPPER_L, &p);
    assert!(!m.cancel_pending); // Visible-menu L navigation preserves the active tools.
    m.input(MAPPER_L, &p);
    assert!(m.ledge_held(MAPPER_L));
}

#[test]
fn match_cursor_pages_and_close_keep_held_l_running_without_rebuilding_values() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(!m.menu_hidden);
    m.input_with_editing(MAPPER_L, &p, false);
    assert!(!m.cancel_pending);
    let choices = m.choices;
    let content = m.content_revision;
    let revision = m.revision;
    m.input_with_editing(MAPPER_L, &p, false);
    m.input_with_editing(MAPPER_L | DPAD_DOWN, &p, false);
    assert_eq!(m.row, MenuRow::Jump);
    assert!(!m.cancel_pending);
    assert_eq!(m.content_revision, content);
    assert!(m.revision > revision);
    assert_eq!(m.choices, choices);
    assert!(m.ledge_held(MAPPER_L | DPAD_DOWN));
    m.input_with_editing(MAPPER_L, &p, false);
    action(&mut m, &p, "Button bindings", false);
    assert!(m.button_menu);
    assert!(!m.cancel_pending);
    assert!(m.content_revision > content);
    m.input_with_editing(MAPPER_L, &p, false);
    m.input_with_editing(MAPPER_L | MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    assert!(!m.cancel_pending);
    assert!(m.ledge_held(MAPPER_L | MAPPER_MINUS));
    assert!(m.editor.is_none() && m.catalog.is_none());
}
#[test]
fn match_single_choice_swap_is_noop_and_unavailable_choice_does_not_claim_first_position() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    m.input_with_editing(MAPPER_L, &p, false);
    let rev = m.revision;
    let content = m.content_revision;
    m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
    assert!(!m.cancel_pending);
    assert_eq!(m.revision, rev);
    assert_eq!(m.content_revision, content);
    m.choices[0] = p.lists[0].options.len(); // Unsaved template is not a saved choice.
    let (index, count) = m.choice_position(&p, PresetSlot::Neutral);
    assert_eq!(count, 1);
    assert_eq!(index, count);
}
#[test]
fn match_choice_switches_match_actual_timeline_and_require_fresh_dpad_edges() {
    let p=presets("[kirby.neutral.a]\nname=First\nstart_delay=0\ndefault=true\nactions=hold:a:3\n[kirby.neutral.b]\nname=Second\nstart_delay=2\nactions=hold:b:7\n[kirby.x.one]\nname=Button One\nstart_delay=0\ndefault=true\nactions=up_b:3\n[kirby.x.two]\nname=Button Two\nstart_delay=0\nactions=hold:r:4\n");
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    for (row, slot) in [
        (MenuRow::Neutral, PresetSlot::Neutral),
        (MenuRow::XSequence, PresetSlot::X),
    ] {
        if slot.is_button() {
            m.input_with_editing(0, &p, false);
            action(&mut m, &p, "Button bindings", false);
        }
        m.row = row;
        for _ in 0..5 {
            m.input_with_editing(0, &p, false);
            let before = m.choices[slot as usize];
            let content = m.content_revision;
            m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
            assert_ne!(m.choices[slot as usize], before);
            if m.source(&p, slot, m.choices[slot as usize])
                .is_some_and(|source| source.builtin().is_some())
            {
                m.input_with_editing(0, &p, false);
                m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
            }
            assert!(m.cancel_pending);
            assert!(m.content_revision > content);
            let chosen = m.choice(&p, slot, m.choices[slot as usize]).unwrap();
            let actual =
                m.settings(&p, AssistSettings::default()).sequence_overrides[slot as usize];
            if chosen.sequence.len == 0
                || m.source(&p, slot, m.choices[slot as usize])
                    .is_some_and(|source| source.builtin().is_some() || source.allow_new())
            {
                assert!(actual.is_none());
            } else {
                assert_eq!(actual, Some(chosen.sequence));
            }
            let snapshot = (m.revision, m.content_revision, m.choices);
            // Holding shorter than the repeat delay remains one-shot.
            for _ in 0..3 {
                m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
                assert_eq!((m.revision, m.content_revision, m.choices), snapshot);
                assert!(!m.cancel_pending);
            }
        }
    }
    assert!(m.editor.is_none() && m.catalog.is_none());
    assert!(!m.save_requested && !m.delete_requested);
}
#[test]
fn match_assist_switches_toggle_exactly_one_mode_once_per_press() {
    fn flags(m: &MenuSelection) -> [bool; 7] {
        [
            m.roll_rules,
            m.shield_pressure,
            m.spot_punish,
            m.out_of_shield,
            m.grab_dodge,
            m.auto_ledge,
            m.auto_tech,
        ]
    }
    let rows = [
        MenuRow::RollRules,
        MenuRow::ShieldPressure,
        MenuRow::SpotPunish,
        MenuRow::OutOfShield,
        MenuRow::GrabDodge,
        MenuRow::AutoLedge,
        MenuRow::AutoTech,
    ];
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(0, &p, false);
    action(&mut m, &p, "Assist settings", false);
    assert!(m.modes_menu);
    for (index, row) in rows.into_iter().enumerate() {
        assert!(m.row_visible(row));
        m.row = row;
        m.input_with_editing(0, &p, false);
        let before = flags(&m);
        let content = m.content_revision;
        m.input_with_editing(MAPPER_L | DPAD_LEFT, &p, false);
        let mut expected = before;
        expected[index] = !expected[index];
        assert_eq!(flags(&m), expected);
        assert!(m.content_revision > content);
        for _ in 0..12 {
            m.input_with_editing(MAPPER_L | DPAD_LEFT, &p, false);
            assert_eq!(flags(&m), expected);
            assert!(!m.cancel_pending);
        }
        m.input_with_editing(0, &p, false);
        m.input_with_editing(MAPPER_L | DPAD_LEFT, &p, false);
        assert_eq!(flags(&m), before);
    }
    m.row = MenuRow::AutoMash;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(m.toggle_mash);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(!m.toggle_mash);
    assert!(m.editor.is_none() && m.catalog.is_none());
}
#[test]
fn idle_match_polls_and_live_feedback_never_invalidate_selector_contents() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(0, &p, false);
    let stamp = (m.revision, m.content_revision, m.recipe_revision);
    for n in 0..240 {
        m.record_rule_feedback(
            if n % 2 == 0 {
                crate::policies::reaction_rules::Feedback::Range
            } else {
                crate::policies::reaction_rules::Feedback::Watching
            },
            Some(1),
        );
        m.input_with_editing(0, &p, false);
        assert_eq!((m.revision, m.content_revision, m.recipe_revision), stamp);
    }
}

#[test]
fn match_all_supported_saved_slots_select_the_matching_payload() {
    let mut source = String::new();
    for slot in [
        "neutral",
        "jump",
        "roll",
        "attack",
        "drop",
        "x",
        "y",
        "dpad_up",
        "dpad_down",
        "dpad_left",
        "dpad_right",
        "l3",
        "r3",
    ] {
        source.push_str(&format!("[kirby.{slot}.one]\nname={slot} One\nstart_delay=0\ndefault=true\nactions=hold:a:3\n[kirby.{slot}.two]\nname={slot} Two\nstart_delay=2\nactions=hold:b:7\n"));
    }
    let p = presets(&source);
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    for slot in PresetSlot::ALL {
        m.open_page(if slot.is_button() {
            MenuRow::ButtonsPage
        } else {
            MenuRow::LedgePage
        });
        m.row = MenuRow::ALL
            .into_iter()
            .find(|r| r.slot() == Some(slot))
            .unwrap();
        m.input_with_editing(0, &p, false);
        m.input_with_editing(MAPPER_L | DPAD_RIGHT, &p, false);
        let chosen = m.choice(&p, slot, m.choices[slot as usize]).unwrap();
        assert_eq!(chosen.id, "two");
        assert_eq!(
            m.settings(&p, AssistSettings::default()).sequence_overrides[slot as usize],
            Some(chosen.sequence)
        );
        let (position, count) = m.choice_position(&p, slot);
        assert_eq!(position, 1);
        assert_eq!(count, if slot.is_button() { 7 } else { 2 });
    }
    assert!(m.editor.is_none() && m.catalog.is_none());
}
#[test]
fn match_optional_fighter_modes_update_without_exposing_diagnostic_controls() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.open_page(MenuRow::ModesPage);
    for (kind, row) in [
        (6, MenuRow::IdleCrouch),
        (6, MenuRow::TiltTurn),
        (5, MenuRow::TiltTurn),
    ] {
        m.y_fighter_kind = kind;
        m.row = row;
        assert!(m.row_visible(row));
        m.input_with_editing(0, &p, false);
        let before = (m.idle_crouch, m.tilt_turn);
        m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
        let expected = match row {
            MenuRow::IdleCrouch => (!before.0, before.1),
            _ => (before.0, !before.1),
        };
        m.input_with_editing(MAPPER_L, &p, false);
        assert_eq!((m.idle_crouch, m.tilt_turn), expected);
    }
}

#[test]
fn unified_ledge_autopilot_keeps_menu_navigation_separate_from_gameplay_dpad() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.auto_ledge = true;
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | DPAD_DOWN, &p, false);
    assert!(!m.cancel_pending);
    assert!(m.autopilot_held(MAPPER_L | DPAD_DOWN));
    let row = m.row;
    m.input_with_editing(0, &p, false);
    let consumed = m.input_with_editing(DPAD_DOWN, &p, false);
    assert_eq!(m.row, row);
    assert_eq!(consumed & DPAD_DOWN, 0);
    assert!(!m.autopilot_held(DPAD_DOWN));
    m.input_with_editing(0, &p, false);
    assert!(m.autopilot_held(0));
    m.auto_ledge = false;
    assert!(!m.autopilot_held(0));
}

#[test]
fn match_autopilot_stays_active_for_consumed_menu_dpad_but_not_hidden_gameplay_dpad() {
    let p = configured();
    let mut m = MenuSelection::new(&p);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    m.input_with_editing(0, &p, false);
    m.auto_ledge = true;
    assert!(m.autopilot_held(0));
    assert!(!m.autopilot_held(DPAD_DOWN));
    assert!(!m.menu_hidden);
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | DPAD_DOWN, &p, false);
    assert!(!m.cancel_pending);
    assert!(m.autopilot_held(MAPPER_L | DPAD_DOWN));
    m.input_with_editing(0, &p, false);
    m.input_with_editing(DPAD_DOWN, &p, false);
    assert!(!m.autopilot_held(DPAD_DOWN));
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_L | MENU_STICK_CLICK, &p, false);
    assert!(
        m.autopilot_held(MAPPER_L | MENU_STICK_CLICK),
        "row={:?}, cancel={}, auto_ledge={}",
        m.row,
        m.cancel_pending,
        m.auto_ledge
    );
    m.input_with_editing(0, &p, false);
    m.input_with_editing(MAPPER_MINUS, &p, false);
    assert!(m.menu_hidden);
    assert!(m.autopilot_held(MAPPER_MINUS));
    m.auto_ledge = false;
    assert!(!m.autopilot_held(0));
}
