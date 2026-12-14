//! Direct edits of the parsed TOML document at explicit save time.
use super::*;
use crate::fighters::fighter_profiles::presets::PresetSlot;
use crate::sequence_config::{parse_slot, slot_name, valid_id, words_id, Sequence, MAX_ACTIONS};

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

fn recipe_path(
    source: &str,
    fighter: &str,
    slot: PresetSlot,
    choice: &str,
) -> Result<Vec<String>, String> {
    for (header, _) in super::sections(source)? {
        let parts: Vec<_> = header.split('.').collect();
        if parts.len() == 3
            && words_id(parts[0]) == fighter
            && parse_slot(&words_id(parts[1])) == Some(slot)
            && words_id(parts[2]) == choice
        {
            return Ok(parts.into_iter().map(str::to_owned).collect());
        }
    }
    Ok(vec![fighter.into(), slot_name(slot).into(), choice.into()])
}

fn table_mut<'a>(document: &'a mut Value, path: &[String]) -> Result<&'a mut toml::Table, String> {
    let mut value = document;
    for component in path {
        let table = value.as_table_mut().ok_or("Expected TOML table")?;
        value = table
            .entry(component.clone())
            .or_insert_with(|| Value::Table(toml::Table::new()));
    }
    value
        .as_table_mut()
        .ok_or_else(|| "Expected section table".into())
}

