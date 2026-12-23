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

fn sections(source: &str) -> Result<Vec<(String, toml::Table)>, String> {
    let Value::Table(root) = document(source)? else {
        return Err("Expected TOML document".into());
    };
    let mut output = Vec::new();
    collect_sections(root, &mut Vec::new(), &mut output)?;
    Ok(output)
}

fn owned_sections(source: &str, fighter: Option<&str>) -> Result<Vec<(String, toml::Table)>, String> {
    let sections = sections(source)?;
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
    if string_property(key) && !value.is_str() {
        return Err(format!("{header}.{key}: expected a TOML string"));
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
        Self::parse_sections(sections(source)?)
    }

    /// Startup-only recovery; explicit saves must use strict `parse_toml` validation.
    pub fn parse_toml_for_startup(source: &str) -> Result<(Self, Vec<String>), String> {
        Self::recover_sections(sections(source)?)
    }

    /// Startup-only aggregation; never writes an assembled catalog to disk.
    pub fn merge(&mut self, other: Self) -> Result<(), String> {
        if self.entries.len() + other.entries.len() > MAX_ENTRIES
            || self.templates.len() + other.templates.len() > MAX_TEMPLATES
        {
            return Err("Merged catalog exceeds admission limits".into());
        }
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
        if other.universal.is_some() {
            self.universal = other.universal;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/sequence_toml_format.rs"]
mod tests;

pub mod layout {
    //! Bounded, save-time presentation only. Never used by input/frame processing.
    use super::super::MAX_FILE_BYTES;
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    use crate::policies::reaction_rules::Trigger;
    const BORDER: &str = "# ========================================================================";

    /// Builds a catalog suitable for persistence from the current catalog state.
    pub fn for_save(source: &str, updated: String) -> Result<String, String> {
        if source.lines().any(|line| line.trim() == "[universal.settings]") {
            organize(&updated)
        } else {
            Ok(updated)
        }
    }

    /// Keep property bytes and per-category choice order; only move whole sections.
    pub fn organize(source: &str) -> Result<String, String> {
        if source.len() as u64 > MAX_FILE_BYTES {
            return Err("sequence file exceeds 512 KiB".into());
        }
        let mut preamble = String::new();
        let mut sections = Vec::new();
        let lines: Vec<_> = source.lines().collect();
        for (i, &line) in lines.iter().enumerate() {
            if line == BORDER
                || (line.starts_with("# ---- ") && line.ends_with(" ----"))
                || (line.starts_with('#')
                    && i > 0
                    && i + 1 < lines.len()
                    && lines[i - 1] == BORDER
                    && lines[i + 1] == BORDER)
            {
                continue;
            }
            let header = line.split('#').next().unwrap_or("").trim();
            if let Some(header) = header.strip_prefix('[').and_then(|name| name.strip_suffix(']')) {
                sections.push((header, String::new()));
            }
            let body = sections.last_mut().map_or(&mut preamble, |(_, body)| body);
            body.push_str(line);
            body.push('\n');
        }

        let mut output = String::with_capacity(source.len());
        if !preamble.trim().is_empty() {
            output.push_str(preamble.trim());
            output.push_str("\n\n");
        }
        // Index each fighter once. Preserve first appearance and the implicit
        // default within each category, including unrecognized extension slots.
        let mut groups = std::collections::HashMap::new();
        let mut fighters = Vec::new();
        for (header, body) in sections {
            let mut parts = header.split('.');
            let fighter = parts.next().unwrap_or("");
            let slot = parts.next();
            if matches!(fighter, "universal" | "template") {
                if slot.is_some() {
                    output.push_str("# ---- UNIVERSAL SETTINGS ----\n");
                    output.push_str(body.trim());
                    output.push_str("\n\n");
                }
                continue;
            }
            let blocks = groups.entry(fighter).or_insert_with(|| {
                fighters.push(fighter);
                Vec::new()
            });
            let slot = slot.unwrap_or("");
            let automatic = is_automatic(&body);
            let rank = match slot {
                _ if automatic => 100,
                "settings" => 0,
                // Only canonical slots through D-pad Right have a fixed display rank.
                _ => PresetSlot::ALL[..=PresetSlot::DpadRight as usize].iter()
                    .position(|preset| preset.token() == slot).map_or(99, |i| i + 1),
            };
            blocks.push((rank, slot, header, body));
        }

        for fighter in fighters {
            let title = format!("# {:^70}", fighter.replace('_', " ").to_uppercase());
            output.push_str(&format!("{BORDER}\n{}\n{BORDER}\n\n", title.trim_end()));
            let mut blocks = groups.remove(fighter).unwrap();
            blocks.sort_by_key(|block| block.0);
            let mut previous = String::new();
            for (rank, slot, header, body) in blocks {
                let group = match slot {
                    "settings" => "FIGHTER SETTINGS".to_owned(),
                    _ if rank == 100 => "ASSIST RULES: AUTO REACT".to_owned(),
                    _ if rank <= PresetSlot::Drop as usize + 1 => format!("LEDGE TRAPS: {}", slot.to_uppercase()),
                    _ => format!("BUTTON SEQUENCES: {}", slot.to_uppercase()),
                };
                if group != previous {
                    output.push_str(&format!("# ---- {group} ----\n"));
                    previous = group;
                }
                if slot != "settings" {
                    let name = body
                        .lines()
                        .find_map(|l| {
                            l.trim()
                                .split_once('=')
                                .filter(|(k, _)| k.trim() == "name")
                                .map(|(_, v)| v.trim())
                        })
                        .unwrap_or(header);
                    output.push_str(&format!("# ---- {name} | {header} ----\n"));
                }
                output.push_str(body.trim());
                output.push_str("\n\n");
            }
        }
        if output.len() as u64 > MAX_FILE_BYTES {
            // Decorative banners must never force a valid save over its byte limit.
            return Ok(source.to_owned());
        }
        Ok(output)
    }
    fn is_automatic(body: &str) -> bool {
        let token = body.lines().find_map(|line| {
            let (key, value) = line.split('#').next()?.split_once('=')?;
            (key.trim() == "reaction").then(|| value.trim().split(':').next().unwrap_or(""))
        });
        token.and_then(Trigger::from_token).is_some_and(|trigger| trigger != Trigger::Off)
    }

    #[cfg(test)]
    mod tests {
        include!("../../tests/unit/sequence_layout.rs");
    }
}
