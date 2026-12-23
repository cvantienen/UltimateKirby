//! Explicit-save serialization and surgical catalog edits; never called by execution.
use super::*;

fn button_names(buttons: u32) -> Result<String, String> {
    let known = BUTTON_TOKENS.iter().fold(0, |mask, (button, _)| mask | button);
    if buttons & !known != 0 {
        return Err("This input contains unsupported button bits".into());
    }

    let names = BUTTON_TOKENS
        .iter()
        .filter(|(button, _)| buttons & button != 0)
        .map(|(_, name)| *name)
        .collect::<Vec<_>>()
        .join("+");
    Ok(if names.is_empty() { "none".into() } else { names })
}

/// Text of `buttons`/`stick` chords that hold for `frames`; zero frames means
/// "until the player takes over", which needs at least one button.
fn input_action(buttons: u32, stick: [f32; 2], frames: u8, relative: bool) -> Result<String, String> {
    let names = button_names(buttons)?;
    if frames > 0 {
        let name = if relative { "facing_input" } else { "input" };
        return Ok(format!("{name}:{names}:{}:{}:{frames}", stick[0], stick[1]));
    }
    if buttons == 0 {
        return Err("Until-manual hold requires a button".into());
    }
    let name = if relative { "facing_hold_until_manual" } else { "hold_until_manual" };
    Ok(format!("{name}:{names}:{}:{}", stick[0], stick[1]))
}

/// Canonical action token shared with the host sequence editor.
pub fn action(action: Action) -> Result<String, String> {
    Ok(match action {
        Action::Empty => return Err("Remove empty execution steps before saving".into()),
        Action::IfFacingLedge { away } => {
            (if away { "if_back_to_ledge" } else { "if_facing_ledge" }).into()
        }
        Action::IfFacingOpponent { away } => {
            (if away { "if_back_to_opponent" } else { "if_facing_opponent" }).into()
        }
        Action::ElseFacing => "else_facing".into(),
        Action::EndFacing => "end_facing".into(),
        Action::LedgePosition { offset, strength, tolerance, brake, frames } => {
            format!("run_to_ledge:{offset}:{strength}:{tolerance}:{brake}:{frames}")
        }
        Action::Check { condition, value, wait } if condition.has_distance() => {
            format!("check:{}:{value}:{wait}", condition.token())
        }
        Action::Check { condition, wait, .. } => format!("check:{}:{wait}", condition.token()),
        Action::Controller { buttons, stick, cstick, frames, reference, cstick_reference } => {
            if frames == 0 {
                return Err("Controller input requires a positive hold duration".into());
            }
            format!(
                "controller_input:{}:{}:{}:{}:{}:{frames}:{}:{}",
                button_names(buttons)?,
                stick[0],
                stick[1],
                cstick[0],
                cstick[1],
                reference.token(),
                cstick_reference.token()
            )
        }
        Action::OpponentInput { buttons, stick, frames } => {
            if frames == 0 {
                return Err("Opponent-relative input requires a positive duration".into());
            }
            format!("opponent_input:{}:{}:{}:{frames}", button_names(buttons)?, stick[0], stick[1])
        }
        Action::Input { buttons, stick, frames, relative } => {
            input_action(buttons, stick, frames, relative)?
        }
        Action::Tap { buttons, stick, hold, gap, frames } => {
            let names = button_names(buttons)?;
            if buttons == 0 || hold == 0 || gap == 0 || frames == 0 {
                return Err("Repeated taps require a button and positive hold, gap and duration".into());
            }
            format!("tap:{names}:{}:{}:{hold}:{gap}:{frames}", stick[0], stick[1])
        }
        Action::CStick { stick, frames } => format!("cstick:{}:{}:{frames}", stick[0], stick[1]),
        Action::Wait(frames) => format!("wait:{frames}"),
        Action::Face(direction) => format!("face:{}", direction.token()),
        Action::Chase { gap, strength, frames } => {
            format!("chase_if_far:{gap}:{strength}:{frames}")
        }
        Action::Approach { airborne, strength, frames, gap } => {
            let name = if airborne { "drift_to_opponent" } else { "walk_to_opponent" };
            format!("{name}:{strength}:{frames}:{gap}")
        }
        Action::Walk { direction, units, strength, min_gap } => {
            let mut text = format!("walk:{}:{units}:{strength}", direction.token());
            if let Some(gap) = min_gap {
                text.push_str(&format!(":{gap}"));
            }
            text
        }
        Action::Run { direction, units } => format!("run:{}:{units}", direction.token()),
        Action::Drift { direction, strength, frames } => {
            format!("drift:{}:{strength}:{frames}", direction.token())
        }
        Action::Range(RangeCheck::Ignore) => "range:ignore".into(),
        Action::Range(RangeCheck::FighterGrabRange) => "range:fighter_range".into(),
        Action::Range(RangeCheck::FighterGrabRangeInstant) => "range:fighter_range_instant".into(),
        Action::Range(RangeCheck::Verify(distance)) => format!("range:{distance}"),
        Action::ShieldUntilManual => "shield_until_manual".into(),
        Action::ShieldUntilBlock(n) => format!("shield_until_block:{n}"),
    })
}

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
        let line = parser::strip_comment(raw);
        if line.starts_with('[') && line.ends_with(']') {
            output.push_str(raw);
            let properties = replacement(line);
            selected = properties.is_some();
            if let Some(properties) = properties {
                found = true;
                if !raw.ends_with('\n') { output.push('\n'); }
                output.push_str(&properties);
            }
        } else if !selected || !line.split_once('=').is_some_and(|(key, _)| remove_key(key.trim())) {
            output.push_str(raw);
        }
    }
    (output, found)
}

