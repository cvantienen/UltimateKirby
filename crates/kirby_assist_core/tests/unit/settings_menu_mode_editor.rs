use super::*;
use crate::fighters::fighter_profiles::FighterProfiles;
use crate::sequence_config::{persist, Catalog};
use crate::shared::native_input::MAPPER_R;
fn tap(m: &mut MenuSelection, p: &MenuPresets, b: u32) {
    let list = m.mode_rule_list && !m.recipe_editing;
    if list && (b == MAPPER_ZL || b == MAPPER_ZR) {
        m.mode_list_input(p, b, b);
        return;
    }
    if list && b == MAPPER_X {
        let row = m.mode_editor_origin.as_ref().unwrap().0;
        m.mode_rule_cursor = m.mode_entries(p, row).len();
    }
    let action = match b {
        value if value == MAPPER_R | DPAD_RIGHT => Some("Next rule"),
        value if value == MAPPER_R | DPAD_LEFT => Some("Previous rule"),
        MENU_STICK_CLICK => Some(if list {
            "Confirm focused item"
        } else if m.recipe_editing {
            "Back"
        } else {
            "Open rule list"
        }),
        MAPPER_A if list => Some("Confirm focused item"),
        MAPPER_X if list => Some("Confirm focused item"),
        MAPPER_Y => Some(if list {
            "Manage focused rule"
        } else {
            "Save sequence"
        }),
        MENU_L3 if !list && !m.recipe_editing => Some("Open rule list"),
        MAPPER_B | MENU_L3 => Some("Back"),
        _ => None,
    };
    if let Some(action) = action {
        super::super::select_menu_action(m, p, action, true);
    } else {
        let b = if b == MAPPER_ZR {
            MAPPER_R | DPAD_DOWN
        } else if b == MAPPER_ZL {
            MAPPER_R | DPAD_UP
        } else {
            b
        };
        m.input(0, p);
        m.input(MAPPER_L | MENU_STICK_CLICK | b, p);
    }
}
#[test]
fn mode_rule_addition_bounds_retained_deleted_drafts() {
    let presets = MenuPresets::EMPTY;
    let mut menu = MenuSelection::new(&presets);
    menu.open_mode_list(&presets, MenuRow::RollRules);
    let slot = PresetSlot::Roll;
    let limit = slot.max_choices() * 2;
    menu.catalog_mut().drafts.insert(
        (slot as usize, limit - 2),
        catalog::Draft {
            deleted: true,
            ..Default::default()
        },
    );
    menu.add_mode_rule(&presets, MenuRow::RollRules);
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
    menu.add_mode_rule(&presets, MenuRow::RollRules);
    assert_eq!(menu.catalog.as_ref().unwrap().drafts.len(), drafts);
    assert_eq!(menu.recipe_revision, revision);
    assert!(!menu.recipe_editing);
    assert!(menu.save_status.as_ref().unwrap().contains("restart"));
}

#[test]
fn leaving_rule_editor_for_categories_restores_bindings_and_releases_rule_context() {
    let presets = MenuPresets::default();
    let mut menu = MenuSelection::new(&presets);
    menu.input(0, &presets);
    menu.set_training_category(2);
    menu.menu_hidden = false;
    let choices = menu.choices;
    menu.open_mode_list(&presets, MenuRow::RollRules);
    menu.add_mode_rule(&presets, MenuRow::RollRules);
    assert!(menu.recipe_editing && menu.assist_rule_page());
    assert_ne!(menu.choices, choices);
    let slot = menu.row.slot().unwrap();
    let index = menu.choices[slot as usize];
    let draft = menu.recipe_snapshot(&presets, slot, index);
    super::super::select_menu_action(&mut menu, &presets, "Categories", true);
    assert!(!menu.training_tab_focus);
    assert!(!menu.assist_rule_page() && !menu.mode_rule_list);
    assert_eq!(menu.choices, choices);
    assert_eq!(menu.recipe_snapshot(&presets, slot, index), draft);
    assert!(!menu.recipe_editing);
    menu.set_training_category(1);
    assert!(!menu.assist_rule_page());
    assert!(!menu.display_rows().is_empty());
}

