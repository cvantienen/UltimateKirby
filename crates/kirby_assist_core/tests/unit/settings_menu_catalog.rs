use super::*;
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::Catalog as FileCatalog;
use crate::shared::native_input::MAPPER_A as A;
use crate::shared::native_input::MAPPER_B as B;
use crate::shared::native_input::{MAPPER_X, MAPPER_ZL};
use crate::shared::native_input::MAPPER_Y as Y;
fn presets() -> MenuPresets {
    let file=FileCatalog::parse("[yoshi.neutral.alpha]\nname=Alpha\nstart_delay=0\nactions=a\n[yoshi.neutral.beta]\nname=Beta\nstart_delay=0\nactions=b\n").unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&file).unwrap();
    profiles.profile(5).unwrap().menu_options
}
fn run_action(menu: &mut MenuSelection, p: &MenuPresets, label: &str) {
    super::super::select_menu_action(menu, p, label, true);
}
fn tap(menu: &mut MenuSelection, p: &MenuPresets, button: u32) {
    let action = match button {
        B => Some(if menu.managing() {
            "Back"
        } else {
            "Manage recipe"
        }),
        A if menu.managing() => Some("Confirm selected item / erase character"),
        Y => Some(if menu.managing() {
            "Save name"
        } else {
            "Save sequence"
        }),
        MAPPER_X => Some(if menu.managing() {
            "Insert character"
        } else {
            "Test / stop sequence"
        }),
        MENU_STICK_CLICK => Some(if menu.recipe_editing {
            "Back"
        } else {
            "Edit sequence"
        }),
        _ => None,
    };
    if let Some(action) = action {
        run_action(menu, p, action);
    } else {
        menu.input(0, p);
        menu.input(MAPPER_L | MENU_STICK_CLICK | button, p);
    }
}
fn choose_short_hop(menu: &mut MenuSelection, presets: &MenuPresets) {
    run_action(menu, presets, "Confirm focused item");
    assert_eq!(menu.editor_tool_title(), Some("Attacks"));
    tap(menu, presets, crate::manual_controls::DPAD_RIGHT);
    assert_eq!(menu.editor_tool_title(), Some("Jumps"));
    run_action(menu, presets, "Confirm focused item");
}
fn menu(p: &MenuPresets) -> MenuSelection {
    let mut m = MenuSelection::new(p);
    m.show();
    m.input(0, p);
    m
}
#[test]
fn added_unsaved_recipes_can_be_switched_from_compact() {
    let p = presets();
    let mut m = menu(&p);
    m.row = MenuRow::Neutral;
    tap(&mut m, &p, MENU_STICK_CLICK);
    // Add using the same events as B -> Add -> A.
    let base_count = m.choice_position(&p, PresetSlot::Neutral).1;
    m.manage_input(
        &p,
        crate::shared::native_input::MAPPER_B,
        crate::shared::native_input::MAPPER_B,
    );
    m.catalog.as_mut().unwrap().mode = Mode::Actions(1);
    m.manage_input(
        &p,
        crate::shared::native_input::MAPPER_A,
        crate::shared::native_input::MAPPER_A,
    );
    let added = m.choices[PresetSlot::Neutral as usize];
    assert!(m.choice(&p, PresetSlot::Neutral, added).unwrap().allow_new);
    m.show_quick();
    let count = m.choice_position(&p, PresetSlot::Neutral).1;
    // The untouched blank template is hidden; the explicit new draft is visible.
    assert_eq!(count, base_count);
    let next = m.cycle_quick_choice(&p, PresetSlot::Neutral, true);
    assert_ne!(next, added);
    m.choices[PresetSlot::Neutral as usize] = next;
    assert_eq!(m.cycle_quick_choice(&p, PresetSlot::Neutral, false), added);
}
#[test]
fn diagnostic_add_and_duplicate_keep_other_option_indices_and_edits_stable() {
    let p = presets();
    let mut m = menu(&p);
    tap(&mut m, &p, B);
    tap(&mut m, &p, DPAD_DOWN);
    tap(&mut m, &p, A);
    assert!(m.recipe_editing);
    assert!(!m.managing());
    assert_eq!(m.choices[0], 3);
    assert_ne!(m.input(MAPPER_L, &p) & MENU_STICK_CLICK, 0); // navigation owns the stick click
    m.input(0, &p);
    choose_short_hop(&mut m, &p);
    let first_new = m.choices[0];
    let configured = m.settings(&p, AssistSettings::default()).sequence_overrides[0].unwrap();
    assert!(matches!(
        configured.actions(),
        [crate::sequence_config::Action::Input {
            buttons: MAPPER_X,
            ..
        }]
    ));
    m.manage_input(&p, B, B);
    tap(&mut m, &p, DPAD_DOWN);
    tap(&mut m, &p, DPAD_DOWN);
    tap(&mut m, &p, A);
    assert_eq!(m.choices[0], 4);
    assert_eq!(
        m.settings(&p, AssistSettings::default()).sequence_overrides[0]
            .unwrap()
            .actions(),
        configured.actions()
    );
    assert_ne!(
        m.choice(&p, PresetSlot::Neutral, first_new).unwrap().id,
        m.choice(&p, PresetSlot::Neutral, 4).unwrap().id
    );
    assert_eq!(m.choice(&p, PresetSlot::Neutral, 0).unwrap().id, "alpha");
    assert_eq!(m.choice(&p, PresetSlot::Neutral, 1).unwrap().id, "beta");
}
#[test]
fn duplicating_a_long_unicode_name_keeps_whole_characters_and_the_copy_suffix() {
    let name = "星".repeat(21);
    let file = FileCatalog::parse(&format!("[yoshi.neutral.stars]\nname={name}\nstart_delay=0\nactions=a\n")).unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&file).unwrap();
    let presets = &profiles.profile(5).unwrap().menu_options;
    let mut selection = menu(presets);
    run_action(&mut selection, presets, "Duplicate sequence");
    let copy = selection.choice(presets, PresetSlot::Neutral, selection.choices[0]).unwrap();
    assert_eq!(copy.name, format!("{} copy", "星".repeat(19)));
    assert!(!selection.save_requested);
}

