use super::*;

#[test]
fn retired_builtin_tokens_are_not_selectable() {
    use button_bindings as button;
    for token in [
        "short_hop", "auto_defense_hold", "auto_defense_toggle",
        "auto_spacing", "auto_spacing_toggle",
    ] {
        assert_eq!(button::Builtin::parse(token), None, "{token}");
    }
    for builtin in [
        button::Builtin::Normal,
        button::Builtin::LedgeAssist,
        button::Builtin::TurboTeabag,
        button::Builtin::LedgeTrump,
        button::Builtin::Counter,
        button::Builtin::CounterToggle,
        button::Builtin::LModeSwap,
    ] {
        assert_eq!(button::Builtin::parse(builtin.token()), Some(builtin));
    }
}
