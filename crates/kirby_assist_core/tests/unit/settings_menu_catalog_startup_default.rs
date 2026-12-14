use super::*;
/// Regression test for `list_manager_explicit_default_requests_a_save_without_changing_the_recipe`.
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