#[test]
fn diagnostic_rename_changes_label_not_id_and_requires_explicit_file_save() {
    let p = presets();
    let mut m = menu(&p);
    tap(&mut m, &p, B);
    tap(&mut m, &p, A);
    tap(&mut m, &p, DPAD_DOWN);
    tap(&mut m, &p, Y);
    assert!(m.recipe_editing);
    assert_eq!(m.choice(&p, PresetSlot::Neutral, 0).unwrap().name, "Blpha");
    assert_eq!(m.choice(&p, PresetSlot::Neutral, 0).unwrap().id, "alpha");
    assert!(!m.save_requested);
    tap(&mut m, &p, Y);
    assert!(m.save_requested);
}
#[test]
fn diagnostic_delete_needs_confirmation_and_only_hides_after_successful_file_write() {
    let p = presets();
    let mut m = menu(&p);
    tap(&mut m, &p, B);
    for _ in 0..3 {
        tap(&mut m, &p, DPAD_DOWN);
    }
    tap(&mut m, &p, A);
    assert!(!m.delete_requested);
    assert!(m.managing());
    tap(&mut m, &p, A);
    assert!(m.delete_requested);
    assert!(m.choice(&p, PresetSlot::Neutral, 0).is_some());
    m.complete_recipe_deletion(&p, PresetSlot::Neutral, 0);
    assert!(m.choice(&p, PresetSlot::Neutral, 0).is_none());
    assert_eq!(m.choice(&p, PresetSlot::Neutral, 1).unwrap().id, "beta");
    assert_ne!(m.choices[0], 0);
    assert_eq!(m.choice_position(&p, PresetSlot::Neutral).1, 2);
}
#[test]
fn closing_or_match_reset_exits_manager_without_deleting_or_renaming() {
    let p = presets();
    let mut m = menu(&p);
    tap(&mut m, &p, B);
    assert!(m.managing());
    m.reset_inputs();
    assert!(!m.managing());
    assert!(!m.delete_requested);
    assert_eq!(m.choice(&p, PresetSlot::Neutral, 0).unwrap().name, "Alpha");
}
#[test]
fn empty_ness_and_falcon_catalogs_can_create_edit_preview_and_queue_a_recipe() {
    use crate::policies::ledge_trap::LedgeTrap;
    use crate::shared::observations::gameplay::GameplayContext;
    use crate::shared::observations::gameplay::Opponent;
    for kind in [10, 11] {
        let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
        let profile = profiles.profile(kind).unwrap();
        let presets = &profile.menu_options;
        assert!(presets.list(PresetSlot::Neutral).options.is_empty());
        let base = profile.apply(AssistSettings {
            enabled: true,
            ..AssistSettings::default()
        });
        assert!(base.enabled);
        let mut m = menu(presets);
        tap(&mut m, presets, B);
        tap(&mut m, presets, DPAD_DOWN);
        tap(&mut m, presets, A); // add a distinct editable draft
        choose_short_hop(&mut m, presets);
        let index = m.choices[0];
        let choice = m.choice(presets, PresetSlot::Neutral, index).unwrap();
        assert!(choice.allow_new);
        assert!(choice.name.starts_with("Neutral sequence"));
        assert!(
            !m.ledge_held(0) && m.preview_slot.is_none(),
            "a new recipe is idle until held or explicitly previewed"
        );
        tap(&mut m, presets, crate::shared::native_input::MAPPER_X); // explicit Test
        assert_eq!(m.preview_slot, Some(PresetSlot::Neutral));
        let settings = m.settings(presets, base);
        assert!(
            settings.enabled,
            "explicit test cannot depend on existing file rows"
        );
        let mut trap = LedgeTrap::default();
        trap.request_preview(PresetSlot::Neutral);
        let out = trap.sample(
            settings,
            0,
            GameplayContext {
                gameplay: true,
                held: true,
                facing: 1.,
                motion_rate: 1.,
                motion_kind: crate::shared::timing::motion_hash("wait"),
                ..GameplayContext::default()
            },
            Some(Opponent {
                id: 2,
                ..Opponent::default()
            }),
        );
        assert_ne!(out.requested & crate::shared::native_input::MAPPER_X, 0);
        m.preview_slot = None;
        tap(&mut m, presets, crate::shared::native_input::MAPPER_Y);
        assert!(m.save_requested);
        assert!(!m.settings(presets, AssistSettings { enabled: false, ..base }).enabled);
    }
}

