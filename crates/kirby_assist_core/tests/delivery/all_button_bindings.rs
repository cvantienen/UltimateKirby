//! Physical binding routing and persistence, independent of native game calls.
use crate::support::{FIXTURE_KIND, FIXTURE_NAME};
use crate::mapper_model;
use crate::support;
use crate::mapper_taunts;
use mapper_taunts::suppress_reserved_taunts;
use support::fixture_presets;
use mapper_model::{
    mapped_automatic_actions, mapped_literal_buttons, mapped_short_hop, sequence_taunt_reservation,
};
use kirby_assist_core::config::button_bindings::Builtin;
use kirby_assist_core::fighters::fighter_profiles::presets::{MenuPresets, PresetSlot};
use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput, TURBO_TRIGGER};
use kirby_assist_core::sequence_config::{persist, Catalog, Sequence};
use kirby_assist_core::settings_menu::{MenuRow, MenuSelection, MENU_STICK_CLICK};
use kirby_assist_core::shared::native_input::*;

const LAYOUT: ControlLayout = ControlLayout::Default;
const DPAD_SLOTS: [PresetSlot; 4] = [
    PresetSlot::DpadUp,
    PresetSlot::DpadDown,
    PresetSlot::DpadLeft,
    PresetSlot::DpadRight,
];

fn custom_binding(slot: PresetSlot, id: &str, actions: &str) -> MenuPresets {
    fixture_presets(&format!(
        "[{FIXTURE_NAME}.{}.{id}]\nstart_delay=0\ndefault=true\nactions={actions}\n",
        slot.token()
    ))
}

fn builtin_binding(slot: PresetSlot, id: &str, builtin: &str) -> MenuPresets {
    fixture_presets(&format!(
        "[{FIXTURE_NAME}.{}.{id}]\nbuiltin={builtin}\ndefault=true\n",
        slot.token()
    ))
}

fn menu_action(menu: &mut MenuSelection, presets: &MenuPresets, label: &str) {
    let tap = |menu: &mut MenuSelection, button| {
        menu.input(MAPPER_L | button, presets);
        menu.input(MAPPER_L, presets);
    };
    menu.input(0, presets);
    menu.input(MAPPER_L, presets);
    tap(menu, MENU_STICK_CLICK);
    for _ in 0..2 {
        if menu.menu_actions().contains(&label) {
            break;
        }
        tap(menu, MAPPER_DPAD_RIGHT);
    }
    let index = menu
        .menu_actions()
        .iter()
        .position(|action| *action == label)
        .expect("contextual action must be available");
    for _ in 0..index {
        tap(menu, MAPPER_DPAD_DOWN);
    }
    tap(menu, MENU_STICK_CLICK);
}

fn initialized_menu(presets: &MenuPresets) -> MenuSelection {
    let mut menu = MenuSelection::new(presets);
    input(&mut menu, presets, 0);
    menu
}

fn raw_battle_input(menu: &mut MenuSelection, presets: &MenuPresets, raw: u32) -> u32 {
    menu.set_binding_input(raw, LAYOUT);
    menu.input_with_editing(raw, presets, false)
}

fn battle_input(menu: &mut MenuSelection, presets: &MenuPresets, raw: u32) -> u32 {
    menu.set_binding_input(raw, LAYOUT);
    menu.input_with_editing(LAYOUT.policy_buttons(raw), presets, false)
}

fn toggle_battle_menu(menu: &mut MenuSelection, presets: &MenuPresets) {
    for buttons in [0, MAPPER_MINUS, 0] {
        battle_input(menu, presets, buttons);
    }
}

fn input(menu: &mut MenuSelection, presets: &MenuPresets, raw: u32) -> u32 {
    menu.set_binding_input(raw, LAYOUT);
    menu.input(LAYOUT.policy_buttons(raw), presets)
}

#[test]
fn every_physical_button_runs_only_its_custom_recipe() {
    for slot in PresetSlot::BUTTONS {
        let presets = custom_binding(slot, "saved", "up_special:4");
        let mut menu = initialized_menu(&presets);
        let consumed = input(&mut menu, &presets, slot.button());
        assert_eq!(menu.preview_slot, Some(slot), "{LAYOUT:?} {slot:?}");
        assert_ne!(
            consumed & slot.button(),
            0,
            "source ownership {LAYOUT:?} {slot:?}"
        );
        assert_eq!(
            menu.native_buttons(LAYOUT.policy_buttons(slot.button()))
                & (MAPPER_X | MAPPER_L | TURBO_TRIGGER),
            0,
            "custom must not double-activate native helper: {LAYOUT:?} {slot:?}"
        );
    }
}

#[test]
fn battle_button_sequences_survive_committed_polls() {
    for slot in PresetSlot::BUTTONS {
        for held in [false, true] {
            let presets = custom_binding(slot, "saved", "up_special:4");
            let mut menu = MenuSelection::new(&presets);
            raw_battle_input(&mut menu, &presets, 0);
            battle_input(&mut menu, &presets, slot.button());
            assert_eq!(menu.preview_slot, Some(slot));
            menu.block_binding_starts(true);
            let raw = if held { slot.button() } else { 0 };
            for _ in 0..4 {
                battle_input(&mut menu, &presets, raw);
                assert_eq!(
                    menu.preview_slot,
                    Some(slot),
                    "{LAYOUT:?} {slot:?} held={held}"
                );
                assert!(!menu.cancel_pending);
                assert!(
                    menu.settings(
                        &presets,
                        kirby_assist_core::config::settings::AssistSettings {
                            enabled: false,
                            ..Default::default()
                        }
                    )
                    .enabled
                );
            }
        }
    }
}

#[test]
fn battle_still_cancels_training_only_previews_and_editors() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.y.saved]\ndefault=true\nstart_delay=0\nactions=up_special:4\n"));
    for editor_open in [false, true] {
        let mut menu = MenuSelection::new(&presets);
        menu.input_with_editing(0, &presets, true);
        menu.preview_slot = Some(if editor_open {
            PresetSlot::Y
        } else {
            PresetSlot::Neutral
        });
        menu.recipe_editing = editor_open;
        menu.input_with_editing(0, &presets, false);
        assert!(menu.preview_slot.is_none());
        assert!(!menu.recipe_editing);
        assert!(menu.cancel_pending);
    }
}

