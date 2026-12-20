//! Exercise the production completion handler, including maintenance consuming
//! results before the next input poll. No native runtime or SD access.
use super::*;
use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::sequence_config::Sequence;
use kirby_assist_core::settings_menu::MenuRow;
use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
use kirby_assist_core::shared::native_input::MAPPER_L;
use kirby_assist_core::shared::native_input::MAPPER_Y;

#[test]
fn reaction_cache_publishes_new_recipe_on_the_revision_that_added_it() {
    use kirby_assist_core::policies::reaction_rules::AutomaticEvent;
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let presets = kirby_assist_core::fighters::fighter_profiles::presets::MenuPresets::EMPTY;
    let mut selection = MenuSelection::new(&presets);
    let mut cache = RuleCache::default();
    cache.refresh(kind, &mut selection, &presets);
    assert!(cache.get(kind, selection.recipe_revision).is_none());

    let saved = Catalog::parse(
        "[kirby.roll.new_read]\nstart_delay=0\nreaction=auto_roll:40:12\nactions=up_b:4\n",
    ).unwrap();
    selection.load_saved_recipes(&presets, &saved, kind);
    cache.refresh(kind, &mut selection, &presets);
    let rules = cache.get(kind, selection.recipe_revision).unwrap();
    assert!(rules.automatic_sequence(AutomaticEvent::Roll).is_some());
    let rules_ptr = rules as *const _;
    let recipe_revision = selection.recipe_revision;
    selection.view_changed();
    selection.content_changed();
    cache.refresh(kind, &mut selection, &presets);
    assert_eq!(selection.recipe_revision, recipe_revision);
    assert_eq!(cache.get(kind, recipe_revision).unwrap() as *const _, rules_ptr);
}

#[test]
fn training_handoff_reopens_a_navigable_quick_page() {
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let mut menu = SettingsMenu::default();
    let input = MenuInput {
        gameplay: true,
        fighter_kind: Some(kirby_assist_core::fighters::fighter_kinds::KIRBY),
        available: true,
        bindings_blocked: false,
        ..MenuInput::from_controller(&LiveConfig::default(), 0, true)
    };
    menu.input(input);
    for page in MenuSelection::PAGE_ORDER {
        let selection = menu.current_mut().unwrap();
        selection.set_training_category(page);
        selection.menu_action_cursor = Some(1);
        selection.menu_hidden = true;
        menu.request_open();
        menu.input(input);
        let selection = menu.current().unwrap();
        assert!(selection.quick_menu && !selection.menu_hidden);
        assert_eq!(selection.menu_action_cursor, None);
        assert!(selection.row_visible(selection.row));
        assert_eq!(selection.current_page(), u8::from(page == 1));
    }
}