#[test]
fn saved_custom_can_be_renamed_saved_again_and_deleted_without_restart() {
    use crate::sequence_config::persist;
    let source = "[yoshi.neutral.alpha]\nname=Alpha\nstart_delay=0\nactions=a\n[yoshi.neutral.beta]\nname=Beta\nstart_delay=0\nactions=b\n";
    let p = presets();
    let mut m = menu(&p);
    let slot = PresetSlot::Neutral;
    let index = p.list(slot).options.len(); // built-in Custom template
    m.choices[slot as usize] = index;
    tap(&mut m, &p, MENU_STICK_CLICK);
    tap(&mut m, &p, DPAD_DOWN);
    choose_short_hop(&mut m, &p);
    let sequence = m.settings(&p, AssistSettings::default()).sequence_overrides[0].unwrap();
    let added =
        persist::update_named(source, 5, slot, "menu_custom", sequence, true, None).unwrap();
    assert!(m.complete_recipe_save(&p, slot, index, sequence, None));
    assert!(!m.choice(&p, slot, index).unwrap().allow_new);
    m.manage_input(&p, B, B);
    tap(&mut m, &p, A); // rename
    tap(&mut m, &p, DPAD_DOWN); // change first letter
    tap(&mut m, &p, Y); // accept name, no automatic disk write
    assert!(!m.save_requested);
    let choice = m.choice(&p, slot, index).unwrap();
    assert_eq!(choice.id, "menu_custom");
    let renamed = persist::update_named(
        &added,
        5,
        slot,
        choice.id,
        sequence,
        choice.allow_new,
        m.name_override(slot, index),
    )
    .unwrap();
    let parsed = FileCatalog::parse(&renamed).unwrap();
    let entry = parsed
        .entries()
        .iter()
        .find(|e| e.choice == "menu_custom")
        .unwrap();
    assert_eq!(entry.sequence.actions(), sequence.actions());
    assert_eq!(entry.name.as_deref(), m.name_override(slot, index));
    assert!(m.complete_recipe_save(&p, slot, index, sequence, entry.name.as_deref()));
    m.manage_input(&p, B, B);
    for _ in 0..3 {
        tap(&mut m, &p, DPAD_DOWN);
    }
    tap(&mut m, &p, A); // ask to delete
    tap(&mut m, &p, A);
    assert!(
        m.delete_requested,
        "saved Custom is a real recipe, not an undeletable template"
    );
    let deleted = persist::delete(&renamed, 5, slot, "menu_custom", false).unwrap();
    assert!(
        deleted.starts_with(source),
        "unrelated choices remain byte-for-byte intact"
    );
    assert!(deleted[source.len()..].trim().is_empty());
    m.complete_recipe_deletion(&p, slot, index);
    let blank = m.choice(&p, slot, index).unwrap();
    assert!(blank.allow_new);
    assert_eq!(blank.id, "menu_custom");
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[0].is_none());
}

