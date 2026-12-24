//! Startup and explicit-save TOML adapters; execution uses only parsed catalogs.
use super::{Catalog, MAX_ENTRIES, MAX_FILE_BYTES, MAX_TEMPLATES};
use toml::Value;
#[path = "toml_persist.rs"]
pub mod persist;

pub(super) fn string_property(key: &str) -> bool {
    matches!(key, "name" | "actions" | "reaction" | "mode" | "builtin" | "activation")
}

pub(super) fn document(source: &str) -> Result<Value, String> {
    if source.len() as u64 > MAX_FILE_BYTES {
        return Err("TOML file exceeds 512 KiB".into());
    }
    source.parse::<Value>().map_err(|error| error.to_string())
}

/// Compare all persisted TOML data, including inert keys and extensions.
pub fn same_document(left: &str, right: &str) -> Result<bool, String> {
    Ok(document(left)? == document(right)?)
}

fn collect_sections(
    table: toml::Table,
    path: &mut Vec<String>,
    output: &mut Vec<(String, toml::Table)>,
) -> Result<(), String> {
    if path.len() == 3
        || path.len() == 2 && (path[0] == "template" || path[1].eq_ignore_ascii_case("settings"))
    {
        if output.len() >= MAX_ENTRIES + MAX_TEMPLATES + 128 {
            return Err("Too many TOML sections".into());
        }
        output.push((path.join("."), table));
        return Ok(());
    }
    for (key, value) in table {
        if key.is_empty() || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
            return Err(format!("Invalid table component {key:?}"));
        }
        let Value::Table(child) = value else {
            return Err(format!("{key}: values must belong to a section"));
        };
        path.push(key);
        collect_sections(child, path, output)?;
        path.pop();
    }
    Ok(())
}

/// Shared settings are parsed once. Starting at "template" keeps fighter tables
/// out of the shared recipe catalog.
pub(crate) fn template_sections(document: &Value) -> Result<Vec<(String, toml::Table)>, String> {
    let mut output = Vec::new();
    if let Some(section) = document.get("template") {
        let templates = section.as_table().ok_or("Expected a template table")?;
        collect_sections(templates.clone(), &mut vec!["template".into()], &mut output)?;
    }
    Ok(output)
}

fn sections(source: &str, owner: Option<&str>) -> Result<Vec<(String, toml::Table)>, String> {
    let Value::Table(root) = document(source)? else {
        return Err("Expected TOML document".into());
    };
    // Flattening drops empty tables. Remember foreign roots even if they have no recipes.
    let foreign = owner.and_then(|expected| root.keys().find(|name| *name != expected).cloned());
    let mut output = Vec::new();
    collect_sections(root, &mut Vec::new(), &mut output)?;
    if let Some(name) = foreign {
        let header = output.iter().map(|(header, _)| header.as_str())
            .find(|header| header.split('.').next() == Some(name.as_str())).unwrap_or(&name);
        return Err(format!("Table [{header}] does not belong to this file"));
    }
    Ok(output)
}

fn owned_sections(source: &str, fighter: Option<&str>) -> Result<Vec<(String, toml::Table)>, String> {
    let sections = sections(source, Some(fighter.unwrap_or("template")))?;
    for (header, _) in &sections {
        let mut parts = header.split('.');
        let owner = parts.next();
        let slot = parts.next();
        let recipe = parts.next();
        let valid = match fighter {
            None => owner == Some("template") && slot.is_some() && recipe.is_none(),
            Some(expected) => owner == Some(expected) && (slot == Some("settings") || recipe.is_some()),
        };
        if !valid {
            return Err(format!("Table [{header}] does not belong to this file"));
        }
    }
    Ok(sections)
}

pub fn validate_owner(source: &str, fighter: Option<&str>) -> Result<(), String> {
    owned_sections(source, fighter).map(drop)
}

/// Decode scalar recipe properties without losing string values.
pub(super) fn property_text(header: &str, key: &str, value: Value) -> Result<String, String> {
    let valid = if string_property(key) {
        value.is_str()
    } else if let Some(index) = crate::config::fighter::KEYS.iter().position(|name| *name == key) {
        if crate::config::fighter::Tuning::is_bool(index) {
            value.is_bool()
        } else {
            value.is_float() || value.is_integer()
        }
    } else if matches!(key, "default" | "while_held" | "ground_only") {
        value.is_bool()
    } else {
        value.is_integer()
    };
    if !valid {
        return Err(format!("{header}.{key}: incorrect TOML value type"));
    }
    match value {
        Value::String(text) => Ok(text),
        Value::Integer(number) => Ok(number.to_string()),
        Value::Float(number) if number.is_finite() => Ok(number.to_string()),
        Value::Boolean(flag) => Ok(flag.to_string()),
        _ => Err(format!("{header}.{key}: expected a string, boolean, or finite number")),
    }
}

impl Catalog {
    pub fn parse_fighter_toml(source: &str, owner: &str) -> Result<Self, String> {
        Self::parse_sections(owned_sections(source, Some(owner))?)
    }

    /// Check file ownership before startup recovery can discard invalid recipes.
    pub fn load_fighter_toml(source: &str, owner: &str) -> Result<(Self, Vec<String>), String> {
        Self::recover_sections(owned_sections(source, Some(owner))?)
    }

    pub fn parse_toml(source: &str) -> Result<Self, String> {
        Self::parse_sections(sections(source, None)?)
    }

    /// Startup-only recovery; explicit saves must use strict `parse_toml` validation.
    pub fn parse_toml_for_startup(source: &str) -> Result<(Self, Vec<String>), String> {
        Self::recover_sections(sections(source, None)?)
    }

    /// Startup-only aggregation; never writes an assembled catalog to disk.
    pub fn merge(&mut self, other: Self) -> Result<(), String> {
        if self.entries.len() + other.entries.len() > MAX_ENTRIES
            || self.templates.len() + other.templates.len() > MAX_TEMPLATES
        {
            return Err("Merged catalog exceeds admission limits".into());
        }
        #[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
        if self.universal.is_some() && other.universal.is_some() {
            return Err("Duplicate universal settings".into());
        }
        if other.entries.iter().any(|entry| {
            self.entries.iter().any(|existing| {
                existing.fighter_kind == entry.fighter_kind
                    && existing.slot == entry.slot
                    && existing.choice == entry.choice
            })
        }) {
            return Err("Duplicate merged fighter choice".into());
        }
        if other.tuning.keys().any(|kind| self.tuning.contains_key(kind))
            || other.templates.iter().any(|item| self.templates.iter().any(|existing| existing.id == item.id))
        {
            return Err("Duplicate merged settings or template".into());
        }
        self.entries.extend(other.entries);
        self.templates.extend(other.templates);
        self.tuning.extend(other.tuning);
        #[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
        if other.universal.is_some() {
            self.universal = other.universal;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/sequence_toml_format.rs"]
mod tests;

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
pub use super::parser::legacy::layout;
