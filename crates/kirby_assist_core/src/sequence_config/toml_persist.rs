//! Direct edits of the parsed TOML document at explicit save time.
use super::*;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::sequence_config::{parse_slot, slot_name, words_id, Sequence};

fn validate(source: &str) -> Result<Catalog, String> {
    let catalog = Catalog::parse_toml(source)?;
    super::super::persist::validate_catalog(&catalog)?;
    Ok(catalog)
}

fn finish(source: &str, document: Value) -> Result<String, String> {
    let output = toml::to_string(&document).map_err(|error| error.to_string())?;
    validate(&output)?;
    // A semantic no-op must not trigger disk writes or conflict recovery.
    if document == super::document(source)? {
        Ok(source.to_owned())
    } else {
        Ok(output)
    }
}

/// Keep the original spelling of table names, including legacy slot aliases.
/// The catalog has already validated the document before any save.
fn recipe_path(document: &Value, fighter: &str, slot: PresetSlot, choice: &str) -> [String; 3] {
    if let Some(fighters) = document.as_table() {
        for (name, slots) in fighters {
            if words_id(name) != fighter {
                continue;
            }
            let Some(slots) = slots.as_table() else {
                continue;
            };
            for (key, recipes) in slots {
                if parse_slot(&words_id(key)) != Some(slot) {
                    continue;
                }
                let Some(recipes) = recipes.as_table() else {
                    continue;
                };
                if let Some(id) = recipes.keys().find(|id| words_id(id) == choice) {
                    return [name.clone(), key.clone(), id.clone()];
                }
            }
        }
    }
    [fighter.into(), slot_name(slot).into(), choice.into()]
}

fn table_mut<'a>(document: &'a mut Value, path: &[String]) -> Result<&'a mut toml::Table, String> {
    let mut value = document;
    for component in path {
        let table = value.as_table_mut().ok_or("Expected TOML table")?;
        value = table
            .entry(component.clone())
            .or_insert_with(|| Value::Table(toml::Table::new()));
    }
    value.as_table_mut().ok_or_else(|| "Expected section table".into())
}

fn replace_property(table: &mut toml::Table, key: &str, value: Value, aliases: &[&str]) {
    let existing = table
        .keys()
        .find(|candidate| {
            candidate.eq_ignore_ascii_case(key)
                || aliases.iter().any(|alias| candidate.eq_ignore_ascii_case(alias))
        })
        .cloned();
    table.insert(existing.unwrap_or_else(|| key.into()), value);
}

pub fn update(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    sequence: Sequence,
    allow_new: bool,
) -> Result<String, String> {
    update_named(source, kind, slot, choice, sequence, allow_new, None)
}

pub fn update_named(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    sequence: Sequence,
    allow_new: bool,
    name: Option<&str>,
) -> Result<String, String> {
    super::super::persist::validate_recipe(choice, &sequence)?;
    let catalog = Catalog::parse_toml(source)?;
    let existing = catalog
        .entries()
        .iter()
        .find(|entry| entry.fighter_kind == kind && entry.slot == slot && entry.choice == choice);
    if existing.is_none() && !allow_new {
        return Err("This section was removed from fighter TOML; reload before saving".into());
    }
    let fighter = existing
        .map(|entry| entry.fighter.clone())
        .or_else(|| {
            crate::fighters::fighter_profiles::FighterProfiles::default()
                .profile(kind)
                .map(|profile| words_id(profile.name))
        })
        .ok_or("Unknown fighter; cannot safely choose a header")?;
    let is_new = existing.is_none();
    let unchanged = existing.is_some_and(|entry| entry.sequence == sequence);
    drop(catalog);
    let mut document = super::document(source)?;
    let path = recipe_path(&document, &fighter, slot, choice);
    let table = table_mut(&mut document, &path)?;
    if !unchanged {
        let properties = super::super::persist::recipe_properties(kind, slot, &sequence)?;
        let mut generated = toml::Table::new();
        for (key, value) in properties {
            use super::super::persist::PropertyValue;
            let value = match value {
                PropertyValue::Text(value) => Value::String(value),
                PropertyValue::Bool(value) => Value::Boolean(value),
                PropertyValue::Frames(value) => Value::Integer(i64::from(value)),
            };
            generated.insert(key.into(), value);
        }
        // Replace in place to retain authored property order, including aliases.
        let keys: Vec<_> = table.keys().cloned().collect();
        for key in keys {
            let Some(property) = super::super::parser::playback_key(&key.to_ascii_lowercase())
            else {
                continue;
            };
            if let Some(value) = generated.remove(property) {
                table.insert(key, value);
            } else {
                table.remove(&key);
            }
        }
        for (key, value) in generated {
            table.insert(key, value);
        }
    }
    if is_new {
        table.insert("name".into(), Value::String("Custom (saved)".into()));
        table.insert("default".into(), Value::Boolean(false));
    }
    if let Some(name) = name {
        let name = super::super::parser::validate_name(name.trim())
            .map_err(|_| "Name must be 1–64 bytes without control characters")?;
        replace_property(table, "name", Value::String(name.into()), &["label"]);
    }
    let output = finish(source, document)?;
    let parsed = Catalog::parse_toml(&output)?;
    super::super::persist::verify_recipe(&parsed, kind, slot, choice, &sequence)?;
    Ok(output)
}