#[test]
fn saving_one_recipe_is_not_stale_after_renaming_another() {
    let p = presets();
    let mut m = menu(&p);
    let slot = PresetSlot::Neutral;
    let sequence = m.choice(&p, slot, 0).unwrap().sequence;
    let revision = m.recipe_revision;
    m.choices[0] = 1;
    tap(&mut m, &p, B);
    tap(&mut m, &p, A);
    tap(&mut m, &p, DPAD_DOWN);
    tap(&mut m, &p, Y);
    assert!(m.recipe_revision > revision);
    assert!(m.complete_recipe_save(&p, slot, 0, sequence, None));
    assert!(m.recipe_modified(slot)); // The renamed recipe is still selected.
    let mut older = sequence;
    older.start_delay += 1;
    assert!(!m.complete_recipe_save(&p, slot, 0, older, None));
}

#[test]
fn deleting_only_saved_custom_restores_an_empty_reusable_template() {
    let p = MenuPresets::EMPTY;
    let mut m = menu(&p);
    let slot = PresetSlot::Neutral;
    tap(&mut m, &p, MENU_STICK_CLICK);
    tap(&mut m, &p, DPAD_DOWN);
    choose_short_hop(&mut m, &p);
    let sequence = m.settings(&p, AssistSettings::default()).sequence_overrides[0].unwrap();
    assert!(m.complete_recipe_save(&p, slot, 0, sequence, None));
    assert!(!m.choice(&p, slot, 0).unwrap().allow_new);
    m.complete_recipe_deletion(&p, slot, 0);
    assert_eq!(m.choices[0], 0);
    assert!(m.choice(&p, slot, 0).unwrap().allow_new);
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[0].is_none());
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.recipe_editing);
}

#[test]
fn removing_a_button_recipe_never_binds_an_unrelated_action() {
    let p = MenuPresets::EMPTY;
    for slot in PresetSlot::BUTTONS {
        let mut m = MenuSelection::new(&p);
        let original = m.choices[slot as usize];
        let index = slot.templates();
        m.catalog_mut().drafts.insert((slot as usize, index), catalog::Draft {
            id: "saved".into(),
            sequence: editor::RecipeEditor::custom(),
            ..Default::default()
        });
        m.choices[slot as usize] = index;
        m.complete_recipe_deletion(&p, slot, index);
        assert_eq!(m.choices[slot as usize], original, "{slot:?}");
        m.refresh_native_bindings(&p);
        assert_eq!(m.builtin_consumed & slot.button() != 0, slot == PresetSlot::R3);
    }
}

