//! Direct edits of the parsed TOML document at explicit save time.
use super::*;
use crate::sequence_config::persist as recipes;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::sequence_config::{words_id, Sequence};

fn validate(source: &str) -> Result<Catalog, String> {
    let catalog = Catalog::parse_toml(source)?;
    recipes::validate_catalog(&catalog)?;
    Ok(catalog)
}

fn serialize(source: &str, document: Value) -> Result<(String, Catalog), String> {
    let output = toml::to_string(&document).map_err(|error| error.to_string())?;
    let catalog = validate(&output)?;
    // A semantic no-op must not trigger disk writes or conflict recovery.
    if document == super::document(source)? {
        Ok((source.to_owned(), catalog))
    } else {
        Ok((output, catalog))
    }
}

fn fighter_tables<'a>(
    fighters: &'a toml::Table,
    fighter: &'a str,
) -> impl Iterator<Item = (&'a String, &'a toml::Table)> {
    fighters.iter()
        .filter(move |(name, _)| words_id(name) == fighter)
        .filter_map(|(name, value)| value.as_table().map(|slots| (name, slots)))
}

/// Keep the original spelling of table names.
fn recipe_path(document: &Value, fighter: &str, slot: PresetSlot, choice: &str) -> [String; 3] {
    let canonical = || [fighter.into(), slot.token().into(), choice.into()];
    let Some(fighters) = document.as_table() else { return canonical() };
    for (name, slots) in fighter_tables(fighters, fighter) {
        for (key, recipes) in slots {
            if PresetSlot::from_token(&words_id(key)) != Some(slot) {
                continue;
            }
            let Some(recipes) = recipes.as_table() else { continue };
            if let Some(id) = recipes.keys().find(|id| words_id(id) == choice) {
                return [name.clone(), key.clone(), id.clone()];
            }
        }
    }
    canonical()
}

fn table_mut<'a>(document: &'a mut Value, path: &[String]) -> Result<&'a mut toml::Table, String> {
    let mut value = document;
    for component in path {
        let table = value.as_table_mut().ok_or("Expected TOML table")?;
        value = table.entry(component.clone()).or_insert_with(|| Value::Table(toml::Table::new()));
    }
    value.as_table_mut().ok_or_else(|| "Expected section table".into())
}

fn replace_property(table: &mut toml::Table, key: &str, value: Value) {
    let existing = table
        .keys()
        .find(|candidate| candidate.eq_ignore_ascii_case(key))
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
    let edit = RecipeEdit { slot, choice, sequence: &sequence, allow_new, name };
    update_batch(source, kind, &[edit], None)
}

