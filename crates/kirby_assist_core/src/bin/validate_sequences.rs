//! Host-only startup validation for the exact bytes about to be uploaded.
use kirby_assist_core::config::document::read_bounded_text;
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::sequence_config::Catalog;
use std::io::{self, Read};

#[path = "validate_sequences/migration.rs"]
mod migration;

fn read_source(reader: impl Read) -> Result<String, String> {
    read_bounded_text(reader).map_err(|error| error.to_string())
}

fn validate(toml_owner: &str, editor: bool) -> Result<(usize, usize), String> {
    let source = read_source(io::stdin())?;
    let catalog = parse_document(&source, toml_owner)?;
    if editor {
        kirby_assist_core::fighters::fighter_data::initialize()?;
        kirby_assist_core::fighters::fighter_data::prepare_grab_references()?;
    }
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    catalog.validate(&profiles)?;
    if editor {
        use kirby_assist_core::sequence_config::toml_format::persist::action;
        use kirby_assist_core::config::fighter::{Tuning, HINTS, KEYS, LABELS, SECTIONS};
        if let Some(profile) = profiles.all_profiles().find(|p| p.name == toml_owner) {
            if let Some(startup) = profile.fighter_data().and_then(|data| data.counter_startup) {
                println!("counter_startup\t{startup}");
            }
            let defaults = kirby_assist_core::config::fighter::Values::default();
            for (index, key) in KEYS.iter().enumerate() {
                if !Tuning::editor_visible(profile.fighter_kind, index) { continue; }
                let (min, max, step) = Tuning::bounds(index);
                let field = serde_json::json!({
                    "key": key, "label": LABELS[index], "hint": HINTS[index],
                    "group": SECTIONS[Tuning::section(index)], "toggle": Tuning::is_bool(index),
                    "min": min, "max": max, "step": step, "base": defaults[index],
                });
                println!("setting\t{field}");
            }
        }
        for (group, name, preset) in kirby_assist_core::settings_menu::action_presets() {
            println!(
                "preset\t{group}\t{name}\t{}\t{}",
                action(preset)?,
                preset.needs_ledge()
            );
        }
        for entry in catalog.entries() {
            let steps = entry
                .sequence
                .actions()
                .iter()
                .copied()
                .map(action)
                .collect::<Result<Vec<_>, _>>()?;
            println!("steps\t{}\t{}", entry.table_name(), steps.join(", "));
        }
    }
    Ok((catalog.entries().len(), catalog.tuning.len()))
}

fn parse_document(source: &str, owner: &str) -> Result<Catalog, String> {
    match owner {
        "templates" => Catalog::parse_templates(source),
        "config" => Err("Global configuration files are no longer supported".into()),
        fighter => Catalog::parse_fighter_toml(source, fighter),
    }
}

/// Validate the complete projected installation before any files are replaced.
fn validate_catalog(input: impl Read) -> Result<(), String> {
    use kirby_assist_core::config::document::MAX_AGGREGATE_BYTES;
    let documents: Vec<(String, String)> = serde_json::from_reader(input.take(8 * MAX_AGGREGATE_BYTES))
        .map_err(|e| format!("Invalid catalog input: {e}"))?;
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    let mut catalog = Catalog::default();
    let mut total = 0;
    for (owner, source) in documents {
        total += source.len() as u64;
        if total > MAX_AGGREGATE_BYTES {
            return Err(format!("Configuration exceeds 4 MiB at {owner}.toml"));
        }
        let document = parse_document(&source, &owner).map_err(|e| format!("{owner}.toml: {e}"))?;
        document.validate(&profiles).map_err(|e| format!("{owner}.toml: {e}"))?;
        catalog.merge(document).map_err(|e| format!("{owner}.toml: {e}"))?;
    }
    catalog.validate(&profiles)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--catalog"] {
        if let Err(error) = validate_catalog(io::stdin().lock()) {
            eprintln!("Invalid configuration: {error}");
            std::process::exit(1);
        }
        return;
    }
    if let [flag, input, output] = args.as_slice() {
        if flag == "--migrate" {
            match migration::migrate(input.as_ref(), output.as_ref()) {
                Ok(count) => {
                    println!("Verified {count} TOML files in {output}. Global preferences omitted. Originals unchanged.")
                }
                Err(error) => {
                    eprintln!("Migration failed; do not install partial output: {error}");
                    std::process::exit(1);
                }
            }
            return;
        }
    }
    if args.first().is_some_and(|arg| arg == "--list-options") {
        let Some(path) = args.get(1) else {
            eprintln!("usage: --list-options PATH [FIGHTER]");
            std::process::exit(1);
        };
        let result = std::fs::File::open(path)
            .map_err(|e| e.to_string())
            .and_then(|file| {
                let source = read_source(file)?;
                Catalog::parse_toml(&source)
            });
        let catalog = match result {
            Ok(catalog) => catalog,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        };
        for entry in catalog.entries() {
            if args.get(2).is_some_and(|fighter| {
                entry.fighter != "universal" && !entry.fighter.eq_ignore_ascii_case(fighter)
            }) {
                continue;
            }
            println!(
                "{} {:?}.{}: start_delay={} {}",
                entry.fighter,
                entry.slot,
                entry.choice,
                entry.sequence.start_delay,
                entry.name.as_deref().unwrap_or(&entry.choice)
            );
        }
        return;
    }
    let editor = args.first().is_some_and(|arg| arg == "--editor");
    let args = &args[usize::from(editor)..];
    let owner = match args {
        [format, flag, owner] if format == "--toml" && flag == "--owner" && !owner.is_empty() => {
            owner.as_str()
        }
        _ => {
            eprintln!("usage: --toml --owner templates|FIGHTER (document on stdin)");
            std::process::exit(1);
        }
    };
    match validate(owner, editor) {
        Ok((count, settings)) => {
            println!(
                "Validated {count} sequence sections and {settings} fighter settings sections."
            )
        }
        Err(error) => {
            eprintln!("Invalid configuration: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_validation_checks_ownership_and_original_semantics() {
        let valid = "[kirby.x.saved]\nname=\"Saved\"\nstart_delay=0\nactions=\"wait:1\"\n";
        let profiles = FighterProfiles::default();
        parse_document(valid, "kirby")
            .unwrap()
            .validate(&profiles)
            .unwrap();
        assert!(parse_document(valid, "templates").is_err());
        assert!(parse_document("[settings]\nenabled=true", "templates").is_err());
        assert!(parse_document("[template.wait]\nstart_delay=0\nactions='wait:1'", "templates").is_ok());
        assert!(parse_document(&valid.replace("wait:1", "made_up_action"), "kirby").is_err());
        assert!(parse_document("[kirby.settings]\nunknown_tuning=1\n", "kirby").is_err());
        assert!(parse_document(&valid.replace("Saved", &"x".repeat(65)), "kirby").is_err());
    }
}