#[test]
fn rules_are_separate_sorted_and_idle_list_does_not_rebuild() {
    let source="[bowser.roll.manual]\nstart_delay=0\ndefault=true\nactions=grab:4\n[bowser.attack.oos]\nstart_delay=0\nreaction=auto_shield_grab:12:18\nactions=up_b:4\n[bowser.drop.regrab]\nstart_delay=0\nreaction=auto_shield_backup:18:30\nactions=down_smash:4\n[bowser.roll.late]\nstart_delay=0\nreaction=auto_spot_dodge:20:18\nactions=grab:4\n[bowser.attack.first]\nstart_delay=0\nreaction=auto_roll:12:18\nactions=up_b:4\n";
    let catalog = crate::sequence_config::Catalog::parse(source).unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let p = profiles.profile(15).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    for slot in PresetSlot::ALL {
        for i in m.visible_choices(&p, slot) {
            assert!(!m.recipe_snapshot(&p, slot, i).unwrap().reaction.active());
        }
    }
    assert_eq!(m.resolve_reactions(&p).unwrap().len, 4);
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides
        [PresetSlot::Attack as usize]
        .is_none());
    let original = m.choices;
    m.show_modes();
    m.row = MenuRow::RollRules;
    tap(&mut m, &p, MENU_L3);
    let panel = m.recipe_panel(&p);
    assert!(panel.body[0].contains("auto_roll"));
    assert!(panel.body[1].contains("auto_spot_dodge"));
    let revision = m.revision;
    for _ in 0..60 {
        m.input(0, &p);
    }
    assert_eq!(m.revision, revision);
    tap(&mut m, &p, crate::shared::native_input::MAPPER_A);
    assert!(m.recipe_editing);
    assert!(m
        .recipe_snapshot(&p, PresetSlot::Attack, m.choices[3])
        .unwrap()
        .reaction
        .active());
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[3].is_none());
    m.preview_slot = Some(PresetSlot::Attack);
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[3].is_some());
    m.preview_slot = None;
    assert!(m.settings(&p, AssistSettings::default()).sequence_overrides[3].is_none());
    assert!(!m.recipe_panel(&p).header.join(" ").contains("roster avg"));
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, MENU_L3);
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
    tap(&mut m, &p, MENU_L3);
    tap(&mut m, &p, MAPPER_X);
    let i = m.choices[PresetSlot::Attack as usize];
    assert_eq!(
        m.recipe_snapshot(&p, PresetSlot::Attack, i)
            .unwrap()
            .reaction
            .trigger,
        Trigger::AutoShieldGrab
    );
    assert!(!m.visible_choices(&p, PresetSlot::Attack).contains(&i));
    assert!(m
        .recipe_snapshot(&p, PresetSlot::Attack, i)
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
    let text="[bowser.roll.manual]\nstart_delay=0\ndefault=true\nactions=grab:4\n[bowser.roll.first]\nstart_delay=0\nreaction=auto_roll:20:18\nactions=down_smash:4\n[bowser.attack.second]\nstart_delay=0\nreaction=auto_spot_dodge:20:18\nactions=up_b:4\n";
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(&crate::sequence_config::Catalog::parse(text).unwrap())
        .unwrap();
    let p = profiles.profile(15).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);
    m.show();
    m.modes_menu = true;
    m.row = MenuRow::RollRules;
    let original = m.choices;
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, crate::shared::native_input::MAPPER_A);
    assert!(m.recipe_editing);
    assert!(m.roll_rules);
    assert_eq!(m.row, MenuRow::Roll);
    tap(&mut m, &p, MAPPER_R | DPAD_RIGHT);
    assert_eq!(m.row, MenuRow::Attack);
    tap(&mut m, &p, MENU_STICK_CLICK);
    assert!(m.mode_rule_list);
    tap(&mut m, &p, MENU_L3);
    assert!(m.modes_menu);
    assert_eq!(m.row, MenuRow::RollRules);
    assert_eq!(m.choices, original);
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
    assert!(m.recipe_editing && m.out_of_shield);
    let slot = m.row.slot().unwrap();
    let c = m.choice(&p, slot, m.choices[slot as usize]).unwrap();
    assert!(c.allow_new);
    assert_eq!(c.sequence.reaction.trigger, Trigger::AutoShieldGrab);
    tap(&mut m, &p, MAPPER_MINUS);
    assert!(m.menu_hidden);
    assert_ne!(
        m.choices, original,
        "closing must retain the newly created draft"
    );
    assert!(
        m.choice(&p, slot, m.choices[slot as usize])
            .unwrap()
            .allow_new
    );
}
#[test]
fn shield_events_share_the_right_menu_and_save_roundtrip() {
    let source="[bowser.attack.oos]\nstart_delay=0\nreaction=auto_shield_grab:22:12\nactions=input:r:0:0:4\n[bowser.attack.spot]\nstart_delay=0\nreaction=auto_shield_backup:30:12\nactions=up_b:4\n";
    let c = Catalog::parse(source).unwrap();
    let mut profiles = FighterProfiles::default();
    profiles.add_sequence_choices(&c).unwrap();
    let p = profiles.profile(15).unwrap().menu_options;
    let m = MenuSelection::new(&p);
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 2);
    assert_eq!(m.mode_entries(&p, MenuRow::RollRules).len(), 2);
    for e in c.entries() {
        let saved = persist::update(source, 15, e.slot, &e.choice, e.sequence, false).unwrap();
        let round = Catalog::parse(&saved).unwrap();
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
#[test]
fn all_auto_recipes_share_a_list_and_replace_duplicate_grab_tuning_rows() {
    let mut text = String::new();
    for t in Trigger::AUTO_EVENTS {
        text.push_str(&format!(
            "[bowser.roll.{}]\nstart_delay=0\nreaction={}:35:24\nactions={}\n",
            t.token(),
            t.token(),
            if t == Trigger::AutoShieldGrab {
                "input:r:0:0:4"
            } else {
                "up_b:4"
            }
        ));
    }
    let c = crate::sequence_config::Catalog::parse(&text).unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&c).unwrap();
    let p = profiles.profile(15).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);

    m.y_fighter_kind = 15;
    m.show_modes();
    m.input(0, &p);
    assert_eq!(m.mode_entries(&p, MenuRow::RollRules).len(), 6);
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 2);
    assert_eq!(m.mode_entries(&p, MenuRow::GrabDodge).len(), 1);
    assert!(m.tuning_visible(crate::fighters::fighter_tuning::AUTO_GRAB_CLOSE));
    let r = m.resolve_reactions(&p).unwrap();
    assert_eq!(r.len, 6);
    for (i, t) in Trigger::AUTO_EVENTS.iter().enumerate() {
        assert_eq!(r.simple_sequence(i).unwrap().reaction.trigger, *t);
    }
    for row in [MenuRow::RollRules, MenuRow::OutOfShield, MenuRow::GrabDodge] {
        m.restore_mode_choices();
        m.show_modes();
        m.row = row;
        m.input(0, &p);
        open_rules(&mut m, &p);
        assert!(m.mode_rule_list && !m.tuning_page);
        let n = m.mode_entries(&p, row).len();
        m.mode_rule_cursor = n;
        m.add_mode_rule(&p, row);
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
    let p = profiles.profile(15).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);

    m.y_fighter_kind = 15;
    m.open_mode_list(&p, MenuRow::RollRules);
    m.auto_add_event = 4;
    m.add_mode_rule(&p, MenuRow::RollRules);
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
            "[bowser.roll.{event}]\nstart_delay=0\nreaction={event}:80:30\nactions=up_b:4\n"
        ));
    }
    let catalog = crate::sequence_config::Catalog::parse(&text).unwrap();
    let mut profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    profiles.add_sequence_choices(&catalog).unwrap();
    let p = profiles.profile(15).unwrap().menu_options;
    let mut m = MenuSelection::new(&p);

    m.y_fighter_kind = 15;
    m.show_modes();
    m.input(0, &p);
    assert_eq!(m.resolve_reactions(&p).unwrap().len, 3);
    m.row = MenuRow::RollRules;
    open_rules(&mut m, &p);
    assert!(m.mode_rule_list);
    assert_eq!(m.mode_entries(&p, MenuRow::RollRules).len(), 3);
    m.restore_mode_choices();
    m.show_modes();
    m.row = MenuRow::OutOfShield;
    m.input(0, &p);
    open_rules(&mut m, &p);
    assert!(!m.tuning_page);
    assert!(m.mode_rule_list);
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 0);
}

