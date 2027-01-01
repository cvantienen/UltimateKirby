use super::*;
use crate::settings_menu::tests::{FIXTURE_KIND, FIXTURE_NAME};
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::{toml_format::persist, Catalog};
fn tap(m: &mut MenuSelection, p: &MenuPresets, b: u32) {
    let list = m.mode_rule_list && !m.recipe_editing;
    if list && b == MAPPER_X {
        let row = m.rule_group();
        m.mode_rule_cursor = m.mode_entries(p, row).len();
    }
    let action = match b {
        MENU_STICK_CLICK => Some(if list {
            "Confirm focused item"
        } else if m.recipe_editing {
            "Back"
        } else {
            "Open rule list"
        }),
        MAPPER_A if list => Some("Confirm focused item"),
        MAPPER_X if list => Some("Confirm focused item"),
        MAPPER_Y => Some("Save sequence"),
        MAPPER_B => Some("Back"),
        _ => None,
    };
    if let Some(action) = action {
        super::super::select_menu_action(m, p, action, true);
    } else {
        m.input(0, p);
        m.input(MAPPER_L | MENU_STICK_CLICK | b, p);
    }
}
#[test]
fn mode_rule_addition_bounds_retained_deleted_drafts() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.open_mode_list(MenuRow::AutoReact);
    let slot = PresetSlot::AutoReact;
    let limit = slot.max_choices() * 2;
    menu.catalog_mut().drafts.insert(
        (slot as usize, limit - 2),
        catalog::Draft {
            deleted: true,
            ..Default::default()
        },
    );
    menu.add_mode_rule(&presets, MenuRow::AutoReact, &menu.mode_entries(&presets, MenuRow::AutoReact));
    assert!(menu.recipe_editing);
    assert_eq!(menu.choices[slot as usize], limit - 1);
    menu.catalog_mut()
        .drafts
        .get_mut(&(slot as usize, limit - 1))
        .unwrap()
        .deleted = true;
    menu.editor = None;
    menu.recipe_editing = false;
    menu.mode_rule_list = true;
    let revision = menu.recipe_revision;
    let drafts = menu.catalog.as_ref().unwrap().drafts.len();
    menu.add_mode_rule(&presets, MenuRow::AutoReact, &menu.mode_entries(&presets, MenuRow::AutoReact));
    assert_eq!(menu.catalog.as_ref().unwrap().drafts.len(), drafts);
    assert_eq!(menu.recipe_revision, revision);
    assert!(!menu.recipe_editing);
    assert!(menu.save_status.as_ref().unwrap().contains("restart"));
}

#[test]
fn leaving_the_rule_editor_restores_bindings_and_keeps_the_draft() {
    let presets = MenuPresets::default();
    let mut menu = MenuSelection::new(&presets);
    menu.input(0, &presets);
    menu.set_training_category(2);
    menu.menu_hidden = false;
    let choices = menu.choices;
    menu.open_mode_list(MenuRow::AutoReact);
    menu.add_mode_rule(&presets, MenuRow::AutoReact, &menu.mode_entries(&presets, MenuRow::AutoReact));
    assert!(menu.recipe_editing && menu.assist_rule_page());
    for slot in PresetSlot::MANUAL {
        assert_eq!(menu.choices[slot as usize], choices[slot as usize]);
    }
    let slot = menu.row.slot().unwrap();
    let index = menu.choices[slot as usize];
    let draft = menu.recipe_snapshot(&presets, slot, index);
    crate::settings_menu::tests::page_input(&mut menu, &presets, MAPPER_ZL, true);
    assert_eq!(menu.training_category, 1);
    assert!(menu.dropdown_title().is_none());
    assert!(!menu.assist_rule_page() && !menu.mode_rule_list);
    assert_eq!(menu.choices, choices);
    assert_eq!(menu.recipe_snapshot(&presets, slot, index), draft);
    assert!(!menu.recipe_editing);
    assert!(!menu.display_rows().is_empty());
}

