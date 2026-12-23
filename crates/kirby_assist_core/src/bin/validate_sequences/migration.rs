//! Explicit offline import only. Never edit an existing installation.
use super::{read_source, Catalog, FighterProfiles};
use kirby_assist_core::{central_config, live_input::LiveConfig};
use std::{fs, io::Write, path::Path};
use toml::{Table, Value};

fn merge(target: &mut Table, incoming: Table) -> Result<(), String> {
    for (key, value) in incoming {
        match (target.get_mut(&key), value) {
            (Some(Value::Table(old)), Value::Table(new)) => merge(old, new)?,
            (Some(old), new) if *old == new => (),
            (Some(_), _) => return Err(format!("Conflicting legacy values for {key}")),
            (None, new) => {
                target.insert(key, new);
            }
        }
    }
    Ok(())
}

fn convert(
    mut input: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<(String, String)>, String> {
    let mut root = Table::new();
    if let Some(source) = input("sequences.txt")? {
        root = Catalog::split_legacy(&source)?;
    }
    if let Some(source) = input("config.txt")? {
        let settings = LiveConfig::legacy_table(&source)?;
        merge(
            &mut root,
            Table::from_iter([("settings".into(), Value::Table(settings))]),
        )?;
    }
    if let Some(source) = input("config.toml")? {
        let mut config: Table = toml::from_str(&source).map_err(|e| e.to_string())?;
        if config.values().all(|value| !value.is_table()) {
            config = Table::from_iter([("settings".into(), Value::Table(config))]);
        }
        central_config::parse(&toml::to_string(&config).map_err(|e| e.to_string())?)?;
        merge(&mut root, config)?;
    }
    if let Some(source) = input("menu.json")? {
        let menu: serde_json::Value = serde_json::from_str(&source).map_err(|e| e.to_string())?;
        let menu = Value::try_from(menu).map_err(|e| e.to_string())?;
        merge(&mut root, Table::from_iter([("menu".into(), menu)]))?;
    }
    if root.is_empty() {
        return Err("No legacy configuration found".into());
    }
    let mut shared = Table::new();
    for key in ["settings", "menu", "template"] {
        if let Some(value) = root.remove(key) {
            shared.insert(key.into(), value);
        }
    }
    // An older installation never implicitly opts in to recording during play.
    shared
        .entry("settings")
        .or_insert_with(|| Value::Table(Table::new()))
        .as_table_mut()
        .ok_or("Expected [settings]")?
        .entry("battle_log_stream_enabled")
        .or_insert(Value::Boolean(false));
    let shared = toml::to_string_pretty(&shared).map_err(|e| e.to_string())?;
    let (_, mut catalog) = central_config::parse(&shared)?;
    let mut files = vec![("configs.toml".into(), shared)];
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    for (owner, tables) in root {
        if !profiles.all_profiles().any(|p| p.name == owner) {
            return Err(format!("Unknown fighter file owner: {owner}"));
        }
        let document = Table::from_iter([(owner.clone(), tables)]);
        let text = toml::to_string_pretty(&document).map_err(|e| e.to_string())?;
        catalog.merge(Catalog::parse_fighter_toml(&text, &owner)?)?;
        files.push((format!("fighters/{owner}.toml"), text));
    }
    catalog.validate(&profiles)?;
    if files.iter().map(|(_, text)| text.len() as u64).sum::<u64>()
        > central_config::MAX_AGGREGATE_BYTES
    {
        return Err("Converted configuration exceeds the startup limit".into());
    }
    Ok(files)
}

pub(super) fn migrate(input: &Path, output: &Path) -> Result<usize, String> {
    let files = convert(|name| match fs::File::open(input.join(name)) {
        Ok(file) => read_source(file)
            .map(Some)
            .map_err(|e| format!("{name}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{name}: {e}")),
    })?;
    // Reserve a new directory and publish the shared file last. Never replace or
    // delete someone else's file, even if another process races the import.
    fs::create_dir(output).map_err(|e| format!("Choose a new output directory: {e}"))?;
    fs::create_dir(output.join("fighters")).map_err(|e| e.to_string())?;
    for (name, text) in files.iter().rev() {
        let path = output.join(name);
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes())
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        if read_source(fs::File::open(&path).map_err(|e| e.to_string())?)? != *text {
            return Err(format!("Verification failed for {name}"));
        }
    }
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combines_settings_appearance_templates_and_fighter_data_without_overriding_conflicts() {
        let files = convert(|name| Ok(Some(match name {
            "sequences.txt" => "[universal.settings]\nauto_tech=true\n[template.test]\nstart_delay=0\nactions=wait:1\n[kirby.settings]\nauto_di_default=false\n[kirby.x.test]\nname=123\ndefault=true\nstart_delay=2\nactions=wait:4",
            "config.txt" => "player_index=3\nauto_di_mode=escape",
            "config.toml" => "[settings]\ntakeover=true",
            "menu.json" => r#"{"theme":3,"scale":115}"#,
            _ => unreachable!(),
        }.into()))).unwrap();
        let (config, catalog) = central_config::parse(&files[0].1).unwrap();
        assert!(config.controls.auto_tech && config.controls.takeover);
        assert_eq!(config.player_index, 3);
        assert!(!config.battle_log_stream_enabled);
        assert_eq!(catalog.templates.len(), 1);
        assert_eq!(central_config::appearance(&files[0].1).unwrap().theme, 3);
        let fighter = Catalog::parse_fighter_toml(&files[1].1, "kirby").unwrap();
        assert_eq!(fighter.entries()[0].name.as_deref(), Some("123"));
        assert!(fighter.entries()[0].default);
        assert_eq!(fighter.tuning.len(), 1);
        assert!(convert(|name| Ok(match name {
            "sequences.txt" => Some("[universal.settings]\nenabled=false".into()),
            "config.txt" => Some("enabled=true".into()),
            _ => None,
        }))
        .is_err());
    }

    #[test]
    fn full_fixture_preserves_per_fighter_catalogs() {
        let source = include_str!("../../../tests/fixtures/legacy_sequences.txt");
        let files = convert(|name| Ok((name == "sequences.txt").then(|| source.into()))).unwrap();
        let catalog = Catalog::parse(source).unwrap();
        let mut count = 0;
        for (file, text) in &files[1..] {
            let owner = Path::new(file).file_stem().unwrap().to_str().unwrap();
            let saved = Catalog::parse_fighter_toml(text, owner).unwrap();
            for entry in saved.entries() {
                assert!(catalog.entries().contains(entry), "{}", entry.table_name());
                count += 1;
            }
            for (kind, tuning) in saved.tuning {
                assert_eq!(catalog.tuning[&kind], tuning);
            }
        }
        assert_eq!(count, catalog.len());
    }
}
