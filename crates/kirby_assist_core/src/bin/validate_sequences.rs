//! Host-only startup validation for the exact bytes about to be uploaded.
use kirby_assist_core::fighters::fighter_profiles::FighterProfiles;
use kirby_assist_core::sequence_config::Catalog;
use kirby_assist_core::sequence_config::MAX_FILE_BYTES;
use std::io::{self, Read};

fn validate(toml_owner: Option<&str>, editor: bool) -> Result<(usize, usize), String> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("Configuration exceeds the startup size limit".into());
    }
    let source = std::str::from_utf8(&bytes).map_err(|e| format!("invalid UTF-8: {e}"))?;
    let catalog = parse_document(source, toml_owner)?;
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    catalog.validate(&profiles)?;
    if editor {
        use kirby_assist_core::sequence_config::persist::action;
        for (group, name, preset) in kirby_assist_core::settings_menu::action_presets() {
            println!("preset\t{group}\t{name}\t{}\t{}", action(preset)?, preset.needs_ledge());
        }
        for entry in catalog.entries() {
            let steps = entry.sequence.actions().iter().copied().map(action).collect::<Result<Vec<_>, _>>()?;
            println!("steps\t{}\t{}", entry.table_name(), steps.join(", "));
        }
    }
    Ok((catalog.entries().len(), catalog.tuning.len()))
}

fn parse_document(source: &str, owner: Option<&str>) -> Result<Catalog, String> {
    if owner == Some("config") {
        let (_, catalog) = kirby_assist_core::central_config::parse(source)?;
        kirby_assist_core::central_config::appearance(source)?;
        return Ok(catalog);
    }
    if let Some(owner) = owner {
        kirby_assist_core::sequence_config::toml_format::validate_owner(
            source,
            (owner != "config").then_some(owner),
        )?;
        Catalog::parse_toml(source)
    } else {
        Catalog::parse(source)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--list-options") {
        let Some(path) = args.get(1) else {
            eprintln!("usage: --list-options PATH [FIGHTER]");
            std::process::exit(1);
        };
        let result = std::fs::File::open(path)
            .map_err(|e| e.to_string())
            .and_then(|file| {
                let mut source = String::new();
                file.take(MAX_FILE_BYTES + 1)
                    .read_to_string(&mut source)
                    .map_err(|e| e.to_string())?;
                if source.len() as u64 > MAX_FILE_BYTES {
                    return Err("Configuration exceeds the startup size limit".into());
                }
                if path.ends_with(".toml") {
                    Catalog::parse_toml(&source)
                } else {
                    Catalog::parse(&source)
                }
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
    let owner = if args.first().is_some_and(|arg| arg == "--toml") {
        if args.len() != 3 || args[1] != "--owner" || args[2].is_empty() {
            eprintln!("usage: --toml --owner config|FIGHTER (document on stdin)");
            std::process::exit(1);
        }
        Some(args[2].as_str())
    } else if args.is_empty() {
        None
    } else {
        eprintln!("usage: --toml --owner config|FIGHTER (document on stdin)");
        std::process::exit(1);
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
#[path = "../../tests/unit/validate_sequences.rs"]
mod tests;