#[test]
fn rules_are_separate_sorted_and_idle_list_does_not_rebuild() {
    let source = &format!("[{FIXTURE_NAME}.roll.manual]\nstart_delay=0\ndefault=true\nactions=grab:4\n\
         [{FIXTURE_NAME}.auto_react.oos]\nstart_delay=0\nreaction=auto_shield_grab:12:18\nactions=up_special:4\n\
         [{FIXTURE_NAME}.auto_react.regrab]\nstart_delay=0\nreaction=auto_shield_backup:18:30\nactions=down_smash:4\n\
         [{FIXTURE_NAME}.auto_react.late]\nstart_delay=0\nreaction=auto_spot_dodge:20:18\nactions=grab:4\n\
         [{FIXTURE_NAME}.auto_react.first]\nstart_delay=0\nreaction=auto_roll:12:18\nactions=up_special:4\n");
    let catalog = crate::sequence_config::Catalog::parse(source).unwrap();
    let p = FighterProfiles::with_catalog(&catalog).profile(FIXTURE_KIND).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    for slot in PresetSlot::MANUAL {
        for i in m.visible_choices(&p, slot) {
            assert!(!m.recipe_snapshot(&p, slot, i).unwrap().reaction.active());
        }
    }
    assert_eq!(m.resolve_reactions(&p).unwrap().len, 4);
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides
        [PresetSlot::AutoReact as usize]
        .is_none());
    let original = m.choices;
    m.show_modes();
    m.row = MenuRow::AutoReact;
    open_rules(&mut m, &p);
    let panel = m.recipe_panel(&p);
    assert!(panel.body[0].starts_with("Roll / "));
    assert!(panel.body[1].starts_with("Enemy spot dodge / "));
    let revision = m.revision;
    for _ in 0..60 {
        m.input(0, &p);
    }
    assert_eq!(m.revision, revision);
    tap(&mut m, &p, crate::shared::native_input::MAPPER_A);
    assert!(m.recipe_editing);
    assert!(m
        .recipe_snapshot(&p, PresetSlot::AutoReact, m.choices[PresetSlot::AutoReact as usize])
        .unwrap()
        .reaction
        .active());
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[PresetSlot::AutoReact as usize].is_none());
    m.preview_slot = Some(PresetSlot::AutoReact);
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[PresetSlot::AutoReact as usize].is_some());
    m.preview_slot = None;
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[PresetSlot::AutoReact as usize].is_none());
    assert!(!m.recipe_panel(&p).header.join(" ").contains("roster avg"));
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, MAPPER_B);
    assert_eq!(m.choices, original);
    assert!(m.modes_menu);
}
/// Constructs the oos rule and duplicate keep their family and never enter ledge choices.
#[test]
fn new_oos_rule_and_duplicate_keep_their_family_and_never_enter_ledge_choices() {
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    m.show_modes();
    m.row = MenuRow::OutOfShield;
    open_rules(&mut m, &p);
    tap(&mut m, &p, MAPPER_X);
    let i = m.choices[PresetSlot::AutoReact as usize];
    assert_eq!(
        m.recipe_snapshot(&p, PresetSlot::AutoReact, i)
            .unwrap()
            .reaction
            .trigger,
        Trigger::AutoShieldGrab
    );
    assert!(m.visible_choices(&p, PresetSlot::AutoReact).is_empty());
    assert!(m.draft(PresetSlot::Attack, i).is_none());
    assert!(m
        .recipe_snapshot(&p, PresetSlot::AutoReact, i)
        .unwrap()
        .actions()
        .iter()
        .any(|a| *a != crate::sequence_config::Action::Empty));
    assert!(!m
        .recipe_panel(&p)
        .footer
        .join(" ")
        .contains("R3: Back to modes"));
}
#[test]
fn r3_edits_menu_responses_cycles_them_and_restores_manual_choices() {
    let text = &format!("[{FIXTURE_NAME}.roll.manual]\nstart_delay=0\ndefault=true\nactions=grab:4\n\
         [{FIXTURE_NAME}.auto_react.first]\nstart_delay=0\nreaction=auto_roll:20:18\nactions=down_smash:4\n\
         [{FIXTURE_NAME}.auto_react.second]\nstart_delay=0\nreaction=auto_spot_dodge:20:18\nactions=up_special:4\n");
    let profiles = FighterProfiles::with_catalog(&crate::sequence_config::Catalog::parse(text).unwrap());
    let p = profiles.profile(FIXTURE_KIND).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    m.show();
    m.modes_menu = true;
    m.row = MenuRow::AutoReact;
    let original = m.choices;
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, crate::shared::native_input::MAPPER_A);
    assert!(m.recipe_editing);
    assert!(m.auto_react);
    assert_eq!(m.row, MenuRow::AutoReactRecipe);
    let first = m.choices[PresetSlot::AutoReact as usize];
    tap(&mut m, &p, MAPPER_B);
    tap(&mut m, &p, DPAD_DOWN);
    tap(&mut m, &p, MAPPER_A);
    assert_eq!(m.row, MenuRow::AutoReactRecipe);
    assert_ne!(m.choices[PresetSlot::AutoReact as usize], first);
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, MAPPER_B);
    assert!(m.modes_menu);
    assert_eq!(m.row, MenuRow::AutoReact);
    assert_eq!(m.choices, original);
}
#[test]
fn leaving_rule_list_restores_only_the_reaction_cursor() {
    let p = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&p);
    let auto = PresetSlot::AutoReact as usize;
    let roll = PresetSlot::Roll as usize;
    menu.choices[auto] = 3;
    menu.open_mode_list(MenuRow::AutoReact);
    menu.choices[auto] = 0;
    menu.choices[roll] = 1;
    assert_eq!(menu.restore_mode_choices(), Some(MenuRow::AutoReact));
    assert_eq!(menu.choices[auto], 3);
    assert_eq!(menu.choices[roll], 1);
}