#[test]
fn each_native_helper_can_be_assigned_to_every_physical_button() {
    assert_eq!(
        LAYOUT.policy_buttons(TURBO_TRIGGER) & MAPPER_L,
        0,
        "a Turbo t-bag source must never become the ledge-assist trigger: {LAYOUT:?}"
    );
    for slot in PresetSlot::BUTTONS {
        for (builtin, expected) in [
            (Builtin::LedgeAssist, MAPPER_L),
            (Builtin::TurboTeabag, TURBO_TRIGGER),
            (Builtin::LedgeTrump, 0),
        ] {
            let presets = builtin_binding(slot, "native", builtin.token());
            let mut menu = MenuSelection::new(&presets);
            menu.menu_hidden = true;
            input(&mut menu, &presets, 0);
            let consumed = input(&mut menu, &presets, slot.button());
            assert!(
                menu.preview_slot.is_none(),
                "native must not start a tape: {LAYOUT:?} {slot:?} {builtin:?}"
            );
            assert_eq!(
                menu.native_buttons(LAYOUT.policy_buttons(slot.button()))
                    & (MAPPER_X | MAPPER_L | TURBO_TRIGGER),
                expected,
                "{LAYOUT:?} {slot:?} {builtin:?}"
            );
            assert_ne!(consumed & slot.button(), 0);
            assert_eq!(
                menu.ledge_trump_held(),
                builtin == Builtin::LedgeTrump,
                "{LAYOUT:?} {slot:?} {builtin:?}"
            );
        }
    }
}

#[test]
fn normal_choice_removes_assistance_and_returns_physical_button_to_game() {
    for slot in PresetSlot::BUTTONS {
        let presets = builtin_binding(slot, "normal", "normal");
        let mut menu = initialized_menu(&presets);
        let consumed = input(&mut menu, &presets, slot.button());
        assert_eq!(
            consumed & slot.button(),
            0,
            "normal source must pass: {LAYOUT:?} {slot:?}"
        );
        assert_eq!(
            menu.native_buttons(LAYOUT.policy_buttons(slot.button()))
                & (MAPPER_X | MAPPER_L | TURBO_TRIGGER),
            slot.button() & MAPPER_X
        );
    }
}

#[test]
fn custom_y_reserves_only_its_own_grab_source() {
    let presets = custom_binding(PresetSlot::Y, "custom", "grab:4");
    for raw in [MAPPER_Y, MAPPER_R, MAPPER_Y | MAPPER_R] {
        let mut menu = initialized_menu(&presets);
        let consumed = input(&mut menu, &presets, raw);
        assert_eq!(consumed & MAPPER_R, 0);
        assert_eq!(menu.manual_native_actions(&presets) & (MAPPER_R | MAPPER_X), raw & MAPPER_R);
        assert_eq!(menu.native_buttons(LAYOUT.policy_buttons(raw)) & MAPPER_R, raw & MAPPER_R);
    }
}

#[test]
fn fresh_profiles_use_requested_physical_defaults() {
    let presets = fixture_presets("");
    for (source, expected) in [
        (MAPPER_L, MAPPER_L),
        (MAPPER_X, MAPPER_X),
        (MAPPER_DPAD_DOWN, 0),
        (TURBO_TRIGGER, 0),
        (MAPPER_Y, 0),
        (MAPPER_R, 0),
        (MAPPER_ZR, 0),
    ] {
        let mut menu = initialized_menu(&presets);
        input(&mut menu, &presets, source);
        assert_eq!(
            menu.native_buttons(LAYOUT.policy_buttons(source))
                & (MAPPER_X | MAPPER_L | TURBO_TRIGGER),
            expected,
            "{LAYOUT:?} source {source:#x}"
        );
    }
}

#[test]
fn stick_click_menu_controls_win_only_when_menu_is_visible() {
    for slot in [PresetSlot::L3, PresetSlot::R3] {
        let presets = custom_binding(slot, "saved", "grab:4");
        let mut menu = MenuSelection::new(&presets);
        menu.show_quick();
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, slot.button());
        assert_eq!(
            menu.preview_slot,
            Some(slot),
            "bare stick clicks keep gameplay bindings"
        );
        menu.preview_slot = None;
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
        assert!(menu.preview_slot.is_none());
        input(&mut menu, &presets, MAPPER_L);
        assert_eq!(
            menu.menu_action_cursor,
            Some(0),
            "modified R3 opens the action selector"
        );
        assert!(
            !menu.recipe_editing,
            "opening the selector does not edit a recipe"
        );
        input(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
        input(&mut menu, &presets, 0);
        assert_eq!(menu.menu_action_cursor, Some(0), "releasing L cancels a pending selection");
        input(&mut menu, &presets, MAPPER_L | MAPPER_DPAD_UP);
        input(&mut menu, &presets, MAPPER_L);
        input(&mut menu, &presets, MAPPER_L | MENU_STICK_CLICK);
        input(&mut menu, &presets, MAPPER_L);
        assert_eq!(menu.menu_action_cursor, None, "Back closes the selector");
        assert!(!menu.recipe_editing);
        menu_action(&mut menu, &presets, "Edit sequence");
        assert!(menu.recipe_editing, "explicit action selection opens the editor");
    }
}

#[test]
fn saved_counter_bindings_leave_manual_jump_and_grab_available() {
    for builtin in [Builtin::Counter, Builtin::CounterToggle] {
        for slot in [PresetSlot::X, PresetSlot::Y] {
            let presets = builtin_binding(slot, builtin.choice_id(), builtin.token());
            let mut menu = initialized_menu(&presets);
            let defaults = fixture_presets("");
            let mut normal = initialized_menu(&defaults);
            for raw in [slot.button(), slot.button(), 0, slot.button()] {
                assert_eq!(battle_input(&mut menu, &presets, raw), battle_input(&mut normal, &defaults, raw));
                assert_eq!(menu.manual_native_actions(&presets), normal.manual_native_actions(&defaults));
                assert!(menu.preview_slot.is_none());
                assert!(!menu.reserves_automatic_modes());
            }
        }
    }
}

#[test]
fn builtin_save_defaults_round_trip_in_every_new_slot() {
    let original = &format!("[{FIXTURE_NAME}.neutral.perfect]\nstart_delay=7\ndefault=true\nactions=down_smash:4\n");
    for slot in PresetSlot::BUTTONS {
        for builtin in Builtin::ALL
            .into_iter()
            .filter(|builtin| Builtin::from_token(builtin.token()) == Some(*builtin))
        {
            let sequence = Sequence {
                builtin: Some(builtin),
                ..Default::default()
            };
            let updated = persist::update_named(
                original,
                FIXTURE_KIND,
                slot,
                builtin.choice_id(),
                sequence,
                true,
                Some(builtin.label()),
            )
            .unwrap();
            let saved = persist::set_default(&updated, FIXTURE_KIND, slot, builtin.choice_id()).unwrap();
            let presets = fixture_presets(&saved);
            let menu = MenuSelection::new(&presets);
            assert_eq!(
                menu.choice(&presets, slot, menu.choices[slot as usize])
                    .unwrap()
                    .sequence
                    .builtin,
                Some(builtin)
            );
            assert_eq!(
                Catalog::parse(&saved)
                    .unwrap()
                    .find(FIXTURE_KIND, PresetSlot::Neutral, "perfect")
                    .unwrap()
                    .start_delay,
                7
            );
        }
    }
}

