//! Keep the copy/paste sheet tied to the real parser, not handwritten mocks.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::assistance::reaction_rules::Trigger;
use kirby_assist_core::sequence_config::Catalog;

const SHEET: &str = include_str!("../../../docs/SEQUENCE_SYNTAX_CHEATSHEET.md");
const SETTINGS: &str = include_str!("../../../docs/SETTINGS_REFERENCE.md");

fn validate_toml(text: &str) {
    if text.trim_start().starts_with("[template.") {
        kirby_assist_core::config::document::parse(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
        return;
    }
    if text.trim_start().starts_with("[settings]") || text.trim_start().starts_with("[menu]") {
        kirby_assist_core::config::document::parse(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
        kirby_assist_core::config::document::appearance(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
        return;
    }
    let parsed = Catalog::parse_toml(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
    parsed.validate(&FighterProfiles::default()).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
}
fn has_word(word: &str) -> bool {
    SHEET
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|w| w == word)
}

#[test]
fn every_copyable_action_reaction_and_toml_example_validates() {
    let mut checked = 0;
    for snippet in SHEET.split('`') {
        let snippet = snippet.trim();
        if snippet.contains('\n') || snippet.chars().any(|c| c.is_ascii_uppercase()) {
            continue;
        }
        if snippet.starts_with("actions = ") && !snippet.contains("ACTION")
            || snippet.starts_with("reaction = ")
                && !snippet.contains("EVENT")
                && snippet != "reaction = off"
                && snippet != "reaction = \"off\""
        {
            let slot = if snippet.starts_with("reaction = ") && !snippet.contains("off:") {
                "auto_react"
            } else {
                "neutral"
            };
            validate_toml(
                &format!(
                    "[bowser.{slot}.reference]\nstart_delay=0\nactions=\"shield:4\"\n{snippet}\n"
                )
                .replace("actions=\"shield:4\"\nactions =", "actions ="),
            );
            checked += 1;
        }
    }
    for block in SHEET.split("```toml\n").skip(1) {
        let example = block.split_once("```").expect("unclosed TOML example").0;
        if example.starts_with("actions = ") {
            validate_toml(&format!("[bowser.neutral.reference]\nstart_delay=0\n{example}"));
        } else {
            validate_toml(example);
        }
        checked += 1;
    }
    assert!(checked >= 65, "missing copyable examples: {checked}");
    assert!(Catalog::parse_toml(
        "[bowser.neutral.invalid]\nstart_delay=0\nactions='shield'\nreaction='off'\n"
    )
    .is_err());
}

#[test]
fn actions_directions_buttons_and_conditions_from_the_parser_are_covered() {
    let parser = include_str!("../src/sequence_config/parser/actions.rs");
    let action_source = parser
        .split("fn parse_action(")
        .nth(1)
        .unwrap()
        .split("fn parse_float(")
        .next()
        .unwrap();
    assert!(action_source.contains("match name"));
    for line in action_source
        .lines()
        .filter(|line| line.trim_start().starts_with('"') && line.contains("=>"))
    {
        for token in line
            .split("=>")
            .next()
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2)
        {
            assert!(
                has_word(token),
                "missing parsed action/direction: {token}"
            );
        }
    }
    use kirby_assist_core::sequence_config::{Condition, Direction};
    for condition in Condition::ALL {
        assert!(has_word(condition.token()), "missing condition: {condition:?}");
        assert_eq!(Condition::from_token(condition.token()), Some(condition));
    }
    for direction in Direction::ALL {
        assert!(has_word(direction.token()), "missing direction: {direction:?}");
    }
}

#[test]
fn every_reaction_token_state_side_and_control_has_a_reference_entry() {
    for trigger in Trigger::ALL {
        assert!(
            has_word(trigger.token()),
            "missing trigger {}",
            trigger.token()
        );
    }

}

#[test]
fn all_fighter_keys_and_their_exact_parser_bounds_are_documented() {
    let mut section = String::from("[bowser.settings]\n");
    for (i, key) in kirby_assist_core::fighters::fighter_tuning::KEYS
        .into_iter()
        .enumerate()
    {
        let (lo, hi, _) = Tuning::bounds(i);
        let value = if Tuning::is_bool(i) {
            String::from("false")
        } else {
            lo.to_string()
        };
        let setting = format!("{key}={value}\n");
        if let Err(error) = Catalog::parse_toml(&format!("[bowser.settings]\n{setting}")) {
            assert!(
                error.contains("unknown fighter setting"),
                "{key}: {error}"
            );
            assert!(error.contains(key), "{error}");
            continue;
        }
        use kirby_assist_core::fighters::fighter_tuning::*;
        let row = SHEET
            .lines()
            .find(|line| line.starts_with(&format!("| `{key}` |")))
            .unwrap_or_else(|| panic!("missing accepted setting row: {key}"));
        if Tuning::is_bool(i) {
            assert!(row.contains("`true` / `false`"));
        } else {
            assert!(row.contains(&format!("{lo}–{hi}")), "wrong bounds: {row}");
        }
        section.push_str(&setting);
    }
    validate_toml(&section);
}

#[test]
fn all_recognized_universal_keys_are_documented() {
    use kirby_assist_core::config::universal::LiveConfig;
    assert!(!LiveConfig::KEYS.is_empty());
    for &key in LiveConfig::KEYS {
        let value = match key {
            "control_layout" => "default",
            "auto_di_mode" => "survival",
            "player_index" | "sequence_input_delay_frames" => "0",
            "battle_log_max_mib" => "8",
            "tech_cooldown_frames" => "40",
            "tech_lookahead_frames" => "3",
            "auto_di_survival_speed" => "3",
            "turbo_walk_strength" => "0.35",
            _ => "false",
        };
        let value = if matches!(key, "control_layout" | "auto_di_mode") {
            format!("\"{value}\"")
        } else {
            value.to_owned()
        };
        let input = format!("[settings]\n{key}={value}\n");
        validate_toml(&input);
        assert!(has_word(key), "missing accepted universal key: {key}");
    }
}

#[test]
fn removed_saved_names_use_normal_validation_without_migration() {
    assert!(SETTINGS.contains("### Removed compatibility"));
    for (token, input) in [
        ("tech_debug", "[universal.settings]\ntech_debug=true\n"),
        ("npad_id", "[universal.settings]\nnpad_id=0\n"),
        (
            "auto_turn_tilit_active",
            "[universal.settings]\nauto_turn_tilit_active=true\n",
        ),
        (
            "ledge_throw_outward",
            "[universal.settings]\nledge_throw_outward=true\n",
        ),
        (
            "auto_defense_lead_frames",
            "[bowser.settings]\nauto_defense_lead_frames=4\n",
        ),
        ("short_hop", "[bowser.x.legacy]\nbuiltin=short_hop\n"),
        ("auto_spacing", "[bowser.x.legacy]\nbuiltin=auto_spacing\n"),
    ] {
        let error = Catalog::parse(input).unwrap_err();
        assert!(
            (error.contains("invalid config line") || error.contains("unknown fighter setting") || error.contains("unknown built-in button action")),
            "{token}: {error}"
        );
        assert!(
            error.contains("invalid config line") || error.contains("unknown"),
            "{error}"
        );
    }
    for header in ["bowser.zl.legacy", "universal.x.legacy"] {
        let error =
            Catalog::parse(&format!("[{header}]\nstart_delay=0\nactions=shield:4\n")).unwrap_err();
        assert!(
            error.contains("unknown fighter") || error.contains("unknown situation")
        );
    }
}
