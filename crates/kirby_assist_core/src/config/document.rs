//! Structured shared configuration; fighter recipes belong only to fighter files.
use super::universal::LiveConfig;
use crate::sequence_config::{toml_format::template_sections, Catalog};
use crate::settings_menu::Appearance;
use toml::Value;

pub const CONFIG_PATH: &str = "sd:/ultimate/kirby_assist/configs.toml";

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

/// Recover invalid recipes and appearance without weakening gameplay settings validation.
pub fn parse_for_startup(source: &str) -> Result<(LiveConfig, Catalog, Vec<String>), String> {
    let value = document(source)?;
    let config = settings(&value)?;
    let (catalog, mut warnings) = Catalog::recover_sections(template_sections(&value)?)?;
    if let Some(menu) = value.get("menu") {
        if let Err(error) = Appearance::from_toml_value(menu.clone()) {
            warnings.push(format!("menu: {error}; using safe appearance defaults"));
        }
    }
    Ok((config, catalog, warnings))
}

pub fn parse(source: &str) -> Result<(LiveConfig, Catalog), String> {
    let value = document(source)?;
    if let Some(menu) = value.get("menu") {
        Appearance::from_toml_value(menu.clone()).map_err(|e| format!("menu: {e}"))?;
    }
    Ok((settings(&value)?, Catalog::parse_sections(template_sections(&value)?)?))
}

pub fn appearance(source: &str) -> Result<Appearance, String> {
    let value = document(source)?;
    match value.get("menu") {
        Some(section) => {
            Appearance::from_toml_value(section.clone()).map_err(|e| format!("menu: {e}"))
        }
        None => Ok(Appearance::default()),
    }
}

/// Replace known preferences, repairing invalid appearance fields while preserving
/// structured extensions. Settings and templates still require strict validation.
pub fn with_appearance(source: &str, appearance: Appearance) -> Result<String, String> {
    let mut value = document(source)?;
    let config = settings(&value)?;
    Catalog::parse_sections(template_sections(&value)?)?;
    if value.as_table().is_some_and(|root| root.is_empty()) {
        let mut settings = toml::Table::new();
        settings.insert("battle_log_stream_enabled".into(), Value::Boolean(config.battle_log_stream_enabled));
        value.as_table_mut().unwrap().insert("settings".into(), Value::Table(settings));
    }
    if let Some(settings) = value.get_mut("settings").and_then(Value::as_table_mut) {
        settings.remove("ledge_grab_button");
    }
    let menu =
        value.as_table_mut().unwrap().entry("menu").or_insert_with(|| Value::Table(toml::Table::new()));
    let table = menu.as_table_mut().ok_or("menu: expected a TOML table")?;
    // Unknown scalar preferences cannot be interpreted by this version. Preserve
    // structured extensions, but do not leave a repaired menu invalid on restart.
    let replacement = appearance.to_toml_value()?;
    table.retain(|key, value| {
        replacement.get(key).is_some() || value.is_table() || value.is_array()
    });
    for (key, field) in replacement.as_table().unwrap() {
        table.insert(key.clone(), field.clone());
    }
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