#[test]
fn builtins_cannot_be_configured_as_conditioned_or_timed_attack_recipes() {
    for extra in [
        "actions=up_special:4",
        "start_delay=1",
        "ground_only=true",
        "while_held=true",
        "reaction=auto_roll:80:30",
        "mode=ledge_trump",
    ] {
        assert!(
            Catalog::parse(&format!(
                "[{FIXTURE_NAME}.r3.native]\nbuiltin=ledge_assist\n{extra}\n"
            ))
            .is_err(),
            "{extra}"
        );
    }
    assert!(Catalog::parse(&format!("[{FIXTURE_NAME}.neutral.native]\nbuiltin=ledge_assist\n")).is_err());
}

#[test]
fn builtins_can_be_selected_and_saved_as_default_from_editor() {
    let presets = fixture_presets("");
    for builtin in Builtin::MENU {
        let mut menu = MenuSelection::new(&presets);
        menu.show_quick();
        menu.button_menu = true;
        menu.row = MenuRow::R3Sequence;
        menu.choices[PresetSlot::R3 as usize] =
            presets.list(PresetSlot::R3).options.len() + builtin.visible_template_offset().unwrap();
        menu.input(0, &presets);
        menu_action(&mut menu, &presets, "Edit sequence");
        assert!(menu.recipe_editing);
        menu_action(&mut menu, &presets, "Save sequence");
        assert!(
            menu.save_requested && menu.default_requested,
            "builtin={builtin:?} status={:?} row={:?} editing={}",
            menu.save_status,
            menu.row,
            menu.recipe_editing
        );
        assert!(menu
            .recipe_panel(&presets)
            .header
            .iter()
            .any(|label| label == builtin.label()));
    }
}

#[test]
fn compact_helpers_keep_their_bindings_and_test_action_previews_the_hovered_recipe() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.neutral.test]\nstart_delay=0\nactions=grab:4\n[{FIXTURE_NAME}.x.hop]\nbuiltin=normal\ndefault=true\n"));
    let mut training = MenuSelection::new(&presets);
    training.show_quick();
    input(&mut training, &presets, 0);
    input(&mut training, &presets, MAPPER_X);
    assert_eq!(training.native_buttons(MAPPER_X) & MAPPER_X, MAPPER_X);
    assert!(training.preview_slot.is_none());
    input(&mut training, &presets, 0);
    input(&mut training, &presets, MAPPER_L3);
    assert!(training.preview_slot.is_none());
    menu_action(&mut training, &presets, "Test / stop sequence");
    assert_eq!(training.preview_slot, Some(PresetSlot::Neutral));
    let mut battle = MenuSelection::new(&presets);
    battle.input_with_editing(0, &presets, false);
    battle.show_quick();
    battle.input_with_editing(MAPPER_X, &presets, false);
    assert_eq!(battle.native_buttons(MAPPER_X) & MAPPER_X, MAPPER_X);
}

#[test]
fn new_trigger_loops_stop_on_release_and_do_not_replay_passthrough_holds() {
    for slot in [PresetSlot::L3, PresetSlot::R3] {
        let presets = fixture_presets(&format!(
            "[{FIXTURE_NAME}.{}.loop]\nstart_delay=0\ndefault=true\nwhile_held=true\nactions=grab:4,wait:1\n",
            slot.token()
        ));
        let mut menu = initialized_menu(&presets);
        menu.observe_physical_passthrough(slot.button(), LAYOUT);
        input(&mut menu, &presets, slot.button());
        assert!(menu.preview_slot.is_none());
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, slot.button());
        assert_eq!(menu.preview_slot, Some(slot));
        input(&mut menu, &presets, slot.button());
        assert!(!menu.cancel_pending);
        input(&mut menu, &presets, 0);
        assert!(
            menu.cancel_pending && menu.preview_slot.is_none(),
            "release {LAYOUT:?} {slot:?}"
        );
    }
}

#[test]
fn builtin_in_compact_selector_is_not_started_as_an_empty_test_tape() {
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    menu.show_quick();
    menu.button_menu = true;
    menu.row = MenuRow::L3Sequence;
    menu.input(0, &presets);
    menu.input(MAPPER_X, &presets);
    assert!(menu.preview_slot.is_none());
}

#[test]
fn every_button_slot_executes_its_saved_tape_on_ground_and_in_air() {
    use kirby_assist_core::config::settings::AssistSettings;
    use kirby_assist_core::assistance::ledge_trap::LedgeTrap;
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    for slot in PresetSlot::BUTTONS {
        for situation in [
            kirby_assist_core::fighters::native_states::situation::GROUND,
            kirby_assist_core::fighters::native_states::situation::AIR,
        ] {
            let presets = custom_binding(slot, "saved", "b:4");
            let menu = MenuSelection::new(&presets);
            let settings = menu.settings(
                &presets,
                AssistSettings {
                    enabled: true,
                    ..Default::default()
                },
            );
            let mut trap = LedgeTrap::default();
            trap.request_preview(slot);
            for frame in 0..5 {
                let own = GameplayContext {
                    held: true,
                    gameplay: true,
                    situation,
                    facing: 1.,
                    motion_kind: 1,
                    motion_frame: frame as f32,
                    motion_rate: 1.,
                    ..Default::default()
                };
                let enemy = support::timed_opponent(frame as f32, [10., 0.]);
                assert_eq!(
                    trap.sample(settings, frame, own, Some(enemy)).requested,
                    if frame < 4 { MAPPER_B } else { 0 },
                    "{slot:?} situation {situation} frame {frame}"
                );
            }
        }
    }
}

