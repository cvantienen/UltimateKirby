use kirby_assist_core::fighters::fighter_profiles::presets::PresetSlot;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::reaction_rules::Candidate;
use kirby_assist_core::policies::reaction_rules::Resolved;
use kirby_assist_core::policies::reaction_rules::Trigger;
use kirby_assist_core::sequence_config::persist;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::settings_menu::MenuRow;
use kirby_assist_core::settings_menu::MenuSelection;

const HOLD:&str="[bowser.attack.shield_grab]\nstart_delay=0\nreaction=enemy_shield:grounded:0:10:12:front:1\nactions=hold:r:1\n";

#[test]
fn pressure_rules_save_separately_and_roundtrip_without_becoming_ledge_choices() {
    let mut profiles = FighterProfiles::default();
    let c = Catalog::parse(HOLD).unwrap();
    profiles.add_sequence_choices(&c).unwrap();
    let presets = profiles.profile(15).unwrap().menu_options;
    let mut menu = MenuSelection::new(&presets);
    menu.y_fighter_kind = 15;
    menu.show_modes();
    menu.row = MenuRow::ShieldPressure;
    menu.input(0, &presets);
    use kirby_assist_core::shared::native_input::{MAPPER_DPAD_DOWN, MAPPER_DPAD_RIGHT, MAPPER_L};
    use kirby_assist_core::settings_menu::MENU_STICK_CLICK;
    menu.input(MAPPER_L | MENU_STICK_CLICK, &presets);
    menu.input(MAPPER_L, &presets);
    assert!(!menu.assist_rule_page());
    let action = menu
        .menu_actions()
        .iter()
        .position(|action| *action == "Open rule list")
        .expect("shield pressure exposes its rule list action");
    for _ in 0..action {
        menu.input(MAPPER_L | MAPPER_DPAD_DOWN, &presets);
        menu.input(MAPPER_L, &presets);
    }
    menu.input(MAPPER_L | MAPPER_DPAD_RIGHT, &presets);
    menu.input(MAPPER_L, &presets);
    assert!(menu.assist_rule_page());
    assert!(menu
        .recipe_panel(&presets)
        .header
        .join(" ")
        .contains("Shield pressure"));
    let entry = &c.entries()[0];
    let saved =
        persist::update(HOLD, 15, entry.slot, &entry.choice, entry.sequence, false).unwrap();
    let parsed = Catalog::parse(&saved).unwrap();
    assert_eq!(
        parsed.entries()[0].sequence.reaction.trigger,
        Trigger::EnemyShield
    );
    assert!(kirby_assist_core::sequence_config::layout::organize(&saved)
        .unwrap()
        .contains("ASSIST RULES: SHIELD PRESSURE"));
}

#[test]
fn pressure_variants_share_one_eight_rule_budget_and_keep_menu_control() {
    let mut r = Resolved::default();
    let sequence = Catalog::parse(HOLD).unwrap().entries()[0].sequence;
    for i in 0..8 {
        let mut s = sequence;
        s.reaction.trigger = Trigger::SHIELD_EVENTS[i % Trigger::SHIELD_EVENTS.len()];
        s.reaction.priority = (i + 1) as u8;
        r.add(Candidate {
            slot: PresetSlot::Attack as usize,
            index: i,
            sequence: s,
        })
        .unwrap();
    }
    assert!(r
        .add(Candidate {
            slot: 0,
            index: 9,
            sequence
        })
        .is_err());
    assert!(Catalog::parse("[bowser.attack.bad]\nreaction=enemy_shield:grounded:0:10:12:front:1:toggle_x\nactions=hold:r:4\n").is_err());
}