#[test]
fn empty_mode_creates_tagged_draft_and_minus_preserves_manual_defaults() {
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    m.show();
    m.modes_menu = true;
    m.row = MenuRow::OutOfShield;
    let original = m.choices;
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, MAPPER_X);
    assert!(m.recipe_editing && m.tuning_toggle(MenuRow::OutOfShield).unwrap());
    let slot = m.row.slot().unwrap();
    let c = m.choice(&p, slot, m.choices[slot as usize]).unwrap();
    assert!(c.allow_new);
    assert_eq!(c.sequence.reaction.trigger, Trigger::AutoShieldGrab);
    tap(&mut m, &p, MAPPER_MINUS);
    assert!(m.menu_hidden);
    for manual in PresetSlot::MANUAL {
        assert_eq!(m.choices[manual as usize], original[manual as usize]);
    }
    assert!(
        m.choice(&p, slot, m.choices[slot as usize])
            .unwrap()
            .allow_new
    );
}
#[test]
fn shield_events_share_the_right_menu_and_save_roundtrip() {
    let source = &format!("[{FIXTURE_NAME}.auto_react.oos]\nstart_delay=0\nreaction='auto_shield_grab:22:12'\nactions='input:r:0:0:4'\n\
         [{FIXTURE_NAME}.auto_react.spot]\nstart_delay=0\nreaction='auto_shield_backup:30:12'\nactions='up_special:4'\n");
    let c = Catalog::parse_toml(source).unwrap();
    let p = FighterProfiles::with_catalog(&c).profile(FIXTURE_KIND).unwrap().menu_options;
    let m = MenuSelection::new(&p);
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 2);
    assert_eq!(m.mode_entries(&p, MenuRow::AutoReact).len(), 2);
    for e in c.entries() {
        let saved = persist::update(source, FIXTURE_KIND, e.slot, &e.choice, e.sequence, false).unwrap();
        let round = Catalog::parse_toml(&saved).unwrap();
        assert_eq!(
            round
                .entries()
                .iter()
                .find(|r| r.choice == e.choice)
                .unwrap()
                .sequence
                .reaction,
            e.sequence.reaction
        );
    }
}

