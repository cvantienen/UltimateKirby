//! Routes controller edits and captures explicit save requests; no native reads or file I/O.
use super::{
    bump_content, bump_revision, preferences, save, MenuPresets, MenuSelection, PresetSlot,
};

#[derive(Clone, Copy)]
pub(super) struct RouteInput {
    pub(super) bindings_blocked: bool,
    pub(super) safety_jump: bool,
    pub(super) buttons: u32,
    pub(super) physical: u32,
    pub(super) layout: kirby_assist_core::shared::native_input::ControlLayout,
    pub(super) training: bool,
}

/// Applies menu input while respecting training-save and binding gates.
pub(super) fn route_input(
    selection: &mut MenuSelection,
    options: &MenuPresets,
    input: RouteInput,
) -> u32 {
    let RouteInput {
        bindings_blocked,
        safety_jump,
        buttons,
        physical,
        layout,
        training,
    } = input;
    // Scene permission was copied before the caller acquired STATE. Do
    // not call native game functions from this locked menu adapter.
    selection.block_binding_starts(bindings_blocked);
    selection.preserve_safety_jump(safety_jump);
    selection.set_binding_input(physical, layout);
    let choices_before = (selection.choices, selection.recipe_revision);
    let consumed = if selection.waits_for_training_save(training || selection.tuning_page, save::busy()) {
        selection.wait_for_save(buttons)
    } else {
        selection.input_with_editing(buttons, options, training)
    };
    if !training
        && !bindings_blocked
        && selection.preview_slot.is_some_and(|slot| !slot.is_button())
    {
        selection.preview_slot = None;
    }
    // capture_binding_input already refreshed these once. Repeat only when
    // this menu input actually changed a choice or its recipe metadata.
    if choices_before != (selection.choices, selection.recipe_revision) {
        selection.refresh_native_bindings(options);
    }
    consumed
}

pub(super) fn update_appearance(
    selection: &mut MenuSelection,
    appearance: &mut kirby_assist_core::settings_menu::Appearance,
    status: &mut Option<String>,
) {
    *appearance = selection.appearance;
    *status = selection.appearance_status.clone();
    if let Some(message) = preferences::poll(*appearance) {
        *status = Some(message.clone());
        selection.appearance_status = Some(message);
        bump_content(selection);
    }
    if std::mem::take(&mut selection.appearance_save_requested) {
        let message = preferences::request(*appearance);
        *status = Some(message.clone());
        selection.appearance_status = Some(message);
        bump_content(selection);
    }
}

// Local editing requires a connected menu controller, not permission to inject
// gameplay inputs. Training/playback and remote-edit gates remain independent.
/// Converts pending tuning or recipe edits into explicit save-worker requests.
pub(super) fn request_saves(
    selection: &mut MenuSelection,
    kind: i32,
    options: &MenuPresets,
    training: bool,
) {
    let tuning_save = std::mem::take(&mut selection.tuning_save_requested);
    let recipe_save = selection.save_requested || selection.delete_requested;
    if !training && recipe_save {
        selection.save_requested = false;
        selection.delete_requested = false;
        selection.default_requested = false;
        selection.save_status = Some("Saving is available only in Training Mode".into());
        bump_content(selection);
        if !tuning_save {
            return;
        }
    }
    if tuning_save {
        let job = save::Job {
            kind,
            slot: PresetSlot::Neutral,
            index: 0,
            revision: selection.recipe_revision,
            choice: String::new(),
            name: None,
            delete: false,
            make_default: false,
            allow_new: false,
            sequence: kirby_assist_core::sequence_config::Sequence::default(),
            tuning: Some(selection.tuning),
        };
        selection.save_status = Some(save::request(job, training));
        selection.default_requested = false;
        bump_revision(selection);
    }
    if !(selection.save_requested || selection.delete_requested) {
        return;
    }
    if let Some(slot) = selection.row.slot() {
        let message = match recipe_job(selection, kind, slot, options) {
            Ok(job) => save::request(job, training),
            Err(message) => message.into(),
        };
        selection.save_status = Some(message);
        bump_revision(selection);
    }
    selection.save_requested = false;
    selection.delete_requested = false;
    selection.default_requested = false;
}
/// Captures the selected recipe or delete operation as an immutable save job.
fn recipe_job(
    selection: &MenuSelection,
    kind: i32,
    slot: PresetSlot,
    options: &MenuPresets,
) -> Result<save::Job, &'static str> {
    let index = selection.choices[slot as usize];
    let choice = selection
        .choice(options, slot, index)
        .ok_or("Save failed: no configured recipe")?;
    let snapshot = if selection.delete_requested {
        Some(choice.sequence)
    } else {
        selection.recipe_snapshot(options, slot, index)
    };
    let sequence =
        snapshot.ok_or("Save failed: draft exceeds the action limit; remove an action or delay")?;
    Ok(save::Job {
        kind,
        slot,
        index,
        revision: selection.recipe_revision,
        choice: choice.id.to_owned(),
        allow_new: choice.allow_new,
        name: selection
            .name_override(slot, index)
            .map(str::to_owned)
            .or_else(|| choice.sequence.mode.map(|m| m.label().to_owned()))
            .or_else(|| choice.sequence.builtin.map(|b| b.label().to_owned())),
        delete: selection.delete_requested,
        make_default: selection.default_requested,
        sequence,
        tuning: None,
    })
}