#[test]
fn busy_owner_does_not_queue_custom_buttons_or_resurrect_held_helpers() {
    for slot in PresetSlot::BUTTONS {
        let presets = custom_binding(slot, "test", "up_special:4");
        let mut menu = initialized_menu(&presets);
        menu.block_binding_starts(true);
        input(&mut menu, &presets, slot.button());
        assert!(menu.preview_slot.is_none(), "{LAYOUT:?} {slot:?}");
        assert!(!menu.cancel_pending);
        menu.block_binding_starts(false);
        for _ in 0..4 {
            input(&mut menu, &presets, slot.button());
            assert!(menu.preview_slot.is_none());
        }
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, slot.button());
        assert_eq!(
            menu.preview_slot,
            Some(slot),
            "fresh release rearms {LAYOUT:?} {slot:?}"
        );
    }

    let presets = builtin_binding(PresetSlot::Y, "helper", Builtin::TurboTeabag.token());
    let mut menu = initialized_menu(&presets);
    menu.block_binding_starts(true);
    input(&mut menu, &presets, MAPPER_Y);
    menu.block_binding_starts(false);
    input(&mut menu, &presets, MAPPER_Y);
    assert_eq!(menu.native_buttons(LAYOUT.policy_buttons(MAPPER_Y)) & TURBO_TRIGGER, 0);
    input(&mut menu, &presets, 0);
    input(&mut menu, &presets, MAPPER_Y);
    assert_ne!(menu.native_buttons(LAYOUT.policy_buttons(MAPPER_Y)) & TURBO_TRIGGER, 0);
}

#[test]
fn busy_bindings_keep_held_ledge_helper_and_menu_navigation_available() {
    let presets = builtin_binding(PresetSlot::Y, "ledge", "ledge_assist");
    let mut menu = initialized_menu(&presets);
    menu.block_binding_starts(true);
    input(&mut menu, &presets, MAPPER_Y);
    assert_ne!(
        menu.native_buttons(LAYOUT.policy_buttons(MAPPER_Y)) & MAPPER_L,
        0
    );
    input(&mut menu, &presets, 0);
    input(&mut menu, &presets, MAPPER_MINUS);
    assert!(!menu.menu_hidden);
}

#[test]
fn held_ledge_binding_survives_its_own_committed_sequence_on_every_source() {
    for slot in PresetSlot::BUTTONS {
        let presets = builtin_binding(slot, "ledge", "ledge_assist");
        let mut menu = initialized_menu(&presets);
        input(&mut menu, &presets, slot.button());
        input(&mut menu, &presets, slot.button());
        assert!(
            menu.ledge_held(LAYOUT.policy_buttons(slot.button())),
            "initial {LAYOUT:?} {slot:?}"
        );
        for _ in 0..5 {
            menu.block_binding_starts(true);
            input(&mut menu, &presets, slot.button());
            assert!(
                menu.ledge_held(LAYOUT.policy_buttons(slot.button())),
                "own sequence must retain L: {LAYOUT:?} {slot:?}"
            );
            assert!(!menu.cancel_pending);
        }
        menu.block_binding_starts(false);
        input(&mut menu, &presets, 0);
        assert!(!menu.ledge_held(0));
    }
}

#[test]
fn logical_helper_routing_does_not_apply_a_swapped_mapping_twice() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.x.ledge]\nbuiltin=ledge_assist\ndefault=true\n[{FIXTURE_NAME}.r3.hop]\nbuiltin=turbo_teabag\ndefault=true\n"));
    let mut menu = initialized_menu(&presets);
    for (physical, expected) in [(MAPPER_X, MAPPER_L), (MAPPER_R3, TURBO_TRIGGER)] {
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, physical);
        let logical = menu.native_buttons(LAYOUT.policy_buttons(physical));
        assert_eq!(logical & (MAPPER_X | MAPPER_L | TURBO_TRIGGER), expected);
        assert_eq!(
            menu.native_buttons(logical) & (MAPPER_X | MAPPER_L | TURBO_TRIGGER),
            expected,
            "second routing {LAYOUT:?}"
        );
    }
}

#[test]
fn remapped_held_source_requires_actual_release_after_quarantine() {
    let presets = builtin_binding(PresetSlot::X, "turbo", "turbo_teabag");
    let mut menu = initialized_menu(&presets);
    menu.reset_inputs();
    for _ in 0..5 {
        input(&mut menu, &presets, MAPPER_X);
        assert_eq!(
            menu.native_buttons(LAYOUT.policy_buttons(MAPPER_X)) & TURBO_TRIGGER,
            0,
            "held source must stay quarantined: {LAYOUT:?}"
        );
    }
    input(&mut menu, &presets, 0);
    input(&mut menu, &presets, MAPPER_X);
    assert_ne!(
        menu.native_buttons(LAYOUT.policy_buttons(MAPPER_X)) & TURBO_TRIGGER,
        0
    );
}

#[test]
fn visible_menu_dpad_remaps_work_without_the_menu_modifier() {
    for slot in DPAD_SLOTS {
        let presets = builtin_binding(slot, "ledge", "ledge_assist");
        let mut menu = initialized_menu(&presets);
        menu.show_quick();
        raw_battle_input(&mut menu, &presets, slot.button());
        assert_ne!(menu.native_buttons(slot.button()) & MAPPER_L, 0);
    }
}

#[test]
fn assigned_l_remains_active_while_browsing_the_compact_selector() {
    assert_eq!(
        Catalog::parse(&format!("[{FIXTURE_NAME}.l.ledge]\nbuiltin=ledge_assist\ndefault=true\n")).unwrap_err(),
        "line 1: unknown situation l"
    );
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    raw_battle_input(&mut menu, &presets, 0);
    menu.show_quick();
    raw_battle_input(&mut menu, &presets, MAPPER_L);
    raw_battle_input(&mut menu, &presets, MAPPER_L);
    assert!(menu.ledge_held(MAPPER_L));
    for raw in [MAPPER_L, MAPPER_L | MAPPER_DPAD_DOWN, MAPPER_L, MAPPER_L | MAPPER_DPAD_DOWN, MAPPER_L] {
        menu.block_binding_starts(true);
        raw_battle_input(&mut menu, &presets, raw);
        assert!(
            menu.ledge_held(raw),
            "L remains available with menu navigation {raw:#x}"
        );
    }
}

#[test]
fn simulated_sequences_use_default_button_meanings_without_running_custom_bindings() {
    use kirby_assist_core::assistance::ledge_trap::SEQUENCE_BUTTONS;
    assert_eq!(
        Catalog::parse(&format!("[{FIXTURE_NAME}.l.jump]\nbuiltin=normal\ndefault=true\n")).unwrap_err(),
        "line 1: unknown situation l"
    );
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.x.ledge]\nbuiltin=ledge_assist\ndefault=true\n[{FIXTURE_NAME}.dpad_down.turbo]\nbuiltin=turbo_teabag\ndefault=true\n"));
    let mut menu = MenuSelection::new(&presets);
    let consumed = input(&mut menu, &presets, 0);
    for requested in [MAPPER_X, MAPPER_L, MAPPER_R, MAPPER_ZR, MAPPER_Y, MAPPER_DPAD_DOWN] {
        let before = menu.native_buttons(0);
        let frame = ManualOverlay::default().apply_controls(
            ButtonTrace::default(),
            [0.; 2],
            TurboOutput::default(),
            consumed,
            requested,
            SEQUENCE_BUTTONS,
        );
        assert_eq!(frame.buttons.held, requested);
        assert!(menu.preview_slot.is_none());
        assert_eq!(menu.native_buttons(0), before);
    }
}

