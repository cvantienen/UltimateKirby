// Focused regressions for controller-driven general widget previews.

#[test]
fn gallery_navigation_reaches_all_examples_without_changing_configuration() {
    let original_configuration = configuration::TransportConfiguration::default();
    let mut state = menu::MenuState::new(original_configuration);
    state.page = 2;
    for expected_row in 1..menu::WIDGET_EXAMPLE_ROW_COUNT {
        state.navigate(0);
        state.navigate(menu::DOWN);
        assert_eq!(state.selected_row, expected_row);
    }
    state.navigate(0);
    state.navigate(menu::DOWN);
    assert_eq!(state.selected_row, 0);
    state.navigate(0);
    state.navigate(menu::UP);
    assert_eq!(state.selected_row, menu::WIDGET_EXAMPLE_ROW_COUNT - 1);
    assert_eq!(state.configuration, original_configuration);
    assert!(!state.dirty);
}

#[test]
fn gallery_choices_text_and_actions_are_bounded_and_edge_triggered() {
    let mut state = menu::MenuState::new(configuration::TransportConfiguration::default());
    state.page = 2;
    state.selected_row = 3;
    state.navigate(menu::LEFT);
    assert_eq!(state.demo_choice_index, 2);
    state.navigate(0);
    state.navigate(menu::RIGHT);
    assert_eq!(state.demo_choice_index, 0);
    state.selected_row = 4;
    state.navigate(0);
    state.navigate(menu::RIGHT);
    assert!(state.demo_textbox_buffer.starts_with(b"My custom menu\0"));
    state.navigate(0);
    state.navigate(menu::LEFT);
    assert!(state.demo_textbox_buffer.starts_with(b"Starter project\0"));
    state.selected_row = 5;
    state.navigate(0);
    state.navigate(menu::RIGHT);
    state.navigate(menu::RIGHT);
    assert_eq!(state.demo_button_press_count, 1);
    state.selected_row = 6;
    state.navigate(0);
    state.navigate(menu::RIGHT);
    assert!(!state.demo_notification_visible);
    assert!(!state.dirty);
}

#[test]
fn read_only_pages_request_scroll_without_changing_widget_selection() {
    let mut state = menu::MenuState::new(configuration::TransportConfiguration::default());
    state.navigate(menu::DOWN);
    assert_eq!(state.content_scroll_steps, 1);
    assert_eq!(state.selected_row, 0);
    state.navigate(0);
    state.navigate(menu::RIGHT_STICK_PRESS);
    assert_eq!(state.content_scroll_steps, 0);
    state.navigate(0);
    state.navigate(menu::MINUS);
    state.navigate(0);
    state.navigate(menu::DOWN);
    assert_eq!(
        state.content_scroll_steps, 0,
        "Hidden menu must not navigate"
    );
}
