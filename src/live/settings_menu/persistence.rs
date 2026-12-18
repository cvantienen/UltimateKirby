//! Transfers explicit menu saves to the file worker and reconciles its results.
use super::{
    bump_content, bump_revision, save, FighterProfiles, MenuPresets, MenuSelection, PresetSlot,
    SettingsMenu,
};

/// Dispatches the same explicit save requests from live and retained menu input.
pub(super) fn request_saves(
    selection: &mut MenuSelection, kind: i32, options: &MenuPresets, available: bool,
    pending: &mut Option<std::sync::Arc<Vec<save::Job>>>,
) {
    if std::mem::take(&mut selection.save_all_requested) {
        save_all(selection, kind, options, available, pending);
    } else {
        request_single_save(selection, kind, options, available);
    }
}

/// Converts pending tuning or recipe edits into explicit save-worker requests.
pub(super) fn request_single_save(
    selection: &mut MenuSelection,
    kind: i32,
    options: &MenuPresets,
    available: bool,
) {
    let tuning_save = std::mem::take(&mut selection.tuning_save_requested);
    let recipe_save = selection.save_requested || selection.delete_requested;
    if !available && (recipe_save || tuning_save) {
        selection.save_requested = false;
        selection.delete_requested = false;
        selection.default_requested = false;
        selection.save_status = Some("Menu controller unavailable; reopen the menu to save".into());
        bump_content(selection);
        return;
    }
    if tuning_save {
        let job = save::Job {
            kind,
            slot: PresetSlot::Neutral,
            index: 0,
            choice: String::new(),
            name: None,
            delete: false,
            make_default: false,
            allow_new: false,
            sequence: kirby_assist_core::sequence_config::Sequence::default(),
            tuning: Some(selection.tuning),
        };
        selection.save_status = Some(save::request(job, available));
        selection.default_requested = false;
        bump_revision(selection);
    }
    if !(selection.save_requested || selection.delete_requested) {
        return;
    }
    if let Some(slot) = selection.row.slot() {
        let message = match job_at(selection, kind, slot, selection.choices[slot as usize], options) {
            Ok(job) => save::request(job, available),
            Err(message) => message.into(),
        };
        selection.save_status = Some(message);
        bump_revision(selection);
    }
    selection.save_requested = false;
    selection.delete_requested = false;
    selection.default_requested = false;
}
/// Captures a recipe or delete operation as an immutable save job.
fn job_at(
    selection: &MenuSelection, kind: i32, slot: PresetSlot, index: usize, options: &MenuPresets,
) -> Result<save::Job, &'static str> {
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
        choice: choice.id.to_owned(),
        allow_new: choice.allow_new,
        name: selection
            .name_override(slot, index)
            .map(str::to_owned)
            .or_else(|| choice.sequence.builtin.map(|b| b.label().to_owned())),
        delete: selection.delete_requested,
        make_default: selection.default_requested,
        sequence,
        tuning: None,
    })
}

pub(super) fn save_all(
    selection: &mut MenuSelection,
    kind: i32,
    options: &MenuPresets,
    available: bool,
    pending: &mut Option<std::sync::Arc<Vec<save::Job>>>,
) {
    let start = || -> Result<_, String> {
        let mut jobs = Vec::new();
        for (slot, index) in selection.modified_recipes(options) {
            let job = job_at(selection, kind, slot, index, options)?;
            if job.sequence.len == 0 || job.sequence.actions().iter().all(|a| *a == kirby_assist_core::sequence_config::Action::Empty) {
                return Err(format!("{} needs an action", job.choice));
            }
            kirby_assist_core::policies::reaction_rules::validate_response(job.sequence)
                .map_err(|e| format!("{} · {e}", job.choice))?;
            jobs.push(job);
        }
        if selection.tuning.0 != selection.saved_tuning.0 {
            jobs.push(save::Job {
                kind, slot: PresetSlot::Neutral, index: 0, choice: String::new(), name: None,
                delete: false, make_default: false, allow_new: false, sequence: Default::default(),
                tuning: Some(selection.tuning),
            });
        }
        let jobs = std::sync::Arc::new(jobs);
        save::request_batch(jobs.clone(), available)?;
        Ok(jobs)
    };
    selection.save_status = Some(match start() {
        Ok(jobs) => {
            *pending = Some(jobs);
            "Saving fighter edits".into()
        }
        Err(error) => error,
    });
    bump_content(selection);
}

impl SettingsMenu {
    /// Reconcile a finished save with the selection that requested it.
    pub(super) fn apply_save_result(
        &mut self,
        result: save::ResultMessage,
        profiles: Option<&FighterProfiles>,
    ) {
        let result_kind = result.kind;
        if self.pending_batch.as_ref().is_some_and(|jobs| jobs.first().is_some_and(|job| job.kind == result_kind)) {
            let jobs = self.pending_batch.take().unwrap();
            if result.success {
                for job in jobs.iter() {
                    self.apply_one_result(save::ResultMessage {
                        kind: job.kind, slot: job.slot, index: job.index, tuning: job.tuning,
                        choice: Some(job.choice.clone()), deleted: false, success: true,
                        message: "Fighter edits saved".into(),
                        snapshot: job.tuning.is_none().then(|| (job.sequence, job.name.clone())),
                    }, profiles);
                }
                if let Some(saved) = self.selections.get_mut(&result_kind) {
                    saved.save_status = Some(if saved.has_edits() {
                        "Fighter snapshots saved; newer edits are unsaved".into()
                    } else {
                        "Fighter edits saved".into()
                    });
                    bump_content(saved);
                }
                return;
            }
        }
        self.apply_one_result(result, profiles);
    }

    fn apply_one_result(&mut self, result: save::ResultMessage, profiles: Option<&FighterProfiles>) {
        let result_kind = result.kind;
        let Some(saved) = self.selections.get_mut(&result_kind) else {
            return;
        };
        if let Some(tuning) = result.tuning {
            if result.success {
                saved.saved_tuning = tuning;
            }
            saved.save_status = Some(if result.success && saved.tuning != tuning {
                "Saved earlier fighter settings; newer edits are unsaved".into()
            } else {
                result.message
            });
            bump_content(saved);
            return;
        }
        let active_fighter = self.kind == Some(result_kind);
        let mut newer_edits = false;
        if result.success {
            // The same index may belong to a different recipe after a reload.
            let options = profiles
                .and_then(|profiles| profiles.profile(result_kind))
                .map(|profile| &profile.menu_options)
                .filter(|options| {
                    saved
                        .choice(options, result.slot, result.index)
                        .is_some_and(|choice| result.choice.as_deref() == Some(choice.id))
                });
            let Some(options) = options else {
                saved.save_status = Some(result.message);
                bump_content(saved);
                return;
            };

            if result.deleted {
                self.recipe_deleted |= active_fighter;
                saved.cancel_actions();
                saved.complete_recipe_deletion(options, result.slot, result.index);
            } else if let Some((sequence, name)) = result.snapshot {
                newer_edits = !saved.complete_recipe_save(
                    options,
                    result.slot,
                    result.index,
                    sequence,
                    name.as_deref(),
                );
            }
            if active_fighter {
                self.resolved.invalidate();
                self.rules.invalidate();
                self.view_revision = None;
            }
        }
        let current = saved.row.slot() == Some(result.slot)
            && saved.choices[result.slot as usize] == result.index;
        let message = if newer_edits {
            "Saved earlier snapshot; newer edits are unsaved".into()
        } else {
            result.message
        };
        saved.save_status = Some(if current {
            message
        } else {
            format!("{:?}: {message}", result.slot)
        });
        bump_content(saved);
    }
}
