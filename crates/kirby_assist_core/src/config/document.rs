//! Structured shared configuration; fighter recipes belong only to fighter files.
use super::universal::LiveConfig;
use crate::sequence_config::{toml_format::template_sections, Catalog};
use crate::settings_menu::Appearance;
use toml::Value;
use std::io::{self, Read};

pub const MAX_AGGREGATE_BYTES: u64 = 4 * 1024 * 1024;
pub const CONFIG_PATH: &str = "sd:/ultimate/kirby_assist/configs.toml";
pub const FIGHTERS_PATH: &str = "sd:/ultimate/kirby_assist/fighters";

/// Bound the read itself, even if the file grows. `None` means it exceeded the limit.
pub fn read_bounded_bytes(reader: impl std::io::Read) -> std::io::Result<Option<Vec<u8>>> {
    use crate::sequence_config::MAX_FILE_BYTES;
    let mut bytes = Vec::new();
    reader.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= MAX_FILE_BYTES).then_some(bytes))
}

pub fn read_bounded_text(reader: impl Read) -> io::Result<String> {
    use crate::sequence_config::MAX_FILE_BYTES;
    let bytes = read_bounded_bytes(reader)?.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, format!("file exceeds {MAX_FILE_BYTES} bytes"))
    })?;
    String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn document(source: &str) -> Result<Value, String> {
    if source.len() as u64 > crate::sequence_config::MAX_FILE_BYTES {
        return Err("Configuration exceeds 512 KiB".into());
    }
    let value = source.parse::<Value>().map_err(|e| e.to_string())?;
    for (key, section) in value.as_table().ok_or("Expected TOML document")? {
        if !matches!(key.as_str(), "settings" | "menu" | "template") {
            return Err(format!("Table [{key}] does not belong in configs.toml"));
        }
        if !section.is_table() {
            return Err(format!("{key}: expected a TOML table"));
        }
    }
    Ok(value)
}

fn settings(value: &Value) -> Result<LiveConfig, String> {
    let table = value.get("settings").and_then(Value::as_table);
    let mut config = match table {
        Some(section) => LiveConfig::from_toml_table(section)?,
        None => LiveConfig::default(),
    };
    // Existing documents predating streaming must not silently start writing during play.
    if value.as_table().is_some_and(|root| !root.is_empty())
        && !table.is_some_and(|section| section.contains_key("battle_log_stream_enabled"))
    {
        config.battle_log_stream_enabled = false;
    }
    Ok(config)
}

fn menu_appearance(value: &Value) -> Result<Appearance, String> {
    match value.get("menu") {
        Some(section) => Appearance::from_toml_value(section.clone()).map_err(|e| format!("menu: {e}")),
        None => Ok(Appearance::default()),
    }
}

pub struct StartupConfig {
    pub config: LiveConfig,
    pub catalog: Catalog,
    pub appearance: Appearance,
    pub appearance_status: Option<String>,
    pub warnings: Vec<String>,
}

/// Resolve gameplay and appearance from the same read of configs.toml.
pub fn startup(source: &str) -> Result<StartupConfig, String> {
    let value = document(source)?;
    let config = settings(&value)?;
    let (catalog, mut warnings) = Catalog::recover_sections(template_sections(&value)?)?;
    let (appearance, appearance_status) = match menu_appearance(&value) {
        Ok(appearance) => (appearance, None),
        Err(error) => {
            warnings.push(format!("{error}; using safe appearance defaults"));
            (Appearance::default(), Some("Invalid configuration menu section; using safe defaults".into()))
        }
    };
    Ok(StartupConfig { config, catalog, appearance, appearance_status, warnings })
}

pub fn parse_for_startup(source: &str) -> Result<(LiveConfig, Catalog, Vec<String>), String> {
    let shared = startup(source)?;
    Ok((shared.config, shared.catalog, shared.warnings))
}

pub fn parse(source: &str) -> Result<(LiveConfig, Catalog), String> {
    let value = document(source)?;
    menu_appearance(&value)?;
    Ok((settings(&value)?, Catalog::parse_sections(template_sections(&value)?)?))
}

pub fn appearance(source: &str) -> Result<Appearance, String> {
    menu_appearance(&document(source)?)
}

/// Replace known preferences, repairing invalid appearance fields while preserving
/// structured extensions. Settings and templates still require strict validation.
pub fn with_appearance(source: &str, appearance: Appearance) -> Result<String, String> {
    let mut value = document(source)?;
    let config = settings(&value)?;
    Catalog::parse_sections(template_sections(&value)?)?;
    let root = value.as_table_mut().ok_or("Expected TOML document")?;
    if root.is_empty() {
        let mut settings = toml::Table::new();
        settings.insert("battle_log_stream_enabled".into(), Value::Boolean(config.battle_log_stream_enabled));
        root.insert("settings".into(), Value::Table(settings));
    }
    let menu = root.entry("menu").or_insert_with(|| Value::Table(toml::Table::new()));
    let table = menu.as_table_mut().ok_or("menu: expected a TOML table")?;
    // Unknown scalar preferences cannot be interpreted by this version. Preserve
    // structured extensions, but do not leave a repaired menu invalid on restart.
    let replacement = appearance.to_toml_value()?;
    table.retain(|key, value| {
        replacement.get(key).is_some() || value.is_table() || value.is_array()
    });
    let Value::Table(fields) = replacement else { return Err("menu: expected a TOML table".into()) };
    table.extend(fields);
    Appearance::from_toml_value(Value::Table(table.clone()))?;
    let text = toml::to_string_pretty(&value).map_err(|e| e.to_string())?;
    if text.len() as u64 > crate::sequence_config::MAX_FILE_BYTES {
        return Err("Configuration exceeds 512 KiB".into());
    }
    Ok(text)
}

#[cfg(test)]
#[path = "../../tests/unit/central_config.rs"]
mod tests;
