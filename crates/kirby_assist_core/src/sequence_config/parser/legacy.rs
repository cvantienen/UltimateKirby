//! Desktop-only reader for migration and historical fixtures.
use super::*;

fn text_header(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.strip_suffix(']')
}

/// A line without its `#` comment. Every reader and writer of the file uses
/// this one rule, so they agree on what a header or key line is.
pub(crate) fn strip_comment(line: &str) -> &str {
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
        Self::read_legacy(source, |_, _, _| Ok(()))
    }

    fn read_legacy(
        source: &str,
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
        let catalog = Self::read_legacy(source, |header, key, raw| {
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
        if let Some(settings) = &catalog.universal {
            let settings = crate::live_input::LiveConfig::legacy_table(settings)?;
            root.insert("settings".into(), Value::Table(settings));
        }
        Ok(root)
    }
}

pub(crate) mod persist {
    //! Desktop fixture compatibility only. Live saves always edit TOML.
    use crate::sequence_config::{persist::*, *};

    /// Replace only one recipe's actions/timings, preserving its label, default and
    /// every other section. A new Custom recipe gets a separate, nondefault entry.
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

    /// Walk the text once. Only selected headers get new properties, and
    /// untouched lines (including comments and line endings) pass through verbatim.
    fn rewrite_sections(
        source: &str,
        mut replacement: impl FnMut(&str) -> Option<String>,
        remove_key: impl Fn(&str) -> bool,
    ) -> (String, bool) {
        let mut output = String::with_capacity(source.len());
        let mut selected = false;
        let mut found = false;
        for raw in source.split_inclusive('\n') {
            let line = super::strip_comment(raw);
            if line.starts_with('[') && line.ends_with(']') {
                output.push_str(raw);
                let properties = replacement(line);
                selected = properties.is_some();
                if let Some(properties) = properties {
                    found = true;
                    if !raw.ends_with('\n') {
                        output.push('\n');
                    }
                    output.push_str(&properties);
                }
            } else if !selected
                || !line
                    .split_once('=')
                    .is_some_and(|(key, _)| remove_key(key.trim()))
            {
                output.push_str(raw);
            }
        }
        (output, found)
    }

    impl std::fmt::Display for PropertyValue {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Text(value) => write!(f, "{value}"),
                Self::Bool(value) => write!(f, "{value}"),
                Self::Frames(value) => write!(f, "{value}"),
            }
        }
    }

    /// Select exactly one startup default in this fighter/category. Other sections
    /// remain byte-for-byte unchanged. Call after update_named to allow new recipes.
    pub fn set_default(
        source: &str,
        kind: i32,
        slot: PresetSlot,
        choice: &str,
    ) -> Result<String, String> {
        let catalog = Catalog::parse(source)?;
        let row = default_choices(&catalog, kind, slot, choice)?;
        let (output, _) = rewrite_sections(
            source,
            |header| {
                let id = section_choice(header, &row[0].fighter, slot)?;
                row.iter()
                    .any(|entry| entry.choice == id)
                    .then(|| format!("default = {}\n", id == choice))
            },
            |key| words_id(key) == "default",
        );
        // The row borrows source entries. Release both before the second complete
        // parse, so default saves use the same bounded peak as ordinary saves.
        drop(row);
        drop(catalog);
        validate_output(&output)?;
        crate::sequence_config::layout::for_save(source, output)
    }

    fn section_choice(header: &str, fighter: &str, slot: PresetSlot) -> Option<String> {
        let mut parts = header.strip_prefix('[')?.strip_suffix(']')?.split('.');
        if words_id(parts.next()?) != fighter
            || PresetSlot::from_token(&words_id(parts.next()?)) != Some(slot)
        {
            return None;
        }
        let choice = words_id(parts.next()?);
        parts.next().is_none().then_some(choice)
    }

    /// Parses and validates replacement text without publishing runtime menus.
    ///
    /// This checks all recipes against default fighter profiles. It
    /// returns validation only: callers still own disk backup, atomic replacement
    /// and read-back verification. No gameplay state or file is changed here.
    pub fn validate_output(source: &str) -> Result<(), String> {
        let catalog = Catalog::parse(source)?;
        validate_catalog(&catalog)
    }

    /// Update one named recipe while preserving unrelated sections.
    pub fn update_named(
        source: &str,
        kind: i32,
        slot: PresetSlot,
        choice: &str,
        sequence: Sequence,
        allow_new: bool,
        name: Option<&str>,
    ) -> Result<String, String> {
        validate_recipe(choice, &sequence)?;
        let catalog = Catalog::parse(source)?;
        let existing = catalog.entry(kind, slot, choice);
        if existing.is_none() && !allow_new {
            return Err("This section was removed from sequences.txt; reload before saving".into());
        }
        let rename = if let Some(name) = name {
            let error = "Name must be 1–64 bytes without quotes, # or control characters";
            let name = parser::validate_name(name.trim()).map_err(|_| error)?;
            if name.contains(['#', '"']) {
                return Err(error.into());
            }
            let current = existing.map(|entry| {
                entry
                    .name
                    .clone()
                    .unwrap_or_else(|| choice.replace('_', " "))
            });
            (current.as_deref() != Some(name)).then_some(name)
        } else {
            None
        };
        let replace_actions = existing.is_none_or(|entry| entry.sequence != sequence);
        if !replace_actions && rename.is_none() {
            validate_catalog(&catalog)?;
            return Ok(source.to_owned());
        }
        let fighter_entry = existing.or_else(|| {
            catalog
                .entries()
                .iter()
                .find(|entry| entry.fighter_kind == kind)
        });
        let fighter = fighter_header(kind, fighter_entry)?;
        drop(catalog);

        use std::fmt::Write;
        let mut properties = String::new();
        if let Some(name) = rename {
            writeln!(properties, "name = {name}").unwrap();
        }
        if replace_actions {
            for (key, value) in recipe_properties(kind, slot, &sequence)? {
                writeln!(properties, "{key} = {value}").unwrap();
            }
        }
        let (mut output, found) = rewrite_sections(
            source,
            |header| {
                (section_choice(header, &fighter, slot).as_deref() == Some(choice))
                    .then(|| properties.clone())
            },
            |key| {
                let key = key.to_ascii_lowercase();
                rename.is_some() && key == "name"
                    || replace_actions
                        && (key == "tilt_turn" || parser::playback_key(&key).is_some())
            },
        );
        if !found {
            if !allow_new {
                return Err("Could not locate original section".into());
            }
            writeln!(output, "\n[{fighter}.{}.{choice}]", slot.token()).unwrap();
            output.push_str(&properties);
            if rename.is_none() {
                writeln!(output, "name = {CUSTOM_NAME}").unwrap();
            }
            output.push_str("default = false\n");
        }
        let parsed = Catalog::parse(&output)?;
        validate_catalog(&parsed)?;
        verify_recipe(&parsed, kind, slot, choice, &sequence)?;
        drop(parsed);
        crate::sequence_config::layout::for_save(source, output)
    }

    pub fn delete(
        source: &str,
        kind: i32,
        slot: PresetSlot,
        choice: &str,
        allow_missing: bool,
    ) -> Result<String, String> {
        let catalog = Catalog::parse(source)?;
        let Some(entry) = deletion_target(&catalog, kind, slot, choice, allow_missing)? else {
            return Ok(source.into());
        };
        let mut inside = false;
        let mut output = String::with_capacity(source.len());
        for line in source.split_inclusive('\n') {
            let clean = super::strip_comment(line);
            if clean.starts_with('[') && clean.ends_with(']') {
                inside = section_choice(clean, &entry.fighter, slot).as_deref() == Some(choice);
            }
            if !inside || clean.is_empty() {
                output.push_str(line);
            }
        }
        drop(catalog);
        validate_output(&output)?;
        crate::sequence_config::layout::for_save(source, output)
    }

    /// Replace only one fighter's policy section, preserving recipes verbatim.
    pub fn update_tuning(
        source: &str,
        kind: i32,
        tuning: crate::config::fighter::Tuning,
    ) -> Result<String, String> {
        use crate::config::fighter::{Tuning, HINTS, KEYS};
        let catalog = Catalog::parse(source)?;
        validate_catalog(&catalog)?;
        if catalog.tuning.get(&kind) == Some(&tuning) {
            return Ok(source.to_owned());
        }
        let profiles = FighterProfiles::default();
        let name = profiles.profile(kind).ok_or("Unknown fighter")?.name;
        let mut result = String::with_capacity(source.len() + 512);
        let mut in_settings = false;
        for raw in source.split_inclusive('\n') {
            let line = super::strip_comment(raw);
            if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let mut parts = header.split('.');
                in_settings = parts.next().is_some_and(|p| words_id(p) == name)
                    && parts.next().is_some_and(|p| words_id(p) == "settings")
                    && parts.next().is_none();
            }
            if !in_settings {
                result.push_str(raw);
            }
        }
        if !result.ends_with('\n') {
            result.push('\n');
        }
        result.push_str(&format!("\n[{name}.settings]\n"));
        for (i, key) in KEYS.iter().enumerate() {
            if let Some(value) = tuning.saved_value(i)? {
                let text = if Tuning::is_bool(i) {
                    (value == 1.0).to_string()
                } else {
                    value.to_string()
                };
                result.push_str(&format!("# {}\n{key} = {text}\n", HINTS[i]));
            }
        }
        validate_output(&result)?;
        crate::sequence_config::layout::for_save(source, result)
    }
}

pub mod layout {
    //! Bounded, save-time presentation only. Never used by input/frame processing.
    use crate::fighters::fighter_profiles::presets::PresetSlot;
    use crate::sequence_config::MAX_FILE_BYTES;
    const BORDER: &str =
        "# ========================================================================";

    /// Builds a catalog suitable for persistence from the current catalog state.
    pub fn for_save(source: &str, updated: String) -> Result<String, String> {
        if source
            .lines()
            .any(|line| line.trim() == "[universal.settings]")
        {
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
            if let Some(header) = header
                .strip_prefix('[')
                .and_then(|name| name.strip_suffix(']'))
            {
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
            let rank = match slot {
                "auto_react" => 100,
                "settings" => 0,
                // Only canonical slots through D-pad Right have a fixed display rank.
                _ => PresetSlot::ALL[..=PresetSlot::DpadRight as usize]
                    .iter()
                    .position(|preset| preset.token() == slot)
                    .map_or(99, |i| i + 1),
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
                    _ if rank <= PresetSlot::Drop as usize + 1 => {
                        format!("LEDGE TRAPS: {}", slot.to_uppercase())
                    }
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

    #[cfg(test)]
    mod tests {
        include!("../../../tests/unit/sequence_layout.rs");
    }
}
