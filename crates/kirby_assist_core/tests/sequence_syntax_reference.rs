//! Keep the copy/paste sheet tied to the real parser, not handwritten mocks.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::policies::reaction_rules::Control;
use kirby_assist_core::policies::reaction_rules::SelfState;
use kirby_assist_core::policies::reaction_rules::Side;
use kirby_assist_core::policies::reaction_rules::Trigger;
use kirby_assist_core::sequence_config::Catalog;

const SHEET: &str = include_str!("../../../docs/SEQUENCE_SYNTAX_CHEATSHEET.md");
const SETTINGS: &str = include_str!("../../../docs/SETTINGS_REFERENCE.md");

fn validate(text: &str) {
    let parsed = Catalog::parse(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
    let mut profiles = FighterProfiles::default();
    profiles
        .add_sequence_choices(&parsed)
        .unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
}
fn validate_toml(text: &str) {
    if text.trim_start().starts_with("[settings]") || text.trim_start().starts_with("[menu]") {
        kirby_assist_core::central_config::parse(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
        kirby_assist_core::central_config::appearance(text).unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
        return;
    }
    let legacy = kirby_assist_core::sequence_config::toml_format::toml_to_legacy(text)
        .unwrap_or_else(|e| panic!("{e}\nExample:\n{text}"));
    validate(&legacy);
}
fn has_word(word: &str) -> bool {
    SHEET
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|w| w == word)
}

#[test]
fn every_copyable_action_reaction_and_ini_example_validates() {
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
            validate_toml(
                &format!(
                    "[bowser.neutral.reference]\nstart_delay=0\nactions=\"shield:4\"\n{snippet}\n"
                )
                .replace("actions=\"shield:4\"\nactions =", "actions ="),
            );
            checked += 1;
        }
    }
    for block in SHEET.split("```ini\n").skip(1) {
        validate_toml(block.split("```").next().unwrap());
        checked += 1;
    }
    assert!(checked >= 65, "missing copyable examples: {checked}");
    assert!(Catalog::parse(
        "[bowser.neutral.invalid]\nstart_delay=0\nactions=shield\nreaction=off\n"
    )
    .is_err());
}

#[test]
fn action_aliases_directions_buttons_and_conditions_from_the_parser_are_covered() {
    let parser = include_str!("../src/sequence_config/actions.rs");
    let action_source = parser
        .split("fn parse_action(")
        .nth(1)
        .unwrap()
        .split("fn parse_float(")
        .next()
        .unwrap();
    let mut checked = 0;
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
                "missing parsed action/direction alias: {token}"
            );
            checked += 1;
        }
    }
    assert!(checked > 70);
    let source = include_str!("../src/sequence_config.rs");
    let condition_source = source
        .split("impl Condition {")
        .nth(1)
        .unwrap()
        .split("pub fn from_token")
        .next()
        .unwrap();
    for token in condition_source
        .lines()
        .filter(|line| line.contains("=>"))
        .filter_map(|line| line.split('"').nth(1))
    {
        assert!(has_word(token), "missing condition: {token}");
    }
    let direction_source = source
        .split("impl Direction {")
        .nth(1)
        .unwrap()
        .split("];")
        .next()
        .unwrap();
    let directions: Vec<_> = direction_source.split('"').skip(1).step_by(2).collect();
    assert!(directions.len() >= 20);
    for token in directions {
        assert!(has_word(token), "missing direction alias: {token}");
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
    for state in SelfState::ALL {
        assert!(has_word(state.token()));
    }
    for side in Side::ALL {
        assert!(has_word(side.token()));
    }
    for control in Control::ALL {
        assert!(has_word(control.token()));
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
        if let Err(error) = Catalog::parse(&format!("[bowser.settings]\n{setting}")) {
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
    validate(&section);
}

#[test]
fn all_recognized_universal_keys_are_documented() {
    let source = include_str!("../src/shared/input/live_input.rs");
    let source = source
        .split("match key {")
        .nth(1)
        .unwrap()
        .split("_ => return Err(setting.invalid())")
        .next()
        .unwrap();
    let mut checked = 0;
    for line in source.lines().filter(|line| {
        let line = line.trim_start();
        (line.starts_with('"') || line.starts_with("| \""))
            && line.contains("=>")
            && !line.contains("=> return Err")
    }) {
        for key in line
            .split("=>")
            .next()
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2)
        {
            let value = match key {
                "control_layout" => "default",
                "auto_di_mode" => "survival",
                "auto_turn_tilts" => "none",
                "ledge_grab_button" => "R",
                "player_index" | "npad_id" | "sequence_input_delay_frames" => "0",
                "battle_log_max_mib" => "8",
                "tech_cooldown_frames" => "40",
                "tech_lookahead_frames" => "3",
                "auto_di_survival_speed" => "3",
                "auto_walk_ledge_percent" | "auto_walk_spacing_percent" => "35",
                "turbo_walk_strength" => "0.35",
                "ledge_stand_distance" => "8",
                _ => "false",
            };
            let value = if matches!(key, "control_layout" | "auto_di_mode" | "auto_turn_tilts" | "ledge_grab_button") {
                format!("\"{value}\"")
            } else {
                value.to_owned()
            };
            let input = format!("[settings]\n{key}={value}\n");
            validate_toml(&input);
            assert!(has_word(key), "missing accepted universal key: {key}");
            checked += 1;
        }
    }
    assert!(checked > 0, "no universal parser keys checked");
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
