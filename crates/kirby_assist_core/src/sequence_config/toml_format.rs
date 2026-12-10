//! Startup and explicit-save TOML adapters; execution uses only parsed catalogs.
use super::{Catalog, MAX_ENTRIES, MAX_FILE_BYTES, MAX_TEMPLATES};
use toml::Value;

fn document(source: &str) -> Result<Value, String> {
    if source.len() as u64 > MAX_FILE_BYTES {
        return Err("TOML file exceeds 512 KiB".into());
    }
    source.parse::<Value>().map_err(|error| error.to_string())
}

fn sections(source: &str) -> Result<Vec<(String, toml::Table)>, String> {
    fn visit(
        table: &toml::Table,
        path: &mut Vec<String>,
        output: &mut Vec<(String, toml::Table)>,
    ) -> Result<(), String> {
        if (!table.is_empty() || path.len() >= 2) && table.values().all(|value| !value.is_table()) {
            if path.len() != 2 && path.len() != 3 {
                return Err("Expected settings, template, or fighter.slot.id table".into());
            }
            output.push((path.join("."), table.clone()));
            if output.len() > MAX_ENTRIES + MAX_TEMPLATES + 128 {
                return Err("Too many TOML sections".into());
            }
            return Ok(());
        }
        for (key, value) in table {
            if key.is_empty()
                || !key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            {
                return Err(format!("Invalid table component {key:?}"));
            }
            let child = value
                .as_table()
                .ok_or_else(|| format!("{key}: values must belong to a section"))?;
            path.push(key.clone());
            if path.len() > 3 {
                return Err("TOML tables are nested too deeply".into());
            }
            visit(child, path, output)?;
            path.pop();
        }
        Ok(())
    }
    let parsed = document(source)?;
    let mut output = Vec::new();
    visit(
        parsed.as_table().ok_or("Expected TOML document")?,
        &mut Vec::new(),
        &mut output,
    )?;
    Ok(output)
}

/// Reject cross-file ownership before catalog merge or save.
pub fn validate_owner(source: &str, fighter: Option<&str>) -> Result<(), String> {
    for (header, _) in sections(source)? {
        let parts: Vec<_> = header.split('.').collect();
        let valid = match fighter {
            None => header == "universal.settings" || parts.len() == 2 && parts[0] == "template",
            Some(owner) => {
                parts[0] == owner
                    && ((parts.len() == 2 && parts[1] == "settings") || parts.len() == 3)
            }
        };
        if !valid {
            return Err(format!("Table [{header}] does not belong to this file"));
        }
    }
    Ok(())
}

/// Decode real TOML values into the existing semantic parser's section grammar.
pub fn toml_to_legacy(source: &str) -> Result<String, String> {
    let mut output = String::new();
    for (header, table) in sections(source)? {
        output.push_str(&format!("[{header}]\n"));
        for (key, value) in table {
            if !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err(format!("Invalid property {key:?}"));
            }
            if matches!(
                key.as_str(),
                "name" | "actions" | "reaction" | "mode" | "builtin" | "activation" | "auto_tilt"
            ) && !value.is_str()
            {
                return Err(format!("{header}.{key}: expected a TOML string"));
            }
            let text = match value {
                Value::String(text) => {
                    if text.contains(['\n', '\r', '#']) {
                        return Err(format!(
                            "{header}.{key}: unsupported line/comment character"
                        ));
                    }
                    if key == "name" {
                        format!("\"{text}\"")
                    } else {
                        text
                    }
                }
                Value::Integer(number) => number.to_string(),
                Value::Float(number) if number.is_finite() => number.to_string(),
                Value::Boolean(flag) => flag.to_string(),
                _ => {
                    return Err(format!(
                        "{header}.{key}: expected a string, boolean, or finite number"
                    ))
                }
            };
            output.push_str(&format!("{key} = {text}\n"));
        }
        output.push('\n');
    }
    if output.len() as u64 > MAX_FILE_BYTES {
        return Err("Decoded catalog exceeds 512 KiB".into());
    }
    Ok(output)
}

/// Explicit migration/serialization only, never an implicit runtime fallback.
pub fn legacy_to_toml(source: &str) -> Result<String, String> {
    Catalog::parse(source)?;
    let mut output = String::new();
    let mut fighter_settings = false;
    for line in source.lines() {
        let line = super::parser::strip_comment(line);
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            let header = line.trim_start_matches('[').trim_end_matches(']');
            let mut parts = header.split('.');
            fighter_settings = parts.next().is_some_and(|name| name != "universal")
                && parts.next() == Some("settings")
                && parts.next().is_none();
            output.push_str(line);
            output.push('\n');
        } else {
            let (key, raw) = line.split_once('=').ok_or("Invalid legacy property")?;
            if fighter_settings
                && crate::fighters::fighter_tuning::KEYS
                    .iter()
                    .position(|candidate| *candidate == key.trim())
                    .is_some_and(super::persist::retired_tuning_field)
            {
                continue;
            }
            let raw = raw.trim();
            let value = if matches!(
                key.trim(),
                "name" | "actions" | "reaction" | "mode" | "builtin" | "activation" | "auto_tilt"
            ) {
                let text = if key.trim() == "name" {
                    raw.strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                        .unwrap_or(raw)
                } else {
                    raw
                };
                Value::String(text.to_owned()).to_string()
            } else if raw == "true" || raw == "false" || raw.parse::<i64>().is_ok() {
                raw.to_owned()
            } else if let Ok(number) = raw.parse::<f64>() {
                if !number.is_finite() {
                    return Err("Nonfinite numeric value".into());
                }
                // TOML requires a decimal part for floating point values.
                format!("{number:?}")
            } else {
                Value::String(raw.to_owned()).to_string()
            };
            output.push_str(&format!("{} = {value}\n", key.trim()));
        }
    }
    Catalog::parse_toml(&output)?;
    Ok(output)
}