fn apply_recipe(
    document: &mut Value, catalog: &Catalog, kind: i32, slot: PresetSlot, choice: &str,
    sequence: &Sequence, allow_new: bool, name: Option<&str>,
) -> Result<(), String> {
    recipes::validate_recipe(choice, sequence)?;
    let existing = catalog.entry(kind, slot, choice);
    if existing.is_none() && !allow_new {
        return Err("This section was removed from fighter TOML; reload before saving".into());
    }
    let fighter = recipes::fighter_header(kind, existing)?;
    let is_new = existing.is_none();
    let replace_actions = existing.is_none_or(|entry| entry.sequence != *sequence);
    let path = recipe_path(document, &fighter, slot, choice);
    let table = table_mut(document, &path)?;
    if replace_actions {
        let mut generated = toml::Table::new();
        for (key, value) in recipes::recipe_properties(kind, slot, sequence)? {
            use recipes::PropertyValue;
            let value = match value {
                PropertyValue::Text(value) => Value::String(value),
                PropertyValue::Bool(value) => Value::Boolean(value),
                PropertyValue::Frames(value) => Value::Integer(i64::from(value)),
            };
            generated.insert(key.into(), value);
        }
        // Replace in place to retain authored property order.
        let keys: Vec<_> = table.keys().cloned().collect();
        for key in keys {
            let Some(property) = super::super::parser::playback_key(&key.to_ascii_lowercase()) else {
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
        table.insert("name".into(), Value::String(recipes::CUSTOM_NAME.into()));
        table.insert("default".into(), Value::Boolean(false));
    }
    if let Some(name) = name {
        let name = super::super::parser::validate_name(name.trim())
            .map_err(|_| "Name must be 1–64 bytes without control characters")?;
        replace_property(table, "name", Value::String(name.into()));
    }
    Ok(())
}

pub struct RecipeEdit<'a> {
    pub slot: PresetSlot,
    pub choice: &'a str,
    pub sequence: &'a Sequence,
    pub allow_new: bool,
    pub name: Option<&'a str>,
}

/// All edits refer to distinct choices in the same original fighter catalog.
pub fn update_batch(
    source: &str, kind: i32, edits: &[RecipeEdit<'_>], tuning: Option<crate::config::fighter::Tuning>,
) -> Result<String, String> {
    let catalog = Catalog::parse_toml(source)?;
    let mut document = super::document(source)?;
    for (i, edit) in edits.iter().enumerate() {
        if edits[..i].iter().any(|old| old.slot == edit.slot && old.choice == edit.choice) {
            return Err("Duplicate recipe in save group".into());
        }
        apply_recipe(&mut document, &catalog, kind, edit.slot, edit.choice, edit.sequence, edit.allow_new, edit.name)?;
    }
    if let Some(value) = tuning {
        apply_tuning(&mut document, kind, value)?;
    }
    let (output, parsed) = serialize(source, document)?;
    for edit in edits {
        recipes::verify_recipe(&parsed, kind, edit.slot, edit.choice, edit.sequence)?;
    }
    Ok(output)
}

pub fn set_default(source: &str, kind: i32, slot: PresetSlot, choice: &str) -> Result<String, String> {
    let catalog = Catalog::parse_toml(source)?;
    let row = recipes::default_choices(&catalog, kind, slot, choice)?;
    let mut document = super::document(source)?;
    for entry in row {
        let path = recipe_path(&document, &entry.fighter, slot, &entry.choice);
        let selected = entry.choice == choice;
        replace_property(table_mut(&mut document, &path)?, "default", Value::Boolean(selected));
    }
    serialize(source, document).map(|(text, _)| text)
}

pub fn delete(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    allow_missing: bool,
) -> Result<String, String> {
    let catalog = Catalog::parse_toml(source)?;
    let Some(entry) = recipes::deletion_target(&catalog, kind, slot, choice, allow_missing)? else {
        return Ok(source.into());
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
    serialize(source, document).map(|(text, _)| text)
}

pub fn update_tuning(
    source: &str,
    kind: i32,
    tuning: crate::config::fighter::Tuning,
) -> Result<String, String> {
    validate(source)?;
    let mut document = super::document(source)?;
    apply_tuning(&mut document, kind, tuning)?;
    serialize(source, document).map(|(text, _)| text)
}

fn apply_tuning(
    document: &mut Value, kind: i32, tuning: crate::config::fighter::Tuning,
) -> Result<(), String> {
    let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    let fighter = profiles.profile(kind).ok_or("Unknown fighter")?.name;
    let mut path = [fighter.into(), "settings".into()];
    let fighters = document.as_table().ok_or("Expected TOML document")?;
    for (name, slots) in fighter_tables(fighters, fighter) {
        if let Some(key) = slots.keys().find(|key| key.eq_ignore_ascii_case("settings")) {
            path = [name.clone(), key.clone()];
            break;
        }
    }
    let table = table_mut(document, &path)?;
    use crate::config::fighter::{Tuning, KEYS};
    for (i, key) in KEYS.iter().enumerate() {
        if let Some(value) = tuning.saved_value(i)? {
            let value = if Tuning::is_bool(i) {
                Value::Boolean(value == 1.0)
            } else {
                Value::Float(f64::from(value))
            };
            replace_property(table, key, value);
        } else {
            table.retain(|candidate, _| !candidate.eq_ignore_ascii_case(key));
        }
    }
    Ok(())
}