pub(super) fn validate_recipe(choice: &str, sequence: &Sequence) -> Result<(), String> {
    if usize::from(sequence.len) > super::MAX_ACTIONS {
        return Err("Recipe exceeds the action limit; no changes saved".into());
    }
    if !valid_id(choice) {
        return Err("Invalid saved choice ID".into());
    }
    if sequence.len == 0 && sequence.mode.is_none() && sequence.builtin.is_none() {
        return Err("Add an action or delay before saving".into());
    }
    Ok(())
}

/// Compare only persisted fields and the active action prefix in either format.
pub(super) fn verify_recipe(
    parsed: &Catalog,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    sequence: &Sequence,
) -> Result<(), String> {
    let saved = parsed.find(kind, slot, choice).ok_or("Saved recipe not found after validation")?;
    if saved.with_actions(saved.actions()) != sequence.with_actions(sequence.actions()) {
        return Err("Saved recipe did not round-trip exactly".into());
    }
    Ok(())
}

pub(super) enum PropertyValue {
    Text(String),
    Bool(bool),
    Frames(u16),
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

pub(super) fn recipe_properties(
    kind: i32,
    slot: PresetSlot,
    sequence: &Sequence,
) -> Result<Vec<(&'static str, PropertyValue)>, String> {
    let invalid_binding_recipe = !slot.is_button()
        || sequence.len != 0
        || sequence.start_delay != 0
        || sequence.reaction.active()
        || sequence.while_held
        || sequence.ground_only;
    let mut properties = Vec::new();
    if let Some(builtin) = sequence.builtin {
        if !matches!(builtin, crate::config::button_bindings::Builtin::Normal)
            && (invalid_binding_recipe || sequence.mode.is_some())
        {
            return Err("Built-in helpers cannot include recipe actions or conditions".into());
        }
        properties.push(("builtin", PropertyValue::Text(builtin.token().into())));
    } else if let Some(binding) = sequence.mode {
        if invalid_binding_recipe || !binding.mode.supports(kind) {
            return Err("Mode bindings cannot include recipe actions or conditions".into());
        }
        properties.push(("mode", PropertyValue::Text(binding.mode.token().into())));
        properties.push(("activation", PropertyValue::Text(binding.activation.token().into())));
    } else {
        let actions = sequence
            .actions()
            .iter()
            .copied()
            .map(action)
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        if sequence.while_held {
            properties.push(("while_held", PropertyValue::Bool(true)));
        }
        properties.push(("start_delay", PropertyValue::Frames(sequence.start_delay)));
        properties.push(("timeout", PropertyValue::Frames(sequence.timeout)));
        properties.push(("spatial_timeout", PropertyValue::Frames(sequence.spatial_timeout)));
        properties.push(("actions", PropertyValue::Text(actions)));
    }
    if sequence.ground_only {
        properties.push(("ground_only", PropertyValue::Bool(true)));
    }
    if sequence.reaction != crate::policies::reaction_rules::Rule::default() {
        properties.push(("reaction", PropertyValue::Text(sequence.reaction.token())));
    }
    Ok(properties)
}

/// Startup defaults select a manual recipe within one fighter and slot.
pub(super) fn default_choices<'a>(
    catalog: &'a Catalog,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
) -> Result<Vec<&'a Entry>, String> {
    if slot == PresetSlot::AutoReact {
        return Err("Auto reactions use their mode ON/OFF setting, not a ledge/button startup default".into());
    }
    let row: Vec<_> = catalog.entries().iter()
        .filter(|entry| entry.fighter_kind == kind && entry.slot == slot)
        .collect();
    if !row.iter().any(|entry| entry.choice == choice) {
        return Err("Save a recipe before selecting its startup default".into());
    }
    Ok(row)
}