fn open_rules(m: &mut MenuSelection, p: &MenuPresets) {
    super::super::select_menu_action(m, p, "Open rule list", true);
}

fn local_action(menu: &mut MenuSelection, presets: &MenuPresets, label: &str, training: bool) {
    menu.input_with_permissions(0, presets, true, training);
    if !menu.menu_actions().contains(&label) {
        let group = MenuSelection::action_group(label).unwrap();
        local_action(menu, presets, group, training);
        let cursor = menu.command_labels().iter().position(|item| item == label).unwrap();
        for _ in 0..cursor {
            menu.input_with_permissions(MAPPER_L | DPAD_RIGHT, presets, true, training);
            menu.input_with_permissions(MAPPER_L, presets, true, training);
        }
        menu.input_with_permissions(MAPPER_L | MENU_STICK_CLICK, presets, true, training);
        menu.input_with_permissions(MAPPER_L, presets, true, training);
        return;
    }
    let controls = menu.menu_actions();
    menu.input_with_permissions(MAPPER_L | MENU_STICK_CLICK, presets, true, training);
    menu.input_with_permissions(MAPPER_L, presets, true, training);
    let index = controls.iter().position(|action| *action == label).unwrap();
    if controls.len() == 1 { return; }
    for _ in 0..index {
        menu.input_with_permissions(MAPPER_L, presets, true, training);
        menu.input_with_permissions(MAPPER_L | DPAD_RIGHT, presets, true, training);
    }
    menu.input_with_permissions(MAPPER_L, presets, true, training);
    menu.input_with_permissions(MAPPER_L | MENU_STICK_CLICK, presets, true, training);
    menu.input_with_permissions(MAPPER_L, presets, true, training);
}

#[test]
fn compact_rule_launcher_returns_to_the_page_it_opened_from() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.show();
    menu.set_training_category(MenuSelection::APPEARANCE_CATEGORY);
    assert!(menu.appearance_page());
    assert!(!menu.assist_rule_page());

    menu.input_with_permissions(0, &presets, true, false);
    assert!(!menu.menu_actions().contains(&"Open rule list"));
    for key in [MAPPER_ZL, MAPPER_ZL] {
        menu.input_with_permissions(MAPPER_L | key, &presets, true, false);
        menu.input_with_permissions(MAPPER_L, &presets, true, false);
    }
    assert!(menu.modes_menu);
    local_action(&mut menu, &presets, "Open rule list", false);
    assert!(menu.mode_rule_list);
    let panel = menu.recipe_panel(&presets);
    assert_eq!(panel.body.len(), Trigger::AUTO_EVENTS.len());
    assert!(panel.body.iter().all(|label| label.starts_with("Add ")));
    assert!(menu.editor.is_none());
    menu.input_with_permissions(MAPPER_L, &presets, true, false);
    local_action(&mut menu, &presets, "Back", false);
    assert!(menu.modes_menu && !menu.assist_rule_page());
}

#[test]
fn each_reaction_row_opens_its_own_editor_and_returns_to_assistance() {
    let presets = MenuPresets::EMPTY;
    for (index, trigger) in Trigger::AUTO_EVENTS.into_iter().enumerate() {
        let mut menu = MenuSelection::new(&presets);
        menu.show();
        menu.set_training_category(2);
        local_action(&mut menu, &presets, "Open rule list", false);
        for _ in 0..index {
            menu.input_with_permissions(MAPPER_L, &presets, true, false);
            menu.input_with_permissions(MAPPER_L | DPAD_DOWN, &presets, true, false);
        }
        let panel = menu.recipe_panel(&presets);
        assert_eq!(panel.focus, Some(index));
        assert_eq!(panel.body[index], format!("Add {}", trigger.auto_name()));
        menu.input_with_permissions(MAPPER_L, &presets, true, false);
        local_action(&mut menu, &presets, "Confirm focused item", false);
        assert!(menu.recipe_editing);
        assert_eq!(menu.row, MenuRow::AutoReactRecipe);
        let slot = menu.row.slot().unwrap();
        assert_eq!(slot, PresetSlot::AutoReact);
        let recipe = menu.recipe_snapshot(&presets, slot, menu.choices[slot as usize]).unwrap();
        assert_eq!(recipe.reaction.trigger, trigger);
        local_action(&mut menu, &presets, "Back", false);
        assert!(menu.mode_rule_list);
        menu.input_with_permissions(MAPPER_L, &presets, true, false);
        local_action(&mut menu, &presets, "Back", false);
        assert!(menu.modes_menu && !menu.assist_rule_page());
    }
}