pub fn set_default(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
) -> Result<String, String> {
    let catalog = Catalog::parse_toml(source)?;
    let row = super::super::persist::default_choices(&catalog, kind, slot, choice)?;
    let mut document = super::document(source)?;
    for entry in row {
        let path = recipe_path(&document, &entry.fighter, slot, &entry.choice);
        let selected = entry.choice == choice;
        replace_property(
            table_mut(&mut document, &path)?,
            "default",
            Value::Boolean(selected),
            &[],
        );
    }
    finish(source, document)
}

pub fn delete(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    allow_missing: bool,
) -> Result<String, String> {
    let catalog = Catalog::parse_toml(source)?;
    let Some(entry) = catalog
        .entries()
        .iter()
        .find(|entry| entry.fighter_kind == kind && entry.slot == slot && entry.choice == choice)
    else {
        if allow_missing {
            validate(source)?;
            return Ok(source.into());
        }
        return Err("Section already removed; reload before deleting".into());
    };
    let mut document = super::document(source)?;
    let path = recipe_path(&document, &entry.fighter, slot, choice);
    drop(catalog);
    table_mut(&mut document, &path[..2])?.remove(&path[2]);
    // Empty parent tables are containers, not settings/recipes.
    if document[&path[0]][&path[1]].as_table().is_some_and(toml::Table::is_empty) {
        table_mut(&mut document, &path[..1])?.remove(&path[1]);
    }
    if document[&path[0]].as_table().is_some_and(toml::Table::is_empty) {
        document.as_table_mut().ok_or("Expected document")?.remove(&path[0]);
    }
    finish(source, document)
}

pub fn update_tuning(
    source: &str,
    kind: i32,
    tuning: crate::config::fighter::Tuning,
) -> Result<String, String> {
    validate(source)?;
    let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    let fighter = profiles.profile(kind).ok_or("Unknown fighter")?.name;
    let mut document = super::document(source)?;
    let mut path = [fighter.into(), "settings".into()];
    for (name, slots) in document.as_table().ok_or("Expected TOML document")? {
        if words_id(name) != fighter {
            continue;
        }
        let Some(slots) = slots.as_table() else {
            continue;
        };
        if let Some(key) = slots.keys().find(|key| key.eq_ignore_ascii_case("settings")) {
            path = [name.clone(), key.clone()];
            break;
        }
    }
    let table = table_mut(&mut document, &path)?;
    use crate::config::fighter::{Tuning, KEYS, RETIRED_KEYS};
    table.retain(|key, _| !RETIRED_KEYS.iter().any(|old| key.eq_ignore_ascii_case(old)));
    for (i, key) in KEYS.iter().enumerate() {
        if let Some(value) = tuning.saved_value(i)? {
            let value = if Tuning::is_bool(i) {
                Value::Boolean(value == 1.0)
            } else {
                Value::Float(f64::from(value))
            };
            replace_property(table, key, value, &[]);
        } else {
            table.retain(|candidate, _| !candidate.eq_ignore_ascii_case(key));
        }
    }
    finish(source, document)
}