#[test]
fn explicit_sequence_dpad_is_not_suppressed_as_a_custom_physical_binding() {
    use kirby_assist_core::assistance::ledge_trap::SEQUENCE_BUTTONS;
    for (dpad, mapped) in [(1, 0x400), (4, 0x1000), (2, 0x6000), (8, 0x6000)] {
        assert_eq!(suppress_reserved_taunts(mapped, 0xf), 0);
        let reserved = sequence_taunt_reservation(0xf, dpad, SEQUENCE_BUTTONS);
        assert_eq!(suppress_reserved_taunts(mapped, reserved), mapped);
        assert_eq!(
            sequence_taunt_reservation(0xf, dpad, 0),
            0xf,
            "unowned physical input stays reserved"
        );
    }
}

#[test]
fn compact_menu_preserves_fixed_l_and_defaults_x_to_normal() {
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    raw_battle_input(&mut menu, &presets, 0);
    menu.show_quick();
    raw_battle_input(&mut menu, &presets, 0);
    raw_battle_input(&mut menu, &presets, MAPPER_L);
    assert!(
        !menu.cancel_pending,
        "navigation without a selection change must not cancel assistance"
    );
    raw_battle_input(&mut menu, &presets, MAPPER_L);
    assert!(menu.ledge_held(MAPPER_L));
    raw_battle_input(&mut menu, &presets, 0);
    let consumed = raw_battle_input(&mut menu, &presets, MAPPER_X);
    assert_eq!(
        consumed & MAPPER_X,
        0,
        "unconfigured X passes through as a normal button"
    );
}

#[test]
fn turbo_binding_alternates_each_local_input_update_without_delayed_pose_confirmation() {
    use kirby_assist_core::manual_controls::{TurboSettings, TurboState};
    use kirby_assist_core::shared::timing::{AnimationClock, AnimationSample};
    for slot in PresetSlot::BUTTONS {
        let presets = builtin_binding(slot, "tbag", "turbo_teabag");
        let mut menu = initialized_menu(&presets);
        let mut turbo = TurboState::default();
        let settings = TurboSettings::default();
        let mut animation = AnimationClock::default();
        let frozen = AnimationSample {
            object: 1,
            status: kirby_assist_core::fighters::native_states::status::SQUAT_WAIT,
            kind: 1,
            frame: 10.,
            auxiliary: 0.,
        };
        let pose_tick = animation.observe(frozen, false);
        for input_tick in 0..20 {
            input(&mut menu, &presets, slot.button());
            let held =
                menu.native_buttons(LAYOUT.policy_buttons(slot.button())) & TURBO_TRIGGER != 0;
            assert_eq!(
                animation.observe(frozen, false),
                pose_tick,
                "a delayed/frozen pose is not an input clock"
            );
            let output = turbo.sample_teabag(settings, input_tick, held, 1., true, true);
            assert_eq!(
                output.stick.unwrap()[1],
                if input_tick % 2 == 0 { -1. } else { 0. },
                "{LAYOUT:?} {slot:?} input {input_tick}"
            );
            assert_eq!(
                turbo.sample_teabag(settings, input_tick, held, 1., true, true),
                output,
                "duplicate update cannot consume another phase"
            );
        }
        assert!(turbo
            .sample_teabag(settings, 20, false, 1., true, true)
            .stick
            .is_none());
        assert!(turbo
            .sample_teabag(settings, 21, true, 1., true, false)
            .stick
            .is_none());
    }
}

#[test]
fn every_held_ledge_binding_watches_until_acquisition_and_releases_afterward() {
    for slot in PresetSlot::BUTTONS {
        let presets = builtin_binding(slot, "ledge", "ledge_assist");
        let mut menu = initialized_menu(&presets);
        assert!(!menu.reserves_automatic_modes());
        input(&mut menu, &presets, slot.button());
        assert!(
            !menu.reserves_automatic_modes() && menu.ledge_held(LAYOUT.policy_buttons(slot.button())),
            "first press: {LAYOUT:?} {slot:?}"
        );
        assert!(
            !menu.reserves_automatic_modes(),
            "idle ledge watch must not reserve a playback packet"
        );
        use kirby_assist_core::assistance::controller::action_owner::{ActionOwnership, Intent, Owner};
        for read in [
            Owner::AutoReact,
            Owner::OutOfShield,
            Owner::GrabDodge,
            Owner::OptionRead,
        ] {
            let mut owner = ActionOwnership::new();
            owner.set_automatic_suspended(menu.reserves_automatic_modes());
            owner.set_ledge_hold(true);
            let defensive = read == Owner::GrabDodge;
            assert_eq!(owner.allows(read), defensive);
            owner.set_ledge_priority(true);
            assert_eq!(owner.allows(read), defensive);
            assert_eq!(
                owner.select(
                    true,
                    &[Intent {
                        owner: read,
                        present: true,
                        committed: true
                    }]
                ),
                defensive.then_some(read)
            );
            assert_eq!(
                owner.select(
                    true,
                    &[Intent {
                        owner: Owner::Ledge,
                        present: true,
                        committed: true
                    }]
                ),
                Some(Owner::Ledge)
            );
            owner.set_ledge_priority(false);
            owner.set_ledge_hold(false);
            owner.release(Owner::Ledge);
            owner.set_automatic_suspended(false);
            assert!(owner.allows(read));
        }
        input(&mut menu, &presets, 0);
        assert!(!menu.ledge_held(0) && !menu.reserves_automatic_modes());
        menu.preview_slot = Some(slot);
        assert!(
            menu.reserves_automatic_modes(),
            "explicit preview still reserves controls"
        );
    }
}