#[test]
fn local_rules_can_be_added_saved_and_deleted_with_preview_gated_to_training() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.show_modes();
    menu.row = MenuRow::OutOfShield;
    local_action(&mut menu, &presets, "Open rule list", false);
    menu.input_with_permissions(MAPPER_L, &presets, true, false);
    local_action(&mut menu, &presets, "Confirm focused item", false);
    let slot = PresetSlot::AutoReact;
    let index = menu.choices[slot as usize];
    assert!(menu.recipe_editing);
    assert!(!menu.menu_actions().contains(&"Test / stop sequence"));
    assert!(menu.runtime_recipe_snapshot(&presets, slot, index).is_none());

    menu.input_with_permissions(0, &presets, true, false);
    menu.input_with_permissions(MAPPER_L | DPAD_RIGHT, &presets, true, false);
    let draft = menu.recipe_snapshot(&presets, slot, index).unwrap();
    assert_eq!(draft.start_delay, 1);
    local_action(&mut menu, &presets, "Test / stop sequence", true);
    assert_eq!(menu.preview_slot, Some(slot));
    assert_eq!(menu.settings(&presets, AssistSettings::default()).sequence_overrides[slot as usize], Some(draft));
    menu.input_with_permissions(0, &presets, true, false);
    assert!(menu.recipe_editing && menu.preview_slot.is_none() && menu.cancel_pending);

    local_action(&mut menu, &presets, "Save sequence", false);
    assert!(menu.save_requested);
    let name = menu.name_override(slot, index).unwrap().to_owned();
    assert!(menu.complete_recipe_save(&presets, slot, index, draft, Some(&name)));
    assert_eq!(menu.runtime_recipe_snapshot(&presets, slot, index), Some(draft));

    local_action(&mut menu, &presets, "Delete rule", false);
    local_action(&mut menu, &presets, "Confirm selected item / erase character", false);
    assert!(menu.delete_requested);
    menu.complete_recipe_deletion(&presets, slot, index);
    assert!(menu.mode_rule_list && !menu.recipe_editing);
    assert!(menu.mode_entries(&presets, MenuRow::OutOfShield).is_empty());
}

