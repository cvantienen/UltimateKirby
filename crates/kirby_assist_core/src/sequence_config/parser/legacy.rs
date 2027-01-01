//! Desktop-only reader for migration and historical fixtures.
use super::*;

fn text_header(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.strip_suffix(']')
}

fn strip_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or("").trim()
}

/// Parses the name.
fn parse_name(value: &str, line_number: usize) -> Result<String, String> {
    let value = if value.starts_with('"') || value.ends_with('"') {
        value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or_else(|| format!("line {line_number}: name needs matching quotes"))?
    } else {
        value
    };
    validate_name(value)
        .map(str::to_owned)
        .map_err(|error| format!("line {line_number}: {error}"))
}

impl crate::live_input::LiveConfig {
    /// Desktop compatibility for old section bodies; runtime input is always typed TOML.
    pub fn parse(contents: &str) -> Result<Self, String> {
        Self::from_toml_table(&Self::legacy_table(contents)?)
    }

    pub fn legacy_table(contents: &str) -> Result<toml::Table, String> {
        let mut table = toml::Table::new();
        let mut config = Self::default();
        for (index, raw) in contents.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let invalid = || format!("invalid config line {}: {line}", index + 1);
            let (key, value) = line.split_once('=').ok_or_else(invalid)?;
            let (key, text) = (key.trim(), value.trim());
            let value = if matches!(key, "control_layout" | "auto_di_mode") {
                toml::Value::String(text.into())
            } else if let Ok(flag) = text.parse::<bool>() {
                toml::Value::Boolean(flag)
            } else if let Ok(number) = text.parse::<i64>() {
                toml::Value::Integer(number)
            } else {
                toml::Value::Float(text.parse().map_err(|_| invalid())?)
            };
            config.apply(key, &value).map_err(|_| invalid())?;
            table.insert(key.into(), value);
        }
        Ok(table)
    }
}

impl Catalog {
    /// Read historical combined text. Never used by startup or TOML validation.
    pub fn parse(source: &str) -> Result<Self, String> {
        Self::read_legacy(source, true, |_, _, _| Ok(()))
    }

    fn read_legacy(
        source: &str,
        keep_globals: bool,
        mut visit: impl FnMut(&str, &str, &str) -> Result<(), String>,
    ) -> Result<Self, String> {
        if source.len() as u64 > MAX_FILE_BYTES {
            return Err("sequence file exceeds 512 KiB".into());
        }
        let headers = source
            .lines()
            .filter_map(|line| text_header(strip_comment(line)));
        let mut parser = Parser::new(count_sections(headers)?)?;
        let mut universal = None;
        let mut keys = std::collections::BTreeSet::new();
        let mut section = "";
        for (index, raw) in source.lines().enumerate() {
            let line = strip_comment(raw);
            if line.is_empty() {
                continue;
            }
            let number = index + 1;
            if let Some(header) = text_header(line) {
                section = header;
                if header == "universal.settings" {
                    parser.finish_section()?;
                    if universal.replace(String::new()).is_some() {
                        return Err(format!("line {number}: duplicate universal settings"));
                    }
                } else {
                    parser.open_section(header, number)?;
                    visit(section, "", "")?;
                }
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("line {number}: expected key = value"))?;
            let (key, value) = (key.trim(), value.trim());
            if section == "universal.settings" {
                let key = key.to_ascii_lowercase();
                if !keys.insert(key.clone()) {
                    return Err(format!("line {number}: duplicate universal key {key}"));
                }
                if let Some(settings) = &mut universal {
                    settings.push_str(&format!("{key} = {value}\n"));
                }
            } else if key.eq_ignore_ascii_case("name") {
                let name = parse_name(value, number)?;
                parser.property_value(key, &name, number)?;
                visit(section, key, &name)?;
            } else {
                parser.property_value(key, value, number)?;
                visit(section, key, value)?;
            }
        }
        let mut catalog = parser.finish()?;
        if !keep_globals {
            return Ok(catalog);
        }
        if let Some(settings) = universal.as_deref() {
            validate_universal_settings(settings)?;
        }
        catalog.universal = universal;
        Ok(catalog)
    }
}

#[inline(never)]
fn validate_universal_settings(settings: &str) -> Result<(), String> {
    crate::live_input::LiveConfig::parse(settings)
        .map(|_| ())
        .map_err(|e| format!("universal.settings: {e}"))
}

impl Catalog {
    /// Convert only on explicit host request. Keep authored action tokens and
    /// choice order; verify every output through the actual startup schema.
    pub fn split_legacy(source: &str) -> Result<toml::Table, String> {
        use toml::Value;
        let mut root = toml::Table::new();
        let catalog = Self::read_legacy(source, false, |header, key, raw| {
            let mut table = &mut root;
            for part in header.split('.') {
                table = table
                    .entry(words_id(part))
                    .or_insert_with(|| Value::Table(toml::Table::new()))
                    .as_table_mut()
                    .ok_or("Conflicting legacy sections")?;
            }
            if key.is_empty() {
                return Ok(());
            }
            let key = key.to_ascii_lowercase();
            let value = if super::super::toml_format::string_property(&key) {
                Value::String(raw.into())
            } else if let Ok(flag) = raw.parse() {
                Value::Boolean(flag)
            } else if let Ok(integer) = raw.parse() {
                Value::Integer(integer)
            } else {
                Value::Float(raw.parse().map_err(|_| format!("Invalid {header}.{key}"))?)
            };
            if table.insert(key.clone(), value).is_some() {
                return Err(format!("Duplicate {header}.{key}"));
            }
            Ok(())
        })?;
        let profiles = FighterProfiles::default();
        catalog.validate(&profiles)?;
        Ok(root)
    }
}