#[test]
fn safety_preserves_configured_one_frame_jump_recipes_on_every_button_binding() {
    for slot in PresetSlot::BUTTONS {
        let presets = fixture_presets(&format!(
            "[{FIXTURE_NAME}.{}.jump]\ndefault=true\nstart_delay=0\nactions=facing_input:x:0:0:1\n",
            slot.token()
        ));
        let mut menu = initialized_menu(&presets);
        // Damage safety delivers a literal one-frame jump without starting its tape.
        menu.block_binding_starts(true);
        input(&mut menu, &presets, slot.button());
        menu.block_binding_starts(true);
        menu.preserve_safety_jump(true);
        input(&mut menu, &presets, slot.button());
        assert_ne!(
            menu.manual_native_actions(&presets) & SEQUENCE_JUMP_BUTTONS,
            0,
            "{LAYOUT:?} {slot:?}"
        );
        assert!(!menu.safety_jump_pressed(), "a held source cannot replay its press");
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, slot.button());
        assert!(menu.safety_jump_pressed(), "{slot:?}");
        menu.observe_physical_passthrough(slot.button(), LAYOUT);
        assert!(!menu.safety_jump_pressed(), "passthrough cannot repeat an old edge");
        assert!(menu.preview_slot.is_none(), "safety must not start a new tape");
        menu.block_binding_starts(false);
        input(&mut menu, &presets, 0);
        input(&mut menu, &presets, slot.button());
        assert_eq!(menu.preview_slot, Some(slot));
    }
}

#[test]
fn safety_does_not_run_attacks_or_conditioned_or_delayed_jump_tapes() {
    for recipe in [
        "start_delay=0\nactions=grab:4",
        "start_delay=2\nactions=short_hop:1",
        "start_delay=0\nactions=check:enemy_within:30:0,short_hop:1",
        "start_delay=0\nactions=short_hop:1,up_special:4",
    ] {
        let presets = fixture_presets(&format!("[{FIXTURE_NAME}.r3.saved]\ndefault=true\n{recipe}\n"));
        let mut menu = initialized_menu(&presets);
        menu.block_binding_starts(true);
        menu.preserve_safety_jump(true);
        input(&mut menu, &presets, MAPPER_R3);
        assert!(menu.preview_slot.is_none());
        assert_eq!(menu.native_buttons(MAPPER_R3) & MAPPER_X, 0, "{recipe}");
        assert!(!menu.safety_jump_pressed(), "{recipe}");
    }
}

fn manual_buttons(physical: ButtonTrace, consumed: u32) -> u32 {
    ManualOverlay::default()
        .apply_controls(physical, [0.; 2], TurboOutput::default(), consumed, 0, 0)
        .buttons
        .held
}

#[test]
fn retired_trigger_bindings_cannot_consume_jump_guard_or_grab_in_either_layout() {
    for (slot, body) in [
        ("l", "builtin=short_hop\ndefault=true"),
        ("r", "actions=not_an_action"),
        ("zl", "builtin=turbo_teabag"),
        ("zr", "builtin=ledge_assist"),
    ] {
        let source = format!("[{FIXTURE_NAME}.{slot}.saved]\n{body}\n");
        assert_eq!(
            Catalog::parse(&source).unwrap_err(),
            format!("line 1: unknown situation {slot}")
        );
    }
    let source = &format!("[{FIXTURE_NAME}.y.grab]\nstart_delay=0\nactions=grab:4\ndefault=true\n");
    let catalog = Catalog::parse(source).unwrap();
    assert_eq!(catalog.entries().len(), 1);
    let presets = fixture_presets(source);
    assert_eq!(PresetSlot::BUTTONS.len(), 8);
    for source in [MAPPER_R, MAPPER_ZL, MAPPER_ZR] {
        let mut menu = initialized_menu(&presets);
        for blocked in [false, true] {
            menu.block_binding_starts(blocked);
            let consumed = input(&mut menu, &presets, source);
            assert!(menu.preview_slot.is_none());
            let physical = ButtonTrace {
                held: source,
                pressed: source,
                ..Default::default()
            };
            let output = manual_buttons(physical, consumed);
            assert_eq!(
                output & source,
                source,
                "native trigger must pass {LAYOUT:?} {source:#x}"
            );
        }
    }
    let mut menu = initialized_menu(&presets);
    input(&mut menu, &presets, MAPPER_L);
    input(&mut menu, &presets, MAPPER_L);
    assert!(
        menu.ledge_held(MAPPER_L),
        "fixed L retains legacy ledge/walk assistance"
    );
    assert_eq!(
        menu.native_buttons(MAPPER_L) & MAPPER_X,
        0,
        "fixed L does not inject short hop"
    );
}

#[test]
fn native_triggers_are_identical_with_selector_hidden_open_and_closed_again() {
    for (slot, id, builtin) in [
        ("zl", "jump", "normal"),
        ("r", "bad", "short_hop"),
        ("zr", "bad", "turbo_teabag"),
    ] {
        let source = format!("[{FIXTURE_NAME}.{slot}.{id}]\nbuiltin={builtin}\ndefault=true\n");
        assert_eq!(
            Catalog::parse(&source).unwrap_err(),
            format!("line 1: unknown situation {slot}")
        );
    }
    let presets = fixture_presets("");
    for source in [MAPPER_R, MAPPER_ZL, MAPPER_ZR] {
        let mut menu = MenuSelection::new(&presets);
        battle_input(&mut menu, &presets, 0);
        for state in 0..3 {
            if state > 0 {
                toggle_battle_menu(&mut menu, &presets);
            }
            for blocked in [false, true] {
                menu.block_binding_starts(blocked);
                let consumed = battle_input(&mut menu, &presets, source);
                let physical = ButtonTrace {
                    held: source,
                    previous: source,
                    ..Default::default()
                };
                let output = manual_buttons(physical, consumed);
                assert_eq!(
                    output & source,
                    source,
                    "{LAYOUT:?} trigger={source:#x} selector-state={state} blocked={blocked}"
                );
                assert!(menu.preview_slot.is_none());
            }
        }
    }
}

#[test]
fn visible_menu_custom_dpad_works_without_modifier() {
    for slot in DPAD_SLOTS {
        let presets = fixture_presets(&format!(
            "[{FIXTURE_NAME}.{}.saved]\ndefault=true\nstart_delay=0\nactions=grab:4\n",
            slot.token()
        ));
        let mut menu = MenuSelection::new(&presets);
        toggle_battle_menu(&mut menu, &presets);
        let row = menu.row;
        let choices = menu.choices;
        let consumed = battle_input(&mut menu, &presets, slot.button());
        assert_eq!(menu.preview_slot, Some(slot));
        assert_eq!(menu.row, row);
        assert_eq!(menu.choices, choices);
        assert_ne!(consumed & slot.button(), 0);
        let revision = menu.revision;
        for _ in 0..120 {
            battle_input(&mut menu, &presets, slot.button());
            assert_eq!(menu.revision, revision);
        }
        assert!(!menu.recipe_editing && !menu.managing());
    }
}