#[test]
fn catalog_semantic_rows_preserve_markers_utf8_and_delete_names() {
    let p = presets();
    let mut m = menu(&p);
    m.catalog_mut().mode = Mode::Actions(2);
    let panel = m.recipe_panel(&p);
    assert_eq!(panel.focus, Some(2));
    assert!(panel.source_owned);
    assert_eq!(panel.body[2], "> Duplicate sequence");
    assert_eq!(panel.rows[2].widget, PanelWidget::Action { label: "Duplicate sequence".into() });

    m.catalog_mut().open_rename("é: A+[B]");
    let panel = m.recipe_panel(&p);
    assert_eq!(panel.body[0], "[é]: A+[B]");
    assert_eq!(panel.rows[0].widget, PanelWidget::Field { label: "Name".into(), value: "é: A+[B]".into() });
    assert_eq!(panel.rows[1].widget, PanelWidget::Field { label: "Character".into(), value: "1/8  é".into() });
    assert_eq!(panel.body.len(), panel.rows.len());
    assert_eq!(m.catalog.as_ref().unwrap().lines(), m.catalog.as_ref().unwrap().panel().into_lines());

    m.catalog_mut().mode = Mode::Delete;
    let panel = m.recipe_panel(&p);
    assert_eq!(panel.body, ["Delete sequence"]);
    assert_eq!(panel.rows[0].widget, PanelWidget::Field { label: "Delete option".into(), value: "Alpha".into() });
}

#[test]
fn reloading_saved_templates_keeps_one_editable_choice_per_file_id() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    let saved = FileCatalog::parse_toml(
        "[yoshi.neutral.menu_custom]\nstart_delay=0\nactions='a'\n\
         [yoshi.x.menu_custom]\nstart_delay=0\nactions='b'\n\
         [yoshi.x.universal_b_reverse]\nstart_delay=0\nactions='wait:4'\n",
    ).unwrap();
    m.load_saved_recipes(&p, &saved, 5);
    for (slot, id) in [
        (PresetSlot::Neutral, "menu_custom"),
        (PresetSlot::X, "menu_custom"),
        (PresetSlot::X, "universal_b_reverse"),
    ] {
        let indices: Vec<_> = m.all_choices(&p, slot)
            .filter(|&i| m.choice_labels(&p, slot, i).unwrap().0 == id)
            .collect();
        assert_eq!(indices.len(), 1, "{slot:?} {id}");
        let choice = m.choice(&p, slot, indices[0]).unwrap();
        assert!(!choice.allow_new);
        assert_eq!(Some(choice.sequence), saved.find(5, slot, id));
    }
    assert_eq!(m.choices[PresetSlot::X as usize], PresetSlot::X.default_index(0));
}

#[test]
fn list_manager_explicit_default_requests_a_save_without_changing_the_recipe() {
    use crate::shared::native_input::*;
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles
        .add_sequence_choices(
            &crate::sequence_config::Catalog::parse(
                "[kirby.neutral.first]\nstart_delay=0\nactions=grab\n",
            )
            .unwrap(),
        )
        .unwrap();
    let p = profiles.profile(6).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    m.show();
    m.choices[PresetSlot::Neutral as usize] = 0;
    m.input(0, &p);
    m.input(0, &p);
    m.manage_input(&p, MAPPER_B, MAPPER_B);
    for _ in 0..4 {
        m.input(0, &p);
        m.input(MAPPER_L | MENU_STICK_CLICK | DPAD_DOWN, &p);
    }
    super::super::select_menu_action(&mut m, &p, "Confirm selected item / erase character", true);
    assert!(
        m.default_requested && m.save_requested && !m.delete_requested,
        "{:?}",
        m.recipe_panel(&p).into_lines()
    );
    assert_eq!(
        m.choice(&p, PresetSlot::Neutral, m.choices[0]).unwrap().id,
        "first"
    );
    m.input(0, &p);
    assert!(!m.default_requested && !m.save_requested);
}

