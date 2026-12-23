//! Explicit-save serialization and surgical catalog edits; never called by execution.
use super::*;

#[cfg(any(test, target_os = "linux", target_os = "macos", target_os = "windows"))]
pub use super::parser::legacy::persist::*;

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

#[cfg(test)]
#[path = "../../tests/unit/sequence_persist.rs"]
mod tests;