#[test]
fn menu_navigation_dpad_requires_release_before_custom_action() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.dpad_down.saved]\ndefault=true\nstart_delay=0\nactions=grab:4\n[{FIXTURE_NAME}.l3.turbo]\nbuiltin=turbo_teabag\ndefault=true\n"));
    let mut menu = MenuSelection::new(&presets);
    let modifier = MAPPER_L;
    let down = kirby_assist_core::assistance::ledge_trap::DPAD_DOWN;
    toggle_battle_menu(&mut menu, &presets);
    assert!(!menu.menu_hidden);
    battle_input(&mut menu, &presets, modifier);
    let consumed = battle_input(&mut menu, &presets, modifier | down);
    assert_ne!(consumed & down, 0);
    assert_eq!(menu.row, MenuRow::Jump);
    assert!(menu.preview_slot.is_none());
    for _ in 0..10 {
        let consumed = battle_input(&mut menu, &presets, down);
        assert_ne!(consumed & down, 0);
        assert_eq!(menu.preview_slot, None);
    }
    battle_input(&mut menu, &presets, 0);
    battle_input(&mut menu, &presets, down);
    assert_eq!(menu.preview_slot, Some(PresetSlot::DpadDown));
    // Entering L navigation cancels the action before menu input owns the pad.
    battle_input(&mut menu, &presets, modifier);
    assert!(menu.preview_slot.is_none());
    menu.preview_slot = None;
    // L3 Turbo must not turn into the L ledge-assist role.
    battle_input(&mut menu, &presets, modifier);
    assert!(menu.ledge_held(LAYOUT.policy_buttons(modifier)));
    battle_input(&mut menu, &presets, TURBO_TRIGGER);
    assert!(!menu.ledge_held(LAYOUT.policy_buttons(TURBO_TRIGGER)));
}

#[test]
fn unassigned_dpad_passes_to_game_without_changing_the_open_menu() {
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    toggle_battle_menu(&mut menu, &presets);
    assert!(!menu.menu_hidden);
    battle_input(&mut menu, &presets, 0);
    let choices = menu.choices;
    let row = menu.row;
    for button in [MAPPER_DPAD_UP, MAPPER_DPAD_RIGHT, MAPPER_DPAD_DOWN, MAPPER_DPAD_LEFT] {
        battle_input(&mut menu, &presets, 0);
        assert_eq!(
            battle_input(&mut menu, &presets, button) & button,
            0
        );
        assert_eq!(menu.row, row);
        assert_eq!(menu.choices, choices);
    }
}

#[test]
fn r3_default_swaps_visible_menu_but_l_r3_only_navigates() {
    let presets = fixture_presets("");
    let mut menu = MenuSelection::new(&presets);
    let r3 = PresetSlot::R3.button();
    let modifier = MAPPER_L;
    toggle_battle_menu(&mut menu, &presets);
    let row = menu.row;
    battle_input(&mut menu, &presets, r3);
    assert!(menu.l_spacing_selected());
    assert_eq!(menu.row, row);
    assert!(!menu.button_menu && !menu.modes_menu);
    battle_input(&mut menu, &presets, r3);
    assert!(menu.l_spacing_selected(), "held R3 is one edge");
    battle_input(&mut menu, &presets, 0);
    let consumed = battle_input(&mut menu, &presets, modifier | r3);
    assert_ne!(consumed & r3, 0);
    assert!(
        !menu.recipe_editing,
        "outside Training modified R3 must not open an editor"
    );
    assert!(menu.l_spacing_selected(), "menu gesture cannot double-swap");
    battle_input(&mut menu, &presets, r3);
    assert!(menu.l_spacing_selected(), "page press remains quarantined");
    battle_input(&mut menu, &presets, 0);
    battle_input(&mut menu, &presets, r3);
    assert!(!menu.l_spacing_selected());
    assert!(!menu.button_menu, "bare R3 never changes page");
    battle_input(&mut menu, &presets, 0);
    let before = menu.choices;
    battle_input(&mut menu, &presets, PresetSlot::DpadUp.button());
    assert_eq!(menu.choices, before);
    assert!(!menu.l_spacing_selected(), "Up is normal");
}

#[test]
fn menu_explicit_r3_recipe_keeps_its_role_and_page_chord_never_starts_it() {
    let presets = fixture_presets(&format!("[{FIXTURE_NAME}.r3.mine]\ndefault=true\nstart_delay=0\nactions=grab:4\n"));
    let mut menu = MenuSelection::new(&presets);
    let r3 = PresetSlot::R3.button();
    let modifier = MAPPER_L;
    battle_input(&mut menu, &presets, 0);
    battle_input(&mut menu, &presets, r3);
    assert_eq!(menu.preview_slot, Some(PresetSlot::R3));
    assert!(!menu.l_spacing_selected());
    menu.preview_slot = None;
    battle_input(&mut menu, &presets, 0);
    let consumed = battle_input(&mut menu, &presets, modifier | r3);
    assert!(menu.preview_slot.is_none());
    assert_ne!(consumed & r3, 0);
    assert!(
        !menu.recipe_editing,
        "outside Training modified R3 must not open an editor"
    );
    assert!(!menu.l_spacing_selected());
}

#[test]
fn configured_short_hop_marks_only_an_existing_jump() {
    assert_eq!(
        mapped_short_hop(MAPPED_JUMP, true),
        MAPPED_JUMP | MAPPED_JUMP_MINI
    );
    assert_eq!(mapped_short_hop(MAPPED_JUMP, false), MAPPED_JUMP);
    assert_eq!(mapped_short_hop(0, true), 0);
    assert_eq!(mapped_short_hop(MAPPED_ATTACK, true), MAPPED_ATTACK);
}

#[test]
fn explicit_sequence_jump_survives_a_one_frame_native_pulse() {
    let jump = mapped_automatic_actions(0, MAPPER_X);
    assert_eq!(jump, MAPPED_JUMP);
    assert_eq!(mapped_short_hop(jump, true), MAPPED_JUMP | MAPPED_JUMP_MINI);
    assert_eq!(mapped_short_hop(jump, false), MAPPED_JUMP);
}