/// Select exactly one startup default in this fighter/category. Other sections
/// remain byte-for-byte unchanged. Call after update_named to allow new recipes.
pub fn set_default(source: &str, kind: i32, slot: PresetSlot, choice: &str) -> Result<String, String> {
    let catalog = Catalog::parse(source)?;
    let row = default_choices(&catalog, kind, slot, choice)?;
    let (output, _) = rewrite_sections(source, |header| {
        let id = section_choice(header, &row[0].fighter, slot)?;
        row.iter().any(|entry| entry.choice == id).then(|| format!("default = {}\n", id == choice))
    }, |key| words_id(key) == "default");
    // The row borrows source entries. Release both before the second complete
    // parse, so default saves use the same bounded peak as ordinary saves.
    drop(row);
    drop(catalog);
    validate_output(&output)?;
    super::layout::for_save(source, output)
}

fn section_choice(header: &str, fighter: &str, slot: PresetSlot) -> Option<String> {
    let mut parts = header.strip_prefix('[')?.strip_suffix(']')?.split('.');
    if words_id(parts.next()?) != fighter || PresetSlot::from_token(&words_id(parts.next()?)) != Some(slot) {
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

/// Validates the catalog.
pub(super) fn validate_catalog(catalog: &Catalog) -> Result<(), String> {
    // add_sequence_choices is a startup publisher: it deliberately leaks frozen
    // menu references for the game's lifetime. Saves must NEVER call it.
    // Check all recipes without publishing anything.
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    catalog.validate(&profiles)
}

pub(super) const CUSTOM_NAME: &str = "Custom (saved)";

pub(super) fn fighter_header(kind: i32, entry: Option<&Entry>) -> Result<String, String> {
    entry
        .map(|entry| entry.fighter.clone())
        .or_else(|| FighterProfiles::default().profile(kind).map(|profile| words_id(profile.name)))
        .ok_or_else(|| "Unknown fighter; cannot safely choose a header".into())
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
        if name.contains(['#', '"']) { return Err(error.into()); }
        let current = existing.map(|entry| entry.name.clone().unwrap_or_else(|| choice.replace('_', " ")));
        (current.as_deref() != Some(name)).then_some(name)
    } else {
        None
    };
    let replace_actions = existing.is_none_or(|entry| entry.sequence != sequence);
    if !replace_actions && rename.is_none() {
        validate_catalog(&catalog)?;
        return Ok(source.to_owned());
    }
    let fighter_entry =
        existing.or_else(|| catalog.entries().iter().find(|entry| entry.fighter_kind == kind));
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
    let (mut output, found) = rewrite_sections(source, |header| {
        (section_choice(header, &fighter, slot).as_deref() == Some(choice)).then(|| properties.clone())
    }, |key| {
        let key = key.to_ascii_lowercase();
        rename.is_some() && key == "name"
            || replace_actions && (key == "tilt_turn" || parser::playback_key(&key).is_some())
    });
    if !found {
        if !allow_new { return Err("Could not locate original section".into()); }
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
    super::layout::for_save(source, output)
}

pub(super) fn deletion_target<'a>(
    catalog: &'a Catalog,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    allow_missing: bool,
) -> Result<Option<&'a Entry>, String> {
    if let Some(entry) = catalog.entry(kind, slot, choice) {
        return Ok(Some(entry));
    }
    if !allow_missing {
        return Err("Section already removed; reload before deleting".into());
    }
    validate_catalog(catalog)?;
    Ok(None)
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
        let clean = super::parser::strip_comment(line);
        if clean.starts_with('[') && clean.ends_with(']') {
            inside = section_choice(clean, &entry.fighter, slot).as_deref() == Some(choice);
        }
        if !inside || clean.is_empty() {
            output.push_str(line);
        }
    }
    drop(catalog);
    validate_output(&output)?;
    super::layout::for_save(source, output)
}

#[cfg(test)]
#[path = "../../tests/unit/sequence_persist.rs"]
mod tests;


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
        let line = super::parser::strip_comment(raw);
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
            let text = if Tuning::is_bool(i) { (value == 1.0).to_string() } else { value.to_string() };
            result.push_str(&format!("# {}\n{key} = {text}\n", HINTS[i]));
        }
    }
    validate_output(&result)?;
    super::layout::for_save(source, result)
}