impl Catalog {
    pub fn parse_toml(source: &str) -> Result<Self, String> {
        Self::parse(&toml_to_legacy(source)?)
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
        if other
            .tuning
            .keys()
            .any(|kind| self.tuning.contains_key(kind))
            || other
                .templates
                .iter()
                .any(|item| self.templates.iter().any(|existing| existing.id == item.id))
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
mod tests {
    use super::*;

    #[test]
    fn new_toml_saves_drop_retired_tuning_but_keep_live_hidden_estimates() {
        use crate::fighters::fighter_kinds::LUCINA;
        use crate::fighters::fighter_tuning::*;
        let source = "[lucina.settings]\nauto_spacing_ground_move=2\nauto_spacing_aerial_commitment=10\nauto_spacing_minimum_drift=0.2\nauto_spacing_ground_braking=true\npunish_down_reach=12\nauto_spacing_ground_speed=0.7\nauto_spacing_maximum_drift=0.8\n[lucina.roll.test]\nstart_delay=0\nactions=opponent_input:a:0:-1:4\n";
        let before = Catalog::parse(source).unwrap();
        assert_eq!(before.tuning[&LUCINA].0[AUTO_SPACING_GROUND_MOVE], Some(2.));
        let saved = legacy_to_toml(source).unwrap();
        let after = Catalog::parse_toml(&saved).unwrap();
        assert_eq!(after.entries(), before.entries());
        for i in [
            AUTO_SPACING_GROUND_MOVE,
            AUTO_SPACING_AERIAL_COMMITMENT,
            AUTO_SPACING_MINIMUM_DRIFT,
            AUTO_SPACING_GROUND_BRAKING,
            PUNISH_DOWN_REACH,
        ] {
            assert_eq!(after.tuning[&LUCINA].0[i], None);
        }
        assert_eq!(
            after.tuning[&LUCINA].0[AUTO_SPACING_GROUND_SPEED],
            Some(0.7)
        );
        assert_eq!(
            after.tuning[&LUCINA].0[AUTO_SPACING_MAXIMUM_DRIFT],
            Some(0.8)
        );
        assert_eq!(
            legacy_to_toml(&toml_to_legacy(&saved).unwrap()).unwrap(),
            saved
        );
    }

    #[test]
    fn lucina_reaction_labels_match_preserved_authored_tilts() {
        let source =
            include_str!("../../../../deployment/ultimate/kirby_assist/fighters/lucina.toml");
        let catalog = Catalog::parse_toml(source).unwrap();
        for (choice, name, action) in [
            ("auto_roll", "Roll > Down tilt", "opponent_input:a:0:-1:4"),
            (
                "auto_air_dodge",
                "Air dodge > Up tilt",
                "opponent_input:a:0:0.6:4",
            ),
        ] {
            let entry = catalog
                .entries()
                .iter()
                .find(|entry| entry.choice == choice)
                .unwrap();
            assert_eq!(entry.name.as_deref(), Some(name));
            let expected = Catalog::parse(&format!(
                "[lucina.roll.test]\nstart_delay=0\nactions={action}\n"
            ))
            .unwrap();
            assert_eq!(
                entry.sequence.actions(),
                expected.entries()[0].sequence.actions()
            );
        }
    }

    #[test]
    fn real_toml_roundtrip_and_ownership() {
        let source = "[kirby.neutral.test]\nname = \"Quoted \\\"move\\\"\"\nstart_delay = 0\ndefault = true\nactions = \"wait:1\"\n";
        let catalog = Catalog::parse_toml(source).unwrap();
        assert_eq!(
            catalog.entries()[0].name.as_deref(),
            Some("Quoted \"move\"")
        );
        validate_owner(source, Some("kirby")).unwrap();
        assert!(validate_owner(source, Some("mario")).is_err());
        assert!(validate_owner(source, None).is_err());
        let converted = legacy_to_toml(&toml_to_legacy(source).unwrap()).unwrap();
        assert_eq!(Catalog::parse_toml(&converted).unwrap(), catalog);
    }
    #[test]
    fn legacy_names_preserve_string_type_during_migration() {
        for name in [
            "123",
            "true",
            "false",
            "1.25",
            "NaN",
            "Normal move",
            "\"123\"",
        ] {
            let source =
                format!("[kirby.neutral.test]\nname={name}\nstart_delay=0\nactions=wait:1\n");
            let expected = Catalog::parse(&source).unwrap();
            let converted = legacy_to_toml(&source).unwrap();
            assert_eq!(Catalog::parse_toml(&converted).unwrap(), expected, "{name}");
        }
    }

    #[test]
    fn rejects_invalid_toml_and_semantics() {
        assert!(Catalog::parse_toml("[kirby.neutral.test]\nactions = wait:1\n").is_err());
        assert!(Catalog::parse_toml(
            "[kirby.neutral.test]\nstart_delay = 0\nactions = \"unknown_action\"\n"
        )
        .is_err());
        assert!(Catalog::parse_toml(
            "[kirby.neutral.test]\nstart_delay = 0\nactions = [\"wait:1\"]\n"
        )
        .is_err());
        assert!(Catalog::parse_toml(
            "[kirby.neutral.test]\nstart_delay = 0\nstart_delay = 1\nactions = \"wait:1\"\n"
        )
        .is_err());
    }
}