#[test]
fn controller_and_tap_jump_packets_preserve_short_hop_and_release_metadata() {
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    use kirby_assist_core::assistance::ledge_trap::InputTimeline;
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::config::settings::AssistSettings;
    for (actions, short) in [
        ("input:x:0:0:1,wait:2", true),
        ("controller_input:x:0:0:0:0:1,wait:2", true),
        ("controller_input:x:0:0:0:0:4,wait:2", false),
        ("controller_input:x+a:0:0:0:0:4,wait:2", true),
        ("tap:x:0:0:1:2:3", true),
        ("tap:x:0:0:2:2:4", false),
    ] {
        let catalog = Catalog::parse(&format!(
            "[{FIXTURE_NAME}.roll.test]\nstart_delay=0\nactions={actions}\n"
        ))
        .unwrap();
        let mut tape = InputTimeline::new(catalog.entries()[0].sequence, Default::default());
        let c = GameplayContext {
            gameplay: true,
            held: true,
            can_act: true,
            situation: situation::GROUND,
            status: status::WAIT,
            facing: 1.,
            motion_kind: 1,
            motion_rate: 1.,
            ..Default::default()
        };
        let out = tape.sample(AssistSettings::default(), c, None, None, 0.);
        assert_eq!(out.native_short_hop, short, "{actions}");
        let mapped = mapped_automatic_actions(0, out.requested);
        assert_ne!(mapped & MAPPED_JUMP, 0, "{actions}");
        assert_eq!(
            mapped_short_hop(mapped, out.native_short_hop) & MAPPED_JUMP_MINI != 0,
            short
        );
        let release = tape.sample(
            AssistSettings::default(),
            GameplayContext {
                motion_frame: 4.,
                ..c
            },
            None,
            None,
            0.,
        );
        assert!(!release.native_short_hop, "{actions}");
    }
}

#[test]
fn full_hop_does_not_inherit_native_mini_from_paired_buttons_or_history() {
    use kirby_assist_core::shared::native_input::{MAPPER_Y, MAPPER_ZL};
    // Y is a grab alias, so it must clear stale jump flags.
    assert_eq!(
        mapped_automatic_actions(MAPPED_JUMP | MAPPED_JUMP_MINI, MAPPER_Y),
        0
    );
    for requested in [MAPPER_X, MAPPER_ZL, MAPPER_X | MAPPER_ZL] {
        let jump = mapped_automatic_actions(MAPPED_JUMP | MAPPED_JUMP_MINI, requested);
        assert_eq!(mapped_short_hop(jump, false), MAPPED_JUMP);
        assert_eq!(mapped_short_hop(jump, true), MAPPED_JUMP | MAPPED_JUMP_MINI);
        assert_eq!(mapped_automatic_actions(jump, 0), 0);
    }
}

#[test]
fn partial_owner_release_cannot_be_repressed_by_a_competing_request() {
    use kirby_assist_core::shared::native_input::{MAPPER_B, MAPPER_ZR, selected_requests};
    assert_eq!(
        selected_requests(MAPPER_X, 0, MAPPER_X | MAPPER_B),
        MAPPER_B
    );
    assert_eq!(
        selected_requests(MAPPER_X, MAPPER_X, MAPPER_B),
        MAPPER_X | MAPPER_B
    );
    assert_eq!(selected_requests(MAPPER_ZR, 0, MAPPER_ZR), 0);
}

#[test]
fn consumed_vertical_stick_directions_stay_out_of_raw_mapper_history() {
    use kirby_assist_core::manual_controls::{ManualOverlay, TurboOutput};
    use kirby_assist_core::shared::native_input::{
        ButtonTrace, MAPPER_LEFT_STICK_DOWN, MAPPER_LEFT_STICK_UP,
    };
    for (y, direction) in [(1., MAPPER_LEFT_STICK_UP), (-1., MAPPER_LEFT_STICK_DOWN)] {
        let human = ButtonTrace {
            held: direction,
            previous: direction,
            ..Default::default()
        };
        let frame = ManualOverlay::default().apply_controls(
            human,
            [0., y],
            TurboOutput {
                stick: Some([0., y]),
            },
            direction,
            0,
            0,
        );
        assert_eq!(frame.stick, [0., y]);
        assert_eq!(frame.buttons.held & direction, 0);
        assert_eq!(frame.buttons.previous & direction, 0);
        assert_eq!(frame.buttons.pressed & direction, 0);
        assert_eq!(frame.buttons.released & direction, 0);
    }
}

#[test]
fn explicit_grab_clears_stale_attack_bits() {
    let stale = MAPPED_ATTACK | MAPPED_ATTACK_RAW;
    assert_eq!(
        mapped_literal_buttons(stale, MAPPER_R),
        MAPPED_CATCH | kirby_assist_core::shared::native_input::MAPPED_GUARD
    );
}

#[allow(dead_code)] // This replay samples the queue every frame, including gaps.
use crate::delay;

#[test]
fn queued_button_tapes_preserve_short_and_full_hop_edges() {
    use kirby_assist_core::config::settings::AssistSettings;
    use kirby_assist_core::fighters::native_states::{situation, status};
    use kirby_assist_core::assistance::ledge_trap::InputTimeline;
    use kirby_assist_core::sequence_config::Catalog;
    use kirby_assist_core::shared::observations::gameplay::GameplayContext;
    use std::collections::VecDeque;

    for (duration, short) in [(1u8, true), (4, false)] {
        let text = format!("[{FIXTURE_NAME}.roll.replay]\nstart_delay=20\nactions=controller_input:x:0:0:0:0:{duration},wait:2");
        let seq = Catalog::parse(&text).unwrap().entries()[0].sequence;
        for link in delay::links() {
            let mut tape = InputTimeline::new(seq, Default::default());
            let mut queue = VecDeque::from(vec![0; usize::from(link.delay)]);
            // Strict tapes must cancel if the press deadline went unobserved.
            // A missed release can only be delivered on the next actual poll.
            let press = 20 - link.delay;
            let missed = link.poll_count(press) == 0;
            let release = (press + duration..=26)
                .find(|&n| link.poll_count(n) != 0)
                .unwrap();
            let mut last = 0;
            for frame in 0..=26 {
                // A missed read holds the previous report. A stall can sample
                // it repeatedly, but the queue advances once per native step.
                for _ in 0..link.poll_count(frame) {
                    let ctx = GameplayContext {
                        can_act: true,
                        situation: situation::GROUND,
                        sequence_input_delay: link.delay.into(),
                        ..support::held_context(frame.into(), status::WAIT)
                    };
                    let out = tape.sample(AssistSettings::default(), ctx, None, None, 0.);
                    last = mapped_short_hop(
                        mapped_automatic_actions(0, out.requested),
                        out.native_short_hop,
                    );
                }
                queue.push_back(last);
                let delivered = queue.pop_front().unwrap();
                let active = !missed && (20..release + link.delay).contains(&frame);
                assert_eq!(
                    delivered & MAPPED_JUMP != 0,
                    active,
                    "{link:?} frame {frame}"
                );
                assert_eq!(delivered & MAPPED_JUMP_MINI != 0, active && short);
            }
            if missed {
                assert_eq!(tape.completion_reason(), Some("native_clock_gap"));
            }
        }
    }
}