fn rename(name: &str) -> Catalog {
    let mut c = Catalog {
        mode: Mode::Actions(0),
        ..Default::default()
    };
    c.input(A, A, name);
    c
}
fn run_rename_picker_action(m: &mut MenuSelection, p: &MenuPresets) {
    super::super::select_menu_action(m, p, "Alphabet / term picker", true);
}

#[test]
fn rename_picker_switch_invalidates_menu_content_without_editing_recipe() {
    let p = MenuPresets::EMPTY;
    let mut m = MenuSelection::new(&p);
    m.show();
    m.row = MenuRow::DpadDown;
    m.choices[PresetSlot::DpadDown as usize] = PresetSlot::BUTTON_CUSTOM_OFFSET;
    m.catalog_mut().mode = Mode::Name {
        text: b"Name".to_vec(),
        cursor: 0,
        picker: NamePicker::Alphabet,
    };
    m.input(0, &p);
    let recipes = m.recipe_revision;
    for expected in ["predefined term", "letter"] {
        let before = m.content_revision;
        run_rename_picker_action(&mut m, &p);
        assert_ne!(m.content_revision, before);
        assert_eq!(m.recipe_revision, recipes);
        assert!(m.recipe_panel(&p).into_lines().join(" ").contains(expected));
        let after = m.content_revision;
        m.input(MAPPER_L, &p);
        m.input(0, &p);
        assert_eq!(m.content_revision, after);
    }
}

fn accepted(c: &mut Catalog) -> String {
    match c.input(Y, Y, "") {
        Event::Rename(n) => n,
        _ => panic!("expected a valid name"),
    }
}
#[test]
fn accepting_a_unicode_name_preserves_it_and_cursor_edits_whole_characters() {
    let name = "Shield → Up-B / café";
    assert_eq!(accepted(&mut rename(name)), name);
    let mut c = rename("A→é");
    c.input(DPAD_RIGHT, DPAD_RIGHT, "");
    assert!(c.lines()[1].contains("[→]"));
    c.input(A, A, "");
    assert_eq!(accepted(&mut c), "Aé");
    let mut c = rename("é");
    c.input(A, A, "");
    assert_eq!(accepted(&mut c), "é");
}
#[test]
fn rename_inserts_at_cursor_obeys_byte_limit_and_ignores_held_direction_on_confirm() {
    let mut c = rename("AB");
    c.input(MAPPER_X, MAPPER_X, "");
    assert!(c.lines()[1].contains("A[ ]B"));
    c.input(DPAD_DOWN, DPAD_DOWN, "");
    let expected = match &c.mode {
        Mode::Name { text, .. } => String::from_utf8(text.clone()).unwrap(),
        _ => panic!(),
    };
    let Event::Rename(actual) = c.input(Y | DPAD_DOWN, Y, "") else {
        panic!()
    };
    assert_eq!(actual, expected);
    let name = "é".repeat(32);
    let mut c = rename(&name);
    c.input(MAPPER_X, MAPPER_X, "");
    assert_eq!(accepted(&mut c), name);
    let mut c = rename(&"é".repeat(33));
    assert_eq!(accepted(&mut c), name);
}
#[test]
fn predefined_term_picker_replaces_the_name_and_cycles() {
    let mut c = rename("Custom");
    c.input(MAPPER_ZL, MAPPER_ZL, "");
    assert!(c.lines()[2].contains("predefined term"));
    c.input(DPAD_DOWN, DPAD_DOWN, "");
    assert_eq!(accepted(&mut c), NAME_TERMS[0]);

    let mut c = rename(NAME_TERMS[0]);
    c.input(MAPPER_ZL, MAPPER_ZL, "");
    c.input(DPAD_UP, DPAD_UP, "");
    assert_eq!(accepted(&mut c), *NAME_TERMS.last().unwrap());
}