fn replace_property(table: &mut toml::Table, key: &str, value: Value, aliases: &[&str]) {
    let existing = table
        .keys()
        .find(|candidate| {
            candidate.eq_ignore_ascii_case(key)
                || aliases
                    .iter()
                    .any(|alias| candidate.eq_ignore_ascii_case(alias))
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
    if usize::from(sequence.len) > MAX_ACTIONS {
        return Err("Recipe exceeds the action limit; no changes saved".into());
    }
    if !valid_id(choice) {
        return Err("Invalid saved choice ID".into());
    }
    if sequence.len == 0 && sequence.mode.is_none() && sequence.builtin.is_none() {
        return Err("Add an action or delay before saving".into());
    }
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
    let path = recipe_path(source, &fighter, slot, choice)?;
    let mut document = super::document(source)?;
    let table = table_mut(&mut document, &path)?;
    if !unchanged {
        let properties = super::super::persist::recipe_properties(kind, slot, &sequence)?;
        let mut generated = toml::Table::new();
        for line in properties.lines() {
            let (key, raw) = line.split_once('=').ok_or("Invalid serialized property")?;
            let key = key.trim();
            let raw = raw.trim();
            let value = if super::string_property(key) {
                Value::String(raw.into())
            } else if let Ok(flag) = raw.parse::<bool>() {
                Value::Boolean(flag)
            } else {
                Value::Integer(raw.parse().map_err(|_| "Invalid serialized number")?)
            };
            generated.insert(key.into(), value);
        }
        // Replace in place to retain authored property order, including aliases.
        let keys: Vec<_> = table.keys().cloned().collect();
        for key in keys {
            let lower = key.to_ascii_lowercase();
            let canonical = match lower.as_str() {
                "auto_tilts" | "tilt_turn" => "auto_tilt",
                _ => lower.as_str(),
            };
            if matches!(
                canonical,
                "while_held"
                    | "ground_only"
                    | "auto_tilt"
                    | "reaction"
                    | "actions"
                    | "start_delay"
                    | "timeout"
                    | "spatial_timeout"
                    | "mode"
                    | "builtin"
                    | "activation"
            ) {
                if let Some(value) = generated.remove(canonical) {
                    table.insert(key, value);
                } else {
                    table.remove(&key);
                }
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
        let name = name.trim();
        if name.is_empty() || name.len() > 64 || name.chars().any(char::is_control) {
            return Err("Name must be 1–64 bytes without control characters".into());
        }
        replace_property(table, "name", Value::String(name.into()), &["label"]);
    }
    let output = finish(source, document)?;
    let parsed = Catalog::parse_toml(&output)?;
    let saved = parsed
        .find(kind, slot, choice)
        .ok_or("Saved recipe not found after validation")?;
    if saved.mode != sequence.mode
        || saved.builtin != sequence.builtin
        || saved.ground_only != sequence.ground_only
        || saved.reaction != sequence.reaction
        || saved.while_held != sequence.while_held
        || saved.actions() != sequence.actions()
        || saved.start_delay != sequence.start_delay
        || saved.timeout != sequence.timeout
        || saved.spatial_timeout != sequence.spatial_timeout
        || saved.auto_tilt != sequence.auto_tilt
    {
        return Err("Saved recipe did not round-trip exactly".into());
    }
    Ok(output)
}

pub fn set_default(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
) -> Result<String, String> {
    let catalog = Catalog::parse_toml(source)?;
    let target = catalog
        .entries()
        .iter()
        .find(|entry| entry.fighter_kind == kind && entry.slot == slot && entry.choice == choice)
        .ok_or("Save a recipe before selecting its startup default")?;
    if target.sequence.reaction.active() {
        return Err("Assist rules use their mode ON/OFF control and priority, not a ledge/button startup default".into());
    }
    let paths = catalog
        .entries()
        .iter()
        .filter(|entry| {
            entry.fighter_kind == kind && entry.slot == slot && !entry.sequence.reaction.active()
        })
        .map(|entry| {
            Ok((
                recipe_path(source, &entry.fighter, slot, &entry.choice)?,
                entry.choice == choice,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    drop(catalog);
    let mut document = super::document(source)?;
    for (path, selected) in paths {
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
    let path = recipe_path(source, &entry.fighter, slot, choice)?;
    drop(catalog);
    let mut document = super::document(source)?;
    table_mut(&mut document, &path[..2])?.remove(&path[2]);
    // Empty parent tables are containers, not settings/recipes.
    if document[&path[0]][&path[1]]
        .as_table()
        .is_some_and(toml::Table::is_empty)
    {
        table_mut(&mut document, &path[..1])?.remove(&path[1]);
    }
    if document[&path[0]]
        .as_table()
        .is_some_and(toml::Table::is_empty)
    {
        document
            .as_table_mut()
            .ok_or("Expected document")?
            .remove(&path[0]);
    }
    finish(source, document)
}

pub fn update_tuning(
    source: &str,
    kind: i32,
    tuning: crate::fighters::fighter_tuning::Tuning,
) -> Result<String, String> {
    let catalog = validate(source)?;
    if catalog.tuning.get(&kind) == Some(&tuning)
        && !tuning
            .0
            .iter()
            .enumerate()
            .any(|(i, value)| value.is_some() && super::super::persist::retired_tuning_field(i))
    {
        return Ok(source.to_owned());
    }
    drop(catalog);
    let profiles = crate::fighters::fighter_profiles::FighterProfiles::default();
    let fighter = profiles.profile(kind).ok_or("Unknown fighter")?.name;
    let mut path = vec![fighter.into(), "settings".into()];
    for (header, _) in super::sections(source)? {
        let parts: Vec<_> = header.split('.').collect();
        if parts.len() == 2 && words_id(parts[0]) == fighter && words_id(parts[1]) == "settings" {
            path = parts.into_iter().map(str::to_owned).collect();
            break;
        }
    }
    let mut document = super::document(source)?;
    let table = table_mut(&mut document, &path)?;
    use crate::fighters::fighter_tuning::{Tuning, KEYS};
    for (i, key) in KEYS.iter().enumerate() {
        let value = tuning.0[i].filter(|_| !super::super::persist::retired_tuning_field(i));
        if let Some(value) = value {
            if !value.is_finite() {
                return Err(format!("{key}: expected a finite value"));
            }
            let value = if Tuning::is_bool(i) {
                if value != 0.0 && value != 1.0 {
                    return Err(format!("{key}: expected a boolean setting"));
                }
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