#[test]
fn ready_go_local_route_activates_live_l_modes_and_passive_defense() {
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let layout = kirby_assist_core::shared::native_input::ControlLayout::Default;
    let mut menu = SettingsMenu::default();
    let gameplay =
        kirby_assist_core::runtime::session::battle_scope_active(true, Some(true), false, true);
    let mut input = MenuInput {
        available: true,
        gameplay,
        bindings_blocked: false,
        safety_jump: false,
        fighter_kind: Some(kirby_assist_core::fighters::fighter_kinds::KIRBY),
        buttons: 0,
        physical: 0,
        layout,
        base: AssistSettings::default(),
        mash_default: true,
        grab_default: true,
        tech_default: true,
        damage_defaults: [true; 2],
        training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    menu.input(input);
    assert!(menu.scope);
    let l = MAPPER_L;
    for (physical, spacing_selected, ledge_held, spacing_held) in [
        (0, false, false, false),
        (l, false, true, false),
        (0, false, false, false),
        (MENU_STICK_CLICK, true, false, false),
        (MENU_STICK_CLICK, true, false, false),
        (l, true, false, true),
        (0, true, false, false),
        (MENU_STICK_CLICK, false, false, false),
        (l, false, true, false),
        (0, false, false, false),
    ] {
        input.physical = physical;
        input.buttons = layout.policy_buttons(physical);
        menu.input(input);
        assert_eq!(menu.current().unwrap().l_spacing_selected(), spacing_selected);
        assert_eq!(menu.ledge_held, ledge_held);
        assert_eq!(menu.auto_spacing_held(), spacing_held);
        assert_eq!(menu.sequence_enabled(false), ledge_held);
        assert!(!menu.reserves_automatic_modes(), "the menu leaves reactions available");
        assert!(menu.auto_tech(false));
        assert_eq!(
            menu.damage_sticks(
                kirby_assist_core::fighters::fighter_kinds::KIRBY,
                input.damage_defaults
            ),
            [true; 2]
        );
    }
    assert!(!menu.ledge_held && !menu.auto_spacing_held());
    assert!(!menu.reserves_automatic_modes());
}

#[test]
fn saved_custom_buttons_rearm_after_browsing_navigation_and_respawn() {
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    let _guard = save_test_guard();
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let profile = PROFILES.get_or_init(FighterProfiles::default).profile(kind).unwrap();
    let mut source = String::new();
    for name in ["x", "y", "dpad_up", "dpad_down", "dpad_left", "dpad_right", "l3", "r3"] {
        source.push_str(&format!("[kirby.{name}.custom]\ndefault=true\nstart_delay=0\nactions=hold:a:3\n"));
    }
    let catalog = Catalog::parse(&source).unwrap();
    let config = LiveConfig::default();
    for training in [false, true] {
        let mut menu = SettingsMenu::default();
        let input = |physical| MenuInput {
            gameplay: true,
            fighter_kind: Some(kind),
            bindings_blocked: false,
            ..MenuInput::from_controller(&config, physical, training)
        };
        menu.input(MenuInput::from_controller(&config, 0, false));
        menu.input(input(0));
        menu.current_mut().unwrap().load_saved_recipes(&profile.menu_options, &catalog, kind);
        menu.begin_match();
        for slot in PresetSlot::BUTTONS {
            for key in [0, MAPPER_MINUS, 0, MAPPER_L, MAPPER_L | MENU_STICK_CLICK, MAPPER_L, 0, MAPPER_MINUS, 0] {
                menu.input(input(key));
                assert_eq!(menu.preview_slot(), None);
            }
            menu.invalidate();
            menu.input_retained_presentation(input(slot.button()));
            assert!(!menu.scope);
            assert_eq!(menu.binding_status(), "Waiting for local fighter");
            menu.input(input(slot.button()));
            assert_eq!(menu.preview_slot(), None, "held across respawn {slot:?}");
            menu.input(input(0));
            menu.input(input(slot.button()));
            assert_eq!(menu.preview_slot(), Some(slot), "training={training} {slot:?}");
            assert_eq!(menu.binding_status(), "Custom input active");
            assert!(!menu.current().unwrap().testing_sequence());
            let resolved = menu.settings(Some(kind), &config.assist);
            assert!(resolved.sequence_overrides[slot as usize].is_some());
            menu.finish_preview();
            menu.input(input(0));
        }
    }
}

#[test]
fn disabled_menu_leaves_minus_native_and_keeps_gameplay_bindings() {
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let mut menu = SettingsMenu::default();
    let config = LiveConfig::default();
    let sample = |menu: &mut SettingsMenu, physical| {
        let mut input = MenuInput::from_controller(&config, physical, true);
        input.fighter_kind = Some(kirby_assist_core::fighters::fighter_kinds::KIRBY);
        input.gameplay = true;
        input.bindings_blocked = false;
        menu.input_with_menu(input, false);
        assert!(menu.current().unwrap().menu_hidden);
        assert_eq!((menu.consumed | menu.builtin_consumed) & MAPPER_MINUS, 0);
    };
    sample(&mut menu, 0);
    menu.request_open();
    sample(&mut menu, MAPPER_MINUS);
    assert_ne!(menu.gameplay_buttons() & MAPPER_MINUS, 0);
    sample(&mut menu, 0);
    sample(&mut menu, MENU_STICK_CLICK);
    sample(&mut menu, MAPPER_L);
    assert!(menu.auto_spacing_held());
}

#[test]
fn auto_tilt_switch_controls_all_configured_directions() {
    let _guard = save_test_guard();
    let profiles = PROFILES.get_or_init(FighterProfiles::default);
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let presets = &profiles.profile(kind).unwrap().menu_options;
    let mut selection = MenuSelection::new(presets);
    selection.tuning.set("tilt_turn_down", "true").unwrap();
    selection.tuning.set("tilt_turn_forward", "false").unwrap();
    selection.tuning.set("tilt_turn_up", "true").unwrap();
    selection.show_modes();
    selection.row = MenuRow::TiltTurn;
    let mut menu = SettingsMenu::default();
    menu.kind = Some(kind);
    menu.scope = true;
    menu.selections.insert(kind, selection);

    let config = LiveConfig {
        auto_turn_tilts_active: true,
        auto_turn_tilts: TiltSettings { down: false, forward: true, up: false },
        ..LiveConfig::default()
    };
    let expected = TiltSettings { down: true, forward: false, up: true };
    assert_eq!(menu.posture_modes(&config).1, expected);

    let press = MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT;
    let selection = menu.current_mut().unwrap();
    selection.input(0, presets);
    selection.input(press, presets);
    assert_eq!(menu.posture_modes(&config).1, TiltSettings::default());

    let selection = menu.current_mut().unwrap();
    selection.input(0, presets);
    selection.input(press, presets);
    assert_eq!(menu.posture_modes(&config).1, expected);
}

#[test]
fn retained_presentation_dispatches_training_tuning_saves_without_gameplay_scope() {
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let profile = PROFILES.get().unwrap().profile(kind).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(3);
    selection.menu_hidden = false;
    let mut menu = SettingsMenu::default();
    menu.kind = Some(kind);
    menu.selections.insert(kind, selection);
    let mut input = MenuInput {
        available: true, gameplay: false, bindings_blocked: true, safety_jump: false,
        fighter_kind: Some(kind), buttons: 0, physical: 0,
        layout: kirby_assist_core::shared::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: false, grab_default: false,
        tech_default: false, damage_defaults: [false; 2], training: true,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    menu.input_retained_presentation(input);
    input.buttons = MAPPER_L;
    input.physical = input.buttons;
    menu.input_retained_presentation(input);
    let selection = menu.current_mut().unwrap();
    selection.menu_action_cursor = selection.menu_actions().iter().position(|action| *action == "Save fighter settings");
    assert!(selection.menu_action_cursor.is_some());
    struct ResetOperation;
    impl Drop for ResetOperation {
        fn drop(&mut self) {
            *save::TEST_OPERATION.lock().unwrap() = None;
        }
    }
    let _reset = ResetOperation;
    *save::TEST_OPERATION.lock().unwrap() = Some(|_| Ok(false));
    input.buttons |= MENU_STICK_CLICK;
    input.physical = input.buttons;
    menu.input_retained_presentation(input);
    input.buttons = MAPPER_L;
    input.physical = input.buttons;
    menu.input_retained_presentation(input);
    *save::TEST_OPERATION.lock().unwrap() = None;
    assert!(!menu.scope);
    let selection = menu.current().unwrap();
    assert!(!selection.tuning_save_requested);
    assert!(selection.save_status.as_deref().is_some_and(|status| status.starts_with("Saving")), "{:?}", selection.save_status);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while save::busy() {
        let _ = save::poll();
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[test]
fn retained_presentation_dispatches_tuning_saves_outside_training() {
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let profile = PROFILES.get().unwrap().profile(kind).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(3);
    selection.menu_hidden = false;
    let mut menu = SettingsMenu::default();
    menu.kind = Some(kind);
    menu.selections.insert(kind, selection);
    let mut input = MenuInput {
        available: true, gameplay: false, bindings_blocked: true, safety_jump: false,
        fighter_kind: Some(kind), buttons: 0, physical: 0,
        layout: kirby_assist_core::shared::native_input::ControlLayout::Default,
        base: AssistSettings::default(), mash_default: false, grab_default: false,
        tech_default: false, damage_defaults: [false; 2], training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    menu.input_retained_presentation(input);
    input.buttons = MAPPER_L;
    input.physical = input.buttons;
    menu.input_retained_presentation(input);
    let selection = menu.current_mut().unwrap();
    selection.menu_action_cursor = selection.menu_actions().iter().position(|action| *action == "Save fighter settings");
    assert!(selection.menu_action_cursor.is_some());
    struct ResetOperation;
    impl Drop for ResetOperation {
        fn drop(&mut self) {
            *save::TEST_OPERATION.lock().unwrap() = None;
        }
    }
    let _reset = ResetOperation;
    *save::TEST_OPERATION.lock().unwrap() = Some(|_| Ok(false));
    input.buttons |= MENU_STICK_CLICK;
    input.physical = input.buttons;
    menu.input_retained_presentation(input);
    input.buttons = MAPPER_L;
    input.physical = input.buttons;
    menu.input_retained_presentation(input);
    *save::TEST_OPERATION.lock().unwrap() = None;
    assert!(!menu.scope);
    let selection = menu.current().unwrap();
    assert!(!selection.tuning_save_requested);
    assert!(selection.save_status.as_deref().is_some_and(|status| status.starts_with("Saving")), "{:?}", selection.save_status);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while save::busy() {
        let _ = save::poll();
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
}

#[test]
fn copied_scene_permission_expires_and_defers_contended_publication() {
    let _guard = save_test_guard();
    observe_scene(Some(true), true);
    let now = std::time::Instant::now();
    let sample = scene_sample(now).unwrap();
    assert_eq!(sample.ready, Some(true));
    assert!(sample.training);
    assert!(scene_sample(now + std::time::Duration::from_millis(250)).is_none());
    let sample_lock = SCENE_SAMPLE.lock().unwrap();
    observe_scene(Some(false), false);
    assert!(scene_sample(now).is_none());
    drop(sample_lock);
    observe_scene(Some(false), false);
    let sample = scene_sample(std::time::Instant::now()).unwrap();
    assert_eq!(sample.ready, Some(false));
    assert!(!sample.training);
}

#[test]
fn match_entry_selection_and_reset_fit_the_native_callback_stack() {
    let profiles = std::sync::Arc::new(FighterProfiles::default());
    std::thread::Builder::new().stack_size(64 * 1024).spawn(move || {
        for kind in [6, 15, kirby_assist_core::fighters::fighter_kinds::LUCINA] {
            let profile = profiles.profile(kind).unwrap();
            let mut selection = new_selection_from_library(profile, kind, &AssistSettings::default(), true, true, None).unwrap();
            assert_eq!(selection.y_fighter_kind, kind);
            selection.begin_match();
            selection.input_with_permissions(0, &profile.menu_options, true, false);
            assert!(selection.menu_hidden);
        }
    }).unwrap().join().unwrap();
}

#[test]
fn initial_selection_defers_contended_catalog_and_retries_saved_defaults() {
    let profiles = FighterProfiles::default();
    let kind = kirby_assist_core::fighters::fighter_kinds::LUCINA;
    let profile = profiles.profile(kind).unwrap();
    let saved = std::sync::Mutex::new(Default::default());
    let library = saved.lock().unwrap();
    assert!(new_selection_from_library(
        profile,
        kind,
        &AssistSettings::default(),
        true,
        true,
        Some(&saved)
    )
    .is_none());
    drop(library);
    assert!(new_selection_from_library(
        profile,
        kind,
        &AssistSettings::default(),
        true,
        true,
        Some(&saved)
    )
    .is_some());
}

#[test]
fn missing_sequence_library_preserves_r3_mode_swap_for_counter_fighters() {
    let profiles = FighterProfiles::default();
    let kind = kirby_assist_core::fighters::fighter_kinds::LUCINA;
    let profile = profiles.profile(kind).unwrap();
    let mut selection =
        new_selection_from_library(profile, kind, &AssistSettings::default(), true, true, None)
            .unwrap();
    let presets = &profile.menu_options;
    selection.menu_hidden = true;
    selection.input(0, presets);
    selection.input(MENU_STICK_CLICK, presets);
    assert!(selection.l_spacing_selected());
    selection.input(MAPPER_L, presets);
    assert!(selection.auto_spacing_held());
    assert!(!selection.counter_held());
    selection.input(0, presets);
    assert_eq!(selection.input(MAPPER_Y, presets) & MAPPER_Y, 0);
    assert!(!selection.counter_held());
}

fn tap(selection: &mut MenuSelection, profiles: &FighterProfiles, buttons: u32) {
    let presets = &profiles.profile(15).unwrap().menu_options;
    selection.input(0, presets);
    let navigation = buttons & kirby_assist_core::shared::native_input::MAPPER_DPAD_BUTTONS != 0;
    selection.input(
        buttons
            | if (navigation && selection.recipe_editing) || buttons & MENU_STICK_CLICK != 0 {
                kirby_assist_core::shared::native_input::MAPPER_L
            } else {
                0
            },
        presets,
    );
}

fn select_action(selection: &mut MenuSelection, profiles: &FighterProfiles, label: &str) {
    let presets = &profiles.profile(15).unwrap().menu_options;
    selection.input(MAPPER_L, presets);
    selection.input(MAPPER_L | MENU_STICK_CLICK, presets);
    selection.input(MAPPER_L, presets);
    let index = selection
        .menu_actions()
        .iter()
        .position(|action| *action == label)
        .unwrap();
    for _ in 0..index {
        selection.input(
            MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_DOWN,
            presets,
        );
        selection.input(MAPPER_L, presets);
    }
    assert_eq!(
        selection.menu_action_cursor,
        Some(index),
        "action cursor for {label}"
    );
    selection.input(MAPPER_L | MENU_STICK_CLICK, presets);
    selection.input(MAPPER_L, presets);
}

#[test]
fn unavailable_menu_save_requests_are_rejected_before_capturing_recipe_jobs() {
    let _guard = save_test_guard();
    let profiles = FighterProfiles::default();
    let presets = &profiles.profile(15).unwrap().menu_options;
    {
        let mut selection = MenuSelection::new(presets);
        selection.row = MenuRow::Roll;
        selection.choices[PresetSlot::Roll as usize] = usize::MAX;
        selection.save_requested = true;
        selection.default_requested = true;
        request_saves(&mut selection, 15, presets, false);
        assert_eq!(
            selection.save_status.as_deref(),
            Some("Menu controller unavailable; reopen the menu to save")
        );
        assert!(
            !selection.save_requested
                && !selection.tuning_save_requested
                && !selection.default_requested
        );
        assert!(!save::busy());
        let revision = selection.revision;
        request_saves(&mut selection, 15, presets, false);
        assert_eq!(
            selection.revision, revision,
            "a handled request must not retry every poll"
        );
    }
}

fn prepared() -> (FighterProfiles, SettingsMenu, save::ResultMessage, Sequence) {
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(
            &Catalog::parse("[bowser.roll.saved]\nstart_delay=2\nactions=shield:4,grab\n").unwrap(),
        )
        .unwrap();
    let presets = &profiles.profile(15).unwrap().menu_options;
    let mut selection = MenuSelection::new(presets);
    selection.show();
    selection.row = MenuRow::Roll;
    select_action(&mut selection, &profiles, "Edit sequence");
    assert!(selection.recipe_editing);
    tap(
        &mut selection,
        &profiles,
        kirby_assist_core::manual_controls::DPAD_RIGHT,
    );
    select_action(&mut selection, &profiles, "Save sequence");
    assert!(
        selection.save_requested,
        "save failed: {:?}; row={:?}; editing={}",
        selection.save_status, selection.row, selection.recipe_editing
    );
    let sequence = selection
        .recipe_snapshot(presets, PresetSlot::Roll, 0)
        .unwrap();
    assert_eq!(sequence.start_delay, 3);
    let revision = selection.recipe_revision;
    let result = save::ResultMessage {
        kind: kirby_assist_core::fighters::fighter_kinds::BOWSER,
        slot: PresetSlot::Roll,
        index: 0,
        choice: Some("saved".into()),
        success: true,
        deleted: false,
        message: "Saved to sequences.txt (backup created)".into(),
        snapshot: Some((sequence, None)),
        tuning: None,
    };
    let menu = SettingsMenu {
        selections: [(15, selection)].into(),
        kind: Some(15),
        resolved: ResolvedSettings {
            recipe_revision: Some(revision),
            ..Default::default()
        },
        rules: RuleCache {
            stamp: Some((15, revision)),
            ..Default::default()
        },
        view_revision: Some(0),
        ..Default::default()
    };
    (profiles, menu, result, sequence)
}

#[test]
fn repository_lucina_and_kirby_keep_distinct_catalogs_and_l_mode_switching() {
    use kirby_assist_core::fighters::fighter_kinds;
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_L;
    use kirby_assist_core::shared::native_input::MAPPER_X;
    const MAPPER_R_STICK: u32 = MENU_STICK_CLICK;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../deployment/ultimate/kirby_assist");
    let (_, mut catalog) = kirby_assist_core::central_config::parse(
        &std::fs::read_to_string(root.join("configs.toml")).unwrap(),
    ).unwrap();
    for name in ["lucina", "kirby"] {
        catalog.merge(Catalog::parse_toml(&std::fs::read_to_string(
            root.join(format!("fighters/{name}.toml")),
        ).unwrap()).unwrap()).unwrap();
    }
    let mut profiles = FighterProfiles::default();
    catalog.validate(&profiles).unwrap();
    profiles.add_sequence_templates(&catalog.templates);
    profiles.add_sequence_choices(&catalog).unwrap();
    for kind in [fighter_kinds::LUCINA, fighter_kinds::KIRBY] {
        let profile = profiles.profile(kind).unwrap();
        let presets = &profile.menu_options;
        let mut selection = MenuSelection::new(presets);
        let sample = |selection: &mut MenuSelection, buttons| {
            route_input(
                selection,
                presets,
                MenuInput {
                    bindings_blocked: false,
                    safety_jump: false,
                    buttons,
                    physical: buttons,
                    layout: ControlLayout::Default,
                    training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
                },
            )
        };
        sample(&mut selection, 0);
        sample(&mut selection, MAPPER_L);
        assert!(selection.ledge_held(MAPPER_L));
        assert!(!selection.auto_spacing_held());
        sample(&mut selection, 0);
        sample(&mut selection, MAPPER_R_STICK);
        assert!(selection.l_spacing_selected());
        sample(&mut selection, MAPPER_R_STICK);
        assert!(
            selection.l_spacing_selected(),
            "held R3 must not repeatedly toggle"
        );
        sample(&mut selection, 0);
        sample(&mut selection, MAPPER_L);
        assert!(selection.auto_spacing_held());
        assert!(!selection.ledge_held(MAPPER_L));
        sample(&mut selection, 0);
        assert!(!selection.auto_spacing_held());
        sample(&mut selection, MAPPER_R_STICK);
        assert!(!selection.l_spacing_selected());
        if kind == fighter_kinds::LUCINA {
            sample(&mut selection, 0);
            assert_eq!(
                sample(&mut selection, MAPPER_X) & MAPPER_X,
                0,
                "X keeps its normal input"
            );
        }
        let resolved = profiles.settings_for_fighter(Some(kind), AssistSettings::default());
        assert_eq!(resolved.fighter_kind, kind);
    }
}

#[test]
fn gameplay_button_tapes_survive_non_training_menu_routing() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_X;
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(
            &Catalog::parse("[kirby.x.gameplay]\ndefault=true\nstart_delay=0\nactions=hold:a:4\n")
                .unwrap(),
        )
        .unwrap();
    let presets = &profiles
        .profile(kirby_assist_core::fighters::fighter_kinds::KIRBY)
        .unwrap()
        .menu_options;
    for training in [false, true] {
        let mut selection = MenuSelection::new(presets);
        selection.choices[PresetSlot::X as usize] = 0;
        let sample = |selection: &mut MenuSelection, buttons, blocked| {
            route_input(
                selection,
                presets,
                MenuInput {
                    bindings_blocked: blocked,
                    safety_jump: false,
                    buttons,
                    physical: buttons,
                    layout: ControlLayout::Default,
                    training,
                    ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
                },
            )
        };
        sample(&mut selection, 0, false);
        assert_ne!(sample(&mut selection, MAPPER_X, false) & MAPPER_X, 0);
        assert_eq!(
            selection.preview_slot,
            Some(PresetSlot::X),
            "gameplay tape lost with training={training}"
        );
        selection.preview_slot = None;
        sample(&mut selection, MAPPER_X, false);
        assert!(
            selection.preview_slot.is_none(),
            "holding must not restart a completed tape"
        );
        sample(&mut selection, 0, true);
        sample(&mut selection, MAPPER_X, true);
        assert!(
            selection.preview_slot.is_none(),
            "committed owners must block new tapes"
        );
    }
}

#[test]
fn unavailable_menu_samples_clear_routed_input_and_preserve_real_button_edges() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    let _guard = save_test_guard();
    let (_, mut menu, _, _) = prepared();
    menu.consumed = MAPPER_Y;
    menu.builtin_consumed = MAPPER_Y;
    menu.native_buttons = MAPPER_Y;
    menu.scope = true;
    menu.ledge_held = true;
    menu.input(MenuInput {
        available: false,
        gameplay: false,
        bindings_blocked: false,
        safety_jump: false,
        fighter_kind: Some(15),
        buttons: MAPPER_MINUS,
        physical: MAPPER_MINUS,
        layout: ControlLayout::Default,
        base: AssistSettings::default(),
        mash_default: false,
        grab_default: false,
        tech_default: false,
        damage_defaults: [false; 2],
        training: true,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    });
    assert_eq!(menu.consumed, 0);
    assert_eq!(menu.builtin_consumed, 0);
    assert_eq!(menu.native_buttons, MAPPER_MINUS);
    assert!(!menu.scope && !menu.ledge_held);
    let selection = menu.selections.get_mut(&15).unwrap();
    assert!(selection.preview_slot.is_none());
    let p = FighterProfiles::default();
    let options = &p.profile(15).unwrap().menu_options;
    let hidden = selection.menu_hidden;
    selection.input(MAPPER_MINUS, options);
    assert_eq!(
        selection.menu_hidden, hidden,
        "held passthrough Minus is not a new menu tap"
    );
}

#[test]
fn maintenance_acknowledgement_commits_the_first_edit_and_invalidates_runtime_caches() {
    let _guard = save_test_guard();
    let (profiles, mut menu, result, sequence) = prepared();
    menu.apply_save_result(result, Some(&profiles));
    assert!(menu.resolved.recipe_revision.is_none());
    assert!(menu.rules.stamp.is_none() && menu.view_revision.is_none());
    let presets = &profiles.profile(15).unwrap().menu_options;
    let selection = menu.selections.get_mut(&15).unwrap();
    assert_eq!(
        selection
            .choice(presets, PresetSlot::Roll, 0)
            .unwrap()
            .sequence,
        sequence
    );
    selection.input_with_editing(0, presets, false);
    selection.input_with_editing(0, presets, true);
    selection.show();
    selection.row = MenuRow::Roll;
    select_action(selection, &profiles, "Edit sequence");
    assert!(selection.recipe_editing);
    assert_eq!(
        selection.recipe_snapshot(presets, PresetSlot::Roll, 0),
        Some(sequence)
    );
    assert_eq!(
        selection
            .settings(presets, AssistSettings::default())
            .sequence_overrides[PresetSlot::Roll as usize],
        Some(sequence)
    );
}

#[test]
fn stale_completion_never_overwrites_a_newer_edit_or_a_different_recipe() {
    let _guard = save_test_guard();
    for wrong_identity in [false, true] {
        let (profiles, mut menu, mut result, sequence) = prepared();
        let presets = &profiles.profile(15).unwrap().menu_options;
        let selection = menu.selections.get_mut(&15).unwrap();
        tap(
            selection,
            &profiles,
            kirby_assist_core::manual_controls::DPAD_RIGHT,
        );
        let newer = selection
            .recipe_snapshot(presets, PresetSlot::Roll, 0)
            .unwrap();
        assert_eq!(newer.start_delay, 4);
        if wrong_identity {
            result.choice = Some("another_recipe".into());
        }
        menu.apply_save_result(result, Some(&profiles));
        let selection = menu.selections.get(&15).unwrap();
        assert_eq!(
            selection.recipe_snapshot(presets, PresetSlot::Roll, 0),
            Some(newer)
        );
        assert_eq!(
            selection
                .choice(presets, PresetSlot::Roll, 0)
                .unwrap()
                .sequence
                .start_delay,
            if wrong_identity {
                2
            } else {
                sequence.start_delay
            }
        );
        if !wrong_identity {
            assert!(selection.recipe_modified(PresetSlot::Roll));
            assert!(selection
                .save_status
                .as_deref()
                .unwrap()
                .contains("newer edits are unsaved"));
        }
    }
}

#[test]
fn confirmed_match_end_preserves_profiles_but_releases_actionable_metadata() {
    let _guard = save_test_guard();
    let (profiles, mut menu, result, _) = prepared();
    menu.apply_save_result(result, Some(&profiles));
    menu.resolved.preview = Some(PresetSlot::Roll);
    // This fixture's match guard is outside a battle; respawn deliberately
    // remains a separate deferred-cleanup path in production.
    assert!(!super::super::MASTER_IN_MATCH.load(std::sync::atomic::Ordering::Acquire));
    menu.end_match();
    assert!(menu.selections.contains_key(&15));
    assert!(menu.kind.is_none());
    assert!(!menu.scope && !menu.ledge_held);
    assert!(menu.selections[&15].preview_slot.is_none());
    assert!(menu.rules.rules.is_none() && menu.rules.stamp.is_none());
    assert!(menu.resolved.settings.is_none() && menu.resolved.choices.is_none());
    assert!(menu.resolved.recipe_revision.is_none() && menu.resolved.preview.is_none());
    assert!(menu.view_revision.is_none());
}

#[test]
fn appearance_no_longer_browses_another_fighter() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT;
    use kirby_assist_core::shared::native_input::MAPPER_L;
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let mut menu = SettingsMenu::default();
    let input = |buttons| MenuInput {
        available: true,
        gameplay: false,
        bindings_blocked: true,
        safety_jump: false,
        fighter_kind: None,
        buttons,
        physical: buttons,
        layout: ControlLayout::Default,
        base: AssistSettings::default(),
        mash_default: false,
        grab_default: false,
        tech_default: false,
        damage_defaults: [false; 2],
        training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    menu.input(input(0));
    let original = menu.kind;
    let selection = menu.current_mut().unwrap();
    selection.menu_hidden = false;
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance_row = 8;
    menu.input(input(MAPPER_L | MAPPER_DPAD_RIGHT));
    menu.input(input(0));
    assert_eq!(menu.kind, original);
    let selection = menu.current().unwrap();
    assert!(!selection
        .appearance_panel()
        .body
        .iter()
        .any(|line| line.contains("Browse fighter")));
    assert!(selection.appearance_page() && !selection.menu_hidden);
    assert_eq!(selection.appearance_row, 8);
    assert!(selection.dropdown_title().is_none());
    assert!(!menu.scope && !menu.ledge_held);
    assert!(selection.preview_slot.is_none());
}

#[test]
fn retained_appearance_adjustments_are_not_discarded_on_the_next_poll() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_DPAD_RIGHT;
    use kirby_assist_core::shared::native_input::MAPPER_L;
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let mut menu = SettingsMenu::default();
    let input = |buttons| MenuInput {
        available: true,
        gameplay: false,
        bindings_blocked: true,
        safety_jump: false,
        fighter_kind: None,
        buttons,
        physical: buttons,
        layout: ControlLayout::Default,
        base: AssistSettings::default(),
        mash_default: false,
        grab_default: false,
        tech_default: false,
        damage_defaults: [false; 2],
        training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    menu.input(input(0));
    let selection = menu.current_mut().unwrap();
    selection.menu_hidden = false;
    selection.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    selection.appearance_row = 1;
    menu.input_retained_presentation(input(0));
    menu.input_retained_presentation(input(MAPPER_L | MAPPER_DPAD_RIGHT));
    assert_eq!(menu.appearance.scale, 105);
    menu.input_retained_presentation(input(0));
    assert_eq!(menu.current().unwrap().appearance.scale, 105);
    assert!(!menu.scope && !menu.ledge_held);
}

#[test]
fn no_fighter_menu_preserves_selection_without_claiming_gameplay_scope() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    let _guard = save_test_guard();
    super::super::PROFILES.get_or_init(FighterProfiles::default);
    let mut menu = SettingsMenu::default();
    let input = |buttons| MenuInput {
        available: true,
        gameplay: true,
        bindings_blocked: false,
        safety_jump: false,
        fighter_kind: None,
        buttons,
        physical: buttons,
        layout: ControlLayout::Default,
        base: AssistSettings::default(),
        mash_default: false,
        grab_default: false,
        tech_default: false,
        damage_defaults: [false; 2],
        training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    menu.input(input(0));
    menu.input(input(MAPPER_MINUS));
    assert!(!menu.scope && !menu.ledge_held);
    let selection = menu.current().unwrap();
    assert!(!selection.menu_hidden);
    assert_ne!(menu.consumed & MAPPER_MINUS, 0);
    assert!(menu.scoped().is_none());

    menu.begin_match();
    let mut battle = input(0);
    battle.fighter_kind = Some(kirby_assist_core::fighters::fighter_kinds::YOSHI);
    menu.input(battle);
    assert!(menu.scope);
    assert_eq!(menu.kind, battle.fighter_kind);
    assert!(menu
        .for_fighter(kirby_assist_core::fighters::fighter_kinds::KIRBY)
        .is_none());
}

#[test]
fn retained_presentation_routes_menu_input_without_losing_selection_or_authorizing_gameplay() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    use kirby_assist_core::shared::native_input::MAPPER_DPAD_UP;
    use kirby_assist_core::shared::native_input::MAPPER_L;
    use kirby_assist_core::shared::native_input::MAPPER_MINUS;
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let (_, mut menu, _, _) = prepared();
    let input = |buttons| MenuInput {
        available: true,
        gameplay: false,
        bindings_blocked: true,
        safety_jump: false,
        fighter_kind: None,
        buttons,
        physical: buttons,
        layout: ControlLayout::Default,
        base: AssistSettings::default(),
        mash_default: false,
        grab_default: false,
        tech_default: false,
        damage_defaults: [false; 2],
        training: true,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    let selection = menu.selections.get(&15).unwrap();
    let choices = selection.choices;
    let recipe_revision = selection.recipe_revision;
    menu.input_retained_presentation(input(0));
    menu.input_retained_presentation(input(MAPPER_MINUS));
    assert_eq!(menu.kind, Some(15));
    assert_eq!(menu.selections[&15].choices, choices);
    assert_eq!(menu.selections[&15].recipe_revision, recipe_revision);
    assert!(!menu.scope && !menu.ledge_held);
    let selection = menu.selections.get_mut(&15).unwrap();
    selection.menu_hidden = false;
    selection.row = MenuRow::Neutral;
    selection.input_with_editing(
        0,
        &PROFILES.get().unwrap().profile(15).unwrap().menu_options,
        true,
    );
    selection.input_with_editing(
        MAPPER_L | MAPPER_DPAD_UP,
        &PROFILES.get().unwrap().profile(15).unwrap().menu_options,
        true,
    );
    let consumed = menu.input_retained_presentation(input(MAPPER_L | MAPPER_DPAD_UP));
    assert_ne!(consumed & MAPPER_DPAD_UP, 0);
    assert!(!menu.scope && !menu.ledge_held);
    assert!(menu.resolved.settings.is_none());
    assert!(menu.rules.rules.is_none());
}

#[test]
fn blocked_binding_starts_do_not_cancel_an_active_sequence_preview() {
    let _guard = save_test_guard();
    let (profiles, mut menu, _, _) = prepared();
    let selection = menu.selections.get_mut(&15).unwrap();
    selection.preview_slot = Some(PresetSlot::Roll);
    let options = &profiles.profile(15).unwrap().menu_options;
    route_input(
        selection,
        options,
        MenuInput {
            bindings_blocked: true,
            safety_jump: false,
            buttons: 0,
            physical: 0,
            layout: Default::default(),
            training: true,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
        },
    );
    assert_eq!(selection.preview_slot, Some(PresetSlot::Roll));
}

#[test]
fn browsing_recipe_editor_outside_training_cannot_start_playback() {
    let _guard = save_test_guard();
    let (profiles, mut menu, _, _) = prepared();
    let p = &profiles.profile(15).unwrap().menu_options;
    let selection = menu.selections.get_mut(&15).unwrap();
    selection.menu_hidden = false;
    selection.recipe_editing = true;
    selection.quick_menu = false;
    selection.row = MenuRow::Roll;
    let input = |buttons| MenuInput {
        bindings_blocked: true,
        safety_jump: false,
        buttons,
        physical: buttons,
        layout: Default::default(),
        training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    route_input(selection, p, input(0));
    route_input(
        selection,
        p,
        input(kirby_assist_core::shared::native_input::MAPPER_X),
    );
    assert!(selection.recipe_editing && selection.preview_slot.is_none());
    assert!(selection.menu_actions().contains(&"Save sequence"));
    assert!(!selection.menu_actions().contains(&"Test / stop sequence"));
}

#[test]
fn a_connected_menu_saves_recipe_edits_outside_training() {
    let _guard = save_test_guard();
    let (profiles, mut menu, _, expected) = prepared();
    let presets = &profiles.profile(15).unwrap().menu_options;
    let selection = menu.selections.get_mut(&15).unwrap();
    let sample = |buttons| MenuInput {
        bindings_blocked: true,
        safety_jump: false,
        buttons,
        physical: buttons,
        layout: Default::default(),
        training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
    };
    route_input(selection, presets, sample(0));
    selection.menu_action_cursor = selection.menu_actions().iter().position(|action| *action == "Save sequence");
    route_input(selection, presets, sample(MAPPER_L | MENU_STICK_CLICK));
    route_input(selection, presets, sample(MAPPER_L));
    assert!(selection.save_requested);

    struct ResetOperation;
    impl Drop for ResetOperation {
        fn drop(&mut self) {
            *save::TEST_OPERATION.lock().unwrap() = None;
        }
    }
    let _reset = ResetOperation;
    *save::TEST_OPERATION.lock().unwrap() = Some(|job| {
        assert_eq!(job.choice, "saved");
        assert_eq!(job.sequence.start_delay, 3);
        Ok(true)
    });
    request_saves(selection, 15, presets, true);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let result = loop {
        if let Some(result) = save::poll() {
            break result;
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert!(result.success, "{}", result.message);
    menu.apply_save_result(result, Some(&profiles));
    let selection = menu.current().unwrap();
    assert!(!selection.recipe_modified(PresetSlot::Roll));
    assert_eq!(selection.choice(presets, PresetSlot::Roll, 0).unwrap().sequence, expected);
    assert!(selection.preview_slot.is_none());
}

#[test]
fn fighter_switch_preserves_pending_edits_and_revokes_old_action_scope() {
    let _guard = save_test_guard();
    let (profiles, mut menu, result, sequence) = prepared();
    menu.scope = true;
    menu.ledge_held = true;
    menu.switch_fighter(0);
    assert!(menu.selections[&15].has_edits());
    menu.apply_save_result(result, Some(&profiles));
    let saved = &menu.selections[&15];
    assert!(!saved.recipe_modified(PresetSlot::Roll));
    assert_eq!(saved.recipe_snapshot(&profiles.profile(15).unwrap().menu_options, PresetSlot::Roll, 0), Some(sequence));
    assert_eq!(menu.kind, Some(0));
    assert!(!menu.scope && !menu.ledge_held);
    assert!(menu.rules.stamp.is_none() && menu.resolved.settings.is_none());
}

#[test]
fn every_training_editor_dispatches_menu_save_without_gameplay_input_permission() {
    use kirby_assist_core::shared::native_input::ControlLayout;
    static JOBS: std::sync::Mutex<Vec<(String, u16, bool)>> = std::sync::Mutex::new(Vec::new());
    fn record(job: &save::Job) -> Result<bool, String> {
        JOBS.lock().unwrap().push((
            job.choice.clone(),
            job.sequence.start_delay,
            job.tuning.is_some(),
        ));
        Ok(true)
    }
    struct Hook;
    impl Drop for Hook {
        fn drop(&mut self) {
            *save::TEST_OPERATION.lock().unwrap() = None;
        }
    }
    let _guard = save_test_guard();
    // A union of the host adapters' startup fixtures keeps their OnceLock
    // independent of test order. This instance loads its own editor records.
    let profiles=PROFILES.get_or_init(||{
        let c=Catalog::parse("[kirby.jump.first]\nstart_delay=0\nactions=short_hop\n[kirby.jump.second]\nstart_delay=0\nactions=nair\n[bowser.roll.roll]\nstart_delay=0\nreaction=auto_roll:30:12\nactions=up_b:4,drift:opponent:1:69\n[bowser.roll.spot]\nstart_delay=0\nreaction=auto_spot_dodge:25:10\nactions=up_b:4\n[bowser.roll.air]\nstart_delay=0\nreaction=auto_air_dodge:35:19\nactions=up_b:4\n[bowser.roll.dodge_grab]\nstart_delay=0\nreaction=auto_grab_dodged:25:10\nactions=up_b:4\n[yoshi.roll.custom_spot]\nstart_delay=0\nreaction=auto_spot_dodge:10:3\nactions=down_smash:1\n").unwrap();
        let mut p=FighterProfiles::default();p.add_sequence_choices(&c).unwrap();p
    });
    let presets = &profiles.profile(15).unwrap().menu_options;
    let rows = [
        MenuRow::Neutral,
        MenuRow::Jump,
        MenuRow::Roll,
        MenuRow::Attack,
        MenuRow::Drop,
        MenuRow::XSequence,
        MenuRow::YSequence,
        MenuRow::DpadUp,
        MenuRow::DpadDown,
        MenuRow::DpadLeft,
        MenuRow::DpadRight,
        MenuRow::L3Sequence,
        MenuRow::R3Sequence,
    ];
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
        source.push_str(&format!(
            "[bowser.{slot}.editor_save]\nstart_delay=2\nactions=shield:4,grab\n"
        ));
    }
    let events = [
        "auto_roll",
        "auto_spot_dodge",
        "auto_air_dodge",
        "auto_shield_grab",
        "auto_grab_dodged",
        "auto_shield_backup",
    ];
    for event in events {
        source.push_str(&format!(
            "[bowser.roll.{event}]\nstart_delay=0\nreaction={event}:10:12\nactions=up_b:4\n"
        ));
    }
    source.push_str("[bowser.x.builtin_normal]\nbuiltin=normal\n");
    let catalog = Catalog::parse(&source).unwrap();
    JOBS.lock().unwrap().clear();
    *save::TEST_OPERATION.lock().unwrap() = Some(record);
    let _hook = Hook;
    let sample = |menu: &mut SettingsMenu, buttons| {
        menu.input(MenuInput {
            available: true,
            gameplay: false,
            bindings_blocked: true,
            safety_jump: false,
            fighter_kind: Some(15),
            buttons,
            physical: buttons,
            layout: ControlLayout::Default,
            base: AssistSettings::default(),
            mash_default: true,
            grab_default: true,
            tech_default: true,
            damage_defaults: [false; 2],
            training: true,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
        });
    };
    let save_action = |menu: &mut SettingsMenu| {
        sample(menu, MAPPER_L);
        if menu.selections[&15].tuning_page {
            assert!(menu.selections[&15].tuning_row >= kirby_assist_core::fighters::fighter_tuning::COUNT);
            sample(menu, MAPPER_L | MENU_STICK_CLICK);
            sample(menu, MAPPER_L);
            assert!(menu.selections[&15].menu_action_cursor.is_none());
            sample(menu, MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_DOWN);
            sample(menu, MAPPER_L);
            assert!(menu.selections[&15].tuning_row < kirby_assist_core::fighters::fighter_tuning::COUNT);
        }
        sample(
            menu,
            MAPPER_L | MENU_STICK_CLICK,
        );
        sample(menu, MAPPER_L);
        let action = if menu.selections[&15].tuning_page {
            "Save fighter settings"
        } else {
            "Save sequence"
        };
        let index = menu.selections[&15]
            .menu_actions()
            .iter()
            .position(|label| *label == action)
            .expect("contextual Save action");
        for _ in 0..index {
            sample(
                menu,
                MAPPER_L | kirby_assist_core::shared::native_input::MAPPER_DPAD_DOWN,
            );
            sample(menu, MAPPER_L);
        }
        sample(menu, MAPPER_L | MENU_STICK_CLICK);
        sample(menu, MAPPER_L);
    };
    for (row, choice) in rows
        .into_iter()
        .map(|r| (r, "editor_save"))
        .chain(events.into_iter().map(|e| (MenuRow::Roll, e)))
        .chain([(MenuRow::XSequence, "builtin_normal")])
    {
        let mut selection = MenuSelection::new(presets);
        selection.load_saved_recipes(presets, &catalog, 15);
        selection.input_with_editing(0, presets, true);
        selection.show();
        selection.row = row;
        let slot = row.slot().unwrap();
        let index = (0..128)
            .find(|&i| {
                selection
                    .choice(presets, slot, i)
                    .is_some_and(|c| c.id == choice)
            })
            .unwrap();
        selection.choices[slot as usize] = index;
        select_action(&mut selection, profiles, "Edit sequence");
        assert!(selection.recipe_editing, "{row:?} / {choice}");
        let mut menu = SettingsMenu {
            kind: Some(15),
            selections: [(15, selection)].into(),
            ..Default::default()
        };
        let before = JOBS.lock().unwrap().len();
        save_action(&mut menu);
        let status = menu.selections[&15].save_status.as_deref().unwrap();
        // The fast host worker may finish during the release-input sample.
        assert!(
            status.starts_with("Saving now") || status.starts_with("Saved to fighter TOML"),
            "{row:?} / {choice}: {status}"
        );
        for _ in 0..2000 {
            menu.poll_save_result();
            if !save::busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(JOBS.lock().unwrap().len(), before + 1, "{row:?} / {choice}");
        assert!(!save::busy());
        assert_eq!(JOBS.lock().unwrap().last().unwrap().0, choice);
        // A held confirmation must not submit a second write after completion.
        sample(&mut menu, MAPPER_L | MENU_STICK_CLICK);
        assert_eq!(JOBS.lock().unwrap().len(), before + 1);
    }
    let mut selection = MenuSelection::new(presets);
    selection.input_with_editing(0, presets, true);
    selection.show();
    selection.set_training_category(3);
    selection.tuning.set("auto_walk_ledge_percent", "40").unwrap();
    let mut menu = SettingsMenu {
        kind: Some(15),
        selections: [(15, selection)].into(),
        ..Default::default()
    };
    save_action(&mut menu);
    let status = menu.selections[&15].save_status.as_deref().unwrap();
    assert!(
        status.starts_with("Saving now") || status.starts_with("Saved to fighter TOML"),
        "fighter settings: {status}"
    );
    for _ in 0..2000 {
        menu.poll_save_result();
        if !save::busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(JOBS.lock().unwrap().last().unwrap().2);
    assert!(!save::busy());
}

#[test]
fn retained_menu_applies_auto_mash_once_without_granting_gameplay_scope() {
    use kirby_assist_core::shared::native_input::{ControlLayout, MAPPER_DPAD_RIGHT};
    let _guard = save_test_guard();
    let kind = kirby_assist_core::fighters::fighter_kinds::KIRBY;
    let profile = PROFILES.get_or_init(FighterProfiles::default).profile(kind).unwrap();
    let mut selection = MenuSelection::new(&profile.menu_options);
    selection.set_training_category(2);
    selection.menu_hidden = false;
    selection.row = MenuRow::AutoMash;
    let mut menu = SettingsMenu::default();
    menu.kind = Some(kind);
    menu.selections.insert(kind, selection);
    for buttons in [0, MAPPER_L, MAPPER_L | MAPPER_DPAD_RIGHT, MAPPER_L | MAPPER_DPAD_RIGHT, 0] {
        menu.input_retained_presentation(MenuInput {
            available: true, gameplay: false, bindings_blocked: true, safety_jump: false,
            fighter_kind: Some(kind), buttons, physical: buttons, layout: ControlLayout::Default,
            base: AssistSettings::default(), mash_default: false, grab_default: false,
            tech_default: false, damage_defaults: [false; 2], training: false,
                ..MenuInput::from_controller(&LiveConfig::default(), 0, false)
        });
        assert!(!menu.scope && !menu.ledge_held);
    }
    assert!(menu.auto_mash(false));
}

#[test]
fn maintenance_deletion_cancels_once_when_gameplay_can_accept_it() {
    let _guard = save_test_guard();
    PROFILES.get_or_init(FighterProfiles::default);
    let (profiles, mut menu, mut result, _) = prepared();
    result.deleted = true;
    result.snapshot = None;
    menu.apply_save_result(result, Some(&profiles));
    let input = MenuInput {
        gameplay: true,
        fighter_kind: Some(15),
        available: true,
        bindings_blocked: false,
        ..MenuInput::from_controller(&LiveConfig::default(), 0, true)
    };
    menu.input(MenuInput { bindings_blocked: true, ..input });
    assert!(menu.recipe_deleted);
    assert!(menu.input(input));
    assert!(!menu.recipe_deleted);
    assert!(!menu.input(input));
}

#[test]
fn roster_picker_routes_edits_only_outside_gameplay_and_ignores_stale_requests() {
    use kirby_assist_core::shared::native_input::{MAPPER_MINUS, MAPPER_DPAD_DOWN};
    let _guard = save_test_guard();
    super::super::PROFILES.get_or_init(FighterProfiles::default);
    let mut menu = SettingsMenu::default();
    let input = |physical| MenuInput::from_controller(&LiveConfig::default(), physical, false);
    menu.input(input(0));
    menu.input(input(MAPPER_MINUS));
    let first = menu.kind.unwrap();
    let index = menu.current().unwrap().menu_actions().iter().position(|a| *a == "Change fighter").unwrap();
    let tap = |m: &mut SettingsMenu, button| {
        m.input(input(MAPPER_L));
        m.input(input(MAPPER_L | button));
        m.input(input(MAPPER_L));
    };
    tap(&mut menu, MENU_STICK_CLICK);
    for _ in 0..index { tap(&mut menu, MAPPER_DPAD_DOWN); }
    tap(&mut menu, MENU_STICK_CLICK);
    assert_eq!(menu.current().unwrap().dropdown_title(), Some("Fighter"));
    let roster = menu.current().unwrap().roster;
    assert_eq!(roster.len(), 90);
    let target = roster.iter().position(|&(kind, _)| kind != first).unwrap();
    for _ in 0..target { tap(&mut menu, MAPPER_DPAD_DOWN); }
    tap(&mut menu, MENU_STICK_CLICK);
    menu.input(input(0));
    assert_eq!(menu.kind, Some(roster[target].0));
    assert!(!menu.current().unwrap().menu_hidden);
    assert!(!menu.scope && !menu.ledge_held);
    tap(&mut menu, MENU_STICK_CLICK);
    for _ in 0..index { tap(&mut menu, MAPPER_DPAD_DOWN); }
    tap(&mut menu, MENU_STICK_CLICK);
    assert_eq!(menu.current().unwrap().dropdown_title(), Some("Fighter"));
    menu.input_retained_presentation(input(0));
    assert!(menu.current().unwrap().dropdown_title().is_none());
    assert!(menu.current().unwrap().menu_action_cursor.is_none());
    menu.current_mut().unwrap().fighter_request = Some(roster[target].0);
    let mut active = input(0);
    active.gameplay = true;
    active.fighter_kind = Some(first);
    menu.input(active);
    assert_eq!(menu.kind, Some(first));
    assert!(!menu.current().unwrap().menu_actions().contains(&"Change fighter"));
}

#[test]
fn batch_completion_preserves_newer_recipe_edits_before_tuning_completion() {
    let _guard = save_test_guard();
    for newer in [false, true] {
        let (profiles, mut menu, result, sequence) = prepared();
        let selection = menu.current_mut().unwrap();
        selection.tuning.set("auto_walk_ledge_percent", "40").unwrap();
        let tuning = selection.tuning;
        if newer {
            tap(selection, &profiles, kirby_assist_core::manual_controls::DPAD_RIGHT);
        }
        menu.pending_batch = Some(std::sync::Arc::new(vec![
            save::Job {
                kind: 15, slot: PresetSlot::Roll, index: 0, choice: "saved".into(),
                name: None, delete: false, make_default: false, allow_new: false,
                sequence, tuning: None,
            },
            save::Job {
                kind: 15, slot: PresetSlot::Neutral, index: 0, choice: String::new(),
                name: None, delete: false, make_default: false, allow_new: false,
                sequence: Sequence::default(), tuning: Some(tuning),
            },
        ]));
        menu.apply_save_result(result, Some(&profiles));
        let selection = menu.current().unwrap();
        assert_eq!(selection.saved_tuning, tuning);
        assert_eq!(selection.recipe_modified(PresetSlot::Roll), newer);
        assert_eq!(selection.has_edits(), newer);
        assert_eq!(selection.save_status.as_deref(), Some(if newer {
            "Fighter snapshots saved; newer edits are unsaved"
        } else {
            "Fighter edits saved"
        }));
        assert!(menu.pending_batch.is_none());
    }
}

#[test]
fn noncurrent_recipe_completion_keeps_the_newer_edits_warning() {
    let _guard = save_test_guard();
    let (profiles, mut menu, result, _) = prepared();
    let selection = menu.current_mut().unwrap();
    tap(selection, &profiles, kirby_assist_core::manual_controls::DPAD_RIGHT);
    selection.row = MenuRow::Jump;
    menu.apply_save_result(result, Some(&profiles));
    let selection = menu.current().unwrap();
    assert!(selection.recipe_modified(PresetSlot::Roll));
    assert_eq!(selection.save_status.as_deref(),
        Some("Roll: Saved earlier snapshot; newer edits are unsaved"));
}