#[test]
fn all_auto_recipes_share_a_list_and_keep_fallback_grab_tuning() {
    let mut text = String::new();
    for t in Trigger::AUTO_EVENTS {
        text.push_str(&format!(
            "[{FIXTURE_NAME}.auto_react.{}]\nstart_delay=0\nreaction={}:35:24\nactions={}\n",
            t.token(),
            t.token(),
            if t == Trigger::AutoShieldGrab {
                "input:r:0:0:4"
            } else {
                "up_special:4"
            }
        ));
    }
    let c = crate::sequence_config::Catalog::parse(&text).unwrap();
    let p = FighterProfiles::with_catalog(&c).profile(FIXTURE_KIND).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);

    m.y_fighter_kind = FIXTURE_KIND;
    m.show_modes();
    m.input(0, &p);
    assert_eq!(m.mode_entries(&p, MenuRow::AutoReact).len(), 6);
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 2);
    assert_eq!(m.mode_entries(&p, MenuRow::GrabDodge).len(), 1);
    assert!(m.tuning_visible(crate::fighters::fighter_tuning::GRAB_DODGE_LOOKAHEAD));
    let r = m.resolve_reactions(&p).unwrap();
    assert_eq!(r.len, 6);
    for (i, t) in Trigger::AUTO_EVENTS.iter().enumerate() {
        assert_eq!(r.simple_sequence(i).unwrap().reaction.trigger, *t);
    }
    for row in [MenuRow::AutoReact, MenuRow::OutOfShield, MenuRow::GrabDodge] {
        m.restore_mode_choices();
        m.show_modes();
        m.row = row;
        m.input(0, &p);
        open_rules(&mut m, &p);
        assert!(m.mode_rule_list && !m.tuning_page);
        let entries = m.mode_entries(&p, row);
        let n = entries.len();
        m.mode_rule_cursor = n;
        m.add_mode_rule(&p, row, &entries);
        assert_eq!(
            m.mode_entries(&p, row).len(),
            n,
            "cannot add a duplicate event"
        );
    }
}
#[test]
fn add_missing_auto_event_stays_inactive_until_actions_are_configured() {
    let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    let p = profiles.profile(FIXTURE_KIND).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);

    m.y_fighter_kind = FIXTURE_KIND;
    m.open_mode_list(MenuRow::AutoReact);
    m.mode_rule_cursor = 4;
    m.add_mode_rule(&p, MenuRow::AutoReact, &m.mode_entries(&p, MenuRow::AutoReact));
    let r = m.resolve_reactions(&p).unwrap();
    assert!(r.simple_sequence(4).is_none());
    let slot = m.row.slot().unwrap();
    let s = m
        .recipe_snapshot(&p, slot, m.choices[slot as usize])
        .unwrap();
    assert_eq!(s.reaction.trigger, Trigger::AutoGrabDodged);
    assert_eq!(s.len, 0);
    assert!(m.recipe_editing && !m.mode_rule_list);
}
#[test]
fn automatic_menu_opens_configured_grab_lists() {
    let mut text = String::new();
    for event in ["auto_roll", "auto_spot_dodge", "auto_air_dodge"] {
        text.push_str(&format!(
            "[{FIXTURE_NAME}.auto_react.{event}]\nstart_delay=0\nreaction={event}:80:30\nactions=up_special:4\n"
        ));
    }
    let catalog = crate::sequence_config::Catalog::parse(&text).unwrap();
    let p = FighterProfiles::with_catalog(&catalog).profile(FIXTURE_KIND).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);

    m.y_fighter_kind = FIXTURE_KIND;
    m.show_modes();
    m.input(0, &p);
    assert_eq!(m.resolve_reactions(&p).unwrap().len, 3);
    m.row = MenuRow::AutoReact;
    open_rules(&mut m, &p);
    assert!(m.mode_rule_list);
    assert_eq!(m.mode_entries(&p, MenuRow::AutoReact).len(), 3);
    m.restore_mode_choices();
    m.show_modes();
    m.row = MenuRow::OutOfShield;
    m.input(0, &p);
    open_rules(&mut m, &p);
    assert!(!m.tuning_page);
    assert!(m.mode_rule_list);
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 0);
}

#[test]
fn new_non_grab_events_start_blank_across_the_roster() {
    let profiles = FighterProfiles::default();
    for profile in profiles.all_profiles() {
        let kind = profile.fighter_kind;
        let p = profile.menu_options;
        for event in 0..6 {
            let mut m = MenuSelection::new(&p);

            m.y_fighter_kind = kind;
            m.open_mode_list(MenuRow::AutoReact);
            m.mode_rule_cursor = event;
            m.add_mode_rule(&p, MenuRow::AutoReact, &m.mode_entries(&p, MenuRow::AutoReact));
            let rules = m.resolve_reactions(&p).unwrap();
            let grab = event == 3;
            assert_eq!(
                rules.simple_sequence(event).is_some(),
                grab,
                "kind {kind}, event {event}"
            );
            let slot = m.row.slot().unwrap();
            let draft = m
                .recipe_snapshot(&p, slot, m.choices[slot as usize])
                .unwrap();
            if grab {
                assert!(matches!(
                    draft.actions(),
                    [crate::sequence_config::Action::Input {
                        buttons: crate::shared::native_input::MAPPER_R,
                        ..
                    }]
                ));
            } else {
                assert_eq!(draft.len, 0);
                assert!(m.recipe_input_error(&p).is_some());
            }
        }
    }
}

