//! Direct edits of the parsed TOML document at explicit save time.
use crate::sequence_config::*;
use toml::Value;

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

fn validate_recipe(choice: &str, sequence: &Sequence) -> Result<(), String> {
    if usize::from(sequence.len) > MAX_ACTIONS {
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

/// Compare only persisted fields and the active action prefix.
fn verify_recipe(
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

fn recipe_properties(
    kind: i32,
    slot: PresetSlot,
    sequence: &Sequence,
) -> Result<toml::Table, String> {
    let invalid_binding_recipe = !slot.is_button()
        || sequence.len != 0
        || sequence.start_delay != 0
        || sequence.reaction.active()
        || sequence.while_held
        || sequence.ground_only;
    let mut properties = toml::Table::new();
    if let Some(builtin) = sequence.builtin {
        if !matches!(builtin, crate::config::button_bindings::Builtin::Normal)
            && (invalid_binding_recipe || sequence.mode.is_some())
        {
            return Err("Built-in helpers cannot include recipe actions or conditions".into());
        }
        properties.insert("builtin".into(), Value::String(builtin.token().into()));
    } else if let Some(binding) = sequence.mode {
        if invalid_binding_recipe || !binding.mode.supports(kind) {
            return Err("Mode bindings cannot include recipe actions or conditions".into());
        }
        properties.insert("mode".into(), Value::String(binding.mode.token().into()));
        properties.insert("activation".into(), Value::String(binding.activation.token().into()));
    } else {
        let actions = sequence
            .actions()
            .iter()
            .copied()
            .map(action)
            .collect::<Result<Vec<_>, _>>()?
            .join(", ");
        if sequence.while_held {
            properties.insert("while_held".into(), Value::Boolean(true));
        }
        properties.insert("start_delay".into(), Value::Integer(sequence.start_delay.into()));
        properties.insert("timeout".into(), Value::Integer(sequence.timeout.into()));
        properties.insert("spatial_timeout".into(), Value::Integer(sequence.spatial_timeout.into()));
        properties.insert("actions".into(), Value::String(actions));
    }
    if sequence.ground_only {
        properties.insert("ground_only".into(), Value::Boolean(true));
    }
    if sequence.reaction != crate::assistance::reaction_rules::Rule::default() {
        properties.insert("reaction".into(), Value::String(sequence.reaction.token()));
    }
    Ok(properties)
}

/// Startup defaults select a manual recipe within one fighter and slot.
fn default_choices<'a>(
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

/// Validates the catalog.
fn validate_catalog(catalog: &Catalog) -> Result<(), String> {
    // add_sequence_choices is a startup publisher: it deliberately leaks frozen
    // menu references for the game's lifetime. Saves must NEVER call it.
    // Check all recipes without publishing anything.
    let profiles = FighterProfiles::default();
    profiles.validate()?;
    catalog.validate(&profiles)
}

const CUSTOM_NAME: &str = "Custom (saved)";

fn fighter_header(kind: i32, entry: Option<&Entry>) -> Result<String, String> {
    entry
        .map(|entry| entry.fighter.clone())
        .or_else(|| crate::fighters::fighter_profiles::profile_name(kind).map(words_id))
        .ok_or_else(|| "Unknown fighter; cannot safely choose a header".into())
}

/// Every save edits the same parsed source and validates the resulting catalog.
/// A semantic no-op keeps the original bytes, including formatting and comments.
fn edit_document(
    source: &str,
    edit: impl FnOnce(&mut Value, &Catalog) -> Result<(), String>,
) -> Result<(String, Catalog), String> {
    let original = super::document(source)?;
    let catalog = Catalog::parse_sections(super::sections(original.clone(), None)?)?;
    let mut document = original.clone();
    edit(&mut document, &catalog)?;
    if document == original {
        validate_catalog(&catalog)?;
        return Ok((source.to_owned(), catalog));
    }
    // Release source data before the serializer allocates its scratch space.
    drop(original);
    drop(catalog);
    let output = toml::to_string(&document).map_err(|error| error.to_string())?;
    drop(document);
    let parsed = Catalog::parse_toml(&output)?;
    validate_catalog(&parsed)?;
    Ok((output, parsed))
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
    document: &mut Value, catalog: &Catalog, kind: i32, edit: &RecipeEdit<'_>,
) -> Result<(), String> {
    let RecipeEdit { slot, choice, sequence, allow_new, name } = *edit;
    validate_recipe(choice, sequence)?;
    let existing = catalog.entry(kind, slot, choice);
    if existing.is_none() && !allow_new {
        return Err("This section was removed from fighter TOML; reload before saving".into());
    }
    let fighter = fighter_header(kind, existing)?;
    let is_new = existing.is_none();
    let replace_actions = existing.is_none_or(|entry| entry.sequence != *sequence);
    let path = recipe_path(document, &fighter, slot, choice);
    let table = table_mut(document, &path)?;
    if replace_actions {
        let mut generated = recipe_properties(kind, slot, sequence)?;
        // Replace in place to retain authored property order.
        let keys: Vec<_> = table.keys().cloned().collect();
        for key in keys {
            let Some(property) = parser::playback_key(&key.to_ascii_lowercase()) else {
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
        table.insert("name".into(), Value::String(CUSTOM_NAME.into()));
        table.insert("default".into(), Value::Boolean(false));
    }
    if let Some(name) = name {
        let name = parser::validate_name(name.trim())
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
    let (output, parsed) = edit_document(source, |document, catalog| {
        for (i, edit) in edits.iter().enumerate() {
            if edits[..i].iter().any(|old| old.slot == edit.slot && old.choice == edit.choice) {
                return Err("Duplicate recipe in save group".into());
            }
            apply_recipe(document, catalog, kind, edit)?;
        }
        if let Some(value) = tuning {
            apply_tuning(document, kind, value)?;
        }
        Ok(())
    })?;
    for edit in edits {
        verify_recipe(&parsed, kind, edit.slot, edit.choice, edit.sequence)?;
    }
    Ok(output)
}

pub fn set_default(source: &str, kind: i32, slot: PresetSlot, choice: &str) -> Result<String, String> {
    edit_document(source, |document, catalog| {
        for entry in default_choices(catalog, kind, slot, choice)? {
            let path = recipe_path(document, &entry.fighter, slot, &entry.choice);
            let selected = entry.choice == choice;
            replace_property(table_mut(document, &path)?, "default", Value::Boolean(selected));
        }
        Ok(())
    }).map(|(text, _)| text)
}

pub fn delete(
    source: &str,
    kind: i32,
    slot: PresetSlot,
    choice: &str,
    allow_missing: bool,
) -> Result<String, String> {
    edit_document(source, |document, catalog| {
        let Some(entry) = catalog.entry(kind, slot, choice) else {
            return if allow_missing { Ok(()) } else {
                Err("Section already removed; reload before deleting".into())
            };
        };
        let path = recipe_path(document, &entry.fighter, slot, choice);
        table_mut(document, &path[..2])?.remove(&path[2]);
        // Empty parent tables are containers, not settings/recipes.
        if document[&path[0]][&path[1]].as_table().is_some_and(toml::Table::is_empty) {
            table_mut(document, &path[..1])?.remove(&path[1]);
        }
        if document[&path[0]].as_table().is_some_and(toml::Table::is_empty) {
            document.as_table_mut().ok_or("Expected document")?.remove(&path[0]);
        }
        Ok(())
    }).map(|(text, _)| text)
}

pub fn update_tuning(
    source: &str,
    kind: i32,
    tuning: crate::config::fighter::Tuning,
) -> Result<String, String> {
    edit_document(source, |document, catalog| {
        validate_catalog(catalog)?;
        apply_tuning(document, kind, tuning)
    }).map(|(text, _)| text)
}

fn apply_tuning(
    document: &mut Value, kind: i32, tuning: crate::config::fighter::Tuning,
) -> Result<(), String> {
    let fighter = crate::fighters::fighter_profiles::profile_name(kind).ok_or("Unknown fighter")?;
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

#[cfg(test)]
#[path = "../../../tests/unit/sequence_persist.rs"]
mod tests;
