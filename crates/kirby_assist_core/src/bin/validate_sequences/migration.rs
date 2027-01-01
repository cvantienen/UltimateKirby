//! Explicit offline import only. Never edit an existing installation.
use super::{read_source, Catalog, FighterProfiles};
use kirby_assist_core::config::document;
use std::{fs, io::Write, path::Path};
use toml::{Table, Value};

fn convert(
    mut input: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<(String, String)>, String> {
    let mut root = match input("sequences.txt")? {
        Some(source) => Catalog::split_legacy(&source)?,
        None => Table::new(),
    };
    let mut catalog = Catalog::default();
    let mut files = Vec::new();
    let mut templates = match root.remove("template") {
        Some(Value::Table(table)) => table,
        Some(_) => return Err("Expected [template]".into()),
        None => Table::new(),
    };
    for name in ["configs.toml", "config.toml", "templates.toml"] {
        let Some(source) = input(name)? else { continue };
        if name == "templates.toml" {
            Catalog::parse_templates(&source)?;
        }
        let mut document: Table = toml::from_str(&source).map_err(|e| format!("{name}: {e}"))?;
        if name == "config.toml" && document.values().all(|value| !value.is_table()) {
            continue;
        }
        document.remove("settings");
        document.remove("menu");
        if let Some(value) = document.remove("template") {
            let table = value.as_table().ok_or("Expected [template]")?;
            for (id, recipe) in table {
                if templates.insert(id.clone(), recipe.clone()).is_some() {
                    return Err(format!("Duplicate template {id}"));
                }
            }
        }
        if !document.is_empty() {
            return Err(format!("Unexpected sections in {name}"));
        }
    }
    if !templates.is_empty() {
        let document = Table::from_iter([("template".into(), Value::Table(templates))]);
        let text = toml::to_string_pretty(&document).map_err(|e| e.to_string())?;
        catalog = Catalog::parse_templates(&text)?;
        files.push(("templates.toml".into(), text));
    }
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    for profile in profiles.all_profiles() {
        let owner = profile.name;
        let path = format!("fighters/{owner}.toml");
        let text = match (input(&path)?, root.remove(owner)) {
            (Some(_), Some(_)) => return Err(format!("Conflicting fighter sources: {owner}")),
            (Some(text), None) => text,
            (None, Some(tables)) => {
                let document = Table::from_iter([(owner.into(), tables)]);
                toml::to_string_pretty(&document).map_err(|e| e.to_string())?
            }
            (None, None) => continue,
        };
        catalog.merge(Catalog::parse_fighter_toml(&text, owner)?)?;
        files.push((path, text));
    }
    if let Some(owner) = root.keys().next() {
        return Err(format!("Unknown fighter file owner: {owner}"));
    }
    if files.is_empty() {
        return Err("No templates or fighter documents to migrate".into());
    }
    catalog.validate(&profiles)?;
    if files.iter().map(|(_, text)| text.len() as u64).sum::<u64>() > document::MAX_AGGREGATE_BYTES
    {
        return Err("Converted configuration exceeds the startup limit".into());
    }
    Ok(files)
}

pub(super) fn migrate(input: &Path, output: &Path) -> Result<usize, String> {
    let fighters = input.join("fighters");
    if fighters.try_exists().map_err(|e| e.to_string())? {
        for entry in fs::read_dir(fighters).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if let Some(ext) = path
                .extension()
                .filter(|ext| ext.eq_ignore_ascii_case("toml"))
            {
                let owner = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .ok_or("Invalid fighter filename")?;
                if !kirby_assist_core::fighters::fighter_profiles::PROFILE_NAMES.contains(&owner)
                    || ext != "toml"
                {
                    return Err(format!("Unknown fighter file: {}", path.display()));
                }
            }
        }
    }
    let files = convert(|name| match fs::File::open(input.join(name)) {
        Ok(file) => read_source(file)
            .map(Some)
            .map_err(|e| format!("{name}: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{name}: {e}")),
    })?;
    // Reserve a new directory and publish any templates last. Never replace or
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
    fn split_import_preserves_fighter_bytes_and_only_extracts_templates() {
        let fighter = "# preserve me\n[kirby.settings]\nauto_di_default=false\n";
        let shared = "[settings]\nenabled=false\n[menu]\ntheme=3\n[template.test]\nstart_delay=0\nactions='wait:1'";
        let files = convert(|name| {
            Ok(match name {
                "configs.toml" => Some(shared.into()),
                "fighters/kirby.toml" => Some(fighter.into()),
                _ => None,
            })
        })
        .unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].0, "templates.toml");
        assert_eq!(
            Catalog::parse_templates(&files[0].1)
                .unwrap()
                .templates
                .len(),
            1
        );
        assert_eq!(files[1], ("fighters/kirby.toml".into(), fighter.into()));
        assert!(convert(|name| Ok(match name {
            "configs.toml" => Some(shared.into()),
            "templates.toml" => Some("[template.test]\nstart_delay=0\nactions='wait:2'".into()),
            _ => None,
        }))
        .is_err());
    }

    #[test]
    fn legacy_import_omits_globals_and_rejects_conflicting_fighter_sources() {
        let source = "[universal.settings]\nretired_flag=true\n[template.test]\nstart_delay=0\nactions=wait:1\n[kirby.settings]\nauto_di_default=false\n[kirby.x.test]\nname=123\ndefault=true\nstart_delay=2\nactions=wait:4";
        let files = convert(|name| Ok((name == "sequences.txt").then(|| source.into()))).unwrap();
        assert_eq!(
            Catalog::parse_templates(&files[0].1)
                .unwrap()
                .templates
                .len(),
            1
        );
        let fighter = Catalog::parse_fighter_toml(&files[1].1, "kirby").unwrap();
        assert_eq!(fighter.entries()[0].name.as_deref(), Some("123"));
        assert!(fighter.entries()[0].default);
        assert_eq!(fighter.tuning.len(), 1);
        assert!(convert(|name| Ok(match name {
            "sequences.txt" => Some(source.into()),
            "fighters/kirby.toml" => Some("[kirby.settings]\nauto_di_default=true".into()),
            _ => None,
        }))
        .is_err());
    }

    #[test]
    fn legacy_import_keeps_each_profiles_recipes_and_overrides_separate() {
        use kirby_assist_core::fighters::fighter_profiles::PROFILE_NAMES;
        let mut source = String::new();
        for (i, name) in PROFILE_NAMES.iter().enumerate() {
            source.push_str(&format!(
                "[{name}.settings]\nauto_di_default={}\n[{name}.roll.response]\nstart_delay={}\nactions=shield:4,grab\n",
                i % 2 == 0, i % 7,
            ));
        }
        let files = convert(|name| Ok((name == "sequences.txt").then(|| source.clone()))).unwrap();
        let catalog = Catalog::parse(&source).unwrap();
        assert_eq!(catalog.len(), PROFILE_NAMES.len());
        let mut count = 0;
        for (file, text) in &files {
            if file == "templates.toml" {
                continue;
            }
            let owner = Path::new(file).file_stem().unwrap().to_str().unwrap();
            let saved = Catalog::parse_fighter_toml(text, owner).unwrap();
            for entry in saved.entries() {
                assert!(catalog.entries().contains(entry), "{}", entry.table_name());
                count += 1;
            }
            assert_eq!(saved.tuning.len(), 1, "{owner}");
            for (kind, tuning) in saved.tuning {
                assert_eq!(catalog.tuning[&kind], tuning);
            }
        }
        assert_eq!(count, catalog.len());
    }
}