#[test]
fn new_rule_keeps_sparse_draft_indices_and_skips_deleted_id_collisions() {
    let p = MenuPresets::default();
    let mut m = MenuSelection::new(&p);
    let slot = PresetSlot::AutoReact;
    let next = p.list(slot).options.len() + slot.templates() + 20;
    m.catalog_mut().drafts.insert(
        (slot as usize, next - 1),
        catalog::Draft {
            id: format!("assist_auto_shield_grab_{next}"),
            deleted: true,
            ..Default::default()
        },
    );
    m.catalog_mut().drafts.insert(
        (PresetSlot::Roll as usize, next + 100),
        catalog::Draft::default(),
    );
    m.open_mode_list(MenuRow::OutOfShield);
    m.add_mode_rule(&p, MenuRow::OutOfShield, &m.mode_entries(&p, MenuRow::OutOfShield));
    assert_eq!(m.choices[slot as usize], next);
    assert_eq!(
        m.draft(slot, next).unwrap().id,
        format!("assist_auto_shield_grab_{}", next + 1)
    );
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 1);
}

#[test]
fn conflicting_draft_suspends_only_the_ambiguous_event() {
    let catalog = Catalog::parse(
        &format!("[{FIXTURE_NAME}.auto_react.first]\nreaction=auto_roll:40:12\nstart_delay=0\nactions=up_special:4\n\
         [{FIXTURE_NAME}.auto_react.second]\nreaction=auto_spot_dodge:35:12\nstart_delay=0\nactions=up_special:4\n"),
    ).unwrap();
    let p = FighterProfiles::with_catalog(&catalog).profile(FIXTURE_KIND).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    let slot = PresetSlot::AutoReact;
    let duplicate = m.recipe_snapshot(&p, slot, 0).unwrap();
    let index = m.choice_end(&p, slot);
    m.catalog_mut().drafts.insert(
        (slot as usize, index),
        catalog::Draft {
            id: "duplicate".into(),
            sequence: duplicate,
            new: true,
            ..Default::default()
        },
    );
    let rules = m.resolve_reactions(&p).unwrap();
    assert!(rules.simple_sequence(0).is_none());
    assert!(rules.simple_sequence(1).is_some());
    assert_eq!(rules.len, 1);
}

#[test]
fn rule_list_requires_a_fresh_direction_after_navigation_begins() {
    let p = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&p);
    menu.set_training_category(2);
    menu.open_mode_list(MenuRow::AutoReact);
    menu.input(0, &p);
    menu.input(DPAD_DOWN, &p);
    for _ in 0..120 {
        menu.input(MAPPER_L | DPAD_DOWN, &p);
        assert_eq!(menu.mode_rule_cursor, 0);
    }
    menu.input(MAPPER_L, &p);
    menu.input(MAPPER_L | DPAD_DOWN, &p);
    assert_eq!(menu.mode_rule_cursor, 1);
}

#[test]
fn battle_start_restores_manual_choices_without_reopening_rule_actions() {
    let p = MenuPresets::default();
    let mut menu = MenuSelection::new(&p);
    menu.set_training_category(2);
    let choices = menu.choices;
    menu.open_mode_list(MenuRow::AutoReact);
    menu.add_mode_rule(&p, MenuRow::AutoReact, &menu.mode_entries(&p, MenuRow::AutoReact));
    menu.menu_action_cursor = Some(2);
    menu.begin_match();
    assert_eq!(menu.choices, choices);
    assert!(!menu.recipe_editing && !menu.assist_rule_page());
    assert!(menu.menu_action_cursor.is_none() && menu.menu_hidden);
    menu.input(0, &p);
    menu.input(MAPPER_MINUS, &p);
    assert_eq!(menu.row, MenuRow::Neutral);
    assert!(!menu.modes_menu && !menu.menu_hidden);
}