/// Constructs the non grab events start blank for bowser yoshi and lucina.
#[test]
fn new_non_grab_events_start_blank_for_bowser_yoshi_and_wario() {
    let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    for kind in [
        crate::fighters::fighter_kinds::YOSHI,
        crate::fighters::fighter_kinds::BOWSER,
        crate::fighters::fighter_kinds::WARIO,
    ] {
        let p = profiles.profile(kind).unwrap().menu_options;
        for event in 0..6 {
            let mut m = MenuSelection::new(&p);

            m.y_fighter_kind = kind;
            m.tuning_values[1] = profiles.profile(kind).unwrap().grab.grab.standing_range;
            m.open_mode_list(&p, MenuRow::RollRules);
            m.auto_add_event = event;
            m.add_mode_rule(&p, MenuRow::RollRules);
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
    let slot = PresetSlot::Attack;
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
    m.open_mode_list(&p, MenuRow::OutOfShield);
    m.add_mode_rule(&p, MenuRow::OutOfShield);
    assert_eq!(m.choices[slot as usize], next);
    assert_eq!(
        m.draft(slot, next).unwrap().id,
        format!("assist_auto_shield_grab_{}", next + 1)
    );
    assert_eq!(m.mode_entries(&p, MenuRow::OutOfShield).len(), 1);
}
